//! Which catalog rules can be scheduled and under which safety conditions. None of these checks
//! is configurable.

use std::collections::HashSet;

use crate::dev_cleaner::schema::{DevRule, DevRulesCatalog, SafetyLevel};

use super::profile::ProfileRule;

const DAY_HOURS: u32 = 24;

/// The embedded catalog plus the scheduled-only pruning rules.
pub struct ScheduledCatalog {
    pub catalog: DevRulesCatalog,
    scheduled_ids: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    /// User task: every rule that does not need admin.
    User,
    /// Elevated task: only rules with `requiresAdmin`.
    Elevated,
}

impl ScheduledCatalog {
    pub fn load() -> Result<Self, String> {
        let mut catalog = DevRulesCatalog::load_embedded()?;
        let extra = std::mem::take(&mut catalog.scheduled_rules);
        let scheduled_ids = extra.iter().map(|r| r.id.clone()).collect();
        catalog.rules.extend(extra);
        catalog.validate()?;
        Ok(Self {
            catalog,
            scheduled_ids,
        })
    }

    pub fn get(&self, id: &str) -> Option<&DevRule> {
        self.catalog.rules.iter().find(|r| r.id == id)
    }

    pub fn rules(&self) -> impl Iterator<Item = &DevRule> {
        self.catalog.rules.iter()
    }

    pub fn is_scheduled_only(&self, id: &str) -> bool {
        self.scheduled_ids.contains(id)
    }

    /// `sys-recycle-bin` empties the whole bin with no age filter; scheduled runs use
    /// `prog-papelera-antigua` instead.
    pub fn is_schedulable(&self, rule: &DevRule) -> bool {
        rule.nivel != SafetyLevel::Nunca && rule.id != "sys-recycle-bin"
    }

    /// Lowest age the user can set for a rule.
    pub fn min_age_hours(&self, rule: &DevRule) -> u32 {
        match rule.id.as_str() {
            "sys-user-temp"
            | "sys-win-temp"
            | "prog-papelera-antigua"
            | "android-gradle-daemon-logs"
            | "prog-ide-logs" => DAY_HOURS,
            "prog-gradle-caches-poda" => 7 * DAY_HOURS,
            _ => 0,
        }
    }

    pub fn default_age_hours(&self, rule: &DevRule) -> Option<u32> {
        match rule.id.as_str() {
            "sys-user-temp" | "sys-win-temp" => Some(DAY_HOURS),
            "prog-papelera-antigua" | "prog-gradle-caches-poda" => Some(30 * DAY_HOURS),
            "android-gradle-daemon-logs" | "prog-ide-logs" => Some(14 * DAY_HOURS),
            _ if rule.deteccion.require_project_age_days => Some(90 * DAY_HOURS),
            _ => None,
        }
    }

    /// Age that applies to a profile rule; never below the minimum.
    pub fn effective_age_hours(&self, rule: &DevRule, pr: &ProfileRule) -> Option<u32> {
        pr.antiguedad_min_horas
            .or_else(|| self.default_age_hours(rule))
            .map(|h| h.max(self.min_age_hours(rule)))
    }

    /// Whether the rule accepts an age parameter.
    pub fn supports_age(&self, rule: &DevRule) -> bool {
        rule.metodo.tipo != crate::dev_cleaner::schema::CleanMethodKind::ComandoOficial
            && !matches!(rule.id.as_str(), "prog-trash-pendiente")
    }

    /// The gate every unattended rule goes through, when evaluating and again before executing.
    pub fn automatic_gate(
        &self,
        pr: &ProfileRule,
        mode: RunMode,
    ) -> Result<&DevRule, &'static str> {
        let rule = self
            .get(&pr.rule_id)
            .ok_or("La regla ya no existe en el catálogo.")?;
        match rule.nivel {
            SafetyLevel::Nunca => return Err("Nivel 'nunca': prohibido limpiar."),
            SafetyLevel::Revisar if pr.promovida_en.is_none() => {
                return Err("Nivel 'revisar': requiere tu revisión.")
            }
            _ => {}
        }
        if !self.is_schedulable(rule) {
            return Err("La regla no se puede programar.");
        }
        match (mode, rule.precondiciones.requires_admin) {
            (RunMode::User, true) => Err("Requiere la tarea elevada."),
            (RunMode::Elevated, false) => Err("No pertenece a la tarea elevada."),
            _ => Ok(rule),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_rules_stay_out_of_the_manual_catalog() {
        let manual = DevRulesCatalog::load_embedded().unwrap();
        assert!(manual.rules.iter().all(|r| !r.id.starts_with("prog-")));
        let sched = ScheduledCatalog::load().unwrap();
        assert!(sched.get("prog-papelera-antigua").is_some());
        assert!(sched
            .catalog
            .rules
            .iter()
            .filter(|r| sched.is_scheduled_only(&r.id))
            .all(|r| r.nivel == SafetyLevel::Seguro));
    }

    #[test]
    fn gate_never_lets_through_review_or_never_rules() {
        let mut cat = ScheduledCatalog::load().unwrap();
        // The catalog ships no `nunca` rule: force one, promoted, to prove promotion is no bypass.
        let forced = cat
            .catalog
            .rules
            .iter_mut()
            .find(|r| r.id == "node-npm-cache")
            .unwrap();
        forced.nivel = SafetyLevel::Nunca;
        let ids: Vec<(String, SafetyLevel, bool)> = cat
            .rules()
            .map(|r| (r.id.clone(), r.nivel, r.precondiciones.requires_admin))
            .collect();
        let mut seen_review = 0;
        for (id, nivel, admin) in ids {
            for mode in [RunMode::User, RunMode::Elevated] {
                for promoted in [false, true] {
                    let mut pr = ProfileRule::new(&id, None);
                    pr.promovida_en = promoted.then(|| "2026-01-01T00:00:00Z".to_string());
                    let allowed = cat.automatic_gate(&pr, mode).is_ok();
                    let level_ok = match nivel {
                        SafetyLevel::Nunca => false,
                        SafetyLevel::Revisar => {
                            seen_review += 1;
                            promoted
                        }
                        SafetyLevel::Seguro => true,
                    };
                    let expected =
                        level_ok && id != "sys-recycle-bin" && admin == (mode == RunMode::Elevated);
                    assert_eq!(allowed, expected, "{id} {mode:?} promoted={promoted}");
                }
            }
        }
        assert!(seen_review > 0);
    }

    #[test]
    fn age_never_goes_below_the_minimum() {
        let cat = ScheduledCatalog::load().unwrap();
        let temp = cat.get("sys-user-temp").unwrap();
        // A hand-edited file bypasses the editor's validation, not this.
        let pr = ProfileRule::new("sys-user-temp", Some(0));
        assert_eq!(cat.effective_age_hours(temp, &pr), Some(24));
        let pr = ProfileRule::new("sys-user-temp", None);
        assert_eq!(cat.effective_age_hours(temp, &pr), Some(24));
    }
}

//! Which catalog rules can be scheduled and under which safety conditions. None of these checks
//! is configurable.

use std::collections::HashSet;

use crate::community::paths::{Env, SystemEnv};
use crate::dev_cleaner::schema::{DevRule, DevRulesCatalog, RuleCategory, SafetyLevel};
use crate::gaming::catalog::tried_on_family;
use crate::gaming::cleaning::enabled_rules;
use crate::gaming::hardware::{SystemProbe, WinProbe};

use super::profile::ProfileRule;

const DAY_HOURS: u32 = 24;

/// The embedded catalog plus the scheduled-only pruning rules and the enabled gaming rules.
pub struct ScheduledCatalog {
    pub catalog: DevRulesCatalog,
    scheduled_ids: HashSet<String>,
    windows_build: Option<u32>,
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
        Self::load_with(&SystemEnv)
    }

    /// `env` says where the browsers keep their profiles; tests pass a computer without them.
    pub fn load_with(env: &dyn Env) -> Result<Self, String> {
        let mut catalog = DevRulesCatalog::load_embedded()?;
        let extra = std::mem::take(&mut catalog.scheduled_rules);
        let scheduled_ids = extra.iter().map(|r| r.id.clone()).collect();
        catalog.rules.extend(extra);
        // Whatever the Windows version: a profile saved on another one must still load.
        catalog.rules.extend(enabled_rules()?);
        let browsers = crate::browsers::scheduled_rules(env, &catalog.blacklist_never);
        catalog.rules.extend(browsers);
        catalog.validate()?;
        Ok(Self {
            catalog,
            scheduled_ids,
            windows_build: WinProbe.windows_build(),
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

    /// A gaming rule is used only on the Windows family where it was tried.
    pub fn tried_here(&self, rule: &DevRule) -> bool {
        rule.categoria != RuleCategory::Gaming
            || rule
                .verificado
                .as_ref()
                .zip(self.windows_build)
                .is_some_and(|(v, build)| tried_on_family(v, build))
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
        let rule = self.get(&pr.rule_id).ok_or("[[cleanup.gate.missing]]")?;
        match rule.nivel {
            SafetyLevel::Nunca => return Err("[[cleanup.gate.never]]"),
            SafetyLevel::Revisar if pr.promovida_en.is_none() => {
                return Err("[[cleanup.gate.review]]")
            }
            _ => {}
        }
        if !self.is_schedulable(rule) {
            return Err("[[cleanup.gate.notSchedulable]]");
        }
        if !self.tried_here(rule) {
            return Err("[[cleanup.gate.notVerified]]");
        }
        match (mode, rule.precondiciones.requires_admin) {
            (RunMode::User, true) => Err("[[cleanup.gate.needsElevatedTask]]"),
            (RunMode::Elevated, false) => Err("[[cleanup.gate.notElevatedTask]]"),
            _ => Ok(rule),
        }
    }
}

/// A computer with no browsers, so tests never read the real profile files.
#[cfg(test)]
pub struct NoComputer;

#[cfg(test)]
impl Env for NoComputer {
    fn root(&self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
}

#[cfg(test)]
impl ScheduledCatalog {
    /// Adds a rule as if it were in the embedded catalog.
    pub fn with_rule(mut self, rule: DevRule, windows_build: u32) -> Self {
        self.catalog.rules.push(rule);
        self.windows_build = Some(windows_build);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::super::profile::CleanProfile;
    use super::*;
    use crate::gaming::cleaning::all_rules;

    fn gaming_rule(nivel: SafetyLevel, builds: &[&str]) -> DevRule {
        let mut rule = all_rules().unwrap().remove(0);
        rule.enabled = true;
        rule.nivel = nivel;
        rule.verificado.as_mut().unwrap().builds =
            builds.iter().map(|b| (*b).to_string()).collect();
        rule
    }

    #[test]
    fn gaming_rules_need_their_windows_family_and_review_ones_a_promotion() {
        let promoted = |id: &str| {
            let mut pr = ProfileRule::new(id, None);
            pr.promovida_en = Some("2026-01-01T00:00:00Z".to_string());
            pr
        };
        for (nivel, build, plain, with_promotion) in [
            (SafetyLevel::Seguro, 19045, true, true),
            (SafetyLevel::Revisar, 19045, false, true),
            (SafetyLevel::Nunca, 19045, false, false),
            (SafetyLevel::Seguro, 26200, false, false),
            (SafetyLevel::Revisar, 26200, false, false),
        ] {
            let rule = gaming_rule(nivel, &["19045.6466"]);
            let id = rule.id.clone();
            let cat = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer)
                .unwrap()
                .with_rule(rule, build);
            let ok = |pr: &ProfileRule| cat.automatic_gate(pr, RunMode::User).is_ok();
            assert_eq!(ok(&ProfileRule::new(&id, None)), plain, "{nivel:?} {build}");
            assert_eq!(ok(&promoted(&id)), with_promotion, "{nivel:?} {build}");
        }
    }

    #[test]
    fn no_default_profile_has_gaming_rules_even_when_they_are_enabled() {
        let rule = gaming_rule(SafetyLevel::Seguro, &["19045.6466"]);
        let id = rule.id.clone();
        let cat = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer)
            .unwrap()
            .with_rule(rule, 19045);
        assert!(cat.is_schedulable(cat.get(&id).unwrap()));
        let weekly = CleanProfile::default_weekly();
        let quick = crate::background::quick_clean::quick_profile(
            &super::super::profile::ScheduledConfig::default(),
            &cat,
        );
        for p in [weekly, quick] {
            assert!(!p.reglas.is_empty());
            for r in &p.reglas {
                let rule = cat.get(&r.rule_id).unwrap();
                assert_ne!(rule.categoria, RuleCategory::Gaming, "{}", r.rule_id);
            }
        }
    }

    #[test]
    fn scheduled_rules_stay_out_of_the_manual_catalog() {
        let manual = DevRulesCatalog::load_embedded().unwrap();
        assert!(manual.rules.iter().all(|r| !r.id.starts_with("prog-")));
        let sched = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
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
        let mut cat = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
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
        let cat = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
        let temp = cat.get("sys-user-temp").unwrap();
        // A hand-edited file bypasses the editor's validation, not this.
        let pr = ProfileRule::new("sys-user-temp", Some(0));
        assert_eq!(cat.effective_age_hours(temp, &pr), Some(24));
        let pr = ProfileRule::new("sys-user-temp", None);
        assert_eq!(cat.effective_age_hours(temp, &pr), Some(24));
    }
}

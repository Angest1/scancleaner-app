//! "Limpieza rápida": the safe rules of the default profile, only after the user confirms.

use std::collections::HashSet;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

use crate::dev_cleaner::schema::SafetyLevel;
use crate::diagnostics;
use crate::elevation::is_elevated;
use crate::scheduled::profile::{CleanProfile, NotifyPolicy, ScheduledConfig, DEFAULT_PROFILE_ID};
use crate::scheduled::rules::ScheduledCatalog;
use crate::scheduled::{activation, session};

use super::lifecycle::Prompt;
use super::{index, toasts, transition, Background};

pub const PROFILE_ID: &str = "limpieza-rapida";
const MAX_TOKENS: usize = 16;

/// One-time keys of the toasts that can start a quick clean. They die with the process: a toast
/// left in the notification center, or a web page that opens the app's links, starts nothing.
#[derive(Default)]
pub struct Tokens(Mutex<HashSet<String>>);

impl Tokens {
    pub fn issue(&self) -> String {
        let token = uuid::Uuid::new_v4().simple().to_string();
        if let Ok(mut t) = self.0.lock() {
            if t.len() >= MAX_TOKENS {
                t.clear();
            }
            t.insert(token.clone());
        }
        token
    }

    pub fn redeem(&self, token: &str) -> bool {
        self.0.lock().is_ok_and(|mut t| t.remove(token))
    }
}

/// Only rules of the safe level that need no administrator; nothing promoted.
pub fn quick_profile(config: &ScheduledConfig, catalog: &ScheduledCatalog) -> CleanProfile {
    let mut profile = config
        .profile(DEFAULT_PROFILE_ID)
        .cloned()
        .unwrap_or_else(CleanProfile::default_weekly);
    profile.id = PROFILE_ID.to_string();
    profile.nombre = "[[quickClean.title]]".to_string();
    profile.activo = true;
    profile.pausado = false;
    profile.tarea_elevada = false;
    profile.notificacion = NotifyPolicy::Siempre;
    profile.reglas.retain_mut(|r| {
        r.promovida_en = None;
        catalog
            .get(&r.rule_id)
            .is_some_and(|d| d.nivel == SafetyLevel::Seguro && !d.precondiciones.requires_admin)
    });
    profile
}

fn load_profile() -> Result<(CleanProfile, ScheduledCatalog), String> {
    let catalog = ScheduledCatalog::load()?;
    let profile = quick_profile(&ScheduledConfig::load()?, &catalog);
    Ok((profile, catalog))
}

fn say(title: &str, line: &str) {
    toasts::show(&toasts::notice(title, line));
}

/// From the tray: estimates and asks. Deletes nothing.
pub fn request(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("quick-clean".to_string())
        .spawn(move || {
            index::ensure(&app);
            let bytes = load_profile()
                .and_then(|(profile, _)| session::preview(&app, &profile))
                .map(|e| e.estimated_bytes());
            match bytes {
                Ok(0) => say(
                    "[[quickClean.nothing.title]]",
                    "[[quickClean.nothing.body]]",
                ),
                Ok(bytes) => ask(&app, bytes),
                Err(e) => say("[[quickClean.failed]]", &e),
            }
            index::suspend_again(&app);
        });
}

fn ask(app: &AppHandle, bytes: u64) {
    let token = app.state::<Background>().quick_tokens.issue();
    // An elevated instance does not listen to other processes, so a toast could not answer it.
    if !is_elevated() && toasts::show(&toasts::confirm_quick_clean(bytes, &token)) {
        return;
    }
    transition(app, move |lc, shell| {
        lc.ask(shell, Prompt::QuickClean { bytes });
    });
}

/// The user confirmed.
pub fn start(app: &AppHandle) -> Result<(), String> {
    let (profile, catalog) = load_profile()?;
    if profile.reglas.is_empty() {
        return Err("[[errors.quickClean.noSafeRules]]".to_string());
    }
    if let Err(e) = activation::register() {
        diagnostics::log_warn(&e);
    }
    session::start_profile_run(app, profile, catalog, true)?
        .map(|_| ())
        .ok_or_else(|| "[[errors.cleaningInProgress]]".to_string())
}

pub fn start_from_toast(app: &AppHandle, token: &str) -> Result<(), String> {
    if !app.state::<Background>().quick_tokens.redeem(token) {
        return Err("[[errors.quickClean.expired]]".to_string());
    }
    start(app).inspect_err(|e| say("[[quickClean.notStarted]]", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduled::profile::ProfileRule;

    fn rule_with(
        catalog: &ScheduledCatalog,
        f: impl Fn(&crate::dev_cleaner::schema::DevRule) -> bool,
    ) -> String {
        catalog
            .rules()
            .find(|r| f(r))
            .expect("falta una regla de ese tipo en el catálogo")
            .id
            .clone()
    }

    #[test]
    fn keeps_only_safe_rules_that_need_no_administrator() {
        let catalog = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
        let review = rule_with(&catalog, |r| r.nivel == SafetyLevel::Revisar);
        let admin = rule_with(&catalog, |r| {
            r.nivel == SafetyLevel::Seguro && r.precondiciones.requires_admin
        });
        let mut base = CleanProfile::default_weekly();
        let mut promoted = ProfileRule::new(&review, None);
        promoted.promovida_en = Some("2026-01-01T00:00:00Z".to_string());
        base.reglas = vec![
            promoted,
            ProfileRule::new(&admin, None),
            ProfileRule::new("sys-user-temp", Some(48)),
            ProfileRule::new("no-existe", None),
        ];
        base.pausado = true;
        base.tarea_elevada = true;
        let config = ScheduledConfig {
            profiles: vec![base],
            ..ScheduledConfig::default()
        };
        let quick = quick_profile(&config, &catalog);
        let ids: Vec<_> = quick.reglas.iter().map(|r| r.rule_id.as_str()).collect();
        assert_eq!(ids, ["sys-user-temp"]);
        assert_eq!(quick.reglas[0].antiguedad_min_horas, Some(48));
        assert!(!quick.tarea_elevada && !quick.pausado);
        assert_eq!(quick.id, PROFILE_ID);
    }

    #[test]
    fn without_a_stored_profile_it_uses_the_default_one() {
        let catalog = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
        let quick = quick_profile(&ScheduledConfig::default(), &catalog);
        assert!(!quick.reglas.is_empty());
        assert!(quick
            .reglas
            .iter()
            .all(|r| catalog.get(&r.rule_id).unwrap().nivel == SafetyLevel::Seguro));
    }

    #[test]
    fn a_toast_starts_one_cleanup_at_most() {
        let tokens = Tokens::default();
        let token = tokens.issue();
        assert!(!tokens.redeem("otro"));
        assert!(tokens.redeem(&token));
        assert!(!tokens.redeem(&token));
        let first = tokens.issue();
        for _ in 0..MAX_TOKENS {
            tokens.issue();
        }
        assert!(!tokens.redeem(&first), "los antiguos caducan");
    }
}

//! Pausing every scheduled cleanup from the tray, and what it says about the next one.

use chrono::{DateTime, Local};
use std::path::Path;

use crate::i18n;
use crate::scheduled::profile::ScheduledConfig;
use crate::scheduled::tasks::{task_statuses, user_task_name, RegisteredTask, TaskBackend};

use super::tray_model::Schedule;

/// Same steps as the pause button of a toast. Elevated tasks check the pause when they start.
pub fn set_paused_all(path: &Path, backend: &dyn TaskBackend, paused: bool) -> Result<(), String> {
    let mut config = ScheduledConfig::load_from(path)?;
    config.set_paused_all(paused);
    config.save_to(path)?;
    let mut failed = None;
    for p in config.profiles.iter().filter(|p| p.activo) {
        if let Err(e) = backend.set_enabled(&user_task_name(&p.id), !paused) {
            failed = Some(e);
        }
    }
    failed.map_or(Ok(()), Err)
}

/// The Task Scheduler says when; nothing is computed here.
pub fn describe(config: &ScheduledConfig, registered: &[RegisteredTask]) -> Schedule {
    let active: Vec<_> = config.profiles.iter().filter(|p| p.activo).collect();
    if !config.enabled || active.is_empty() {
        return Schedule::Off;
    }
    if active.iter().all(|p| p.pausado) {
        return Schedule::Paused;
    }
    let next = task_statuses(config, registered)
        .into_iter()
        .filter_map(|t| DateTime::parse_from_rfc3339(&t.next_run?).ok())
        .min();
    Schedule::On(next.map(|d| i18n::format_date_time(i18n::current(), d.with_timezone(&Local))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduled::profile::CleanProfile;
    use crate::scheduled::tasks::TaskSpec;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Vec<(String, bool)>>);

    impl TaskBackend for Fake {
        fn list(&self) -> Result<Vec<RegisteredTask>, String> {
            Ok(Vec::new())
        }
        fn register(&self, _: &TaskSpec) -> Result<(), String> {
            panic!("pausar no registra tareas")
        }
        fn set_enabled(&self, name: &str, enabled: bool) -> Result<(), String> {
            self.0.lock().unwrap().push((name.to_string(), enabled));
            Ok(())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            panic!("pausar no elimina tareas")
        }
        fn remove_folder(&self) -> Result<(), String> {
            panic!("pausar no elimina tareas")
        }
    }

    fn config() -> ScheduledConfig {
        ScheduledConfig {
            enabled: true,
            profiles: vec![CleanProfile::default_weekly()],
            ..ScheduledConfig::default()
        }
    }

    fn task(next: Option<&str>, enabled: bool) -> RegisteredTask {
        RegisteredTask {
            name: user_task_name(&CleanProfile::default_weekly().id),
            exe: "x".into(),
            arguments: String::new(),
            enabled,
            next_run: next.map(str::to_string),
            last_run: None,
            last_result: None,
        }
    }

    #[test]
    fn pausing_and_resuming_changes_the_profiles_and_their_tasks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scheduled.json");
        config().save_to(&path).unwrap();
        let name = user_task_name(&CleanProfile::default_weekly().id);
        let fake = Fake::default();
        for paused in [true, false] {
            set_paused_all(&path, &fake, paused).unwrap();
            let saved = ScheduledConfig::load_from(&path).unwrap();
            assert_eq!(saved.profiles[0].pausado, paused);
            assert_eq!(fake.0.lock().unwrap().pop(), Some((name.clone(), !paused)));
        }
    }

    #[test]
    fn describes_what_the_task_scheduler_says() {
        let mut c = config();
        let when = "2026-12-01T13:00:00-05:00";
        let local = DateTime::parse_from_rfc3339(when)
            .unwrap()
            .with_timezone(&Local);
        let expected = i18n::format_date_time(i18n::current(), local);
        assert_eq!(
            describe(&c, &[task(Some(when), true)]),
            Schedule::On(Some(expected))
        );
        assert_eq!(describe(&c, &[task(None, true)]), Schedule::On(None));
        assert_eq!(describe(&c, &[]), Schedule::On(None));
        c.profiles[0].pausado = true;
        assert_eq!(describe(&c, &[task(Some(when), false)]), Schedule::Paused);
        c.enabled = false;
        assert_eq!(describe(&c, &[]), Schedule::Off);
    }
}

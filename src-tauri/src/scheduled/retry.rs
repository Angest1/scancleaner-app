//! Tries a postponed run again with a task of a single use. `RestartOnFailure` is not enough: it
//! did not restart a task that ended with the "postponed" exit code (tried on Windows 10 19045).

use chrono::{Duration, NaiveDateTime};
use std::path::Path;

use super::profile::CleanProfile;
use super::runner::RunOutcome;
use super::tasks::{retry_task, retry_task_name, TaskBackend};

/// A retry the computer was off for still starts later, but not days later.
const EXPIRES_AFTER_HOURS: i64 = 24;

/// What the retry task needs to know besides the profile.
pub struct Owner<'a> {
    pub exe: &'a Path,
    pub user_sid: &'a str,
}

/// Called when a scheduled run ends. `attempt` is 0 for the scheduled run itself and counts the
/// retries after it. Returns the attempt that was registered.
pub fn after_run(
    profile: &CleanProfile,
    outcome: RunOutcome,
    attempt: u8,
    owner: &Owner,
    backend: &dyn TaskBackend,
    now: NaiveDateTime,
) -> Result<Option<u8>, String> {
    match outcome {
        RunOutcome::Pospuesta if attempt < profile.condiciones.reintentos_max => {
            let next = attempt + 1;
            let at = now + Duration::minutes(i64::from(profile.condiciones.reintento_min));
            let expires = at + Duration::hours(EXPIRES_AFTER_HOURS);
            backend.register(&retry_task(
                profile,
                owner.exe,
                owner.user_sid,
                next,
                at,
                expires,
            ))?;
            Ok(Some(next))
        }
        // Done by the scheduled run: an older retry has nothing left to do. A retry never deletes
        // itself while it runs, it expires.
        RunOutcome::Exito | RunOutcome::Parcial | RunOutcome::Error if attempt == 0 => {
            backend.delete(&retry_task_name(&profile.id))?;
            Ok(None)
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tasks::{RegisteredTask, TaskSpec};
    use super::*;
    use std::sync::Mutex;

    /// Task Scheduler that only remembers what it was asked.
    #[derive(Default)]
    struct FakeScheduler {
        registered: Mutex<Vec<TaskSpec>>,
        deleted: Mutex<Vec<String>>,
    }

    impl TaskBackend for FakeScheduler {
        fn list(&self) -> Result<Vec<RegisteredTask>, String> {
            panic!("el reintento no lista tareas");
        }
        fn register(&self, spec: &TaskSpec) -> Result<(), String> {
            self.registered.lock().unwrap().push(spec.clone());
            Ok(())
        }
        fn set_enabled(&self, _: &str, _: bool) -> Result<(), String> {
            panic!("el reintento no activa tareas");
        }
        fn delete(&self, name: &str) -> Result<(), String> {
            self.deleted.lock().unwrap().push(name.to_string());
            Ok(())
        }
        fn remove_folder(&self) -> Result<(), String> {
            panic!("el reintento no borra la carpeta");
        }
    }

    const EXE: &str = r"D:\ScanCleaner.exe";

    fn now() -> NaiveDateTime {
        NaiveDateTime::parse_from_str("2026-11-30T13:00:00", "%Y-%m-%dT%H:%M:%S").unwrap()
    }

    fn run(
        s: &FakeScheduler,
        p: &CleanProfile,
        outcome: RunOutcome,
        attempt: u8,
    ) -> Result<Option<u8>, String> {
        let owner = Owner {
            exe: Path::new(EXE),
            user_sid: "S-1-5-21-1",
        };
        after_run(p, outcome, attempt, &owner, s, now())
    }

    #[test]
    fn a_postponed_run_is_tried_again_in_thirty_minutes_up_to_four_times() {
        let s = FakeScheduler::default();
        let p = CleanProfile::default_weekly();
        let next: Vec<Option<u8>> = (0..=4)
            .map(|a| run(&s, &p, RunOutcome::Pospuesta, a).unwrap())
            .collect();
        assert_eq!(next, [Some(1), Some(2), Some(3), Some(4), None]);

        let tasks = s.registered.lock().unwrap();
        assert_eq!(tasks.len(), 4);
        let first = &tasks[0];
        let once = first.run_once.as_ref().unwrap();
        assert_eq!(once.at.to_string(), "2026-11-30 13:30:00");
        assert_eq!(once.expires.to_string(), "2026-12-01 13:30:00");
        assert_eq!(first.name, "retry.mantenimiento-semanal");
        assert_eq!(
            first.arguments,
            "--scheduled-clean --profile mantenimiento-semanal --retry 1"
        );
        // Same conditions as the scheduled task, and never elevated.
        assert!(first.run_only_if_idle && first.disallow_start_if_on_batteries);
        assert!(!first.highest_privileges && first.sddl.is_none());
        assert!(s.deleted.lock().unwrap().is_empty());
    }

    #[test]
    fn the_profile_sets_the_wait_and_can_turn_retries_off() {
        let s = FakeScheduler::default();
        let mut p = CleanProfile::default_weekly();
        p.condiciones.reintento_min = 90;
        p.condiciones.reintentos_max = 1;
        assert_eq!(run(&s, &p, RunOutcome::Pospuesta, 0), Ok(Some(1)));
        assert_eq!(run(&s, &p, RunOutcome::Pospuesta, 1), Ok(None));
        p.condiciones.reintentos_max = 0;
        assert_eq!(run(&s, &p, RunOutcome::Pospuesta, 0), Ok(None));
        let tasks = s.registered.lock().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks[0].run_once.as_ref().unwrap().at.to_string(),
            "2026-11-30 14:30:00"
        );
    }

    #[test]
    fn only_a_postponed_run_is_tried_again() {
        let s = FakeScheduler::default();
        let p = CleanProfile::default_weekly();
        for outcome in [
            RunOutcome::Exito,
            RunOutcome::Parcial,
            RunOutcome::Error,
            RunOutcome::Omitida,
            RunOutcome::Interrumpida,
        ] {
            for attempt in [0, 1] {
                assert_eq!(run(&s, &p, outcome, attempt), Ok(None), "{outcome:?}");
            }
        }
        assert!(s.registered.lock().unwrap().is_empty());
        // Only the scheduled run that did its work drops the older retry: not one that stepped
        // aside for the retry itself, and not the retry.
        assert_eq!(
            *s.deleted.lock().unwrap(),
            ["retry.mantenimiento-semanal"; 3]
        );
    }
}

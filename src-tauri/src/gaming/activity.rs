//! Is a game (or anything else full screen) running right now?

use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};

use crate::dev_cleaner::process::{CommandOutput, CommandRunner};

/// Name the gaming rules list in `blockingProcesses`; `GameAwareRunner` reports it.
pub const GAME_RUNNING: &str = "[[gaming.running]]";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameActivity {
    pub en_juego: bool,
}

pub trait ActivityProbe: Send + Sync {
    /// `None` when Windows did not answer.
    fn notification_state(&self) -> Option<QUERY_USER_NOTIFICATION_STATE>;
}

pub struct WinActivity;

impl ActivityProbe for WinActivity {
    fn notification_state(&self) -> Option<QUERY_USER_NOTIFICATION_STATE> {
        unsafe { SHQueryUserNotificationState() }.ok()
    }
}

pub fn current(probe: &dyn ActivityProbe) -> GameActivity {
    GameActivity {
        en_juego: probe.notification_state().is_some_and(|s| {
            s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE
        }),
    }
}

/// Adds "a game is running" to the process list, so the existing pipeline treats it as one more
/// blocking process, both when planning and when asking again.
pub struct GameAwareRunner<'a> {
    pub inner: &'a dyn CommandRunner,
    pub probe: &'a dyn ActivityProbe,
}

impl CommandRunner for GameAwareRunner<'_> {
    fn run(
        &self,
        program: &str,
        args: &[&str],
        cwd: Option<&Path>,
        timeout: Duration,
    ) -> CommandOutput {
        self.inner.run(program, args, cwd, timeout)
    }

    fn running_processes(&self) -> HashSet<String> {
        let mut names = self.inner.running_processes();
        if current(self.probe).en_juego {
            names.insert(GAME_RUNNING.to_string());
        }
        names
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use windows::Win32::UI::Shell::{
        QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_NOT_PRESENT, QUNS_QUIET_TIME,
    };

    pub struct Fixed(pub Option<QUERY_USER_NOTIFICATION_STATE>);

    impl ActivityProbe for Fixed {
        fn notification_state(&self) -> Option<QUERY_USER_NOTIFICATION_STATE> {
            self.0
        }
    }

    pub struct NoProcesses;

    impl CommandRunner for NoProcesses {
        fn run(&self, _: &str, _: &[&str], _: Option<&Path>, _: Duration) -> CommandOutput {
            panic!("gaming tests never launch anything");
        }
        fn running_processes(&self) -> HashSet<String> {
            HashSet::new()
        }
    }

    #[test]
    fn full_screen_busy_and_presentation_count_as_a_game() {
        for s in [
            QUNS_BUSY,
            QUNS_RUNNING_D3D_FULL_SCREEN,
            QUNS_PRESENTATION_MODE,
        ] {
            assert!(current(&Fixed(Some(s))).en_juego, "{s:?}");
        }
        for s in [
            QUNS_NOT_PRESENT,
            QUNS_ACCEPTS_NOTIFICATIONS,
            QUNS_QUIET_TIME,
            QUNS_APP,
        ] {
            assert!(!current(&Fixed(Some(s))).en_juego, "{s:?}");
        }
        assert!(!current(&Fixed(None)).en_juego);
    }

    #[test]
    fn a_running_game_shows_up_as_a_blocking_process() {
        let game = Fixed(Some(QUNS_RUNNING_D3D_FULL_SCREEN));
        let idle = Fixed(Some(QUNS_ACCEPTS_NOTIFICATIONS));
        let names = |probe: &dyn ActivityProbe| {
            GameAwareRunner {
                inner: &NoProcesses,
                probe,
            }
            .running_processes()
        };
        assert!(names(&game).contains(GAME_RUNNING));
        assert!(names(&idle).is_empty());
    }
}

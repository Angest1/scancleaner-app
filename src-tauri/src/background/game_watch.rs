//! In the tray and with a game running, the app stays out of the way.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::gaming::activity::{self, ActivityProbe, WinActivity};

use super::lifecycle::Shell;
use super::shell::WinShell;
use super::Background;

/// The reconcile worker asks many times per second.
const ASK_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct GameWatch {
    last: Mutex<Option<(Instant, bool)>>,
}

impl GameWatch {
    fn in_game(&self, probe: &dyn ActivityProbe, now: Instant) -> bool {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *last {
            Some((at, value)) if now.saturating_duration_since(at) < ASK_EVERY => value,
            _ => {
                let value = activity::current(probe).en_juego;
                *last = Some((now, value));
                value
            }
        }
    }
}

/// No window to keep up to date, and a game running.
pub fn quiet(app: &AppHandle) -> bool {
    !WinShell(app.clone()).has_window()
        && app
            .state::<Background>()
            .game
            .in_game(&WinActivity, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gaming::activity::tests::Fixed;
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_RUNNING_D3D_FULL_SCREEN};

    #[test]
    fn the_answer_is_reused_for_a_few_seconds_and_then_asked_again() {
        let game = Fixed(Some(QUNS_RUNNING_D3D_FULL_SCREEN));
        let desktop = Fixed(Some(QUNS_ACCEPTS_NOTIFICATIONS));
        let watch = GameWatch::default();
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        assert!(watch.in_game(&game, at(0)));
        assert!(watch.in_game(&desktop, at(4)), "respuesta reutilizada");
        assert!(!watch.in_game(&desktop, at(5)));
        assert!(!watch.in_game(&game, at(9)));
        assert!(watch.in_game(&game, at(10)));
    }
}

//! End of the process: "Salir", sign-out, shutdown and elevation.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::deletion::queue::DeletionJobPhase;
use crate::deletion::stop_signal;
use crate::state::AppState;

use super::lifecycle::{exit_sequence, ExitSteps};
use super::{index, tray, Background};

/// Saving when the user leaves; a snapshot is replaced in one step, so giving up is safe.
const SAVE_REQUESTED: Duration = Duration::from_secs(15);
/// Windows gives a closing session about five seconds.
const SAVE_SESSION_END: Duration = Duration::from_secs(3);
const TRACKING_MAX: Duration = Duration::from_secs(1);
/// An Explorer that does not answer must not hold the exit.
const ICON_MAX: Duration = Duration::from_millis(500);
const DELEGATED_MAX: Duration = Duration::from_secs(6);
const DRAIN_MAX: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct ExitState {
    started: AtomicBool,
    done: AtomicBool,
    /// Runs a scheduled process is waiting for.
    delegated: Mutex<HashSet<String>>,
}

impl ExitState {
    pub fn delegated(&self, run_id: &str) {
        if let Ok(mut d) = self.delegated.lock() {
            d.insert(run_id.to_string());
        }
    }

    /// The scheduled process knows how it ended.
    pub fn delivered(&self, run_id: &str) {
        if let Ok(mut d) = self.delegated.lock() {
            d.remove(run_id);
        }
    }

    fn waiting(&self) -> bool {
        self.delegated.lock().is_ok_and(|d| !d.is_empty())
    }
}

/// Gives up waiting after `max`; the work may go on until the process ends.
fn bounded(max: Duration, work: impl FnOnce() + Send + 'static) {
    let (done, finished) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("exit-step".to_string())
        .spawn(move || {
            work();
            let _ = done.send(());
        });
    if spawned.is_ok() {
        let _ = finished.recv_timeout(max);
    }
}

fn wait_while(max: Duration, busy: impl Fn() -> bool) {
    let deadline = Instant::now() + max;
    while busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn remove_icon(app: &AppHandle) {
    let app = app.clone();
    bounded(ICON_MAX, move || tray::remove(&app));
}

struct WinExit {
    app: AppHandle,
    save_max: Duration,
}

impl ExitSteps for WinExit {
    fn stop_deletions(&self) {
        // Another item must not start; the current file is always finished.
        stop_signal::request();
        let jobs = &self.app.state::<AppState>().deletion_jobs;
        for job in jobs.list_jobs() {
            if matches!(
                job.phase,
                DeletionJobPhase::Queued
                    | DeletionJobPhase::Staging
                    | DeletionJobPhase::DeletingBackground
            ) {
                jobs.cancel_job(&job.job_id);
            }
        }
    }

    fn stop_tracking(&self) {
        let state = self.app.state::<AppState>();
        if let Ok(scan) = state.cancel_flag.lock() {
            if let Some(flag) = scan.as_ref() {
                flag.store(true, Ordering::Relaxed);
            }
        }
        self.app.state::<Background>().index.set_suspended(true);
        let app = self.app.clone();
        bounded(TRACKING_MAX, move || {
            if let Ok(mut w) = app.state::<AppState>().watchers.lock() {
                w.clear();
            };
        });
    }

    fn save_index(&self) {
        let revision = self
            .app
            .state::<AppState>()
            .sync_status
            .lock()
            .map(|s| s.revision)
            .unwrap_or(0);
        // Nothing changed since it was loaded: closing must be instant.
        if revision == 0 && !self.app.state::<Background>().activity.any() {
            return;
        }
        let app = self.app.clone();
        bounded(self.save_max, move || index::save(&app));
    }

    fn remove_tray(&self) {
        remove_icon(&self.app);
    }
}

fn run(app: &AppHandle, save_max: Duration) {
    let state = &app.state::<Background>().exit;
    if state.started.swap(true, Ordering::SeqCst) {
        wait_while(SAVE_SESSION_END, || !state.done.load(Ordering::SeqCst));
        remove_icon(app);
        return;
    }
    exit_sequence(&WinExit {
        app: app.clone(),
        save_max,
    });
    state.done.store(true, Ordering::SeqCst);
}

/// "Salir": the window disappears at once and the rest happens behind.
pub fn leave(app: &AppHandle) {
    let worker = app.clone();
    let work = move || {
        if let Some(w) = worker.get_webview_window("main") {
            let _ = w.hide();
        }
        let state = worker.state::<Background>();
        wait_while(DELEGATED_MAX, || state.exit.waiting());
        if state.activity.any() && !state.index.suspended() {
            wait_while(DRAIN_MAX, || index::pending(&worker) > 0);
        }
        run(&worker, SAVE_REQUESTED);
        worker.exit(0);
    };
    if std::thread::Builder::new()
        .name("app-exit".to_string())
        .spawn(work)
        .is_err()
    {
        app.exit(0);
    }
}

/// Last chance, on the main thread: also how a session ends. Shows nothing and never waits long.
pub fn finalize(app: &AppHandle) {
    run(app, SAVE_SESSION_END);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stuck_step_does_not_block_the_shutdown() {
        let t = Instant::now();
        bounded(Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_secs(30));
        });
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_step_that_ends_is_not_waited_for_longer() {
        let t = Instant::now();
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        bounded(Duration::from_secs(30), move || {
            flag.store(true, Ordering::SeqCst);
        });
        assert!(done.load(Ordering::SeqCst));
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_delegated_run_is_awaited_until_its_process_knows_the_result() {
        let state = ExitState::default();
        assert!(!state.waiting());
        state.delegated("r1");
        assert!(state.waiting());
        state.delivered("r1");
        assert!(!state.waiting());
    }

    #[test]
    fn a_closing_session_gets_less_than_windows_allows() {
        assert!(TRACKING_MAX + SAVE_SESSION_END + ICON_MAX < Duration::from_secs(5));
    }
}

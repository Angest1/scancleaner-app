//! Background mode: tray, window life cycle, start with Windows, space alerts and exit. It has no
//! cleaning timers: only the Task Scheduler decides when a scheduled cleanup runs.

pub mod activity;
pub mod alerts;
pub mod autostart;
pub mod exit;
pub mod explorer_menu;
pub mod game_watch;
pub mod icons;
pub mod index;
pub mod instance;
pub mod lifecycle;
pub mod low_space;
pub mod quick_clean;
pub mod schedule;
pub mod shell;
pub mod store;
pub mod toasts;
pub mod tray;
pub mod tray_model;
pub mod tray_owner;

use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Manager};

use crate::diagnostics;
use crate::state::AppState;

use activity::{Activity, IndexGate};
use lifecycle::Lifecycle;
use shell::WinShell;
use store::{store_path, Store};

/// Managed by Tauri next to `AppState`.
pub struct Background {
    pub lifecycle: Lifecycle,
    pub activity: Arc<Activity>,
    pub index: Arc<IndexGate>,
    /// Held while the index is loaded or dropped.
    pub index_change: Mutex<()>,
    pub tray: tray::TrayState,
    pub quick_tokens: quick_clean::Tokens,
    pub estimates: alerts::EstimateCache,
    pub exit: exit::ExitState,
    pub game: game_watch::GameWatch,
    pub window_created: Mutex<Option<Instant>>,
    pub store: Mutex<Store>,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            lifecycle: Lifecycle::default(),
            activity: Arc::default(),
            index: Arc::default(),
            index_change: Mutex::default(),
            tray: tray::TrayState::default(),
            quick_tokens: quick_clean::Tokens::default(),
            estimates: alerts::EstimateCache::default(),
            exit: exit::ExitState::default(),
            game: game_watch::GameWatch::default(),
            window_created: Mutex::default(),
            store: Mutex::new(Store::load_from(&store_path())),
        }
    }
}

impl Background {
    /// Changes what is remembered and saves it.
    pub fn update_store<T>(&self, f: impl FnOnce(&mut Store) -> T) -> T {
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let out = f(&mut store);
        if let Err(e) = store.save_to(&store_path()) {
            diagnostics::log_warn(&format!("Could not save background.json: {e}"));
        }
        out
    }
}

/// Runs a transition outside the caller's thread: windows can be neither created nor awaited
/// from the main one.
pub fn transition(app: &AppHandle, f: impl FnOnce(&Lifecycle, &WinShell) + Send + 'static) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("window-transition".to_string())
        .spawn(move || {
            let shell = WinShell(app.clone());
            f(&app.state::<Background>().lifecycle, &shell);
        });
    if let Err(e) = spawned {
        diagnostics::log_warn(&format!("Window transition not started: {e}"));
    }
}

pub fn show_window(app: &AppHandle) {
    transition(app, |lc, shell| lc.show(shell));
}

pub fn open_page(app: &AppHandle, page: &str) {
    let page = page.to_string();
    transition(app, move |lc, shell| lc.open_page(shell, &page));
}

/// Only looks at the folder: nothing is cleaned or elevated from here.
pub fn open_folder(app: &AppHandle, folder: String) {
    transition(app, move |lc, shell| {
        if std::path::Path::new(&folder).is_dir() {
            lc.open_folder(shell, &folder);
        } else {
            lc.show(shell);
        }
    });
}

/// After the app is built: tray, exit when idle, and the window or its absence.
pub fn start(app: &AppHandle, in_tray: bool) {
    let state = app.state::<Background>();
    let idle_app = app.clone();
    state.activity.set_on_idle(move || {
        transition(&idle_app, |lc, shell| {
            lc.idle(shell);
            index::suspend_again(&shell.0);
        });
    });
    repair_autostart(app);
    explorer_menu::on_start(app);
    tray::install(app);
    tray::start_ticker(app);
    if crate::elevation::is_elevated() {
        let shown = app.clone();
        if let Err(e) = instance::listen_show(move || show_window(&shown)) {
            diagnostics::log_warn(&format!("Requests between instances not available: {e}"));
        }
    }
    if in_tray {
        transition(app, |lc, shell| {
            lc.start_in_tray(shell);
            if !shell.0.state::<Background>().index.suspended() {
                index::ensure(&shell.0);
            }
        });
    }
}

fn repair_autostart(app: &AppHandle) {
    // A development build must not take over the entry of the installed app.
    if cfg!(debug_assertions) {
        return;
    }
    let state = app.state::<AppState>();
    let enabled = state
        .settings
        .read()
        .map(|s| s.start_with_windows_tray)
        .unwrap_or(false);
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    match autostart::repair(&autostart::HkcuRun, enabled, &exe) {
        Ok(autostart::Repair::TurnedOff) => {
            if let Ok(mut s) = state.settings.write() {
                s.start_with_windows_tray = false;
                let _ = s.save();
            }
        }
        Ok(autostart::Repair::Rewritten) => {
            diagnostics::log_info("Start with Windows: entry updated.");
        }
        Ok(autostart::Repair::Nothing) => {}
        Err(e) => diagnostics::log_warn(&e),
    }
}

#[cfg(test)]
mod tests {
    /// The Task Scheduler is the only source of schedules: the only cleanup this module can start
    /// is the one the user confirms, and no thread or timer of the tray starts it.
    #[test]
    fn nothing_here_starts_scheduled_cleanups() {
        let sources = [
            ("activity.rs", include_str!("activity.rs")),
            ("alerts.rs", include_str!("alerts.rs")),
            ("exit.rs", include_str!("exit.rs")),
            ("game_watch.rs", include_str!("game_watch.rs")),
            ("index.rs", include_str!("index.rs")),
            ("lifecycle.rs", include_str!("lifecycle.rs")),
            ("quick_clean.rs", include_str!("quick_clean.rs")),
            ("schedule.rs", include_str!("schedule.rs")),
            ("shell.rs", include_str!("shell.rs")),
            ("toasts.rs", include_str!("toasts.rs")),
            ("tray.rs", include_str!("tray.rs")),
            ("tray_model.rs", include_str!("tray_model.rs")),
        ];
        for (name, text) in sources {
            assert!(!text.contains("start_run("), "{name}");
            let starts = text.matches("start_profile_run(").count();
            assert_eq!(starts, usize::from(name == "quick_clean.rs"), "{name}");
            let confirmed = text.matches("quick_clean::start(").count();
            assert_eq!(confirmed, 0, "{name}");
        }
    }
}

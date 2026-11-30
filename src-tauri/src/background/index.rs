//! The index in memory: loaded without a window, dropped in the tray if the user asked for it.

use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::diagnostics;
use crate::index::default_index_dir;
use crate::index::snapshot::save_volume_snapshot;
use crate::state::AppState;

use super::lifecycle::Shell;
use super::shell::WinShell;
use super::Background;

/// A first scan without any previous index can take minutes.
const LOAD_MAX: Duration = Duration::from_secs(60 * 60);
const DRAIN_MAX: Duration = Duration::from_secs(60);

pub fn in_memory(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .volumes
        .read()
        .is_ok_and(|v| !v.is_empty())
}

/// `ready`, `loading` or `none`, for a window that has just been created.
pub fn status(app: &AppHandle) -> &'static str {
    if in_memory(app) {
        "ready"
    } else if app.state::<Background>().index.is_loading() {
        "loading"
    } else {
        "none"
    }
}

pub fn wait(app: &AppHandle) {
    app.state::<Background>()
        .index
        .wait_loaded(|| in_memory(app), LOAD_MAX);
}

/// Loads the index the way a window does, and waits.
pub fn ensure(app: &AppHandle) {
    let state = app.state::<Background>();
    let _one = state.index_change.lock();
    state.index.set_suspended(false);
    if in_memory(app) {
        return;
    }
    if state.index.is_loading() {
        return wait(app);
    }
    let loaded = tauri::async_runtime::block_on(crate::commands::cmd_bootstrap_startup(
        Channel::new(|_| Ok(())),
        app.clone(),
        app.state::<AppState>(),
    ));
    if let Err(e) = loaded {
        diagnostics::log_warn(&format!("Índice en segundo plano: {e}"));
    }
}

pub fn save(app: &AppHandle) {
    for slot in app.state::<AppState>().all_available_volume_slots() {
        if let Ok(g) = slot.read() {
            if let Err(e) = save_volume_snapshot(&g.tree, &default_index_dir()) {
                diagnostics::log_warn(&format!("No se pudo guardar el índice: {e}"));
            }
        }
    }
}

/// Stops following the disk and frees the index once nobody is using it.
pub fn suspend(app: &AppHandle) {
    app.state::<Background>().index.set_suspended(true);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("index-suspend".to_string())
        .spawn(move || {
            let background = app.state::<Background>();
            if !background.index.wait_quiet() {
                return;
            }
            let _one = background.index_change.lock();
            if !background.index.suspended() || background.activity.cleaning() {
                return;
            }
            let state = app.state::<AppState>();
            let watchers = state
                .watchers
                .lock()
                .map(|mut w| std::mem::take(&mut *w))
                .unwrap_or_default();
            drop(watchers);
            save(&app);
            if let Ok(mut v) = state.volumes.write() {
                v.clear();
            }
            if let Ok(mut b) = state.active_breakdown.lock() {
                *b = None;
            }
            if let Ok(mut a) = state.apps_cache.lock() {
                *a = None;
            };
        });
}

pub fn resume(app: &AppHandle) {
    let state = app.state::<Background>();
    state.index.set_suspended(false);
    // Waits for a drop that was already under way.
    drop(state.index_change.lock());
}

/// After a cleanup that loaded the index in the tray: what it touched is reconciled first.
pub fn suspend_again(app: &AppHandle) {
    let shell = WinShell(app.clone());
    let wanted = || {
        !shell.has_window()
            && !shell.cleaning()
            && !shell.settings().keep_index_in_background
            && in_memory(app)
    };
    let deadline = Instant::now() + DRAIN_MAX;
    while wanted() {
        if pending(app) == 0 || Instant::now() >= deadline {
            return suspend(app);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub fn pending(app: &AppHandle) -> usize {
    app.state::<AppState>()
        .reconcile_queue
        .lock()
        .map(|q| q.pending_count())
        .unwrap_or(0)
}

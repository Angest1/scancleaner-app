//! The language of the window, the tray and the scheduled tasks.

use tauri::{AppHandle, Manager};

use crate::background::{explorer_menu, tray};
use crate::diagnostics::log_warn;
use crate::i18n;
use crate::scheduled::profile::ScheduledConfig;
use crate::scheduled::session::{self, ScheduledState};

/// Language in use: the window asks for it before painting anything.
#[tauri::command]
pub fn cmd_get_language() -> String {
    i18n::current().to_string()
}

/// Applies the choice without restarting.
pub fn apply(app: &AppHandle, setting: &str) {
    let before = i18n::current();
    if i18n::set_language(setting) == before {
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_title(&crate::t!("app.windowTitle"));
    }
    tray::refresh(app);
    explorer_menu::on_language();
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("task-descriptions".to_string())
        .spawn(move || {
            if let Err(e) = rewrite_tasks(&app) {
                log_warn(&format!("Task descriptions not translated: {e}"));
            }
        });
}

/// Elevated tasks need UAC: theirs change when they are created again.
fn rewrite_tasks(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<ScheduledState>();
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    let config = ScheduledConfig::load()?;
    if config.enabled {
        session::sync_now(&config, true)?;
    }
    Ok(())
}

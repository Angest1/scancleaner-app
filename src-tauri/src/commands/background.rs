//! What the window asks about the background mode, and its answers.

use tauri::{AppHandle, State};

use crate::apps::open_uri;
use crate::background::autostart::{self, AutostartStatus, HkcuRun};
use crate::background::lifecycle::{QuitChoice, WindowRequest};
use crate::background::{index, quick_clean, transition, Background};

/// Question or page the window has to show, once.
#[tauri::command]
pub fn cmd_background_take_request(state: State<'_, Background>) -> WindowRequest {
    state.lifecycle.take_request()
}

#[tauri::command]
pub fn cmd_background_close_choice(to_tray: bool, remember: bool, app: AppHandle) {
    transition(&app, move |lc, shell| {
        lc.close_choice(shell, to_tray, remember);
    });
}

/// `wait`, `stop` or anything else to cancel.
#[tauri::command]
pub fn cmd_background_quit_choice(choice: String, app: AppHandle) {
    let choice = match choice.as_str() {
        "wait" => QuitChoice::Wait,
        "stop" => QuitChoice::StopAfterItem,
        _ => QuitChoice::Cancel,
    };
    transition(&app, move |lc, shell| lc.quit_choice(shell, choice));
}

/// The user confirmed the quick clean in the window.
#[tauri::command]
pub async fn cmd_background_quick_clean(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || quick_clean::start(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Waits for an index that is being loaded without a window; returns its state.
#[tauri::command]
pub async fn cmd_background_wait_index(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        index::wait(&app);
        index::status(&app).to_string()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn cmd_autostart_status() -> Result<AutostartStatus, String> {
    tauri::async_runtime::spawn_blocking(|| autostart::status(&HkcuRun))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_open_startup_apps() -> Result<(), String> {
    open_uri("ms-settings:startupapps")
}

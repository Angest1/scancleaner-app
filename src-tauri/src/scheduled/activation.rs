//! Per-user registration that toasts need: the app's notification identity and the
//! `scancleaner:` links of their buttons. Removed when the feature is turned off.

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};

use crate::service::security::wide;
use crate::startup::{PAUSE_URI_PREFIX, RUN_URI_PREFIX};

use super::delegate::{app_is_open, send_to_app, AppRequest};
use super::profile::ScheduledConfig;
use super::tasks::{user_task_name, TaskBackend};
use super::tasks_com::ComTaskBackend;

pub const AUMID: &str = "ScanCleaner.Desktop";
const AUMID_KEY: &str = r"Software\Classes\AppUserModelId\ScanCleaner.Desktop";
const PROTOCOL_KEY: &str = r"Software\Classes\scancleaner";

pub fn run_uri(run_id: &str) -> String {
    format!("{RUN_URI_PREFIX}{run_id}")
}

pub fn pause_uri(token: &str) -> String {
    format!("{PAUSE_URI_PREFIX}{token}")
}

fn set_value(key: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    let key_w = wide(key);
    let name_w = name.map(wide);
    let value_w = wide(value);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            name_w
                .as_ref()
                .map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            REG_SZ.0,
            Some(value_w.as_ptr().cast()),
            (value_w.len() * 2) as u32,
        )
    }
    .ok()
    .map_err(|e| format!("No se pudo registrar la notificación: {}", e.message()))
}

pub fn register() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    set_value(AUMID_KEY, Some("DisplayName"), "ScanCleaner")?;
    set_value(PROTOCOL_KEY, None, "URL:ScanCleaner")?;
    set_value(PROTOCOL_KEY, Some("URL Protocol"), "")?;
    set_value(
        &format!(r"{PROTOCOL_KEY}\shell\open\command"),
        None,
        &format!("\"{}\" \"%1\"", exe.display()),
    )
}

pub fn unregister() -> Result<(), String> {
    for key in [AUMID_KEY, PROTOCOL_KEY] {
        let w = wide(key);
        let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(w.as_ptr())) };
        if code.is_err() && code != ERROR_FILE_NOT_FOUND {
            return Err(format!("No se pudo eliminar HKCU\\{key}: {code:?}"));
        }
    }
    Ok(())
}

/// "Pausar limpiezas programadas" of a toast. Does nothing without the right token.
pub fn pause_from_toast(token: &str) -> i32 {
    let Ok(mut config) = ScheduledConfig::load() else {
        return 1;
    };
    if token.is_empty() || token != config.action_token {
        return 1;
    }
    config.set_paused_all(true);
    if config.save().is_err() {
        return 1;
    }
    for p in &config.profiles {
        // The elevated task needs administrator to be disabled; it checks the pause by itself.
        let _ = ComTaskBackend.set_enabled(&user_task_name(&p.id), false);
    }
    if app_is_open() {
        let _ = send_to_app(&AppRequest::ConfigChanged);
    }
    0
}

/// Everything the feature leaves outside the app's own data folder.
pub fn remove_all() -> i32 {
    let tasks = ComTaskBackend.remove_folder();
    let registry = unregister();
    i32::from(tasks.is_err() || registry.is_err())
}

//! "Analyze with ScanCleaner" in the classic context menu of Explorer: three entries of the user,
//! always the same ones. Nothing outside them is written or deleted.

use std::path::Path;
use tauri::{AppHandle, Manager};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegDeleteKeyW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

use crate::diagnostics;
use crate::service::security::wide;
use crate::settings::AppSettings;
use crate::startup::EXPLORE_VERB;
use crate::state::AppState;

/// Under HKCU: folders, drives and the background of an open folder.
const ENTRIES: [&str; 3] = [
    r"Software\Classes\Directory\shell\ScanCleaner",
    r"Software\Classes\Drive\shell\ScanCleaner",
    r"Software\Classes\Directory\Background\shell\ScanCleaner",
];

/// Values and keys under HKCU; the value without name is `""`.
pub trait UserRegistry {
    fn read(&self, key: &str, name: &str) -> Result<Option<String>, String>;
    fn write(&self, key: &str, name: &str, data: &str) -> Result<(), String>;
    /// Deletes one key without subkeys; a missing one is not an error.
    fn delete_key(&self, key: &str) -> Result<(), String>;
}

pub struct Hkcu;

fn failed(e: WIN32_ERROR) -> String {
    crate::msg!("errors.explorerMenu", e = e.to_hresult().message())
}

impl UserRegistry for Hkcu {
    fn read(&self, key: &str, name: &str) -> Result<Option<String>, String> {
        let (key, name) = (wide(key), wide(name));
        // A longer value is an error, never a missing one.
        let mut buf = vec![0u16; 33 * 1024];
        let mut len = (buf.len() * 2) as u32;
        let res = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        match res {
            ERROR_SUCCESS => {
                let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
                Ok(Some(String::from_utf16_lossy(&buf[..end])))
            }
            ERROR_FILE_NOT_FOUND => Ok(None),
            e => Err(failed(e)),
        }
    }

    fn write(&self, key: &str, name: &str, data: &str) -> Result<(), String> {
        let (key, name, data) = (wide(key), wide(name), wide(data));
        match unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        } {
            ERROR_SUCCESS => Ok(()),
            e => Err(failed(e)),
        }
    }

    fn delete_key(&self, key: &str) -> Result<(), String> {
        let key = wide(key);
        match unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            e => Err(failed(e)),
        }
    }
}

fn command_key(entry: &str) -> String {
    format!(r"{entry}\command")
}

/// Explorer replaces `%V` with the folder and starts the executable directly, without a shell. A
/// drive arrives as `"C:\"`, whose `\"` is undone by [`crate::startup::folder_argument`].
fn command(exe: &Path) -> Result<String, String> {
    let exe = exe.display().to_string();
    // Explorer would expand a `%` of the path too.
    if exe.contains(['%', '"']) {
        return Err(crate::msg!("errors.explorerMenu", e = exe));
    }
    Ok(format!("\"{exe}\" {EXPLORE_VERB} \"%V\""))
}

fn same(a: Option<&str>, b: &str) -> bool {
    a.is_some_and(|a| a.to_lowercase() == b.to_lowercase())
}

fn register(reg: &dyn UserRegistry, exe: &Path, text: &str) -> Result<(), String> {
    let command = command(exe)?;
    let icon = format!("\"{}\",0", exe.display());
    for entry in ENTRIES {
        reg.write(&command_key(entry), "", &command)?;
        reg.write(entry, "Icon", &icon)?;
        reg.write(entry, "", text)?;
    }
    Ok(())
}

fn remove_entry(reg: &dyn UserRegistry, entry: &str) -> Result<(), String> {
    reg.delete_key(&command_key(entry))?;
    reg.delete_key(entry)
}

/// All the entries, also those of another copy. One that fails does not keep the others.
fn unregister(reg: &dyn UserRegistry) -> Result<(), String> {
    let mut out = Ok(());
    for entry in ENTRIES {
        out = out.and(remove_entry(reg, entry));
    }
    out
}

/// Only the entries that start this executable: the uninstaller leaves those of another copy.
fn unregister_own(reg: &dyn UserRegistry, exe: &Path) -> Result<(), String> {
    let command = command(exe)?;
    let mut out = Ok(());
    for entry in ENTRIES {
        let one = reg.read(&command_key(entry), "").and_then(|current| {
            if same(current.as_deref(), &command) {
                remove_entry(reg, entry)
            } else {
                Ok(())
            }
        });
        out = out.and(one);
    }
    out
}

/// The language changed: only the text of the entries of this executable.
fn relabel(reg: &dyn UserRegistry, exe: &Path, text: &str) -> Result<(), String> {
    let command = command(exe)?;
    for entry in ENTRIES {
        if same(reg.read(&command_key(entry), "")?.as_deref(), &command) {
            reg.write(entry, "", text)?;
        }
    }
    Ok(())
}

/// The user turned the setting on or off.
fn apply(reg: &dyn UserRegistry, enabled: bool, exe: &Path, text: &str) -> Result<(), String> {
    if !enabled {
        return unregister(reg);
    }
    register(reg, exe, text).inspect_err(|_| {
        // Half an entry would be a broken menu.
        let _ = unregister(reg);
    })
}

/// From the installer: on, unless the user turned it off in an earlier installation.
fn install(
    reg: &dyn UserRegistry,
    setting: Option<bool>,
    exe: &Path,
    text: &str,
) -> Result<Option<bool>, String> {
    if setting == Some(false) {
        return Ok(setting);
    }
    apply(reg, true, exe, text).map(|()| Some(true))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repair {
    Nothing,
    /// The executable was moved, or the language of Windows changed.
    Rewritten,
    /// The entries were removed from outside: the setting must say so.
    TurnedOff,
}

/// At startup. Never brings back entries that were removed.
fn repair(
    reg: &dyn UserRegistry,
    setting: Option<bool>,
    exe: &Path,
    text: &str,
) -> Result<Repair, String> {
    if setting != Some(true) {
        return Ok(Repair::Nothing);
    }
    let wanted = command(exe)?;
    let (mut found, mut current) = (0, 0);
    for entry in ENTRIES {
        let command = reg.read(&command_key(entry), "")?;
        found += usize::from(command.is_some());
        current += usize::from(
            same(command.as_deref(), &wanted) && reg.read(entry, "")?.as_deref() == Some(text),
        );
    }
    if found == 0 {
        return Ok(Repair::TurnedOff);
    }
    if current == ENTRIES.len() {
        return Ok(Repair::Nothing);
    }
    register(reg, exe, text).map(|()| Repair::Rewritten)
}

fn text() -> String {
    crate::t!("explorerMenu.verb")
}

fn own_exe() -> Result<std::path::PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Before saving the settings.
pub fn on_save(before: Option<bool>, after: Option<bool>) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    apply(&Hkcu, after == Some(true), &own_exe()?, &text())
}

pub fn on_language() {
    if let Err(e) = own_exe().and_then(|exe| relabel(&Hkcu, &exe, &text())) {
        diagnostics::log_warn(&e);
    }
}

pub fn on_start(app: &AppHandle) {
    // A development build must not take over the entries of the installed app.
    if cfg!(debug_assertions) {
        return;
    }
    let state = app.state::<AppState>();
    let setting = state.settings.read().ok().and_then(|s| s.explorer_menu);
    match own_exe().and_then(|exe| repair(&Hkcu, setting, &exe, &text())) {
        Ok(Repair::TurnedOff) => {
            if let Ok(mut s) = state.settings.write() {
                s.explorer_menu = None;
                let _ = s.save();
            }
        }
        Ok(Repair::Rewritten) => diagnostics::log_info("Explorer menu: entries updated."),
        Ok(Repair::Nothing) => {}
        Err(e) => diagnostics::log_warn(&e),
    }
}

/// Verb of the installer.
pub fn install_verb() -> i32 {
    let mut settings = AppSettings::load();
    let before = settings.explorer_menu;
    let done = own_exe().and_then(|exe| install(&Hkcu, before, &exe, &text()));
    i32::from(match done {
        Ok(after) if after != before => {
            settings.explorer_menu = after;
            settings.save().is_err()
        }
        other => other.is_err(),
    })
}

/// Verb of the uninstaller.
pub fn remove_verb() -> i32 {
    i32::from(
        own_exe()
            .and_then(|exe| unregister_own(&Hkcu, &exe))
            .is_err(),
    )
}

#[cfg(test)]
#[path = "explorer_menu_tests.rs"]
mod tests;

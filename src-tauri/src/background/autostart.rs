//! "Iniciar con Windows": the app's entry in the user's Run key.

use serde::Serialize;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};

use crate::service::security::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "ScanCleaner";

pub trait RunEntry {
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, command: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
    /// What the Task Manager noted about the entry. Read only: the user's decision stands.
    fn approval(&self) -> Option<Vec<u8>>;
}

pub struct HkcuRun;

fn failed(e: WIN32_ERROR) -> String {
    format!(
        "No se pudo cambiar el inicio con Windows: {}",
        e.to_hresult().message()
    )
}

impl RunEntry for HkcuRun {
    fn read(&self) -> Result<Option<String>, String> {
        let (key, name) = (wide(RUN_KEY), wide(VALUE));
        let mut buf = vec![0u16; 2048];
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

    fn write(&self, command: &str) -> Result<(), String> {
        let (key, name, data) = (wide(RUN_KEY), wide(VALUE), wide(command));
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

    fn delete(&self) -> Result<(), String> {
        let (key, name) = (wide(RUN_KEY), wide(VALUE));
        match unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
            )
        } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            e => Err(failed(e)),
        }
    }

    fn approval(&self) -> Option<Vec<u8>> {
        let (key, name) = (wide(APPROVED_KEY), wide(VALUE));
        let mut buf = vec![0u8; 64];
        let mut len = buf.len() as u32;
        let res = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_BINARY,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        (res == ERROR_SUCCESS).then(|| {
            buf.truncate(len as usize);
            buf
        })
    }
}

pub fn command(exe: &Path) -> String {
    format!("\"{}\" --background", exe.display())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    pub registered: bool,
    /// Turned off in the Task Manager or in Windows settings.
    pub disabled_by_user: bool,
}

// TODO: verificar en Windows 11. El formato de StartupApproved no está documentado: se observa
// que el primer byte es impar cuando el usuario desactivó la entrada.
fn is_disabled(approval: Option<Vec<u8>>) -> bool {
    approval
        .and_then(|b| b.first().copied())
        .is_some_and(|b| b & 1 == 1)
}

pub fn status(entry: &dyn RunEntry) -> AutostartStatus {
    let registered = matches!(entry.read(), Ok(Some(_)));
    AutostartStatus {
        registered,
        disabled_by_user: registered && is_disabled(entry.approval()),
    }
}

pub fn apply(entry: &dyn RunEntry, enabled: bool, exe: &Path) -> Result<(), String> {
    if enabled {
        entry.write(&command(exe))
    } else {
        entry.delete()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repair {
    Nothing,
    /// The executable was moved or the entry was written by an earlier version.
    Rewritten,
    /// The user removed the entry: the setting must say so.
    TurnedOff,
}

/// At startup. Never creates an entry that is missing, and never touches the Task Manager's note.
pub fn repair(entry: &dyn RunEntry, enabled: bool, exe: &Path) -> Result<Repair, String> {
    if !enabled {
        return Ok(Repair::Nothing);
    }
    let wanted = command(exe);
    match entry.read()? {
        None => Ok(Repair::TurnedOff),
        Some(current) if current == wanted => Ok(Repair::Nothing),
        Some(_) => entry.write(&wanted).map(|()| Repair::Rewritten),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        value: RefCell<Option<String>>,
        approval: Option<Vec<u8>>,
    }

    impl Fake {
        fn with(value: &str, approval: Option<u8>) -> Self {
            Self {
                value: RefCell::new(Some(value.to_string())),
                approval: approval.map(|b| {
                    let mut v = vec![0u8; 12];
                    v[0] = b;
                    v
                }),
            }
        }
        fn get(&self) -> Option<String> {
            self.value.borrow().clone()
        }
    }

    impl RunEntry for Fake {
        fn read(&self) -> Result<Option<String>, String> {
            Ok(self.get())
        }
        fn write(&self, command: &str) -> Result<(), String> {
            *self.value.borrow_mut() = Some(command.to_string());
            Ok(())
        }
        fn delete(&self) -> Result<(), String> {
            *self.value.borrow_mut() = None;
            Ok(())
        }
        fn approval(&self) -> Option<Vec<u8>> {
            self.approval.clone()
        }
    }

    const EXE: &str = r"C:\Mis programas\scancleaner.exe";
    const CMD: &str = r#""C:\Mis programas\scancleaner.exe" --background"#;

    #[test]
    fn adds_a_quoted_path_with_the_flag_and_removes_it() {
        let entry = Fake::default();
        apply(&entry, true, Path::new(EXE)).unwrap();
        assert_eq!(entry.get().as_deref(), Some(CMD));
        assert!(status(&entry).registered);
        apply(&entry, false, Path::new(EXE)).unwrap();
        assert_eq!(entry.get(), None);
        assert_eq!(status(&entry), AutostartStatus::default());
    }

    #[test]
    fn repairs_a_moved_executable_and_an_old_flag() {
        for old in [
            r#""D:\viejo\scancleaner.exe" --background"#,
            r#""C:\Mis programas\scancleaner.exe" --minimized-tray"#,
        ] {
            let entry = Fake::with(old, None);
            assert_eq!(repair(&entry, true, Path::new(EXE)), Ok(Repair::Rewritten));
            assert_eq!(entry.get().as_deref(), Some(CMD));
        }
        let entry = Fake::with(CMD, None);
        assert_eq!(repair(&entry, true, Path::new(EXE)), Ok(Repair::Nothing));
    }

    #[test]
    fn does_not_bring_back_what_the_user_removed() {
        let entry = Fake::default();
        assert_eq!(repair(&entry, true, Path::new(EXE)), Ok(Repair::TurnedOff));
        assert_eq!(entry.get(), None);
        assert_eq!(repair(&entry, false, Path::new(EXE)), Ok(Repair::Nothing));
        assert_eq!(entry.get(), None);
    }

    #[test]
    fn respects_the_task_manager() {
        for (byte, disabled) in [(2, false), (3, true), (6, false), (7, true)] {
            let entry = Fake::with(CMD, Some(byte));
            assert_eq!(status(&entry).disabled_by_user, disabled, "{byte}");
            repair(&entry, true, Path::new(EXE)).unwrap();
            assert_eq!(status(&entry).disabled_by_user, disabled);
        }
        assert!(!status(&Fake::with(CMD, None)).disabled_by_user);
    }
}

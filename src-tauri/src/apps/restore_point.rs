//! System restore point before a batch of uninstalls. Needs administrator, so it runs in a
//! process of its own that does nothing else.

use windows::core::{s, w};
use windows::Win32::Foundation::{BOOL, ERROR_SERVICE_DISABLED};
use windows::Win32::System::Com::{
    CoInitializeEx, CoInitializeSecurity, COINIT_MULTITHREADED, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IDENTIFY,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

use crate::elevation::is_elevated;

const EXIT_OK: i32 = 0;
const EXIT_FAILED: i32 = 21;
const EXIT_DISABLED: i32 = 22;

const BEGIN_SYSTEM_CHANGE: u32 = 100;
const END_SYSTEM_CHANGE: u32 = 101;
const APPLICATION_UNINSTALL: u32 = 1;

#[repr(C, packed(1))]
struct RestorePointInfo {
    event_type: u32,
    restore_point_type: u32,
    sequence: i64,
    description: [u16; 256],
}

#[repr(C, packed(1))]
struct StateManagerStatus {
    status: u32,
    sequence: i64,
}

type SetRestorePoint =
    unsafe extern "system" fn(*const RestorePointInfo, *mut StateManagerStatus) -> BOOL;

pub fn result_from_exit_code(code: i32) -> Result<(), String> {
    match code {
        EXIT_OK => Ok(()),
        EXIT_DISABLED => Err(
            "La protección del sistema está desactivada: Windows no crea puntos de restauración."
                .to_string(),
        ),
        _ => Err("Windows no pudo crear el punto de restauración.".to_string()),
    }
}

// TODO: verificar; Windows puede omitir el punto sin error si ya creó otro en las últimas 24 h.
/// Elevated side: creates the point and returns the process exit code.
pub fn create_elevated() -> i32 {
    if !is_elevated() {
        return EXIT_FAILED;
    }
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return EXIT_FAILED;
        }
        // System Restore calls back into this process through COM.
        // TODO: verificar los permisos mínimos que exige `SRSetRestorePointW`.
        if CoInitializeSecurity(
            None,
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IDENTIFY,
            None,
            EOAC_NONE,
            None,
        )
        .is_err()
        {
            return EXIT_FAILED;
        }
        let Ok(lib) = LoadLibraryExW(w!("srclient.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else {
            return EXIT_FAILED;
        };
        let Some(raw) = GetProcAddress(lib, s!("SRSetRestorePointW")) else {
            return EXIT_FAILED;
        };
        let set_restore_point: SetRestorePoint = std::mem::transmute(raw);

        let mut info = RestorePointInfo {
            event_type: BEGIN_SYSTEM_CHANGE,
            restore_point_type: APPLICATION_UNINSTALL,
            sequence: 0,
            description: [0; 256],
        };
        let text: Vec<u16> = "ScanCleaner: antes de desinstalar apps"
            .encode_utf16()
            .collect();
        let mut description = [0u16; 256];
        description[..text.len()].copy_from_slice(&text);
        info.description = description;
        let mut status = StateManagerStatus {
            status: 0,
            sequence: 0,
        };
        if !set_restore_point(&info, &mut status).as_bool() {
            return if { status.status } == ERROR_SERVICE_DISABLED.0 {
                EXIT_DISABLED
            } else {
                EXIT_FAILED
            };
        }
        info.event_type = END_SYSTEM_CHANGE;
        info.sequence = status.sequence;
        if set_restore_point(&info, &mut status).as_bool() {
            EXIT_OK
        } else {
            EXIT_FAILED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clean_exit_counts_as_created() {
        assert!(result_from_exit_code(EXIT_OK).is_ok());
        assert!(result_from_exit_code(EXIT_DISABLED)
            .unwrap_err()
            .contains("desactivada"));
        assert!(result_from_exit_code(1).is_err());
    }
}

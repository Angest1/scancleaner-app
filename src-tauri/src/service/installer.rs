//! Installs and removes the index service. Runs elevated, in a process started for that
//! single action; the app learns the outcome from its exit code.

use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SERVICE_MARKED_FOR_DELETE, ERROR_SERVICE_NOT_ACTIVE,
    WAIT_OBJECT_0,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, CloseServiceHandle, ControlService, CreateServiceW, DeleteService,
    OpenSCManagerW, OpenServiceW, QueryServiceStatus, StartServiceW, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_MANAGER_CREATE_SERVICE, SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_CONFIG_DESCRIPTION,
    SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW,
    SERVICE_ERROR_NORMAL, SERVICE_QUERY_STATUS, SERVICE_REQUIRED_PRIVILEGES_INFOW, SERVICE_RUNNING,
    SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STOPPED, SERVICE_WIN32_OWN_PROCESS,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath, ShellExecuteExW,
    KF_FLAG_DEFAULT, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::client::ping_service;
use super::eventlog::{report, Severity};
use super::protocol::{parse_user_sid, SERVICE_DISPLAY_NAME, SERVICE_NAME};
pub use super::security::current_user_sid_string;
use super::security::{create_dir_with_sddl, verify_admin_only, wide, OwnedHandle};

/// Index service built without the desktop app (`pnpm build:service`). Empty when the app was
/// compiled without it, for instance in tests.
static SERVICE_BINARY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index-service.bin"));

const INSTALL_DIR_NAME: &str = "ScanCleaner Index Service";
const BINARY_NAME: &str = "ScanCleanerIndexService.exe";
/// Protected: SYSTEM and Administrators full control, Users read and execute.
const INSTALL_DIR_SDDL: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
const STOP_TIMEOUT: Duration = Duration::from_secs(15);
const START_TIMEOUT: Duration = Duration::from_secs(15);
const DELETE_TIMEOUT: Duration = Duration::from_secs(10);
const UAC_ACTION_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingServiceStatus {
    pub installed: bool,
    pub running: bool,
    pub pipe_reachable: bool,
    pub binary_path: String,
}

/// Reason an elevated action failed; travels back to the app as a process exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    InvalidArguments,
    NotElevated,
    MissingPayload,
    UnsafeLocation,
    StopFailed,
    RemoveFailed,
    WriteFailed,
    RegisterFailed,
    StartFailed,
    ResidualFiles,
}

impl InstallError {
    const ALL: [Self; 10] = [
        Self::InvalidArguments,
        Self::NotElevated,
        Self::MissingPayload,
        Self::UnsafeLocation,
        Self::StopFailed,
        Self::RemoveFailed,
        Self::WriteFailed,
        Self::RegisterFailed,
        Self::StartFailed,
        Self::ResidualFiles,
    ];

    pub fn code(self) -> i32 {
        Self::ALL.iter().position(|e| *e == self).unwrap_or(0) as i32 + 10
    }

    fn from_code(code: u32) -> Option<Self> {
        let index = usize::try_from(code).ok()?.checked_sub(10)?;
        Self::ALL.get(index).copied()
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidArguments => "Argumentos de instalación no válidos.",
            Self::NotElevated => "La acción requiere permisos de administrador.",
            Self::MissingPayload => {
                "Esta compilación no incluye el servicio de indexación (compílala con `pnpm tauri build`)."
            }
            Self::UnsafeLocation => {
                "La carpeta de instalación del servicio no es segura; no se instaló nada."
            }
            Self::StopFailed => "El servicio no se detuvo a tiempo.",
            Self::RemoveFailed => "No se pudo eliminar el registro del servicio anterior.",
            Self::WriteFailed => "No se pudo escribir o verificar el binario del servicio.",
            Self::RegisterFailed => "No se pudo registrar el servicio en Windows.",
            Self::StartFailed => {
                "El servicio no pudo iniciarse y se ha retirado. Revisa el Visor de eventos."
            }
            Self::ResidualFiles => {
                "El servicio se desinstaló, pero quedan archivos en su carpeta que debes revisar."
            }
        }
    }
}

type InstallResult = Result<(), (InstallError, String)>;

/// Logs the outcome in the event log and converts it to a process exit code.
pub fn exit_code(outcome: InstallResult) -> i32 {
    match outcome {
        Ok(()) => 0,
        Err((kind, detail)) => {
            report(Severity::Error, &format!("{} {detail}", kind.message()));
            kind.code()
        }
    }
}

fn known_folder(id: &windows::core::GUID) -> Result<PathBuf, String> {
    unsafe {
        let raw: PWSTR =
            SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.to_string())?;
        let text = raw.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        text.map(PathBuf::from)
    }
}

// Known folders, not environment variables: the environment of an elevated process is
// inherited from the user who started it.
fn install_dir() -> Result<PathBuf, String> {
    Ok(known_folder(&FOLDERID_ProgramFiles)?.join(INSTALL_DIR_NAME))
}

/// Location used by versions with the old, user-writable layout.
fn legacy_dir() -> Result<PathBuf, String> {
    Ok(known_folder(&FOLDERID_ProgramData)?.join("ScanCleaner"))
}

pub fn installed_service_binary_path() -> PathBuf {
    install_dir()
        .unwrap_or_else(|_| PathBuf::from(INSTALL_DIR_NAME))
        .join(BINARY_NAME)
}

struct ScHandle(SC_HANDLE);

impl Drop for ScHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn open_scm(access: u32) -> Result<ScHandle, String> {
    unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) }
        .map(ScHandle)
        .map_err(|e| format!("OpenSCManagerW falló: {e}"))
}

/// `Ok(None)` when the service is not registered.
fn open_service(scm: &ScHandle, access: u32) -> Result<Option<ScHandle>, String> {
    let name_w = wide(SERVICE_NAME);
    match unsafe { OpenServiceW(scm.0, PCWSTR(name_w.as_ptr()), access) } {
        Ok(h) => Ok(Some(ScHandle(h))),
        Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(None),
        Err(e) => Err(format!("OpenServiceW falló: {e}")),
    }
}

fn wait_for_state(
    svc: &ScHandle,
    wanted: SERVICE_STATUS_CURRENT_STATE,
    give_up_on: Option<SERVICE_STATUS_CURRENT_STATE>,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let mut st = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(svc.0, &mut st) }.is_err() {
            return false;
        }
        if st.dwCurrentState == wanted {
            return true;
        }
        if Some(st.dwCurrentState) == give_up_on || Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn query_service_status() -> IndexingServiceStatus {
    let mut installed = false;
    let mut running = false;
    if let Ok(scm) = open_scm(SC_MANAGER_CONNECT) {
        if let Ok(Some(svc)) = open_service(&scm, SERVICE_QUERY_STATUS) {
            installed = true;
            let mut st = SERVICE_STATUS::default();
            running = unsafe { QueryServiceStatus(svc.0, &mut st) }.is_ok()
                && st.dwCurrentState == SERVICE_RUNNING;
        }
    }
    IndexingServiceStatus {
        installed,
        running,
        pipe_reachable: running && ping_service(),
        binary_path: installed_service_binary_path()
            .to_string_lossy()
            .into_owned(),
    }
}

/// Launches a single UAC prompt to install or uninstall the service and waits for the result.
pub fn request_service_action_uac(install: bool) -> Result<(), String> {
    let sid = current_user_sid_string()?;
    if crate::elevation::is_elevated() {
        let outcome = if install {
            install_service_elevated(&sid)
        } else {
            uninstall_service_elevated()
        };
        return outcome.map_err(|(kind, detail)| format!("{} {detail}", kind.message()));
    }
    let params = if install {
        format!("--install-service --allowed-sid {}", parse_user_sid(&sid)?)
    } else {
        "--uninstall-service".to_string()
    };

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb_w = wide("runas");
    let file_w = wide(&exe.to_string_lossy());
    let params_w = wide(&params);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NO_CONSOLE | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut sei) }
        .map_err(|e| format!("Elevación UAC cancelada o rechazada: {e}"))?;
    let process = OwnedHandle(sei.hProcess);

    let waited = unsafe { WaitForSingleObject(process.0, UAC_ACTION_TIMEOUT.as_millis() as u32) };
    if waited != WAIT_OBJECT_0 {
        return Err(
            "La acción elevada sigue en curso; comprueba el estado en unos segundos.".to_string(),
        );
    }
    let mut code = 1u32;
    unsafe { GetExitCodeProcess(process.0, &mut code) }
        .map_err(|e| format!("GetExitCodeProcess falló: {e}"))?;
    match (code, InstallError::from_code(code)) {
        (0, _) => Ok(()),
        (_, Some(kind)) => Err(kind.message().to_string()),
        (other, None) => Err(format!("La acción elevada terminó con el código {other}.")),
    }
}

fn require_elevation() -> InstallResult {
    if crate::elevation::is_elevated() {
        Ok(())
    } else {
        Err((InstallError::NotElevated, String::new()))
    }
}

/// Removes any previous version, writes the embedded service under `Program Files`, verifies
/// it and registers it. Anything created is rolled back on failure.
pub fn install_service_elevated(allowed_sid: &str) -> InstallResult {
    require_elevation()?;
    let sid = parse_user_sid(allowed_sid).map_err(|e| (InstallError::InvalidArguments, e))?;
    if SERVICE_BINARY.is_empty() {
        return Err((InstallError::MissingPayload, String::new()));
    }
    match uninstall_service_elevated() {
        Ok(()) => {}
        // Unknown files left in the old location do not affect the new one.
        Err((InstallError::ResidualFiles, detail)) => report(Severity::Warning, &detail),
        Err(e) => return Err(e),
    }

    let dir = install_dir().map_err(|e| (InstallError::UnsafeLocation, e))?;
    let exe = dir.join(BINARY_NAME);
    let outcome = write_service_binary(&dir, &exe).and_then(|()| register_and_start(&exe, &sid));
    match outcome {
        Ok(()) => {
            report(Severity::Info, "Servicio de indexación instalado.");
            Ok(())
        }
        Err(e) => {
            let _ = uninstall_service_elevated();
            Err(e)
        }
    }
}

fn write_service_binary(dir: &Path, exe: &Path) -> InstallResult {
    let unsafe_dir = |e| (InstallError::UnsafeLocation, e);
    create_dir_with_sddl(dir, INSTALL_DIR_SDDL).map_err(unsafe_dir)?;
    // Also covers a folder that already existed with other permissions.
    verify_admin_only(dir).map_err(unsafe_dir)?;

    let io = |e: std::io::Error| (InstallError::WriteFailed, e.to_string());
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(exe)
        .map_err(io)?;
    file.write_all(SERVICE_BINARY).map_err(io)?;
    file.sync_all().map_err(io)?;
    drop(file);

    verify_admin_only(exe).map_err(unsafe_dir)?;
    if fs::read(exe).map_err(io)? != SERVICE_BINARY {
        return Err((
            InstallError::WriteFailed,
            "El binario escrito no coincide con el original.".to_string(),
        ));
    }
    Ok(())
}

fn register_and_start(exe: &Path, sid: &str) -> InstallResult {
    let register = |e: String| (InstallError::RegisterFailed, e);
    let scm = open_scm(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE).map_err(register)?;
    let name_w = wide(SERVICE_NAME);
    let display_w = wide(SERVICE_DISPLAY_NAME);
    let command_w = wide(&format!(
        "\"{}\" --service --allowed-sid {sid}",
        exe.display()
    ));
    // LocalSystem: raw volume handles are only granted to SYSTEM and Administrators.
    let svc = unsafe {
        CreateServiceW(
            scm.0,
            PCWSTR(name_w.as_ptr()),
            PCWSTR(display_w.as_ptr()),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            PCWSTR(command_w.as_ptr()),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    }
    .map(ScHandle)
    .map_err(|e| register(format!("CreateServiceW falló: {e}")))?;

    // Every other privilege of the account is removed from the service token.
    let mut privileges_w: Vec<u16> = "SeChangeNotifyPrivilege\0\0".encode_utf16().collect();
    let privileges = SERVICE_REQUIRED_PRIVILEGES_INFOW {
        pmszRequiredPrivileges: PWSTR(privileges_w.as_mut_ptr()),
    };
    let mut description_w = wide("Lectura de metadatos NTFS (MFT y USN) para ScanCleaner.");
    let description = SERVICE_DESCRIPTIONW {
        lpDescription: PWSTR(description_w.as_mut_ptr()),
    };
    unsafe {
        ChangeServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            Some((&privileges as *const SERVICE_REQUIRED_PRIVILEGES_INFOW).cast()),
        )
        .map_err(|e| register(format!("No se pudieron limitar los privilegios: {e}")))?;
        let _ = ChangeServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DESCRIPTION,
            Some((&description as *const SERVICE_DESCRIPTIONW).cast()),
        );
        StartServiceW(svc.0, None).map_err(|e| {
            (
                InstallError::StartFailed,
                format!("StartServiceW falló: {e}"),
            )
        })?;
    }
    if !wait_for_state(&svc, SERVICE_RUNNING, Some(SERVICE_STOPPED), START_TIMEOUT) {
        return Err((
            InstallError::StartFailed,
            "El servicio no llegó a ejecutarse.".to_string(),
        ));
    }
    Ok(())
}

/// Stops and waits, deletes the registration and waits, then removes the files of the current
/// and the legacy location.
pub fn uninstall_service_elevated() -> InstallResult {
    require_elevation()?;
    remove_registration()?;

    let mut leftovers = Vec::new();
    for dir in [install_dir(), legacy_dir()] {
        let dir = dir.map_err(|e| (InstallError::RemoveFailed, e))?;
        if let Err(e) = remove_service_files(&dir) {
            leftovers.push(e);
        }
    }
    if leftovers.is_empty() {
        report(Severity::Info, "Servicio de indexación desinstalado.");
        Ok(())
    } else {
        Err((InstallError::ResidualFiles, leftovers.join(" ")))
    }
}

fn remove_registration() -> InstallResult {
    let remove = |e: String| (InstallError::RemoveFailed, e);
    let scm = open_scm(SC_MANAGER_CONNECT).map_err(remove)?;
    let Some(svc) = open_service(&scm, SERVICE_ALL_ACCESS).map_err(remove)? else {
        return Ok(());
    };

    let mut st = SERVICE_STATUS::default();
    match unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut st) } {
        Ok(()) => {}
        Err(e) if e.code() == ERROR_SERVICE_NOT_ACTIVE.to_hresult() => {}
        Err(e) => return Err((InstallError::StopFailed, e.to_string())),
    }
    if !wait_for_state(&svc, SERVICE_STOPPED, None, STOP_TIMEOUT) {
        return Err((InstallError::StopFailed, String::new()));
    }
    match unsafe { DeleteService(svc.0) } {
        Ok(()) => {}
        Err(e) if e.code() == ERROR_SERVICE_MARKED_FOR_DELETE.to_hresult() => {}
        Err(e) => return Err(remove(format!("DeleteService falló: {e}"))),
    }
    drop(svc);

    // Deletion completes once every open handle to the service is closed.
    let deadline = Instant::now() + DELETE_TIMEOUT;
    while open_service(&scm, SERVICE_QUERY_STATUS)
        .map_err(remove)?
        .is_some()
    {
        if Instant::now() >= deadline {
            return Err(remove(
                "Otro programa mantiene abierto el servicio; ciérralo y reintenta.".to_string(),
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Deletes only the service binary, and the folder if nothing else is in it. Unknown files are
/// reported, never deleted.
fn remove_service_files(dir: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;

    let Ok(meta) = fs::symlink_metadata(dir) else {
        return Ok(());
    };
    if meta.file_attributes() & REPARSE_POINT != 0 {
        return Err(format!("{} es un enlace; no se tocó.", dir.display()));
    }
    let exe = dir.join(BINARY_NAME);
    match fs::remove_file(&exe) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", exe.display())),
    }
    // Fails on a non-empty folder, which is exactly what we want.
    fs::remove_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

/// Sets or removes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ScanCleaner`
/// so the app starts minimized to the system tray with Windows (disabled by default).
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "ScanCleaner\0".encode_utf16().collect();

    let mut hkey = HKEY::default();
    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    }
    .ok()
    .map_err(|e| format!("No se pudo abrir clave Run de HKCU: {e}"))?;

    let res = if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let cmd = format!("\"{}\" --minimized-tray", exe.display());
        let data: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes =
            unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len() * 2) };
        unsafe { RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)) }
            .ok()
            .map_err(|e| format!("RegSetValueExW falló: {e}"))
    } else {
        let _ = unsafe { RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr())) };
        Ok(())
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_round_trip_and_never_mean_success() {
        for e in InstallError::ALL {
            assert!(e.code() >= 10);
            assert_eq!(InstallError::from_code(e.code() as u32), Some(e));
        }
        assert_eq!(InstallError::from_code(0), None);
        assert_eq!(InstallError::from_code(1), None);
        assert_eq!(InstallError::from_code(999), None);
    }

    #[test]
    fn installs_under_program_files() {
        let program_files = std::env::var("ProgramFiles").unwrap();
        assert!(installed_service_binary_path().starts_with(program_files));
    }

    #[test]
    fn write_refuses_a_folder_other_users_can_modify() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("svc");
        fs::create_dir(&dir).unwrap();
        let exe = dir.join(BINARY_NAME);
        let err = write_service_binary(&dir, &exe).unwrap_err();
        assert_eq!(err.0, InstallError::UnsafeLocation);
        assert!(!exe.exists());
    }

    #[test]
    fn removal_keeps_unknown_files_and_reports_them() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("svc");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(BINARY_NAME), b"x").unwrap();
        fs::write(dir.join("other.dll"), b"x").unwrap();
        assert!(remove_service_files(&dir).is_err());
        assert!(!dir.join(BINARY_NAME).exists());
        assert!(dir.join("other.dll").exists());

        fs::remove_file(dir.join("other.dll")).unwrap();
        remove_service_files(&dir).unwrap();
        assert!(!dir.exists());
        remove_service_files(&dir).unwrap();
    }
}

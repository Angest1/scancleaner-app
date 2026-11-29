//! Windows Service Control Manager entry point of the index service binary.

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_SERVICE_SPECIFIC_ERROR, NO_ERROR};
use windows::Win32::System::LibraryLoader::{
    SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
    SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE,
    SERVICE_STATUS_HANDLE, SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW,
    SERVICE_WIN32_OWN_PROCESS,
};

use super::eventlog::{report, RateLimiter, Severity};
use super::pipe::StopSignal;
use super::protocol::{parse_user_sid, SERVICE_NAME};
use super::security::wide;
use super::server::{run_pipe_server, AuditEvent, PipeServerConfig};

static ALLOWED_SID: OnceLock<String> = OnceLock::new();
static STOP: OnceLock<StopSignal> = OnceLock::new();
static STATUS_HANDLE_RAW: AtomicIsize = AtomicIsize::new(0);

/// `--service --allowed-sid <SID>` and nothing else.
pub fn parse_service_args(args: &[String]) -> Result<String, String> {
    match args {
        [verb, flag, sid] if verb == "--service" && flag == "--allowed-sid" => parse_user_sid(sid),
        _ => Err("Argumentos de servicio no válidos.".to_string()),
    }
}

/// Later library loads only look in System32.
pub fn restrict_library_search() -> Result<(), String> {
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map_err(|e| format!("SetDefaultDllDirectories falló: {e}"))
}

pub fn run_windows_service(allowed_sid: String) -> Result<(), String> {
    let _ = ALLOWED_SID.set(allowed_sid);
    let _ = STOP.set(StopSignal::new()?);
    let mut name_w = wide(SERVICE_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR(name_w.as_mut_ptr()),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR::null(),
            lpServiceProc: None,
        },
    ];
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }
        .map_err(|e| format!("StartServiceCtrlDispatcherW falló: {e}"))
}

unsafe extern "system" fn service_ctrl_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    if matches!(control, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN) {
        set_status(SERVICE_STOP_PENDING, 0, 0);
        if let Some(stop) = STOP.get() {
            stop.set();
        }
    }
    NO_ERROR.0
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    let name_w = wide(SERVICE_NAME);
    let Ok(handle) =
        RegisterServiceCtrlHandlerExW(PCWSTR(name_w.as_ptr()), Some(service_ctrl_handler), None)
    else {
        return;
    };
    STATUS_HANDLE_RAW.store(handle.0 as isize, Ordering::SeqCst);
    set_status(SERVICE_START_PENDING, 0, 0);

    let failure = match serve() {
        Ok(()) => {
            report(Severity::Info, "Servicio de indexación detenido.");
            0
        }
        Err(e) => {
            report(Severity::Error, &format!("El servicio se detuvo: {e}"));
            1
        }
    };
    set_status(SERVICE_STOPPED, 0, failure);
}

fn serve() -> Result<(), String> {
    let sid = ALLOWED_SID.get().ok_or("Falta el SID autorizado.")?;
    let stop = STOP.get().ok_or("Falta la señal de parada.")?;
    let cfg = PipeServerConfig::for_service(sid)?;
    let limiter = RateLimiter::new(30, Duration::from_secs(60));

    run_pipe_server(
        &cfg,
        stop,
        || {
            unsafe {
                set_status(
                    SERVICE_RUNNING,
                    SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
                    0,
                );
            }
            report(Severity::Info, "Servicio de indexación iniciado.");
        },
        &|event| {
            if !limiter.allow() {
                return;
            }
            let (severity, text) = match event {
                AuditEvent::PeerRejected => (
                    Severity::Warning,
                    "Conexión rechazada: usuario no autorizado.".to_string(),
                ),
                AuditEvent::RequestRejected { reason } => {
                    (Severity::Warning, format!("Solicitud rechazada: {reason}"))
                }
                AuditEvent::RequestFailed { operation } => {
                    (Severity::Warning, format!("Operación fallida: {operation}"))
                }
                AuditEvent::WorkerPanicked => (
                    Severity::Error,
                    "Error interno atendiendo una solicitud.".to_string(),
                ),
            };
            report(severity, &text);
        },
    )
}

unsafe fn set_status(state: SERVICE_STATUS_CURRENT_STATE, controls: u32, failure: u32) {
    let raw = STATUS_HANDLE_RAW.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: controls,
        dwWin32ExitCode: if failure == 0 {
            NO_ERROR.0
        } else {
            ERROR_SERVICE_SPECIFIC_ERROR.0
        },
        dwServiceSpecificExitCode: failure,
        dwCheckPoint: 0,
        dwWaitHint: 10_000,
    };
    let _ = SetServiceStatus(SERVICE_STATUS_HANDLE(raw as *mut c_void), &status);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_arguments_must_match_exactly() {
        let sid = "S-1-5-21-3623811015-3361044348-30300820-1013";
        let args = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_service_args(&args(&["--service", "--allowed-sid", sid])).unwrap(),
            sid
        );
        for bad in [
            vec!["--service"],
            vec!["--service", "--allowed-sid"],
            vec!["--service", "--allowed-sid", "S-1-5-32-544"],
            vec!["--service", "--allowed-sid", sid, "--drive"],
            vec!["--allowed-sid", sid, "--service"],
        ] {
            assert!(parse_service_args(&args(&bad)).is_err(), "{bad:?}");
        }
    }
}

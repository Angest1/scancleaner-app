use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_MANAGER_CONNECT,
    SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS_PROCESS,
};

use crate::index::snapshot::load_volume_snapshot_from_bytes;
use crate::index::usn::{UsnEvent, UsnJournalInfo, UsnJournalReader};
use crate::scanner::derived::DerivedBuildContext;
use crate::scanner::model::{ScanEngineMode, ScanProgress, ScanTree};

use super::pipe::{connect_client, PipeStream};
use super::protocol::{
    encode_frame, validate_request, ServiceRequest, ServiceResponse, MAX_RESPONSE_FRAME_BYTES,
    PIPE_NAME, PROTOCOL_VERSION, SERVICE_NAME,
};
use super::security::{kernel_object_owner_sid, wide, SID_LOCAL_SYSTEM};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(1_500);
const SEND_TIMEOUT: Duration = Duration::from_secs(5);

fn response_timeout(req: &ServiceRequest) -> Duration {
    match req {
        ServiceRequest::Ping => Duration::from_secs(3),
        ServiceRequest::QueryUsnJournal { .. } => Duration::from_secs(10),
        ServiceRequest::ReadUsnRecords { .. } => Duration::from_secs(60),
        // Slightly longer than the limit the service applies to itself.
        ServiceRequest::ScanMft { .. } => Duration::from_secs(660),
    }
}

/// Process id of the running registered service, as reported by the SCM.
fn registered_service_pid() -> Option<u32> {
    let name_w = wide(SERVICE_NAME);
    unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT).ok()?;
        let mut pid = None;
        if let Ok(svc) = OpenServiceW(scm, PCWSTR(name_w.as_ptr()), SERVICE_QUERY_STATUS) {
            let mut st = SERVICE_STATUS_PROCESS::default();
            let mut needed = 0u32;
            let raw = std::slice::from_raw_parts_mut(
                (&mut st as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
            );
            if QueryServiceStatusEx(svc, SC_STATUS_PROCESS_INFO, Some(raw), &mut needed).is_ok()
                && st.dwCurrentState == SERVICE_RUNNING
                && st.dwProcessId != 0
            {
                pid = Some(st.dwProcessId);
            }
            let _ = CloseServiceHandle(svc);
        }
        let _ = CloseServiceHandle(scm);
        pid
    }
}

/// SYSTEM must own the pipe and the process serving it must be the registered service.
fn is_trusted_server(owner_sid: &str, server_pid: u32, registered_pid: Option<u32>) -> bool {
    owner_sid == SID_LOCAL_SYSTEM && registered_pid == Some(server_pid)
}

/// Runs before anything is sent.
pub fn verify_server(stream: &PipeStream) -> Result<(), String> {
    let owner = kernel_object_owner_sid(stream.handle())?;
    let mut server_pid = 0u32;
    unsafe { GetNamedPipeServerProcessId(stream.handle(), &mut server_pid) }
        .map_err(|e| format!("GetNamedPipeServerProcessId falló: {e}"))?;
    if is_trusted_server(&owner, server_pid, registered_service_pid()) {
        Ok(())
    } else {
        Err("El servidor del pipe no es el servicio de indexación.".to_string())
    }
}

/// Sends one request over an already trusted connection and reads the JSON response.
pub fn exchange(
    stream: &PipeStream,
    req: &ServiceRequest,
    deadline: Instant,
) -> Result<ServiceResponse, String> {
    validate_request(req)?;
    let body = serde_json::to_vec(req).map_err(|e| e.to_string())?;
    let frame = encode_frame(&body)?;
    stream
        .write_all(&frame, deadline.min(Instant::now() + SEND_TIMEOUT))
        .map_err(|e| format!("Error enviando solicitud al servicio: {e}"))?;

    let read_err = |e| format!("Error leyendo respuesta del servicio: {e}");
    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf, deadline)
        .map_err(read_err)?;
    let resp_len = u32::from_le_bytes(len_buf) as usize;
    if resp_len == 0 || resp_len > MAX_RESPONSE_FRAME_BYTES {
        return Err("Frame de respuesta inválido.".to_string());
    }
    let mut resp_buf = vec![0u8; resp_len];
    stream
        .read_exact(&mut resp_buf, deadline)
        .map_err(read_err)?;
    serde_json::from_slice(&resp_buf).map_err(|e| format!("Respuesta JSON inválida: {e}"))
}

fn send_request(
    req: &ServiceRequest,
) -> Result<(PipeStream<'static>, ServiceResponse, Instant), String> {
    let stream = connect_client(PIPE_NAME, CONNECT_TIMEOUT)?;
    verify_server(&stream)?;
    let deadline = Instant::now() + response_timeout(req);
    let resp = exchange(&stream, req, deadline)?;
    Ok((stream, resp, deadline))
}

/// True only for a reachable, verified, read-only service speaking this protocol version.
pub fn ping_service() -> bool {
    matches!(
        send_request(&ServiceRequest::Ping),
        Ok((
            _,
            ServiceResponse::Pong {
                protocol_version: PROTOCOL_VERSION,
                read_only: true,
            },
            _
        ))
    )
}

fn drive_letter_of(drive_root: &str) -> Result<char, String> {
    drive_root
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .ok_or_else(|| "Letra de unidad inválida.".to_string())
}

pub fn try_scan_volume_via_service<F>(
    drive_root: &str,
    expected_serial: u32,
    include_ads: bool,
    _ctx: &DerivedBuildContext,
    on_progress: F,
) -> Result<ScanTree, String>
where
    F: Fn(ScanProgress) + Send + Sync,
{
    let drive_letter = drive_letter_of(drive_root)?;
    if !ping_service() {
        return Err("Servicio de indexación no disponible o de otra versión.".to_string());
    }

    on_progress(ScanProgress {
        drive_root: drive_root.to_string(),
        phase: format!("Escaneando {drive_root} (Servicio MFT)…"),
        engine_mode: ScanEngineMode::MftService,
        scanned_files: 0,
        scanned_dirs: 0,
        total_allocated_bytes: 0,
        current_path: "$MFT (servicio solo-lectura)".to_string(),
        elapsed_ms: 0,
        mft_processed: None,
        mft_total: None,
        volume_used_bytes: None,
        usn_processed: None,
        usn_total: None,
        progress_ratio: None,
    });

    let (stream, resp, deadline) = send_request(&ServiceRequest::ScanMft {
        drive_letter,
        include_ads,
    })?;
    let payload_bytes = match resp {
        ServiceResponse::MftSnapshotReady { payload_bytes, .. } => payload_bytes,
        ServiceResponse::Error { message, .. } => return Err(message),
        _ => return Err("Respuesta inesperada del servicio MFT.".to_string()),
    };
    if payload_bytes > MAX_RESPONSE_FRAME_BYTES as u64 {
        return Err("Snapshot del servicio excede el límite máximo.".to_string());
    }

    let mut raw = vec![0u8; payload_bytes as usize];
    stream
        .read_exact(&mut raw, deadline)
        .map_err(|e| format!("Error leyendo snapshot del servicio: {e}"))?;
    drop(stream);

    let (mut tree, _) = load_volume_snapshot_from_bytes(raw, Some(expected_serial))?;
    tree.stats.engine_mode = ScanEngineMode::MftService;
    Ok(tree)
}

/// USN reader backed by the optional elevated read-only indexing service over Named Pipe.
pub struct ServiceUsnJournalReader;

impl UsnJournalReader for ServiceUsnJournalReader {
    fn query_journal(&self, drive_root: &str) -> Result<UsnJournalInfo, String> {
        let drive_letter = drive_letter_of(drive_root)?;
        match send_request(&ServiceRequest::QueryUsnJournal { drive_letter })?.1 {
            ServiceResponse::UsnJournal { info } => Ok(info),
            ServiceResponse::Error { message, .. } => Err(message),
            _ => Err("Respuesta inesperada en QueryUsnJournal.".to_string()),
        }
    }

    fn read_records(
        &self,
        drive_root: &str,
        journal_id: u64,
        start_usn: i64,
    ) -> Result<(Vec<UsnEvent>, i64), String> {
        let drive_letter = drive_letter_of(drive_root)?;
        let req = ServiceRequest::ReadUsnRecords {
            drive_letter,
            journal_id,
            start_usn,
        };
        match send_request(&req)?.1 {
            ServiceResponse::UsnRecords { events, next_usn } => Ok((events, next_usn)),
            ServiceResponse::Error { message, .. } => Err(message),
            _ => Err("Respuesta inesperada en ReadUsnRecords.".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_needs_both_the_system_owner_and_the_registered_process() {
        assert!(is_trusted_server(SID_LOCAL_SYSTEM, 40, Some(40)));
        assert!(!is_trusted_server("S-1-5-21-1-2-3-1001", 40, Some(40)));
        assert!(!is_trusted_server(SID_LOCAL_SYSTEM, 41, Some(40)));
        assert!(!is_trusted_server(SID_LOCAL_SYSTEM, 40, None));
    }
}

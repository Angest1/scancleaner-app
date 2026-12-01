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

use super::pipe::{connect_client, pipe_exists, PipeStream};
use super::protocol::{
    encode_frame, validate_request, ServiceRequest, ServiceResponse, LEGACY_PIPE_NAMES,
    MAX_RESPONSE_FRAME_BYTES, PIPE_NAME, PROTOCOL_VERSION, SERVICE_NAME,
};
use super::security::{kernel_object_owner_sid, wide, SID_LOCAL_SYSTEM};

/// The scan did not start because no service of this version answers.
pub const UNAVAILABLE: &str = "[[errors.service.unavailable]]";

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
        .map_err(|e| format!("GetNamedPipeServerProcessId failed: {e}"))?;
    if is_trusted_server(&owner, server_pid, registered_service_pid()) {
        Ok(())
    } else {
        Err("[[errors.service.notService]]".to_string())
    }
}

/// Sends one request over an already trusted connection and reads the JSON response.
pub fn exchange(
    stream: &PipeStream,
    req: &ServiceRequest,
    deadline: Instant,
) -> Result<ServiceResponse, String> {
    send(stream, req, deadline)?;
    read_response(stream, deadline)
}

fn send(stream: &PipeStream, req: &ServiceRequest, deadline: Instant) -> Result<(), String> {
    validate_request(req)?;
    let body = serde_json::to_vec(req).map_err(|e| e.to_string())?;
    let frame = encode_frame(&body)?;
    stream
        .write_all(&frame, deadline.min(Instant::now() + SEND_TIMEOUT))
        .map_err(|e| crate::msg!("errors.service.send", e = e))
}

fn read_response(stream: &PipeStream, deadline: Instant) -> Result<ServiceResponse, String> {
    let read_err = |e: super::pipe::PipeError| crate::msg!("errors.service.read", e = e);
    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf, deadline)
        .map_err(read_err)?;
    let resp_len = u32::from_le_bytes(len_buf) as usize;
    if resp_len == 0 || resp_len > MAX_RESPONSE_FRAME_BYTES {
        return Err("[[errors.service.badFrame]]".to_string());
    }
    let mut resp_buf = vec![0u8; resp_len];
    stream
        .read_exact(&mut resp_buf, deadline)
        .map_err(read_err)?;
    serde_json::from_slice(&resp_buf).map_err(|e| crate::msg!("errors.service.badJson", e = e))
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

/// Sends a scan request over an already trusted connection, reports each progress frame
/// `(processed, total, files)` and returns the final answer.
pub fn exchange_scan(
    stream: &PipeStream,
    req: &ServiceRequest,
    deadline: Instant,
    on_progress: impl Fn(u64, u64, u64),
) -> Result<ServiceResponse, String> {
    send(stream, req, deadline)?;
    loop {
        match read_response(stream, deadline)? {
            ServiceResponse::ScanProgress {
                processed,
                total,
                files,
            } => on_progress(processed, total, files),
            answer => return Ok(answer),
        }
    }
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

/// A service of an older version is running: it listens on a pipe of an old version and nothing
/// answers on the current one. The app does not talk to it; the user has to reinstall it.
pub fn old_service_only(current_pipe: &str, legacy_pipes: &[&str]) -> bool {
    legacy_pipes.iter().any(|p| pipe_exists(p)) && !pipe_exists(current_pipe)
}

pub fn outdated_service_running() -> bool {
    old_service_only(PIPE_NAME, &LEGACY_PIPE_NAMES)
}

fn drive_letter_of(drive_root: &str) -> Result<char, String> {
    drive_root
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .ok_or_else(|| "[[errors.service.badDrive]]".to_string())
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
        return Err(UNAVAILABLE.to_string());
    }

    let start = Instant::now();
    let report = |phase: String, files: u64, read: Option<(u64, u64)>, ratio: Option<f64>| {
        on_progress(ScanProgress {
            drive_root: drive_root.to_string(),
            phase,
            engine_mode: ScanEngineMode::MftService,
            scanned_files: files,
            scanned_dirs: 0,
            total_allocated_bytes: 0,
            current_path: "[[scan.phase.serviceReadOnly]]".to_string(),
            elapsed_ms: start.elapsed().as_millis() as u64,
            mft_processed: read.map(|r| r.0),
            mft_total: read.map(|r| r.1),
            volume_used_bytes: None,
            usn_processed: None,
            usn_total: None,
            progress_ratio: ratio,
        });
    };
    let reading = || crate::msg!("scan.phase.scanningService", driveRoot = drive_root);
    report(reading(), 0, None, None);

    let req = ServiceRequest::ScanMft {
        drive_letter,
        include_ads,
    };
    let stream = connect_client(PIPE_NAME, CONNECT_TIMEOUT)?;
    verify_server(&stream)?;
    let deadline = Instant::now() + response_timeout(&req);
    let resp = exchange_scan(&stream, &req, deadline, |processed, total, files| {
        // Same figures as the direct MFT scan: the read ends at 95 %, then the tree is built.
        let (phase, ratio) = if processed >= total {
            ("[[scan.phase.categories]]".to_string(), 0.97)
        } else {
            let read = processed as f64 / total as f64;
            (reading(), read.min(0.95))
        };
        report(phase, files, Some((processed, total)), Some(ratio));
    })?;
    let payload_bytes = match resp {
        ServiceResponse::MftSnapshotReady { payload_bytes, .. } => payload_bytes,
        ServiceResponse::Error { message, .. } => return Err(message),
        _ => return Err("[[errors.service.unexpectedScan]]".to_string()),
    };
    if payload_bytes > MAX_RESPONSE_FRAME_BYTES as u64 {
        return Err("[[errors.service.snapshotTooLarge]]".to_string());
    }

    let mut raw = vec![0u8; payload_bytes as usize];
    stream
        .read_exact(&mut raw, deadline)
        .map_err(|e| crate::msg!("errors.service.readSnapshot", e = e))?;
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
            _ => Err("Unexpected answer in QueryUsnJournal.".to_string()),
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
            _ => Err("Unexpected answer in ReadUsnRecords.".to_string()),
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

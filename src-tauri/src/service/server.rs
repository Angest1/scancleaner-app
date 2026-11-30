//! Read-only metadata server: bounded concurrency, deadlines on every operation and
//! operating-system authentication of each client.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{RevertToSelf, TOKEN_QUERY};
use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

use crate::index::snapshot::encode_volume_snapshot;
use crate::index::usn::{query_usn_journal_for_root, UsnJournalReader, WinUsnJournalReader};
use crate::scanner::derived::DerivedBuildContext;
use crate::scanner::drives::query_volume_meta;
use crate::scanner::mft::scan_volume_mft_direct;
use crate::scanner::model::{ScanEngineMode, ScanTree};

use super::pipe::{create_server_instance, PipeError, PipeStream, StopSignal};
use super::protocol::{
    build_pipe_sddl, decode_request_frame, encode_frame, parse_user_sid, ServiceRequest,
    ServiceResponse, MAX_REQUEST_FRAME_BYTES, MAX_RESPONSE_FRAME_BYTES, PIPE_NAME,
    PROTOCOL_VERSION,
};
use super::security::{token_user_sid, OwnedHandle};

/// Clients served at the same time. One extra instance is always listening, so the pipe name
/// is never free while the server runs.
pub const MAX_CLIENTS: u32 = 4;
const SCAN_TIME_LIMIT: Duration = Duration::from_secs(600);
/// A client that does not read its progress in this time has its scan cancelled.
const PROGRESS_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditEvent {
    PeerRejected,
    RequestRejected { reason: String },
    RequestFailed { operation: &'static str },
    WorkerPanicked,
}

pub struct PipeServerConfig {
    pub pipe_name: String,
    pub sddl: String,
    pub allowed_sid: String,
    pub request_timeout: Duration,
    pub response_timeout: Duration,
}

impl PipeServerConfig {
    pub fn for_service(allowed_sid: &str) -> Result<Self, String> {
        Ok(Self {
            pipe_name: PIPE_NAME.to_string(),
            sddl: build_pipe_sddl(allowed_sid)?,
            allowed_sid: parse_user_sid(allowed_sid)?,
            request_timeout: Duration::from_secs(5),
            response_timeout: Duration::from_secs(60),
        })
    }
}

/// Serves until `stop` is set. Fails if another process already owns the pipe name.
pub fn run_pipe_server(
    cfg: &PipeServerConfig,
    stop: &StopSignal,
    on_ready: impl FnOnce(),
    audit: &(dyn Fn(AuditEvent) + Sync),
) -> Result<(), String> {
    let instances = MAX_CLIENTS + 1;
    let mut listener = create_server_instance(&cfg.pipe_name, &cfg.sddl, true, instances, stop)?;
    on_ready();

    let active = AtomicU32::new(0);
    let scan_busy = AtomicBool::new(false);

    std::thread::scope(|scope| {
        loop {
            // Take a slot first: the next instance can then always be created.
            while active.load(Ordering::SeqCst) >= MAX_CLIENTS {
                if stop.wait(Duration::from_millis(50)) {
                    return Ok(());
                }
            }
            match listener.accept() {
                Ok(()) => {}
                Err(PipeError::Stopped) => return Ok(()),
                Err(e) => return Err(format!("Error accepting connections: {e}")),
            }
            let next = create_server_instance(&cfg.pipe_name, &cfg.sddl, false, instances, stop)?;
            let stream = std::mem::replace(&mut listener, next);

            active.fetch_add(1, Ordering::SeqCst);
            let (active, scan_busy) = (&active, &scan_busy);
            scope.spawn(move || {
                let served = catch_unwind(AssertUnwindSafe(|| {
                    serve_client(&stream, cfg, stop, scan_busy, audit);
                }));
                if served.is_err() {
                    audit(AuditEvent::WorkerPanicked);
                }
                stream.disconnect();
                drop(stream);
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
    })
}

/// SID of the connected client, taken from its token. Only valid after a first read.
fn client_sid(pipe: HANDLE) -> Result<String, String> {
    unsafe { ImpersonateNamedPipeClient(pipe) }
        .map_err(|e| format!("ImpersonateNamedPipeClient failed: {e}"))?;
    let mut token = HANDLE::default();
    let opened = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token) };
    if unsafe { RevertToSelf() }.is_err() {
        // Never keep running under somebody else's identity.
        std::process::abort();
    }
    opened.map_err(|e| format!("OpenThreadToken failed: {e}"))?;
    let token = OwnedHandle(token);
    token_user_sid(token.0)
}

fn serve_client(
    stream: &PipeStream,
    cfg: &PipeServerConfig,
    stop: &StopSignal,
    scan_busy: &AtomicBool,
    audit: &(dyn Fn(AuditEvent) + Sync),
) {
    let reject = |reason: &str| {
        audit(AuditEvent::RequestRejected {
            reason: reason.to_string(),
        });
    };
    let deadline = Instant::now() + cfg.request_timeout;

    let mut len_buf = [0u8; 4];
    match stream.read_exact(&mut len_buf, deadline) {
        Ok(()) => {}
        Err(PipeError::Timeout) => return reject("no request in time"),
        Err(_) => return,
    }
    match client_sid(stream.handle()) {
        Ok(sid) if sid == cfg.allowed_sid => {}
        _ => return audit(AuditEvent::PeerRejected),
    }

    let req_len = u32::from_le_bytes(len_buf) as usize;
    let request = if req_len == 0 || req_len > MAX_REQUEST_FRAME_BYTES {
        Err(("invalid_frame", "Frame length out of range."))
    } else {
        let mut req_buf = vec![0u8; req_len];
        match stream.read_exact(&mut req_buf, deadline) {
            Ok(()) => {
                decode_request_frame(&req_buf).map_err(|_| ("validation_error", "Invalid request."))
            }
            Err(PipeError::Timeout) => return reject("incomplete request"),
            Err(_) => return,
        }
    };

    let (operation, outcome) = match request {
        Ok(req) => execute(req, stream, stop, scan_busy),
        Err((code, message)) => {
            reject(message);
            ("invalid", Err(error(code, message.to_string())))
        }
    };

    let deadline = Instant::now() + cfg.response_timeout;
    let sent = match outcome {
        Ok(Reply::Json(resp)) => send_json(stream, &resp, deadline),
        Ok(Reply::Snapshot(head, header, payload)) => send_json(stream, &head, deadline)
            .and_then(|()| {
                stream
                    .write_all(&header, deadline)
                    .map_err(|e| e.to_string())
            })
            .and_then(|()| {
                stream
                    .write_all(&payload, deadline)
                    .map_err(|e| e.to_string())
            }),
        Err(resp) => {
            if operation != "invalid" {
                audit(AuditEvent::RequestFailed { operation });
            }
            send_json(stream, &resp, deadline)
        }
    };
    if sent.is_ok() {
        stream.wait_peer_close(deadline);
    }
}

enum Reply {
    Json(ServiceResponse),
    Snapshot(ServiceResponse, [u8; 64], Vec<u8>),
}

fn error(code: &str, message: String) -> ServiceResponse {
    ServiceResponse::Error {
        code: code.to_string(),
        message,
    }
}

fn execute(
    req: ServiceRequest,
    stream: &PipeStream,
    stop: &StopSignal,
    scan_busy: &AtomicBool,
) -> (&'static str, Result<Reply, ServiceResponse>) {
    match req {
        ServiceRequest::Ping => (
            "ping",
            Ok(Reply::Json(ServiceResponse::Pong {
                protocol_version: PROTOCOL_VERSION,
                read_only: true,
            })),
        ),
        ServiceRequest::QueryUsnJournal { drive_letter } => (
            "query_usn_journal",
            query_usn_journal_for_root(&drive_root(drive_letter))
                .map(|info| Reply::Json(ServiceResponse::UsnJournal { info }))
                .map_err(|m| error("usn_query_failed", m)),
        ),
        ServiceRequest::ReadUsnRecords {
            drive_letter,
            journal_id,
            start_usn,
        } => (
            "read_usn_records",
            WinUsnJournalReader
                .read_records(&drive_root(drive_letter), journal_id, start_usn)
                .map(|(events, next_usn)| {
                    Reply::Json(ServiceResponse::UsnRecords { events, next_usn })
                })
                .map_err(|m| error("usn_read_failed", m)),
        ),
        ServiceRequest::ScanMft {
            drive_letter,
            include_ads,
        } => {
            // One full scan at a time: it is the only operation heavy on memory and disk.
            if scan_busy.swap(true, Ordering::SeqCst) {
                let busy = error("busy", "[[errors.service.scanBusy]]".to_string());
                return ("scan_mft", Err(busy));
            }
            let _busy = ResetOnDrop(scan_busy);
            (
                "scan_mft",
                scan(drive_letter, include_ads, stream, stop).and_then(|tree| pack(&tree)),
            )
        }
    }
}

struct ResetOnDrop<'a>(&'a AtomicBool);

impl Drop for ResetOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn drive_root(letter: char) -> String {
    format!("{}:\\", letter.to_ascii_uppercase())
}

/// Scans the MFT, telling the client how far it is; cancelled when the client leaves, the service stops or time runs out.
fn scan(
    drive_letter: char,
    include_ads: bool,
    stream: &PipeStream,
    stop: &StopSignal,
) -> Result<ScanTree, ServiceResponse> {
    struct Watched<'a, 'b>(&'a PipeStream<'b>);
    // SAFETY: while the scan runs only the watching thread uses the stream.
    unsafe impl Sync for Watched<'_, '_> {}
    impl Watched<'_, '_> {
        fn alive(&self) -> bool {
            self.0.peer_alive()
        }
        fn send(&self, progress: &ServiceResponse) -> bool {
            let deadline = Instant::now() + PROGRESS_WRITE_TIMEOUT;
            send_json(self.0, progress, deadline).is_ok()
        }
    }

    let root = drive_root(drive_letter);
    let (_, _, _, serial) = query_volume_meta(&root);
    let ctx = DerivedBuildContext::load_default();
    let cancel = Arc::new(AtomicBool::new(false));
    let finished = AtomicBool::new(false);
    let latest: Mutex<Option<ServiceResponse>> = Mutex::new(None);
    let watched = Watched(stream);
    let deadline = Instant::now() + SCAN_TIME_LIMIT;

    let scanned = std::thread::scope(|s| {
        let (watched, finished, latest) = (&watched, &finished, &latest);
        let watch_cancel = cancel.clone();
        s.spawn(move || {
            while !finished.load(Ordering::SeqCst) {
                if stop.wait(Duration::from_millis(200))
                    || !watched.alive()
                    || Instant::now() >= deadline
                {
                    watch_cancel.store(true, Ordering::SeqCst);
                    return;
                }
                // Taken before writing: the scan never waits for a slow client.
                let next = latest.lock().ok().and_then(|mut l| l.take());
                if next.is_some_and(|p| !watched.send(&p)) {
                    watch_cancel.store(true, Ordering::SeqCst);
                    return;
                }
            }
        });
        let _done = SetOnDrop(finished);
        scan_volume_mft_direct(
            PathBuf::from(&root),
            serial,
            include_ads,
            cancel.clone(),
            &ctx,
            ScanEngineMode::MftService,
            |p| {
                if let (Some(processed), Some(total), Ok(mut l)) =
                    (p.mft_processed, p.mft_total, latest.lock())
                {
                    *l = Some(ServiceResponse::ScanProgress {
                        processed,
                        total,
                        files: p.scanned_files,
                    });
                }
            },
        )
    });

    let mut tree = scanned.map_err(|m| error("mft_scan_failed", m))?;
    if cancel.load(Ordering::SeqCst) {
        return Err(error(
            "cancelled",
            "[[errors.service.scanCancelled]]".to_string(),
        ));
    }
    if let Ok(info) = query_usn_journal_for_root(&root) {
        tree.usn_journal_id = info.usn_journal_id;
        tree.last_usn = info.next_usn;
    }
    Ok(tree)
}

struct SetOnDrop<'a>(&'a AtomicBool);

impl Drop for SetOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn pack(tree: &ScanTree) -> Result<Reply, ServiceResponse> {
    let (header, payload) =
        encode_volume_snapshot(tree).map_err(|m| error("serialize_error", m))?;
    let total = header.len() + payload.len();
    if total > MAX_RESPONSE_FRAME_BYTES {
        return Err(error(
            "response_too_large",
            "[[errors.service.protocolLimit]]".to_string(),
        ));
    }
    let head = ServiceResponse::MftSnapshotReady {
        payload_bytes: total as u64,
        usn_journal_id: tree.usn_journal_id,
        last_usn: tree.last_usn,
    };
    Ok(Reply::Snapshot(head, header, payload))
}

fn send_json(stream: &PipeStream, resp: &ServiceResponse, deadline: Instant) -> Result<(), String> {
    let raw = serde_json::to_vec(resp).map_err(|e| e.to_string())?;
    let frame = match encode_frame(&raw) {
        Ok(f) => f,
        Err(m) => encode_frame(
            &serde_json::to_vec(&error("response_too_large", m)).map_err(|e| e.to_string())?,
        )?,
    };
    stream
        .write_all(&frame, deadline)
        .map_err(|e| e.to_string())
}

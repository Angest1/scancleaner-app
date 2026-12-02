use serde::{Deserialize, Serialize};

use crate::index::usn::{UsnEvent, UsnJournalInfo};

pub const SERVICE_NAME: &str = "ScanCleanerIndexService";
pub const SERVICE_DISPLAY_NAME: &str = "ScanCleaner MFT/USN Read-Only Indexer";
pub const PIPE_NAME: &str = r"\\.\pipe\ScanCleanerIndexSvc_v4";
/// Version 4: the snapshot the service sends is `SNAPSHOT_VERSION` 2 (hidden and system flags).
/// A service of an older version listens on another pipe and is never spoken to.
pub const PROTOCOL_VERSION: u32 = 4;
/// Pipes of the versions this app no longer speaks. Only their existence is looked at, to tell
/// the user that the installed service is old; nothing is ever sent to them.
pub const LEGACY_PIPE_NAMES: [&str; 1] = [r"\\.\pipe\ScanCleanerIndexSvc_v3"];
pub const MAX_REQUEST_FRAME_BYTES: usize = 4096;
pub const MAX_RESPONSE_FRAME_BYTES: usize = 128 * 1024 * 1024; // 128 MB max compressed snapshot

/// Rights a client gets on the pipe: read, write, query and synchronize. It is
/// `FILE_GENERIC_READ | FILE_GENERIC_WRITE` without `FILE_CREATE_PIPE_INSTANCE` (0x4),
/// `WRITE_DAC`, `WRITE_OWNER` or `DELETE`, so a client can neither serve the name nor
/// change its access list.
pub const PIPE_CLIENT_ACCESS: u32 = 0x0012_019b;

/// Strictly read-only metadata requests accepted by the indexing service.
/// No write, delete, rename, or process-launch opcodes exist in this protocol.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ServiceRequest {
    Ping,
    QueryUsnJournal {
        drive_letter: char,
    },
    ReadUsnRecords {
        drive_letter: char,
        journal_id: u64,
        start_usn: i64,
    },
    ScanMft {
        drive_letter: char,
        include_ads: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ServiceResponse {
    Pong {
        protocol_version: u32,
        read_only: bool,
    },
    UsnJournal {
        info: UsnJournalInfo,
    },
    UsnRecords {
        events: Vec<UsnEvent>,
        next_usn: i64,
    },
    /// Zero or more of these precede the final answer to `ScanMft`.
    ScanProgress {
        processed: u64,
        total: u64,
        files: u64,
    },
    /// Base64 or raw binary length-prefixed snapshot bytes follow on the pipe
    MftSnapshotReady {
        payload_bytes: u64,
        usn_journal_id: u64,
        last_usn: i64,
    },
    Error {
        code: String,
        message: String,
    },
}

/// Validates every incoming client request before execution.
pub fn validate_request(req: &ServiceRequest) -> Result<(), String> {
    match req {
        ServiceRequest::Ping => Ok(()),
        ServiceRequest::QueryUsnJournal { drive_letter }
        | ServiceRequest::ScanMft { drive_letter, .. } => validate_drive_letter(*drive_letter),
        ServiceRequest::ReadUsnRecords {
            drive_letter,
            start_usn,
            ..
        } => {
            validate_drive_letter(*drive_letter)?;
            if *start_usn < 0 {
                return Err("start_usn cannot be negative.".to_string());
            }
            Ok(())
        }
    }
}

pub fn validate_drive_letter(ch: char) -> Result<(), String> {
    if ch.is_ascii_alphabetic() {
        Ok(())
    } else {
        Err(format!("Invalid drive letter: '{ch}'"))
    }
}

/// Accepts only the SID of one user account: local or domain (`S-1-5-21-…`, four
/// sub-authorities) or Entra ID (`S-1-12-1-…`, four). Groups and well-known SIDs such as
/// Everyone, Users or Administrators are rejected.
pub fn parse_user_sid(raw: &str) -> Result<String, String> {
    let err = || "Invalid user SID.".to_string();
    let sid = raw.trim();
    let parts: Vec<&str> = sid
        .strip_prefix("S-1-")
        .ok_or_else(err)?
        .split('-')
        .collect();
    let valid_family = matches!(parts.as_slice(), ["5", "21", ..] | ["12", "1", ..]);
    let valid_numbers = parts.iter().all(|p| {
        !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u32>().is_ok()
    });
    if !valid_family || !valid_numbers || parts.len() != 6 {
        return Err(err());
    }
    // Domain-relative ids below 1000 are built-in accounts and groups (500 = Administrator,
    // 512 = Domain Admins, 513 = Domain Users…). Only the built-in administrator is a user.
    let rid: u32 = parts[5].parse().map_err(|_| err())?;
    if parts[0] == "5" && rid < 1000 && rid != 500 {
        return Err(err());
    }
    Ok(sid.to_string())
}

/// Builds the pipe security descriptor: owned by SYSTEM, protected, network logons denied,
/// SYSTEM full control and the installing user limited to [`PIPE_CLIENT_ACCESS`].
pub fn build_pipe_sddl(allowed_user_sid: &str) -> Result<String, String> {
    let sid = parse_user_sid(allowed_user_sid)?;
    Ok(format!(
        "O:SYG:SYD:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;0x{PIPE_CLIENT_ACCESS:08x};;;{sid})"
    ))
}

pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, String> {
    if payload.len() > MAX_RESPONSE_FRAME_BYTES {
        return Err("The frame exceeds the maximum size.".to_string());
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn decode_request_frame(raw: &[u8]) -> Result<ServiceRequest, String> {
    if raw.len() > MAX_REQUEST_FRAME_BYTES {
        return Err("The request exceeds MAX_REQUEST_FRAME_BYTES.".to_string());
    }
    let req: ServiceRequest =
        serde_json::from_slice(raw).map_err(|e| format!("Invalid request JSON: {e}"))?;
    validate_request(&req)?;
    Ok(req)
}

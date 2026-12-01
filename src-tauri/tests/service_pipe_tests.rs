//! Drives the real named-pipe server inside the test process, with a unique pipe name and an
//! access list for the current user. Nothing is installed and no elevation is needed.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use scancleaner_lib::index::snapshot::{
    encode_volume_snapshot, load_volume_snapshot_from_bytes, save_volume_snapshot,
};
use scancleaner_lib::scanner::model::{FileSystemType, ScanTree};
use scancleaner_lib::service::client::{exchange, exchange_scan, old_service_only, verify_server};
use scancleaner_lib::service::pipe::{
    connect_client, create_server_instance, pipe_exists, PipeError, PipeStream, StopSignal,
};
use scancleaner_lib::service::protocol::{
    build_pipe_sddl, encode_frame, ServiceRequest, ServiceResponse, LEGACY_PIPE_NAMES,
    MAX_REQUEST_FRAME_BYTES, PIPE_CLIENT_ACCESS, PIPE_NAME, PROTOCOL_VERSION,
};
use scancleaner_lib::service::security::current_user_sid_string;
use scancleaner_lib::service::server::{
    run_pipe_server, AuditEvent, PipeServerConfig, MAX_CLIENTS,
};

const PIPE_PREFIX: &str = "\\\\.\\pipe\\";

const CONNECT: Duration = Duration::from_secs(2);

/// Same shape as the production list, owned by the test user instead of SYSTEM. The server and
/// the client are the same user here, so the server's own grant must allow new instances.
fn test_config(allowed_sid: &str) -> PipeServerConfig {
    let me = current_user_sid_string().unwrap();
    PipeServerConfig {
        pipe_name: format!(r"\\.\pipe\ScanCleanerTest-{}", uuid::Uuid::new_v4()),
        sddl: format!("D:P(D;;GA;;;NU)(A;;GA;;;{me})"),
        allowed_sid: allowed_sid.to_string(),
        request_timeout: Duration::from_millis(600),
        response_timeout: Duration::from_secs(5),
    }
}

/// Runs `body` against a live server, then stops it and returns what was audited. Fails if the
/// server does not stop promptly or ends with an error.
fn with_server(cfg: &PipeServerConfig, body: impl FnOnce()) -> Vec<AuditEvent> {
    let stop = StopSignal::new().unwrap();
    let events = Mutex::new(Vec::new());
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();

    std::thread::scope(|s| {
        let server = s.spawn(|| {
            run_pipe_server(cfg, &stop, || ready_tx.send(()).unwrap(), &|e| {
                events.lock().unwrap().push(e)
            })
        });
        ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
        let stopping = Instant::now();
        stop.set();
        let served = server.join().unwrap();
        if let Err(panic) = outcome {
            std::panic::resume_unwind(panic);
        }
        served.unwrap();
        assert!(stopping.elapsed() < Duration::from_secs(3), "slow stop");
    });
    events.into_inner().unwrap()
}

fn connect(cfg: &PipeServerConfig) -> PipeStream<'static> {
    connect_client(&cfg.pipe_name, CONNECT).unwrap()
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(4)
}

fn assert_ping_works(cfg: &PipeServerConfig) {
    assert_ping_works_by(cfg, CONNECT, soon());
}

fn assert_ping_works_by(cfg: &PipeServerConfig, connect_timeout: Duration, deadline: Instant) {
    let stream = connect_client(&cfg.pipe_name, connect_timeout).unwrap();
    let resp = exchange(&stream, &ServiceRequest::Ping, deadline).unwrap();
    assert!(
        matches!(
            resp,
            ServiceResponse::Pong {
                protocol_version: PROTOCOL_VERSION,
                read_only: true
            }
        ),
        "{resp:?}"
    );
}

fn read_error_code(stream: &PipeStream) -> String {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len, soon()).unwrap();
    let mut body = vec![0u8; u32::from_le_bytes(len) as usize];
    stream.read_exact(&mut body, soon()).unwrap();
    match serde_json::from_slice(&body).unwrap() {
        ServiceResponse::Error { code, .. } => code,
        other => panic!("expected an error, got {other:?}"),
    }
}

#[test]
fn authorized_client_is_served_repeatedly() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    let events = with_server(&cfg, || {
        for _ in 0..12 {
            assert_ping_works(&cfg);
        }
    });
    assert_eq!(events, vec![]);
}

#[test]
fn client_whose_token_is_not_the_allowed_user_gets_nothing() {
    let cfg = test_config("S-1-5-21-1-2-3-1001");
    let events = with_server(&cfg, || {
        let err = exchange(&connect(&cfg), &ServiceRequest::Ping, soon()).unwrap_err();
        assert!(err.contains("connection closed"), "{err}");
    });
    assert_eq!(events, vec![AuditEvent::PeerRejected]);
}

#[test]
fn second_server_cannot_claim_a_name_in_use() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    let squatter_stop = StopSignal::new().unwrap();
    let _squatter =
        create_server_instance(&cfg.pipe_name, &cfg.sddl, true, 5, &squatter_stop).unwrap();

    let stop = StopSignal::new().unwrap();
    let outcome = run_pipe_server(&cfg, &stop, || panic!("must not be ready"), &|_| {});
    assert!(outcome.is_err());
}

#[test]
fn client_refuses_a_server_that_is_not_the_registered_service() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    with_server(&cfg, || {
        // Owned by the test user, not by SYSTEM: exactly what a squatter can offer.
        assert!(verify_server(&connect(&cfg)).is_err());
    });
}

#[test]
fn silent_clients_neither_block_others_nor_hold_their_slot() {
    // On a saturated machine Windows can take seconds to run a new worker thread, so this
    // relies on which events happened and not on a short stopwatch.
    const PATIENCE: Duration = Duration::from_secs(10);

    // Far beyond the patience: a ping that had to wait for a silent client would fail.
    let mut cfg = test_config(&current_user_sid_string().unwrap());
    cfg.request_timeout = 6 * PATIENCE;
    let events = with_server(&cfg, || {
        // Three on purpose, not derived from the limit under test.
        let _silent: Vec<_> = (0..3).map(|_| connect(&cfg)).collect();
        std::thread::sleep(Duration::from_millis(150));
        assert_ping_works_by(&cfg, CONNECT, Instant::now() + PATIENCE);
    });
    // None was dropped: all of them still held their slot when the ping was served.
    assert_eq!(events, vec![]);

    let cfg = test_config(&current_user_sid_string().unwrap());
    let events = with_server(&cfg, || {
        // One deadline for everything: all slots must be released twice before the ping.
        let deadline = Instant::now() + PATIENCE;
        let left = || deadline.saturating_duration_since(Instant::now());
        let _idle: Vec<_> = (0..2 * MAX_CLIENTS)
            .map(|_| connect_client(&cfg.pipe_name, left()).unwrap())
            .collect();
        assert_ping_works_by(&cfg, left(), deadline);
    });
    let timed_out = AuditEvent::RequestRejected {
        reason: "no request in time".to_string(),
    };
    // The idle clients never left, so only their timeout can have freed the slots.
    assert!(events.len() > MAX_CLIENTS as usize, "{events:?}");
    assert!(events.iter().all(|e| *e == timed_out), "{events:?}");
}

#[test]
fn oversized_truncated_and_unknown_frames_are_rejected() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    let events = with_server(&cfg, || {
        for len in [0u32, MAX_REQUEST_FRAME_BYTES as u32 + 1, u32::MAX] {
            let c = connect(&cfg);
            c.write_all(&len.to_le_bytes(), soon()).unwrap();
            assert_eq!(read_error_code(&c), "invalid_frame");
        }

        for body in [
            &br#"{"op":"delete_file","path":"C:\\x"}"#[..],
            &br#"{"op":"scan_mft","drive_letter":"C","include_ads":false,"x":1}"#[..],
            &br#"{"op":"query_usn_journal","drive_letter":"\\"}"#[..],
            &b"\xff\xfe\x00"[..],
        ] {
            let c = connect(&cfg);
            c.write_all(&(body.len() as u32).to_le_bytes(), soon())
                .unwrap();
            c.write_all(body, soon()).unwrap();
            assert_eq!(read_error_code(&c), "validation_error");
        }

        // Announces 100 bytes, sends 3 and stays: cut off by the deadline.
        let c = connect(&cfg);
        c.write_all(&100u32.to_le_bytes(), soon()).unwrap();
        c.write_all(b"{}}", soon()).unwrap();
        let mut byte = [0u8; 1];
        assert_eq!(c.read_exact(&mut byte, soon()), Err(PipeError::Closed));

        assert_ping_works(&cfg);
    });
    assert!(events.contains(&AuditEvent::RequestRejected {
        reason: "incomplete request".to_string()
    }));
}

#[test]
fn client_gives_up_on_a_server_that_never_answers() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    let stop = StopSignal::new().unwrap();
    let _mute = create_server_instance(&cfg.pipe_name, &cfg.sddl, true, 1, &stop).unwrap();

    let started = Instant::now();
    let deadline = started + Duration::from_millis(300);
    let err = exchange(&connect(&cfg), &ServiceRequest::Ping, deadline).unwrap_err();
    assert!(err.contains("timed out"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn scan_progress_frames_are_reported_in_order_before_the_answer() {
    let cfg = test_config(&current_user_sid_string().unwrap());
    let stop = StopSignal::new().unwrap();
    let server = create_server_instance(&cfg.pipe_name, &cfg.sddl, true, 1, &stop).unwrap();
    let frame = |r: &ServiceResponse| encode_frame(&serde_json::to_vec(r).unwrap()).unwrap();
    let mut sent = Vec::new();
    for processed in [10, 60, 100] {
        sent.extend(frame(&ServiceResponse::ScanProgress {
            processed,
            total: 100,
            files: processed * 2,
        }));
    }
    sent.extend(frame(&ServiceResponse::Error {
        code: "cancelled".to_string(),
        message: String::new(),
    }));

    let client = connect(&cfg);
    server.accept().unwrap();
    server.write_all(&sent, soon()).unwrap();
    let seen = Mutex::new(Vec::new());
    let req = ServiceRequest::ScanMft {
        drive_letter: 'C',
        include_ads: false,
    };
    let answer = exchange_scan(&client, &req, soon(), |p, t, f| {
        seen.lock().unwrap().push((p, t, f));
    })
    .unwrap();
    assert_eq!(
        seen.into_inner().unwrap(),
        [(10, 100, 20), (60, 100, 120), (100, 100, 200)]
    );
    assert!(matches!(answer, ServiceResponse::Error { .. }));
}

#[test]
fn production_access_list_lets_the_user_connect_but_not_serve_the_name() {
    let me = current_user_sid_string().unwrap();
    // The production list minus its SYSTEM owner, which only SYSTEM may assign.
    let production = build_pipe_sddl(&me).unwrap();
    let sddl = production.strip_prefix("O:SYG:SY").unwrap();
    let name = format!(r"\\.\pipe\ScanCleanerTest-{}", uuid::Uuid::new_v4());
    let stop = StopSignal::new().unwrap();
    let _first = create_server_instance(&name, sddl, true, 5, &stop).unwrap();

    assert!(create_server_instance(&name, sddl, false, 5, &stop).is_err());
    connect_client(&name, CONNECT).unwrap();
    assert_eq!(PIPE_CLIENT_ACCESS & 0x4, 0);
}

#[test]
fn snapshot_sent_in_memory_is_identical_to_the_file_format() {
    let mut tree = ScanTree::new("C:\\".into(), 0xAABB_CCDD, FileSystemType::Ntfs);
    tree.usn_journal_id = 7;
    tree.last_usn = 99;
    let (header, payload) = encode_volume_snapshot(&tree).unwrap();
    let mut bytes = header.to_vec();
    bytes.extend_from_slice(&payload);

    let dir = tempfile::tempdir().unwrap();
    let path = save_volume_snapshot(&tree, dir.path()).unwrap();
    let mut on_disk = std::fs::read(path).unwrap();
    // Bytes 32..40 are the creation time.
    on_disk[32..40].copy_from_slice(&bytes[32..40]);
    assert_eq!(on_disk, bytes);

    let (loaded, meta) = load_volume_snapshot_from_bytes(bytes.clone(), Some(0xAABB_CCDD)).unwrap();
    assert_eq!((loaded.usn_journal_id, meta.last_usn), (7, 99));
    assert!(load_volume_snapshot_from_bytes(bytes.clone(), Some(1)).is_err());
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    assert!(load_volume_snapshot_from_bytes(bytes, None).is_err());
    assert!(load_volume_snapshot_from_bytes(vec![0; 10], None).is_err());
}

/// Manual check against the installed service, from a non-elevated process:
/// `cargo test --test service_pipe_tests -- --ignored --nocapture`
#[test]
#[ignore = "needs the index service installed and running on this machine"]
fn manual_installed_service_works_end_to_end() {
    use scancleaner_lib::elevation::is_elevated;
    use scancleaner_lib::index::usn::UsnJournalReader;
    use scancleaner_lib::scanner::derived::DerivedBuildContext;
    use scancleaner_lib::scanner::drives::list_drives;
    use scancleaner_lib::service::client::{
        ping_service, try_scan_volume_via_service, ServiceUsnJournalReader,
    };
    use scancleaner_lib::service::protocol::PIPE_NAME;

    assert!(!is_elevated(), "run it without elevation");
    assert!(
        ping_service(),
        "service not reachable, not trusted or other version"
    );

    // Neither the installed service's name nor a new instance of it can be taken.
    let stop = StopSignal::new().unwrap();
    for first in [true, false] {
        let sddl = "D:P(A;;GA;;;WD)";
        assert!(create_server_instance(PIPE_NAME, sddl, first, 5, &stop).is_err());
    }
    let c = connect_client(PIPE_NAME, CONNECT).unwrap();
    verify_server(&c).unwrap();
    c.write_all(&u32::MAX.to_le_bytes(), soon()).unwrap();
    assert_eq!(read_error_code(&c), "invalid_frame");

    let ctx = DerivedBuildContext::load_default();
    for drive in list_drives(false)
        .into_iter()
        .filter(|d| d.fs_type == FileSystemType::Ntfs)
    {
        let root = drive.root_path.as_str();
        match ServiceUsnJournalReader.query_journal(root) {
            Ok(info) => println!("{root} usn: active, next {}", info.next_usn),
            Err(e) => println!("{root} usn: {e}"),
        }
        let started = Instant::now();
        let ratios = Mutex::new(Vec::new());
        let tree = try_scan_volume_via_service(root, drive.volume_serial, false, &ctx, |p| {
            ratios.lock().unwrap().extend(p.progress_ratio);
        })
        .unwrap();
        let ratios = ratios.into_inner().unwrap();
        println!("{root} progress: {ratios:.2?}");
        assert!(ratios.windows(2).all(|w| w[0] <= w[1]));
        println!(
            "{root} mft: {} nodes, engine {:?}, {:?}",
            tree.len(),
            tree.stats.engine_mode,
            started.elapsed()
        );
        assert!(tree.len() > 1);
    }

    // A file created now must show up in the journal of its volume.
    let dir = tempfile::tempdir().unwrap();
    let root = format!("{}\\", &dir.path().to_string_lossy()[..2]);
    let before = ServiceUsnJournalReader.query_journal(&root).unwrap();
    let name = format!("sc-usn-{}.tmp", uuid::Uuid::new_v4());
    std::fs::write(dir.path().join(&name), b"x").unwrap();
    let (events, next) = ServiceUsnJournalReader
        .read_records(&root, before.usn_journal_id, before.next_usn)
        .unwrap();
    assert!(next > before.next_usn);
    assert!(events.iter().any(|e| e.file_name == name));
    assert!(ping_service());
}

/// The pipe carries the version, so a service of another version is never spoken to.
#[test]
fn the_pipe_name_carries_the_protocol_version_and_the_old_ones_are_only_looked_at() {
    assert!(
        PROTOCOL_VERSION >= 4,
        "the snapshot of the service is version 2"
    );
    assert_eq!(
        PIPE_NAME,
        format!(r"{}ScanCleanerIndexSvc_v{PROTOCOL_VERSION}", PIPE_PREFIX)
    );
    assert!(!LEGACY_PIPE_NAMES.contains(&PIPE_NAME));
}

/// A service of an older version listens on its own pipe: the app sees it, does not use it and
/// says it has to be reinstalled. Nothing here touches the service of the machine.
#[test]
fn an_old_service_is_noticed_without_being_spoken_to() {
    let sid = current_user_sid_string().unwrap();
    let (old, current) = (test_config(&sid), test_config(&sid));
    let legacy = [old.pipe_name.as_str()];

    assert!(!pipe_exists(&old.pipe_name));
    assert!(
        !old_service_only(&current.pipe_name, &legacy),
        "nothing runs"
    );
    let events = with_server(&old, || {
        assert!(pipe_exists(&old.pipe_name));
        assert!(old_service_only(&current.pipe_name, &legacy));
        with_server(&current, || {
            assert!(
                !old_service_only(&current.pipe_name, &legacy),
                "once the current one answers, the old one does not matter"
            );
            assert_ping_works(&current);
        });
    });
    // The look at the old pipe does not count as a client: it never connected.
    assert!(events.is_empty(), "{events:?}");
    assert!(!pipe_exists(&old.pipe_name), "gone once it stops");
}

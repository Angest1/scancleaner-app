//! One instance at a time: a lock for scheduled runs, and a per-user pipe through which a second
//! process hands its request to the open app. The index service's pipe is read-only and is not
//! involved.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
};

use crate::service::pipe::{connect_client, create_server_instance, PipeStream, StopSignal};
use crate::service::protocol::{encode_frame, parse_user_sid, PIPE_CLIENT_ACCESS};
use crate::service::security::{
    current_user_sid_string, kernel_object_owner_sid, wide, OwnedHandle,
};

use super::runner::RunOutcome;

pub const APP_INSTANCE_MUTEX: &str = "Local\\ScanCleaner_SingleInstance_v1";
pub const USER_LOCK: &str = "Local\\ScanCleaner_ScheduledRun_v1";
pub const ELEVATED_LOCK: &str = "Local\\ScanCleaner_ScheduledRunElevated_v1";
const MAX_FRAME: usize = 4096;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_secs(2);

/// Held while a scheduled run is in progress; released by the system if the process ends.
pub struct RunLock(#[allow(dead_code)] OwnedHandle);

impl RunLock {
    /// `None` if another run holds it.
    pub fn acquire(name: &str) -> Option<Self> {
        let w = wide(name);
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(w.as_ptr())) }.ok()?;
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let handle = OwnedHandle(handle);
        (!exists).then_some(Self(handle))
    }
}

pub fn app_is_open() -> bool {
    let w = wide(APP_INSTANCE_MUTEX);
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(w.as_ptr())) } {
        Ok(h) => {
            drop(OwnedHandle(h));
            true
        }
        // An elevated instance may deny access: it still exists.
        Err(e) => e.code() == windows::Win32::Foundation::E_ACCESSDENIED,
    }
}

/// Closed set of requests. None carries commands or rules; the only path is one to look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum AppRequest {
    RunProfile {
        profile_id: String,
    },
    RunStatus {
        run_id: String,
    },
    OpenRun {
        run_id: String,
    },
    ConfigChanged,
    /// Show the window.
    Show,
    /// Show one of [`crate::startup::OPEN_PAGES`].
    OpenPage {
        page: String,
    },
    /// Show a folder, checked again by [`crate::startup::check_folder`]. Nothing is done to it.
    OpenFolder {
        folder: String,
    },
    /// A toast of this very process was confirmed; the token is single use.
    QuickClean {
        token: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AppResponse {
    Accepted { run_id: String },
    Running,
    Finished { outcome: RunOutcome },
    Busy,
    Ok,
    Error { message: String },
}

fn pipe_name(sid: &str) -> Result<String, String> {
    let mut session = 0u32;
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }
        .map_err(|e| e.message())?;
    Ok(format!(r"\\.\pipe\ScanCleanerApp_{sid}_{session}"))
}

fn user_sid() -> Result<String, String> {
    parse_user_sid(&current_user_sid_string()?)
}

fn read_frame(stream: &PipeStream, deadline: Instant) -> Result<Vec<u8>, String> {
    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head, deadline)
        .map_err(|e| format!("{e:?}"))?;
    let len = u32::from_le_bytes(head) as usize;
    if len > MAX_FRAME {
        return Err("[[errors.delegate.tooLarge]]".to_string());
    }
    let mut body = vec![0u8; len];
    stream
        .read_exact(&mut body, deadline)
        .map_err(|e| format!("{e:?}"))?;
    Ok(body)
}

fn write_frame<T: Serialize>(
    stream: &PipeStream,
    msg: &T,
    deadline: Instant,
) -> Result<(), String> {
    let body = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    stream
        .write_all(&encode_frame(&body)?, deadline)
        .map_err(|e| format!("{e:?}"))
}

pub fn send_to_app(req: &AppRequest) -> Result<AppResponse, String> {
    let sid = user_sid()?;
    let stream = connect_client(&pipe_name(&sid)?, CONNECT_TIMEOUT)
        .map_err(|_| "[[errors.delegate.noAnswer]]".to_string())?;
    // Another account could have created the name first.
    if kernel_object_owner_sid(stream.handle())? != sid {
        return Err("[[errors.delegate.otherAccount]]".to_string());
    }
    let deadline = Instant::now() + IO_TIMEOUT;
    write_frame(&stream, req, deadline)?;
    serde_json::from_slice(&read_frame(&stream, deadline)?).map_err(|e| e.to_string())
}

/// Serves requests until the process ends. An elevated app must not call this: a standard
/// process could then make it work with administrator rights.
pub fn serve(handle: impl Fn(AppRequest) -> AppResponse + Send + 'static) -> Result<(), String> {
    let sid = user_sid()?;
    let name = pipe_name(&sid)?;
    std::thread::Builder::new()
        .name("app-requests".to_string())
        .spawn(move || {
            let Ok(stop) = StopSignal::new() else { return };
            let sddl = format!("D:P(D;;GA;;;NU)(A;;0x{PIPE_CLIENT_ACCESS:08x};;;{sid})");
            let Ok(stream) = create_server_instance(&name, &sddl, true, 1, &stop) else {
                return;
            };
            while stream.accept().is_ok() {
                let deadline = Instant::now() + IO_TIMEOUT;
                if let Ok(raw) = read_frame(&stream, deadline) {
                    let response = match serde_json::from_slice::<AppRequest>(&raw) {
                        Ok(req) => handle(req),
                        Err(_) => AppResponse::Error {
                            message: "[[errors.delegate.invalidRequest]]".to_string(),
                        },
                    };
                    if write_frame(&stream, &response, deadline).is_ok() {
                        stream.wait_peer_close(deadline);
                    }
                }
                stream.disconnect();
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// What a scheduled process sees of the other instances.
pub trait InstanceLink {
    fn app_open(&self) -> bool;
    fn send(&self, req: &AppRequest) -> Result<AppResponse, String>;
    fn lock(&self) -> bool;
    fn wait(&self, d: Duration);
}

/// Holds the lock for the rest of the process.
#[derive(Default)]
pub struct WinLink(std::cell::RefCell<Option<RunLock>>);

impl InstanceLink for WinLink {
    fn app_open(&self) -> bool {
        app_is_open()
    }
    fn send(&self, req: &AppRequest) -> Result<AppResponse, String> {
        send_to_app(req)
    }
    fn lock(&self) -> bool {
        let lock = RunLock::acquire(USER_LOCK);
        let got = lock.is_some();
        *self.0.borrow_mut() = lock;
        got
    }
    fn wait(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Delegates to the open app, runs here, or leaves if another run is in progress.
pub fn run_or_delegate(
    link: &dyn InstanceLink,
    profile_id: &str,
    max_wait: Duration,
    run_here: impl FnOnce() -> RunOutcome,
) -> Result<RunOutcome, String> {
    if !link.app_open() {
        return Ok(if link.lock() {
            run_here()
        } else {
            RunOutcome::Omitida
        });
    }
    let run_id = match link.send(&AppRequest::RunProfile {
        profile_id: profile_id.to_string(),
    })? {
        AppResponse::Accepted { run_id } => run_id,
        AppResponse::Busy => return Ok(RunOutcome::Omitida),
        AppResponse::Error { message } => return Err(message),
        _ => return Err("[[errors.delegate.unexpected]]".to_string()),
    };
    let mut waited = Duration::ZERO;
    while waited < max_wait {
        link.wait(POLL);
        waited += POLL;
        match link.send(&AppRequest::RunStatus {
            run_id: run_id.clone(),
        })? {
            AppResponse::Running => {}
            AppResponse::Finished { outcome } => return Ok(outcome),
            AppResponse::Error { message } => return Err(message),
            _ => return Err("[[errors.delegate.unexpected]]".to_string()),
        }
    }
    Err("[[errors.delegate.timeout]]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakeLink {
        open: bool,
        free: bool,
        replies: RefCell<Vec<AppResponse>>,
        sent: RefCell<Vec<AppRequest>>,
    }

    impl FakeLink {
        fn new(open: bool, free: bool, replies: Vec<AppResponse>) -> Self {
            Self {
                open,
                free,
                replies: RefCell::new(replies),
                sent: RefCell::default(),
            }
        }
    }

    impl InstanceLink for FakeLink {
        fn app_open(&self) -> bool {
            self.open
        }
        fn send(&self, req: &AppRequest) -> Result<AppResponse, String> {
            self.sent.borrow_mut().push(req.clone());
            let mut r = self.replies.borrow_mut();
            if r.is_empty() {
                Err("sin respuesta".to_string())
            } else {
                Ok(r.remove(0))
            }
        }
        fn lock(&self) -> bool {
            self.free
        }
        fn wait(&self, _: Duration) {}
    }

    const WAIT: Duration = Duration::from_secs(60);

    #[test]
    fn delegates_to_the_open_app_and_returns_its_outcome() {
        let link = FakeLink::new(
            true,
            true,
            vec![
                AppResponse::Accepted {
                    run_id: "r".to_string(),
                },
                AppResponse::Running,
                AppResponse::Finished {
                    outcome: RunOutcome::Parcial,
                },
            ],
        );
        let out = run_or_delegate(&link, "p", WAIT, || panic!("no debe ejecutar aquí"));
        assert_eq!(out, Ok(RunOutcome::Parcial));
        assert_eq!(
            link.sent.borrow()[0],
            AppRequest::RunProfile {
                profile_id: "p".to_string()
            }
        );
    }

    #[test]
    fn leaves_if_another_run_is_in_progress() {
        let link = FakeLink::new(false, false, vec![]);
        let out = run_or_delegate(&link, "p", WAIT, || panic!("no debe ejecutar"));
        assert_eq!(out, Ok(RunOutcome::Omitida));
        let busy = FakeLink::new(true, true, vec![AppResponse::Busy]);
        let out = run_or_delegate(&busy, "p", WAIT, || panic!("no debe ejecutar"));
        assert_eq!(out, Ok(RunOutcome::Omitida));
    }

    #[test]
    fn runs_here_when_alone_and_fails_if_the_app_does_not_answer() {
        let link = FakeLink::new(false, true, vec![]);
        assert_eq!(
            run_or_delegate(&link, "p", WAIT, || RunOutcome::Exito),
            Ok(RunOutcome::Exito)
        );
        let mute = FakeLink::new(true, true, vec![]);
        assert!(run_or_delegate(&mute, "p", WAIT, || panic!("no debe ejecutar")).is_err());
    }

    #[test]
    fn the_lock_is_exclusive_and_released() {
        let name = format!("Local\\ScanCleanerTest_{}", uuid::Uuid::new_v4().simple());
        let first = RunLock::acquire(&name);
        assert!(first.is_some());
        assert!(RunLock::acquire(&name).is_none());
        drop(first);
        assert!(RunLock::acquire(&name).is_some());
    }

    /// Through a real pipe of its own, with the frames of the app.
    #[test]
    fn a_folder_crosses_the_pipe_as_it_is() {
        use crate::startup::{check_folder, MAX_FOLDER};
        let long = format!(r"C:\{}", vec!["carpeta larga"; 60].join("\\"));
        let longest = format!(r"C:\{}a", r"a\".repeat((MAX_FOLDER - 4) / 2));
        let name = format!(
            r"\\.\pipe\ScanCleanerTest_{}",
            uuid::Uuid::new_v4().simple()
        );
        let sid = user_sid().unwrap();
        for folder in [
            r"C:\",
            r"D:\Mis cosas\a & b",
            r"E:\Ñandú 日本語 😀",
            &long,
            &longest,
        ] {
            assert_eq!(check_folder(folder).as_deref(), Some(folder));
            let stop = StopSignal::new().unwrap();
            let sddl = format!("D:P(D;;GA;;;NU)(A;;0x{PIPE_CLIENT_ACCESS:08x};;;{sid})");
            let server = create_server_instance(&name, &sddl, true, 1, &stop).unwrap();
            let sent = AppRequest::OpenFolder {
                folder: folder.to_string(),
            };
            let (to, request) = (name.clone(), sent.clone());
            let client = std::thread::spawn(move || {
                let stream = connect_client(&to, CONNECT_TIMEOUT).unwrap();
                write_frame(&stream, &request, Instant::now() + IO_TIMEOUT).unwrap();
                read_frame(&stream, Instant::now() + IO_TIMEOUT).unwrap()
            });
            server.accept().unwrap();
            let deadline = Instant::now() + IO_TIMEOUT;
            let raw = read_frame(&server, deadline).unwrap();
            assert_eq!(serde_json::from_slice::<AppRequest>(&raw).unwrap(), sent);
            write_frame(&server, &AppResponse::Ok, deadline).unwrap();
            server.wait_peer_close(deadline);
            client.join().unwrap();
        }
    }

    #[test]
    fn requests_with_anything_extra_are_rejected() {
        let ok = r#"{"op":"run_profile","profile_id":"p"}"#;
        assert!(serde_json::from_str::<AppRequest>(ok).is_ok());
        for bad in [
            r#"{"op":"quick_clean","token":"t","profile_id":"p"}"#,
            r#"{"op":"run_profile","profile_id":"p","path":"C:\\x"}"#,
            r#"{"op":"open_folder","folder":"C:\\x","clean":true}"#,
            r#"{"op":"delete","path":"C:\\x"}"#,
        ] {
            assert!(serde_json::from_str::<AppRequest>(bad).is_err(), "{bad}");
        }
    }
}

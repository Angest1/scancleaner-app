//! One instance per session: a second launch hands over to the first one and ends.

use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, E_ACCESSDENIED, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, ASFW_ANY,
    MB_ICONWARNING, MB_OK, SW_RESTORE,
};

use crate::scheduled::delegate::{send_to_app, AppRequest, AppResponse, APP_INSTANCE_MUTEX};
use crate::service::security::{current_user_sid_string, wide, OwnedHandle, SecurityDescriptor};

/// Only an elevated instance creates it: it does not serve the pipe, so a standard process
/// could not otherwise ask it to show its window. It carries no data.
const SHOW_EVENT: &str = "Local\\ScanCleaner_Show_v1";
/// Longer than the index takes to be saved on exit.
const ATTEMPTS: u32 = 100;
const PAUSE: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    Owned,
    Taken,
}

pub trait InstanceGate {
    fn claim(&mut self) -> Claim;
    /// Asks the running instance to show its window; false if it did not answer.
    fn ask_show(&self) -> bool;
    fn pause(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// This process is the app.
    Continue,
    /// Another instance took over.
    HandedOver,
    /// Another instance exists but does not answer. Never start a second one.
    Unresponsive,
}

/// `background`: a start without window must not bring up the running instance's window.
pub fn acquire(gate: &mut dyn InstanceGate, relaunch: bool, background: bool) -> Launch {
    for _ in 0..ATTEMPTS {
        // A relaunch as administrator overlaps briefly with the instance that is leaving.
        if gate.claim() == Claim::Owned || relaunch {
            return Launch::Continue;
        }
        if background || gate.ask_show() {
            return Launch::HandedOver;
        }
        // The other instance may be starting or leaving.
        gate.pause();
    }
    Launch::Unresponsive
}

/// Holds the mutex for the rest of the process.
pub struct WinGate {
    mutex: Option<OwnedHandle>,
    window_title: &'static str,
    /// Keeps the mutex alive although the instance that is leaving still holds it.
    relaunch: bool,
}

impl WinGate {
    pub fn new(window_title: &'static str, relaunch: bool) -> Self {
        Self {
            mutex: None,
            window_title,
            relaunch,
        }
    }

    /// Versions without tray requests only understand this.
    fn focus_by_title(&self) -> bool {
        let title = wide(self.window_title);
        match unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) } {
            Ok(hwnd) if !hwnd.0.is_null() => unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd).as_bool()
            },
            _ => false,
        }
    }
}

impl InstanceGate for WinGate {
    fn claim(&mut self) -> Claim {
        let name = wide(APP_INSTANCE_MUTEX);
        match unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) } {
            Ok(handle) => {
                let taken = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                let handle = OwnedHandle(handle);
                // Otherwise dropped: a leftover handle would look like a running app.
                if !taken || self.relaunch {
                    self.mutex = Some(handle);
                }
                if taken {
                    Claim::Taken
                } else {
                    Claim::Owned
                }
            }
            // An elevated instance may deny access: it still exists.
            Err(e) if e.code() == E_ACCESSDENIED => Claim::Taken,
            Err(_) => Claim::Owned,
        }
    }

    fn ask_show(&self) -> bool {
        signal_elevated_instance() || send(&AppRequest::Show) || self.focus_by_title()
    }

    fn pause(&self) {
        std::thread::sleep(PAUSE);
    }
}

/// Sends a request to the open app and lets it come to the foreground.
pub fn send(req: &AppRequest) -> bool {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    matches!(send_to_app(req), Ok(AppResponse::Ok))
}

/// An elevated instance serves no pipe: it can only show its window, without the folder.
pub fn send_folder(folder: &str) -> bool {
    signal_elevated_instance()
        || send(&AppRequest::OpenFolder {
            folder: folder.to_string(),
        })
}

pub fn explain_unresponsive() {
    let text = wide(&crate::t!("app.unresponsive"));
    let title = wide("ScanCleaner");
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONWARNING,
        );
    }
}

fn signal_elevated_instance() -> bool {
    let name = wide(SHOW_EVENT);
    let Ok(event) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) })
    else {
        return false;
    };
    let event = OwnedHandle(event);
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        SetEvent(event.0).is_ok()
    }
}

/// Lets standard processes of the same user signal this elevated instance, and nothing else.
pub fn listen_show(on_show: impl Fn() + Send + 'static) -> Result<(), String> {
    let sid = current_user_sid_string()?;
    // 0x100002 = EVENT_MODIFY_STATE | SYNCHRONIZE. The medium label lets processes without
    // administrator rights reach an object of an elevated one.
    let sd = SecurityDescriptor::from_sddl(&format!(
        "D:P(D;;GA;;;NU)(A;;GA;;;BA)(A;;0x100002;;;{sid})S:(ML;;NW;;;ME)"
    ))?;
    let name = wide(SHOW_EVENT);
    let event =
        unsafe { CreateEventW(Some(&sd.attributes()), false, false, PCWSTR(name.as_ptr())) }
            .map_err(|e| e.message())?;
    let event = OwnedHandle(event);
    std::thread::Builder::new()
        .name("show-requests".to_string())
        .spawn(move || {
            let event = event;
            while unsafe { WaitForSingleObject(event.0, INFINITE) } == WAIT_OBJECT_0 {
                on_show();
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake {
        claims: Vec<Claim>,
        answers: bool,
        asked: Cell<u32>,
    }

    impl Fake {
        fn new(claims: &[Claim], answers: bool) -> Self {
            Self {
                claims: claims.to_vec(),
                answers,
                asked: Cell::new(0),
            }
        }
    }

    impl InstanceGate for Fake {
        fn claim(&mut self) -> Claim {
            if self.claims.len() > 1 {
                self.claims.remove(0)
            } else {
                self.claims[0]
            }
        }
        fn ask_show(&self) -> bool {
            self.asked.set(self.asked.get() + 1);
            self.answers
        }
        fn pause(&self) {}
    }

    #[test]
    fn the_first_launch_is_the_app() {
        let mut gate = Fake::new(&[Claim::Owned], false);
        assert_eq!(acquire(&mut gate, false, false), Launch::Continue);
        assert_eq!(gate.asked.get(), 0);
    }

    #[test]
    fn a_second_launch_shows_the_first_one_and_ends() {
        let mut gate = Fake::new(&[Claim::Taken], true);
        assert_eq!(acquire(&mut gate, false, false), Launch::HandedOver);
        assert_eq!(gate.asked.get(), 1);
    }

    #[test]
    fn a_second_background_launch_ends_without_showing_anything() {
        let mut gate = Fake::new(&[Claim::Taken], true);
        assert_eq!(acquire(&mut gate, false, true), Launch::HandedOver);
        assert_eq!(gate.asked.get(), 0);
    }

    #[test]
    fn an_instance_that_is_leaving_is_replaced() {
        let mut gate = Fake::new(&[Claim::Taken, Claim::Taken, Claim::Owned], false);
        assert_eq!(acquire(&mut gate, false, false), Launch::Continue);
    }

    #[test]
    fn a_silent_instance_never_leads_to_a_second_one() {
        let mut gate = Fake::new(&[Claim::Taken], false);
        assert_eq!(acquire(&mut gate, false, false), Launch::Unresponsive);
    }

    #[test]
    fn a_relaunch_as_administrator_does_not_wait() {
        let mut gate = Fake::new(&[Claim::Taken], false);
        assert_eq!(acquire(&mut gate, true, false), Launch::Continue);
        assert_eq!(gate.asked.get(), 0);
    }
}

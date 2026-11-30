//! The real desktop behind [`Lifecycle`](super::lifecycle::Lifecycle).

use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
};

use crate::deletion::stop_signal;
use crate::diagnostics;
use crate::settings::AppSettings;
use crate::state::AppState;

use super::lifecycle::Shell;
use super::{exit, index, toasts, tray, Background};

const MAIN: &str = "main";
/// A window just created paints before showing itself; until then it must not be shown blank.
const FIRST_PAINT: Duration = Duration::from_secs(10);

pub struct WinShell(pub AppHandle);

impl WinShell {
    fn background(&self) -> tauri::State<'_, Background> {
        self.0.state::<Background>()
    }
}

impl Shell for WinShell {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn settings(&self) -> AppSettings {
        self.0
            .state::<AppState>()
            .settings
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    fn save_settings(&self, settings: &AppSettings) {
        if let Err(e) = settings.save() {
            diagnostics::log_warn(&format!("No se pudo guardar la configuración: {e}"));
        }
        if let Ok(mut s) = self.0.state::<AppState>().settings.write() {
            *s = settings.clone();
        }
        let _ = self.0.emit("settings-changed", settings);
    }

    fn has_window(&self) -> bool {
        self.0.get_webview_window(MAIN).is_some()
    }

    fn is_active(&self) -> bool {
        self.0.get_webview_window(MAIN).is_some_and(|w| {
            w.is_visible().unwrap_or(false)
                && !w.is_minimized().unwrap_or(false)
                && w.is_focused().unwrap_or(false)
        })
    }

    fn open_window(&self) {
        let created = &self.background().window_created;
        if let Some(w) = self.0.get_webview_window(MAIN) {
            let painting = !w.is_visible().unwrap_or(false)
                && created
                    .lock()
                    .is_ok_and(|t| t.is_some_and(|t| t.elapsed() < FIRST_PAINT));
            if !painting {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            return;
        }
        if let Ok(mut t) = created.lock() {
            *t = Some(Instant::now());
        }
        if let Err(e) = crate::desktop::open_main_window(&self.0) {
            diagnostics::log_error(&format!("No se pudo crear la ventana: {e}"));
        }
    }

    fn destroy_window(&self) {
        let Some(w) = self.0.get_webview_window(MAIN) else {
            return;
        };
        let _ = w.destroy();
        drop(w);
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.has_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn signal(&self) {
        let _ = self.0.emit("background-request", ());
    }

    fn set_low_priority(&self, on: bool) {
        let class = if on {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        unsafe {
            let _ = SetPriorityClass(GetCurrentProcess(), class);
        }
    }

    fn suspend_index(&self) {
        index::suspend(&self.0);
    }

    fn resume_index(&self) {
        index::resume(&self.0);
    }

    fn cleaning(&self) -> bool {
        self.background().activity.cleaning()
    }

    fn stop_after_item(&self) {
        stop_signal::request();
    }

    fn claim_first_hint(&self) -> bool {
        self.background()
            .update_store(|s| !std::mem::replace(&mut s.hint_shown, true))
    }

    fn show_hint(&self) {
        toasts::show(&toasts::first_hint());
    }

    fn leave(&self) {
        exit::leave(&self.0);
    }

    fn tray_available(&self) -> bool {
        tray::available(&self.0)
    }
}

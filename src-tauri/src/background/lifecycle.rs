//! Window, tray and exit transitions, without Windows or Tauri: [`Shell`] does the real work.

use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::settings::{AppSettings, CloseAction};

/// How long a window has to pick up the closing question before X closes it anyway.
const PROMPT_GRACE: Duration = Duration::from_secs(3);

/// Question the window shows. Only one is pending at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Prompt {
    Close,
    QuitBusy,
    QuickClean { bytes: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitChoice {
    /// Leave when the cleanup ends by itself.
    Wait,
    /// Stop between items, then leave.
    StopAfterItem,
    Cancel,
}

pub trait Shell: Send + Sync {
    fn now(&self) -> Instant;
    fn settings(&self) -> AppSettings;
    fn save_settings(&self, settings: &AppSettings);
    fn has_window(&self) -> bool;
    /// Visible, focused and not minimized.
    fn is_active(&self) -> bool;
    /// Creates the window, or restores and focuses the existing one.
    fn open_window(&self);
    /// Destroys the window and its web view; returns once it is gone.
    fn destroy_window(&self);
    /// Tells the window there is a pending request.
    fn signal(&self);
    fn set_low_priority(&self, on: bool);
    fn suspend_index(&self);
    fn resume_index(&self);
    fn cleaning(&self) -> bool;
    fn stop_after_item(&self);
    /// True only the first time in the life of the profile.
    fn claim_first_hint(&self) -> bool;
    fn show_hint(&self);
    /// Starts the exit sequence.
    fn leave(&self);
    /// Without an icon there would be no way back from the tray.
    fn tray_available(&self) -> bool;
}

#[derive(Default)]
struct Inner {
    prompt: Option<Prompt>,
    asked_close_at: Option<Instant>,
    page: Option<String>,
    folder: Option<String>,
    exit_when_idle: bool,
    leaving: bool,
}

/// What the window has to show.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct WindowRequest {
    pub page: Option<String>,
    /// Folder to open in the treemap.
    pub folder: Option<String>,
    pub prompt: Option<Prompt>,
}

#[derive(Default)]
pub struct Lifecycle {
    inner: Mutex<Inner>,
    /// One window transition at a time.
    transition: Mutex<()>,
}

impl Lifecycle {
    fn with<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut inner)
    }

    /// No new cleanup may start.
    pub fn leaving(&self) -> bool {
        self.with(|i| i.leaving || i.exit_when_idle)
    }

    /// The process is ending.
    pub fn gone(&self) -> bool {
        self.with(|i| i.leaving)
    }

    /// For a start that goes straight to a page.
    pub fn set_page(&self, page: Option<String>) {
        self.with(|i| i.page = page);
    }

    /// For a start that goes straight to a folder.
    pub fn set_folder(&self, folder: Option<String>) {
        self.with(|i| i.folder = folder);
    }

    /// The window is showing what was pending.
    pub fn take_request(&self) -> WindowRequest {
        self.with(|i| WindowRequest {
            page: i.page.take(),
            folder: i.folder.take(),
            prompt: i.prompt.take(),
        })
    }

    pub fn ask(&self, shell: &dyn Shell, prompt: Prompt) {
        self.with(|i| i.prompt = Some(prompt));
        self.show(shell);
        shell.signal();
    }

    pub fn open_page(&self, shell: &dyn Shell, page: &str) {
        self.with(|i| i.page = Some(page.to_string()));
        self.show(shell);
        shell.signal();
    }

    pub fn open_folder(&self, shell: &dyn Shell, folder: &str) {
        self.with(|i| i.folder = Some(folder.to_string()));
        self.show(shell);
        shell.signal();
    }

    /// X or Alt+F4. The caller has already kept the window open.
    pub fn close_requested(&self, shell: &dyn Shell) {
        if !shell.tray_available() {
            return self.request_quit(shell);
        }
        match shell.settings().close_action {
            CloseAction::Tray => self.to_tray(shell),
            CloseAction::Exit => self.request_quit(shell),
            CloseAction::Ask => {
                let now = shell.now();
                // A window that did not pick up the previous question must still be closable.
                let ignored = self.with(|i| {
                    i.prompt == Some(Prompt::Close)
                        && i.asked_close_at
                            .is_some_and(|t| now.duration_since(t) >= PROMPT_GRACE)
                });
                if ignored {
                    return self.request_quit(shell);
                }
                self.with(|i| {
                    if i.prompt.replace(Prompt::Close) != Some(Prompt::Close) {
                        i.asked_close_at = Some(now);
                    }
                });
                shell.signal();
            }
        }
    }

    /// Answer to [`Prompt::Close`].
    pub fn close_choice(&self, shell: &dyn Shell, to_tray: bool, remember: bool) {
        if remember {
            let mut settings = shell.settings();
            settings.close_action = if to_tray {
                CloseAction::Tray
            } else {
                CloseAction::Exit
            };
            shell.save_settings(&settings);
        }
        if to_tray {
            self.to_tray(shell);
        } else {
            self.request_quit(shell);
        }
    }

    /// Minimize button.
    pub fn minimized(&self, shell: &dyn Shell) {
        if shell.settings().minimize_to_tray && shell.tray_available() {
            self.to_tray(shell);
        }
    }

    pub fn to_tray(&self, shell: &dyn Shell) {
        let _one = self.transition.lock();
        if self.with(|i| i.leaving) || !shell.has_window() {
            return;
        }
        self.with(|i| i.prompt = None);
        shell.destroy_window();
        enter_tray(shell);
        if shell.claim_first_hint() {
            shell.show_hint();
        }
    }

    /// Start without window.
    pub fn start_in_tray(&self, shell: &dyn Shell) {
        let _one = self.transition.lock();
        enter_tray(shell);
    }

    pub fn show(&self, shell: &dyn Shell) {
        let _one = self.transition.lock();
        if self.with(|i| i.leaving) || shell.is_active() {
            return;
        }
        shell.set_low_priority(false);
        shell.resume_index();
        shell.open_window();
    }

    /// "Salir".
    pub fn request_quit(&self, shell: &dyn Shell) {
        if shell.cleaning() {
            self.ask(shell, Prompt::QuitBusy);
        } else {
            self.leave(shell);
        }
    }

    /// Answer to [`Prompt::QuitBusy`].
    pub fn quit_choice(&self, shell: &dyn Shell, choice: QuitChoice) {
        match choice {
            QuitChoice::Cancel => {
                return self.with(|i| i.exit_when_idle = false);
            }
            QuitChoice::Wait => {}
            QuitChoice::StopAfterItem => shell.stop_after_item(),
        }
        self.with(|i| i.exit_when_idle = true);
        if !shell.cleaning() {
            self.leave(shell);
        }
    }

    /// The last cleanup in progress ended.
    pub fn idle(&self, shell: &dyn Shell) {
        if self.with(|i| i.exit_when_idle) {
            self.leave(shell);
        }
    }

    fn leave(&self, shell: &dyn Shell) {
        if !self.with(|i| std::mem::replace(&mut i.leaving, true)) {
            shell.leave();
        }
    }
}

fn enter_tray(shell: &dyn Shell) {
    shell.set_low_priority(true);
    if !shell.settings().keep_index_in_background {
        shell.suspend_index();
    }
}

/// What ends the process. Never asks anything: it also runs when Windows shuts down.
pub trait ExitSteps {
    /// Background deletions stop after the current file; they resume at the next start.
    fn stop_deletions(&self);
    fn stop_tracking(&self);
    fn save_index(&self);
    fn remove_tray(&self);
}

pub fn exit_sequence(steps: &dyn ExitSteps) {
    steps.stop_deletions();
    steps.stop_tracking();
    steps.save_index();
    steps.remove_tray();
}

#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;

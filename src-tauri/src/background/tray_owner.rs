//! Takes the icon away for real. Windows keeps the icon of a process that ends without deleting it
//! until the mouse passes over it, so every run would leave one more. A process that is killed
//! cannot delete its own: each one notes its icon, and the next start deletes those without owner.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE, NOTIFYICONDATAW};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, IsWindow};

use crate::index::default_app_local_dir;

/// Hidden window that `tray-icon` creates for the icon.
const ICON_WINDOW_CLASS: &str = "tray_icon_app";
/// `tray-icon` numbers its icons from a counter it does not expose, shared with other objects.
const ICON_IDS: std::ops::RangeInclusive<u32> = 1..=8;

/// Window of this process' icon; zero without icon.
static OWN: AtomicIsize = AtomicIsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    /// The window is gone: the icon, if it is still there, belongs to nobody.
    Gone,
    Running,
    /// Windows reused the handle: the icon of that window is not ours.
    Other,
}

pub trait IconShell {
    fn owner(&self, window: isize) -> Owner;
    fn delete(&self, window: isize);
}

pub struct WinIcons;

impl IconShell for WinIcons {
    fn owner(&self, window: isize) -> Owner {
        let hwnd = HWND(window as _);
        if !unsafe { IsWindow(hwnd) }.as_bool() {
            return Owner::Gone;
        }
        let mut name = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut name) }.max(0) as usize;
        if String::from_utf16_lossy(&name[..len]) == ICON_WINDOW_CLASS {
            Owner::Running
        } else {
            Owner::Other
        }
    }

    fn delete(&self, window: isize) {
        for id in ICON_IDS {
            let data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: HWND(window as _),
                uID: id,
                ..Default::default()
            };
            if unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }.as_bool() {
                return;
            }
        }
    }
}

fn notes_dir() -> PathBuf {
    default_app_local_dir().join("tray")
}

/// One empty file per icon, named after its window: two instances never write the same file.
fn note_path(dir: &Path, window: isize) -> PathBuf {
    dir.join(window.to_string())
}

pub fn note(dir: &Path, window: isize) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(note_path(dir, window), [])
}

/// Deletes the icons whose process ended without doing it.
pub fn sweep(dir: &Path, shell: &dyn IconShell) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(window) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        match shell.owner(window) {
            Owner::Running => continue,
            Owner::Gone => shell.delete(window),
            Owner::Other => {}
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

/// The icon exists. Must come after [`sweep_orphans`].
pub fn claim(window: isize) {
    OWN.store(window, Ordering::SeqCst);
    if let Err(e) = note(&notes_dir(), window) {
        crate::diagnostics::log_warn(&format!("No se pudo anotar el ícono de la bandeja: {e}"));
    }
}

pub fn sweep_orphans() {
    sweep(&notes_dir(), &WinIcons);
}

/// Deletes this process' icon. From any thread; only the first call does something.
pub fn release() {
    let window = OWN.swap(0, Ordering::SeqCst);
    if window != 0 {
        WinIcons.delete(window);
        let _ = std::fs::remove_file(note_path(&notes_dir(), window));
    }
}

/// A panic of the main thread always ends the app, sometimes without unwinding.
pub fn release_if_main_thread_panics() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        prev(info);
        if std::thread::current().name() == Some("main") {
            release();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        owners: Vec<(isize, Owner)>,
        deleted: RefCell<Vec<isize>>,
    }

    impl IconShell for Fake {
        fn owner(&self, window: isize) -> Owner {
            self.owners
                .iter()
                .find(|(w, _)| *w == window)
                .map_or(Owner::Gone, |(_, o)| *o)
        }
        fn delete(&self, window: isize) {
            self.deleted.borrow_mut().push(window);
        }
    }

    fn swept(notes: &[isize], owners: Vec<(isize, Owner)>) -> (Vec<isize>, Vec<isize>) {
        let dir = tempfile::tempdir().unwrap();
        for w in notes {
            note(dir.path(), *w).unwrap();
        }
        std::fs::write(dir.path().join("desktop.ini"), "x").unwrap();
        let shell = Fake {
            owners,
            deleted: RefCell::default(),
        };
        sweep(dir.path(), &shell);
        assert!(dir.path().join("desktop.ini").exists());
        let mut left: Vec<isize> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .collect();
        left.sort_unstable();
        let mut deleted = shell.deleted.into_inner();
        deleted.sort_unstable();
        (deleted, left)
    }

    #[test]
    fn icons_left_by_ended_processes_are_deleted_once() {
        assert_eq!(swept(&[10, 20], vec![]), (vec![10, 20], vec![]));
    }

    #[test]
    fn the_icon_of_a_running_instance_stays() {
        let owners = vec![(10, Owner::Running)];
        assert_eq!(swept(&[10, 20], owners), (vec![20], vec![10]));
    }

    #[test]
    fn a_window_that_now_belongs_to_another_program_is_left_alone() {
        let owners = vec![(10, Owner::Other)];
        assert_eq!(swept(&[10], owners), (vec![], vec![]));
    }

    #[test]
    fn nothing_noted_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        let shell = Fake {
            owners: vec![],
            deleted: RefCell::default(),
        };
        sweep(&dir.path().join("missing"), &shell);
        assert!(shell.deleted.borrow().is_empty());
    }
}

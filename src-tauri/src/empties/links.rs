//! Where a link points. A link is broken only if its drive is a fixed one that answers and the
//! system says the target does not exist; any other doubt is "unavailable". Nothing here follows a
//! link to delete anything, resolves a shortcut (no search, no window, no network) or reads a
//! cloud placeholder.

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use windows::core::{Interface, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileAttributesW, QueryDosDeviceW, INVALID_FILE_ATTRIBUTES,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkDataList, IShellLinkW, ShellLink};

use super::State;
use crate::duplicates::files::is_readable;

const DRIVE_FIXED: u32 = 3;
const NOT_FOUND: [i32; 2] = [2, 3];
const MAX_PATH: usize = 260;
const REPARSE: u32 = 0x400;
/// `SLDF_HAS_DARWINID`: a Windows Installer shortcut, whose target the installer decides.
const SLDF_HAS_DARWINID: u32 = 0x1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// `Empty` here means the link is fine (or cannot be judged): only `Broken` and `Unavailable`
    /// are reported.
    pub state: State,
    pub target: Option<String>,
}

impl Verdict {
    fn fine(target: Option<String>) -> Self {
        Self {
            state: State::Empty,
            target,
        }
    }
}

fn strip_prefix(raw: &str) -> String {
    if let Some(rest) = raw
        .strip_prefix(r"\??\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\UNC\"))
    {
        return format!(r"\\{rest}");
    }
    raw.strip_prefix(r"\??\")
        .or_else(|| raw.strip_prefix(r"\\?\"))
        .unwrap_or(raw)
        .to_string()
}

fn drive_letter(path: &str) -> Option<char> {
    let b = path.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\')
        .then(|| b[0] as char)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// A fixed drive that answers and is not a `subst` of something else.
fn drive_available(letter: char) -> bool {
    let root = format!("{}:\\", letter.to_ascii_uppercase());
    let root_w = wide(&root);
    // SAFETY: NUL-terminated strings of our own.
    let kind = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
    if kind != DRIVE_FIXED {
        return false;
    }
    let dev = wide(&format!("{}:", letter.to_ascii_uppercase()));
    let mut buf = [0u16; 512];
    // SAFETY: as above, with a buffer of the length passed.
    let n = unsafe { QueryDosDeviceW(PCWSTR(dev.as_ptr()), Some(&mut buf)) };
    let mapped = String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())]);
    if n == 0 || mapped.starts_with(r"\??\") {
        return false;
    }
    // SAFETY: as above.
    unsafe { GetFileAttributesW(PCWSTR(root_w.as_ptr())) != INVALID_FILE_ATTRIBUTES }
}

/// What a target path is: broken, unavailable or there. `target` is an absolute path.
fn target_state(target: &str) -> State {
    let Some(letter) = drive_letter(target) else {
        return State::Unavailable;
    };
    if !drive_available(letter) {
        return State::Unavailable;
    }
    // A path this long cannot be told with certainty.
    if target.chars().count() >= MAX_PATH {
        return State::Unavailable;
    }
    match std::fs::metadata(target) {
        Ok(_) => State::Empty,
        Err(e) if e.raw_os_error().is_some_and(|c| NOT_FOUND.contains(&c)) => {
            if only_missing_below(target) {
                State::Broken
            } else {
                State::Unavailable
            }
        }
        Err(_) => State::Unavailable,
    }
}

/// "Not found" also comes from a link on the way to a drive that is gone. It means broken only if
/// every folder up to the first one that does not exist is a plain folder the system can query.
fn only_missing_below(target: &str) -> bool {
    let mut so_far = PathBuf::new();
    for part in Path::new(target).components() {
        so_far.push(part);
        match std::fs::symlink_metadata(&so_far) {
            Ok(m) if m.file_attributes() & REPARSE != 0 => return false,
            Ok(_) => {}
            Err(e) if e.raw_os_error().is_some_and(|c| NOT_FOUND.contains(&c)) => return true,
            Err(_) => return false,
        }
    }
    true
}

fn absolute(link: &Path, target: &str) -> String {
    if drive_letter(target).is_some() || target.starts_with(r"\\") {
        return target.to_string();
    }
    let parent = link.parent().unwrap_or(Path::new(""));
    match target.strip_prefix('\\') {
        Some(rest) => {
            let drive = parent.to_string_lossy().chars().take(2).collect::<String>();
            format!(r"{drive}\{rest}")
        }
        None => parent.join(target).to_string_lossy().into_owned(),
    }
}

/// The absolute target a link stores. A volume by GUID or a device is not a path to judge.
fn resolve(link: &Path, raw: &str) -> Result<String, State> {
    let plain = strip_prefix(raw);
    let device = raw.starts_with(r"\??\") || raw.starts_with(r"\\?\");
    let by_guid = plain.to_ascii_lowercase().starts_with("volume{");
    if by_guid || (device && drive_letter(&plain).is_none() && !plain.starts_with(r"\\")) {
        return Err(State::Unavailable);
    }
    Ok(absolute(link, &plain))
}

/// A symbolic link or junction. A path that is not one (any more) is not broken.
pub fn link(path: &Path) -> Verdict {
    let Ok(raw) = std::fs::read_link(path) else {
        return Verdict::fine(None);
    };
    let raw = raw.to_string_lossy();
    match resolve(path, &raw) {
        Ok(target) => Verdict {
            state: target_state(&target),
            target: Some(target),
        },
        Err(state) => Verdict {
            state,
            target: Some(raw.into_owned()),
        },
    }
}

/// The target a `.lnk` stores, as it is stored: no `Resolve`, so nothing is searched or asked.
fn shortcut_target(path: &Path) -> Option<(String, bool)> {
    let path_w = wide(&path.to_string_lossy());
    // SAFETY: COM is initialised for the call and everything created here is dropped before it ends.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let target = (|| {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            file.Load(PCWSTR(path_w.as_ptr()), STGM_READ).ok()?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
            let end = buf.iter().position(|&c| c == 0).unwrap_or(0);
            let installer = link
                .cast::<IShellLinkDataList>()
                .and_then(|d| d.GetFlags())
                .map_or(true, |f| f & SLDF_HAS_DARWINID != 0);
            Some((String::from_utf16_lossy(&buf[..end]), installer))
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        target.filter(|(t, _)| !t.is_empty())
    }
}

/// A `.lnk`. No target stored, a target that is not a path of a file system (a shell item, a URL,
/// a package) or one that cannot be told is not broken.
pub fn shortcut(path: &Path) -> Verdict {
    let plain = std::fs::symlink_metadata(path)
        .is_ok_and(|m| m.is_file() && is_readable(m.file_attributes()) && m.len() <= 1 << 20);
    if !plain {
        return Verdict::fine(None);
    }
    let Some((target, installer)) = shortcut_target(path).map(|(t, i)| (strip_prefix(&t), i))
    else {
        return Verdict::fine(None);
    };
    Verdict {
        state: shortcut_state(&target, installer),
        target: Some(target),
    }
}

/// What a stored target says. A Windows Installer shortcut, a target with variables or one that is
/// not a path of a drive is not broken.
fn shortcut_state(target: &str, installer: bool) -> State {
    if installer || target.contains('%') {
        State::Empty
    } else if target.starts_with(r"\\") {
        State::Unavailable
    } else if drive_letter(target).is_some() {
        target_state(target)
    } else {
        State::Empty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn junction(link: &Path, target: &Path) {
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok);
    }

    #[test]
    fn prefixes_of_the_system_are_removed() {
        assert_eq!(strip_prefix(r"\??\C:\a"), r"C:\a");
        assert_eq!(strip_prefix(r"\\?\C:\a"), r"C:\a");
        assert_eq!(strip_prefix(r"\??\UNC\srv\share"), r"\\srv\share");
        assert_eq!(strip_prefix(r"D:\a"), r"D:\a");
    }

    #[test]
    fn a_relative_target_is_taken_from_the_folder_of_the_link() {
        let got = absolute(Path::new(r"C:\a\l"), r"..\x");
        assert_eq!(got, r"C:\a\..\x");
        assert_eq!(absolute(Path::new(r"D:\a\l"), r"\x"), r"D:\x");
    }

    #[test]
    fn a_junction_to_a_removed_folder_is_broken_and_to_a_live_one_is_not() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target");
        std::fs::create_dir_all(&target).unwrap();
        let live = dir.path().join("live");
        let dead = dir.path().join("dead");
        junction(&live, &target);
        let gone = dir.path().join("gone");
        std::fs::create_dir_all(&gone).unwrap();
        junction(&dead, &gone);
        assert_eq!(link(&live).state, State::Empty);
        std::fs::remove_dir(&gone).unwrap();
        let verdict = link(&dead);
        assert_eq!(verdict.state, State::Broken);
        assert!(verdict.target.is_some());
    }

    #[test]
    fn a_target_on_a_drive_that_is_not_there_is_unavailable_not_broken() {
        // Z: is the last letter anyone uses; the test needs it to be absent to mean anything.
        let free = ('N'..='Z')
            .rev()
            .find(|c| !Path::new(&format!("{c}:\\")).exists());
        let Some(letter) = free else { return };
        assert_eq!(
            target_state(&format!(r"{letter}:\gone\file.txt")),
            State::Unavailable
        );
        assert_eq!(target_state(r"\\server\share\file.txt"), State::Unavailable);
        assert_eq!(target_state(r"relative\file.txt"), State::Unavailable);
    }

    #[test]
    fn a_link_on_the_way_to_a_missing_target_makes_it_unavailable_not_broken() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir_all(&real).unwrap();
        let hop = dir.path().join("hop");
        junction(&hop, &real);
        let behind = hop.join("missing").join("f.txt");
        assert_eq!(target_state(&behind.to_string_lossy()), State::Unavailable);
        let plain = real.join("missing").join("f.txt");
        assert_eq!(target_state(&plain.to_string_lossy()), State::Broken);
    }

    #[test]
    fn volumes_by_guid_and_devices_are_never_relative_nor_broken() {
        let l = Path::new(r"C:\a\l");
        for raw in [
            r"\??\Volume{1234}\x",
            r"\\?\Volume{1234}\x",
            r"\??\GLOBALROOT\x",
        ] {
            assert_eq!(resolve(l, raw), Err(State::Unavailable), "{raw}");
        }
        assert_eq!(resolve(l, r"\??\D:\x"), Ok(r"D:\x".to_string()));
        assert_eq!(resolve(l, r"rel\x"), Ok(r"C:\a\rel\x".to_string()));
    }

    #[test]
    fn long_targets_and_installer_shortcuts_are_not_broken() {
        let long = format!(r"C:\{}\f.txt", "a".repeat(300));
        assert_eq!(target_state(&long), State::Unavailable);
        assert_eq!(
            shortcut_state(r"C:\definitely\missing\x.exe", true),
            State::Empty
        );
        assert_eq!(
            shortcut_state(r"C:\definitely-missing-dir-xyz\x.exe", false),
            State::Broken
        );
    }

    #[test]
    fn a_missing_file_on_a_fixed_drive_is_broken() {
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("none.txt");
        assert_eq!(target_state(&missing.to_string_lossy()), State::Broken);
        assert_eq!(target_state(&dir.path().to_string_lossy()), State::Empty);
    }

    fn make_shortcut(lnk: &Path, target: &str) {
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Save()",
            lnk.display(),
            target
        );
        let ok = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok && lnk.exists());
    }

    #[test]
    fn a_shortcut_is_broken_only_when_its_target_is_gone_from_a_fixed_drive() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("t.txt");
        std::fs::write(&target, b"x").unwrap();
        let lnk = dir.path().join("s.lnk");
        make_shortcut(&lnk, &target.to_string_lossy());
        assert_eq!(shortcut(&lnk).state, State::Empty);
        std::fs::remove_file(&target).unwrap();
        assert_eq!(shortcut(&lnk).state, State::Broken);
        // Reading it did not delete or recreate anything.
        assert!(lnk.exists() && !target.exists());
        let remote = dir.path().join("r.lnk");
        make_shortcut(&remote, r"\\server-that-is-not-there\share\f.txt");
        assert_eq!(shortcut(&remote).state, State::Unavailable);
    }

    #[test]
    fn a_file_that_is_not_a_link_is_not_broken() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("f.lnk");
        std::fs::write(&file, b"not a shortcut").unwrap();
        assert_eq!(link(&file).state, State::Empty);
        assert_eq!(shortcut(&file).state, State::Empty);
    }
}

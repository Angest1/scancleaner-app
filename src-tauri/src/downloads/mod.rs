//! Old installers, disk images, extracted archives and unfinished downloads in the Downloads
//! folder. [`scan`] reads only the index; [`disk`] asks the disk again about one file right before
//! it is planned and again before it is deleted; [`version`] and [`names`] tell whether an
//! installer is of a program that is already installed. Deleting is the usual cleanup pipeline:
//! this module never removes anything.

pub mod disk;
pub mod names;
pub mod scan;
pub mod version;

use std::path::{Path, PathBuf};

use serde::Serialize;
use windows::core::{GUID, PWSTR};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::dev_cleaner::schema::SafetyLevel;
use crate::empties::plain_path;
use crate::empties::policy::Policy;

pub const DEFAULT_MIN_AGE_DAYS: u32 = 30;
pub const MIN_AGE_DAYS: u32 = 1;
pub const MAX_AGE_DAYS: u32 = 3650;
/// An unfinished download younger than this may still be going on.
pub const INCOMPLETE_MIN_AGE_SECS: i64 = 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Installer,
    DiskImage,
    Archive,
    Incomplete,
}

impl Group {
    pub fn category(self) -> &'static str {
        match self {
            Group::Installer => "download_installer",
            Group::DiskImage => "download_disk_image",
            Group::Archive => "download_archive",
            Group::Incomplete => "download_incomplete",
        }
    }
}

/// The group of a file by its last extension, or `None` if it is not one of the kinds offered.
pub fn group_of(name: &str) -> Option<Group> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "exe" | "msi" | "msix" | "appx" => Some(Group::Installer),
        "iso" | "img" => Some(Group::DiskImage),
        "zip" | "7z" | "rar" => Some(Group::Archive),
        "crdownload" | "part" | "partial" => Some(Group::Incomplete),
        _ => None,
    }
}

/// The configured age in days, kept inside the allowed range.
pub fn clamp_days(days: Option<u32>) -> u32 {
    days.unwrap_or(DEFAULT_MIN_AGE_DAYS)
        .clamp(MIN_AGE_DAYS, MAX_AGE_DAYS)
}

/// Seconds a file of `group` has to be older than, by its modification time.
pub fn min_age_secs(group: Group, days: u32) -> i64 {
    if group == Group::Incomplete {
        INCOMPLETE_MIN_AGE_SECS
    } else {
        i64::from(clamp_days(Some(days))) * 86_400
    }
}

/// Old enough by the time it was last written. A time of 0 (unknown) or in the future is not old.
pub fn old_enough(modified_ts: i64, now: i64, min_secs: i64) -> bool {
    modified_ts > 0 && modified_ts <= now && now - modified_ts >= min_secs
}

/// Processes of the browsers (and of the download managers built on their engines) known to leave
/// unfinished downloads: Chromium's family, Firefox's family and others. An unfinished download
/// does not say which one wrote it, so any of them running blocks every one of them.
pub const KNOWN_BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "firefox.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "browser.exe",
    "chromium.exe",
    "arc.exe",
    "thorium.exe",
    "iridium.exe",
    "whale.exe",
    "slimjet.exe",
    "maxthon.exe",
    "waterfox.exe",
    "librewolf.exe",
    "tor.exe",
    "palemoon.exe",
    "seamonkey.exe",
    "floorp.exe",
    "zen.exe",
];

/// The processes that may own an unfinished download: every known browser.
pub fn blocking_processes(_name: &str) -> &'static [&'static str] {
    KNOWN_BROWSERS
}

/// An unfinished download is `seguro` only when it is a `.crdownload`, no known browser runs and
/// the file could be opened with nobody else having it open (`free`). `.part` and `.partial` always
/// stay in `revisar`.
pub fn level_of(
    name: &str,
    group: Group,
    running: Option<&std::collections::HashSet<String>>,
    free: bool,
) -> SafetyLevel {
    if group == Group::Incomplete
        && free
        && owner_closed(name, running)
        && name.to_ascii_lowercase().ends_with(".crdownload")
    {
        SafetyLevel::Seguro
    } else {
        SafetyLevel::Revisar
    }
}

/// Whether the unfinished download `name` can be touched now: nothing that may own it runs. An
/// unknown list of processes (`None`) means it cannot.
pub fn owner_closed(name: &str, running: Option<&std::collections::HashSet<String>>) -> bool {
    running.is_some_and(|r| {
        !blocking_processes(name)
            .iter()
            .any(|p| r.contains(&p.to_ascii_lowercase()))
    })
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub path: PathBuf,
    pub group: Group,
    pub size: u64,
    pub modified_ts: i64,
    pub level: SafetyLevel,
    pub installed: bool,
    pub extracted: bool,
}

/// Where Downloads is. Injected so that tests never read the real one.
pub trait Folders {
    fn downloads(&self) -> Option<PathBuf>;
}

/// `FOLDERID_Downloads`, wherever the user moved it. Never `%USERPROFILE%\Downloads`.
pub struct SystemFolders;

impl Folders for SystemFolders {
    fn downloads(&self) -> Option<PathBuf> {
        known_folder(&FOLDERID_Downloads)
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is ours to free once it has been copied.
    unsafe {
        let ptr: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.as_ptr().cast()));
        s.map(PathBuf::from)
    }
}

/// Why nothing is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    /// Windows gave no Downloads folder.
    Unresolved,
    /// A drive root, the profile, a system folder, a protected one or one that is not a plain folder.
    Unsafe,
    /// The folder is not in the index.
    NotIndexed,
}

/// The Downloads folder if it is safe to look in. The folder itself is never offered either way.
pub fn usable_root(folders: &dyn Folders, policy: &Policy) -> Result<PathBuf, Notice> {
    let path = folders.downloads().ok_or(Notice::Unresolved)?;
    let norm = normalize_lexical_lower(&path);
    let unsafe_place = !path.is_absolute()
        || path.parent().is_none()
        || !plain_path(&path)
        || policy.is_root(&norm)
        || policy.is_excluded(&norm)
        || policy.is_protected(&path);
    if unsafe_place {
        Err(Notice::Unsafe)
    } else {
        Ok(path)
    }
}

/// `path` is a file right inside `root`.
pub fn is_direct_child(path: &Path, root: &Path) -> bool {
    path.parent()
        .is_some_and(|p| normalize_lexical_lower(p) == normalize_lexical_lower(root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct Fixed(Option<PathBuf>);
    impl Folders for Fixed {
        fn downloads(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }

    fn running(names: &[&str]) -> HashSet<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn extensions_choose_the_group_and_others_are_ignored() {
        assert_eq!(group_of("Setup.EXE"), Some(Group::Installer));
        assert_eq!(group_of("a.msix"), Some(Group::Installer));
        assert_eq!(group_of("a.iso"), Some(Group::DiskImage));
        assert_eq!(group_of("a.7z"), Some(Group::Archive));
        assert_eq!(group_of("movie.mkv.crdownload"), Some(Group::Incomplete));
        assert_eq!(group_of("a.part"), Some(Group::Incomplete));
        assert_eq!(group_of("a.pdf"), None);
        assert_eq!(group_of("exe"), None);
    }

    #[test]
    fn age_is_by_modification_time_and_unknown_or_future_is_not_old() {
        let now = 10_000_000;
        let month = min_age_secs(Group::Archive, 30);
        assert!(old_enough(now - month, now, month));
        assert!(!old_enough(now - month + 1, now, month));
        assert!(!old_enough(0, now, month));
        assert!(!old_enough(now + 5, now, month));
        assert_eq!(min_age_secs(Group::Incomplete, 400), 86_400);
    }

    #[test]
    fn the_configured_age_is_bounded() {
        assert_eq!(clamp_days(None), 30);
        assert_eq!(clamp_days(Some(0)), MIN_AGE_DAYS);
        assert_eq!(clamp_days(Some(u32::MAX)), MAX_AGE_DAYS);
        assert_eq!(clamp_days(Some(90)), 90);
    }

    #[test]
    fn a_crdownload_is_safe_only_with_no_known_browser_running_and_the_file_free() {
        let f = "a.zip.crdownload";
        let g = Group::Incomplete;
        assert_eq!(
            level_of(f, g, Some(&running(&["notepad.exe"])), true),
            SafetyLevel::Seguro
        );
        assert_eq!(
            level_of(f, g, Some(&running(&[])), false),
            SafetyLevel::Revisar,
            "somebody has the file open"
        );
        for p in KNOWN_BROWSERS {
            assert_eq!(
                level_of(f, g, Some(&running(&[p])), true),
                SafetyLevel::Revisar,
                "{p}"
            );
            assert!(!owner_closed(f, Some(&running(&[p]))), "{p}");
        }
    }

    #[test]
    fn the_usual_browsers_beyond_the_four_of_the_cleaner_are_known() {
        for p in [
            "opera.exe",
            "vivaldi.exe",
            "browser.exe",
            "chromium.exe",
            "arc.exe",
            "thorium.exe",
            "whale.exe",
            "waterfox.exe",
            "librewolf.exe",
            "tor.exe",
            "firefox.exe",
            "chrome.exe",
        ] {
            assert!(KNOWN_BROWSERS.contains(&p), "{p}");
        }
    }

    #[test]
    fn a_failed_list_of_processes_is_never_safe_nor_closed() {
        assert_eq!(
            level_of("a.crdownload", Group::Incomplete, None, true),
            SafetyLevel::Revisar
        );
        assert!(!owner_closed("a.crdownload", None));
        assert!(!owner_closed("a.part", None));
    }

    #[test]
    fn part_files_stay_in_review_and_any_browser_blocks_them() {
        for f in ["a.part", "a.PARTIAL"] {
            assert_eq!(
                level_of(f, Group::Incomplete, Some(&running(&[])), true),
                SafetyLevel::Revisar
            );
            for p in ["firefox.exe", "chrome.exe", "msedge.exe", "brave.exe"] {
                assert!(!owner_closed(f, Some(&running(&[p]))), "{f} {p}");
            }
            assert!(owner_closed(f, Some(&running(&[]))));
        }
    }

    #[test]
    fn only_incomplete_files_get_a_level_other_than_review() {
        assert_eq!(
            level_of("a.exe", Group::Installer, Some(&running(&[])), true),
            SafetyLevel::Revisar
        );
        assert_eq!(
            level_of("a.zip", Group::Archive, Some(&running(&[])), true),
            SafetyLevel::Revisar
        );
    }

    #[test]
    fn a_moved_downloads_folder_is_used_wherever_it_is() {
        let dir = tempfile::TempDir::new().unwrap();
        let moved = dir.path().join("Elsewhere").join("My Downloads");
        let policy = Policy::with(&[PathBuf::from(r"C:\Users\nobody")], &[], None);
        let got = usable_root(&Fixed(Some(moved.clone())), &policy);
        assert_eq!(got, Ok(moved));
        assert_eq!(usable_root(&Fixed(None), &policy), Err(Notice::Unresolved));
    }

    #[test]
    fn a_drive_root_the_profile_or_a_system_folder_is_not_looked_in() {
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap();
        let policy = Policy::system(&[]);
        for bad in [
            PathBuf::from(r"D:\"),
            PathBuf::from(r"C:\"),
            profile,
            PathBuf::from(r"C:\Windows"),
            PathBuf::from(r"C:\Program Files\Downloads"),
            PathBuf::from(r"relative\Downloads"),
            PathBuf::from(r"C:\Users\x\Downloads."),
        ] {
            assert_eq!(
                usable_root(&Fixed(Some(bad.clone())), &policy),
                Err(Notice::Unsafe),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_real_known_folder_is_absolute_and_not_derived_from_a_name() {
        // Only the path is looked at: the folder itself is never read.
        let real = SystemFolders.downloads().expect("Windows knows Downloads");
        assert!(real.is_absolute());
    }

    #[test]
    fn a_direct_child_is_a_file_right_inside_the_folder() {
        let root = Path::new(r"C:\Users\me\Downloads");
        assert!(is_direct_child(
            Path::new(r"c:\users\me\DOWNLOADS\a.exe"),
            root
        ));
        assert!(!is_direct_child(
            Path::new(r"C:\Users\me\Downloads\sub\a.exe"),
            root
        ));
        assert!(!is_direct_child(
            Path::new(r"C:\Users\me\Other\a.exe"),
            root
        ));
    }
}

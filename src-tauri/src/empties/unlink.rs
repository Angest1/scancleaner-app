//! Removes a symbolic link or a junction itself, never what it points to. The Recycle Bin is not
//! used for them: the shell would read the item through the link, so a link is always removed
//! for good, and the window asks for that in so many words.

use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    DeleteFileW, RemoveDirectoryW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
};

use chrono::Utc;

use crate::cleaner::executor::{BlockedItem, CleanupItemOutcome, PlannedItem};
use crate::cleaner::guardrails::validate_target_path;
use crate::duplicates::files::long;
use crate::storage::{append_cleanup_log, CleanupLogEntry};

use super::Finding;

const CHANGED: &str = "[[empties.changed]]";
/// The category of a link in plans and logs.
pub const CATEGORY: &str = "broken_link";
/// Shown with a plan that has links: they are removed for good, whatever the mode.
pub const WARNING: &str = "[[empties.warning.linksPermanent]]";

/// Plan items for links that already passed `disk::recheck`. The path of the link goes through
/// the usual gate: for a broken link nothing is followed, so the blacklist and the protection
/// look at the link itself; a link that is live again is refused there as a reparse point.
pub fn plan_links(links: &[Finding]) -> (Vec<PlannedItem>, Vec<BlockedItem>) {
    let (mut items, mut blocked) = (Vec::new(), Vec::new());
    for f in links {
        match validate_target_path(&f.path) {
            Ok(()) => items.push(PlannedItem {
                path: f.path.to_string_lossy().into_owned(),
                category: CATEGORY.to_string(),
                bytes: 0,
            }),
            Err(v) => blocked.push(BlockedItem {
                path: v.path.to_string_lossy().into_owned(),
                reason: v.reason,
            }),
        }
    }
    (items, blocked)
}

/// Removes links, each right after `disk::recheck` and the gate again, and writes one log line
/// per link in `logs`.
pub fn execute_links(plan_id: &str, links: &[Finding], logs: &Path) -> Vec<CleanupItemOutcome> {
    links
        .iter()
        .map(|f| {
            let path = f.path.to_string_lossy().into_owned();
            let res = if crate::deletion::stop_signal::requested() {
                Err(crate::deletion::stop_signal::STOPPED_DETAIL.to_string())
            } else {
                // Right before it goes: still a broken link, and still allowed.
                super::disk::recheck(f)
                    .and_then(|()| validate_target_path(&f.path).map_err(|v| v.reason))
                    .and_then(|()| remove_link(&f.path))
            };
            let (status, detail) = match res {
                Ok(()) => ("deleted_permanent", None),
                Err(e) => ("failed", Some(e)),
            };
            let _ = append_cleanup_log(
                logs,
                &CleanupLogEntry {
                    timestamp: Utc::now().to_rfc3339(),
                    plan_id: plan_id.to_string(),
                    path: path.clone(),
                    category: CATEGORY.to_string(),
                    bytes: 0,
                    mode: "permanent".to_string(),
                    status: status.to_string(),
                    detail: detail.clone(),
                    rule_id: None,
                    estimated_bytes: Some(0),
                    real_freed_bytes: None,
                    command: None,
                    origen: None,
                    perfil_id: None,
                },
            );
            CleanupItemOutcome {
                path,
                bytes: 0,
                status: status.to_string(),
                detail,
            }
        })
        .collect()
}

/// Removes the link at `path`. Its own attributes are read without following it: anything that is
/// not a reparse point is left alone. A folder link (junction or folder symbolic link) goes with
/// `RemoveDirectoryW`, a file symbolic link with `DeleteFileW`; neither follows the link.
pub fn remove_link(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| CHANGED.to_string())?;
    let attrs = meta.file_attributes();
    if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
        return Err(CHANGED.to_string());
    }
    let wide: Vec<u16> = long(path)
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: a NUL-terminated path that lives for the whole call.
    let done = unsafe {
        if attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            RemoveDirectoryW(PCWSTR(wide.as_ptr()))
        } else {
            DeleteFileW(PCWSTR(wide.as_ptr()))
        }
    };
    done.map_err(|e| crate::msg!("errors.cleanup.run", e = e.message()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::empties::{disk, Finding, Kind, State};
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
        assert!(ok, "mklink /J failed");
    }

    fn broken(path: &Path) -> Finding {
        Finding {
            id: 0,
            path: path.to_path_buf(),
            kind: Kind::Link,
            state: State::Broken,
            target: None,
            modified_ts: 0,
        }
    }

    #[test]
    fn a_broken_junction_that_passed_the_recheck_is_removed_and_nothing_else() {
        let dir = TempDir::new().unwrap();
        let gone = dir.path().join("gone");
        std::fs::create_dir(&gone).unwrap();
        let link = dir.path().join("dead");
        junction(&link, &gone);
        std::fs::remove_dir(&gone).unwrap();
        let sibling = dir.path().join("keep.txt");
        std::fs::write(&sibling, b"keep").unwrap();
        assert!(disk::recheck(&broken(&link)).is_ok());
        remove_link(&link).unwrap();
        assert!(std::fs::symlink_metadata(&link).is_err());
        assert_eq!(std::fs::read(&sibling).unwrap(), b"keep");
    }

    #[test]
    fn removing_a_junction_to_a_live_folder_elsewhere_leaves_that_folder_intact() {
        let here = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        let target = elsewhere.path().join("data");
        std::fs::create_dir_all(target.join("sub")).unwrap();
        std::fs::write(target.join("a.txt"), b"a").unwrap();
        std::fs::write(target.join("sub").join("b.txt"), b"b").unwrap();
        let link = here.path().join("live");
        junction(&link, &target);
        // A live link is not broken: the recheck refuses it before anything is removed.
        assert!(disk::recheck(&broken(&link)).is_err());
        // Even called directly, only the link goes.
        remove_link(&link).unwrap();
        assert!(std::fs::symlink_metadata(&link).is_err());
        assert_eq!(std::fs::read(target.join("a.txt")).unwrap(), b"a");
        assert_eq!(
            std::fs::read(target.join("sub").join("b.txt")).unwrap(),
            b"b"
        );
    }

    #[test]
    fn links_are_planned_through_the_gate_and_each_removal_is_logged() {
        let dir = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        let gone = dir.path().join("gone");
        std::fs::create_dir(&gone).unwrap();
        let dead = dir.path().join("dead");
        junction(&dead, &gone);
        std::fs::remove_dir(&gone).unwrap();
        let target = elsewhere.path().join("live");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("x.txt"), b"x").unwrap();
        let live = dir.path().join("live");
        junction(&live, &target);
        let (items, blocked) = plan_links(&[broken(&dead), broken(&live)]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].category, CATEGORY);
        assert_eq!(blocked.len(), 1);
        assert!(blocked[0].reason.contains("guard.reparse"), "{blocked:?}");

        let logs = dir.path().join("logs");
        let out = execute_links("plan-1", &[broken(&dead)], &logs);
        assert_eq!(out[0].status, "deleted_permanent");
        assert!(std::fs::symlink_metadata(&dead).is_err());
        assert!(target.join("x.txt").exists());
        let lines = crate::storage::read_cleanup_logs(&logs, 10);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            (lines[0].status.as_str(), lines[0].mode.as_str()),
            ("deleted_permanent", "permanent")
        );
    }

    #[test]
    fn a_plain_folder_or_file_is_never_removed_as_a_link() {
        let dir = TempDir::new().unwrap();
        let folder = dir.path().join("f");
        std::fs::create_dir(&folder).unwrap();
        let file = dir.path().join("x.txt");
        std::fs::write(&file, b"").unwrap();
        assert!(remove_link(&folder).is_err());
        assert!(remove_link(&file).is_err());
        assert!(remove_link(&dir.path().join("missing")).is_err());
        assert!(folder.is_dir() && file.is_file());
    }

    /// Symbolic links need Developer Mode or an administrator; without them this test says so
    /// and checks nothing.
    #[test]
    fn symbolic_links_to_a_file_and_a_folder_are_removed_without_touching_the_targets() {
        let here = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        let file = elsewhere.path().join("t.txt");
        std::fs::write(&file, b"t").unwrap();
        let folder = elsewhere.path().join("d");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("in.txt"), b"in").unwrap();
        let (fl, dl) = (here.path().join("fl"), here.path().join("dl"));
        if std::os::windows::fs::symlink_file(&file, &fl).is_err() {
            eprintln!("SKIPPED: no privilege to create symbolic links here");
            return;
        }
        std::os::windows::fs::symlink_dir(&folder, &dl).unwrap();
        remove_link(&fl).unwrap();
        remove_link(&dl).unwrap();
        assert!(std::fs::symlink_metadata(&fl).is_err() && std::fs::symlink_metadata(&dl).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"t");
        assert_eq!(std::fs::read(folder.join("in.txt")).unwrap(), b"in");
        // Broken ones: the target is gone, the recheck passes and only the link is removed.
        let (bf, bd) = (here.path().join("bf"), here.path().join("bd"));
        let gone = elsewhere.path().join("gone.txt");
        std::fs::write(&gone, b"g").unwrap();
        std::os::windows::fs::symlink_file(&gone, &bf).unwrap();
        std::os::windows::fs::symlink_dir(elsewhere.path().join("nodir"), &bd).unwrap();
        std::fs::remove_file(&gone).unwrap();
        for l in [&bf, &bd] {
            assert!(disk::recheck(&broken(l)).is_ok(), "{}", l.display());
            remove_link(l).unwrap();
            assert!(std::fs::symlink_metadata(l).is_err());
        }
        assert!(folder.join("in.txt").exists());
    }
}

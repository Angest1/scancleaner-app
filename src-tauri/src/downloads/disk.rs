//! The disk's word on a file, asked when the plan is made and right before it is deleted. The
//! index may be behind: a file is only offered to the Recycle Bin if it is still what was shown.
//! Any doubt (an error, a link, a cloud placeholder, a change) means it is left alone.

use std::collections::HashSet;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

use super::{group_of, is_direct_child, min_age_secs, old_enough, owner_closed, Finding, Group};
use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::duplicates::files::{facts_at, is_readable, long};
use crate::empties::plain_path;
use crate::empties::policy::Policy;
use crate::scanner::fallback_walk::filetime_to_unix_secs;

pub const CHANGED: &str = "[[downloads.changed]]";
pub const BROWSER_OPEN: &str = "[[downloads.browserOpen]]";

const NOT_PLAIN: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

/// The Downloads folder is an ordinary folder: not a link, not a cloud placeholder.
pub fn root_is_plain(root: &Path) -> bool {
    std::fs::symlink_metadata(root)
        .is_ok_and(|m| m.is_dir() && m.file_attributes() & NOT_PLAIN == 0)
}

/// Nobody has the file open: it can be opened for reading without sharing it. Nothing is read or
/// changed, and the handle is closed at once.
pub fn free_to_open(path: &Path) -> bool {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(long(path))
        .is_ok()
}

/// What the check needs besides the file.
pub struct Context<'a> {
    pub root: &'a Path,
    pub policy: &'a Policy,
    pub now: i64,
    pub min_age_days: u32,
    /// Process names in lower case right now. `None`: the list could not be read.
    pub running: Option<&'a HashSet<String>>,
}

/// Whether `finding` is still what the scan said. `Err` carries the message to show.
pub fn recheck(finding: &Finding, ctx: &Context) -> Result<(), String> {
    let path = &finding.path;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // The check below uses the long-path prefix and the Recycle Bin does not: a name the two read
    // differently could send another file away.
    let same_group = group_of(&name) == Some(finding.group);
    let inside = is_direct_child(path, ctx.root)
        && plain_path(path)
        && same_group
        && !ctx.policy.is_excluded(&normalize_lexical_lower(path))
        && !ctx.policy.is_protected(path);
    if !inside || !root_is_plain(ctx.root) {
        return Err(CHANGED.to_string());
    }
    // `facts_at` refuses links, placeholders and folders before it opens anything.
    let facts = facts_at(path).map_err(|_| CHANGED.to_string())?;
    let same = is_readable(facts.attributes)
        && facts.size == finding.size
        && filetime_to_unix_secs(facts.modified as i64) == finding.modified_ts
        && old_enough(
            finding.modified_ts,
            ctx.now,
            min_age_secs(finding.group, ctx.min_age_days),
        );
    if !same {
        return Err(CHANGED.to_string());
    }
    if finding.group == Group::Incomplete
        && !(owner_closed(&name, ctx.running) && free_to_open(path))
    {
        return Err(BROWSER_OPEN.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev_cleaner::schema::SafetyLevel;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    struct Fixture {
        dir: TempDir,
        policy: Policy,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                dir: TempDir::new().unwrap(),
                policy: Policy::with(&[], &[], None),
            }
        }

        /// A file of `days` days ago, and the finding the index would have for it.
        fn file(&self, name: &str, days: u64) -> Finding {
            let path = self.dir.path().join(name);
            std::fs::write(&path, b"data").unwrap();
            let when = SystemTime::now() - Duration::from_secs(days * 86_400);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(when)
                .unwrap();
            let facts = facts_at(&path).unwrap();
            Finding {
                group: group_of(name).unwrap(),
                size: facts.size,
                modified_ts: filetime_to_unix_secs(facts.modified as i64),
                level: SafetyLevel::Revisar,
                installed: false,
                extracted: false,
                path,
            }
        }

        fn check(&self, f: &Finding, running: Option<&HashSet<String>>) -> Result<(), String> {
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64;
            recheck(
                f,
                &Context {
                    root: self.dir.path(),
                    policy: &self.policy,
                    now,
                    min_age_days: 30,
                    running,
                },
            )
        }
    }

    fn none() -> HashSet<String> {
        HashSet::new()
    }

    #[test]
    fn a_file_that_is_still_what_was_shown_passes() {
        let fx = Fixture::new();
        let f = fx.file("setup.exe", 60);
        assert_eq!(fx.check(&f, Some(&none())), Ok(()));
    }

    #[test]
    fn a_file_that_changed_since_the_scan_is_left_alone() {
        let fx = Fixture::new();
        let f = fx.file("setup.exe", 60);
        std::fs::write(&f.path, b"longer data").unwrap();
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));

        let g = fx.file("again.exe", 60);
        let newer = Finding {
            modified_ts: g.modified_ts + 5,
            ..g.clone()
        };
        assert_eq!(fx.check(&newer, Some(&none())), Err(CHANGED.into()));
        let bigger = Finding {
            size: g.size + 1,
            ..g
        };
        assert_eq!(fx.check(&bigger, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn a_file_that_is_gone_or_became_a_folder_is_left_alone() {
        let fx = Fixture::new();
        let f = fx.file("setup.exe", 60);
        std::fs::remove_file(&f.path).unwrap();
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
        std::fs::create_dir(&f.path).unwrap();
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn a_file_touched_since_is_no_longer_old() {
        let fx = Fixture::new();
        let f = fx.file("setup.exe", 60);
        // Written now with the time the index had: the time on the disk is no longer that one.
        std::fs::write(&f.path, b"data").unwrap();
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
        // The same content and time as shown, but the file is only 5 days old.
        let young = fx.file("young.exe", 5);
        assert_eq!(fx.check(&young, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn a_file_outside_the_folder_or_in_a_subfolder_is_refused() {
        let fx = Fixture::new();
        let other = Fixture::new();
        let f = other.file("setup.exe", 60);
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
        let sub = fx.dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("setup.exe"), b"data").unwrap();
        let mut g = fx.file("setup.exe", 60);
        g.path = sub.join("setup.exe");
        assert_eq!(fx.check(&g, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn a_file_the_policy_covers_is_refused() {
        let mut fx = Fixture::new();
        let f = fx.file("setup.exe", 60);
        fx.policy = Policy::with(&[], std::slice::from_ref(&f.path), None);
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn an_unfinished_download_is_not_touched_with_its_browser_open() {
        let fx = Fixture::new();
        let f = fx.file("big.zip.crdownload", 3);
        assert_eq!(fx.check(&f, Some(&none())), Ok(()));
        let open: HashSet<String> = ["msedge.exe".to_string()].into();
        assert_eq!(fx.check(&f, Some(&open)), Err(BROWSER_OPEN.into()));
        assert_eq!(fx.check(&f, None), Err(BROWSER_OPEN.into()));
        let part = fx.file("big.zip.part", 3);
        let ff: HashSet<String> = ["firefox.exe".to_string()].into();
        assert_eq!(fx.check(&part, Some(&ff)), Err(BROWSER_OPEN.into()));
        assert_eq!(fx.check(&part, Some(&none())), Ok(()));
    }

    #[test]
    fn an_unfinished_download_somebody_has_open_is_not_touched_even_with_no_browser_listed() {
        let fx = Fixture::new();
        let f = fx.file("big.zip.crdownload", 3);
        assert!(free_to_open(&f.path));
        let held = std::fs::File::open(&f.path).unwrap();
        assert!(!free_to_open(&f.path));
        assert_eq!(fx.check(&f, Some(&none())), Err(BROWSER_OPEN.into()));
        drop(held);
        assert_eq!(fx.check(&f, Some(&none())), Ok(()));
        // The check changed nothing.
        assert_eq!(std::fs::read(&f.path).unwrap(), b"data");
    }

    #[test]
    fn a_file_that_is_not_an_unfinished_download_does_not_need_the_processes() {
        let fx = Fixture::new();
        let f = fx.file("a.iso", 60);
        assert_eq!(fx.check(&f, None), Ok(()));
    }

    #[test]
    fn a_young_unfinished_download_is_not_touched() {
        let fx = Fixture::new();
        let f = fx.file("a.crdownload", 0);
        assert_eq!(fx.check(&f, Some(&none())), Err(CHANGED.into()));
    }

    #[test]
    fn the_folder_must_be_a_plain_folder() {
        let fx = Fixture::new();
        assert!(root_is_plain(fx.dir.path()));
        assert!(!root_is_plain(&fx.dir.path().join("missing")));
        let plain_file = fx.dir.path().join("a.txt");
        std::fs::write(&plain_file, b"x").unwrap();
        assert!(!root_is_plain(&plain_file));
    }
}

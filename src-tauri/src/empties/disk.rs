//! The disk's word on an item, asked right before it is deleted. The index may be behind: an item
//! is only deleted if what it was still holds. Any doubt (an error, a link, a cloud placeholder)
//! means it does not.

use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, WIN32_FIND_STREAM_DATA,
};

use super::links::{self, Verdict};
use super::{Finding, Kind, State};
use crate::duplicates::files::{facts_at, long};

const CHANGED: &str = "[[empties.changed]]";
const MAX_ENTRIES: usize = 200_000;
const MAX_DEPTH: usize = 128;

const NOT_PLAIN: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

/// Whether `finding` is still what the scan said. `Err` carries the message to show.
pub fn recheck(finding: &Finding) -> Result<(), String> {
    // The check below uses the long-path prefix and the Recycle Bin does not: a name
    // the two read differently could send another item away.
    if !super::plain_path(&finding.path) {
        return Err(CHANGED.to_string());
    }
    let still = match (finding.kind, finding.state) {
        (Kind::Folder, State::Empty) => folder_has_no_files(&finding.path),
        (Kind::File, State::Empty) => file_is_empty(&finding.path),
        (Kind::Link, State::Broken) => links::link(&finding.path).state == State::Broken,
        (Kind::Shortcut, State::Broken) => {
            matches!(
                links::shortcut(&finding.path),
                Verdict {
                    state: State::Broken,
                    ..
                }
            )
        }
        _ => false,
    };
    if still {
        Ok(())
    } else {
        Err(CHANGED.to_string())
    }
}

/// A folder whose whole subtree holds no file. Links and placeholders are not walked: they count as
/// something inside, and so does anything that cannot be read.
pub fn folder_has_no_files(path: &Path) -> bool {
    let mut budget = MAX_ENTRIES;
    walk(&long(path), 0, &mut budget)
}

fn walk(dir: &Path, depth: usize, budget: &mut usize) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.is_dir() || meta.file_attributes() & NOT_PLAIN != 0 || depth > MAX_DEPTH {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else { return false };
        *budget = match budget.checked_sub(1) {
            Some(b) => b,
            None => return false,
        };
        let child = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&child) else {
            return false;
        };
        if !meta.is_dir() || meta.file_attributes() & NOT_PLAIN != 0 {
            return false;
        }
        if !walk(&child, depth + 1, budget) {
            return false;
        }
    }
    true
}

/// A plain file of 0 bytes with a single name and no stream besides the main one.
pub fn file_is_empty(path: &Path) -> bool {
    // `facts_at` refuses links, placeholders and folders before it opens anything.
    facts_at(path).is_ok_and(|f| f.size == 0 && f.links == 1) && has_only_main_stream(path)
}

fn has_only_main_stream(path: &Path) -> bool {
    let wide: Vec<u16> = long(path)
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut data = WIN32_FIND_STREAM_DATA::default();
    // SAFETY: a NUL-terminated path and a buffer of the size the class asks for.
    let Ok(handle) = (unsafe {
        FindFirstStreamW(
            PCWSTR(wide.as_ptr()),
            FindStreamInfoStandard,
            (&raw mut data).cast(),
            0,
        )
    }) else {
        return false;
    };
    let main = |d: &WIN32_FIND_STREAM_DATA| {
        let end = d.cStreamName.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf16_lossy(&d.cStreamName[..end]) == "::$DATA"
    };
    let mut only = main(&data);
    // SAFETY: `handle` comes from the call above and is closed once.
    unsafe {
        while only && FindNextStreamW(HANDLE(handle.0), (&raw mut data).cast()).is_ok() {
            only = false;
        }
        let _ = FindClose(handle);
    }
    only
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn nested_empty_folders_have_no_files_but_one_file_anywhere_changes_it() {
        let dir = TempDir::new().unwrap();
        let top = dir.path().join("a");
        std::fs::create_dir_all(top.join("b").join("c")).unwrap();
        assert!(folder_has_no_files(&top));
        std::fs::write(top.join("b").join("c").join("x"), b"").unwrap();
        assert!(!folder_has_no_files(&top));
    }

    #[test]
    fn a_missing_folder_or_a_file_is_not_an_empty_folder() {
        let dir = TempDir::new().unwrap();
        assert!(!folder_has_no_files(&dir.path().join("nope")));
        let file = dir.path().join("f");
        std::fs::write(&file, b"").unwrap();
        assert!(!folder_has_no_files(&file));
    }

    #[test]
    fn a_junction_inside_makes_the_folder_not_empty_and_is_not_followed() {
        let dir = TempDir::new().unwrap();
        let top = dir.path().join("top");
        let target = dir.path().join("target");
        std::fs::create_dir_all(&top).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(top.join("j"))
            .arg(&target)
            .output()
            .unwrap()
            .status;
        assert!(status.success());
        assert!(!folder_has_no_files(&top));
        assert!(target.exists());
    }

    #[test]
    fn recheck_refuses_what_changed_since_the_scan() {
        let dir = TempDir::new().unwrap();
        let folder = dir.path().join("f");
        std::fs::create_dir(&folder).unwrap();
        let file = dir.path().join("e.txt");
        std::fs::write(&file, b"").unwrap();
        let finding = |path: &Path, kind| Finding {
            id: 0,
            path: path.to_path_buf(),
            kind,
            state: State::Empty,
            target: None,
            modified_ts: 0,
        };
        let (a, b) = (finding(&folder, Kind::Folder), finding(&file, Kind::File));
        assert!(recheck(&a).is_ok() && recheck(&b).is_ok());
        std::fs::write(folder.join("new.txt"), b"x").unwrap();
        std::fs::write(&file, b"x").unwrap();
        assert!(recheck(&a).is_err() && recheck(&b).is_err());
        // Whatever the disk says, a name that ends in a dot is never planned.
        let odd = dir.path().join("odd.");
        assert!(recheck(&finding(&odd, Kind::Folder)).is_err());
        // A path that is not a broken link (any more) is not deleted as one.
        let link = Finding {
            state: State::Broken,
            ..finding(&file, Kind::Link)
        };
        assert!(recheck(&link).is_err());
    }

    #[test]
    fn only_a_plain_file_of_zero_bytes_is_empty() {
        let dir = TempDir::new().unwrap();
        let empty = dir.path().join("e.txt");
        std::fs::write(&empty, b"").unwrap();
        assert!(file_is_empty(&empty));
        let full = dir.path().join("f.txt");
        std::fs::write(&full, b"x").unwrap();
        assert!(!file_is_empty(&full));
        assert!(!file_is_empty(&dir.path().join("missing")));
        assert!(!file_is_empty(dir.path()));
    }

    #[test]
    fn a_file_with_a_second_name_or_a_stream_is_not_empty() {
        let dir = TempDir::new().unwrap();
        let one = dir.path().join("one");
        std::fs::write(&one, b"").unwrap();
        std::fs::hard_link(&one, dir.path().join("two")).unwrap();
        assert!(!file_is_empty(&one));
        let streamed = dir.path().join("s");
        std::fs::write(&streamed, b"").unwrap();
        std::fs::write(format!("{}:extra", streamed.display()), b"data").unwrap();
        assert!(!file_is_empty(&streamed));
    }
}

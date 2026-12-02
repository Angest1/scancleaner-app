//! Replaces a copy with a hard link to another one. The copy is never deleted first: a link to the
//! file that stays is made under a temporary name next to it and then renamed over the copy in one
//! step. Whatever fails, the name keeps its content.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_HANDLE_EOF, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard,
    GetVolumeInformationByHandleW, FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_READONLY,
    FILE_ATTRIBUTE_SYSTEM, WIN32_FIND_STREAM_DATA,
};

use super::files::{
    facts_at, facts_of, inside, is_system_place, long, open, same_content, FileFacts, Share,
};
use super::scan::Member;
use super::select::{lock_keeper, Chosen};
use crate::cleaner::guardrails::{normalize_lexical_lower, validate_target_path};
use crate::deletion::stop_signal;

pub const CATEGORY: &str = "duplicate_hardlink";

/// A copy and the files of its group it could be linked to.
#[derive(Debug, Clone)]
pub struct LinkItem {
    pub size: u64,
    pub keep: Vec<Member>,
    pub target: Member,
}

/// What can be linked and, with its reason, what cannot.
pub fn plan(chosen: &[Chosen]) -> (Vec<LinkItem>, Vec<(PathBuf, String)>) {
    let (mut items, mut blocked) = (Vec::new(), Vec::new());
    for c in chosen {
        for target in &c.remove {
            match linkable(c, target) {
                Ok(keep) => items.push(LinkItem {
                    size: c.size,
                    keep,
                    target: target.clone(),
                }),
                Err(reason) => blocked.push((target.path.clone(), reason)),
            }
        }
    }
    (items, blocked)
}

fn linkable(c: &Chosen, target: &Member) -> Result<Vec<Member>, String> {
    allowed_place(&target.path)?;
    let same_volume: Vec<&Member> = c
        .keep
        .iter()
        .filter(|k| k.facts.key.volume == target.facts.key.volume)
        .collect();
    if same_volume.is_empty() {
        return Err("[[errors.duplicates.otherVolume]]".into());
    }
    let mut refusal = String::new();
    let keep: Vec<Member> = same_volume
        .into_iter()
        .filter(|k| {
            match allowed_place(&k.path)
                .and_then(|()| super::link_guard::same_guard(&target.path, &k.path))
            {
                Ok(()) => true,
                Err(e) => {
                    refusal = e;
                    false
                }
            }
        })
        .cloned()
        .collect();
    if keep.is_empty() {
        Err(refusal)
    } else {
        Ok(keep)
    }
}

/// Not protected, not of the system or of a program, and reached without crossing a link.
fn allowed_place(path: &Path) -> Result<(), String> {
    validate_target_path(path).map_err(|v| v.reason)?;
    let norm = normalize_lexical_lower(path);
    let real = std::fs::canonicalize(long(path)).map_err(|e| e.to_string())?;
    if normalize_lexical_lower(&real) != norm {
        return Err("[[errors.duplicates.throughLink]]".into());
    }
    let program_data = ["ProgramData", "ALLUSERSPROFILE"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|v| normalize_lexical_lower(Path::new(&v)));
    let local_programs = std::env::var_os("LOCALAPPDATA").into_iter().flat_map(|v| {
        let base = normalize_lexical_lower(Path::new(&v));
        [
            format!(r"{base}\programs"),
            format!(r"{base}\packages"),
            format!(r"{base}\microsoft\windowsapps"),
        ]
    });
    if is_system_place(&norm)
        || program_data
            .chain(local_programs)
            .any(|base| inside(&norm, &base))
    {
        return Err("[[errors.duplicates.systemPlace]]".into());
    }
    Ok(())
}

fn is_ntfs(file: &File) -> bool {
    let mut name = [0u16; 32];
    // SAFETY: the handle is open while `file` is borrowed; the buffer is ours.
    let ok = unsafe {
        GetVolumeInformationByHandleW(
            HANDLE(file.as_raw_handle()),
            None,
            None,
            None,
            None,
            Some(&mut name),
        )
    };
    ok.is_ok() && String::from_utf16_lossy(&name).trim_end_matches('\0') == "NTFS"
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Content beside the main one, which the link would lose. The mark of a downloaded file does not
/// count.
fn has_other_streams(path: &Path) -> Result<bool, String> {
    let path = wide(&long(path));
    let mut data = WIN32_FIND_STREAM_DATA::default();
    // SAFETY: the path ends in a NUL and the buffer is the one the level asks for.
    unsafe {
        let find = FindFirstStreamW(
            PCWSTR(path.as_ptr()),
            FindStreamInfoStandard,
            (&raw mut data).cast(),
            0,
        )
        .map_err(|e| e.to_string())?;
        let mut other = false;
        let mut result = Ok(());
        loop {
            let len = data.cStreamName.iter().position(|c| *c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&data.cStreamName[..len]).to_ascii_lowercase();
            other |= name != "::$data" && name != ":zone.identifier:$data";
            if let Err(e) = FindNextStreamW(find, (&raw mut data).cast()) {
                if GetLastError() != ERROR_HANDLE_EOF {
                    result = Err(e.to_string());
                }
                break;
            }
        }
        let _ = FindClose(find);
        result.map(|()| other)
    }
}

/// Checks everything again with both files held and replaces the copy. `going` are all the copies of
/// the run: none of them can be the file that stays.
pub fn replace(item: &LinkItem, going: &HashSet<super::files::FileKey>) -> Result<(), String> {
    if stop_signal::requested() {
        return Err(stop_signal::STOPPED_DETAIL.into());
    }
    let target = &item.target;
    allowed_place(&target.path)?;
    let keep = item.keep.iter().filter(|k| allowed_place(&k.path).is_ok());
    // Nobody can change either while we look. The file that stays can be renamed or deleted: the
    // temporary link keeps its content.
    let (mut keeper, member) = lock_keeper(keep, item.size, going, Share::NoWrite)
        .ok_or_else(|| "[[errors.duplicates.keeperGone]]".to_string())?;
    let (mut copy, copy_facts) = open(&target.path, Share::NoWrite)?;
    let keeper_facts = facts_of(&keeper)?;
    if copy_facts.key != target.facts.key || copy_facts.size != item.size {
        return Err("[[errors.duplicates.changed]]".into());
    }
    if copy_facts.key.volume != keeper_facts.key.volume {
        return Err("[[errors.duplicates.otherVolume]]".into());
    }
    if copy_facts.key == keeper_facts.key {
        return Err("[[errors.duplicates.changed]]".into());
    }
    if !is_ntfs(&keeper) || !is_ntfs(&copy) {
        return Err("[[errors.duplicates.notNtfs]]".into());
    }
    let special = FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_READONLY.0 | FILE_ATTRIBUTE_ENCRYPTED.0;
    if (copy_facts.attributes | keeper_facts.attributes) & special != 0
        || has_other_streams(&target.path)?
    {
        return Err("[[errors.duplicates.special]]".into());
    }
    // The link would give the copy the owner, the access list and the streams of the other.
    super::link_guard::same_guard(&target.path, &member.path)?;
    keeper.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if !same_content(&mut keeper, &mut copy, stop_signal::requested)? {
        return Err("[[errors.duplicates.changed]]".into());
    }
    swap(&member.path, &keeper_facts, &target.path, &copy_facts)
}

/// The path still names that file, with the size and the date it had.
fn unchanged(path: &Path, was: &FileFacts) -> bool {
    facts_at(path)
        .is_ok_and(|f| f.key == was.key && f.size == was.size && f.modified == was.modified)
}

/// Links `keep` under a temporary name in the folder of `target` and renames it over `target`, if
/// both are still the files that were compared: a program may have saved `target` by replacing it.
fn swap(
    keep: &Path,
    keep_was: &FileFacts,
    target: &Path,
    target_was: &FileFacts,
) -> Result<(), String> {
    let temp = target.with_file_name(format!(
        ".scancleaner-link-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::hard_link(long(keep), long(&temp)).map_err(|e| e.to_string())?;
    // The target goes last, right before the rename.
    let same =
        unchanged(&temp, keep_was) && unchanged(keep, keep_was) && unchanged(target, target_was);
    let done = if same {
        std::fs::rename(long(&temp), long(target)).map_err(|e| e.to_string())
    } else {
        Err("[[errors.duplicates.changed]]".into())
    };
    if done.is_err() {
        // Only ever the link made above: the file it names has at least one more name.
        if facts_at(&temp).is_ok_and(|f| f.links > 1) {
            let _ = std::fs::remove_file(long(&temp));
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_target_replaced_after_the_comparison_survives() {
        let dir = tempfile::TempDir::new().unwrap();
        let keep = dir.path().join("keep.bin");
        let target = dir.path().join("target.bin");
        fs::write(&keep, b"same").unwrap();
        fs::write(&target, b"same").unwrap();
        let keep_was = facts_at(&keep).unwrap();
        // Held as `replace` does, so its file ID cannot be reused.
        let (_held, target_was) = open(&target, Share::NoWrite).unwrap();

        // Another program saves: a new file renamed over the old one, same size.
        let new = dir.path().join("new.bin");
        fs::write(&new, b"mine").unwrap();
        fs::rename(&new, &target).unwrap();

        let got = swap(&keep, &keep_was, &target, &target_was);
        assert_eq!(got.unwrap_err(), "[[errors.duplicates.changed]]");
        assert_eq!(fs::read(&target).unwrap(), b"mine");
        assert_eq!(fs::read(&keep).unwrap(), b"same");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_keeper_replaced_after_the_comparison_leaves_the_target_alone() {
        let dir = tempfile::TempDir::new().unwrap();
        let keep = dir.path().join("keep.bin");
        let target = dir.path().join("target.bin");
        fs::write(&keep, b"same").unwrap();
        fs::write(&target, b"same").unwrap();
        let (_held, keep_was) = open(&keep, Share::NoWrite).unwrap();
        let target_was = facts_at(&target).unwrap();
        let new = dir.path().join("new.bin");
        fs::write(&new, b"mine").unwrap();
        fs::rename(&new, &keep).unwrap();

        assert!(swap(&keep, &keep_was, &target, &target_was).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"same");
        assert_eq!(fs::read(&keep).unwrap(), b"mine");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

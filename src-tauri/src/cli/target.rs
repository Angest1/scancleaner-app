//! The drive or folder a command works on: validated, and read from the saved index when that is
//! up to date, from the disk otherwise. Nothing here writes the index.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::cleaner::guardrails::is_reparse_point;
use crate::elevation::is_elevated;
use crate::index::snapshot::{default_snapshot_path, load_volume_snapshot};
use crate::index::usn::{
    sync_tree_with_usn, RealFileMetaLookup, UsnJournalReader, UsnSyncOutcome, WinUsnJournalReader,
};
use crate::scanner::derived::DerivedBuildContext;
use crate::scanner::drives::list_drives;
use crate::scanner::model::{FileSystemType, NodeId, NodeKind, ScanTree};
use crate::scanner::{is_volume_root, scan_directory_with_options, ScanOptions};
use crate::service::client::{ping_service, ServiceUsnJournalReader};

/// What a command works on.
pub struct Loaded {
    pub tree: ScanTree,
    /// The folder asked for, inside `tree`.
    pub root: NodeId,
    /// `true` when the saved index was current and no scan was needed.
    pub from_index: bool,
}

/// A local folder or drive, absolute, with no `..`, no network, device or stream syntax and
/// without being a link. `X:` and `X:\` are both the root of the drive.
pub fn resolve_folder(raw: &str) -> Result<PathBuf, String> {
    let text = raw.trim();
    if text.is_empty() || text.contains('\0') {
        return Err(crate::msg!("cli.error.invalidPath", path = raw));
    }
    // `std::path::absolute` resolves `..` by itself: it is refused before.
    if Path::new(text)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(crate::msg!("cli.error.notLocal", path = raw));
    }
    let bytes = text.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    // A relative path is taken from the current folder; `\\server\share`, `\\?\` and `\\.\` are not.
    if text.starts_with(r"\\")
        || text.starts_with("//")
        || text.get(2..).unwrap_or("").contains(':')
    {
        return Err(crate::msg!("cli.error.notLocal", path = raw));
    }
    let path = if has_drive && text.len() == 2 {
        PathBuf::from(format!("{text}\\"))
    } else {
        std::path::absolute(text).map_err(|_| crate::msg!("cli.error.invalidPath", path = raw))?
    };
    let mut parts = path.components();
    let drive_ok = matches!(parts.next(), Some(Component::Prefix(p))
        if matches!(p.kind(), std::path::Prefix::Disk(_)));
    if !drive_ok || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(crate::msg!("cli.error.notLocal", path = raw));
    }
    let root = format!(
        "{}:\\",
        path.to_string_lossy()
            .chars()
            .next()
            .unwrap_or('C')
            .to_ascii_uppercase()
    );
    let available = list_drives(false)
        .iter()
        .any(|d| d.available && d.root_path.eq_ignore_ascii_case(&root));
    if !available {
        return Err(crate::msg!("cli.error.noDrive", drive = root));
    }
    if !path.is_dir() {
        return Err(crate::msg!("cli.error.notFolder", path = raw));
    }
    if !is_volume_root(&path) && is_reparse_point(&path) {
        return Err(crate::msg!("cli.error.isLink", path = raw));
    }
    Ok(path)
}

/// The file to export to: `.csv` or `.json`, in a folder that exists, and not there yet. Checked
/// before the scan so a long run is not lost to a typo.
pub fn resolve_export(raw: &Path) -> Result<(PathBuf, crate::export::Format), String> {
    let shown = raw.to_string_lossy();
    let format = crate::export::Format::from_path(raw)
        .ok_or_else(|| crate::msg!("cli.error.exportExtension", path = shown))?;
    let text = shown.trim();
    if text.starts_with(r"\\")
        || text.starts_with("//")
        || text.get(2..).unwrap_or("").contains(':')
    {
        return Err(crate::msg!("cli.error.notLocal", path = shown));
    }
    if raw.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(crate::msg!("cli.error.notLocal", path = shown));
    }
    let path =
        std::path::absolute(raw).map_err(|_| crate::msg!("cli.error.invalidPath", path = shown))?;
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(crate::msg!("cli.error.notLocal", path = shown));
    }
    if path.parent().is_none_or(|p| !p.is_dir()) {
        return Err(crate::msg!("cli.error.exportFolder", path = shown));
    }
    if path.symlink_metadata().is_ok() {
        return Err(crate::msg!("cli.error.exportExists", path = shown));
    }
    Ok((path, format))
}

/// The saved index of the drive, brought up to date with the USN journal. `None` when there is
/// none, it cannot be read, or the journal cannot say that nothing was missed.
fn current_index(root: &str, ctx: &DerivedBuildContext) -> Option<ScanTree> {
    let drive = list_drives(false)
        .into_iter()
        .find(|d| d.available && d.root_path.eq_ignore_ascii_case(root))?;
    let path = default_snapshot_path(&drive.root_path, drive.volume_serial);
    let (mut tree, _) = load_volume_snapshot(&path, Some(drive.volume_serial)).ok()?;
    let elevated = is_elevated();
    if tree.fs_type != FileSystemType::Ntfs || !(elevated || ping_service()) {
        return None;
    }
    let reader: Box<dyn UsnJournalReader> = if elevated {
        Box::new(WinUsnJournalReader)
    } else {
        Box::new(ServiceUsnJournalReader)
    };
    matches!(
        sync_tree_with_usn(&mut tree, reader.as_ref(), &RealFileMetaLookup, ctx),
        UsnSyncOutcome::UpToDate { .. }
    )
    .then_some(tree)
}

/// Uses the saved index when it exists and is current; scans otherwise. A cloud placeholder is
/// listed by the scan but never opened.
pub fn load(path: &Path, on_progress: impl Fn(u64) + Send + Sync) -> Result<Loaded, String> {
    let drive = format!(
        "{}:\\",
        path.to_string_lossy()
            .chars()
            .next()
            .unwrap_or('C')
            .to_ascii_uppercase()
    );
    let ctx = DerivedBuildContext::load_default();
    if let Some(tree) = current_index(&drive, &ctx) {
        if let Some(root) = tree
            .find_node_by_path(path)
            .filter(|n| tree.kind_of(*n) != NodeKind::File)
        {
            return Ok(Loaded {
                tree,
                root,
                from_index: true,
            });
        }
    }
    let tree = scan_directory_with_options(
        path.to_path_buf(),
        ScanOptions::default(),
        Arc::new(AtomicBool::new(false)),
        move |p| on_progress(p.scanned_files),
    );
    Ok(Loaded {
        tree,
        root: 0,
        from_index: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_device_and_parent_paths_are_refused() {
        for bad in [
            "",
            r"\\server\share",
            r"\\?\C:\Windows",
            r"\\.\PhysicalDrive0",
            "C:\\a\\..\\b",
            "C:\\a:stream",
            "Z:\\this\\drive\\does\\not\\exist\\at\\all",
        ] {
            assert!(resolve_folder(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_parent_component_is_refused_even_when_the_folder_exists() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let tricky = format!(r"{}\sub\..", dir.path().display());
        assert!(resolve_folder(&tricky).is_err());
        let export = format!(r"{}\sub\..\a.csv", dir.path().display());
        assert!(resolve_export(Path::new(&export)).is_err());
    }

    #[test]
    fn a_temporary_folder_is_accepted() {
        let dir = tempfile::TempDir::new().unwrap();
        assert_eq!(
            resolve_folder(&dir.path().to_string_lossy()).as_deref(),
            Ok(dir.path())
        );
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(resolve_folder(&file.to_string_lossy()).is_err());
    }

    #[test]
    fn the_export_needs_the_right_extension_a_folder_and_no_file_in_the_way() {
        let dir = tempfile::TempDir::new().unwrap();
        let ok = dir.path().join("out.CSV");
        assert!(resolve_export(&ok).is_ok());
        assert!(resolve_export(&dir.path().join("out.txt")).is_err());
        assert!(resolve_export(&dir.path().join("no-folder").join("a.csv")).is_err());
        std::fs::write(&ok, "mine").unwrap();
        assert!(resolve_export(&ok).is_err());
        assert!(resolve_export(Path::new(r"\\server\share\a.csv")).is_err());
    }
}

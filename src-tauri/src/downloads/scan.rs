//! What the index says of the Downloads folder: the files right inside it that are of a kind
//! offered and old enough. Nothing is read from the disk here, and folders are never offered or
//! entered: what was extracted from an archive stays where it is.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{group_of, min_age_secs, old_enough, Group};
use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::empties::odd_name;
use crate::empties::policy::Policy;
use crate::scanner::model::{NodeFlags, NodeId, NodeKind, ScanTree};

/// A candidate: the disk still has to say whether it is one.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub group: Group,
    pub size: u64,
    pub modified_ts: i64,
    /// A folder with the base name of the archive, with something in it, is next to it.
    pub extracted: bool,
}

/// Anything of these on a node and it is left alone. A downloaded file carries an alternate data
/// stream (`Zone.Identifier`), so that one is not a reason.
const SKIP: NodeFlags = NodeFlags::TOMBSTONE
    .union(NodeFlags::OPTIMISTIC_HIDDEN)
    .union(NodeFlags::PENDING_TRASH)
    .union(NodeFlags::CLOUD_ONLY)
    .union(NodeFlags::RECALL_ON_OPEN)
    .union(NodeFlags::OFFLINE)
    .union(NodeFlags::PROTECTED)
    .union(NodeFlags::SYSTEM);

/// Looks in the folder `root` of `tree`, which is at `root_path`, and nowhere deeper.
pub fn scan_folder(
    tree: &ScanTree,
    root: NodeId,
    root_path: &Path,
    policy: &Policy,
    now: i64,
    min_age_days: u32,
    out: &mut Vec<Candidate>,
) {
    let mut folders = HashSet::new();
    for child in tree.children_iter(root) {
        let flags = tree.flags_of(child);
        if tree.kind_of(child) == NodeKind::Dir
            && !flags.contains(NodeFlags::TOMBSTONE)
            && tree
                .children_iter(child)
                .any(|c| !tree.flags_of(c).contains(NodeFlags::TOMBSTONE))
        {
            folders.insert(tree.node_name(child).to_lowercase());
        }
    }
    for child in tree.children_iter(root) {
        let name = tree.node_name(child);
        if tree.kind_of(child) != NodeKind::File
            || tree.flags_of(child).intersects(SKIP)
            || odd_name(name)
        {
            continue;
        }
        let Some(group) = group_of(name) else {
            continue;
        };
        let path = root_path.join(name);
        let modified_ts = tree.last_write_ts_of(child);
        if !old_enough(modified_ts, now, min_age_secs(group, min_age_days))
            || policy.is_excluded(&normalize_lexical_lower(&path))
            || policy.is_protected(&path)
        {
            continue;
        }
        let extracted = group == Group::Archive
            && name
                .rsplit_once('.')
                .is_some_and(|(stem, _)| folders.contains(&stem.to_lowercase()));
        out.push(Candidate {
            path,
            group,
            size: tree.logical_size[child as usize],
            modified_ts,
            extracted,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::model::FileSystemType;

    const NOW: i64 = 1_800_000_000;
    const OLD: i64 = NOW - 100 * 86_400;

    struct Fixture {
        tree: ScanTree,
        dl: NodeId,
    }

    impl Fixture {
        fn new() -> Self {
            let mut tree = ScanTree::new(PathBuf::from(r"D:\"), 1, FileSystemType::Ntfs);
            let dl = tree.add_child(0, "Descargas", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
            Self { tree, dl }
        }
        fn file(&mut self, name: &str, ts: i64) -> NodeId {
            self.tree.add_child(
                self.dl,
                name,
                NodeKind::File,
                10,
                10,
                ts,
                NodeFlags::empty(),
            )
        }
        fn run(&self) -> Vec<Candidate> {
            let policy = Policy::with(&[], &[], None);
            let mut out = Vec::new();
            scan_folder(
                &self.tree,
                self.dl,
                Path::new(r"D:\Descargas"),
                &policy,
                NOW,
                30,
                &mut out,
            );
            out.sort_by(|a, b| a.path.cmp(&b.path));
            out
        }
    }

    fn names(c: &[Candidate]) -> Vec<String> {
        c.iter()
            .map(|c| c.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn only_the_four_kinds_that_are_old_enough_are_offered() {
        let mut f = Fixture::new();
        for n in ["a.exe", "b.iso", "c.zip", "d.pdf", "e.msi"] {
            f.file(n, OLD);
        }
        f.file("recent.exe", NOW - 86_400);
        f.file("unknown.exe", 0);
        f.file("future.exe", NOW + 1000);
        assert_eq!(names(&f.run()), ["a.exe", "b.iso", "c.zip", "e.msi"]);
    }

    #[test]
    fn an_unfinished_download_needs_a_day_not_the_configured_age() {
        let mut f = Fixture::new();
        f.file("a.crdownload", NOW - 25 * 3600);
        f.file("b.part", NOW - 23 * 3600);
        let got = f.run();
        assert_eq!(names(&got), ["a.crdownload"]);
        assert_eq!(got[0].group, Group::Incomplete);
    }

    #[test]
    fn a_folder_is_never_offered_nor_entered() {
        let mut f = Fixture::new();
        let tool = f
            .tree
            .add_child(f.dl, "tool", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        f.tree.add_child(
            tool,
            "setup.exe",
            NodeKind::File,
            10,
            10,
            OLD,
            NodeFlags::empty(),
        );
        f.tree.add_child(
            f.dl,
            "link.zip",
            NodeKind::Symlink,
            0,
            0,
            OLD,
            NodeFlags::empty(),
        );
        f.tree.add_child(
            f.dl,
            "tool.iso",
            NodeKind::Junction,
            0,
            0,
            OLD,
            NodeFlags::empty(),
        );
        assert!(f.run().is_empty());
    }

    #[test]
    fn placeholders_and_pending_nodes_are_left_alone_but_a_zone_stream_is_not_a_reason() {
        let mut f = Fixture::new();
        for (n, fl) in [
            ("cloud.exe", NodeFlags::CLOUD_ONLY),
            ("off.exe", NodeFlags::OFFLINE),
            ("gone.exe", NodeFlags::TOMBSTONE),
            ("trash.exe", NodeFlags::PENDING_TRASH),
            ("zone.exe", NodeFlags::HAS_ADS),
        ] {
            f.tree.add_child(f.dl, n, NodeKind::File, 10, 10, OLD, fl);
        }
        f.tree.add_child(
            f.dl,
            "placeholder.exe",
            NodeKind::CloudPlaceholder,
            10,
            10,
            OLD,
            NodeFlags::empty(),
        );
        assert_eq!(names(&f.run()), ["zone.exe"]);
    }

    #[test]
    fn an_archive_is_extracted_only_if_a_folder_with_its_base_name_has_something_in_it() {
        let mut f = Fixture::new();
        for n in ["full.zip", "empty.zip", "other.7z", "Mixed.RAR"] {
            f.file(n, OLD);
        }
        let full = f
            .tree
            .add_child(f.dl, "full", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        f.tree
            .add_child(full, "x.txt", NodeKind::File, 1, 1, OLD, NodeFlags::empty());
        f.tree
            .add_child(f.dl, "empty", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        let mixed = f
            .tree
            .add_child(f.dl, "mixed", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        f.tree
            .add_child(mixed, "y", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        let got = f.run();
        let flags: Vec<_> = got
            .iter()
            .map(|c| {
                (
                    c.path.file_name().unwrap().to_string_lossy().into_owned(),
                    c.extracted,
                )
            })
            .collect();
        assert_eq!(
            flags,
            [
                ("Mixed.RAR".to_string(), true),
                ("empty.zip".to_string(), false),
                ("full.zip".to_string(), true),
                ("other.7z".to_string(), false),
            ]
        );
    }

    #[test]
    fn the_extracted_label_is_for_archives_only() {
        let mut f = Fixture::new();
        f.file("tool.exe", OLD);
        let d = f
            .tree
            .add_child(f.dl, "tool", NodeKind::Dir, 0, 0, OLD, NodeFlags::empty());
        f.tree
            .add_child(d, "x", NodeKind::File, 1, 1, OLD, NodeFlags::empty());
        assert!(!f.run()[0].extracted);
    }

    #[test]
    fn names_windows_would_read_as_another_are_not_offered() {
        let mut f = Fixture::new();
        f.file("nul.zip", OLD);
        f.file("fine.zip", OLD);
        assert_eq!(names(&f.run()), ["fine.zip"]);
    }

    #[test]
    fn what_is_excluded_is_not_offered() {
        let mut f = Fixture::new();
        f.file("a.zip", OLD);
        f.file("b.zip", OLD);
        let policy = Policy::with(&[], &[PathBuf::from(r"D:\Descargas\a.zip")], None);
        let mut out = Vec::new();
        scan_folder(
            &f.tree,
            f.dl,
            Path::new(r"D:\Descargas"),
            &policy,
            NOW,
            30,
            &mut out,
        );
        assert_eq!(names(&out), ["b.zip"]);
    }
}

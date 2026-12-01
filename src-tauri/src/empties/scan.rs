//! What the index says of one folder: which folders hold no file at all, which files are empty and
//! which links could be broken. Nothing is read from the disk here.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::policy::Policy;
use super::{odd_name, Kind};
use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::scanner::model::{NodeFlags, NodeId, NodeKind, ScanTree};

/// A candidate: the disk still has to say whether it is one.
#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    pub kind: Kind,
    pub modified_ts: i64,
}

/// Anything of these on a node and it is left alone.
const SKIP: NodeFlags = NodeFlags::TOMBSTONE
    .union(NodeFlags::OPTIMISTIC_HIDDEN)
    .union(NodeFlags::PENDING_TRASH)
    .union(NodeFlags::CLOUD_ONLY)
    .union(NodeFlags::RECALL_ON_OPEN)
    .union(NodeFlags::OFFLINE)
    .union(NodeFlags::PROTECTED)
    .union(NodeFlags::PROTECTED_DESCENDANT)
    .union(NodeFlags::SYSTEM);

fn norm(path: &std::path::Path) -> String {
    normalize_lexical_lower(path)
}

/// Looks in the folder `root` of `tree`, which is at `root_path`.
pub fn scan_folder(
    tree: &ScanTree,
    root: NodeId,
    root_path: PathBuf,
    policy: &Policy,
    markers: &[String],
    out: &mut Vec<Found>,
) {
    let denied: HashSet<String> = tree.access_denied.iter().map(|p| norm(p)).collect();
    let empty = empty_folders(tree, root, &root_path, policy, &denied);
    let markers: HashSet<String> = markers.iter().map(|m| m.to_lowercase()).collect();
    let mut stack = vec![(root, root_path)];
    while let Some((dir, path)) = stack.pop() {
        if dir != root && empty.get(&dir) == Some(&true) {
            out.push(Found {
                path,
                kind: Kind::Folder,
                modified_ts: tree.last_write_ts_of(dir),
            });
            continue;
        }
        for child in tree.children_iter(dir) {
            let flags = tree.flags_of(child);
            if flags.contains(NodeFlags::TOMBSTONE) {
                continue;
            }
            if odd_name(tree.node_name(child)) {
                continue;
            }
            let child_path = path.join(tree.node_name(child));
            let named = || tree.node_name(child).to_lowercase();
            match tree.kind_of(child) {
                NodeKind::Dir => {
                    let n = norm(&child_path);
                    if !flags.intersects(SKIP) && !policy.is_excluded(&n) {
                        stack.push((child, child_path));
                    }
                }
                NodeKind::Symlink | NodeKind::Junction => {
                    let n = norm(&child_path);
                    if !flags.intersects(SKIP)
                        && !policy.is_excluded(&n)
                        && !policy.is_protected(&child_path)
                    {
                        out.push(found(tree, child, child_path, Kind::Link));
                    }
                }
                NodeKind::File => {
                    let n = norm(&child_path);
                    let skip = flags
                        .intersects(SKIP | NodeFlags::HAS_ADS | NodeFlags::HARDLINK_DUP)
                        || policy.is_excluded(&n)
                        || policy.is_protected(&child_path);
                    if skip {
                        continue;
                    }
                    let name = named();
                    let size = tree.logical_size[child as usize];
                    if size == 0 {
                        let in_git = n.split('\\').any(|c| c == ".git");
                        if !markers.contains(&name) && !in_git {
                            out.push(found(tree, child, child_path, Kind::File));
                        }
                    } else if size <= 1 << 20 && name.ends_with(".lnk") {
                        out.push(found(tree, child, child_path, Kind::Shortcut));
                    }
                }
                NodeKind::CloudPlaceholder => {}
            }
        }
    }
}

fn found(tree: &ScanTree, node: NodeId, path: PathBuf, kind: Kind) -> Found {
    Found {
        path,
        kind,
        modified_ts: tree.last_write_ts_of(node),
    }
}

/// For every folder under `root`: whether nothing in it is a file. Whatever the index cannot tell
/// (a pending or hidden node, a folder it could not read, a protected or reserved one) counts as
/// something inside.
fn empty_folders(
    tree: &ScanTree,
    root: NodeId,
    root_path: &std::path::Path,
    policy: &Policy,
    denied: &HashSet<String>,
) -> HashMap<NodeId, bool> {
    let mut empty = HashMap::new();
    let mut stack = vec![(root, root_path.to_path_buf(), false)];
    while let Some((dir, path, done)) = stack.pop() {
        if !done {
            stack.push((dir, path.clone(), true));
            for child in tree.children_iter(dir) {
                if tree.kind_of(child) == NodeKind::Dir
                    && !tree.flags_of(child).contains(NodeFlags::TOMBSTONE)
                {
                    stack.push((child, path.join(tree.node_name(child)), false));
                }
            }
            continue;
        }
        let mut only_folders = !tree.flags_of(dir).intersects(SKIP);
        for child in tree.children_iter(dir) {
            let flags = tree.flags_of(child);
            if flags.contains(NodeFlags::TOMBSTONE) {
                continue;
            }
            only_folders &= tree.kind_of(child) == NodeKind::Dir
                && !odd_name(tree.node_name(child))
                && !flags.intersects(SKIP)
                && empty.get(&child) == Some(&true);
        }
        if only_folders {
            let n = norm(&path);
            only_folders = !denied.contains(&n) && !policy.blocks_folder(&path, &n);
        }
        empty.insert(dir, only_folders);
    }
    empty
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::model::FileSystemType;

    struct Fixture {
        tree: ScanTree,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                tree: ScanTree::new(PathBuf::from(r"C:\"), 1, FileSystemType::Ntfs),
            }
        }
        fn add(&mut self, parent: NodeId, name: &str, kind: NodeKind, size: u64) -> NodeId {
            self.add_flagged(parent, name, kind, size, NodeFlags::empty())
        }
        fn add_flagged(
            &mut self,
            parent: NodeId,
            name: &str,
            kind: NodeKind,
            size: u64,
            flags: NodeFlags,
        ) -> NodeId {
            self.tree
                .add_child(parent, name, kind, size, size, 0, flags)
        }
    }

    fn run(f: &Fixture, root: NodeId, root_path: &str, excluded: &[&str]) -> Vec<(String, Kind)> {
        let root_path = PathBuf::from(root_path);
        let excluded: Vec<PathBuf> = excluded.iter().map(PathBuf::from).collect();
        let policy = Policy::with(std::slice::from_ref(&root_path), &excluded, None);
        let markers: Vec<String> = super::super::DEFAULT_MARKERS
            .iter()
            .map(ToString::to_string)
            .collect();
        let mut out = Vec::new();
        scan_folder(&f.tree, root, root_path, &policy, &markers, &mut out);
        let mut out: Vec<_> = out
            .into_iter()
            .map(|f| (f.path.to_string_lossy().into_owned(), f.kind))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn docs(f: &mut Fixture) -> NodeId {
        let u = f.add(0, "Users", NodeKind::Dir, 0);
        f.add(u, "me", NodeKind::Dir, 0)
    }

    #[test]
    fn a_folder_with_only_empty_subfolders_is_empty_and_its_children_are_not_listed() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        let a = f.add(me, "a", NodeKind::Dir, 0);
        let b = f.add(a, "b", NodeKind::Dir, 0);
        f.add(b, "c", NodeKind::Dir, 0);
        let kept = f.add(me, "kept", NodeKind::Dir, 0);
        f.add(kept, "x.txt", NodeKind::File, 5);
        f.add(kept, "inner", NodeKind::Dir, 0);
        let got = run(&f, me, r"C:\Users\me", &[]);
        assert_eq!(
            got,
            vec![
                (r"C:\Users\me\a".to_string(), Kind::Folder),
                (r"C:\Users\me\kept\inner".to_string(), Kind::Folder)
            ]
        );
    }

    #[test]
    fn names_windows_reads_as_another_are_not_offered_nor_make_a_folder_empty() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        let a = f.add(me, "a", NodeKind::Dir, 0);
        f.add(a, "trailing.", NodeKind::Dir, 0);
        f.add(me, "NUL", NodeKind::Dir, 0);
        f.add(me, "zero ", NodeKind::File, 0);
        f.add(me, "ok", NodeKind::Dir, 0);
        let got = run(&f, me, r"C:\Users\me", &[]);
        assert_eq!(got, vec![(r"C:\Users\me\ok".to_string(), Kind::Folder)]);
    }

    #[test]
    fn the_root_itself_is_never_offered() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        assert!(run(&f, me, r"C:\Users\me", &[]).is_empty());
    }

    #[test]
    fn markers_are_not_empty_files_but_other_empty_files_are() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        let proj = f.add(me, "proj", NodeKind::Dir, 0);
        for name in [".gitkeep", ".KEEP", "__init__.py", ".nomedia"] {
            f.add(proj, name, NodeKind::File, 0);
        }
        f.add(proj, "empty.txt", NodeKind::File, 0);
        f.add(proj, "full.txt", NodeKind::File, 3);
        let git = f.add(proj, ".git", NodeKind::Dir, 0);
        f.add(git, "HEAD-empty", NodeKind::File, 0);
        let got = run(&f, me, r"C:\Users\me", &[]);
        assert_eq!(
            got,
            vec![(r"C:\Users\me\proj\empty.txt".to_string(), Kind::File)]
        );
    }

    #[test]
    fn a_folder_with_a_marker_or_any_file_is_not_empty() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        let proj = f.add(me, "proj", NodeKind::Dir, 0);
        f.add(proj, ".gitkeep", NodeKind::File, 0);
        assert!(run(&f, me, r"C:\Users\me", &[]).is_empty());
    }

    #[test]
    fn excluded_places_and_roots_inside_never_appear() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        let app = f.add(me, "AppData", NodeKind::Dir, 0);
        f.add(app, "empty", NodeKind::Dir, 0);
        f.add(app, "zero.bin", NodeKind::File, 0);
        let outer = f.add(me, "outer", NodeKind::Dir, 0);
        f.add(outer, "proj", NodeKind::Dir, 0);
        let policy_excluded = [r"C:\Users\me\AppData"];
        assert!(run(&f, me, r"C:\Users\me", &policy_excluded)
            .iter()
            .all(|(p, _)| !p.contains("AppData")));
        // A root inside an otherwise empty folder keeps it from being offered.
        let root = PathBuf::from(r"C:\Users\me");
        let inner = PathBuf::from(r"C:\Users\me\outer\proj");
        let policy = Policy::with(&[root.clone(), inner], &[], None);
        let mut out = Vec::new();
        scan_folder(&f.tree, me, root, &policy, &[], &mut out);
        assert!(out
            .iter()
            .all(|f| !f.path.starts_with(r"C:\Users\me\outer")));
    }

    #[test]
    fn what_the_index_cannot_vouch_for_is_never_empty() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        for (name, flag) in [
            ("hidden", NodeFlags::OPTIMISTIC_HIDDEN),
            ("pending", NodeFlags::PENDING_TRASH),
            ("protected", NodeFlags::PROTECTED),
            ("system", NodeFlags::SYSTEM),
        ] {
            f.add_flagged(me, name, NodeKind::Dir, 0, flag);
        }
        let parent = f.add(me, "parent", NodeKind::Dir, 0);
        f.add_flagged(parent, "gone", NodeKind::Dir, 0, NodeFlags::TOMBSTONE);
        f.add(parent, "link", NodeKind::Symlink, 0);
        let denied = f.add(me, "denied", NodeKind::Dir, 0);
        f.tree
            .access_denied
            .push(PathBuf::from(r"C:\Users\me\denied"));
        let _ = denied;
        let got = run(&f, me, r"C:\Users\me", &[]);
        assert_eq!(
            got,
            vec![(r"C:\Users\me\parent\link".to_string(), Kind::Link)]
        );
    }

    #[test]
    fn protected_folders_and_the_ones_that_contain_them_are_not_offered() {
        use crate::protection::{
            ProtectedEntry, ProtectionEngine, ProtectionOrigin, ProtectionType,
        };
        let mut f = Fixture::new();
        let me = docs(&mut f);
        f.add(me, "secret", NodeKind::Dir, 0);
        f.add(me, "free", NodeKind::Dir, 0);
        let outer = f.add(me, "outer", NodeKind::Dir, 0);
        f.add(outer, "keep", NodeKind::Dir, 0);
        let none = std::env::temp_dir().join("scancleaner-none.json");
        let mut engine = ProtectionEngine::load_with_user_file(&none);
        for (id, dir) in [
            ("a", r"C:\Users\me\secret"),
            ("b", r"C:\Users\me\outer\keep"),
        ] {
            engine.user_entries.push(ProtectedEntry {
                id: id.to_string(),
                patron: dir.to_string(),
                tipo: ProtectionType::CarpetaRecursiva,
                origen: ProtectionOrigin::Usuario,
                motivo: "test".to_string(),
                todas_las_unidades: false,
            });
        }
        let root = PathBuf::from(r"C:\Users\me");
        let policy = Policy::with(std::slice::from_ref(&root), &[], Some(engine));
        let mut out = Vec::new();
        scan_folder(&f.tree, me, root, &policy, &[], &mut out);
        let got: Vec<String> = out
            .iter()
            .map(|f| f.path.to_string_lossy().into_owned())
            .collect();
        assert_eq!(got, vec![r"C:\Users\me\free".to_string()]);
    }

    #[test]
    fn cloud_and_special_files_are_not_empty_files() {
        let mut f = Fixture::new();
        let me = docs(&mut f);
        for flag in [
            NodeFlags::CLOUD_ONLY,
            NodeFlags::HAS_ADS,
            NodeFlags::HARDLINK_DUP,
            NodeFlags::RECALL_ON_OPEN,
        ] {
            f.add_flagged(me, &format!("f{}", flag.bits()), NodeKind::File, 0, flag);
        }
        f.add(me, "placeholder", NodeKind::CloudPlaceholder, 0);
        f.add(me, "s.LNK", NodeKind::File, 400);
        let got = run(&f, me, r"C:\Users\me", &[]);
        assert_eq!(
            got,
            vec![(r"C:\Users\me\s.LNK".to_string(), Kind::Shortcut)]
        );
    }
}

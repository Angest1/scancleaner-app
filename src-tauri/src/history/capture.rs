//! The snapshot of a tree: only folders over the threshold, down to the depth, no files.

use super::{HistorySettings, Kind, Snapshot};
use crate::scanner::model::{NodeFlags, NodeKind, ScanTree, TypeCategory, NONE_NODE};

pub fn capture(
    tree: &ScanTree,
    cfg: &HistorySettings,
    disk: Option<(u64, u64)>,
    kind: Kind,
    taken_at: i64,
) -> Snapshot {
    let threshold = cfg.threshold_bytes();
    let max_depth = cfg.depth();
    let mut folders: Vec<(String, u64)> = Vec::new();
    if !tree.is_empty() {
        // A folder is never smaller than what it holds: a small one closes its whole branch.
        let mut stack: Vec<(u32, u32, String)> = vec![(0, 0, String::new())];
        while let Some((nid, depth, rel)) = stack.pop() {
            if depth >= max_depth {
                continue;
            }
            let mut child = tree.first_child_of(nid);
            while child != NONE_NODE {
                let idx = child as usize;
                let next = tree.next_sibling_of(child);
                let skip = tree
                    .flags_of(child)
                    .intersects(NodeFlags::TOMBSTONE | NodeFlags::OPTIMISTIC_HIDDEN);
                if !skip
                    && tree.kind_of(child) == NodeKind::Dir
                    && tree.allocated_size[idx] >= threshold
                {
                    let path = if rel.is_empty() {
                        tree.node_name(child).to_string()
                    } else {
                        format!("{rel}\\{}", tree.node_name(child))
                    };
                    folders.push((path.clone(), tree.allocated_size[idx]));
                    stack.push((child, depth + 1, path));
                }
                child = next;
            }
        }
    }
    folders.sort_by_key(|(p, _)| p.to_lowercase());
    let categories = TypeCategory::ALL
        .iter()
        .map(|c| (*c as u8, tree.derived.type_alloc[*c as usize]))
        .filter(|(_, b)| *b > 0)
        .collect();
    Snapshot {
        kind,
        taken_at,
        total_bytes: disk.map_or(0, |d| d.0),
        free_bytes: disk.map_or(0, |d| d.1),
        indexed_bytes: tree.stats.total_allocated_bytes,
        categories,
        folders,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scanner::model::FileSystemType;
    use std::path::PathBuf;

    const MB: u64 = 1024 * 1024;

    fn add(t: &mut ScanTree, parent: u32, name: &str, kind: NodeKind, size: u64) -> u32 {
        t.add_child(parent, name, kind, size, size, 0, NodeFlags::empty())
    }

    /// root / a (300 MB) / b (200 MB) / c (150 MB) / d (150 MB) and root / small (10 MB).
    pub(crate) fn sample_tree() -> ScanTree {
        let mut t = ScanTree::new(PathBuf::from("C:\\"), 1, FileSystemType::Ntfs);
        let a = add(&mut t, 0, "a", NodeKind::Dir, 0);
        let b = add(&mut t, a, "b", NodeKind::Dir, 0);
        let c = add(&mut t, b, "c", NodeKind::Dir, 0);
        let d = add(&mut t, c, "d", NodeKind::Dir, 0);
        let s = add(&mut t, 0, "small", NodeKind::Dir, 0);
        add(&mut t, d, "f.bin", NodeKind::File, 150 * MB);
        add(&mut t, b, "g.bin", NodeKind::File, 50 * MB);
        add(&mut t, a, "h.bin", NodeKind::File, 100 * MB);
        add(&mut t, s, "x.bin", NodeKind::File, 10 * MB);
        t.aggregate_bottom_up();
        t
    }

    fn cfg(threshold_mb: u32, max_depth: u8) -> HistorySettings {
        HistorySettings {
            threshold_mb,
            max_depth,
            ..Default::default()
        }
    }

    fn paths(s: &Snapshot) -> Vec<&str> {
        s.folders.iter().map(|(p, _)| p.as_str()).collect()
    }

    #[test]
    fn respects_the_threshold() {
        let snap = capture(&sample_tree(), &cfg(100, 6), None, Kind::Daily, 0);
        assert_eq!(paths(&snap), ["a", r"a\b", r"a\b\c", r"a\b\c\d"]);
        let snap = capture(&sample_tree(), &cfg(180, 6), None, Kind::Daily, 0);
        assert_eq!(paths(&snap), ["a", r"a\b"]);
        let snap = capture(&sample_tree(), &cfg(1, 6), None, Kind::Daily, 0);
        assert!(paths(&snap).contains(&"small"));
    }

    #[test]
    fn respects_the_depth() {
        let snap = capture(&sample_tree(), &cfg(100, 2), None, Kind::Daily, 0);
        assert_eq!(paths(&snap), ["a", r"a\b"]);
        assert_eq!(snap.folders[0].1, 300 * MB);
    }

    #[test]
    fn keeps_no_files() {
        let snap = capture(&sample_tree(), &cfg(1, 12), None, Kind::Daily, 0);
        assert!(snap.folders.iter().all(|(p, _)| !p.ends_with(".bin")));
    }
}

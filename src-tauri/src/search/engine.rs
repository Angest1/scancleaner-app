//! Runs a compiled query over the trees in memory: a linear pass over the columns of each tree,
//! in parallel chunks, with the cheap checks first and the path (the dear one) last.

use rayon::prelude::*;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use super::matcher::{cmp_names_ci, folder_name_key, name_key};
use super::pathmask::PathMasks;
use super::query::{CompiledQuery, KindFilter, SearchQuery, SortKey, SortSpec};
use crate::scanner::model::{NodeFlags, NodeId, NodeKind, ScanTree, NONE_NODE};

/// Nodes each task looks at before it checks whether the search was cancelled.
const CHUNK: usize = 16_384;
/// Rows kept for the list. The counts and the total size cover every match.
pub const MAX_ROWS: usize = 50_000;
/// A path is never longer than this when it is rebuilt.
const MAX_DEPTH: usize = 512;

/// A node of one of the trees searched (`volume` is the position of its tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub volume: u16,
    pub node: NodeId,
}

/// What a node is, besides the number it has today: its name, the names of all its ancestors up
/// to the root and its file reference when the tree has one. The tree reuses the numbers of the
/// items it drops, parents included, so a number (or a number and the parent's number) alone can
/// later name another file. A row of a search remembers this and is shown as gone when it no
/// longer holds. Only asked for the rows a search keeps, not for every match.
pub fn node_identity(tree: &ScanTree, node: NodeId) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let frn = tree.file_ref.get(node as usize).copied().unwrap_or(0);
    for b in frn.to_le_bytes() {
        eat(b);
    }
    let mut cur = node;
    let mut guard = 0usize;
    while cur != 0 && cur != NONE_NODE && (cur as usize) < tree.len() && guard < 256 {
        for b in tree.node_name(cur).bytes() {
            eat(b);
        }
        // Names cannot hold a NUL, so "a/bc" and "ab/c" do not collide.
        eat(0);
        cur = tree.parent[cur as usize];
        guard += 1;
    }
    h
}

#[derive(Debug, Default)]
pub struct Outcome {
    /// Sorted, at most `MAX_ROWS`.
    pub rows: Vec<Hit>,
    pub total_matches: u64,
    pub file_matches: u64,
    pub folder_matches: u64,
    /// Size on disk of the matches. A match inside another match counts once.
    pub total_bytes: u64,
    /// There are more matches than rows.
    pub truncated: bool,
}

/// The search was replaced by a newer one.
#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

#[inline]
fn is_folder(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Dir | NodeKind::Junction)
}

/// Runs the query over every tree and sorts what matches. `trees` and the `volume` of each `Hit`
/// share positions.
pub fn run(
    trees: &[&ScanTree],
    query: &SearchQuery,
    compiled: &CompiledQuery,
    cancel: &AtomicBool,
) -> Result<Outcome, Cancelled> {
    let mut per_tree: Vec<Vec<NodeId>> = Vec::with_capacity(trees.len());
    for tree in trees {
        per_tree.push(scan_tree(tree, compiled, cancel)?);
    }

    let mut outcome = Outcome::default();
    for (tree, hits) in trees.iter().zip(&per_tree) {
        let t = totals(tree, hits, cancel)?;
        outcome.total_matches += hits.len() as u64;
        outcome.file_matches += t.files;
        outcome.folder_matches += t.folders;
        outcome.total_bytes = outcome.total_bytes.saturating_add(t.bytes);
    }

    let mut rows: Vec<Hit> = per_tree
        .iter()
        .enumerate()
        .flat_map(|(v, hits)| {
            hits.iter().map(move |&node| Hit {
                volume: v as u16,
                node,
            })
        })
        .collect();
    if cancel.load(AtomicOrdering::Relaxed) {
        return Err(Cancelled);
    }
    outcome.truncated = rows.len() > MAX_ROWS;
    sort_rows(trees, &mut rows, query.sort, cancel)?;
    rows.truncate(MAX_ROWS);
    outcome.rows = rows;
    Ok(outcome)
}

fn scan_tree(
    tree: &ScanTree,
    q: &CompiledQuery,
    cancel: &AtomicBool,
) -> Result<Vec<NodeId>, Cancelled> {
    let len = tree.len();
    let wants_path = !q.path_include.is_empty() || !q.path_exclude.is_empty();
    let masks = if wants_path {
        PathMasks::build(tree, &q.path_include, &q.path_exclude, cancel)?
    } else {
        None
    };
    let ranges: Vec<(usize, usize)> = (1..len)
        .step_by(CHUNK)
        .map(|start| (start, (start + CHUNK).min(len)))
        .collect();
    let parts: Vec<Option<Vec<NodeId>>> = ranges
        .par_iter()
        .map(|&(start, end)| {
            if cancel.load(AtomicOrdering::Relaxed) {
                None
            } else {
                Some(scan_chunk(tree, q, masks.as_ref(), start, end))
            }
        })
        .collect();
    let mut hits = Vec::new();
    for part in parts {
        hits.extend(part.ok_or(Cancelled)?);
    }
    Ok(hits)
}

/// Nodes that are not there any more or are about to go never show up.
const HIDDEN: u16 = NodeFlags::TOMBSTONE.bits()
    | NodeFlags::OPTIMISTIC_HIDDEN.bits()
    | NodeFlags::PENDING_TRASH.bits();

fn scan_chunk(
    tree: &ScanTree,
    q: &CompiledQuery,
    masks: Option<&PathMasks>,
    start: usize,
    end: usize,
) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut path = PathBuilder::default();
    let mut scratch = Vec::new();
    let matcher = q.name.clone();
    let wants_path = !q.path_include.is_empty() || !q.path_exclude.is_empty();
    for idx in start..end {
        let flags = tree.flags[idx];
        if flags & HIDDEN != 0 {
            continue;
        }
        let kind = NodeKind::from_u8(tree.kind[idx]);
        let folder = is_folder(kind);
        match q.kind {
            KindFilter::Any => {}
            KindFilter::File if folder => continue,
            KindFilter::Folder if !folder => continue,
            _ => {}
        }
        let size = tree.allocated_size[idx];
        if size < q.min_bytes || size > q.max_bytes {
            continue;
        }
        if let Some((low, high)) = q.modified {
            let ts = i64::from(tree.last_write_ts[idx]);
            // 0 means the date is not known: it is neither old nor recent.
            if ts == 0 || ts < low || ts > high {
                continue;
            }
        }
        if q.categories != 0 && (folder || q.categories & (1 << tree.type_cat[idx]) == 0) {
            continue;
        }
        if let Some(wanted) = q.cloud {
            let cloud =
                flags & NodeFlags::CLOUD_ONLY.bits() != 0 || kind == NodeKind::CloudPlaceholder;
            if cloud != wanted {
                continue;
            }
        }
        if let Some(wanted) = q.compressed {
            if (flags & NodeFlags::COMPRESSED.bits() != 0) != wanted {
                continue;
            }
        }
        if let Some(wanted) = q.hidden {
            if (flags & NodeFlags::HIDDEN.bits() != 0) != wanted {
                continue;
            }
        }
        if let Some(wanted) = q.system {
            if (flags & NodeFlags::SYSTEM.bits() != 0) != wanted {
                continue;
            }
        }
        let name = tree.node_name(idx as NodeId);
        if let Some(matcher) = &matcher {
            if !matcher.is_match(name) {
                continue;
            }
        }
        if !q.extensions.is_empty() {
            let ext = name.rsplit_once('.').map(|(_, e)| e);
            if folder
                || !ext.is_some_and(|e| q.extensions.iter().any(|w| e.eq_ignore_ascii_case(w)))
            {
                continue;
            }
        }
        if wants_path {
            let quick = masks.and_then(|m| m.allows(tree, idx as NodeId, &mut scratch));
            let allowed = quick.unwrap_or_else(|| {
                let full = path.build(tree, idx as NodeId);
                (q.path_include.is_empty() || q.path_include.iter().any(|n| n.is_in(full)))
                    && !q.path_exclude.iter().any(|n| n.is_in(full))
            });
            if !allowed {
                continue;
            }
        }
        out.push(idx as NodeId);
    }
    out
}

/// Rebuilds full paths into one buffer that is reused. Siblings are usually visited one after the
/// other, so the path of the parent is kept and only the name is swapped.
#[derive(Default)]
struct PathBuilder {
    text: String,
    chain: Vec<NodeId>,
    /// Parent whose path is at the start of `text`, up to `parent_len` bytes.
    parent: Option<NodeId>,
    parent_len: usize,
}

impl PathBuilder {
    fn build(&mut self, tree: &ScanTree, node: NodeId) -> &str {
        let parent = tree.parent[node as usize];
        if node == 0 || parent == NONE_NODE {
            self.parent = None;
            self.text.clear();
            self.text
                .push_str(tree.root_path.to_string_lossy().trim_end_matches('\\'));
            self.text.push('\\');
            return &self.text;
        }
        if self.parent == Some(parent) {
            self.text.truncate(self.parent_len);
        } else {
            self.rebuild_parent(tree, parent);
        }
        self.text.push('\\');
        self.text.push_str(tree.node_name(node));
        &self.text
    }

    fn rebuild_parent(&mut self, tree: &ScanTree, parent: NodeId) {
        self.chain.clear();
        let mut cur = parent;
        while cur != NONE_NODE && cur != 0 && self.chain.len() < MAX_DEPTH {
            self.chain.push(cur);
            cur = tree.parent[cur as usize];
        }
        self.text.clear();
        self.text
            .push_str(tree.root_path.to_string_lossy().trim_end_matches('\\'));
        for &n in self.chain.iter().rev() {
            self.text.push('\\');
            self.text.push_str(tree.node_name(n));
        }
        self.parent = Some(parent);
        self.parent_len = self.text.len();
    }
}

struct Totals {
    files: u64,
    folders: u64,
    bytes: u64,
}

/// Counts the matches of one tree and adds up their size without counting twice what sits inside
/// a folder that matched too.
fn totals(tree: &ScanTree, hits: &[NodeId], cancel: &AtomicBool) -> Result<Totals, Cancelled> {
    let folders = hits
        .iter()
        .filter(|&&n| is_folder(NodeKind::from_u8(tree.kind[n as usize])))
        .count() as u64;
    let files = hits.len() as u64 - folders;
    let bytes = if folders == 0 {
        hits.iter().fold(0u64, |s, &n| {
            s.saturating_add(tree.allocated_size[n as usize])
        })
    } else {
        let mut matched = vec![false; tree.len()];
        for &n in hits {
            matched[n as usize] = true;
        }
        // In chunks, so a search that was replaced stops between them.
        let parts: Vec<Option<u64>> = hits
            .par_chunks(CHUNK)
            .map(|chunk| {
                if cancel.load(AtomicOrdering::Relaxed) {
                    return None;
                }
                Some(
                    chunk
                        .iter()
                        .filter(|&&n| !has_matched_ancestor(tree, &matched, n))
                        .fold(0u64, |s, &n| {
                            s.saturating_add(tree.allocated_size[n as usize])
                        }),
                )
            })
            .collect();
        let mut bytes = 0u64;
        for part in parts {
            bytes = bytes.saturating_add(part.ok_or(Cancelled)?);
        }
        bytes
    };
    Ok(Totals {
        files,
        folders,
        bytes,
    })
}

fn has_matched_ancestor(tree: &ScanTree, matched: &[bool], node: NodeId) -> bool {
    let mut cur = tree.parent[node as usize];
    let mut steps = 0;
    while cur != NONE_NODE && steps < MAX_DEPTH {
        if matched[cur as usize] {
            return true;
        }
        cur = tree.parent[cur as usize];
        steps += 1;
    }
    false
}

fn tie(a: &Hit, b: &Hit) -> Ordering {
    (a.volume, a.node).cmp(&(b.volume, b.node))
}

/// Puts the first `MAX_ROWS` rows in order. Past that many matches the rest are not ordered:
/// they are only separated from the rows that stay.
fn sort_rows(
    trees: &[&ScanTree],
    rows: &mut Vec<Hit>,
    sort: SortSpec,
    cancel: &AtomicBool,
) -> Result<(), Cancelled> {
    let desc = sort.descending;
    let flip = move |o: Ordering| if desc { o.reverse() } else { o };
    match sort.key {
        SortKey::Size | SortKey::Modified => {
            let key = |h: &Hit| -> u64 {
                let t = trees[h.volume as usize];
                if sort.key == SortKey::Size {
                    t.allocated_size[h.node as usize]
                } else {
                    u64::from(t.last_write_ts[h.node as usize])
                }
            };
            let mut keyed: Vec<(u64, Hit)> = rows.par_iter().map(|h| (key(h), *h)).collect();
            let cmp = |a: &(u64, Hit), b: &(u64, Hit)| flip(a.0.cmp(&b.0)).then(tie(&a.1, &b.1));
            check(cancel)?;
            order(&mut keyed, cmp);
            *rows = keyed.into_iter().map(|(_, h)| h).collect();
        }
        SortKey::Name => {
            let name = |h: &Hit| trees[h.volume as usize].node_name(h.node);
            // The first bytes of the name settle most pairs without going to the name pool.
            let mut keyed: Vec<(u128, Hit)> =
                rows.par_iter().map(|h| (name_key(name(h)), *h)).collect();
            let cmp = |a: &(u128, Hit), b: &(u128, Hit)| {
                let by_name =
                    a.0.cmp(&b.0)
                        .then_with(|| cmp_names_ci(name(&a.1), name(&b.1)));
                flip(by_name).then(tie(&a.1, &b.1))
            };
            check(cancel)?;
            order(&mut keyed, cmp);
            *rows = keyed.into_iter().map(|(_, h)| h).collect();
        }
        SortKey::Path => {
            // By folder, then by name: the folders are ordered once by their path and every row
            // only carries the position of its folder, so no path is built per row.
            let ranks = folder_ranks(trees, rows, cancel)?;
            let name = |h: &Hit| trees[h.volume as usize].node_name(h.node);
            let mut keyed: Vec<(u128, Hit)> = rows
                .par_iter()
                .map(|h| {
                    let parent = trees[h.volume as usize].parent[h.node as usize];
                    let rank = ranks[h.volume as usize]
                        .get(parent as usize)
                        .copied()
                        .unwrap_or(0);
                    (folder_name_key(rank, name(h)), *h)
                })
                .collect();
            let cmp = |a: &(u128, Hit), b: &(u128, Hit)| {
                // Same folder and same start of the name: the whole name decides.
                let by_path =
                    a.0.cmp(&b.0)
                        .then_with(|| cmp_names_ci(name(&a.1), name(&b.1)));
                flip(by_path).then(tie(&a.1, &b.1))
            };
            check(cancel)?;
            order(&mut keyed, cmp);
            *rows = keyed.into_iter().map(|(_, h)| h).collect();
        }
    }
    Ok(())
}

fn check(cancel: &AtomicBool) -> Result<(), Cancelled> {
    if cancel.load(AtomicOrdering::Relaxed) {
        Err(Cancelled)
    } else {
        Ok(())
    }
}

/// For each tree, the position of every folder that holds a row once the folders are put in the
/// order of their paths (ignoring case). Folders that hold no row stay at 0.
fn folder_ranks(
    trees: &[&ScanTree],
    rows: &[Hit],
    cancel: &AtomicBool,
) -> Result<Vec<Vec<u32>>, Cancelled> {
    // Which folders hold a row: marked in parallel, then read in order.
    let marks: Vec<Vec<AtomicBool>> = trees
        .iter()
        .map(|t| (0..t.len()).map(|_| AtomicBool::new(false)).collect())
        .collect();
    rows.par_iter().for_each(|h| {
        let parent = trees[h.volume as usize].parent[h.node as usize];
        if let Some(mark) = marks[h.volume as usize].get(parent as usize) {
            mark.store(true, AtomicOrdering::Relaxed);
        }
    });
    let folders: Vec<(u16, NodeId)> = marks
        .iter()
        .enumerate()
        .flat_map(|(volume, tree_marks)| {
            tree_marks
                .iter()
                .enumerate()
                .filter(|(_, m)| m.load(AtomicOrdering::Relaxed))
                .map(move |(folder, _)| (volume as u16, folder as NodeId))
        })
        .collect();
    check(cancel)?;
    // Each task writes the lowercase paths of its folders one after the other in a single buffer:
    // no string per folder, and the sort below reads from a few contiguous blocks.
    let blocks: Vec<PathBlock> = folders
        .par_chunks(PATH_BLOCK)
        .map(|chunk| {
            check(cancel)?;
            let mut builder = PathBuilder::default();
            let mut block = PathBlock::default();
            for &(volume, folder) in chunk {
                let path = builder.build(trees[volume as usize], folder);
                block.push(path, volume, folder);
            }
            Ok(block)
        })
        .collect::<Result<_, Cancelled>>()?;
    check(cancel)?;
    let mut order: Vec<(u32, u32)> = blocks
        .iter()
        .enumerate()
        .flat_map(|(b, block)| (0..block.entries.len() as u32).map(move |i| (b as u32, i)))
        .collect();
    let text = |&(b, i): &(u32, u32)| blocks[b as usize].path(i as usize);
    order.par_sort_unstable_by(|x, y| text(x).cmp(text(y)).then(x.cmp(y)));
    let mut ranks: Vec<Vec<u32>> = trees.iter().map(|t| vec![0; t.len()]).collect();
    for (rank, &(b, i)) in order.iter().enumerate() {
        let (_, _, volume, folder) = blocks[b as usize].entries[i as usize];
        ranks[volume as usize][folder as usize] = rank as u32;
    }
    Ok(ranks)
}

/// Folders whose paths one task writes into one buffer.
const PATH_BLOCK: usize = 4_096;

/// Lowercase paths of some folders, one after the other.
#[derive(Default)]
struct PathBlock {
    bytes: Vec<u8>,
    /// `(start, end, volume, folder)` of each path in `bytes`.
    entries: Vec<(u32, u32, u16, NodeId)>,
}

impl PathBlock {
    fn push(&mut self, path: &str, volume: u16, folder: NodeId) {
        let start = self.bytes.len() as u32;
        self.bytes
            .extend(path.bytes().map(|b| b.to_ascii_lowercase()));
        self.entries
            .push((start, self.bytes.len() as u32, volume, folder));
    }

    fn path(&self, i: usize) -> &[u8] {
        let (start, end, _, _) = self.entries[i];
        &self.bytes[start as usize..end as usize]
    }
}

/// Rows of the sample that tell where the first `MAX_ROWS` end.
const SAMPLE: usize = 8_192;

/// Keeps the `MAX_ROWS` first by `cmp` and sorts them.
///
/// With many more items than that, a sample says where the cut will be and one parallel pass drops
/// what is clearly beyond it, so the single-threaded selection works on a fraction. The pass is
/// only trusted when it kept at least `MAX_ROWS` items: then the first `MAX_ROWS` are among them.
fn order<T: Send + Sync + Copy>(items: &mut Vec<T>, cmp: impl Fn(&T, &T) -> Ordering + Sync) {
    if items.len() > MAX_ROWS * 4 {
        let step = items.len() / SAMPLE;
        let mut sample: Vec<T> = items.iter().step_by(step).copied().collect();
        sample.sort_unstable_by(&cmp);
        // A cut that leaves room for a sample that does not look like the rest.
        let cut = sample[(sample.len() * MAX_ROWS * 3 / 2 / items.len()).min(sample.len() - 1)];
        let kept: Vec<T> = items
            .par_iter()
            .filter(|x| cmp(x, &cut) != Ordering::Greater)
            .copied()
            .collect();
        if kept.len() >= MAX_ROWS {
            *items = kept;
        }
    }
    if items.len() > MAX_ROWS {
        items.select_nth_unstable_by(MAX_ROWS - 1, &cmp);
        items.truncate(MAX_ROWS);
    }
    items.par_sort_unstable_by(cmp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::model::FileSystemType;
    use crate::search::matcher::Needle;

    /// More nodes than one chunk, with folders that match and folders that hold matches.
    fn tree() -> ScanTree {
        let mut tree = ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs);
        for d in 0..40 {
            let dir = tree.add_child(
                0,
                &format!("dir{d}"),
                NodeKind::Dir,
                0,
                0,
                0,
                NodeFlags::empty(),
            );
            for f in 0..600 {
                tree.add_child(
                    dir,
                    &format!("f{f}.txt"),
                    NodeKind::File,
                    1,
                    1,
                    1,
                    NodeFlags::empty(),
                );
            }
        }
        tree.aggregate_bottom_up();
        tree
    }

    fn every_node(tree: &ScanTree) -> Vec<NodeId> {
        (1..tree.len() as NodeId).collect()
    }

    /// A search that was replaced stops in each of the steps after the scan too, not only in it.
    #[test]
    fn every_step_after_the_scan_stops_when_the_search_was_replaced() {
        let tree = tree();
        assert!(tree.len() > CHUNK);
        let hits = every_node(&tree);
        let raised = AtomicBool::new(true);
        let calm = AtomicBool::new(false);

        // The sum of sizes only walks the ancestors when folders matched too.
        assert!(totals(&tree, &hits, &calm).is_ok());
        assert_eq!(totals(&tree, &hits, &raised).err(), Some(Cancelled));

        let rows: Vec<Hit> = hits.iter().map(|&node| Hit { volume: 0, node }).collect();
        for key in [
            SortKey::Name,
            SortKey::Size,
            SortKey::Modified,
            SortKey::Path,
        ] {
            let sort = SortSpec {
                key,
                descending: false,
            };
            let mut again = rows.clone();
            assert_eq!(
                sort_rows(&[&tree], &mut again, sort, &raised),
                Err(Cancelled),
                "{key:?}"
            );
            let mut again = rows.clone();
            assert_eq!(
                sort_rows(&[&tree], &mut again, sort, &calm),
                Ok(()),
                "{key:?}"
            );
        }
    }

    /// The first rows come out the same as sorting everything, whatever order the rows came in:
    /// the sample that saves work is only a guess and must never change the answer.
    #[test]
    fn keeping_the_first_rows_gives_what_a_full_sort_gives() {
        let n = MAX_ROWS * 6;
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let shuffled: Vec<(u64, u32)> = (0..n as u32).map(|i| (next() % 1_000_000, i)).collect();
        let ascending: Vec<(u64, u32)> = (0..n as u32).map(|i| (u64::from(i), i)).collect();
        let descending: Vec<(u64, u32)> = (0..n as u32).rev().map(|i| (u64::from(i), i)).collect();
        // Mostly one value, so the cut falls in the middle of a run of ties.
        let ties: Vec<(u64, u32)> = (0..n as u32).map(|i| (u64::from(i % 3), i)).collect();
        // The small ones are all at the end, where a sample that skips them would miss them.
        let tail: Vec<(u64, u32)> = (0..n as u32)
            .map(|i| {
                (
                    if i as usize >= n - 1_000 {
                        0
                    } else {
                        5 + u64::from(i)
                    },
                    i,
                )
            })
            .collect();
        for (name, items) in [
            ("shuffled", shuffled),
            ("ascending", ascending),
            ("descending", descending),
            ("ties", ties),
            ("tail", tail),
        ] {
            let mut expected = items.clone();
            expected.sort_unstable();
            expected.truncate(MAX_ROWS);
            let mut got = items;
            order(&mut got, |a, b| a.cmp(b));
            assert_eq!(got, expected, "{name}");
        }
    }

    #[test]
    fn building_the_path_masks_stops_when_the_search_was_replaced() {
        let tree = tree();
        let include = [Needle::new("dir1")];
        assert!(PathMasks::build(&tree, &include, &[], &AtomicBool::new(false)).is_ok());
        let cancelled = PathMasks::build(&tree, &include, &[], &AtomicBool::new(true));
        assert!(matches!(cancelled, Err(Cancelled)));
    }
}

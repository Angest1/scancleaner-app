//! The path filter without rebuilding the path of every node.
//!
//! A path is its parent's path plus a separator and a name, so whether it holds a fragment can
//! be told from two things the parent already knows: which fragments its own path holds, and
//! the last bytes of it (a fragment can start in the parent's path and end in the name). Both
//! are worked out once per folder; a file then needs one short comparison.
//!
//! Only for fragments that are ASCII, where comparing bytes ignoring case is exact. Anything else
//! (or a tree whose parents do not make sense) answers `None` and the caller builds the path.

use std::sync::atomic::{AtomicBool, Ordering};

use super::engine::Cancelled;
use super::matcher::Needle;
use crate::scanner::model::{NodeKind, ScanTree, NONE_NODE};

const NO_SLOT: u32 = u32::MAX;
/// Depth past which a tree is not trusted.
const MAX_DEPTH: usize = 512;
/// Folders worked out between two looks at the cancel flag.
const CANCEL_EVERY: usize = 16_384;

pub struct PathMasks {
    needles: Vec<Vec<u8>>,
    /// Bit `i` of a mask is fragment `i`: first the ones the path has to hold, then the ones it
    /// must not.
    include: u64,
    exclude: u64,
    /// Bytes of a path that are kept: one less than the longest fragment.
    keep: usize,
    /// Position of each folder in `masks` and `tails`.
    slot: Vec<u32>,
    masks: Vec<u64>,
    /// Where the tail of each folder is in `tail_bytes`.
    tails: Vec<(u32, u32)>,
    tail_bytes: Vec<u8>,
}

/// Buffers reused while the folders are worked out.
#[derive(Default)]
struct Work {
    pending: Vec<u32>,
    text: Vec<u8>,
}

fn is_folder(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Dir | NodeKind::Junction)
}

impl PathMasks {
    /// `Ok(None)` when this way cannot give the exact answer. Building walks every folder of the
    /// tree, so it looks at `cancel` now and then.
    pub fn build(
        tree: &ScanTree,
        include: &[Needle],
        exclude: &[Needle],
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, Cancelled> {
        let all: Vec<&Needle> = include.iter().chain(exclude).collect();
        if all.len() > 64
            || all
                .iter()
                .any(|n| !n.is_ascii() || n.lower_bytes().is_empty())
        {
            return Ok(None);
        }
        let needles: Vec<Vec<u8>> = all.iter().map(|n| n.lower_bytes().to_vec()).collect();
        let bits = |from: usize, count: usize| (from..from + count).fold(0u64, |m, i| m | 1 << i);
        let mut me = Self {
            keep: needles.iter().map(Vec::len).max().unwrap_or(1) - 1,
            needles,
            include: bits(0, include.len()),
            exclude: bits(include.len(), exclude.len()),
            slot: vec![NO_SLOT; tree.len()],
            masks: Vec::new(),
            tails: Vec::new(),
            tail_bytes: Vec::new(),
        };
        me.add_root(tree);
        let mut work = Work::default();
        for node in 1..tree.len() {
            if node % CANCEL_EVERY == 0 && cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
            let unresolved =
                is_folder(NodeKind::from_u8(tree.kind[node])) && me.slot[node] == NO_SLOT;
            if unresolved && me.resolve(tree, node as u32, &mut work).is_none() {
                return Ok(None);
            }
        }
        Ok(Some(me))
    }

    fn mask_of(&self, text: &[u8]) -> u64 {
        self.needles
            .iter()
            .enumerate()
            .filter(|(_, n)| text.windows(n.len()).any(|w| w == n.as_slice()))
            .fold(0u64, |m, (i, _)| m | 1 << i)
    }

    /// Keeps the tail of a path and returns where it went.
    fn keep_tail(&mut self, text: &[u8]) -> (u32, u32) {
        let tail = &text[text.len().saturating_sub(self.keep)..];
        let start = self.tail_bytes.len() as u32;
        self.tail_bytes.extend_from_slice(tail);
        (start, tail.len() as u32)
    }

    fn tail(&self, slot: u32) -> &[u8] {
        let (start, len) = self.tails[slot as usize];
        &self.tail_bytes[start as usize..(start + len) as usize]
    }

    fn add_root(&mut self, tree: &ScanTree) {
        let root = tree.root_path.to_string_lossy();
        let text = root
            .trim_end_matches('\\')
            .to_ascii_lowercase()
            .into_bytes();
        let mask = self.mask_of(&text);
        let tail = self.keep_tail(&text);
        self.slot[0] = 0;
        self.masks.push(mask);
        self.tails.push(tail);
    }

    /// The path of a node as its parent's tail, a separator and its name, in lowercase.
    fn join(&self, tree: &ScanTree, slot: u32, node: u32, out: &mut Vec<u8>) {
        out.clear();
        out.extend_from_slice(self.tail(slot));
        out.push(b'\\');
        out.extend(tree.node_name(node).bytes().map(|b| b.to_ascii_lowercase()));
    }

    /// Works out a folder, and the folders above it that were not yet.
    fn resolve(&mut self, tree: &ScanTree, node: u32, work: &mut Work) -> Option<u32> {
        work.pending.clear();
        work.pending.push(node);
        let mut cur = tree.parent[node as usize];
        while cur != NONE_NODE && self.slot.get(cur as usize).copied() == Some(NO_SLOT) {
            if work.pending.len() > MAX_DEPTH {
                return None;
            }
            work.pending.push(cur);
            cur = tree.parent[cur as usize];
        }
        if cur == NONE_NODE || self.slot.get(cur as usize).copied().is_none() {
            return None;
        }
        for i in (0..work.pending.len()).rev() {
            let n = work.pending[i];
            let parent = self.slot[tree.parent[n as usize] as usize];
            self.join(tree, parent, n, &mut work.text);
            let mask = self.masks[parent as usize] | self.mask_of(&work.text);
            let tail = self.keep_tail(&work.text);
            self.slot[n as usize] = self.masks.len() as u32;
            self.masks.push(mask);
            self.tails.push(tail);
        }
        Some(self.slot[node as usize])
    }

    /// Does the path of `node` pass the filter? `None` if it cannot be told from here.
    pub fn allows(&self, tree: &ScanTree, node: u32, scratch: &mut Vec<u8>) -> Option<bool> {
        let parent = *self.slot.get(*tree.parent.get(node as usize)? as usize)?;
        if parent == NO_SLOT {
            return None;
        }
        let known = self.masks[parent as usize];
        if known & self.exclude != 0 {
            return Some(false);
        }
        if self.exclude == 0 && (self.include == 0 || known & self.include != 0) {
            return Some(true);
        }
        self.join(tree, parent, node, scratch);
        let mask = known | self.mask_of(scratch);
        Some(mask & self.exclude == 0 && (self.include == 0 || mask & self.include != 0))
    }
}

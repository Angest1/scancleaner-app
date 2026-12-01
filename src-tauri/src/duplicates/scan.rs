//! Three stages: the size from the index (nothing is read), a hash of three pieces of each file and
//! the hash of the whole content of those that still match.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use twox_hash::XxHash3_128;

use super::cache::HashCache;
use super::files::{facts_of, fill, inside, is_system_place, open, FileFacts, FileKey, Share};
use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::protection::ProtectionEngine;
use crate::scanner::model::{NodeFlags, NodeId, NodeKind, ScanTree};

const PIECE: u64 = 64 * 1024;
const CHUNK: usize = 1 << 20;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub path: PathBuf,
    pub facts: FileFacts,
}

/// Files with the same content. Every member is a different file on the disk.
#[derive(Debug, Clone)]
pub struct Group {
    pub id: u32,
    pub size: u64,
    pub members: Vec<Member>,
}

impl Group {
    pub fn wasted(&self) -> u64 {
        self.size * (self.members.len() as u64).saturating_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Partial,
    Full,
}

/// Files in the partial stage, bytes in the full one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
    pub current: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

#[derive(Debug, Default)]
pub struct Found {
    /// The one that wastes the most first.
    pub groups: Vec<Group>,
    /// Files that could not be read.
    pub unreadable: u64,
}

/// The files under `root` (a folder of the tree) that could be duplicates, by what the index says.
pub fn candidates(tree: &ScanTree, root: NodeId, min_bytes: u64, out: &mut Vec<Candidate>) {
    let skip = NodeFlags::TOMBSTONE
        | NodeFlags::OPTIMISTIC_HIDDEN
        | NodeFlags::PENDING_TRASH
        | NodeFlags::CLOUD_ONLY
        | NodeFlags::RECALL_ON_OPEN
        | NodeFlags::OFFLINE
        | NodeFlags::PROTECTED;
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for child in tree.children_iter(dir) {
            if tree.flags_of(child).intersects(skip) {
                continue;
            }
            match tree.kind_of(child) {
                NodeKind::Dir => dirs.push(child),
                NodeKind::File if tree.logical_size[child as usize] >= min_bytes.max(1) => {
                    out.push(Candidate {
                        path: tree.reconstruct_path(child),
                        size: tree.logical_size[child as usize],
                    });
                }
                _ => {}
            }
        }
    }
}

/// The folders to look in. One inside another is left out.
pub fn outermost(roots: &[String]) -> Vec<PathBuf> {
    let mut sorted: Vec<(String, &String)> = roots
        .iter()
        .map(|r| (normalize_lexical_lower(Path::new(r)), r))
        .collect();
    sorted.sort();
    let mut kept: Vec<(String, &String)> = Vec::new();
    for (norm, path) in sorted {
        if !kept.iter().any(|(k, _)| inside(&norm, k)) {
            kept.push((norm, path));
        }
    }
    kept.into_iter().map(|(_, p)| PathBuf::from(p)).collect()
}

/// Keeps only what repeats its key.
fn repeated<K: std::hash::Hash + Eq, T>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> HashMap<K, Vec<T>> {
    let mut by: HashMap<K, Vec<T>> = HashMap::new();
    for item in items {
        by.entry(key(&item)).or_default().push(item);
    }
    by.retain(|_, v| v.len() > 1);
    by
}

/// First, middle and last 64 KB; the whole file when it fits in three pieces.
fn partial_hash(file: &mut File, size: u64) -> Result<u128, String> {
    let mut hasher = XxHash3_128::new();
    let offsets: Vec<u64> = if size <= 3 * PIECE {
        (0..size.div_ceil(PIECE)).map(|i| i * PIECE).collect()
    } else {
        vec![0, size / 2 - PIECE / 2, size - PIECE]
    };
    let mut buf = vec![0u8; PIECE as usize];
    for at in offsets {
        file.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let n = fill(file, &mut buf)?;
        hasher.write(&buf[..n]);
    }
    Ok(hasher.finish_128())
}

enum Stop {
    Cancelled,
    Unreadable,
}

fn full_hash(
    file: &mut File,
    cancel: &AtomicBool,
    read: &mut dyn FnMut(u64),
) -> Result<u128, Stop> {
    let mut hasher = XxHash3_128::new();
    file.seek(SeekFrom::Start(0))
        .map_err(|_| Stop::Unreadable)?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let n = fill(file, &mut buf).map_err(|_| Stop::Unreadable)?;
        hasher.write(&buf[..n]);
        read(n as u64);
        if n < CHUNK {
            return Ok(hasher.finish_128());
        }
    }
}

/// The file did not change while it was being read.
fn settled(file: &File, before: &FileFacts) -> bool {
    facts_of(file).is_ok_and(|now| now.size == before.size && now.modified == before.modified)
}

/// What can be duplicated, without opening anything: repeated sizes of paths that are neither
/// protected nor of the system.
fn by_size(candidates: Vec<Candidate>, engine: &ProtectionEngine) -> Vec<Candidate> {
    let ui = engine.compile_ui();
    let mut seen = HashSet::new();
    let allowed: Vec<Candidate> = repeated(candidates, |c| c.size)
        .into_values()
        .flatten()
        .filter(|c| {
            let norm = normalize_lexical_lower(&c.path);
            !is_system_place(&norm) && !ui.check(&c.path).protected && seen.insert(norm)
        })
        .collect();
    let mut left: Vec<Candidate> = repeated(allowed, |c| c.size)
        .into_values()
        .flatten()
        .collect();
    left.sort_by(|a, b| a.path.cmp(&b.path));
    left
}

pub fn find(
    candidates: Vec<Candidate>,
    engine: &ProtectionEngine,
    cache: &mut HashCache,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Found, Cancelled> {
    let mut found = Found::default();
    let stopped = || cancel.load(Ordering::Relaxed);

    let pending = by_size(candidates, engine);

    // Partial hash. A file seen by another of its names is not a second copy.
    let total = pending.len() as u64;
    let mut seen: HashSet<FileKey> = HashSet::new();
    let mut partials: Vec<(Member, u128)> = Vec::new();
    for (i, c) in pending.into_iter().enumerate() {
        if stopped() {
            return Err(Cancelled);
        }
        on_progress(Progress {
            stage: Stage::Partial,
            done: i as u64,
            total,
            current: c.path.to_string_lossy().into_owned(),
        });
        // Links are resolved here: nothing protected is opened by another of its paths.
        if engine.is_protected(&c.path).protected {
            continue;
        }
        let Ok((mut file, facts)) = open(&c.path, Share::All) else {
            found.unreadable += 1;
            continue;
        };
        // The index may be behind: what counts is what the disk says now.
        if facts.size != c.size || !seen.insert(facts.key) {
            continue;
        }
        let partial = match cache.get(&facts) {
            Some(h) => h.partial,
            None => match partial_hash(&mut file, facts.size) {
                Ok(h) if settled(&file, &facts) => {
                    cache.put(&facts, h, None);
                    h
                }
                _ => {
                    found.unreadable += 1;
                    continue;
                }
            },
        };
        partials.push((
            Member {
                path: c.path,
                facts,
            },
            partial,
        ));
    }

    // Full hash of those that still match, each disk in a row.
    let mut matching: Vec<(Member, u128)> = repeated(partials, |(m, h)| (m.facts.size, *h))
        .into_values()
        .flatten()
        .collect();
    matching.sort_by(|a, b| a.0.path.cmp(&b.0.path));
    let total: u64 = matching.iter().map(|(m, _)| m.facts.size).sum();
    let mut done = 0u64;
    let mut fulls: Vec<(Member, u128)> = Vec::new();
    for (member, partial) in matching {
        if stopped() {
            return Err(Cancelled);
        }
        let start = done;
        done += member.facts.size;
        let current = member.path.to_string_lossy().into_owned();
        let mut tick = |done: u64| {
            on_progress(Progress {
                stage: Stage::Full,
                done,
                total,
                current: current.clone(),
            });
        };
        tick(start);
        if let Some(full) = cache.get(&member.facts).and_then(|h| h.full) {
            fulls.push((member, full));
            continue;
        }
        let Ok((mut file, facts)) = open(&member.path, Share::All) else {
            found.unreadable += 1;
            continue;
        };
        if facts.key != member.facts.key
            || facts.size != member.facts.size
            || facts.modified != member.facts.modified
        {
            continue;
        }
        let mut read = start;
        match full_hash(&mut file, cancel, &mut |n| {
            read += n;
            tick(read);
        }) {
            Ok(h) if settled(&file, &facts) => {
                cache.put(&facts, partial, Some(h));
                fulls.push((member, h));
            }
            Err(Stop::Cancelled) => return Err(Cancelled),
            _ => found.unreadable += 1,
        }
    }

    found.groups = grouped(fulls);
    Ok(found)
}

fn grouped(fulls: Vec<(Member, u128)>) -> Vec<Group> {
    let mut groups: Vec<Group> = repeated(fulls, |(m, h)| (m.facts.size, *h))
        .into_iter()
        .map(|((size, _), members)| {
            let mut members: Vec<Member> = members.into_iter().map(|(m, _)| m).collect();
            members.sort_by(|a, b| a.path.cmp(&b.path));
            Group {
                id: 0,
                size,
                members,
            }
        })
        .collect();
    groups.sort_by(|a, b| {
        b.wasted()
            .cmp(&a.wasted())
            .then_with(|| a.members[0].path.cmp(&b.members[0].path))
    });
    for (i, g) in groups.iter_mut().enumerate() {
        g.id = i as u32;
    }
    groups
}

/// Lowers the disk and memory priority of this thread until it is dropped.
pub struct LowPriority(());

impl LowPriority {
    pub fn begin() -> Self {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
        };
        // SAFETY: the pseudo handle of this thread is always valid. If it fails, nothing changes.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        Self(())
    }
}

impl Drop for LowPriority {
    fn drop(&mut self) {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END,
        };
        // SAFETY: as above.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
    }
}

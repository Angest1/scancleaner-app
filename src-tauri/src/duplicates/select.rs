//! The rule that one copy of each group always stays. It is checked when the plan is made and, with
//! the files open, right before it runs: a copy is only deleted while another one of its group is
//! on the disk with the same content, held so that nothing can change it meanwhile.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::files::{facts_at, open, same_content, FileKey, Share};
use super::scan::{Group, Member};
use crate::cleaner::executor::{
    build_cleanup_plan, BlockedItem, CleanupMode, CleanupPlan, CleanupTargetInput,
    PreviewCleanupRequest,
};
use crate::deletion::stop_signal;

pub const CATEGORY: &str = "duplicate";

/// What the window chose of one group, by path.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub group_id: u32,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Chosen {
    pub size: u64,
    pub keep: Vec<Member>,
    pub remove: Vec<Member>,
}

/// Splits each group in what stays and what goes. A group with nothing left, a group that is not in
/// the results or a path that is not a member of it refuses the whole request.
pub fn choose(groups: &[Group], selection: &[Selection]) -> Result<Vec<Chosen>, String> {
    let mut wanted: HashMap<u32, HashSet<String>> = HashMap::new();
    for s in selection {
        wanted
            .entry(s.group_id)
            .or_default()
            .extend(s.paths.iter().cloned());
    }
    let mut out = Vec::new();
    for (id, mut paths) in wanted {
        let group = groups
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "[[errors.duplicates.expired]]".to_string())?;
        let (remove, keep): (Vec<Member>, Vec<Member>) = group
            .members
            .iter()
            .cloned()
            .partition(|m| paths.remove(m.path.to_string_lossy().as_ref()));
        if !paths.is_empty() {
            return Err("[[errors.duplicates.expired]]".into());
        }
        if keep.is_empty() {
            return Err("[[errors.duplicates.lastCopy]]".into());
        }
        if !remove.is_empty() {
            out.push(Chosen {
                size: group.size,
                keep,
                remove,
            });
        }
    }
    if out.is_empty() {
        return Err("[[errors.duplicates.nothing]]".into());
    }
    out.sort_by(|a, b| a.remove[0].path.cmp(&b.remove[0].path));
    Ok(out)
}

/// The usual cleanup plan of what goes.
pub fn plan(chosen: &[Chosen], mode: CleanupMode) -> Result<CleanupPlan, String> {
    if mode == CleanupMode::EmptyRecycleBin {
        return Err("[[errors.duplicates.nothing]]".into());
    }
    Ok(build_cleanup_plan(PreviewCleanupRequest {
        targets: chosen
            .iter()
            .flat_map(|c| &c.remove)
            .map(|m| CleanupTargetInput {
                path: m.path.to_string_lossy().into_owned(),
                category: CATEGORY.to_string(),
                is_temp_dir_contents: false,
            })
            .collect(),
        mode,
    }))
}

/// What passed the last check. The copies that stay are locked until this is dropped.
#[derive(Debug, Default)]
pub struct Verified {
    pub approved: Vec<PathBuf>,
    pub refused: Vec<BlockedItem>,
    locks: Vec<File>,
}

impl Verified {
    fn refuse(&mut self, m: &Member, reason: impl Into<String>) {
        self.refused.push(BlockedItem {
            path: m.path.to_string_lossy().into_owned(),
            reason: reason.into(),
        });
    }

    pub fn locked(&self) -> usize {
        self.locks.len()
    }
}

/// Opens the first copy that is still the file of the scan and is not one of `going`.
pub(super) fn lock_keeper<'a>(
    keep: impl IntoIterator<Item = &'a Member>,
    size: u64,
    going: &HashSet<FileKey>,
    share: Share,
) -> Option<(File, &'a Member)> {
    keep.into_iter().find_map(|m| {
        let (file, facts) = open(&m.path, share).ok()?;
        let same = facts.key == m.facts.key && facts.size == size && !going.contains(&facts.key);
        same.then_some((file, m))
    })
}

/// Reads every copy that goes and the one that stays, byte by byte. `planned` are the paths the
/// cleanup plan accepted: nothing else is looked at.
pub fn verify(
    chosen: &[Chosen],
    planned: &HashSet<String>,
    mut on_item: impl FnMut(usize, &Path),
) -> Verified {
    let going: HashSet<FileKey> = chosen
        .iter()
        .flat_map(|c| &c.remove)
        .map(|m| m.facts.key)
        .collect();
    let mut out = Verified::default();
    let mut checked: Vec<(&Member, u64)> = Vec::new();
    let mut n = 0usize;
    for c in chosen {
        let targets: Vec<&Member> = c
            .remove
            .iter()
            .filter(|m| planned.contains(m.path.to_string_lossy().as_ref()))
            .collect();
        if targets.is_empty() {
            continue;
        }
        let Some((mut keeper, _)) = lock_keeper(&c.keep, c.size, &going, Share::ReadOnly) else {
            for m in targets {
                out.refuse(m, "[[errors.duplicates.keeperGone]]");
            }
            continue;
        };
        for m in targets {
            on_item(n, &m.path);
            n += 1;
            match still_equal(&mut keeper, m, c.size) {
                Ok(modified) => checked.push((m, modified)),
                Err(reason) => out.refuse(m, reason),
            }
        }
        out.locks.push(keeper);
    }
    // Comparing may take long: what changed since its turn stays.
    for (m, modified) in checked {
        let same = facts_at(&m.path).is_ok_and(|f| {
            f.key == m.facts.key && f.modified == modified && f.size == m.facts.size
        });
        if same && !stop_signal::requested() {
            out.approved.push(m.path.clone());
        } else {
            out.refuse(m, "[[errors.duplicates.changed]]");
        }
    }
    out
}

/// The modification time of `m` if it is the file of the scan and equal to the copy that stays.
fn still_equal(keeper: &mut File, m: &Member, size: u64) -> Result<u64, String> {
    let (mut file, facts) = open(&m.path, Share::NoWrite)?;
    if facts.key != m.facts.key || facts.size != size {
        return Err("[[errors.duplicates.changed]]".into());
    }
    keeper.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if same_content(keeper, &mut file, stop_signal::requested)? {
        Ok(facts.modified)
    } else {
        Err("[[errors.duplicates.changed]]".into())
    }
}

/// Leaves in the plan only what was approved.
pub fn restrict(plan: &CleanupPlan, approved: &[PathBuf]) -> CleanupPlan {
    let ok: HashSet<&Path> = approved.iter().map(PathBuf::as_path).collect();
    let mut plan = plan.clone();
    plan.items.retain(|i| ok.contains(Path::new(&i.path)));
    plan.total_bytes = plan.items.iter().map(|i| i.bytes).sum();
    plan
}

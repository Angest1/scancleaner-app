//! Commands of the duplicate finder. The groups of the last scan and the plans made from them stay
//! here: the window only sends which copies of a group it chose. Deleting revalidates the plan and
//! hands it to the usual cleanup command.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, State};

use super::{begin_cleaning, cmd_execute_cleanup};
use crate::cleaner::executor::{
    BlockedItem, CleanupItemOutcome, CleanupMode, CleanupPlan, CleanupProgressEvent, CleanupResult,
    PlannedItem,
};
use crate::dev_cleaner::folder_picker::pick_folder_native;
use crate::duplicates::cache::{default_cache_path, HashCache};
use crate::duplicates::export::{self, unix_seconds};
use crate::duplicates::files::{facts_at, FileKey};
use crate::duplicates::hardlink::{self, LinkItem};
use crate::duplicates::scan::{
    candidates, find, outermost, Candidate, Group, LowPriority, Progress,
};
use crate::duplicates::select::{self, Chosen, Selection};
use crate::protection::ProtectionEngine;
use crate::reconcile::triggers::build_post_delete_reconcile_requests;
use crate::scanner::derived::{normalize_volume_key, volume_root_of_path};
use crate::state::AppState;
use crate::storage::{append_cleanup_log, logs_dir, CleanupLogEntry};

/// Groups the window receives. The totals and the export cover all of them.
const MAX_SHOWN: usize = 2_000;
const PROGRESS_EVERY: Duration = Duration::from_millis(120);

struct DeletePlan {
    plan: CleanupPlan,
    chosen: Vec<Chosen>,
}

#[derive(Default)]
pub struct DuplicatesState {
    latest: AtomicU64,
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    /// One scan at a time: a new one waits for the cancelled one to leave.
    running: Arc<Mutex<()>>,
    session: Mutex<Option<Session>>,
    deletes: Mutex<HashMap<String, DeletePlan>>,
    links: Mutex<HashMap<String, Vec<LinkItem>>>,
}

struct Session {
    id: u64,
    groups: Vec<Group>,
    unreadable: u64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl DuplicatesState {
    fn begin(&self) -> (u64, Arc<AtomicBool>) {
        let mut cancel = lock(&self.cancel);
        if let Some(previous) = cancel.take() {
            previous.store(true, Ordering::Relaxed);
        }
        let flag = Arc::new(AtomicBool::new(false));
        *cancel = Some(flag.clone());
        (self.latest.fetch_add(1, Ordering::SeqCst) + 1, flag)
    }

    fn with_groups<R>(&self, id: u64, f: impl FnOnce(&Session) -> R) -> Result<R, String> {
        lock(&self.session)
            .as_ref()
            .filter(|s| s.id == id)
            .map(f)
            .ok_or_else(|| "[[errors.duplicates.expired]]".to_string())
    }

    /// Drops from the results the copies that are no longer the file they were.
    fn prune(&self, paths: &[PathBuf]) {
        let touched: HashSet<&PathBuf> = paths.iter().collect();
        if let Some(session) = lock(&self.session).as_mut() {
            for g in &mut session.groups {
                g.members.retain(|m| {
                    !touched.contains(&m.path)
                        || facts_at(&m.path).is_ok_and(|f| f.key == m.facts.key)
                });
            }
            session.groups.retain(|g| g.members.len() > 1);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScanRequest {
    pub roots: Vec<String>,
    pub min_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateMemberDto {
    pub path: String,
    pub drive: String,
    pub modified_ts: i64,
    /// Names of this same file on the disk.
    pub links: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroupDto {
    pub id: u32,
    pub size: u64,
    pub wasted: u64,
    pub members: Vec<DuplicateMemberDto>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateResultDto {
    pub scan_id: u64,
    pub cancelled: bool,
    pub total_groups: usize,
    pub total_wasted: u64,
    pub unreadable: u64,
    pub groups: Vec<DuplicateGroupDto>,
}

fn result_dto(s: &Session) -> DuplicateResultDto {
    DuplicateResultDto {
        scan_id: s.id,
        cancelled: false,
        total_groups: s.groups.len(),
        total_wasted: s.groups.iter().map(Group::wasted).sum(),
        unreadable: s.unreadable,
        groups: s
            .groups
            .iter()
            .take(MAX_SHOWN)
            .map(|g| DuplicateGroupDto {
                id: g.id,
                size: g.size,
                wasted: g.wasted(),
                members: g
                    .members
                    .iter()
                    .map(|m| {
                        let path = m.path.to_string_lossy().into_owned();
                        DuplicateMemberDto {
                            drive: path.get(..3).unwrap_or("").to_string(),
                            path,
                            modified_ts: unix_seconds(m.facts.modified),
                            links: m.facts.links,
                        }
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// What the index says of the folders asked for. Nothing is read from the disk.
fn from_index(
    state: &AppState,
    roots: &[String],
    min_bytes: u64,
) -> Result<Vec<Candidate>, String> {
    let mut out = Vec::new();
    for root in outermost(roots) {
        let missing = || crate::msg!("errors.duplicates.notIndexed", path = root.display());
        let key = volume_root_of_path(&root)
            .map(|v| normalize_volume_key(&v))
            .ok_or_else(missing)?;
        let slot = state
            .volumes
            .read()
            .map_err(|e| e.to_string())?
            .get(&key)
            .cloned()
            .ok_or_else(missing)?;
        let guard = slot.read().map_err(|e| e.to_string())?;
        if !guard.available {
            return Err(missing());
        }
        let is_root =
            normalize_volume_key(&root.to_string_lossy()) == key && root.components().count() <= 2;
        let node = if is_root {
            Some(0)
        } else {
            guard.tree.find_node_by_path(&root)
        };
        candidates(&guard.tree, node.ok_or_else(missing)?, min_bytes, &mut out);
    }
    Ok(out)
}

#[tauri::command]
pub async fn cmd_duplicates_scan(
    request: DuplicateScanRequest,
    app: tauri::AppHandle,
    duplicates: State<'_, DuplicatesState>,
) -> Result<DuplicateResultDto, String> {
    if request.roots.is_empty() {
        return Err("[[errors.duplicates.noRoots]]".into());
    }
    let (id, cancel) = duplicates.begin();
    let running = duplicates.running.clone();
    let app_bg = app.clone();
    let found = tauri::async_runtime::spawn_blocking(move || {
        let _one = lock(&running);
        let files = from_index(
            &app_bg.state::<AppState>(),
            &request.roots,
            request.min_bytes,
        )?;
        let path = default_cache_path();
        let mut cache = HashCache::load(&path);
        let _low = LowPriority::begin();
        let mut last = Instant::now() - PROGRESS_EVERY;
        let mut report = |p: Progress| {
            if last.elapsed() >= PROGRESS_EVERY {
                last = Instant::now();
                let _ = app_bg.emit("duplicates-progress", p);
            }
        };
        let found = find(
            files,
            &ProtectionEngine::load_default(),
            &mut cache,
            &cancel,
            &mut report,
        );
        // What was read counts even if the scan was cancelled. Without the file, it is read again.
        let _ = cache.save(&path);
        Ok::<_, String>(found)
    })
    .await
    .map_err(|e| e.to_string())??;
    let cancelled = DuplicateResultDto {
        scan_id: id,
        cancelled: true,
        ..Default::default()
    };
    let Ok(found) = found else {
        return Ok(cancelled);
    };
    let mut session = lock(&duplicates.session);
    if duplicates.latest.load(Ordering::SeqCst) != id {
        return Ok(cancelled);
    }
    let next = Session {
        id,
        groups: found.groups,
        unreadable: found.unreadable,
    };
    let dto = result_dto(&next);
    *session = Some(next);
    Ok(dto)
}

#[tauri::command]
pub fn cmd_duplicates_cancel(duplicates: State<'_, DuplicatesState>) {
    if let Some(flag) = lock(&duplicates.cancel).as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
}

/// The results as they are now, after something was deleted or linked.
#[tauri::command]
pub fn cmd_duplicates_result(
    scan_id: u64,
    duplicates: State<'_, DuplicatesState>,
) -> Result<DuplicateResultDto, String> {
    duplicates.with_groups(scan_id, result_dto)
}

/// Size on disk of a path according to the index in memory; `None` if no volume knows it.
fn allocated_in_index(state: &AppState, path: &Path) -> Option<u64> {
    let wanted = path.to_string_lossy().to_ascii_lowercase();
    for slot in state.all_available_volume_slots() {
        let Ok(guard) = slot.read() else { continue };
        let root = guard.tree.root_path.to_string_lossy().to_ascii_lowercase();
        if wanted.starts_with(root.trim_end_matches('\\')) {
            return guard
                .tree
                .find_node_by_path(path)
                .map(|n| guard.tree.allocated_size[n as usize]);
        }
    }
    None
}

/// One row per copy found (or only the copies in `selection`), with the columns of every export
/// and the group. The rows are fixed here, when the button is pressed.
pub(crate) fn export_entries(
    duplicates: &DuplicatesState,
    state: &AppState,
    scan_id: u64,
    selection: Option<Vec<Selection>>,
) -> Result<Vec<crate::export::Entry>, String> {
    let mut groups = duplicates.with_groups(scan_id, |s| s.groups.clone())?;
    if let Some(selection) = selection {
        groups = groups
            .into_iter()
            .filter_map(|mut g| {
                let wanted: HashSet<&str> = selection
                    .iter()
                    .filter(|s| s.group_id == g.id)
                    .flat_map(|s| s.paths.iter().map(String::as_str))
                    .collect();
                g.members
                    .retain(|m| wanted.contains(m.path.to_string_lossy().as_ref()));
                (!g.members.is_empty()).then_some(g)
            })
            .collect();
    }
    Ok(crate::cli::group_entries(&groups, &|p| {
        allocated_in_index(state, p)
    }))
}

#[tauri::command]
pub async fn cmd_duplicates_export(
    scan_id: u64,
    duplicates: State<'_, DuplicatesState>,
) -> Result<Option<String>, String> {
    let groups = duplicates.with_groups(scan_id, |s| s.groups.clone())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = pick_folder_native()? else {
            return Ok(None);
        };
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string();
        export::write(Path::new(&dir), &groups, &stamp)
            .map(|p| Some(p.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cmd_duplicates_preview(
    scan_id: u64,
    selection: Vec<Selection>,
    mode: CleanupMode,
    duplicates: State<'_, DuplicatesState>,
) -> Result<CleanupPlan, String> {
    let chosen = duplicates.with_groups(scan_id, |s| select::choose(&s.groups, &selection))??;
    let (plan, chosen) = tauri::async_runtime::spawn_blocking(move || {
        select::plan(&chosen, mode).map(|p| (p, chosen))
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut deletes = lock(&duplicates.deletes);
    deletes.clear();
    deletes.insert(
        plan.plan_id.clone(),
        DeletePlan {
            plan: plan.clone(),
            chosen,
        },
    );
    Ok(plan)
}

fn log(plan_id: &str, path: &Path, category: &str, bytes: u64, mode: &str, refused: Option<&str>) {
    let _ = append_cleanup_log(
        &logs_dir(),
        &CleanupLogEntry {
            timestamp: Utc::now().to_rfc3339(),
            plan_id: plan_id.to_string(),
            path: path.to_string_lossy().into_owned(),
            category: category.to_string(),
            bytes: if refused.is_some() { 0 } else { bytes },
            mode: mode.to_string(),
            status: if refused.is_some() {
                "blocked"
            } else {
                "linked"
            }
            .to_string(),
            detail: refused.map(str::to_string),
            rule_id: None,
            estimated_bytes: Some(bytes),
            real_freed_bytes: None,
            command: None,
            origen: None,
            perfil_id: None,
        },
    );
}

fn refused_outcomes(refused: Vec<BlockedItem>) -> Vec<CleanupItemOutcome> {
    refused
        .into_iter()
        .map(|b| CleanupItemOutcome {
            path: b.path,
            bytes: 0,
            status: "blocked".to_string(),
            detail: Some(b.reason),
        })
        .collect()
}

fn verifying(plan_id: &str, path: &Path, done: usize, total: usize) -> CleanupProgressEvent {
    CleanupProgressEvent {
        plan_id: plan_id.to_string(),
        phase: "preparing".to_string(),
        current_label: "[[duplicates.verifying]]".to_string(),
        current_path: path.to_string_lossy().into_owned(),
        completed_items: done,
        total_items: total.max(1),
        freed_bytes_so_far: 0,
        failed_count: 0,
    }
}

/// Deletes what is left of the plan after comparing every copy with the one that stays. The copies
/// that stay are held until the usual cleanup command has finished.
#[tauri::command]
pub async fn cmd_duplicates_execute(
    plan_id: String,
    confirmed_permanent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    duplicates: State<'_, DuplicatesState>,
) -> Result<CleanupResult, String> {
    let _cleaning = begin_cleaning(&app)?;
    let DeletePlan { plan, chosen } = lock(&duplicates.deletes)
        .remove(&plan_id)
        .ok_or_else(|| "[[errors.cleanup.planExpired]]".to_string())?;
    if plan.mode == CleanupMode::Permanent && !confirmed_permanent {
        return Err("[[errors.cleanup.permanentNeedsConfirmation]]".to_string());
    }
    let planned: HashSet<String> = plan.items.iter().map(|i| i.path.clone()).collect();
    let app_bg = app.clone();
    let id = plan_id.clone();
    let mut verified = tauri::async_runtime::spawn_blocking(move || {
        let total = planned.len();
        select::verify(&chosen, &planned, |n, path| {
            let _ = app_bg.emit("cleanup-progress", verifying(&id, path, n, total));
        })
    })
    .await
    .map_err(|e| crate::msg!("errors.cleanup.run", e = e))?;

    let refused = std::mem::take(&mut verified.refused);
    for b in &refused {
        log(
            &plan_id,
            Path::new(&b.path),
            select::CATEGORY,
            0,
            &format!("{:?}", plan.mode).to_ascii_lowercase(),
            Some(&b.reason),
        );
    }
    let remaining = select::restrict(&plan, &verified.approved);
    let mut result = if remaining.items.is_empty() {
        empty_result(&plan_id, plan.mode)
    } else {
        state
            .pending_plans
            .lock()
            .map_err(|e| e.to_string())?
            .insert(plan_id.clone(), remaining);
        cmd_execute_cleanup(
            plan_id,
            confirmed_permanent,
            app.clone(),
            app.state::<AppState>(),
        )
        .await?
    };
    drop(verified);
    result.failed_count += refused.len();
    result.outcomes.extend(refused_outcomes(refused));
    let touched: Vec<PathBuf> = plan.items.iter().map(|i| PathBuf::from(&i.path)).collect();
    duplicates.prune(&touched);
    Ok(result)
}

fn empty_result(plan_id: &str, mode: CleanupMode) -> CleanupResult {
    CleanupResult {
        plan_id: plan_id.to_string(),
        mode,
        freed_bytes: 0,
        estimated_bytes: 0,
        real_freed_bytes: None,
        discrepancy_explanation: None,
        background_job_id: None,
        succeeded_count: 0,
        failed_count: 0,
        skipped_count: 0,
        outcomes: Vec::new(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardlinkPlanDto {
    pub plan_id: String,
    pub items: Vec<PlannedItem>,
    pub blocked_items: Vec<BlockedItem>,
    pub total_bytes: u64,
}

#[tauri::command]
pub async fn cmd_duplicates_hardlink_preview(
    scan_id: u64,
    selection: Vec<Selection>,
    duplicates: State<'_, DuplicatesState>,
) -> Result<HardlinkPlanDto, String> {
    let chosen = duplicates.with_groups(scan_id, |s| select::choose(&s.groups, &selection))??;
    let (items, blocked) = tauri::async_runtime::spawn_blocking(move || hardlink::plan(&chosen))
        .await
        .map_err(|e| e.to_string())?;
    let dto = HardlinkPlanDto {
        plan_id: uuid::Uuid::new_v4().to_string(),
        total_bytes: items.iter().map(|i| i.size).sum(),
        items: items
            .iter()
            .map(|i| PlannedItem {
                path: i.target.path.to_string_lossy().into_owned(),
                category: hardlink::CATEGORY.to_string(),
                bytes: i.size,
            })
            .collect(),
        blocked_items: blocked
            .into_iter()
            .map(|(path, reason)| BlockedItem {
                path: path.to_string_lossy().into_owned(),
                reason,
            })
            .collect(),
    };
    let mut links = lock(&duplicates.links);
    links.clear();
    links.insert(dto.plan_id.clone(), items);
    Ok(dto)
}

#[tauri::command]
pub async fn cmd_duplicates_hardlink_execute(
    plan_id: String,
    confirmed: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    duplicates: State<'_, DuplicatesState>,
) -> Result<CleanupResult, String> {
    let cleaning = begin_cleaning(&app)?;
    let items = lock(&duplicates.links)
        .remove(&plan_id)
        .ok_or_else(|| "[[errors.cleanup.planExpired]]".to_string())?;
    if !confirmed {
        return Err("[[errors.duplicates.linkNeedsConfirmation]]".into());
    }
    crate::history::hooks::before_clean(&app);
    let touched: Vec<PathBuf> = items.iter().map(|i| i.target.path.clone()).collect();
    let id = plan_id.clone();
    let outcomes = tauri::async_runtime::spawn_blocking(move || {
        let going: HashSet<FileKey> = items.iter().map(|i| i.target.facts.key).collect();
        items
            .iter()
            .enumerate()
            .map(|(n, item)| {
                cleaning.progress(n, items.len());
                let path = &item.target.path;
                let refused = hardlink::replace(item, &going).err();
                log(
                    &id,
                    path,
                    hardlink::CATEGORY,
                    item.size,
                    "hardlink",
                    refused.as_deref(),
                );
                CleanupItemOutcome {
                    path: path.to_string_lossy().into_owned(),
                    bytes: if refused.is_some() { 0 } else { item.size },
                    status: if refused.is_some() {
                        "blocked"
                    } else {
                        "linked"
                    }
                    .to_string(),
                    detail: refused,
                }
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| crate::msg!("errors.cleanup.run", e = e))?;

    if let Ok(mut q) = state.reconcile_queue.lock() {
        for r in build_post_delete_reconcile_requests(&touched, false) {
            q.enqueue(r, Instant::now());
        }
    }
    duplicates.prune(&touched);
    let failed = outcomes.iter().filter(|o| o.status == "blocked").count();
    let bytes: u64 = outcomes.iter().map(|o| o.bytes).sum();
    Ok(CleanupResult {
        freed_bytes: bytes,
        estimated_bytes: bytes,
        succeeded_count: outcomes.len() - failed,
        failed_count: failed,
        outcomes,
        ..empty_result(&plan_id, CleanupMode::RecycleBin)
    })
}

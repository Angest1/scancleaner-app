//! Commands of the empty folders, empty files and broken links finder. The findings of the last
//! scan and the plans made from them stay here: the window only sends which paths it chose. Every
//! item is checked again on the disk when the plan is made and again right before it is deleted,
//! and what passes goes to the usual cleanup command.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, State};

use super::{begin_cleaning, cmd_execute_cleanup};
use crate::cleaner::executor::{
    build_cleanup_plan, BlockedItem, CleanupItemOutcome, CleanupMode, CleanupPlan, CleanupResult,
    CleanupTargetInput, PreviewCleanupRequest,
};
use crate::dev_cleaner::schema::DevCleanerConfig;
use crate::duplicates::scan::outermost;
use crate::duplicates::select::restrict;
use crate::empties::scan::{scan_folder, Found};
use crate::empties::{
    disk, links, one_by_one, policy, unlink, Finding, Kind, State as Verdict, DEFAULT_MARKERS,
};
use crate::scanner::derived::{normalize_volume_key, volume_root_of_path};
use crate::state::AppState;
use crate::storage::{append_cleanup_log, logs_dir, CleanupLogEntry};

/// Findings the window receives. The totals cover all of them.
const MAX_SHOWN: usize = 5_000;
const NOT_DELETABLE: &str = "[[empties.notDeletable]]";

#[derive(Default)]
pub struct EmptiesState {
    latest: AtomicU64,
    session: Mutex<Option<Session>>,
    plans: Mutex<HashMap<String, (CleanupPlan, Vec<Finding>)>>,
}

struct Session {
    id: u64,
    findings: Vec<Finding>,
    skipped_roots: Vec<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptiesScanRequest {
    /// File names that are empty on purpose. `None`: the default list.
    pub markers: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptyItemDto {
    pub path: String,
    pub kind: Kind,
    pub state: Verdict,
    pub target: Option<String>,
    pub deletable: bool,
    pub modified_ts: i64,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptiesResultDto {
    pub scan_id: u64,
    pub total: usize,
    pub markers: Vec<String>,
    pub skipped_roots: Vec<String>,
    pub items: Vec<EmptyItemDto>,
}

fn result_dto(s: &Session, markers: Vec<String>) -> EmptiesResultDto {
    EmptiesResultDto {
        scan_id: s.id,
        total: s.findings.len(),
        markers,
        skipped_roots: s.skipped_roots.clone(),
        items: s
            .findings
            .iter()
            .take(MAX_SHOWN)
            .map(|f| EmptyItemDto {
                path: f.path.to_string_lossy().into_owned(),
                kind: f.kind,
                state: f.state,
                target: f.target.clone(),
                deletable: f.deletable(),
                modified_ts: f.modified_ts,
            })
            .collect(),
    }
}

/// The folders looked in: those of the user and the project roots of the developer cleaner.
fn default_roots() -> Vec<PathBuf> {
    let mut roots = policy::user_roots();
    roots.extend(
        DevCleanerConfig::load()
            .project_roots
            .iter()
            .map(PathBuf::from),
    );
    let mut seen = HashSet::new();
    roots.retain(|r| seen.insert(r.to_string_lossy().to_ascii_lowercase()));
    roots
}

/// The names of the empty files to keep. No list, or one with nothing usable, is the default one.
fn effective_markers(asked: Option<Vec<String>>) -> Vec<String> {
    let clean: Vec<String> = asked
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty() && !m.contains(['\\', '/']))
        .collect();
    if clean.is_empty() {
        DEFAULT_MARKERS.iter().map(ToString::to_string).collect()
    } else {
        clean
    }
}

/// The roots to read: one inside another is read as part of the outer one. Each root, though,
/// stays a root for the policy, so it is never offered.
fn outermost_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let text: Vec<String> = roots
        .iter()
        .map(|r| r.to_string_lossy().into_owned())
        .collect();
    outermost(&text)
}

/// Looks in `root` through the index in memory. `false` if no available volume has it.
fn scan_root(
    state: &AppState,
    root: &Path,
    policy: &policy::Policy,
    markers: &[String],
    out: &mut Vec<Found>,
) -> bool {
    let Some(key) = volume_root_of_path(root).map(|v| normalize_volume_key(&v)) else {
        return false;
    };
    let Some(slot) = state.volumes.read().ok().and_then(|v| v.get(&key).cloned()) else {
        return false;
    };
    let Ok(guard) = slot.read() else { return false };
    if !guard.available {
        return false;
    }
    let Some(node) = guard.tree.find_node_by_path(root) else {
        return false;
    };
    scan_folder(&guard.tree, node, root.to_path_buf(), policy, markers, out);
    true
}

/// Asks the disk about the links and drops what turned out fine.
fn classify(found: Vec<Found>) -> Vec<Finding> {
    let mut out = Vec::new();
    for f in found {
        let (state, target) = match f.kind {
            Kind::Folder | Kind::File => (Verdict::Empty, None),
            Kind::Link => {
                let v = links::link(&f.path);
                (v.state, v.target)
            }
            Kind::Shortcut => {
                let v = links::shortcut(&f.path);
                (v.state, v.target)
            }
        };
        let reported = match f.kind {
            Kind::Folder | Kind::File => true,
            Kind::Link | Kind::Shortcut => state != Verdict::Empty,
        };
        if reported {
            out.push(Finding {
                id: 0,
                path: f.path,
                kind: f.kind,
                state,
                target,
                modified_ts: f.modified_ts,
            });
        }
    }
    out.sort_by(|a, b| {
        a.path
            .to_string_lossy()
            .to_lowercase()
            .cmp(&b.path.to_string_lossy().to_lowercase())
    });
    // Two roots that overlap find the same thing twice.
    out.dedup_by(|a, b| {
        a.path.to_string_lossy().to_lowercase() == b.path.to_string_lossy().to_lowercase()
    });
    for (n, f) in out.iter_mut().enumerate() {
        f.id = n as u32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_list_or_an_empty_one_is_the_default_list() {
        let default: Vec<String> = DEFAULT_MARKERS.iter().map(ToString::to_string).collect();
        assert_eq!(effective_markers(None), default);
        assert_eq!(effective_markers(Some(vec![])), default);
        assert_eq!(
            effective_markers(Some(vec![" ".into(), "a/b".into()])),
            default
        );
        assert_eq!(
            effective_markers(Some(vec![" x.txt ".into()])),
            vec!["x.txt"]
        );
    }

    #[test]
    fn nested_roots_are_read_once_and_the_same_finding_is_not_listed_twice() {
        let roots = vec![
            PathBuf::from(r"C:\Users\me\Documents"),
            PathBuf::from(r"c:\users\me\documents\proj"),
            PathBuf::from(r"C:\Users\me\Desktop"),
        ];
        assert_eq!(outermost_roots(&roots).len(), 2);
        let found = |p: &str| Found {
            path: PathBuf::from(p),
            kind: Kind::Folder,
            modified_ts: 0,
        };
        let out = classify(vec![
            found(r"C:\Users\me\Documents\proj\a"),
            found(r"c:\users\me\documents\PROJ\a"),
            found(r"C:\Users\me\Documents\b"),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out.iter().map(|f| f.id).collect::<Vec<_>>(), vec![0, 1]);
    }
}

#[tauri::command]
pub async fn cmd_empties_scan(
    request: EmptiesScanRequest,
    app: tauri::AppHandle,
    empties: State<'_, EmptiesState>,
) -> Result<EmptiesResultDto, String> {
    let id = empties.latest.fetch_add(1, Ordering::SeqCst) + 1;
    let markers = effective_markers(request.markers);
    let scan_markers = markers.clone();
    let (findings, skipped_roots) = tauri::async_runtime::spawn_blocking(move || {
        let roots = default_roots();
        let policy = policy::Policy::system(&roots);
        let looked_in = outermost_roots(&roots);
        let state = app.state::<AppState>();
        let (mut found, mut skipped) = (Vec::new(), Vec::new());
        for root in &looked_in {
            if !scan_root(&state, root, &policy, &scan_markers, &mut found) {
                skipped.push(root.to_string_lossy().into_owned());
            }
        }
        if skipped.len() == looked_in.len() {
            return Err("[[errors.empties.notIndexed]]".to_string());
        }
        Ok((classify(found), skipped))
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut session = lock(&empties.session);
    if empties.latest.load(Ordering::SeqCst) != id {
        return Err("[[errors.empties.expired]]".into());
    }
    let next = Session {
        id,
        findings,
        skipped_roots,
    };
    let dto = result_dto(&next, markers);
    *session = Some(next);
    Ok(dto)
}

/// What is chosen, from the findings of the scan. Whatever is not one of them, or cannot be
/// deleted, is refused.
fn chosen(
    empties: &EmptiesState,
    scan_id: u64,
    paths: &[String],
) -> Result<(Vec<Finding>, Vec<BlockedItem>), String> {
    let session = lock(&empties.session);
    let session = session
        .as_ref()
        .filter(|s| s.id == scan_id)
        .ok_or_else(|| "[[errors.empties.expired]]".to_string())?;
    let wanted: HashSet<&str> = paths.iter().map(String::as_str).collect();
    let (mut ok, mut refused) = (Vec::new(), Vec::new());
    for f in &session.findings {
        if !wanted.contains(f.path.to_string_lossy().as_ref()) {
            continue;
        }
        if f.deletable() {
            ok.push(f.clone());
        } else {
            refused.push(BlockedItem {
                path: f.path.to_string_lossy().into_owned(),
                reason: NOT_DELETABLE.to_string(),
            });
        }
    }
    if wanted.len() != ok.len() + refused.len() {
        return Err("[[errors.empties.expired]]".into());
    }
    if ok.is_empty() && refused.is_empty() {
        return Err("[[errors.empties.nothing]]".into());
    }
    Ok((ok, refused))
}

#[tauri::command]
pub async fn cmd_empties_preview(
    scan_id: u64,
    paths: Vec<String>,
    mode: CleanupMode,
    empties: State<'_, EmptiesState>,
) -> Result<CleanupPlan, String> {
    if mode == CleanupMode::EmptyRecycleBin {
        return Err("[[errors.empties.nothing]]".into());
    }
    let (items, refused) = chosen(&empties, scan_id, &paths)?;
    let (plan, kept) = tauri::async_runtime::spawn_blocking(move || {
        let (mut kept, mut changed) = (Vec::new(), Vec::new());
        for f in items {
            match disk::recheck(&f) {
                Ok(()) => kept.push(f),
                Err(reason) => changed.push(BlockedItem {
                    path: f.path.to_string_lossy().into_owned(),
                    reason,
                }),
            }
        }
        // Links never go to the usual pipeline: it would follow them.
        let (link_items, others): (Vec<&Finding>, Vec<&Finding>) =
            kept.iter().partition(|f| f.kind == Kind::Link);
        let link_items: Vec<Finding> = link_items.into_iter().cloned().collect();
        let mut plan = build_cleanup_plan(PreviewCleanupRequest {
            targets: others
                .iter()
                .map(|f| CleanupTargetInput {
                    path: f.path.to_string_lossy().into_owned(),
                    category: f.category().to_string(),
                    is_temp_dir_contents: false,
                })
                .collect(),
            mode,
        });
        plan.blocked_items.extend(changed);
        let (links_planned, links_blocked) = unlink::plan_links(&link_items);
        if !links_planned.is_empty() {
            plan.warnings.push(unlink::WARNING.to_string());
        }
        plan.items.extend(links_planned);
        plan.blocked_items.extend(links_blocked);
        (plan, kept)
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut plan = plan;
    plan.blocked_items.extend(refused);
    let mut plans = lock(&empties.plans);
    plans.clear();
    plans.insert(plan.plan_id.clone(), (plan.clone(), kept));
    Ok(plan)
}

fn log_refused(plan_id: &str, path: &str, category: &str, mode: &str, reason: &str) {
    let _ = append_cleanup_log(
        &logs_dir(),
        &CleanupLogEntry {
            timestamp: Utc::now().to_rfc3339(),
            plan_id: plan_id.to_string(),
            path: path.to_string(),
            category: category.to_string(),
            bytes: 0,
            mode: mode.to_string(),
            status: "blocked".to_string(),
            detail: Some(reason.to_string()),
            rule_id: None,
            estimated_bytes: Some(0),
            real_freed_bytes: None,
            command: None,
            origen: None,
            perfil_id: None,
        },
    );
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

/// Deletes what is left of the plan after asking the disk again about every item.
#[tauri::command]
pub async fn cmd_empties_execute(
    plan_id: String,
    confirmed_permanent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    empties: State<'_, EmptiesState>,
) -> Result<CleanupResult, String> {
    let _cleaning = begin_cleaning(&app)?;
    let (plan, items) = lock(&empties.plans)
        .remove(&plan_id)
        .ok_or_else(|| "[[errors.cleanup.planExpired]]".to_string())?;
    let has_links = plan.items.iter().any(|i| i.category == unlink::CATEGORY);
    if (plan.mode == CleanupMode::Permanent || has_links) && !confirmed_permanent {
        return Err("[[errors.cleanup.permanentNeedsConfirmation]]".to_string());
    }
    let planned: HashSet<String> = plan.items.iter().map(|i| i.path.clone()).collect();
    let (approved, refused) = tauri::async_runtime::spawn_blocking(move || {
        let (mut approved, mut refused) = (Vec::new(), Vec::new());
        for f in items {
            let path = f.path.to_string_lossy().into_owned();
            if !planned.contains(&path) {
                continue;
            }
            match disk::recheck(&f) {
                Ok(()) => approved.push(f),
                Err(reason) => refused.push((path, f.category(), reason)),
            }
        }
        (approved, refused)
    })
    .await
    .map_err(|e| crate::msg!("errors.cleanup.run", e = e))?;

    let mut refused = refused;
    let (links_ok, approved): (Vec<Finding>, Vec<Finding>) =
        approved.into_iter().partition(|f| f.kind == Kind::Link);
    let approved_paths: Vec<PathBuf> = approved.iter().map(|f| f.path.clone()).collect();
    let remaining = restrict(&plan, &approved_paths);
    let plan_id_for_links = plan_id.clone();
    let mut result = if plan.mode == CleanupMode::Permanent && !remaining.items.is_empty() {
        // Nothing comes back from here: each item is checked again right before it goes.
        let (result, late) = one_by_one::run(
            &remaining,
            approved,
            empty_result(&plan_id, plan.mode),
            |one| {
                let (app, plan_id) = (app.clone(), plan_id.clone());
                async move {
                    app.state::<AppState>()
                        .pending_plans
                        .lock()
                        .map_err(|e| e.to_string())?
                        .insert(plan_id.clone(), one);
                    cmd_execute_cleanup(plan_id, true, app.clone(), app.state::<AppState>()).await
                }
            },
        )
        .await;
        refused.extend(late);
        result
    } else if remaining.items.is_empty() {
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
    let mode_name = format!("{:?}", plan.mode).to_ascii_lowercase();
    for (path, category, reason) in &refused {
        log_refused(&plan_id_for_links, path, category, &mode_name, reason);
    }
    let link_plan_id = plan_id_for_links.clone();
    let link_outcomes = tauri::async_runtime::spawn_blocking(move || {
        unlink::execute_links(&link_plan_id, &links_ok, &logs_dir())
    })
    .await
    .map_err(|e| crate::msg!("errors.cleanup.run", e = e))?;
    for o in &link_outcomes {
        if o.status == "deleted_permanent" {
            result.succeeded_count += 1;
        } else {
            result.failed_count += 1;
        }
    }
    let approved: Vec<PathBuf> = approved_paths
        .into_iter()
        .chain(link_outcomes.iter().map(|o| PathBuf::from(&o.path)))
        .collect();
    result.outcomes.extend(link_outcomes);
    result.failed_count += refused.len();
    result.outcomes.extend(
        refused
            .into_iter()
            .map(|(path, _, reason)| CleanupItemOutcome {
                path,
                bytes: 0,
                status: "blocked".to_string(),
                detail: Some(reason),
            }),
    );
    // What is gone leaves the results; the rest stays where it was.
    let gone: HashSet<PathBuf> = approved
        .into_iter()
        .filter(|p| std::fs::symlink_metadata(p).is_err())
        .collect();
    if let Some(session) = lock(&empties.session).as_mut() {
        session.findings.retain(|f| !gone.contains(&f.path));
    }
    Ok(result)
}

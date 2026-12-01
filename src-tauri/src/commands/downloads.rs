//! Commands of the old downloads finder. The findings of the last scan and the plans made from
//! them stay here: the window only sends which paths it chose. Every file is checked again on the
//! disk when the plan is made and again right before it is deleted, and what passes goes to the
//! usual cleanup command. An unfinished download is not planned nor deleted with its browser open.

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
use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::dev_cleaner::process::{CommandRunner, SystemCommandRunner};
use crate::dev_cleaner::schema::SafetyLevel;
use crate::downloads::{
    clamp_days, disk, level_of, names::Installed, owner_closed, scan::scan_folder, usable_root,
    version, Finding, Folders, Group, Notice, SystemFolders,
};
use crate::duplicates::select::restrict;
use crate::empties::policy::Policy;
use crate::scanner::derived::{normalize_volume_key, volume_root_of_path};
use crate::state::AppState;
use crate::storage::{append_cleanup_log, logs_dir, CleanupLogEntry};

/// Findings the window receives. The totals cover all of them.
const MAX_SHOWN: usize = 5_000;
/// Installers whose version information is read in one scan.
const MAX_VERSION_READS: usize = 400;

#[derive(Default)]
pub struct DownloadsState {
    latest: AtomicU64,
    session: Mutex<Option<Session>>,
    plans: Mutex<HashMap<String, (CleanupPlan, Vec<Finding>)>>,
}

struct Session {
    id: u64,
    min_age_days: u32,
    root: PathBuf,
    findings: Vec<Finding>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsScanRequest {
    /// Days since the last write. `None`: the default; the value is kept inside the allowed range.
    pub min_age_days: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItemDto {
    pub path: String,
    pub group: Group,
    pub level: SafetyLevel,
    pub size: u64,
    pub modified_ts: i64,
    pub installed: bool,
    pub extracted: bool,
    /// `false` for an unfinished download whose browser is open now.
    pub deletable: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsResultDto {
    pub scan_id: u64,
    pub total: usize,
    pub min_age_days: u32,
    pub notice: Option<Notice>,
    pub items: Vec<DownloadItemDto>,
}

fn now() -> i64 {
    Utc::now().timestamp()
}

/// Names of the running processes now, or `None` if the list could not be read.
fn running_now() -> Option<HashSet<String>> {
    let list = SystemCommandRunner.running_processes();
    (!list.is_empty()).then_some(list)
}

fn result_dto(s: &Session, running: Option<&HashSet<String>>) -> DownloadsResultDto {
    DownloadsResultDto {
        scan_id: s.id,
        total: s.findings.len(),
        min_age_days: s.min_age_days,
        notice: None,
        items: s
            .findings
            .iter()
            .take(MAX_SHOWN)
            .map(|f| DownloadItemDto {
                path: f.path.to_string_lossy().into_owned(),
                group: f.group,
                level: f.level,
                size: f.size,
                modified_ts: f.modified_ts,
                installed: f.installed,
                extracted: f.extracted,
                deletable: deletable(f, running),
            })
            .collect(),
    }
}

fn deletable(f: &Finding, running: Option<&HashSet<String>>) -> bool {
    f.group != Group::Incomplete
        || owner_closed(
            &f.path.file_name().unwrap_or_default().to_string_lossy(),
            running,
        )
}

/// The index of the volume that has the folder: its files, old enough, with the labels.
fn look(
    folders: &dyn Folders,
    app: &tauri::AppHandle,
    days: u32,
) -> Result<(PathBuf, Vec<Finding>), Notice> {
    let policy = Policy::system(&[]);
    let root = usable_root(folders, &policy)?;
    if !disk::root_is_plain(&root) {
        return Err(Notice::Unsafe);
    }
    let state = app.state::<AppState>();
    let key = volume_root_of_path(&root)
        .map(|v| normalize_volume_key(&v))
        .ok_or(Notice::NotIndexed)?;
    let slot = state
        .volumes
        .read()
        .ok()
        .and_then(|v| v.get(&key).cloned())
        .ok_or(Notice::NotIndexed)?;
    let mut found = Vec::new();
    {
        let guard = slot.read().map_err(|_| Notice::NotIndexed)?;
        if !guard.available {
            return Err(Notice::NotIndexed);
        }
        let node = guard
            .tree
            .find_node_by_path(&root)
            .ok_or(Notice::NotIndexed)?;
        scan_folder(&guard.tree, node, &root, &policy, now(), days, &mut found);
    }
    let running = running_now();
    let installed = Installed::new(&crate::apps::uninstall_display_names());
    let mut reads = 0;
    let mut out: Vec<Finding> = found
        .into_iter()
        .map(|c| {
            let name = c
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let is_exe = c.group == Group::Installer && name.to_ascii_lowercase().ends_with(".exe");
            let labeled = is_exe && reads < MAX_VERSION_READS && {
                reads += 1;
                version::product_name(&c.path).is_some_and(|p| installed.contains(&p))
            };
            Finding {
                level: level_of(
                    &name,
                    c.group,
                    running.as_ref(),
                    c.group == Group::Incomplete && disk::free_to_open(&c.path),
                ),
                path: c.path,
                group: c.group,
                size: c.size,
                modified_ts: c.modified_ts,
                installed: labeled,
                extracted: c.extracted,
            }
        })
        .collect();
    out.sort_by_key(|f| f.path.to_string_lossy().to_lowercase());
    out.dedup_by_key(|f| f.path.to_string_lossy().to_lowercase());
    Ok((root, out))
}

#[tauri::command]
pub async fn cmd_downloads_scan(
    request: DownloadsScanRequest,
    app: tauri::AppHandle,
    downloads: State<'_, DownloadsState>,
) -> Result<DownloadsResultDto, String> {
    let id = downloads.latest.fetch_add(1, Ordering::SeqCst) + 1;
    let days = clamp_days(request.min_age_days);
    let looked = tauri::async_runtime::spawn_blocking(move || {
        let looked = look(&SystemFolders, &app, days);
        (looked, running_now())
    })
    .await
    .map_err(|e| e.to_string())?;
    let (looked, running) = looked;
    let mut session = lock(&downloads.session);
    if downloads.latest.load(Ordering::SeqCst) != id {
        return Err("[[errors.downloads.expired]]".into());
    }
    match looked {
        Ok((root, findings)) => {
            let next = Session {
                id,
                min_age_days: days,
                root,
                findings,
            };
            let dto = result_dto(&next, running.as_ref());
            *session = Some(next);
            Ok(dto)
        }
        Err(notice) => {
            *session = None;
            Ok(DownloadsResultDto {
                scan_id: id,
                min_age_days: days,
                notice: Some(notice),
                ..Default::default()
            })
        }
    }
}

/// What is chosen, from the findings of the scan, with the folder and the age the scan used.
fn chosen(
    downloads: &DownloadsState,
    scan_id: u64,
    paths: &[String],
) -> Result<(PathBuf, u32, Vec<Finding>), String> {
    let session = lock(&downloads.session);
    let session = session
        .as_ref()
        .filter(|s| s.id == scan_id)
        .ok_or_else(|| "[[errors.downloads.expired]]".to_string())?;
    let wanted: HashSet<&str> = paths.iter().map(String::as_str).collect();
    let ok: Vec<Finding> = session
        .findings
        .iter()
        .filter(|f| wanted.contains(f.path.to_string_lossy().as_ref()))
        .cloned()
        .collect();
    if wanted.len() != ok.len() {
        return Err("[[errors.downloads.expired]]".into());
    }
    if ok.is_empty() {
        return Err("[[errors.downloads.nothing]]".into());
    }
    Ok((session.root.clone(), session.min_age_days, ok))
}

/// The folder as it is now: it must still be the one of the scan, and a safe one.
fn root_now(root: &Path) -> Result<(), String> {
    match usable_root(&SystemFolders, &Policy::system(&[])) {
        Ok(p) if normalize_lexical_lower(&p) == normalize_lexical_lower(root) => Ok(()),
        _ => Err(disk::CHANGED.to_string()),
    }
}

/// Splits `items` into those that are still what the scan said and those that are not.
fn recheck_all(
    root: &Path,
    days: u32,
    items: Vec<Finding>,
) -> (Vec<Finding>, Vec<(Finding, String)>) {
    let policy = Policy::system(&[root.to_path_buf()]);
    let running = running_now();
    let root_ok = root_now(root);
    let (mut kept, mut refused) = (Vec::new(), Vec::new());
    for f in items {
        let verdict = root_ok.clone().and_then(|()| {
            disk::recheck(
                &f,
                &disk::Context {
                    root,
                    policy: &policy,
                    now: now(),
                    min_age_days: days,
                    running: running.as_ref(),
                },
            )
        });
        match verdict {
            Ok(()) => kept.push(f),
            Err(reason) => refused.push((f, reason)),
        }
    }
    (kept, refused)
}

#[tauri::command]
pub async fn cmd_downloads_preview(
    scan_id: u64,
    paths: Vec<String>,
    mode: CleanupMode,
    downloads: State<'_, DownloadsState>,
) -> Result<CleanupPlan, String> {
    if mode == CleanupMode::EmptyRecycleBin {
        return Err("[[errors.downloads.nothing]]".into());
    }
    let (root, days, items) = chosen(&downloads, scan_id, &paths)?;
    let (plan, kept) = tauri::async_runtime::spawn_blocking(move || {
        let (kept, refused) = recheck_all(&root, days, items);
        let mut plan = build_cleanup_plan(PreviewCleanupRequest {
            targets: kept
                .iter()
                .map(|f| CleanupTargetInput {
                    path: f.path.to_string_lossy().into_owned(),
                    category: f.group.category().to_string(),
                    is_temp_dir_contents: false,
                })
                .collect(),
            mode,
        });
        plan.blocked_items
            .extend(refused.into_iter().map(|(f, reason)| BlockedItem {
                path: f.path.to_string_lossy().into_owned(),
                reason,
            }));
        (plan, kept)
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut plans = lock(&downloads.plans);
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

/// Deletes what is left of the plan after asking the disk, and the processes, again about every
/// file.
#[tauri::command]
pub async fn cmd_downloads_execute(
    plan_id: String,
    confirmed_permanent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    downloads: State<'_, DownloadsState>,
) -> Result<CleanupResult, String> {
    let _cleaning = begin_cleaning(&app)?;
    let (plan, items) = lock(&downloads.plans)
        .remove(&plan_id)
        .ok_or_else(|| "[[errors.cleanup.planExpired]]".to_string())?;
    if plan.mode == CleanupMode::Permanent && !confirmed_permanent {
        return Err("[[errors.cleanup.permanentNeedsConfirmation]]".to_string());
    }
    let (root, days) = lock(&downloads.session)
        .as_ref()
        .map(|s| (s.root.clone(), s.min_age_days))
        .ok_or_else(|| "[[errors.downloads.expired]]".to_string())?;
    let planned: HashSet<String> = plan.items.iter().map(|i| i.path.clone()).collect();
    let items: Vec<Finding> = items
        .into_iter()
        .filter(|f| planned.contains(f.path.to_string_lossy().as_ref()))
        .collect();
    let (kept, refused) =
        tauri::async_runtime::spawn_blocking(move || recheck_all(&root, days, items))
            .await
            .map_err(|e| crate::msg!("errors.cleanup.run", e = e))?;
    let approved: Vec<PathBuf> = kept.into_iter().map(|f| f.path).collect();

    let mode_name = format!("{:?}", plan.mode).to_ascii_lowercase();
    for (f, reason) in &refused {
        log_refused(
            &plan_id,
            &f.path.to_string_lossy(),
            f.group.category(),
            &mode_name,
            reason,
        );
    }
    let remaining = restrict(&plan, &approved);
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
    result.failed_count += refused.len();
    result
        .outcomes
        .extend(refused.into_iter().map(|(f, reason)| CleanupItemOutcome {
            path: f.path.to_string_lossy().into_owned(),
            bytes: 0,
            status: "blocked".to_string(),
            detail: Some(reason),
        }));
    // What is gone leaves the results; the rest stays where it was.
    let gone: HashSet<PathBuf> = approved
        .into_iter()
        .filter(|p| std::fs::symlink_metadata(p).is_err())
        .collect();
    if let Some(session) = lock(&downloads.session).as_mut() {
        session.findings.retain(|f| !gone.contains(&f.path));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(name: &str, group: Group) -> Finding {
        Finding {
            path: PathBuf::from(format!(r"D:\Descargas\{name}")),
            group,
            size: 1,
            modified_ts: 1,
            level: SafetyLevel::Revisar,
            installed: false,
            extracted: false,
        }
    }

    #[test]
    fn an_unfinished_download_cannot_be_chosen_with_its_browser_open_or_unknown() {
        let f = finding("a.crdownload", Group::Incomplete);
        let open: HashSet<String> = ["chrome.exe".to_string()].into();
        let closed: HashSet<String> = ["notepad.exe".to_string()].into();
        assert!(!deletable(&f, Some(&open)));
        assert!(!deletable(&f, None));
        assert!(deletable(&f, Some(&closed)));
        assert!(deletable(&finding("a.iso", Group::DiskImage), None));
    }

    #[test]
    fn what_is_chosen_must_come_from_the_last_scan() {
        let state = DownloadsState::default();
        let f = finding("a.zip", Group::Archive);
        *lock(&state.session) = Some(Session {
            id: 3,
            min_age_days: 30,
            root: PathBuf::from(r"D:\Descargas"),
            findings: vec![f.clone()],
        });
        let p = f.path.to_string_lossy().into_owned();
        assert_eq!(
            chosen(&state, 3, std::slice::from_ref(&p)).unwrap().2.len(),
            1
        );
        assert!(
            chosen(&state, 2, std::slice::from_ref(&p)).is_err(),
            "another scan"
        );
        assert!(chosen(&state, 3, &[r"D:\Descargas\other.zip".to_string()]).is_err());
        assert!(chosen(&state, 3, &[]).is_err());
    }
}

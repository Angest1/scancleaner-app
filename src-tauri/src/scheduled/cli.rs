//! `--scheduled-clean`: a run without window, at background priority.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, PROCESS_MODE_BACKGROUND_BEGIN,
};

use crate::dev_cleaner::process::SystemCommandRunner;
use crate::dev_cleaner::resolver::expand_env_vars;
use crate::dev_cleaner::scan_dev_cleanup_from_trees;
use crate::dev_cleaner::schema::{DevCleanerConfig, DevScanReport};
use crate::diagnostics;
use crate::elevation::is_elevated;
use crate::gaming::activity::{GameAwareRunner, WinActivity};
use crate::gaming::steam::steam_root;
use crate::index::snapshot::{default_snapshot_path, load_volume_snapshot, save_volume_snapshot};
use crate::index::usn::{
    sync_tree_with_usn, RealFileMetaLookup, UsnJournalReader, UsnSyncOutcome, WinUsnJournalReader,
};
use crate::index::{default_app_local_dir, default_index_dir};
use crate::protection::user_protection_config_path;
use crate::reconcile::queue::{
    ReconcileOrigin, ReconcilePriority, ReconcileRequest, ReconciliationQueue,
};
use crate::reconcile::triggers::WinDiskSpaceProvider;
use crate::scanner::derived::{volume_root_of_path, DerivedBuildContext};
use crate::scanner::drives::{list_drives, DriveInfo, DriveKind};
use crate::scanner::fallback_walk::reconcile_subtree_fallback;
use crate::scanner::is_volume_root;
use crate::scanner::model::{FileSystemType, ScanTree};
use crate::service::client::{ping_service, ServiceUsnJournalReader};
use crate::service::security::current_user_sid_string;
use crate::storage::logs_dir;

use super::delegate::{run_or_delegate, WinLink};
use super::evaluate::{file_in_use, DriveSpace, EvalDeps, FsView, IndexView};
use super::history::{append_run, runs_dir};
use super::profile::{check_user_protection_file, CleanProfile, ScheduledConfig};
use super::recycle::ShellRecycleBin;
use super::retry;
use super::rules::{RunMode, ScheduledCatalog};
use super::runner::{
    run_profile, CachedProcessRunner, PipelineExecutor, RunDeps, RunOutcome, RunSummary,
};
use super::stop::{RuntimeProbe, StopGuard, StopReason, WinProbe};
use super::tasks_com::ComTaskBackend;
use super::toast;

fn fixed_drive_infos() -> Vec<DriveInfo> {
    list_drives(false)
        .into_iter()
        .filter(|d| d.available && d.kind == DriveKind::Fixed)
        .collect()
}

pub fn fixed_drives() -> Vec<DriveSpace> {
    fixed_drive_infos()
        .into_iter()
        .map(|d| DriveSpace {
            root: d.root_path,
            total: d.total_bytes,
            free: d.free_bytes,
        })
        .collect()
}

/// Folders whose index must be current before evaluating the profile.
pub fn profile_paths(profile: &CleanProfile, catalog: &ScheduledCatalog) -> Vec<PathBuf> {
    profile
        .reglas
        .iter()
        .filter_map(|r| catalog.get(&r.rule_id))
        .flat_map(|r| r.ubicacion.env_fallback.iter().chain(&r.rutas_afectadas))
        .filter_map(|t| expand_env_vars(t))
        .filter(|p| p.is_dir() && !is_volume_root(p))
        .collect()
}

/// Loads the saved index and applies the changes since: the USN journal, or the profile's own
/// folders when the journal is not available.
/// Also says, for each tree and in the same order, whether it is up to date.
pub(crate) fn load_index(
    profile: &CleanProfile,
    catalog: &ScheduledCatalog,
) -> (Vec<ScanTree>, Vec<bool>) {
    let ctx = DerivedBuildContext::load_default();
    let paths = profile_paths(profile, catalog);
    let elevated = is_elevated();
    let service = !elevated && ping_service();
    let mut trees = Vec::new();
    let mut up_to_date = Vec::new();
    for d in fixed_drive_infos() {
        if !profile.applies_to_drive(&d.root_path) {
            continue;
        }
        let path = default_snapshot_path(&d.root_path, d.volume_serial);
        let Ok((mut tree, _)) = load_volume_snapshot(&path, Some(d.volume_serial)) else {
            continue;
        };
        let current = tree.fs_type == FileSystemType::Ntfs && (elevated || service) && {
            let reader: Box<dyn UsnJournalReader> = if elevated {
                Box::new(WinUsnJournalReader)
            } else {
                Box::new(ServiceUsnJournalReader)
            };
            matches!(
                sync_tree_with_usn(&mut tree, reader.as_ref(), &RealFileMetaLookup, &ctx),
                UsnSyncOutcome::UpToDate { .. }
            )
        };
        if !current {
            for p in paths.iter().filter(|p| on_drive(p, &d.root_path)) {
                reconcile_subtree_fallback(&mut tree, p, &ctx);
            }
        }
        trees.push(tree);
        up_to_date.push(current);
    }
    (trees, up_to_date)
}

fn on_drive(path: &Path, root: &str) -> bool {
    volume_root_of_path(path).is_some_and(|v| v.eq_ignore_ascii_case(root))
}

/// Requests that bring the index up to date with what a run touched.
pub fn reconcile_requests(summary: &RunSummary) -> Vec<ReconcileRequest> {
    let mut by_volume: std::collections::BTreeMap<String, Vec<PathBuf>> =
        std::collections::BTreeMap::new();
    for p in &summary.touched_paths {
        if let Some(v) = volume_root_of_path(p) {
            by_volume.entry(v).or_default().push(p.clone());
        }
    }
    by_volume
        .into_iter()
        .map(|(volume, mut paths)| {
            paths.sort();
            paths.dedup();
            ReconcileRequest {
                volume,
                paths,
                origin: ReconcileOrigin::UserDeletion,
                priority: ReconcilePriority::High,
            }
        })
        .collect()
}

fn save_index(mut trees: Vec<ScanTree>, summary: &RunSummary) {
    let mut queue = ReconciliationQueue::new(Duration::ZERO, default_app_local_dir());
    for req in reconcile_requests(summary) {
        queue.enqueue(req, Instant::now());
    }
    let ctx = DerivedBuildContext::load_default();
    for batch in queue.flush_all_ready() {
        for tree in trees.iter_mut() {
            if !tree
                .root_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&batch.volume)
            {
                continue;
            }
            for p in batch.paths.iter().filter(|p| !is_volume_root(p)) {
                reconcile_subtree_fallback(tree, p, &ctx);
            }
        }
    }
    for tree in &trees {
        let _ = save_volume_snapshot(tree, &default_index_dir());
    }
}

pub struct LocalRun<'a> {
    pub catalog: &'a ScheduledCatalog,
    pub view: &'a dyn FsView,
    pub report: &'a dyn Fn(&DevCleanerConfig) -> Result<DevScanReport, String>,
    pub attended: bool,
    pub on_progress: &'a dyn Fn(usize, usize),
}

/// Real dependencies around [`run_profile`]; shared by the app and the headless process.
pub fn run_local(profile: &CleanProfile, run_id: &str, local: &LocalRun) -> RunSummary {
    if let Err(e) = check_user_protection_file(&user_protection_config_path()) {
        return RunSummary::new(profile, RunMode::User, run_id).finish(RunOutcome::Error, Some(e));
    }
    let system = SystemCommandRunner;
    let game_aware = GameAwareRunner {
        inner: &system,
        probe: &WinActivity,
    };
    let runner = CachedProcessRunner::new(&game_aware);
    let executor = PipelineExecutor {
        catalog: local.catalog,
        runner: &runner,
        log_dir: logs_dir(),
    };
    let probe = WinProbe::default();
    let deps = RunDeps {
        eval: EvalDeps {
            catalog: local.catalog,
            view: local.view,
            dev_config: DevCleanerConfig::load(),
            report: local.report,
            runner: &runner,
            recycle: &ShellRecycleBin,
            expand: &expand_env_vars,
            drives: fixed_drives(),
            steam_root: steam_root(),
            now_ts: chrono::Utc::now().timestamp(),
        },
        executor: &executor,
        space: &WinDiskSpaceProvider,
        probe: &probe,
        in_use: &file_in_use,
        log_dir: logs_dir(),
        attended: local.attended,
        on_progress: local.on_progress,
    };
    run_profile(profile, RunMode::User, &deps, run_id)
}

/// Saves the summary and notifies.
pub fn conclude(profile: &CleanProfile, summary: &RunSummary) {
    if let Err(e) = append_run(&runs_dir(), summary) {
        diagnostics::log_warn(&format!("Could not save the scheduled run: {e}"));
    }
    toast::notify_run(&profile.notificacion, summary);
}

pub(crate) fn run_headless(profile: &CleanProfile, catalog: &ScheduledCatalog) -> RunOutcome {
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), PROCESS_MODE_BACKGROUND_BEGIN);
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    // Wait first: the index must be read when the run starts, not minutes earlier.
    let probe = WinProbe::default();
    let summary = match StopGuard::new(&profile.condiciones, &probe, false).wait_until_ready() {
        Err(reason) => RunSummary::new(profile, RunMode::User, &run_id).finish(
            RunOutcome::not_started(reason),
            Some(reason.message().to_string()),
        ),
        Ok(()) => {
            let (trees, up_to_date) = load_index(profile, catalog);
            crate::history::hooks::before_headless_clean(&trees, &up_to_date);
            let summary = {
                let refs: Vec<&ScanTree> = trees.iter().collect();
                let view = IndexView {
                    trees: refs.clone(),
                };
                run_local(
                    profile,
                    &run_id,
                    &LocalRun {
                        catalog,
                        view: &view,
                        report: &|cfg| scan_dev_cleanup_from_trees(cfg, &refs),
                        attended: false,
                        on_progress: &|_, _| {},
                    },
                )
            };
            save_index(trees, &summary);
            summary
        }
    };
    conclude(profile, &summary);
    summary.outcome
}

/// Leaves the retry task as the outcome asks. Never changes the outcome.
fn arrange_retry(profile: &CleanProfile, outcome: RunOutcome, attempt: u8) {
    let arranged = std::env::current_exe()
        .map_err(|e| e.to_string())
        .and_then(|exe| {
            let owner = retry::Owner {
                exe: &exe,
                user_sid: &current_user_sid_string()?,
            };
            let now = chrono::Local::now().naive_local();
            retry::after_run(profile, outcome, attempt, &owner, &ComTaskBackend, now)
        });
    match arranged {
        Ok(Some(n)) => diagnostics::log_info(&format!(
            "Scheduled cleanup postponed by a game: retry {n} registered."
        )),
        Ok(None) => {}
        Err(e) => diagnostics::log_warn(&format!("Could not prepare the retry: {e}")),
    }
}

/// Entry point of `--scheduled-clean --profile <id> [--retry <n>]`; returns the process exit code.
pub fn scheduled_clean(profile_id: &str, attempt: u8) -> i32 {
    let (config, catalog) = match (ScheduledConfig::load(), ScheduledCatalog::load()) {
        (Ok(c), Ok(k)) => (c, k),
        (Err(e), _) | (_, Err(e)) => {
            diagnostics::log_error(&format!("Scheduled cleanup: {e}"));
            return RunOutcome::Error.exit_code();
        }
    };
    let Some(profile) = config
        .profile(profile_id)
        .filter(|p| config.enabled && p.activo && !p.pausado)
    else {
        diagnostics::log_info("Scheduled cleanup: inactive profile.");
        return RunOutcome::Omitida.exit_code();
    };
    let max_wait = Duration::from_secs(u64::from(profile.condiciones.limite_min) * 60);
    let without_running = |outcome, reason| {
        let run_id = uuid::Uuid::new_v4().to_string();
        let s = RunSummary::new(profile, RunMode::User, &run_id).finish(outcome, Some(reason));
        conclude(profile, &s);
        s.outcome
    };
    // Before anything heavy: neither the index is read nor the open app is asked to run.
    let outcome = if WinProbe::default().game_running() {
        without_running(
            RunOutcome::Pospuesta,
            StopReason::Game.message().to_string(),
        )
    } else {
        let link = WinLink::default();
        run_or_delegate(&link, profile_id, max_wait, || {
            run_headless(profile, &catalog)
        })
        .unwrap_or_else(|e| without_running(RunOutcome::Error, e))
    };
    arrange_retry(profile, outcome, attempt);
    toast::flush();
    outcome.exit_code()
}

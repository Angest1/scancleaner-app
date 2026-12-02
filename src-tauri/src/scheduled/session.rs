//! Scheduled cleanup inside the open app: runs, delegated requests and self-repair at startup.

use chrono::Utc;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tauri::{Emitter, Manager};

use crate::background::{self, Background};
use crate::dev_cleaner::resolver::expand_env_vars;
use crate::dev_cleaner::scan_dev_cleanup_from_trees;
use crate::dev_cleaner::schema::{DevCleanerConfig, DevScanReport};
use crate::diagnostics;
use crate::elevation::is_elevated;
use crate::gaming::activity::{GameAwareRunner, WinActivity};
use crate::gaming::steam::steam_root;
use crate::reconcile::queue::{BackgroundIoGuard, ReconcilePriority};
use crate::scanner::model::ScanTree;
use crate::service::security::current_user_sid_string;
use crate::startup::{check_folder, OPEN_PAGES};
use crate::state::{AppState, VolumeSlot};

use super::activation;
use super::cli::{conclude, fixed_drives, reconcile_requests, run_local, LocalRun};
use super::delegate::{serve, AppRequest, AppResponse, RunLock, USER_LOCK};
use super::evaluate::{evaluate_profile, EvalDeps, Evaluation, FsEntry, FsView, IndexView};
use super::profile::{CleanProfile, ScheduledConfig};
use super::recycle::ShellRecycleBin;
use super::rules::{RunMode, ScheduledCatalog};
use super::runner::RunOutcome;
use super::tasks::{sync_tasks, SyncReport};
use super::tasks_com::ComTaskBackend;

/// Managed by Tauri next to `AppState`.
#[derive(Default)]
pub struct ScheduledState {
    /// `None` while the run is in progress.
    runs: Mutex<HashMap<String, Option<RunOutcome>>>,
    /// Run to show, requested by a toast before the window was ready.
    pub pending_open: Mutex<Option<String>>,
    pub repair_warnings: Mutex<Vec<String>>,
    /// Serializes read-modify-write of the configuration.
    pub config_lock: Mutex<()>,
}

/// Reads the live index, locking each volume only while it is listed.
struct SlotView(Vec<Arc<RwLock<VolumeSlot>>>);

impl FsView for SlotView {
    fn list(&self, dir: &Path) -> Option<Vec<FsEntry>> {
        for slot in &self.0 {
            if let Ok(g) = slot.read() {
                if dir.starts_with(&g.tree.root_path) {
                    return IndexView {
                        trees: vec![&g.tree],
                    }
                    .list(dir);
                }
            }
        }
        super::evaluate::DiskView.list(dir)
    }
}

fn report_from_slots(
    slots: &[Arc<RwLock<VolumeSlot>>],
    config: &DevCleanerConfig,
) -> Result<DevScanReport, String> {
    let guards: Vec<_> = slots.iter().filter_map(|s| s.read().ok()).collect();
    let refs: Vec<&ScanTree> = guards.iter().map(|g| &g.tree).collect();
    scan_dev_cleanup_from_trees(config, &refs)
}

/// Same evaluation a run does, on the live index.
pub fn preview(app: &tauri::AppHandle, profile: &CleanProfile) -> Result<Evaluation, String> {
    let catalog = ScheduledCatalog::load()?;
    let slots = app.state::<AppState>().all_available_volume_slots();
    let view = SlotView(slots.clone());
    let runner = GameAwareRunner {
        inner: &crate::dev_cleaner::process::SystemCommandRunner,
        probe: &WinActivity,
    };
    let deps = EvalDeps {
        catalog: &catalog,
        view: &view,
        dev_config: DevCleanerConfig::load(),
        report: &|cfg| report_from_slots(&slots, cfg),
        runner: &runner,
        recycle: &ShellRecycleBin,
        expand: &expand_env_vars,
        drives: fixed_drives(),
        steam_root: steam_root(),
        now_ts: Utc::now().timestamp(),
    };
    Ok(evaluate_profile(profile, RunMode::User, &deps))
}

/// What can be recovered according to the live index.
pub fn dev_report(app: &tauri::AppHandle) -> Result<DevScanReport, String> {
    let slots = app.state::<AppState>().all_available_volume_slots();
    report_from_slots(&slots, &DevCleanerConfig::load())
}

fn set_syncing(app: &tauri::AppHandle, syncing: bool) {
    let state = app.state::<AppState>();
    let dto = state.sync_status.lock().ok().map(|mut st| {
        st.syncing = syncing;
        if syncing {
            st.last_origin = Some("scheduledclean".to_string());
        } else {
            st.last_synced_ts = Some(Utc::now().timestamp());
        }
        st.clone()
    });
    let _ = app.emit("sync-status-changed", dto);
}

/// Starts a run in the background. `Ok(None)` if another one is in progress.
pub fn start_run(
    app: &tauri::AppHandle,
    profile_id: &str,
    attended: bool,
) -> Result<Option<String>, String> {
    let config = ScheduledConfig::load()?;
    let profile = config
        .profile(profile_id)
        .filter(|p| attended || (config.enabled && p.activo && !p.pausado))
        .cloned()
        .ok_or("[[errors.scheduled.profileInactive]]")?;
    start_profile_run(app, profile, ScheduledCatalog::load()?, attended)
}

pub fn start_profile_run(
    app: &tauri::AppHandle,
    profile: CleanProfile,
    catalog: ScheduledCatalog,
    attended: bool,
) -> Result<Option<String>, String> {
    let background = app.state::<Background>();
    let cleaning = background.activity.begin();
    if background.lifecycle.leaving() {
        return Ok(None);
    }
    let Some(lock) = RunLock::acquire(USER_LOCK) else {
        return Ok(None);
    };
    let run_id = uuid::Uuid::new_v4().to_string();
    let state = app.state::<ScheduledState>();
    if let Ok(mut runs) = state.runs.lock() {
        runs.insert(run_id.clone(), None);
    }
    let app = app.clone();
    let id = run_id.clone();
    std::thread::Builder::new()
        .name("scheduled-clean".to_string())
        .spawn(move || {
            let _lock = lock;
            background::index::ensure(&app);
            let _bg = BackgroundIoGuard::enter_if_low_priority(ReconcilePriority::Low);
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_in_app(&app, &profile, &catalog, &id, attended, &cleaning)
            }))
            .unwrap_or(RunOutcome::Error);
            set_syncing(&app, false);
            if let Ok(mut runs) = app.state::<ScheduledState>().runs.lock() {
                runs.insert(id.clone(), Some(outcome));
            }
            let _ = app.emit("scheduled-run-finished", &id);
        })
        .map_err(|e| e.to_string())?;
    Ok(Some(run_id))
}

fn run_in_app(
    app: &tauri::AppHandle,
    profile: &CleanProfile,
    catalog: &ScheduledCatalog,
    run_id: &str,
    attended: bool,
    cleaning: &background::activity::CleaningGuard,
) -> RunOutcome {
    set_syncing(app, true);
    let state = app.state::<AppState>();
    let slots = state.all_available_volume_slots();
    crate::history::hooks::before_clean_slots(&slots);
    let view = SlotView(slots.clone());
    let progress_app = app.clone();
    let on_progress = move |done: usize, total: usize| {
        cleaning.progress(done, total);
        if done.is_multiple_of(25) {
            // The reconcile worker may have cleared the flag meanwhile.
            set_syncing(&progress_app, true);
            let _ = progress_app.emit("scheduled-run-progress", (done, total));
        }
    };
    let summary = run_local(
        profile,
        run_id,
        &LocalRun {
            catalog,
            view: &view,
            report: &|cfg| report_from_slots(&slots, cfg),
            attended,
            on_progress: &on_progress,
        },
    );
    if let Ok(mut q) = state.reconcile_queue.lock() {
        for req in reconcile_requests(&summary) {
            q.enqueue(req, Instant::now());
        }
    }
    conclude(profile, &summary);
    summary.outcome
}

pub fn open_run(app: &tauri::AppHandle, run_id: &str) {
    if let Ok(mut pending) = app.state::<ScheduledState>().pending_open.lock() {
        *pending = Some(run_id.to_string());
    }
    background::show_window(app);
    let _ = app.emit("open-cleanup-run", run_id);
}

fn answer(app: &tauri::AppHandle, req: AppRequest) -> AppResponse {
    match req {
        AppRequest::RunProfile { profile_id } => match start_run(app, &profile_id, false) {
            Ok(Some(run_id)) => {
                app.state::<Background>().exit.delegated(&run_id);
                AppResponse::Accepted { run_id }
            }
            Ok(None) => AppResponse::Busy,
            Err(message) => AppResponse::Error { message },
        },
        AppRequest::RunStatus { run_id } => {
            let state = app.state::<ScheduledState>();
            let found = state.runs.lock().ok().and_then(|r| r.get(&run_id).copied());
            match found {
                Some(Some(outcome)) => {
                    app.state::<Background>().exit.delivered(&run_id);
                    AppResponse::Finished { outcome }
                }
                Some(None) => AppResponse::Running,
                None => AppResponse::Error {
                    message: "[[errors.scheduled.unknownRun]]".to_string(),
                },
            }
        }
        AppRequest::OpenRun { run_id } => {
            if uuid::Uuid::parse_str(&run_id).is_err() {
                return AppResponse::Error {
                    message: "[[errors.scheduled.unknownRun]]".to_string(),
                };
            }
            open_run(app, &run_id);
            AppResponse::Ok
        }
        AppRequest::ConfigChanged => {
            let _ = app.emit("scheduled-config-changed", ());
            AppResponse::Ok
        }
        // The caller keeps trying until it can start by itself.
        AppRequest::Show | AppRequest::OpenPage { .. } | AppRequest::OpenFolder { .. }
            if app.state::<Background>().lifecycle.gone() =>
        {
            AppResponse::Busy
        }
        AppRequest::Show => {
            background::show_window(app);
            AppResponse::Ok
        }
        AppRequest::OpenPage { page } => {
            if !OPEN_PAGES.contains(&page.as_str()) {
                return AppResponse::Error {
                    message: "[[errors.scheduled.unknownPage]]".to_string(),
                };
            }
            background::open_page(app, &page);
            AppResponse::Ok
        }
        AppRequest::OpenFolder { folder } => match check_folder(&folder) {
            Some(folder) => {
                background::open_folder(app, folder);
                AppResponse::Ok
            }
            None => AppResponse::Error {
                message: "[[errors.delegate.invalidRequest]]".to_string(),
            },
        },
        AppRequest::QuickClean { token } => {
            match background::quick_clean::start_from_toast(app, &token) {
                Ok(()) => AppResponse::Ok,
                Err(message) => AppResponse::Error { message },
            }
        }
    }
}

pub fn sync_now(config: &ScheduledConfig, force: bool) -> Result<SyncReport, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    sync_tasks(
        config,
        &ScheduledCatalog::load()?,
        &exe,
        &current_user_sid_string()?,
        &ComTaskBackend,
        force,
    )
}

/// Repairs the tasks in the background and starts listening to other instances.
pub fn start(app: &tauri::AppHandle) {
    if !is_elevated() {
        let served = app.clone();
        if let Err(e) = serve(move |req| answer(&served, req)) {
            diagnostics::log_warn(&format!("Delegation between instances not available: {e}"));
        }
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("scheduled-repair".to_string())
        .spawn(move || {
            let state = app.state::<ScheduledState>();
            let outcome = {
                let _guard = state.config_lock.lock();
                ScheduledConfig::load().and_then(|c| {
                    if c.enabled {
                        let _ = activation::register();
                    }
                    sync_now(&c, false)
                })
            };
            let warnings = match outcome {
                Ok(r) => r.warnings,
                Err(e) => vec![e],
            };
            for w in &warnings {
                diagnostics::log_warn(w);
            }
            if let Ok(mut stored) = state.repair_warnings.lock() {
                *stored = warnings;
            }
            let _ = app.emit("scheduled-config-changed", ());
        });
}

/// A toast was clicked: show it in the open app, or let this process become the app.
pub fn hand_over_run(run_id: &str) -> bool {
    super::delegate::app_is_open()
        && matches!(
            super::delegate::send_to_app(&AppRequest::OpenRun {
                run_id: run_id.to_string()
            }),
            Ok(AppResponse::Ok)
        )
}

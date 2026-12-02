use chrono::Utc;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::window::Color;
use tauri::{Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_VALUE_TYPE,
};

use crate::background::instance::{self, acquire, Launch, WinGate};
use crate::background::Background;
use crate::elevation::is_elevated;
use crate::index::default_index_dir;
use crate::index::snapshot::{default_snapshot_path, load_volume_snapshot, save_volume_snapshot};
use crate::index::usn::{
    sync_tree_with_usn, RealFileMetaLookup, UsnJournalReader, UsnSyncOutcome, WinUsnJournalReader,
};
use crate::reconcile::queue::{
    BackgroundIoGuard, ReconcileOrigin, ReconcilePriority, ReconcileRequest,
};
use crate::reconcile::triggers::{evaluate_free_space_drift, WinDiskSpaceProvider};
use crate::scanner::derived::{normalize_volume_key, DerivedBuildContext};
use crate::scanner::drives::{list_drives, DriveKind};
use crate::scanner::fallback_walk::{reconcile_subtree_fallback, reconcile_watcher_path};
use crate::scanner::model::FileSystemType;
use crate::scanner::{scan_directory_with_options, ScanOptions};
use crate::service::client::{ping_service, ServiceUsnJournalReader};
use crate::settings::AppSettings;
use crate::startup::{parse_startup_args, StartupMode};
use crate::state::AppState;
use crate::storage::{default_db_path, Storage};

use crate::scheduled::delegate::{app_is_open, AppRequest};
use crate::{background, commands, diagnostics, history, i18n, scheduled, service};

/// Title of the versions without tray: a second launch still looks for their window.
const LEGACY_WINDOW_TITLE: &str = "ScanCleaner — Analizador y Limpiador de Discos";

/// Detects Windows system light/dark theme from registry so the hidden WebView2 window
/// initializes with the exact theme canvas color (`#f4f3fb` light / `#0a0c13` dark) — zero white flash.
fn initial_window_bg_color() -> Color {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut hkey = HKEY::default();
    let mut is_light = true;

    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    }
    .is_ok()
    {
        let mut reg_type = REG_VALUE_TYPE(0);
        let mut val = 1u32;
        let mut len = std::mem::size_of::<u32>() as u32;
        if unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut reg_type),
                Some((&mut val as *mut u32).cast::<u8>()),
                Some(&mut len),
            )
        }
        .is_ok()
            && reg_type == REG_DWORD
        {
            is_light = val != 0;
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
    }

    if is_light {
        Color(0xf4, 0xf3, 0xfb, 0xff)
    } else {
        Color(0x0a, 0x0c, 0x13, 0xff)
    }
}

fn webview_data_dir(fallback_per_pid: bool) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("ScanCleaner");

    let folder_name = if fallback_per_pid {
        format!("webview2-{}", std::process::id())
    } else if is_elevated() {
        "webview2-elevated".to_string()
    } else {
        "webview2".to_string()
    };

    let dir = base.join(folder_name);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn build_main_window(app: &tauri::AppHandle, data_dir: PathBuf) -> tauri::Result<()> {
    // Created HIDDEN (`visible(false)`) with exact theme background color to prevent any white flash!
    // Shown via `cmd_show_main_window` once the first screen paints.
    WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
        .title(crate::t!("app.windowTitle"))
        .inner_size(1240.0, 820.0)
        .min_inner_size(980.0, 660.0)
        .center()
        .visible(false)
        .background_color(initial_window_bg_color())
        .data_directory(data_dir)
        .build()?;
    Ok(())
}

/// Creates the window. On Windows, outside the main thread once the event loop runs.
pub(crate) fn open_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    if build_main_window(app, webview_data_dir(false)).is_ok() {
        return Ok(());
    }
    build_main_window(app, webview_data_dir(true))
}

/// Spawns the central background reconciliation worker + 60s free-space drift & volume hotplug monitor.
/// Emits batched UI updates at most 4 Hz (`>= 250ms` between emits).
fn start_background_sync_workers(app_handle: tauri::AppHandle) {
    let handle_recon = app_handle.clone();
    std::thread::Builder::new()
        .name("reconcile-worker".to_string())
        .spawn(move || {
            let mut last_ui_emit = Instant::now() - Duration::from_secs(1);
            let mut last_snap_save: std::collections::HashMap<String, Instant> =
                std::collections::HashMap::new();
            let mut pending_emit = false;
            let meta_lookup = RealFileMetaLookup;

            loop {
                std::thread::sleep(Duration::from_millis(80));
                let state = handle_recon.state::<AppState>();
                let Some(_work) = handle_recon.state::<Background>().index.work() else {
                    continue;
                };
                let waiting = state
                    .reconcile_queue
                    .lock()
                    .is_ok_and(|q| q.pending_count() > 0);
                let in_game = waiting && background::game_watch::quiet(&handle_recon);
                let (batch_opt, remaining) = state
                    .reconcile_queue
                    .lock()
                    .ok()
                    .map(|mut q| {
                        let b = if in_game {
                            q.pop_urgent(Instant::now())
                        } else {
                            q.pop_ready(Instant::now())
                        };
                        let rem = q.pending_count();
                        (b, rem)
                    })
                    .unwrap_or((None, 0));

                if let Some(batch) = batch_opt {
                    let is_user_or_drift = batch.priority != ReconcilePriority::Low;
                    if is_user_or_drift {
                        if let Ok(mut st) = state.sync_status.lock() {
                            st.syncing = true;
                            st.pending_batches = remaining;
                            st.last_origin = batch
                                .origins
                                .first()
                                .map(|o| format!("{o:?}").to_ascii_lowercase());
                        }
                        let _ = handle_recon.emit(
                            "sync-status-changed",
                            state.sync_status.lock().map(|g| g.clone()).ok(),
                        );
                    }

                    // Enter low-priority I/O mode for Medium/Low background batches
                    let _io_guard = BackgroundIoGuard::enter_if_low_priority(batch.priority);
                    let ctx = DerivedBuildContext::load_default();
                    let use_service = !is_elevated() && ping_service();

                    let mut ok = true;
                    let mut needs_parallel_full_rescan = false;
                    let mut mutated = false;

                    if let Some(slot) = state.get_volume_slot(Some(&batch.volume)) {
                        let should_save = {
                            if let Ok(mut g) = slot.write() {
                                // Try USN first for NTFS WindowFocus / UsnJournal / Drift events
                                let usn_eligible = g.tree.fs_type == FileSystemType::Ntfs
                                    && (is_elevated() || use_service)
                                    && batch.origins.iter().all(|o| {
                                        matches!(
                                            o,
                                            ReconcileOrigin::UsnJournal
                                                | ReconcileOrigin::WindowFocus
                                                | ReconcileOrigin::FreeSpaceDrift
                                        )
                                    });

                                let mut run_subtrees = !usn_eligible;
                                if usn_eligible {
                                    let reader: Box<dyn UsnJournalReader> = if is_elevated() {
                                        Box::new(WinUsnJournalReader)
                                    } else {
                                        Box::new(ServiceUsnJournalReader)
                                    };
                                    match sync_tree_with_usn(
                                        &mut g.tree,
                                        reader.as_ref(),
                                        &meta_lookup,
                                        &ctx,
                                    ) {
                                        UsnSyncOutcome::UpToDate { applied_events, .. } => {
                                            g.stale = false;
                                            mutated = applied_events > 0;
                                        }
                                        UsnSyncOutcome::NeedsFullRescan { reason } => {
                                            diagnostics::log_warn(&format!(
                                                "USN rescan needed on {}: {reason}",
                                                batch.volume
                                            ));
                                            needs_parallel_full_rescan = true;
                                            run_subtrees = false;
                                        }
                                        UsnSyncOutcome::Unavailable { .. } => {
                                            run_subtrees = false;
                                        }
                                    }
                                }

                                if run_subtrees {
                                    let watcher_only = batch
                                        .origins
                                        .iter()
                                        .all(|o| matches!(o, ReconcileOrigin::DirWatcher));
                                    for p in &batch.paths {
                                        // NEVER run single-threaded subtree fallback on a volume root (`C:\`)!
                                        if crate::scanner::is_volume_root(p) {
                                            if batch
                                                .origins
                                                .contains(&ReconcileOrigin::FreeSpaceDrift)
                                                || batch
                                                    .origins
                                                    .contains(&ReconcileOrigin::SystemFileAdjust)
                                            {
                                                needs_parallel_full_rescan = true;
                                            }
                                            continue;
                                        }
                                        let changed = if watcher_only {
                                            reconcile_watcher_path(&mut g.tree, p, &ctx)
                                        } else {
                                            reconcile_subtree_fallback(&mut g.tree, p, &ctx)
                                        };
                                        if changed {
                                            mutated = true;
                                        }
                                    }
                                }

                                // Persist snapshot immediately for High priority ops, or at most every 30s for Low background churn
                                mutated
                                    && !needs_parallel_full_rescan
                                    && (batch.priority == ReconcilePriority::High
                                        || last_snap_save
                                            .get(&batch.volume)
                                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(30)))
                            } else {
                                ok = false;
                                false
                            }
                        };

                        // Save snapshot under READ lock (NOT write lock!) so UI queries never stall
                        if should_save {
                            if let Ok(g) = slot.read() {
                                let _ = save_volume_snapshot(&g.tree, &default_index_dir());
                                last_snap_save.insert(batch.volume.clone(), Instant::now());
                            }
                        }
                    }

                    // Run any required full-volume rescan in parallel OUTSIDE the volume write lock
                    if needs_parallel_full_rescan {
                        let include_ads = state
                            .settings
                            .read()
                            .map(|s| s.include_ads)
                            .unwrap_or(false);
                        let cancel = Arc::new(AtomicBool::new(false));
                        let new_tree = scan_directory_with_options(
                            PathBuf::from(&batch.volume),
                            ScanOptions {
                                include_ads,
                                prefer_mft: true,
                            },
                            cancel,
                            |_| {},
                        );
                        if !new_tree.stats.cancelled {
                            let _ = save_volume_snapshot(&new_tree, &default_index_dir());
                            last_snap_save.insert(batch.volume.clone(), Instant::now());
                            state.insert_volume(new_tree, false);
                            mutated = true;
                        }
                    }

                    if ok {
                        let rem_after = state
                            .reconcile_queue
                            .lock()
                            .map(|mut q| {
                                q.clear_retry(&batch.volume);
                                q.pending_count()
                            })
                            .unwrap_or(0);
                        if let Ok(mut st) = state.sync_status.lock() {
                            st.syncing = false;
                            st.pending_batches = rem_after;
                            st.last_synced_ts = Some(Utc::now().timestamp());
                            if mutated {
                                st.revision += 1;
                            }
                        }
                        // Always emit `syncing: false` immediately so the topbar pill never gets stuck!
                        if is_user_or_drift || mutated {
                            let dto = state.sync_status.lock().map(|g| g.clone()).ok();
                            let _ = handle_recon.emit("sync-status-changed", dto);
                        }
                        if mutated {
                            pending_emit = true;
                        }
                    } else {
                        let rem_after = state
                            .reconcile_queue
                            .lock()
                            .map(|mut q| {
                                q.schedule_retry(batch.clone(), Instant::now());
                                q.pending_count()
                            })
                            .unwrap_or(0);
                        if let Ok(mut st) = state.sync_status.lock() {
                            st.syncing = false;
                            st.pending_batches = rem_after;
                            st.observations.push(format!(
                                "Reconciliation deferred on {} (automatic retry).",
                                batch.volume
                            ));
                            if st.observations.len() > 8 {
                                st.observations.remove(0);
                            }
                        }
                        let dto = state.sync_status.lock().map(|g| g.clone()).ok();
                        let _ = handle_recon.emit("sync-status-changed", dto);
                    }
                }

                // Coalesce UI tree refresh emissions to <= 4 Hz (every >= 250ms)
                if pending_emit && last_ui_emit.elapsed() >= Duration::from_millis(250) {
                    last_ui_emit = Instant::now();
                    pending_emit = false;
                    let _ = handle_recon.emit("sync-updated", "reconciled");
                }
            }
        })
        .ok();

    // Periodic 60s Free-Space Drift & Volume Arrival/Removal monitor
    // TODO: verificar integración nativa de WM_DEVICECHANGE vía subclassing directo del HWND de WebView2;
    // el monitor de volúmenes detecta llegadas/desconexiones de forma segura sin riesgo de conflicto de WndProc con tao/WebView2.
    let handle_monitor = app_handle;
    std::thread::Builder::new()
        .name("drift-and-device-monitor".to_string())
        .spawn(move || {
            let provider = WinDiskSpaceProvider;
            let mut known_drives: HashSet<String> = list_drives(false)
                .into_iter()
                .filter(|d| d.available)
                .map(|d| normalize_volume_key(&d.root_path))
                .collect();
            let mut last_drift_check = Instant::now();

            loop {
                std::thread::sleep(Duration::from_secs(4));
                let state = handle_monitor.state::<AppState>();

                // 1. Check drive arrival / removal
                let current_drives = list_drives(false);
                let current_set: HashSet<String> = current_drives
                    .iter()
                    .filter(|d| {
                        d.available
                            && matches!(
                                d.kind,
                                DriveKind::Fixed | DriveKind::Removable | DriveKind::RamDisk
                            )
                    })
                    .map(|d| normalize_volume_key(&d.root_path))
                    .collect();

                let mut drives_changed = false;
                for removed in known_drives.difference(&current_set) {
                    state.mark_volume_unavailable(removed);
                    drives_changed = true;
                }
                for arrived in current_set.difference(&known_drives) {
                    drives_changed = true;
                    // Loaded when the window opens.
                    if handle_monitor.state::<Background>().index.suspended() {
                        continue;
                    }
                    if let Some(dinfo) = current_drives
                        .iter()
                        .find(|d| normalize_volume_key(&d.root_path) == *arrived)
                    {
                        let snap_path =
                            default_snapshot_path(&dinfo.root_path, dinfo.volume_serial);
                        if let Ok((tree, _)) =
                            load_volume_snapshot(&snap_path, Some(dinfo.volume_serial))
                        {
                            state.insert_volume(tree, true);
                        } else {
                            let root = dinfo.root_path.clone();
                            let app_scan = handle_monitor.clone();
                            std::thread::spawn(move || {
                                let cancel = Arc::new(AtomicBool::new(false));
                                let tree = scan_directory_with_options(
                                    PathBuf::from(&root),
                                    ScanOptions::default(),
                                    cancel,
                                    |_| {},
                                );
                                if !tree.stats.cancelled {
                                    let _ = save_volume_snapshot(&tree, &default_index_dir());
                                    app_scan.state::<AppState>().insert_volume(tree, false);
                                    let _ = app_scan.emit("drives-changed", &root);
                                }
                            });
                        }
                    }
                }
                if drives_changed {
                    known_drives = current_set;
                    let _ = handle_monitor.emit("drives-changed", "device-change");
                }

                // 2. Every ~60s check free-space drift on every loaded volume
                if last_drift_check.elapsed() >= Duration::from_secs(60) {
                    last_drift_check = Instant::now();
                    background::alerts::check(&handle_monitor, &current_drives, &provider);
                    let (pct, min_gb) = state
                        .settings
                        .read()
                        .map(|s| (s.drift_threshold_percent, s.drift_threshold_gb))
                        .unwrap_or((1.0, 1));
                    let slots = state.all_available_volume_slots();
                    for slot in slots {
                        if let Ok(g) = slot.read() {
                            let vol = normalize_volume_key(&g.tree.root_path.to_string_lossy());
                            // Compare against real volume used bytes recorded at scan time so Access Denied
                            // folders (without admin) don't cause permanent false-positive drift every 60s!
                            let baseline_used = g
                                .real_used_at_scan_bytes
                                .unwrap_or(g.tree.stats.total_allocated_bytes);
                            if let Some(drift) = evaluate_free_space_drift(
                                &vol,
                                baseline_used,
                                &provider,
                                pct,
                                min_gb,
                            ) {
                                if drift.drifted {
                                    if let Ok(mut q) = state.reconcile_queue.lock() {
                                        q.enqueue(
                                            ReconcileRequest {
                                                volume: vol.clone(),
                                                paths: vec![PathBuf::from(&vol)],
                                                origin: ReconcileOrigin::FreeSpaceDrift,
                                                priority: ReconcilePriority::Medium,
                                            },
                                            Instant::now(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        })
        .ok();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A command line verb (`scan`, `duplicates`, `clean`, `--help`...) never opens the window.
    if let Some(code) = crate::cli::try_run(&args) {
        std::process::exit(code);
    }
    let mode = parse_startup_args(&args);
    i18n::set_language(&AppSettings::load().language);
    // Elevated actions come first: they must not write to the user's log folder.
    match &mode {
        StartupMode::ElevatedClean { profile_id, plan } => {
            let outcome = scheduled::elevated::run_elevated(profile_id, plan);
            scheduled::toast::flush();
            std::process::exit(outcome.exit_code())
        }
        StartupMode::RegisterElevatedTask { user_sid, spec } => {
            std::process::exit(scheduled::elevated::register_elevated(user_sid, spec))
        }
        StartupMode::DeleteElevatedTask { profile_id } => {
            std::process::exit(scheduled::elevated::delete_elevated(profile_id))
        }
        StartupMode::CreateRestorePoint => {
            std::process::exit(crate::apps::restore_point::create_elevated())
        }
        _ => {}
    }
    diagnostics::install_panic_hook();
    background::tray_owner::release_if_main_thread_panics();
    let mut open_run = None;
    let mut open_page = None;
    let mut open_folder = None;
    let startup = match mode {
        StartupMode::App(app_args) => app_args,
        StartupMode::ScheduledClean {
            profile_id,
            attempt,
        } => std::process::exit(scheduled::cli::scheduled_clean(&profile_id, attempt)),
        StartupMode::RemoveScheduledTasks => {
            std::process::exit(scheduled::activation::remove_all())
        }
        StartupMode::PauseScheduled { token } => {
            std::process::exit(scheduled::activation::pause_from_toast(&token))
        }
        StartupMode::OpenRun { run_id } => {
            if scheduled::session::hand_over_run(&run_id) {
                return;
            }
            open_run = Some(run_id);
            Default::default()
        }
        StartupMode::OpenPage { page } => {
            if app_is_open() && instance::send(&AppRequest::OpenPage { page: page.clone() }) {
                return;
            }
            open_page = Some(page);
            Default::default()
        }
        StartupMode::QuickClean { token } => {
            // Never starts anything by itself: only the app that showed the toast knows it.
            if app_is_open() && instance::send(&AppRequest::QuickClean { token }) {
                return;
            }
            open_page = Some("dev_cleaner".to_string());
            Default::default()
        }
        StartupMode::Explore { folder } => {
            open_folder = folder.filter(|f| std::path::Path::new(f).is_dir());
            if let Some(folder) = &open_folder {
                if app_is_open() && instance::send_folder(folder) {
                    return;
                }
            }
            Default::default()
        }
        StartupMode::InstallExplorerMenu => {
            std::process::exit(background::explorer_menu::install_verb())
        }
        StartupMode::RemoveExplorerMenu => {
            std::process::exit(background::explorer_menu::remove_verb())
        }
        // Handled above.
        StartupMode::ElevatedClean { .. }
        | StartupMode::RegisterElevatedTask { .. }
        | StartupMode::DeleteElevatedTask { .. }
        | StartupMode::CreateRestorePoint => return,
        StartupMode::InstallService { allowed_sid } => {
            std::process::exit(service::installer::exit_code(
                service::installer::install_service_elevated(&allowed_sid),
            ))
        }
        StartupMode::UninstallService => std::process::exit(service::installer::exit_code(
            service::installer::uninstall_service_elevated(),
        )),
        StartupMode::Invalid => {
            std::process::exit(service::installer::InstallError::InvalidArguments.code())
        }
    };

    diagnostics::log_info(&format!(
        "ScanCleaner starting (pid={}, elevated={}, background={})",
        std::process::id(),
        is_elevated(),
        startup.background
    ));

    let mut gate = WinGate::new(LEGACY_WINDOW_TITLE, startup.relaunch);
    match acquire(&mut gate, startup.relaunch, startup.background) {
        Launch::Continue => {}
        Launch::HandedOver => return,
        Launch::Unresponsive => {
            diagnostics::log_warn("Another instance is open and does not answer.");
            if !startup.background {
                instance::explain_unresponsive();
            }
            return;
        }
    }

    let storage = Storage::open(default_db_path()).expect("Could not initialize SQLite");
    let app_state = AppState::new(storage, startup.drive);
    let start_in_tray = startup.background;
    let background_state = Background::default();
    background_state.lifecycle.set_page(open_page);
    background_state.lifecycle.set_folder(open_folder);
    let scheduled_state = scheduled::session::ScheduledState::default();
    if let Ok(mut pending) = scheduled_state.pending_open.lock() {
        *pending = open_run;
    }

    let app = tauri::Builder::default()
        .manage(app_state)
        .manage(scheduled_state)
        .manage(background_state)
        .manage(commands::search::SearchState::default())
        .manage(commands::duplicates::DuplicatesState::default())
        .manage(commands::empties::EmptiesState::default())
        .manage(commands::downloads::DownloadsState::default())
        .manage(commands::native_tools::NativeToolsState::default())
        .setup(move |app| {
            background::start(app.handle(), start_in_tray);
            if !start_in_tray || !background::tray::available(app.handle()) {
                open_main_window(app.handle())?;
            }
            start_background_sync_workers(app.handle().clone());
            scheduled::session::start(app.handle());
            history::hooks::start(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Focused(true) => {
                        let _ = window.emit("window-focused", true);
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        background::transition(window.app_handle(), |lc, shell| {
                            lc.close_requested(shell);
                        });
                    }
                    // Minimizing arrives as an empty size.
                    WindowEvent::Resized(size) if size.width == 0 && size.height == 0 => {
                        background::transition(window.app_handle(), |lc, shell| {
                            lc.minimized(shell);
                        });
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_startup_context,
            commands::cmd_show_main_window,
            commands::cmd_bootstrap_startup,
            commands::cmd_list_drives,
            commands::cmd_list_indexed_summaries,
            commands::cmd_set_active_drive,
            commands::cmd_start_scan,
            commands::cmd_cancel_scan,
            commands::cmd_get_treemap_layout,
            commands::cmd_get_treemap_children,
            commands::cmd_get_top_entries,
            commands::cmd_search_volume,
            commands::search::cmd_search_run,
            commands::search::cmd_search_page,
            commands::search::cmd_search_revalidate,
            commands::search::cmd_search_export,
            commands::search::cmd_search_saved_list,
            commands::search::cmd_search_saved_save,
            commands::search::cmd_search_saved_delete,
            commands::native_tools::cmd_native_tools_report,
            commands::native_tools::cmd_native_tool_open,
            commands::native_tools::cmd_compress_preview,
            commands::native_tools::cmd_compress_execute,
            commands::native_tools::cmd_compress_cancel,
            commands::duplicates::cmd_duplicates_scan,
            commands::duplicates::cmd_duplicates_cancel,
            commands::duplicates::cmd_duplicates_result,
            commands::duplicates::cmd_duplicates_export,
            commands::export::cmd_export_entries,
            commands::duplicates::cmd_duplicates_preview,
            commands::duplicates::cmd_duplicates_execute,
            commands::duplicates::cmd_duplicates_hardlink_preview,
            commands::duplicates::cmd_duplicates_hardlink_execute,
            commands::empties::cmd_empties_scan,
            commands::empties::cmd_empties_preview,
            commands::empties::cmd_empties_execute,
            commands::downloads::cmd_downloads_scan,
            commands::downloads::cmd_downloads_preview,
            commands::downloads::cmd_downloads_execute,
            commands::history::cmd_history_overview,
            commands::history::cmd_history_changes,
            commands::history::cmd_history_growth_map,
            commands::cmd_get_category_breakdown,
            commands::cmd_reload_rules,
            commands::cmd_get_access_denied,
            commands::cmd_open_in_explorer,
            commands::preview::cmd_preview_file,
            commands::preview::cmd_preview_open_default,
            commands::cmd_list_installed_apps,
            commands::cmd_uninstall_app,
            commands::cmd_get_uninstall_leftovers,
            commands::cmd_open_windows_apps_settings,
            commands::cmd_discover_cleanup_candidates,
            commands::cmd_preview_cleanup,
            commands::cmd_execute_cleanup,
            commands::cmd_deletion_jobs_status,
            commands::cmd_cancel_deletion_job,
            commands::cmd_relaunch_as_admin,
            commands::cmd_list_snapshots,
            commands::cmd_diff_snapshots,
            commands::cmd_list_cleanup_logs,
            commands::cmd_dev_get_config,
            commands::cmd_dev_save_config,
            commands::cmd_dev_pick_project_root,
            commands::cmd_dev_scan,
            commands::cmd_dev_preview,
            commands::cmd_dev_execute,
            commands::cmd_protection_list,
            commands::cmd_protection_add,
            commands::cmd_protection_remove,
            commands::cmd_protection_check,
            commands::cmd_protection_preview_matches,
            commands::cmd_pick_file,
            commands::cmd_system_files_report,
            commands::cmd_open_virtual_memory,
            commands::cmd_open_power_options,
            commands::cmd_run_powercfg_elevated,
            commands::language::cmd_get_language,
            commands::cmd_get_app_settings,
            commands::cmd_save_app_settings,
            commands::cmd_service_status,
            commands::cmd_service_install,
            commands::cmd_service_uninstall,
            commands::cmd_sync_status,
            commands::cmd_reconcile_paths,
            commands::cmd_trigger_focus_sync,
            commands::cmd_resolve_valid_node,
            commands::cmd_list_diagnostic_logs,
            commands::cmd_open_logs_folder,
            commands::background::cmd_background_take_request,
            commands::background::cmd_background_close_choice,
            commands::background::cmd_background_quit_choice,
            commands::background::cmd_background_quick_clean,
            commands::background::cmd_background_wait_index,
            commands::background::cmd_autostart_status,
            commands::background::cmd_open_startup_apps,
            commands::scheduled::cmd_scheduled_state,
            commands::scheduled::cmd_scheduled_catalog,
            commands::scheduled::cmd_scheduled_default_profile,
            commands::scheduled::cmd_scheduled_preview,
            commands::scheduled::cmd_scheduled_enable,
            commands::scheduled::cmd_scheduled_disable,
            commands::scheduled::cmd_scheduled_save_profile,
            commands::scheduled::cmd_scheduled_delete_profile,
            commands::scheduled::cmd_scheduled_set_paused,
            commands::scheduled::cmd_scheduled_run_now,
            commands::scheduled::cmd_scheduled_set_promotion,
            commands::scheduled::cmd_scheduled_set_elevated,
            commands::scheduled::cmd_cleanup_history,
            commands::scheduled::cmd_take_pending_run,
            commands::scheduled::cmd_open_storage_sense,
            commands::preinstalled::cmd_preinstalled_list,
            commands::preinstalled::cmd_preinstalled_remove,
            commands::preinstalled::cmd_create_restore_point,
            commands::preinstalled::cmd_open_store,
            commands::browsers::cmd_browsers_scan,
            commands::browsers::cmd_browsers_preview,
            commands::browsers::cmd_browsers_execute,
            commands::community::cmd_community_scan,
            commands::community::cmd_community_import_winapp2,
            commands::community::cmd_community_clear_import,
            commands::community::cmd_community_preview,
            commands::community::cmd_community_execute,
            commands::gaming::cmd_gaming_cleaning,
            commands::gaming::cmd_gaming_preview,
            commands::gaming::cmd_gaming_execute,
            commands::gaming::cmd_gaming_settings,
            commands::gaming::cmd_gaming_limits,
            commands::gaming::cmd_gaming_checklist,
            commands::gaming::cmd_gaming_checklist_mark,
            commands::gaming::cmd_gaming_checklist_reset,
            commands::gaming::cmd_gaming_checklist_export,
            commands::gaming::cmd_gaming_set_unplayed_days,
            commands::gaming::cmd_gaming_open,
            commands::gaming::cmd_gaming_open_source,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ScanCleaner");

    let handle = app.handle().clone();
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        app.run(|app, event| match event {
            // The last window was destroyed: the app stays in the tray.
            RunEvent::ExitRequested {
                code: None, api, ..
            } if background::tray::available(app) => api.prevent_exit(),
            // Also how a session ends.
            RunEvent::Exit => {
                background::exit::finalize(app);
                std::process::exit(0);
            }
            _ => {}
        });
    }));
    if ran.is_err() {
        background::tray::remove(&handle);
        std::process::exit(1);
    }
}

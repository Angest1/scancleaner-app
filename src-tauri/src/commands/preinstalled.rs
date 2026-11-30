use std::time::{Duration, Instant};
use tauri::{Emitter, State};

use crate::apps::preinstalled::{
    list_apps, remove_apps, store_uri, PreinstalledApp, RemovalOutcome, WinPackageSource,
};
use crate::apps::{open_uri, restore_point};
use crate::protection::ProtectionEngine;
use crate::reconcile::triggers::{watch_native_uninstall_completion, WinUninstallPresenceProbe};
use crate::scanner::model::ScanTree;
use crate::state::AppState;

const MAX_BATCH: usize = 200;

#[tauri::command]
pub async fn cmd_preinstalled_list(
    state: State<'_, AppState>,
) -> Result<Vec<PreinstalledApp>, String> {
    let slots = state.all_available_volume_slots();
    tauri::async_runtime::spawn_blocking(move || {
        let guards: Vec<_> = slots.iter().filter_map(|s| s.read().ok()).collect();
        let refs: Vec<&ScanTree> = guards.iter().map(|g| &g.tree).collect();
        list_apps(&WinPackageSource, &refs)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Removes the packages for the current user and reconciles their folders with the existing
/// uninstall trigger.
#[tauri::command]
pub async fn cmd_preinstalled_remove(
    full_names: Vec<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<RemovalOutcome>, String> {
    if full_names.is_empty() || full_names.len() > MAX_BATCH {
        return Err("[[errors.invalidSelection]]".to_string());
    }
    let queue = state.reconcile_queue.clone();
    let cache = state.apps_cache.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let outcomes = remove_apps(&WinPackageSource, &full_names)?;
        let protection = ProtectionEngine::load_default();
        for o in outcomes.iter().filter(|o| o.error.is_none()) {
            let location = o
                .install_location
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned());
            let result = watch_native_uninstall_completion(
                &format!("msix:{}", o.family_name),
                &o.name,
                location.as_deref(),
                &[],
                Duration::from_secs(30),
                Duration::from_secs(1),
                &WinUninstallPresenceProbe,
                &protection,
            );
            if let Ok(mut q) = queue.lock() {
                for req in result.reconcile_requests {
                    q.enqueue(req, Instant::now());
                }
            }
        }
        if let Ok(mut c) = cache.lock() {
            *c = None;
        }
        let _ = app.emit("apps-updated", "preinstalled");
        Ok(outcomes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cmd_create_restore_point() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::scheduled::elevated::run_elevated_verb("--create-restore-point")
            .and_then(restore_point::result_from_exit_code)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cmd_open_store(family_name: String) -> Result<(), String> {
    open_uri(&store_uri(&family_name)?)
}

//! Commands of the browser cache cleaner. Plans and execution are the Dev cleaner's; this only
//! picks the rules, leaves out the browsers that are open and checks the folders again right
//! before executing.

use serde::Serialize;
use std::collections::HashSet;
use tauri::{AppHandle, State};

use crate::browsers::{self, Found};
use crate::community::paths::SystemEnv;
use crate::community::{candidates, catalog_with};
use crate::dev_cleaner::executor::build_dev_cleanup_plan;
use crate::dev_cleaner::process::{CommandRunner, SystemCommandRunner};
use crate::dev_cleaner::schema::{
    DevCandidate, DevCleanupPlan, DevCleanupResult, DevPreviewItemInput, DevPreviewRequest,
    DevRule, DevRulesCatalog,
};
use crate::state::AppState;

const MAX_SELECTION: usize = 200;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowsersReport {
    candidates: Vec<DevCandidate>,
    warnings: Vec<String>,
    /// Browsers waiting for their paths to be verified (never offered).
    waiting: usize,
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// The browser rules as found right now, and the catalog the Dev engine works with.
fn active() -> Result<(DevRulesCatalog, Vec<DevRule>, Found), String> {
    let base = DevRulesCatalog::load_embedded()?;
    let mut found = browsers::active_rules(&SystemEnv, &base.blacklist_never);
    let rules = std::mem::take(&mut found.rules);
    Ok((catalog_with(rules.clone())?, rules, found))
}

#[tauri::command]
pub async fn cmd_browsers_scan() -> Result<BrowsersReport, String> {
    blocking(|| {
        let (catalog, _, found) = active()?;
        Ok(BrowsersReport {
            candidates: candidates(&catalog, &SystemCommandRunner),
            warnings: found.warnings,
            waiting: found.waiting,
        })
    })
    .await
}

/// One-use plan for the chosen candidates. The ids are looked up again here (the window never
/// sends paths) and the ones whose browser is open are left out with a warning.
#[tauri::command]
pub async fn cmd_browsers_preview(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<DevCleanupPlan, String> {
    if ids.is_empty() || ids.len() > MAX_SELECTION {
        return Err("[[errors.invalidSelection]]".into());
    }
    let plan = blocking(move || {
        let ids: HashSet<String> = ids.into_iter().collect();
        let (catalog, _, _) = active()?;
        let chosen: Vec<DevCandidate> = candidates(&catalog, &SystemCommandRunner)
            .into_iter()
            .filter(|c| ids.contains(&c.id))
            .collect();
        let known = !SystemCommandRunner.running_processes().is_empty();
        let (closed, omitted) = browsers::split_open(chosen, known);
        if closed.is_empty() {
            return Err(if !known {
                "[[errors.browsers.unknown]]".to_string()
            } else if omitted.is_empty() {
                "[[errors.invalidSelection]]".to_string()
            } else {
                "[[errors.browsers.open]]".to_string()
            });
        }
        let items = closed
            .into_iter()
            .map(|candidate| DevPreviewItemInput {
                candidate,
                use_recycle_bin: true,
            })
            .collect();
        let mut plan =
            build_dev_cleanup_plan(DevPreviewRequest { items }, &catalog, &SystemCommandRunner);
        for o in omitted {
            plan.warnings.push(crate::msg!(
                "browsers.warning.open",
                name = o.nombre,
                processes = o.processes.join(", ")
            ));
        }
        Ok(plan)
    })
    .await?;
    let mut guard = state.pending_dev_plans.lock().map_err(|e| e.to_string())?;
    guard.insert(plan.plan_id.clone(), plan.clone());
    Ok(plan)
}

/// The existing execution, after finding every item again as a folder of an active browser
/// rule. The engine reads the running processes when the execution starts and skips every item
/// whose browser is open; if the list cannot be read nothing is executed.
#[tauri::command]
pub async fn cmd_browsers_execute(
    plan_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DevCleanupResult, String> {
    let mut plan = state
        .pending_dev_plans
        .lock()
        .map_err(|e| e.to_string())?
        .get(&plan_id)
        .cloned()
        .ok_or_else(|| "[[errors.dev.planExpired]]".to_string())?;
    let checked = blocking(move || {
        if SystemCommandRunner.running_processes().is_empty() {
            return Err("[[errors.browsers.unknown]]".to_string());
        }
        let (_, rules, _) = active()?;
        browsers::recheck_plan(&mut plan, &rules)?;
        Ok(plan)
    })
    .await;
    {
        let mut pending = state.pending_dev_plans.lock().map_err(|e| e.to_string())?;
        match checked {
            Ok(plan) => {
                pending.insert(plan_id.clone(), plan);
            }
            Err(reason) => {
                pending.remove(&plan_id);
                return Err(reason);
            }
        }
    }
    super::cmd_dev_execute(plan_id, app, state).await
}

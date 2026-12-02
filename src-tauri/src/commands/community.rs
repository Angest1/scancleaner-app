//! Commands of the community cleaners. Plans and execution are the Dev cleaner's; this only picks
//! the rules, and checks them again right before executing.

use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use tauri::{AppHandle, State};

use crate::community::paths::SystemEnv;
use crate::community::winapp2::{self, Entry};
use crate::community::{self, CommunityCandidate};
use crate::dev_cleaner::executor::build_dev_cleanup_plan;
use crate::dev_cleaner::folder_picker::pick_file_native;
use crate::dev_cleaner::process::SystemCommandRunner;
use crate::dev_cleaner::schema::{
    DevCleanupPlan, DevCleanupResult, DevPreviewItemInput, DevPreviewRequest, DevRule,
    DevRulesCatalog,
};
use crate::state::AppState;

const MAX_SELECTION: usize = 500;
/// What the user imported from winapp2.ini in this session; it is never written to disk.
static IMPORTED: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityReport {
    candidates: Vec<CommunityCandidate>,
    /// Cleaners of the catalog waiting for verification (never offered).
    waiting: usize,
    imported: usize,
    discarded: usize,
    /// Messages: folders left out because their path has non-ASCII characters.
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    imported: usize,
    discarded: usize,
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// Catalog rules for the installed apps plus the imported winapp2 entries, as found right now.
fn active_rules() -> Result<(DevRulesCatalog, Vec<DevRule>, Vec<String>), String> {
    let base = DevRulesCatalog::load_embedded()?;
    let files = community::load_all()?;
    let spec = &base.blacklist_never;
    let mut rules = community::active_rules(&files, &SystemEnv, spec);
    let imported = IMPORTED.lock().map_err(|e| e.to_string())?;
    rules.extend(winapp2::rules(&imported, &SystemEnv, spec));
    // The engine expands `%ROOT%` itself; a folder it would mangle (non-ASCII) is left out.
    let mut warnings = Vec::new();
    let mut portable = Vec::new();
    for rule in rules {
        let name = rule.nombre.clone();
        let (rule, skipped) = community::portable_rule(rule, &SystemEnv);
        if skipped > 0 {
            warnings.push(crate::msg!("community.warning.path", name = name));
        }
        if !rule.ubicacion.env_fallback.is_empty() {
            portable.push(rule);
        }
    }
    Ok((
        community::catalog_with(portable.clone())?,
        portable,
        warnings,
    ))
}

#[tauri::command]
pub async fn cmd_community_scan() -> Result<CommunityReport, String> {
    blocking(|| {
        let (catalog, _, warnings) = active_rules()?;
        let waiting = community::disabled_ids(&community::load_all()?).len();
        let candidates = community::candidates(&catalog, &SystemCommandRunner)
            .into_iter()
            .map(|candidate| CommunityCandidate {
                origen: community::origin_of(&candidate.rule_id),
                candidate,
            })
            .collect();
        let (imported, discarded) = imported_counts();
        Ok(CommunityReport {
            candidates,
            waiting,
            imported,
            discarded,
            warnings,
        })
    })
    .await
}

static DISCARDED: Mutex<usize> = Mutex::new(0);

fn imported_counts() -> (usize, usize) {
    let imported = IMPORTED.lock().map(|i| i.len()).unwrap_or(0);
    (imported, DISCARDED.lock().map(|d| *d).unwrap_or(0))
}

/// The user picks their own winapp2.ini with the native dialog; `None` if they cancel.
#[tauri::command]
pub async fn cmd_community_import_winapp2() -> Result<Option<ImportSummary>, String> {
    blocking(|| {
        let Some(file) = pick_file_native()? else {
            return Ok(None);
        };
        let parsed = winapp2::read_file(Path::new(&file))?;
        let summary = ImportSummary {
            imported: parsed.entries.len(),
            discarded: parsed.discarded,
        };
        *IMPORTED.lock().map_err(|e| e.to_string())? = parsed.entries;
        *DISCARDED.lock().map_err(|e| e.to_string())? = parsed.discarded;
        Ok(Some(summary))
    })
    .await
}

#[tauri::command]
pub async fn cmd_community_clear_import() -> Result<(), String> {
    blocking(|| {
        IMPORTED.lock().map_err(|e| e.to_string())?.clear();
        *DISCARDED.lock().map_err(|e| e.to_string())? = 0;
        Ok(())
    })
    .await
}

/// One-use plan for the chosen candidates, executed with `cmd_community_execute`. The ids are
/// looked up again here: the window never sends paths. Recycle Bin by default.
#[tauri::command]
pub async fn cmd_community_preview(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<DevCleanupPlan, String> {
    if ids.is_empty() || ids.len() > MAX_SELECTION {
        return Err("[[errors.invalidSelection]]".into());
    }
    let plan = blocking(move || {
        let ids: HashSet<String> = ids.into_iter().collect();
        let (catalog, _, _) = active_rules()?;
        let items = community::candidates(&catalog, &SystemCommandRunner)
            .into_iter()
            .filter(|c| ids.contains(&c.id))
            .map(|candidate| DevPreviewItemInput {
                candidate,
                use_recycle_bin: true,
            })
            .collect();
        Ok(build_dev_cleanup_plan(
            DevPreviewRequest { items },
            &catalog,
            &SystemCommandRunner,
        ))
    })
    .await?;
    let mut guard = state.pending_dev_plans.lock().map_err(|e| e.to_string())?;
    guard.insert(plan.plan_id.clone(), plan.clone());
    Ok(plan)
}

/// The existing execution, after finding every item again as a folder of an active rule.
#[tauri::command]
pub async fn cmd_community_execute(
    plan_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DevCleanupResult, String> {
    let plan = state
        .pending_dev_plans
        .lock()
        .map_err(|e| e.to_string())?
        .get(&plan_id)
        .cloned()
        .ok_or_else(|| "[[errors.dev.planExpired]]".to_string())?;
    let checked = blocking(move || {
        let (_, rules, _) = active_rules()?;
        community::recheck_plan(&plan, &rules)
    })
    .await;
    if let Err(reason) = checked {
        state
            .pending_dev_plans
            .lock()
            .map_err(|e| e.to_string())?
            .remove(&plan_id);
        return Err(reason);
    }
    super::cmd_dev_execute(plan_id, app, state).await
}

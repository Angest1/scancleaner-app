//! Commands of the Gaming section.

use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};

use crate::apps::open_uri;
use crate::dev_cleaner::folder_picker::pick_folder_native;
use crate::dev_cleaner::process::{CommandRunner, SystemCommandRunner};
use crate::dev_cleaner::resolver::{expand_env_vars, measure_dir_no_reparse};
use crate::dev_cleaner::schema::{
    DevCandidate, DevCleanupPlan, DevCleanupResult, Source, Verification,
};
use crate::gaming::activity::{self, GameActivity, GameAwareRunner, WinActivity};
use crate::gaming::catalog::{
    tried_on_family, Access, Action, ActionKind, GamingCatalog, NATIVE_TOOLS,
};
use crate::gaming::checklist::{self, ChecklistView, GamingStore};
use crate::gaming::cleaning::{self, PendingRule};
use crate::gaming::hardware::{SystemProbe, WinProbe};
use crate::gaming::settings::{self, SettingsReport};
use crate::gaming::steam::{self, InstalledGame};
use crate::gaming::vmp::{self, Places};
use crate::state::AppState;

const MAX_SELECTION: usize = 500;
/// One writer at a time for the saved progress.
static STORE: Mutex<()> = Mutex::new(());

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessView {
    #[serde(flatten)]
    access: Access,
    size_bytes: Option<u64>,
    last_modified_ts: Option<i64>,
    fuentes_detalle: Vec<Source>,
    /// Only where the native tool was tried.
    accion_disponible: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleaningReport {
    juego: GameActivity,
    aviso_shaders: String,
    accesos: Vec<AccessView>,
    candidatos: Vec<DevCandidate>,
    pendientes: Vec<PendingRule>,
    steam_detectado: bool,
    juegos: Vec<InstalledGame>,
    dias_sin_jugar: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MythView {
    afirmacion: String,
    realidad: String,
    fuentes_detalle: Vec<Source>,
    verificado: Verification,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitsView {
    no_hace: Vec<String>,
    mitos: Vec<MythView>,
}

fn with_game_runner<T>(work: impl FnOnce(&dyn CommandRunner) -> T) -> T {
    work(&GameAwareRunner {
        inner: &SystemCommandRunner,
        probe: &WinActivity,
    })
}

fn cleaning_report() -> Result<CleaningReport, String> {
    let catalog = GamingCatalog::load()?;
    let build = WinProbe.windows_build();
    let rules = cleaning::active_catalog(build)?;
    let root = steam::steam_root();
    let store = GamingStore::load(&checklist::store_path())?;
    let accesos = catalog
        .accesos
        .iter()
        .filter(|a| a.enabled && (!a.requiere_steam || root.is_some()))
        .map(|a| access_view(&catalog, a, build))
        .collect();
    let mut pendientes = cleaning::pending_rules(&rules)?;
    pendientes.extend(
        catalog
            .accesos
            .iter()
            .filter(|a| !a.enabled)
            .map(|a| PendingRule {
                id: a.id.clone(),
                nombre: a.titulo.clone(),
                motivo: a.todo.clone().unwrap_or_default(),
                fuentes: catalog.sources(&a.fuentes),
                verificado: Some(a.verificado.clone()),
            }),
    );
    Ok(CleaningReport {
        juego: activity::current(&WinActivity),
        aviso_shaders: catalog.aviso_shaders.clone(),
        accesos,
        candidatos: with_game_runner(|r| cleaning::candidates(&rules, r, root.as_deref())),
        pendientes,
        steam_detectado: root.is_some(),
        juegos: root.map_or_else(Vec::new, |r| {
            steam::installed_games(&r, chrono::Utc::now().timestamp(), store.dias_sin_jugar)
        }),
        dias_sin_jugar: store.dias_sin_jugar,
    })
}

fn access_view(catalog: &GamingCatalog, access: &Access, build: Option<u32>) -> AccessView {
    let measured = access
        .ruta_medida
        .as_deref()
        .and_then(expand_env_vars)
        .filter(|p| p.is_dir())
        .map(|p| measure_dir_no_reparse(&p));
    AccessView {
        size_bytes: measured.map(|m| m.0),
        last_modified_ts: measured.map(|m| m.2).filter(|ts| *ts > 0),
        fuentes_detalle: catalog.sources(&access.fuentes),
        accion_disponible: access.accion.is_some()
            && build.is_some_and(|b| tried_on_family(&access.verificado, b)),
        access: access.clone(),
    }
}

#[tauri::command]
pub async fn cmd_gaming_cleaning() -> Result<CleaningReport, String> {
    blocking(cleaning_report).await
}

/// One-use plan for the chosen candidates, executed with `cmd_gaming_execute`.
#[tauri::command]
pub async fn cmd_gaming_preview(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<DevCleanupPlan, String> {
    if ids.is_empty() || ids.len() > MAX_SELECTION {
        return Err("Selección no válida.".into());
    }
    let plan = blocking(move || {
        let ids: HashSet<String> = ids.into_iter().collect();
        let rules = cleaning::active_catalog(WinProbe.windows_build())?;
        let root = steam::steam_root();
        Ok(with_game_runner(|r| {
            cleaning::plan(&ids, &rules, r, root.as_deref())
        }))
    })
    .await?;
    let mut guard = state.pending_dev_plans.lock().map_err(|e| e.to_string())?;
    guard.insert(plan.plan_id.clone(), plan.clone());
    Ok(plan)
}

/// The existing execution, once no game is running.
#[tauri::command]
pub async fn cmd_gaming_execute(
    plan_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DevCleanupResult, String> {
    if activity::current(&WinActivity).en_juego {
        return Err("Hay un juego o una aplicación a pantalla completa en curso. Ciérralo y vuelve a intentarlo.".into());
    }
    super::cmd_dev_execute(plan_id, app, state).await
}

fn settings_report(catalog: &GamingCatalog) -> SettingsReport {
    let conflicts = vmp::detect(&SystemCommandRunner, &Places::real());
    settings::report(catalog, &WinProbe, &conflicts)
}

#[tauri::command]
pub async fn cmd_gaming_settings() -> Result<SettingsReport, String> {
    blocking(|| Ok(settings_report(&GamingCatalog::load()?))).await
}

#[tauri::command]
pub async fn cmd_gaming_limits() -> Result<LimitsView, String> {
    blocking(|| {
        let catalog = GamingCatalog::load()?;
        Ok(LimitsView {
            mitos: catalog
                .mitos
                .iter()
                .map(|m| MythView {
                    afirmacion: m.afirmacion.clone(),
                    realidad: m.realidad.clone(),
                    fuentes_detalle: catalog.sources(&m.fuentes),
                    verificado: m.verificado.clone(),
                })
                .collect(),
            no_hace: catalog.no_hace,
        })
    })
    .await
}

fn checklist_view(catalog: &GamingCatalog, store: &GamingStore) -> ChecklistView {
    checklist::view(catalog, store, &WinProbe, &settings_report(catalog))
}

fn update_store(
    change: impl FnOnce(&GamingCatalog, &mut GamingStore) -> Result<(), String>,
) -> Result<(GamingCatalog, GamingStore), String> {
    let _turn = STORE.lock().map_err(|e| e.to_string())?;
    let catalog = GamingCatalog::load()?;
    let path = checklist::store_path();
    let mut store = GamingStore::load(&path)?;
    change(&catalog, &mut store)?;
    store.save(&path)?;
    Ok((catalog, store))
}

#[tauri::command]
pub async fn cmd_gaming_checklist() -> Result<ChecklistView, String> {
    blocking(|| {
        let store = GamingStore::load(&checklist::store_path())?;
        Ok(checklist_view(&GamingCatalog::load()?, &store))
    })
    .await
}

#[tauri::command]
pub async fn cmd_gaming_checklist_mark(step: String, done: bool) -> Result<ChecklistView, String> {
    blocking(move || {
        let now = chrono::Utc::now().timestamp();
        let (catalog, store) = update_store(|c, s| s.mark(c, &step, done, now))?;
        Ok(checklist_view(&catalog, &store))
    })
    .await
}

#[tauri::command]
pub async fn cmd_gaming_checklist_reset() -> Result<ChecklistView, String> {
    blocking(|| {
        let (catalog, store) = update_store(|_, s| {
            s.marcados.clear();
            Ok(())
        })?;
        Ok(checklist_view(&catalog, &store))
    })
    .await
}

/// Saves the checklist in the folder the user picks; `None` when they cancel.
#[tauri::command]
pub async fn cmd_gaming_checklist_export() -> Result<Option<String>, String> {
    blocking(|| {
        let Some(dir) = pick_folder_native()? else {
            return Ok(None);
        };
        let store = GamingStore::load(&checklist::store_path())?;
        let view = checklist_view(&GamingCatalog::load()?, &store);
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        let text = checklist::to_markdown(&view, &date);
        checklist::export_to(Path::new(&dir), &text, &date)
            .map(|p| Some(p.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn cmd_gaming_set_unplayed_days(days: u32) -> Result<(), String> {
    blocking(move || update_store(|_, s| s.set_days(days)).map(|_| ())).await
}

/// Opens the action at that position of an item of the catalog; the window never sends targets.
#[tauri::command]
pub async fn cmd_gaming_open(item: String, index: usize) -> Result<(), String> {
    blocking(move || {
        let catalog = GamingCatalog::load()?;
        let tried = catalog
            .verification_of(&item)
            .zip(WinProbe.windows_build())
            .is_some_and(|(v, b)| tried_on_family(v, b));
        if !tried {
            return Err("Este acceso aún no se ha verificado en tu versión de Windows.".into());
        }
        let action = catalog
            .actions_of(&item)
            .into_iter()
            .nth(index)
            .ok_or("Ese acceso no existe.")?;
        open_uri(&target(&action)?)
    })
    .await
}

fn target(action: &Action) -> Result<String, String> {
    if action.tipo != ActionKind::Ejecutable {
        return Ok(action.destino.clone());
    }
    let root = std::env::var_os("SystemRoot").ok_or("No se encontró la carpeta de Windows.")?;
    let exe = PathBuf::from(root).join("System32").join(&action.destino);
    if !NATIVE_TOOLS.contains(&action.destino.as_str()) || !exe.is_file() {
        return Err("Esa herramienta de Windows no está disponible.".into());
    }
    Ok(exe.to_string_lossy().into_owned())
}

/// Opens a source in the browser; only links of the catalog.
#[tauri::command]
pub async fn cmd_gaming_open_source(url: String) -> Result<(), String> {
    blocking(move || {
        let known = GamingCatalog::load()?
            .fuentes
            .into_values()
            .any(|s| s.url == url)
            || cleaning::all_rules()?
                .iter()
                .any(|r| r.fuentes.iter().any(|s| s.url == url));
        if !known {
            return Err("Ese enlace no está en el catálogo.".into());
        }
        open_uri(&url)
    })
    .await
}

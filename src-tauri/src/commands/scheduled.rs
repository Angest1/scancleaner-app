use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, TimeZone};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::apps::open_uri;
use crate::dev_cleaner::schema::{DevRule, SafetyLevel};
use crate::elevation::is_elevated;
use crate::scheduled::evaluate::RulePreview;
use crate::scheduled::history::{build_history, read_runs, runs_dir, HistoryRun};
use crate::scheduled::profile::{CleanProfile, Schedule, ScheduledConfig};
use crate::scheduled::rules::ScheduledCatalog;
use crate::scheduled::session::{self, ScheduledState};
use crate::scheduled::tasks::{task_statuses, user_task_name, TaskBackend, TaskStatus};
use crate::scheduled::tasks_com::ComTaskBackend;
use crate::scheduled::{activation, elevated};
use crate::storage::{logs_dir, read_cleanup_logs};

const HISTORY_LOG_ENTRIES: usize = 20_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedOption {
    available: bool,
    reason: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRun {
    profile_id: String,
    run: HistoryRun,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledStateDto {
    enabled: bool,
    profiles: Vec<CleanProfile>,
    tasks: Vec<TaskStatus>,
    tasks_error: Option<String>,
    elevated: ElevatedOption,
    app_is_elevated: bool,
    last_runs: Vec<LastRun>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRule {
    id: String,
    nombre: String,
    categoria: String,
    nivel: SafetyLevel,
    requires_admin: bool,
    supports_age: bool,
    min_age_hours: u32,
    default_age_hours: Option<u32>,
    scheduled_only: bool,
    como_regenerar: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDto {
    rules: Vec<RulePreview>,
    estimated_bytes: u64,
    review_bytes: u64,
    next_run: Option<String>,
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// Next time the schedule fires; `None` when it depends on an event.
pub fn next_occurrence(schedule: &Schedule, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let matches = |d: &DateTime<Local>| match schedule {
        Schedule::Diaria { .. } => true,
        Schedule::Semanal { dias, .. } => {
            dias.contains(&(d.weekday().num_days_from_sunday() as u8))
        }
        Schedule::Mensual { dia, .. } => d.day() == u32::from(*dia),
        _ => false,
    };
    let (h, m) = match schedule {
        Schedule::Diaria { hora, minuto }
        | Schedule::Semanal { hora, minuto, .. }
        | Schedule::Mensual { hora, minuto, .. } => (*hora, *minuto),
        _ => return None,
    };
    let time = NaiveTime::from_hms_opt(u32::from(h), u32::from(m), 0)?;
    (0..=62)
        .filter_map(|i| {
            Local
                .from_local_datetime(&(now.date_naive() + Duration::days(i)).and_time(time))
                .earliest()
        })
        .find(|d| *d > now && matches(d))
}

/// Read, change and save the configuration as one step, then bring the tasks in line.
fn change(
    app: &AppHandle,
    edit: impl FnOnce(&mut ScheduledConfig, &ScheduledCatalog) -> Result<(), String>,
) -> Result<(), String> {
    use tauri::Manager;
    let state = app.state::<ScheduledState>();
    let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
    let mut config = ScheduledConfig::load()?;
    let previous = config.clone();
    edit(&mut config, &ScheduledCatalog::load()?)?;
    config.save()?;
    match session::sync_now(&config, true) {
        Ok(report) => {
            if let Ok(mut w) = state.repair_warnings.lock() {
                *w = report.warnings;
            }
            Ok(())
        }
        Err(e) => {
            // The configuration must not claim tasks that could not be registered.
            let _ = previous.save();
            let _ = session::sync_now(&previous, true);
            Err(e)
        }
    }
}

pub(crate) fn all_runs() -> Vec<crate::scheduled::runner::RunSummary> {
    let mut runs = read_runs(&runs_dir());
    if let Ok(dir) = elevated::elevated_data_dir() {
        runs.extend(read_runs(&dir));
    }
    runs
}

#[tauri::command]
pub async fn cmd_scheduled_state(app: AppHandle) -> Result<ScheduledStateDto, String> {
    blocking(move || {
        use tauri::Manager;
        let config = ScheduledConfig::load()?;
        let (registered, tasks_error) = match ComTaskBackend.list() {
            Ok(list) => (list, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let runs = all_runs();
        let last_runs = config
            .profiles
            .iter()
            .filter_map(|p| {
                let run = runs
                    .iter()
                    .filter(|r| r.profile_id == p.id)
                    .max_by(|a, b| a.started_at.cmp(&b.started_at))?;
                Some(LastRun {
                    profile_id: p.id.clone(),
                    run: run.clone().into(),
                })
            })
            .collect();
        let reason = elevated::eligibility().err();
        let warnings = app
            .state::<ScheduledState>()
            .repair_warnings
            .lock()
            .map(|w| w.clone())
            .unwrap_or_default();
        Ok(ScheduledStateDto {
            tasks: task_statuses(&config, &registered),
            enabled: config.enabled,
            profiles: config.profiles,
            tasks_error,
            elevated: ElevatedOption {
                available: reason.is_none(),
                reason,
            },
            app_is_elevated: is_elevated(),
            last_runs,
            warnings,
        })
    })
    .await
}

#[tauri::command]
pub fn cmd_scheduled_catalog() -> Result<Vec<CatalogRule>, String> {
    let catalog = ScheduledCatalog::load()?;
    Ok(catalog
        .rules()
        .filter(|r| catalog.is_schedulable(r) && catalog.tried_here(r))
        .map(|r: &DevRule| CatalogRule {
            id: r.id.clone(),
            nombre: r.nombre.clone(),
            categoria: format!("{:?}", r.categoria),
            nivel: r.nivel,
            requires_admin: r.precondiciones.requires_admin,
            supports_age: catalog.supports_age(r),
            min_age_hours: catalog.min_age_hours(r),
            default_age_hours: catalog.default_age_hours(r),
            scheduled_only: catalog.is_scheduled_only(&r.id),
            como_regenerar: r.como_regenerar.clone(),
        })
        .collect())
}

#[tauri::command]
pub fn cmd_scheduled_default_profile() -> CleanProfile {
    CleanProfile::default_weekly()
}

#[tauri::command]
pub async fn cmd_scheduled_preview(
    profile: CleanProfile,
    app: AppHandle,
) -> Result<PreviewDto, String> {
    blocking(move || {
        // Same path as saving: promotions come from the stored profile, not from the window.
        let mut config = ScheduledConfig::load()?;
        let id = profile.id.clone();
        config.upsert_profile(profile, &ScheduledCatalog::load()?)?;
        let profile = config.profile(&id).ok_or("[[errors.profile.notFound]]")?;
        let eval = session::preview(&app, profile)?;
        Ok(PreviewDto {
            estimated_bytes: eval.estimated_bytes(),
            review_bytes: eval.review_bytes,
            rules: eval.rules,
            next_run: next_occurrence(&profile.programacion, Local::now()).map(|d| d.to_rfc3339()),
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_enable(profile: CleanProfile, app: AppHandle) -> Result<(), String> {
    blocking(move || {
        activation::register()?;
        change(&app, |config, catalog| {
            config.upsert_profile(profile, catalog)?;
            config.enabled = true;
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_disable(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        change(&app, |config, _| {
            config.enabled = false;
            Ok(())
        })?;
        activation::unregister()
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_save_profile(
    profile: CleanProfile,
    app: AppHandle,
) -> Result<(), String> {
    blocking(move || {
        change(&app, |config, catalog| {
            // The elevated option has its own command, with its own UAC prompt.
            let mut profile = profile;
            profile.tarea_elevada = config.profile(&profile.id).is_some_and(|p| p.tarea_elevada);
            config.upsert_profile(profile, catalog)
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_delete_profile(
    profile_id: String,
    app: AppHandle,
) -> Result<(), String> {
    blocking(move || {
        change(&app, |config, _| {
            config
                .remove_profile(&profile_id)
                .map(|_| ())
                .ok_or_else(|| "[[errors.profile.notFound]]".to_string())
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_set_paused(
    profile_id: String,
    paused: bool,
    app: AppHandle,
) -> Result<(), String> {
    blocking(move || {
        use tauri::Manager;
        let state = app.state::<ScheduledState>();
        let _guard = state.config_lock.lock().map_err(|e| e.to_string())?;
        let mut config = ScheduledConfig::load()?;
        config
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or("[[errors.profile.notFound]]")?
            .pausado = paused;
        config.save()?;
        // The elevated task checks the pause when it starts.
        ComTaskBackend.set_enabled(&user_task_name(&profile_id), !paused)
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_run_now(profile_id: String, app: AppHandle) -> Result<String, String> {
    blocking(move || {
        session::start_run(&app, &profile_id, true)?
            .ok_or_else(|| "[[errors.scheduled.alreadyRunning]]".to_string())
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_set_promotion(
    profile_id: String,
    rule_id: String,
    promoted: bool,
    confirmed: bool,
    app: AppHandle,
) -> Result<(), String> {
    blocking(move || {
        change(&app, |config, catalog| {
            if promoted {
                config.promote_rule(&profile_id, &rule_id, confirmed, catalog)
            } else {
                config.demote_rule(&profile_id, &rule_id)
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_scheduled_set_elevated(
    profile_id: String,
    enabled: bool,
    app: AppHandle,
) -> Result<(), String> {
    blocking(move || {
        let config = ScheduledConfig::load()?;
        let mut profile = config
            .profile(&profile_id)
            .cloned()
            .ok_or("[[errors.profile.notFound]]")?;
        profile.tarea_elevada = enabled;
        if enabled {
            elevated::request_register(&profile, &ScheduledCatalog::load()?)?;
        } else {
            elevated::request_delete(&profile_id)?;
        }
        change(&app, |config, _| {
            config
                .profiles
                .iter_mut()
                .find(|p| p.id == profile_id)
                .ok_or("[[errors.profile.notFound]]")?
                .tarea_elevada = enabled;
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn cmd_cleanup_history() -> Result<Vec<HistoryRun>, String> {
    blocking(|| {
        let logs = read_cleanup_logs(&logs_dir(), HISTORY_LOG_ENTRIES);
        Ok(build_history(all_runs(), &logs))
    })
    .await
}

/// Run a toast asked to open before the window was ready.
#[tauri::command]
pub fn cmd_take_pending_run(state: State<'_, ScheduledState>) -> Option<String> {
    state.pending_open.lock().ok()?.take()
}

// TODO: verificar una forma fiable de saber si Sensor de almacenamiento está activo; mientras
// tanto solo se ofrece el enlace.
#[tauri::command]
pub fn cmd_open_storage_sense() -> Result<(), String> {
    open_uri("ms-settings:storagesense")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_run_is_the_first_matching_moment_in_the_future() {
        // Wednesday 2026-03-04 14:00.
        let now = Local.with_ymd_and_hms(2026, 3, 4, 14, 0, 0).unwrap();
        let next =
            |s: &Schedule| next_occurrence(s, now).map(|d| d.format("%m-%d %H:%M").to_string());
        let weekly = Schedule::Semanal {
            dias: vec![0],
            hora: 13,
            minuto: 0,
        };
        assert_eq!(next(&weekly).as_deref(), Some("03-08 13:00"));
        let daily = Schedule::Diaria {
            hora: 13,
            minuto: 30,
        };
        assert_eq!(next(&daily).as_deref(), Some("03-05 13:30"));
        let monthly = Schedule::Mensual {
            dia: 3,
            hora: 9,
            minuto: 0,
        };
        assert_eq!(next(&monthly).as_deref(), Some("04-03 09:00"));
        assert_eq!(next(&Schedule::Inactividad), None);
    }
}

//! Task Scheduler tasks derived from the configuration: what each one must look like, and how
//! the registered ones are kept in line. The COM calls live in `tasks_com`.

use chrono::NaiveDateTime;
use serde::Serialize;
use std::path::{Path, PathBuf};

use super::profile::{CleanProfile, Schedule, ScheduledConfig};
use super::rules::ScheduledCatalog;

const USER_PREFIX: &str = "clean.";
const ELEVATED_PREFIX: &str = "admin.";
const RETRY_PREFIX: &str = "retry.";

/// Replaces the schedule: the task starts once and the Task Scheduler deletes it afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOnce {
    pub at: NaiveDateTime,
    /// Local time after which it no longer starts and is deleted.
    pub expires: NaiveDateTime,
}

/// Everything the app sets on a task. `tasks_com` applies it literally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSpec {
    pub name: String,
    pub description: String,
    pub exe: PathBuf,
    pub arguments: String,
    pub enabled: bool,
    pub schedule: Schedule,
    pub run_once: Option<RunOnce>,
    pub user_sid: String,
    /// "Run with highest privileges".
    pub highest_privileges: bool,
    pub start_when_available: bool,
    pub wake_to_run: bool,
    pub disallow_start_if_on_batteries: bool,
    pub stop_if_going_on_batteries: bool,
    pub run_only_if_idle: bool,
    pub idle_duration: String,
    pub stop_on_idle_end: bool,
    pub execution_time_limit: String,
    pub multiple_instances_ignore_new: bool,
    /// 7 = below normal CPU and low I/O, the Task Scheduler default for background work.
    pub priority: i32,
    /// Access list of the task itself; only for the elevated one.
    pub sddl: Option<String>,
}

pub fn user_task_name(profile_id: &str) -> String {
    format!("{USER_PREFIX}{profile_id}")
}

pub fn elevated_task_name(profile_id: &str) -> String {
    format!("{ELEVATED_PREFIX}{profile_id}")
}

pub fn retry_task_name(profile_id: &str) -> String {
    format!("{RETRY_PREFIX}{profile_id}")
}

pub fn user_task_arguments(profile_id: &str) -> String {
    format!("--scheduled-clean --profile {profile_id}")
}

pub fn user_task(profile: &CleanProfile, exe: &Path, user_sid: &str) -> TaskSpec {
    let c = &profile.condiciones;
    TaskSpec {
        name: user_task_name(&profile.id),
        description: format!("ScanCleaner: limpieza programada «{}».", profile.nombre),
        exe: exe.to_path_buf(),
        arguments: user_task_arguments(&profile.id),
        enabled: !profile.pausado,
        schedule: profile.programacion.clone(),
        run_once: None,
        user_sid: user_sid.to_string(),
        highest_privileges: false,
        start_when_available: true,
        wake_to_run: false,
        disallow_start_if_on_batteries: c.solo_con_corriente,
        stop_if_going_on_batteries: c.detener_en_bateria,
        run_only_if_idle: c.solo_inactivo,
        idle_duration: format!("PT{}M", c.inactivo_min),
        stop_on_idle_end: c.detener_fin_inactividad,
        execution_time_limit: format!("PT{}M", c.limite_min),
        multiple_instances_ignore_new: true,
        priority: 7,
        sddl: None,
    }
}

/// Same conditions as the user task, once, at `at`.
pub fn retry_task(
    profile: &CleanProfile,
    exe: &Path,
    user_sid: &str,
    attempt: u8,
    at: NaiveDateTime,
    expires: NaiveDateTime,
) -> TaskSpec {
    TaskSpec {
        name: retry_task_name(&profile.id),
        description: format!(
            "ScanCleaner: reintento de la limpieza programada «{}», pospuesta por un juego.",
            profile.nombre
        ),
        arguments: format!("{} --retry {attempt}", user_task_arguments(&profile.id)),
        run_once: Some(RunOnce { at, expires }),
        ..user_task(profile, exe, user_sid)
    }
}

/// Same conditions, highest privileges, and an access list that keeps standard processes from
/// changing the task. The rules travel in `arguments`, never in a file the user can write.
pub fn elevated_task(
    profile: &CleanProfile,
    exe: &Path,
    user_sid: &str,
    arguments: String,
) -> TaskSpec {
    TaskSpec {
        name: elevated_task_name(&profile.id),
        description: format!(
            "ScanCleaner: limpieza programada «{}» (solo reglas de administrador).",
            profile.nombre
        ),
        arguments,
        highest_privileges: true,
        // TODO: verificar que el Programador de tareas aplica esta lista de acceso completa en
        // todas las versiones de Windows 10/11.
        sddl: Some(format!(
            "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FRFX;;;{user_sid})"
        )),
        ..user_task(profile, exe, user_sid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredTask {
    pub name: String,
    pub exe: PathBuf,
    pub arguments: String,
    pub enabled: bool,
    pub next_run: Option<String>,
    pub last_run: Option<String>,
    pub last_result: Option<i32>,
}

/// Task Scheduler folder of the app (`ITaskService`).
pub trait TaskBackend {
    fn list(&self) -> Result<Vec<RegisteredTask>, String>;
    fn register(&self, spec: &TaskSpec) -> Result<(), String>;
    fn set_enabled(&self, name: &str, enabled: bool) -> Result<(), String>;
    fn delete(&self, name: &str) -> Result<(), String>;
    /// Deletes the folder and all its tasks.
    fn remove_folder(&self) -> Result<(), String>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub registered: Vec<String>,
    pub updated: Vec<String>,
    pub removed: Vec<String>,
    pub warnings: Vec<String>,
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .trim_matches('"')
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Leaves the registered tasks as the configuration says. With `force`, every user task is
/// written again (after saving a profile); without it, only what is missing or wrong is repaired
/// (at startup). Elevated tasks need UAC, so here they are only checked.
pub fn sync_tasks(
    config: &ScheduledConfig,
    catalog: &ScheduledCatalog,
    exe: &Path,
    user_sid: &str,
    backend: &dyn TaskBackend,
    force: bool,
) -> Result<SyncReport, String> {
    let registered = backend.list()?;
    let mut report = SyncReport::default();
    let wanted: Vec<&CleanProfile> = config
        .profiles
        .iter()
        .filter(|p| config.enabled && p.activo)
        .collect();

    for task in &registered {
        let keep = wanted.iter().any(|p| {
            task.name == user_task_name(&p.id)
                || (p.tarea_elevada && task.name == elevated_task_name(&p.id))
                // A pending retry survives a restart of the app, unless it has no reason left.
                || (task.name == retry_task_name(&p.id)
                    && !p.pausado
                    && p.condiciones.reintentos_max > 0
                    && same_path(&task.exe, exe))
        });
        if keep {
            continue;
        }
        match backend.delete(&task.name) {
            Ok(()) => report.removed.push(task.name.clone()),
            Err(e) if task.name.starts_with(ELEVATED_PREFIX) => report.warnings.push(format!(
                "La tarea elevada «{}» sobra y no se pudo eliminar sin permisos de administrador: {e}",
                task.name
            )),
            Err(e) => report
                .warnings
                .push(format!("No se pudo eliminar la tarea «{}»: {e}", task.name)),
        }
    }

    for p in &wanted {
        p.validate(catalog)?;
        let spec = user_task(p, exe, user_sid);
        match registered.iter().find(|t| t.name == spec.name) {
            None => {
                backend.register(&spec)?;
                report.registered.push(spec.name);
            }
            Some(t)
                if force
                    || !same_path(&t.exe, exe)
                    || t.arguments != spec.arguments
                    || t.enabled != spec.enabled =>
            {
                backend.register(&spec)?;
                report.updated.push(spec.name);
            }
            Some(_) => {}
        }
        if !p.tarea_elevada {
            continue;
        }
        let name = elevated_task_name(&p.id);
        match registered.iter().find(|t| t.name == name) {
            None => report.warnings.push(format!(
                "Falta la tarea elevada de «{}»: vuelve a crearla (requiere administrador).",
                p.nombre
            )),
            Some(t)
                if !same_path(&t.exe, exe)
                    || Some(&t.arguments)
                        != super::elevated::task_arguments(p, catalog).ok().as_ref() =>
            {
                report.warnings.push(format!(
                    "La tarea elevada de «{}» no coincide con el perfil: vuelve a crearla (requiere administrador).",
                    p.nombre
                ));
            }
            Some(_) => {}
        }
    }
    Ok(report)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskStatus {
    pub profile_id: String,
    pub elevated: bool,
    pub registered: bool,
    pub enabled: bool,
    pub next_run: Option<String>,
    pub last_run: Option<String>,
    pub last_result: Option<i32>,
}

pub fn task_statuses(config: &ScheduledConfig, registered: &[RegisteredTask]) -> Vec<TaskStatus> {
    let status = |id: &str, elevated: bool, name: String| {
        let task = registered.iter().find(|t| t.name == name);
        TaskStatus {
            profile_id: id.to_string(),
            elevated,
            registered: task.is_some(),
            enabled: task.is_some_and(|t| t.enabled),
            next_run: task.filter(|t| t.enabled).and_then(|t| t.next_run.clone()),
            last_run: task.and_then(|t| t.last_run.clone()),
            last_result: task.and_then(|t| t.last_result),
        }
    };
    config
        .profiles
        .iter()
        .flat_map(|p| {
            let mut out = vec![status(&p.id, false, user_task_name(&p.id))];
            if p.tarea_elevada {
                out.push(status(&p.id, true, elevated_task_name(&p.id)));
            }
            out
        })
        .collect()
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;

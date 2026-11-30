//! Task Scheduler through its COM API (`ITaskService`).

use chrono::{Duration as ChronoDuration, Local, NaiveDateTime, NaiveTime, TimeZone};
use std::path::PathBuf;
use windows::core::{Interface, BSTR, VARIANT};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, VARIANT_BOOL, VARIANT_FALSE, VARIANT_TRUE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::TaskScheduler::{
    IAction, IDailyTrigger, IExecAction, ILogonTrigger, IMonthlyTrigger, IRegisteredTask,
    ITaskDefinition, ITaskFolder, ITaskService, ITrigger, IWeeklyTrigger, TaskScheduler,
    TASK_ACTION_EXEC, TASK_CREATE_OR_UPDATE, TASK_INSTANCES_IGNORE_NEW,
    TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST, TASK_RUNLEVEL_LUA, TASK_TRIGGER_DAILY,
    TASK_TRIGGER_IDLE, TASK_TRIGGER_LOGON, TASK_TRIGGER_MONTHLY, TASK_TRIGGER_TIME,
    TASK_TRIGGER_WEEKLY,
};

use super::profile::Schedule;
use super::tasks::{RegisteredTask, TaskBackend, TaskSpec};
use super::TASK_FOLDER;

const TASK_ENUM_HIDDEN: i32 = 1;

pub struct ComTaskBackend;

fn text(e: windows::core::Error) -> String {
    format!("Programador de tareas: {}", e.message())
}

fn missing(e: &windows::core::Error) -> bool {
    e.code() == ERROR_FILE_NOT_FOUND.to_hresult() || e.code() == ERROR_PATH_NOT_FOUND.to_hresult()
}

fn flag(value: bool) -> VARIANT_BOOL {
    if value {
        VARIANT_TRUE
    } else {
        VARIANT_FALSE
    }
}

/// The COM objects live and die on a thread of their own, whatever the caller's apartment.
fn with_service<T: Send>(
    f: impl FnOnce(&ITaskService) -> windows::core::Result<T> + Send,
) -> Result<T, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                let out = unsafe {
                    CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
                        .and_then(|service| {
                            let none = VARIANT::default();
                            service.Connect(&none, &none, &none, &none)?;
                            f(&service)
                        })
                };
                if initialized {
                    unsafe { CoUninitialize() };
                }
                out.map_err(text)
            })
            .join()
            .unwrap_or_else(|_| Err("El hilo del Programador de tareas falló.".to_string()))
    })
}

fn folder(service: &ITaskService) -> windows::core::Result<Option<ITaskFolder>> {
    match unsafe { service.GetFolder(&BSTR::from(format!("\\{TASK_FOLDER}"))) } {
        Ok(f) => Ok(Some(f)),
        Err(e) if missing(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn folder_or_create(service: &ITaskService) -> windows::core::Result<ITaskFolder> {
    if let Some(f) = folder(service)? {
        return Ok(f);
    }
    // TODO: verificar que un usuario estándar puede crear la carpeta en equipos con directivas
    // que restringen la raíz del Programador de tareas.
    unsafe {
        let root = service.GetFolder(&BSTR::from("\\"))?;
        root.CreateFolder(&BSTR::from(TASK_FOLDER), &VARIANT::default())
    }
}

/// Local start: today if the time has not passed yet, tomorrow otherwise.
fn start_boundary(hour: u8, minute: u8) -> BSTR {
    let now = Local::now().naive_local();
    let time = NaiveTime::from_hms_opt(u32::from(hour), u32::from(minute), 0).unwrap_or_default();
    let mut day = now.date();
    if time <= now.time() {
        day += ChronoDuration::days(1);
    }
    boundary(NaiveDateTime::new(day, time))
}

fn boundary(at: NaiveDateTime) -> BSTR {
    BSTR::from(at.format("%Y-%m-%dT%H:%M:%S").to_string())
}

unsafe fn add_trigger(def: &ITaskDefinition, spec: &TaskSpec) -> windows::core::Result<()> {
    let triggers = def.Triggers()?;
    if let Some(once) = &spec.run_once {
        let t = triggers.Create(TASK_TRIGGER_TIME)?;
        t.SetStartBoundary(&boundary(once.at))?;
        t.SetEndBoundary(&boundary(once.expires))?;
        // Needs the end boundary above; without it the Task Scheduler rejects the task.
        def.Settings()?
            .SetDeleteExpiredTaskAfter(&BSTR::from("PT0S"))?;
        return t.SetEnabled(VARIANT_TRUE);
    }
    let trigger: ITrigger = match &spec.schedule {
        Schedule::Diaria { hora, minuto } => {
            let t = triggers.Create(TASK_TRIGGER_DAILY)?;
            t.SetStartBoundary(&start_boundary(*hora, *minuto))?;
            t.cast::<IDailyTrigger>()?.SetDaysInterval(1)?;
            t
        }
        Schedule::Semanal { dias, hora, minuto } => {
            let t = triggers.Create(TASK_TRIGGER_WEEKLY)?;
            t.SetStartBoundary(&start_boundary(*hora, *minuto))?;
            let weekly = t.cast::<IWeeklyTrigger>()?;
            weekly.SetWeeksInterval(1)?;
            weekly.SetDaysOfWeek(dias.iter().fold(0, |mask, d| mask | (1 << d)))?;
            t
        }
        Schedule::Mensual { dia, hora, minuto } => {
            let t = triggers.Create(TASK_TRIGGER_MONTHLY)?;
            t.SetStartBoundary(&start_boundary(*hora, *minuto))?;
            let monthly = t.cast::<IMonthlyTrigger>()?;
            monthly.SetDaysOfMonth(1 << (dia - 1))?;
            monthly.SetMonthsOfYear(0x0fff)?;
            t
        }
        Schedule::InicioSesion { retraso_min } => {
            let t = triggers.Create(TASK_TRIGGER_LOGON)?;
            let logon = t.cast::<ILogonTrigger>()?;
            // Without a user it would fire for anyone, which needs an administrator.
            logon.SetUserId(&BSTR::from(spec.user_sid.as_str()))?;
            logon.SetDelay(&BSTR::from(format!("PT{retraso_min}M")))?;
            t
        }
        Schedule::Inactividad => triggers.Create(TASK_TRIGGER_IDLE)?,
    };
    trigger.SetEnabled(VARIANT_TRUE)
}

unsafe fn build(service: &ITaskService, spec: &TaskSpec) -> windows::core::Result<ITaskDefinition> {
    let def = service.NewTask(0)?;
    let info = def.RegistrationInfo()?;
    info.SetAuthor(&BSTR::from("ScanCleaner"))?;
    info.SetDescription(&BSTR::from(spec.description.as_str()))?;

    let principal = def.Principal()?;
    principal.SetUserId(&BSTR::from(spec.user_sid.as_str()))?;
    // "Only when the user is logged on": no password is stored.
    principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
    principal.SetRunLevel(if spec.highest_privileges {
        TASK_RUNLEVEL_HIGHEST
    } else {
        TASK_RUNLEVEL_LUA
    })?;

    let s = def.Settings()?;
    s.SetEnabled(flag(spec.enabled))?;
    s.SetStartWhenAvailable(flag(spec.start_when_available))?;
    s.SetWakeToRun(flag(spec.wake_to_run))?;
    s.SetDisallowStartIfOnBatteries(flag(spec.disallow_start_if_on_batteries))?;
    s.SetStopIfGoingOnBatteries(flag(spec.stop_if_going_on_batteries))?;
    s.SetRunOnlyIfIdle(flag(spec.run_only_if_idle))?;
    s.SetExecutionTimeLimit(&BSTR::from(spec.execution_time_limit.as_str()))?;
    if spec.multiple_instances_ignore_new {
        s.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW)?;
    }
    s.SetPriority(spec.priority)?;
    let idle = s.IdleSettings()?;
    // TODO: verificar; la documentación indica que Windows reciente ignora estas duraciones. La
    // app comprueba además los minutos de inactividad por su cuenta.
    idle.SetIdleDuration(&BSTR::from(spec.idle_duration.as_str()))?;
    idle.SetWaitTimeout(&BSTR::from("PT1H"))?;
    idle.SetStopOnIdleEnd(flag(spec.stop_on_idle_end))?;
    idle.SetRestartOnIdle(VARIANT_FALSE)?;

    add_trigger(&def, spec)?;

    let action: IAction = def.Actions()?.Create(TASK_ACTION_EXEC)?;
    let exec = action.cast::<IExecAction>()?;
    exec.SetPath(&BSTR::from(spec.exe.to_string_lossy().as_ref()))?;
    exec.SetArguments(&BSTR::from(spec.arguments.as_str()))?;
    if let Some(dir) = spec.exe.parent() {
        exec.SetWorkingDirectory(&BSTR::from(dir.to_string_lossy().as_ref()))?;
    }
    Ok(def)
}

/// OLE date (days since 1899-12-30, local time); zero means "never".
fn ole_date(value: f64) -> Option<String> {
    // The scheduler reports "never run" as 1999-11-30.
    if value < 36_494.5 {
        return None;
    }
    let base = NaiveDateTime::new(
        chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?,
        NaiveTime::default(),
    );
    let local = base + ChronoDuration::seconds((value * 86_400.0).round() as i64);
    Local
        .from_local_datetime(&local)
        .earliest()
        .map(|d| d.to_rfc3339())
}

unsafe fn describe(task: &IRegisteredTask) -> windows::core::Result<RegisteredTask> {
    let mut exe = BSTR::default();
    let mut arguments = BSTR::default();
    if let Ok(exec) = task
        .Definition()?
        .Actions()?
        .get_Item(1)?
        .cast::<IExecAction>()
    {
        exec.Path(&mut exe)?;
        exec.Arguments(&mut arguments)?;
    }
    let last_run = task.LastRunTime().ok().and_then(ole_date);
    Ok(RegisteredTask {
        name: task.Name()?.to_string(),
        exe: PathBuf::from(exe.to_string()),
        arguments: arguments.to_string(),
        enabled: task.Enabled()?.as_bool(),
        next_run: task.NextRunTime().ok().and_then(ole_date),
        last_result: last_run.as_ref().and(task.LastTaskResult().ok()),
        last_run,
    })
}

impl TaskBackend for ComTaskBackend {
    fn list(&self) -> Result<Vec<RegisteredTask>, String> {
        with_service(|service| {
            let Some(f) = folder(service)? else {
                return Ok(Vec::new());
            };
            unsafe {
                let tasks = f.GetTasks(TASK_ENUM_HIDDEN)?;
                (1..=tasks.Count()?)
                    .map(|i| describe(&tasks.get_Item(&VARIANT::from(i))?))
                    .collect()
            }
        })
    }

    fn register(&self, spec: &TaskSpec) -> Result<(), String> {
        with_service(|service| {
            let f = folder_or_create(service)?;
            let sddl = spec
                .sddl
                .as_deref()
                .map_or_else(VARIANT::default, VARIANT::from);
            let none = VARIANT::default();
            unsafe {
                let def = build(service, spec)?;
                f.RegisterTaskDefinition(
                    &BSTR::from(spec.name.as_str()),
                    &def,
                    TASK_CREATE_OR_UPDATE.0,
                    &none,
                    &none,
                    TASK_LOGON_INTERACTIVE_TOKEN,
                    &sddl,
                )?;
            }
            Ok(())
        })
    }

    fn set_enabled(&self, name: &str, enabled: bool) -> Result<(), String> {
        with_service(|service| match folder(service)? {
            Some(f) => unsafe { f.GetTask(&BSTR::from(name))?.SetEnabled(flag(enabled)) },
            None => Ok(()),
        })
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        with_service(|service| match folder(service)? {
            Some(f) => match unsafe { f.DeleteTask(&BSTR::from(name), 0) } {
                Err(e) if missing(&e) => Ok(()),
                other => other,
            },
            None => Ok(()),
        })
    }

    fn remove_folder(&self) -> Result<(), String> {
        for task in self.list()? {
            self.delete(&task.name)?;
        }
        with_service(|service| unsafe {
            match service
                .GetFolder(&BSTR::from("\\"))?
                .DeleteFolder(&BSTR::from(TASK_FOLDER), 0)
            {
                Err(e) if missing(&e) => Ok(()),
                other => other,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::TaskScheduler::TASK_VALIDATE_ONLY;

    #[test]
    fn never_run_is_not_a_date() {
        assert_eq!(ole_date(0.0), None);
        assert_eq!(ole_date(36_494.0), None);
        assert!(ole_date(46_000.5).is_some_and(|d| d.starts_with("2025-12-09T12:00:00")));
    }

    /// Asks the real Task Scheduler to check the retry task without registering it.
    #[test]
    #[ignore = "needs the Task Scheduler of this computer; registers nothing"]
    fn the_task_scheduler_accepts_the_retry_task() {
        let p = super::super::profile::CleanProfile::default_weekly();
        let at = Local::now().naive_local() + ChronoDuration::minutes(30);
        let sid = crate::service::security::current_user_sid_string().unwrap();
        let spec = super::super::tasks::retry_task(
            &p,
            std::path::Path::new(r"C:\Windows\System32\whoami.exe"),
            &sid,
            1,
            at,
            at + ChronoDuration::hours(24),
        );
        let xml = with_service(|service| unsafe {
            let def = build(service, &spec)?;
            let mut xml = BSTR::default();
            def.XmlText(&mut xml)?;
            let none = VARIANT::default();
            // The validation may return no task: only an error code matters.
            let checked = service
                .GetFolder(&BSTR::from("\\"))?
                .RegisterTaskDefinition(
                    &BSTR::from(spec.name.as_str()),
                    &def,
                    TASK_VALIDATE_ONLY.0,
                    &none,
                    &none,
                    TASK_LOGON_INTERACTIVE_TOKEN,
                    &none,
                );
            if let Err(e) = checked {
                if e.code().is_err() {
                    return Err(e);
                }
            }
            Ok(xml.to_string())
        })
        .unwrap();
        assert!(xml.contains("<TimeTrigger>"), "{xml}");
        assert!(xml.contains("<EndBoundary>"), "{xml}");
        assert!(xml.contains("<DeleteExpiredTaskAfter>PT0S"), "{xml}");
        assert!(!xml.contains("<CalendarTrigger>"), "{xml}");
    }

    #[test]
    fn first_run_is_never_in_the_past() {
        let now = Local::now().naive_local();
        for h in [0, 12, 23] {
            let text = start_boundary(h, 59).to_string();
            let start = NaiveDateTime::parse_from_str(&text, "%Y-%m-%dT%H:%M:%S").unwrap();
            assert!(start > now && start <= now + ChronoDuration::days(1));
        }
    }
}

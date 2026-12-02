use super::*;
use std::cell::RefCell;

const SID: &str = "S-1-5-21-1-2-3-1001";

#[derive(Default)]
struct FakeBackend {
    tasks: RefCell<Vec<RegisteredTask>>,
    specs: RefCell<Vec<TaskSpec>>,
}

impl TaskBackend for FakeBackend {
    fn list(&self) -> Result<Vec<RegisteredTask>, String> {
        Ok(self.tasks.borrow().clone())
    }
    fn register(&self, spec: &TaskSpec) -> Result<(), String> {
        self.delete(&spec.name)?;
        self.specs.borrow_mut().push(spec.clone());
        self.tasks.borrow_mut().push(RegisteredTask {
            name: spec.name.clone(),
            exe: spec.exe.clone(),
            arguments: spec.arguments.clone(),
            enabled: spec.enabled,
            next_run: None,
            last_run: None,
            last_result: None,
        });
        Ok(())
    }
    fn set_enabled(&self, name: &str, enabled: bool) -> Result<(), String> {
        for t in self
            .tasks
            .borrow_mut()
            .iter_mut()
            .filter(|t| t.name == name)
        {
            t.enabled = enabled;
        }
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        self.tasks.borrow_mut().retain(|t| t.name != name);
        Ok(())
    }
    fn remove_folder(&self) -> Result<(), String> {
        self.tasks.borrow_mut().clear();
        Ok(())
    }
}

fn config() -> ScheduledConfig {
    ScheduledConfig {
        enabled: true,
        profiles: vec![CleanProfile::default_weekly()],
        ..ScheduledConfig::default()
    }
}

fn sync(cfg: &ScheduledConfig, exe: &str, b: &FakeBackend) -> SyncReport {
    let cat = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
    sync_tasks(cfg, &cat, Path::new(exe), SID, b, false).unwrap()
}

#[test]
fn default_profile_produces_the_documented_task() {
    let b = FakeBackend::default();
    sync(&config(), "C:/app/scancleaner.exe", &b);
    let specs = b.specs.borrow();
    let s = &specs[0];
    assert_eq!(
        s.arguments,
        "--scheduled-clean --profile mantenimiento-semanal"
    );
    assert!(s.enabled && s.start_when_available && !s.wake_to_run);
    assert!(s.disallow_start_if_on_batteries && s.stop_if_going_on_batteries);
    assert!(s.run_only_if_idle && s.stop_on_idle_end);
    assert_eq!(s.idle_duration, "PT10M");
    assert_eq!(s.execution_time_limit, "PT60M");
    assert!(s.multiple_instances_ignore_new && !s.highest_privileges);
    assert_eq!(s.user_sid, SID);
    assert_eq!(s.sddl, None);
}

#[test]
fn repairs_missing_moved_and_paused_tasks_and_removes_leftovers() {
    let b = FakeBackend::default();
    let mut cfg = config();
    assert_eq!(sync(&cfg, "C:/a.exe", &b).registered.len(), 1);
    assert_eq!(sync(&cfg, "C:/a.exe", &b), SyncReport::default());
    assert_eq!(sync(&cfg, "D:/b.exe", &b).updated.len(), 1);
    assert_eq!(b.list().unwrap()[0].exe, PathBuf::from("D:/b.exe"));
    cfg.profiles[0].pausado = true;
    sync(&cfg, "D:/b.exe", &b);
    assert!(!b.list().unwrap()[0].enabled);
    b.delete("clean.mantenimiento-semanal").unwrap();
    assert_eq!(sync(&cfg, "D:/b.exe", &b).registered.len(), 1);
    cfg.enabled = false;
    assert_eq!(sync(&cfg, "D:/b.exe", &b).removed.len(), 1);
    assert!(b.list().unwrap().is_empty());
}

#[test]
fn a_missing_elevated_task_only_warns() {
    let b = FakeBackend::default();
    let mut cfg = config();
    cfg.profiles[0].tarea_elevada = true;
    let r = sync(&cfg, "C:/a.exe", &b);
    assert_eq!(r.warnings.len(), 1);
    assert!(b.specs.borrow().iter().all(|s| !s.highest_privileges));
}

#[test]
fn a_pending_retry_is_kept_only_while_it_makes_sense() {
    let exe = r"D:\app\s.exe";
    let kept = |cfg: &ScheduledConfig, exe_now: &str| {
        let b = FakeBackend::default();
        let at = chrono::NaiveDateTime::default();
        let p = CleanProfile::default_weekly();
        b.register(&retry_task(&p, Path::new(exe), SID, 1, at, at))
            .unwrap();
        let report = sync(cfg, exe_now, &b);
        let name = retry_task_name(&p.id);
        let there = b.tasks.borrow().iter().any(|t| t.name == name);
        assert_ne!(there, report.removed.contains(&name));
        there
    };
    let with = |f: &dyn Fn(&mut ScheduledConfig)| {
        let mut cfg = config();
        f(&mut cfg);
        cfg
    };
    assert!(kept(&config(), exe));
    assert!(!kept(&config(), r"E:\otra\s.exe"));
    assert!(!kept(&with(&|c| c.enabled = false), exe));
    assert!(!kept(&with(&|c| c.profiles[0].pausado = true), exe));
    assert!(!kept(&with(&|c| c.profiles[0].activo = false), exe));
    assert!(!kept(&with(&|c| c.profiles.clear()), exe));
    assert!(!kept(
        &with(&|c| c.profiles[0].condiciones.reintentos_max = 0),
        exe
    ));
}

#[test]
fn only_the_retry_runs_once() {
    let p = CleanProfile::default_weekly();
    let exe = Path::new(r"D:\s.exe");
    assert!(user_task(&p, exe, SID).run_once.is_none());
    assert!(elevated_task(&p, exe, SID, String::new())
        .run_once
        .is_none());
}

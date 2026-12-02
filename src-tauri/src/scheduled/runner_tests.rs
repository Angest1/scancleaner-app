use super::super::evaluate::{DiskView, DriveSpace};
use super::super::recycle::{RecycleBin, RecycleEntry};
use super::super::stop::tests::FakeProbe;
use super::*;
use crate::dev_cleaner::schema::{DevCleanerConfig, DevScanReport};
use crate::storage::read_cleanup_logs;
use std::fs;
use std::time::SystemTime;

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;
const RUN_ID: &str = "6f2c1f0e-3f5b-4a57-9a51-2d2f0f7f6a01";

#[derive(Default)]
struct FakeRunner {
    processes: HashSet<String>,
}

impl CommandRunner for FakeRunner {
    fn run(&self, _: &str, _: &[&str], _: Option<&Path>, _: Duration) -> CommandOutput {
        CommandOutput {
            success: false,
            exit_code: None,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: false,
            not_found: true,
        }
    }
    fn running_processes(&self) -> HashSet<String> {
        self.processes.clone()
    }
}

#[derive(Default)]
struct FakeBin {
    entries: Vec<RecycleEntry>,
    removed: Mutex<Vec<String>>,
}

impl RecycleBin for FakeBin {
    fn list(&self) -> Result<Vec<RecycleEntry>, String> {
        Ok(self.entries.clone())
    }
    fn remove(&self, entry: &RecycleEntry) -> Result<(), String> {
        self.removed.lock().unwrap().push(entry.id.clone());
        Ok(())
    }
}

/// Records what would be deleted; deletes nothing.
#[derive(Default)]
struct FakeExecutor {
    ran: Mutex<Vec<DevCandidate>>,
    fail: Vec<&'static str>,
}

impl FakeExecutor {
    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .ran
            .lock()
            .unwrap()
            .iter()
            .map(|c| {
                Path::new(&c.path)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        v.sort();
        v
    }
}

impl CleanupExecutor for FakeExecutor {
    fn run(&self, c: &DevCandidate, _: &str) -> ItemOutcome {
        self.ran.lock().unwrap().push(c.clone());
        let failed = self.fail.iter().any(|f| c.path.ends_with(f));
        ItemOutcome {
            status: if failed {
                "failed"
            } else {
                "deleted_permanent"
            }
            .to_string(),
            freed: if failed { 0 } else { c.size_bytes },
            detail: failed.then(|| "acceso denegado".to_string()),
        }
    }
    fn drain_trash(&self, _: &Path) -> Result<(), String> {
        panic!("no hay papelera interna en estos tests");
    }
}

/// `GetDiskFreeSpaceEx`: the first reading of a drive is the "before".
struct FakeSpace(Mutex<Vec<u64>>);

impl DiskSpaceProvider for FakeSpace {
    fn query_space(&self, _: &str) -> Option<(u64, u64)> {
        let mut g = self.0.lock().unwrap();
        let free = if g.len() > 1 { g.remove(0) } else { g[0] };
        Some((1 << 40, free))
    }
}

struct World {
    temp: tempfile::TempDir,
    logs: tempfile::TempDir,
    catalog: ScheduledCatalog,
    runner: FakeRunner,
    bin: FakeBin,
    executor: FakeExecutor,
    probe: FakeProbe,
    space: FakeSpace,
    in_use: Vec<&'static str>,
    candidates: Vec<DevCandidate>,
    attended: bool,
    pct_free: u64,
    steam_root: Option<PathBuf>,
}

impl World {
    fn new() -> Self {
        Self {
            temp: tempfile::tempdir().unwrap(),
            logs: tempfile::tempdir().unwrap(),
            catalog: ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap(),
            runner: FakeRunner::default(),
            bin: FakeBin::default(),
            executor: FakeExecutor::default(),
            probe: FakeProbe::idle_forever(),
            space: FakeSpace(Mutex::new(vec![1000, 1700])),
            in_use: Vec::new(),
            candidates: Vec::new(),
            attended: false,
            pct_free: 50,
            steam_root: None,
        }
    }

    fn file(&self, rel: &str, age_secs: u64) -> PathBuf {
        let path = self.temp.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"datos de prueba").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(age_secs))
            .unwrap();
        path
    }

    fn with<R>(&self, f: impl FnOnce(&RunDeps) -> R) -> R {
        let root = volume_root_of_path(self.temp.path()).unwrap();
        let expand = |t: &str| (t == "%TEMP%").then(|| self.temp.path().to_path_buf());
        let report = |cfg: &DevCleanerConfig| {
            Ok(DevScanReport {
                is_elevated: false,
                total_recoverable_bytes: 0,
                safe_recoverable_bytes: 0,
                review_recoverable_bytes: 0,
                running_dev_processes: Vec::new(),
                configured_roots: Vec::new(),
                min_project_age_days: cfg.min_project_age_days,
                docker_wsl_info: crate::dev_cleaner::resolver::build_docker_wsl_info(&self.runner),
                candidates: self
                    .candidates
                    .iter()
                    .filter(|c| !cfg.disabled_rule_ids.contains(&c.rule_id))
                    .cloned()
                    .collect(),
                warnings: Vec::new(),
            })
        };
        let in_use = |p: &Path| self.in_use.iter().any(|n| p.ends_with(n));
        f(&RunDeps {
            eval: EvalDeps {
                catalog: &self.catalog,
                view: &DiskView,
                dev_config: DevCleanerConfig::default(),
                report: &report,
                runner: &self.runner,
                recycle: &self.bin,
                expand: &expand,
                drives: vec![DriveSpace {
                    root,
                    total: 100,
                    free: self.pct_free,
                }],
                steam_root: self.steam_root.clone(),
                now_ts: Utc::now().timestamp(),
            },
            executor: &self.executor,
            space: &self.space,
            probe: &self.probe,
            in_use: &in_use,
            log_dir: self.logs.path().to_path_buf(),
            attended: self.attended,
            on_progress: &|_, _| {},
        })
    }

    fn run(&self, profile: &CleanProfile) -> RunSummary {
        self.with(|d| run_profile(profile, RunMode::User, d, RUN_ID))
    }

    fn evaluate(&self, profile: &CleanProfile) -> Evaluation {
        self.with(|d| evaluate_profile(profile, RunMode::User, &d.eval))
    }

    /// What the existing analysis would report for a rule.
    fn candidate(&self, rule_id: &str, path: &Path, age_days: Option<u64>) -> DevCandidate {
        let rule = self.catalog.get(rule_id).unwrap();
        DevCandidate {
            id: format!("{rule_id}:x"),
            rule_id: rule_id.to_string(),
            nombre: rule.nombre.clone(),
            categoria: rule.categoria,
            tipo: rule.tipo,
            nivel: rule.nivel,
            path: path.to_string_lossy().into_owned(),
            extra_paths: Vec::new(),
            delete_dir_contents_only: false,
            project_name: None,
            project_root: None,
            project_age_days: age_days,
            no_git_repo: false,
            size_bytes: 5_000,
            item_count: 1,
            last_modified_ts: 1,
            method: rule.metodo.tipo,
            command: None,
            pre_commands: vec![vec!["gradle".to_string(), "--stop".to_string()]],
            allow_recycle_bin_option: false,
            requires_admin: rule.precondiciones.requires_admin,
            blocking_processes_running: Vec::new(),
            blocking_processes_spec: Vec::new(),
            warning: None,
            blocked_reason: None,
            como_regenerar: String::new(),
            preselected: false,
        }
    }
}

fn profile(rules: &[&str]) -> CleanProfile {
    let mut p = CleanProfile::default_weekly();
    p.reglas = rules
        .iter()
        .map(|r| super::super::profile::ProfileRule::new(r, None))
        .collect();
    p
}

#[test]
fn temp_keeps_recent_in_use_linked_and_protected_files() {
    let mut w = World::new();
    w.file("viejo.tmp", 25 * HOUR);
    w.file("reciente.tmp", 23 * HOUR);
    w.file("abierto.tmp", 50 * HOUR);
    w.file("todo-viejo/a.tmp", 50 * HOUR);
    w.file("mezcla/viejo2.tmp", 50 * HOUR);
    w.file("mezcla/reciente2.tmp", HOUR);
    w.file("repo/.git/HEAD", 50 * HOUR);
    w.file("repo/trabajo.txt", 50 * HOUR);
    w.in_use = vec!["abierto.tmp"];

    let s = w.run(&profile(&["sys-user-temp"]));
    let names = w.executor.names();
    assert_eq!(names, ["todo-viejo", "viejo.tmp", "viejo2.tmp"]);
    assert_eq!(s.outcome, RunOutcome::Exito, "{s:?}");
    assert_eq!((s.items_ok, s.items_skipped), (3, 1));
    assert_eq!(s.real_freed_bytes, 700);
    assert!(w.temp.path().join("viejo.tmp").exists(), "nada se borra");
}

#[test]
fn temp_age_cannot_be_lowered_by_a_tampered_profile() {
    let w = World::new();
    w.file("reciente.tmp", 2 * HOUR);
    let mut p = profile(&["sys-user-temp"]);
    p.reglas[0].antiguedad_min_horas = Some(0);
    w.run(&p);
    assert!(w.executor.names().is_empty());
}

#[test]
fn item_touched_after_the_analysis_is_left_alone() {
    let w = World::new();
    let path = w.file("viejo.tmp", 50 * HOUR);
    w.with(|d| {
        let eval = evaluate_profile(&profile(&["sys-user-temp"]), RunMode::User, &d.eval);
        assert_eq!(eval.items.len(), 1);
        fs::write(&path, b"modificado ahora").unwrap();
        let out = run_item(d, &eval.items[0], RUN_ID);
        assert_eq!(out[0].status, "skipped");
    });
    assert!(w.executor.names().is_empty());
}

#[test]
fn file_held_by_another_handle_is_in_use() {
    use super::super::evaluate::file_in_use;
    let w = World::new();
    let path = w.file("x.tmp", 0);
    assert!(!file_in_use(&path));
    let held = fs::File::open(&path).unwrap();
    assert!(file_in_use(&path));
    drop(held);
}

#[test]
fn recycle_bin_only_removes_items_older_than_thirty_days() {
    let mut w = World::new();
    let now = Utc::now().timestamp();
    let entry = |id: &str, age: u64| RecycleEntry {
        id: id.to_string(),
        original_path: w.temp.path().join(id),
        bytes: 10,
        deleted_ts: if age == 0 { 0 } else { now - age as i64 },
    };
    // Unknown date (0) counts as recent.
    let entries = vec![
        entry("viejo", 31 * DAY),
        entry("nuevo", 29 * DAY),
        entry("sin-fecha", 0),
    ];
    w.bin.entries = entries;
    let s = w.run(&profile(&["prog-papelera-antigua"]));
    assert_eq!(*w.bin.removed.lock().unwrap(), ["viejo"]);
    assert_eq!(s.freed_bytes, 10);
}

#[test]
fn review_rules_run_only_when_promoted_and_never_rules_never() {
    let mut w = World::new();
    let dir = w.temp.path().join("node_modules");
    let old = w.candidate("proj-node-modules", &dir, Some(200));
    w.candidates = vec![old];

    let mut p = profile(&["proj-node-modules"]);
    let s = w.run(&p);
    assert!(w.executor.names().is_empty());
    assert_eq!(s.review_bytes, 5_000, "se informa para revisar");

    p.reglas[0].promovida_en = Some("2026-01-01T00:00:00Z".to_string());
    let s = w.run(&p);
    assert_eq!(w.executor.names(), ["node_modules"]);
    assert_eq!(s.review_bytes, 0);
    // Pre-commands would stop processes.
    assert!(w.executor.ran.lock().unwrap()[0].pre_commands.is_empty());

    w.executor.ran.lock().unwrap().clear();
    w.candidates[0].project_age_days = Some(60);
    w.run(&p);
    assert!(
        w.executor.names().is_empty(),
        "proyecto activo hace 60 días"
    );

    w.candidates[0].project_age_days = Some(200);
    w.catalog
        .catalog
        .rules
        .iter_mut()
        .find(|r| r.id == "proj-node-modules")
        .unwrap()
        .nivel = crate::dev_cleaner::schema::SafetyLevel::Nunca;
    w.run(&p);
    assert!(w.executor.names().is_empty(), "nivel nunca");
}

#[test]
fn no_profile_combination_runs_unpromoted_review_rules() {
    let mut w = World::new();
    let ids: Vec<String> = w.catalog.rules().map(|r| r.id.clone()).collect();
    let dir = w.temp.path().join("x");
    w.candidates = ids
        .iter()
        .map(|id| w.candidate(id, &dir, Some(500)))
        .collect();
    for attended in [false, true] {
        w.attended = attended;
        // The staging folder of the real drive is out of reach of these tests.
        let all: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| *id != "prog-trash-pendiente")
            .collect();
        w.run(&profile(&all));
    }
    let ran = w.executor.ran.lock().unwrap();
    assert!(!ran.is_empty());
    for c in ran.iter() {
        assert_eq!(
            w.catalog.get(&c.rule_id).unwrap().nivel,
            crate::dev_cleaner::schema::SafetyLevel::Seguro,
            "{}",
            c.rule_id
        );
        assert!(!c.requires_admin, "{}", c.rule_id);
    }
}

#[test]
fn preview_matches_what_the_run_deletes() {
    let w = World::new();
    w.file("a.tmp", 30 * HOUR);
    w.file("dir/b.tmp", 30 * HOUR);
    w.file("nuevo.tmp", HOUR);
    let p = profile(&["sys-user-temp"]);
    let eval = w.evaluate(&p);
    let mut previewed: Vec<String> = eval
        .items
        .iter()
        .map(|i| i.candidate.path.clone())
        .collect();
    previewed.sort();
    let s = w.run(&p);
    let mut ran: Vec<String> = w
        .executor
        .ran
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.path.clone())
        .collect();
    ran.sort();
    assert_eq!(previewed.len(), 2);
    assert_eq!(previewed, ran);
    assert_eq!(s.estimated_bytes, eval.estimated_bytes());
    assert_eq!(s.freed_bytes, eval.estimated_bytes());
}

#[test]
fn blocking_process_skips_the_rule_and_is_logged() {
    let mut w = World::new();
    w.file("viejo.tmp", 30 * HOUR);
    w.catalog
        .catalog
        .rules
        .iter_mut()
        .find(|r| r.id == "sys-user-temp")
        .unwrap()
        .precondiciones
        .blocking_processes = vec!["bloqueante.exe".to_string()];
    w.runner.processes.insert("bloqueante.exe".to_string());
    let s = w.run(&profile(&["sys-user-temp"]));
    assert!(w.executor.names().is_empty());
    assert!(s.skipped_rules[0].motivo.contains("bloqueante"));
    let log = read_cleanup_logs(w.logs.path(), 10);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].status, "skipped");
    assert_eq!(log[0].origen.as_deref(), Some("programado"));
    assert_eq!(log[0].perfil_id.as_deref(), Some("mantenimiento-semanal"));
}

#[test]
fn docker_is_never_started() {
    let w = World::new();
    let s = w.run(&profile(&["prog-docker-builder-poda"]));
    assert!(w.executor.names().is_empty());
    assert_eq!(s.skipped_rules.len(), 1);
}

/// What the user reads in Spanish.
fn es(message: &str) -> String {
    crate::i18n::resolve_in("es", message)
}

#[test]
fn threshold_free_space_and_drives_hold_the_profile_back() {
    let mut w = World::new();
    w.file("viejo.tmp", 30 * HOUR);
    let mut p = profile(&["sys-user-temp"]);
    p.reglas[0].umbral_mb = Some(1);
    assert!(es(&w.run(&p).skipped_rules[0].motivo).contains("umbral"));

    p.reglas[0].umbral_mb = None;
    p.condiciones.espacio_libre_menor_pct = Some(10);
    let s = w.run(&p);
    assert_eq!(s.outcome, RunOutcome::Omitida);
    w.pct_free = 5;
    assert_eq!(w.run(&p).outcome, RunOutcome::Exito);
    assert_eq!(w.executor.names(), ["viejo.tmp"]);
}

#[test]
fn time_limit_and_end_of_idleness_stop_between_items() {
    let p = profile(&["sys-user-temp"]);
    for by_idle in [false, true] {
        let w = World::new();
        for i in 0..5 {
            w.file(&format!("{i}.tmp"), 30 * HOUR);
        }
        if by_idle {
            // Idle at the start and before the first items; then the user is back.
            *w.probe.idle.lock().unwrap() = vec![900, 901, 902, 1];
        } else {
            *w.probe.elapsed.lock().unwrap() = vec![0, 10, 3600];
        }
        let s = w.run(&p);
        assert_eq!(s.outcome, RunOutcome::Parcial, "{s:?}");
        let done = w.executor.names().len();
        assert!((1..5).contains(&done), "{done}");
        assert_eq!(done + s.pending_items, 5);
        let reason = es(&s.reason.unwrap());
        assert!(reason.contains("pendiente"), "{reason}");
    }
}

#[test]
fn run_on_battery_does_nothing_unless_attended() {
    let mut w = World::new();
    w.file("viejo.tmp", 30 * HOUR);
    *w.probe.battery.lock().unwrap() = true;
    let p = profile(&["sys-user-temp"]);
    let s = w.run(&p);
    assert_eq!(s.outcome, RunOutcome::Omitida);
    assert!(w.executor.names().is_empty());
    w.attended = true;
    assert_eq!(w.run(&p).outcome, RunOutcome::Exito);
}

#[test]
fn exit_codes_tell_success_partial_and_error_apart() {
    let p = profile(&["sys-user-temp"]);
    let mut w = World::new();
    w.file("a.tmp", 30 * HOUR);
    w.file("b.tmp", 30 * HOUR);
    assert_eq!(w.run(&p).outcome.exit_code(), 0);
    w.executor.fail = vec!["a.tmp"];
    let partial = w.run(&p);
    assert_eq!(partial.outcome.exit_code(), 3);
    assert!(partial.errors[0].contains("acceso denegado"));
    w.executor.fail = vec!["a.tmp", "b.tmp"];
    assert_eq!(w.run(&p).outcome.exit_code(), 4);
    assert_eq!(RunOutcome::Omitida.exit_code(), 5);
    assert_eq!(RunOutcome::Pospuesta.exit_code(), 6);
}

#[test]
fn a_game_postpones_the_run_unless_the_user_started_it() {
    let p = profile(&["sys-user-temp"]);
    let mut w = World::new();
    w.file("viejo.tmp", 30 * HOUR);
    *w.probe.game.lock().unwrap() = vec![true];
    let s = w.run(&p);
    assert_eq!(s.outcome, RunOutcome::Pospuesta);
    assert!(w.executor.names().is_empty());
    assert!(s.skipped_rules.is_empty(), "ni siquiera se evalúa");
    assert!(!should_notify(&NotifyPolicy::Siempre, &s));
    w.attended = true;
    assert_eq!(w.run(&p).outcome, RunOutcome::Exito);
    assert_eq!(w.executor.names(), ["viejo.tmp"]);
}

#[test]
fn a_game_that_starts_halfway_leaves_the_rest_for_later() {
    let w = World::new();
    for i in 0..5 {
        w.file(&format!("{i}.tmp"), 30 * HOUR);
    }
    // At the start, after the wait and before the first two items: no game yet.
    *w.probe.game.lock().unwrap() = vec![false, false, false, false, true];
    let s = w.run(&profile(&["sys-user-temp"]));
    assert_eq!(s.outcome, RunOutcome::Pospuesta, "{s:?}");
    assert_eq!((s.items_ok, s.pending_items), (2, 3));
    assert_eq!(w.executor.names().len(), 2);
    assert!(es(&s.reason.unwrap()).contains("Quedan 3"));
}

/// The Steam rule as if it were verified, on a temporary Steam folder.
fn steam_world() -> (World, String, PathBuf) {
    let mut w = World::new();
    let cache = w.temp.path().join("steamapps/shadercache/252950");
    w.file("steamapps/shadercache/252950/x.bin", 30 * HOUR);
    let mut rule = crate::gaming::cleaning::all_rules()
        .unwrap()
        .into_iter()
        .find(|r| r.id == "gaming-steam-shader-cache")
        .unwrap();
    rule.enabled = true;
    rule.verificado.as_mut().unwrap().builds = vec!["19045.6466".to_string()];
    let id = rule.id.clone();
    w.catalog = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer)
        .unwrap()
        .with_rule(rule, 19045);
    w.steam_root = Some(w.temp.path().to_path_buf());
    (w, id, cache)
}

fn promoted(id: &str) -> CleanProfile {
    let mut p = profile(&[id]);
    p.reglas[0].promovida_en = Some("2026-11-30T00:00:00Z".to_string());
    p
}

#[test]
fn a_gaming_rule_runs_only_when_the_user_promoted_it() {
    let (w, id, cache) = steam_world();
    let s = w.run(&profile(&[&id]));
    assert!(w.executor.names().is_empty());
    assert!(es(&s.skipped_rules[0].motivo).contains("revisión"));

    let p = promoted(&id);
    let eval = w.evaluate(&p);
    assert_eq!(eval.items.len(), 1);
    assert!(!eval.items[0].candidate.preselected);
    assert_eq!(w.run(&p).outcome, RunOutcome::Exito);
    assert_eq!(w.executor.names(), ["252950"]);
    assert!(cache.join("x.bin").exists(), "nada se borra");
}

#[test]
fn steam_or_a_game_hold_back_a_gaming_rule_even_when_the_user_starts_the_run() {
    for blocking in ["steam.exe", crate::gaming::activity::GAME_RUNNING] {
        let (mut w, id, _) = steam_world();
        w.attended = true;
        w.runner.processes.insert(blocking.to_string());
        let s = w.run(&promoted(&id));
        assert!(w.executor.names().is_empty(), "{blocking}");
        assert!(
            es(&s.skipped_rules[0].motivo).contains(&es(blocking)),
            "{s:?}"
        );
    }
}

#[test]
fn errors_always_notify_and_success_follows_the_profile() {
    let p = profile(&[]);
    let with = |outcome, freed| {
        let mut s = RunSummary::new(&p, RunMode::User, RUN_ID).finish(outcome, None);
        s.real_freed_bytes = freed;
        s
    };
    let never = NotifyPolicy::Nunca;
    assert!(should_notify(&never, &with(RunOutcome::Error, 0)));
    assert!(should_notify(&never, &with(RunOutcome::Parcial, 0)));
    assert!(!should_notify(&never, &with(RunOutcome::Exito, u64::MAX)));
    assert!(should_notify(
        &NotifyPolicy::Siempre,
        &with(RunOutcome::Exito, 0)
    ));
    let over = NotifyPolicy::SiLiberaMas { mb: 1 };
    assert!(!should_notify(&over, &with(RunOutcome::Exito, 1 << 20)));
    assert!(should_notify(
        &over,
        &with(RunOutcome::Exito, (1 << 20) + 1)
    ));
}

/// The real executor on a temporary tree: the protection check stays in the path.
#[test]
fn pipeline_executor_refuses_protected_and_unrelated_paths() {
    let w = World::new();
    let exec = PipelineExecutor {
        catalog: &w.catalog,
        runner: &w.runner,
        log_dir: w.logs.path().to_path_buf(),
    };
    let windows = Path::new(r"C:\Windows\System32");
    let mut c = w.candidate("sys-user-temp", windows, None);
    c.pre_commands.clear();
    let out = with_scheduled_log("perfil", || exec.run(&c, RUN_ID));
    assert_eq!(out.status, "blocked", "{out:?}");
    assert!(exec.drain_trash(windows).is_err());
    assert!(exec.drain_trash(w.temp.path()).is_err());
    let log = read_cleanup_logs(w.logs.path(), 5);
    assert_eq!(log[0].perfil_id.as_deref(), Some("perfil"));
}

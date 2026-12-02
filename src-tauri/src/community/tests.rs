use super::*;
use crate::cleaner::guardrails::SandboxGuard;
use crate::dev_cleaner::executor::{build_dev_cleanup_plan, execute_dev_cleanup_plan};
use crate::dev_cleaner::process::CommandOutput;
use crate::dev_cleaner::schema::{DevPreviewItemInput, DevPreviewRequest};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;

struct Runner(HashSet<String>);

impl CommandRunner for Runner {
    fn run(&self, _: &str, _: &[&str], _: Option<&Path>, _: Duration) -> CommandOutput {
        panic!("community tests never launch anything");
    }
    fn running_processes(&self) -> HashSet<String> {
        self.0.clone()
    }
}

fn running(names: &[&str]) -> Runner {
    Runner(names.iter().map(|n| n.to_ascii_lowercase()).collect())
}

/// Roots and the installed programs list of a fake computer inside a temporary folder.
struct Fake {
    dir: tempfile::TempDir,
    programs: Vec<String>,
    profile: Option<PathBuf>,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["Local", "Roaming", "Local/Temp"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Self {
            dir,
            programs: Vec::new(),
            profile: None,
        }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }
    fn file(&self, rel: &str) {
        fs::create_dir_all(self.path(rel).parent().unwrap()).unwrap();
        fs::write(self.path(rel), b"12345").unwrap();
    }
}

impl Env for Fake {
    fn root(&self, name: &str) -> Option<PathBuf> {
        Some(self.path(match name {
            "APPDATA" => "Roaming",
            "TEMP" => "Local/Temp",
            _ => "Local",
        }))
    }
    fn profile(&self) -> Option<PathBuf> {
        Some(
            self.profile
                .clone()
                .unwrap_or_else(|| self.dir.path().to_path_buf()),
        )
    }
    fn uninstall_names(&self) -> Vec<String> {
        self.programs.clone()
    }
}

fn spec() -> BlacklistNeverSpec {
    DevRulesCatalog::load_embedded().unwrap().blacklist_never
}

fn app() -> Value {
    json!({
        "schemaVersion": 1,
        "id": "demo",
        "nombre": "Demo",
        "mantenedores": ["octocat"],
        "deteccion": { "carpetas": ["%LOCALAPPDATA%\\Demo"], "desinstalar": ["Demo App"] },
        "carpetasApp": ["%LOCALAPPDATA%\\Demo"],
        "limpiadores": [{
            "id": "demo-cache",
            "nombre": key("demo-cache", "name"),
            "rutas": ["%LOCALAPPDATA%\\Demo\\Cache"],
            "nivel": "revisar",
            "procesos": ["Demo.exe"],
            "queSePierde": key("demo-cache", "loses"),
            "evidencia": {
                "texto": key("demo-cache", "evidence"),
                "fecha": "2026-12-01",
                "builds": ["19045.6466"]
            }
        }]
    })
}

fn parse(v: &Value) -> Result<CleanerFile, String> {
    serde_json::from_value::<CleanerFile>(v.clone()).map_err(|e| e.to_string())
}

fn check(v: &Value) -> Result<(), String> {
    parse(v)?.validate(&spec())
}

fn with(edit: impl FnOnce(&mut Value)) -> Value {
    let mut v = app();
    edit(&mut v);
    v
}

#[test]
fn the_embedded_catalog_is_valid_and_every_text_exists_in_both_languages() {
    let files = load_all().unwrap();
    assert_eq!(files.len(), EMBEDDED.len());
    for c in files.iter().flat_map(|f| &f.limpiadores) {
        for text in [&c.nombre, &c.que_se_pierde, &c.evidencia.texto] {
            for lang in ["en", "es"] {
                assert_ne!(crate::i18n::resolve_in(lang, text), *text, "{lang} {text}");
            }
        }
    }
    for lang in ["en", "es"] {
        let generic = "[[community.winapp2.loses]]";
        assert_ne!(crate::i18n::resolve_in(lang, generic), generic);
    }
}

#[test]
fn every_file_of_the_folder_is_embedded() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cleaners/apps");
    let mut found: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    let mut embedded: Vec<String> = EMBEDDED.iter().map(|(n, _)| format!("{n}.json")).collect();
    embedded.sort();
    assert_eq!(found, embedded);
}

#[test]
fn new_cleaners_are_to_review_and_the_catalog_never_preselects() {
    for c in load_all().unwrap().iter().flat_map(|f| &f.limpiadores) {
        assert_eq!(c.nivel, SafetyLevel::Revisar, "{}", c.id);
        assert!(c.promovido_por.is_none());
    }
}

#[test]
fn a_valid_file_passes_and_the_check_is_not_vacuous() {
    assert!(check(&app()).is_ok());
}

#[test]
fn routes_outside_the_allowed_roots_or_the_app_folder_are_rejected() {
    for route in [
        r"C:\Users\x\AppData\Local\Demo\Cache",
        r"%USERPROFILE%\Demo\Cache",
        r"%PROGRAMDATA%\Demo\Cache",
        r"%LOCALAPPDATA%\Demo\..\Other\Cache",
        r"%LOCALAPPDATA%\*\Cache",
        r"%LOCALAPPDATA%\Demo\*",
        r"%LOCALAPPDATA%\Demo",
        r"%LOCALAPPDATA%\Other\Cache",
        r"%APPDATA%\Demo\Cache",
        r"%LOCALAPPDATA%",
        r"HKEY_CURRENT_USER\Software\Demo",
        // 8.3 aliases: `MICROS~1` is `Microsoft` and would empty `Microsoft\Windows`.
        r"%LOCALAPPDATA%\MICROS~1\Windows",
        r"%LOCALAPPDATA%\Demo\CACHE~1",
        // Browsers have their own phase.
        r"%LOCALAPPDATA%\Demo\Chromium\Cache",
        r"%LOCALAPPDATA%\Google\Chrome\User Data",
        r"%APPDATA%\Mozilla\Firefox\Profiles",
        r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\Cache",
        r"%APPDATA%\Opera Software\Opera Stable\Cache",
    ] {
        let v = with(|v| v["limpiadores"][0]["rutas"] = json!([route]));
        assert!(check(&v).is_err(), "{route}");
    }
    let alias = with(|v| {
        v["carpetasApp"] = json!([r"%LOCALAPPDATA%\MICROS~1"]);
        v["limpiadores"][0]["rutas"] = json!([r"%LOCALAPPDATA%\MICROS~1\Windows"]);
    });
    assert!(check(&alias).is_err());
}

#[test]
fn an_app_folder_cannot_be_a_root_or_a_shared_parent() {
    for folder in [
        r"%LOCALAPPDATA%",
        r"%LOCALAPPDATA%\Microsoft",
        r"%LOCALAPPDATA%\Packages",
    ] {
        let v = with(|v| {
            v["carpetasApp"] = json!([folder]);
            v["limpiadores"][0]["rutas"] = json!([format!(r"{folder}\Demo\Cache")]);
        });
        assert!(check(&v).is_err(), "{folder}");
    }
}

#[test]
fn routes_that_cross_the_never_list_are_rejected() {
    for route in [
        r"%LOCALAPPDATA%\Demo\.git",
        r"%LOCALAPPDATA%\Demo\x\.env",
        r"%LOCALAPPDATA%\Demo\postgres",
        r"%LOCALAPPDATA%\Demo\docker\volumes",
        r"%LOCALAPPDATA%\Demo\data.vhdx",
        r"%LOCALAPPDATA%\Demo\main.rs",
    ] {
        let v = with(|v| v["limpiadores"][0]["rutas"] = json!([route]));
        let e = check(&v).unwrap_err();
        assert!(e.contains("never list"), "{route}: {e}");
    }
}

#[test]
fn registry_commands_and_unknown_fields_have_no_place_in_the_format() {
    for (field, value) in [
        ("registro", json!(["HKCU\\Software\\Demo"])),
        ("comando", json!(["cmd", "/c", "del"])),
        ("metodo", json!("borrado-permanente")),
    ] {
        let v = with(|v| v["limpiadores"][0][field] = value);
        assert!(parse(&v).is_err(), "{field}");
    }
}

#[test]
fn levels_ids_texts_and_evidence_are_enforced() {
    let cases: Vec<(&str, Value)> = vec![
        (
            "nunca",
            with(|v| v["limpiadores"][0]["nivel"] = json!("nunca")),
        ),
        (
            "seguro sin promocion",
            with(|v| v["limpiadores"][0]["nivel"] = json!("seguro")),
        ),
        (
            "promovido por un extraño",
            with(|v| {
                v["limpiadores"][0]["nivel"] = json!("seguro");
                v["limpiadores"][0]["promovidoPor"] = json!("alguien");
            }),
        ),
        (
            "id ajeno a la app",
            with(|v| v["limpiadores"][0]["id"] = json!("otra-cache")),
        ),
        ("sin mantenedores", with(|v| v["mantenedores"] = json!([]))),
        (
            "texto literal",
            with(|v| v["limpiadores"][0]["nombre"] = json!("Mi caché")),
        ),
        (
            "sin builds",
            with(|v| v["limpiadores"][0]["evidencia"]["builds"] = json!([])),
        ),
        (
            "fecha",
            with(|v| v["limpiadores"][0]["evidencia"]["fecha"] = json!("ayer")),
        ),
        (
            "url insegura",
            with(|v| v["limpiadores"][0]["evidencia"]["url"] = json!("http://x.test")),
        ),
        (
            "proceso",
            with(|v| v["limpiadores"][0]["procesos"] = json!(["..\\x.bat"])),
        ),
        (
            "deshabilitado sin TODO",
            with(|v| v["limpiadores"][0]["enabled"] = json!(false)),
        ),
    ];
    for (name, v) in cases {
        assert!(check(&v).is_err(), "{name}");
    }
    let promoted = with(|v| {
        v["limpiadores"][0]["nivel"] = json!("seguro");
        v["limpiadores"][0]["promovidoPor"] = json!("octocat");
    });
    // Only ids in the closed list (empty today) can be `seguro`, whoever signs.
    assert!(check(&promoted).is_err());
    assert!(parse(&promoted)
        .unwrap()
        .validate_with(&spec(), &["demo-cache"])
        .is_ok());
    assert!(PROMOTABLE.is_empty());
    let waiting = with(|v| {
        v["limpiadores"][0]["enabled"] = json!(false);
        v["limpiadores"][0]["todo"] = json!("TODO: verificar en un equipo con Demo");
        v["limpiadores"][0]["evidencia"]["builds"] = json!([]);
    });
    assert!(check(&waiting).is_ok());
}

#[test]
fn ids_must_be_unique_across_the_catalog_and_the_application_rules() {
    let base = DevRulesCatalog::load_embedded().unwrap();
    let ids: Vec<&str> = base.rules.iter().map(|r| r.id.as_str()).collect();
    let all: Vec<String> = load_all()
        .unwrap()
        .iter()
        .flat_map(|f| f.limpiadores.iter().map(|c| c.id.clone()))
        .collect();
    let unique: HashSet<&String> = all.iter().collect();
    assert_eq!(unique.len(), all.len());
    assert!(all.iter().all(|id| !ids.contains(&id.as_str())));
}

#[test]
fn a_cleaner_does_not_appear_if_the_app_is_not_installed() {
    let fake = Fake::new();
    let file = parse(&app()).unwrap();
    fake.file("Local/Demo/Cache/a.bin");
    // The folder of the app is there: installed.
    assert_eq!(
        active_rules(std::slice::from_ref(&file), &fake, &spec()).len(),
        1
    );

    let empty = Fake::new();
    assert!(!file.is_installed(&empty));
    assert!(active_rules(std::slice::from_ref(&file), &empty, &spec()).is_empty());

    // Only an «Uninstall» entry: installed, but with no folder there is nothing to clean.
    let mut listed = Fake::new();
    listed.programs = vec!["Demo App 2.1".into()];
    assert!(file.is_installed(&listed));
    assert!(active_rules(&[file], &listed, &spec()).is_empty());
}

#[test]
fn disabled_cleaners_are_never_offered() {
    let fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    let v = with(|v| {
        v["limpiadores"][0]["enabled"] = json!(false);
        v["limpiadores"][0]["todo"] = json!("TODO: verificar");
    });
    assert!(active_rules(&[parse(&v).unwrap()], &fake, &spec()).is_empty());
}

#[test]
fn a_folder_reached_through_a_junction_is_not_offered() {
    let fake = Fake::new();
    fake.file("Elsewhere/precious.bin");
    fs::create_dir_all(fake.path("Local/Demo")).unwrap();
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(
            fake.path("Local/Demo/Cache")
                .to_string_lossy()
                .replace('/', "\\"),
        )
        .arg(fake.path("Elsewhere").to_string_lossy().replace('/', "\\"))
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
    let file = parse(&app()).unwrap();
    assert!(active_rules(&[file], &fake, &spec()).is_empty());
    assert!(fake.path("Elsewhere/precious.bin").exists());
}

fn junction(link: &Path, target: &Path) {
    let out = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link.to_string_lossy().replace('/', "\\"))
        .arg(target.to_string_lossy().replace('/', "\\"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn an_app_folder_that_is_a_junction_to_another_folder_is_not_offered() {
    let fake = Fake::new();
    fake.file("Local/Windowsish/Cache/precious.bin");
    junction(&fake.path("Local/Demo"), &fake.path("Local/Windowsish"));
    // Control: the same folder through its real name is offered.
    let real = parse(&with(|v| {
        v["carpetasApp"] = json!([r"%LOCALAPPDATA%\Windowsish"]);
        v["limpiadores"][0]["rutas"] = json!([r"%LOCALAPPDATA%\Windowsish\Cache"]);
    }))
    .unwrap();
    assert_eq!(active_rules(&[real], &fake, &spec()).len(), 1);
    let linked = parse(&app()).unwrap();
    assert!(linked.is_installed(&fake));
    assert!(active_rules(&[linked], &fake, &spec()).is_empty());
}

#[test]
fn a_root_outside_the_user_profile_is_never_used() {
    let mut fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    let file = parse(&app()).unwrap();
    assert_eq!(
        active_rules(std::slice::from_ref(&file), &fake, &spec()).len(),
        1
    );
    let other = tempfile::tempdir().unwrap();
    fake.profile = Some(other.path().to_path_buf());
    assert!(active_rules(std::slice::from_ref(&file), &fake, &spec()).is_empty());
    // A root that is the profile itself or a drive root is no root either.
    fake.profile = Some(fake.path("Local"));
    assert!(active_rules(&[file], &fake, &spec()).is_empty());
}

fn offer(fake: &Fake) -> DevRulesCatalog {
    let mut rules = active_rules(&[parse(&app()).unwrap()], fake, &spec());
    for r in &mut rules {
        r.metodo.tipo = CleanMethodKind::BorradoPermanente;
        r.metodo.allow_recycle_bin_option = false;
    }
    catalog_with(rules).unwrap()
}

#[test]
fn candidates_are_never_preselected_and_a_running_process_blocks_the_cleaning() {
    let fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    fake.file("Local/Demo/Settings/keep.json");
    let catalog = offer(&fake);

    let found = candidates(&catalog, &running(&["Demo.exe"]));
    assert_eq!(found.len(), 1);
    let c = &found[0];
    assert!(!c.preselected && c.delete_dir_contents_only);
    assert_eq!(c.blocking_processes_running, ["Demo.exe"]);
    assert_eq!(c.size_bytes, 5);

    let plan = build_dev_cleanup_plan(
        DevPreviewRequest {
            items: vec![DevPreviewItemInput {
                candidate: c.clone(),
                use_recycle_bin: true,
            }],
        },
        &catalog,
        &running(&["Demo.exe"]),
    );
    assert!(!plan.warnings.is_empty());

    let logs = tempfile::tempdir().unwrap();
    let guard = SandboxGuard::new(fake.dir.path());
    let blocked = execute_dev_cleanup_plan(
        &plan,
        &catalog,
        &running(&["Demo.exe"]),
        Some(logs.path()),
        Some(&guard),
    );
    assert_eq!(blocked.skipped_count, 1);
    assert!(fake.path("Local/Demo/Cache/a.bin").exists());

    let done = execute_dev_cleanup_plan(
        &plan,
        &catalog,
        &running(&[]),
        Some(logs.path()),
        Some(&guard),
    );
    assert_eq!(done.succeeded_count, 1);
    assert!(!fake.path("Local/Demo/Cache/a.bin").exists());
    assert!(fake.path("Local/Demo/Settings/keep.json").exists());
}

#[test]
fn a_plan_only_takes_what_the_scan_finds() {
    let fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    let catalog = offer(&fake);
    let mut forged = candidates(&catalog, &running(&[])).remove(0);
    forged.rule_id = "node-npm-cache".into();
    let plan = build_dev_cleanup_plan(
        DevPreviewRequest {
            items: vec![DevPreviewItemInput {
                candidate: forged,
                use_recycle_bin: true,
            }],
        },
        &catalog,
        &running(&[]),
    );
    assert!(plan.items.is_empty() && plan.blocked_items.len() == 1);
}

const WINAPP2: &str = "\
; comment
[Demo Cache *]
LangSecRef=3025
Detect=HKCU\\Software\\Demo
DetectFile=%LocalAppData%\\Demo
Default=False
FileKey1=%LocalAppData%\\Demo\\Cache|*.*|RECURSE
RegKey1=HKCU\\Software\\Demo\\Cache

[Only Registry *]
Detect=HKCU\\Software\\X
RegKey1=HKCU\\Software\\X\\Y

[With Exclusion *]
FileKey1=%LocalAppData%\\Demo\\Cache|*.*|RECURSE
ExcludeKey1=FILE|%LocalAppData%\\Demo\\Cache|keep.dat

[Files Only *]
FileKey1=%LocalAppData%\\Demo\\Cache|*.*

[With Warning *]
Warning=This also removes your saved sessions.
FileKey1=%LocalAppData%\\Demo\\Cache|*.*|RECURSE

[Short Name *]
FileKey1=%LocalAppData%\\MICROS~1\\Windows|*.*|RECURSE

[A Browser *]
FileKey1=%LocalAppData%\\Google\\Chrome\\User Data|*.*|RECURSE

[Logs Only *]
FileKey1=%LocalAppData%\\Demo\\Cache|*.log

[Removes Itself *]
FileKey1=%LocalAppData%\\Demo\\Cache|*.*|REMOVESELF

[Program Files *]
FileKey1=%ProgramFiles%\\Demo\\Cache|*.*

[Whole Root *]
FileKey1=%LocalAppData%\\Demo|*.*

[One Bad Key *]
FileKey1=%LocalAppData%\\Demo2\\Cache|*.*
FileKey2=%UserProfile%\\Documents|*.*

[Dev Secrets *]
FileKey1=%LocalAppData%\\Demo3\\.git|*.*

[Unknown Key *]
FileKey1=%LocalAppData%\\Demo4\\Cache|*.*
SpecialDetect=DET_CHROME
";

#[test]
fn winapp2_only_keeps_plain_folder_entries_and_never_touches_the_registry() {
    let imported = winapp2::parse(WINAPP2, &spec());
    assert_eq!(imported.entries.len(), 1, "{:?}", imported.entries);
    assert_eq!(imported.discarded, 13);
    let e = &imported.entries[0];
    assert_eq!(e.name, "Demo Cache");
    assert!(e.id.starts_with(winapp2::ID_PREFIX));
    assert_eq!(e.routes.len(), 1);
    assert_eq!(e.routes[0].0.display(), r"%LOCALAPPDATA%\Demo\Cache");
}

#[test]
fn imported_entries_are_to_review_and_need_their_folder_to_be_there() {
    let imported = winapp2::parse(WINAPP2, &spec());
    let fake = Fake::new();
    assert!(winapp2::rules(&imported.entries, &fake, &spec()).is_empty());
    fake.file("Local/Demo/Cache/a.bin");
    let rules = winapp2::rules(&imported.entries, &fake, &spec());
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].nivel, SafetyLevel::Revisar);
    assert_eq!(origin_of(&rules[0].id), "[[community.origin.winapp2]]");
    let found = candidates(&catalog_with(rules).unwrap(), &running(&[]));
    assert!(found.len() == 1 && !found[0].preselected);
}

#[test]
fn a_winapp2_file_that_is_too_big_or_not_a_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("winapp2.ini");
    fs::write(&big, vec![b'a'; winapp2::MAX_BYTES as usize + 1]).unwrap();
    assert!(winapp2::read_file(&big).is_err());
    assert!(winapp2::read_file(dir.path()).is_err());
    let ok = dir.path().join("small.ini");
    fs::write(&ok, WINAPP2).unwrap();
    assert_eq!(winapp2::read_file(&ok).unwrap().entries.len(), 1);
}

#[test]
fn the_plan_is_checked_again_against_the_rules_found_now() {
    let fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    let catalog = offer(&fake);
    let cand = candidates(&catalog, &running(&[])).remove(0);
    let plan_for = |c: DevCandidate| {
        build_dev_cleanup_plan(
            DevPreviewRequest {
                items: vec![DevPreviewItemInput {
                    candidate: c,
                    use_recycle_bin: true,
                }],
            },
            &catalog,
            &running(&[]),
        )
    };
    let plan = plan_for(cand.clone());
    assert!(recheck_plan(&plan, &catalog.rules).is_ok());
    // The folder is no longer offered (the app was removed, a link appeared): refused.
    assert!(recheck_plan(&plan, &[]).is_err());
    let mut moved = plan.clone();
    moved.items[0].path = fake.path("Local/Demo").to_string_lossy().into_owned();
    assert!(recheck_plan(&moved, &catalog.rules).is_err());
}

#[test]
fn rules_are_written_as_percent_templates_and_non_ascii_folders_are_kept() {
    let fake = Fake::new();
    fake.file("Local/Demo/Cache/a.bin");
    fake.file("Local/Demo/Caché/b.bin");
    let file = parse(&with(|v| {
        v["limpiadores"][0]["rutas"] =
            json!([r"%LOCALAPPDATA%\Demo\Cache", r"%LOCALAPPDATA%\Demo\Caché"]);
    }))
    .unwrap();
    let rules = active_rules(&[file], &fake, &spec());
    assert_eq!(rules[0].ubicacion.env_fallback.len(), 2);
    let (rule, skipped) = portable_rule(rules[0].clone(), &fake);
    // The expansion keeps `é` intact, so the non-ASCII folder is not left out.
    assert_eq!(
        rule.ubicacion.env_fallback,
        [r"%LOCALAPPDATA%\Demo\Cache", r"%LOCALAPPDATA%\Demo\Caché"]
    );
    assert_eq!(skipped, 0);
    // A folder outside every root cannot be written as a template.
    let mut elsewhere = rules[0].clone();
    elsewhere.ubicacion.env_fallback =
        vec![fake.path("Elsewhere/Cache").to_string_lossy().into_owned()];
    assert_eq!(portable_rule(elsewhere, &fake).1, 1);
}

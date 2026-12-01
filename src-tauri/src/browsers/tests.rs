use super::*;
use crate::dev_cleaner::process::{CommandOutput, CommandRunner};
use crate::dev_cleaner::schema::{DevPreviewItemInput, DevPreviewRequest, DevRulesCatalog};
use serde_json::json;
use std::time::Duration;

struct Runner(HashSet<String>);

impl CommandRunner for Runner {
    fn run(&self, _: &str, _: &[&str], _: Option<&Path>, _: Duration) -> CommandOutput {
        panic!("browser tests never launch anything");
    }
    fn running_processes(&self) -> HashSet<String> {
        self.0.clone()
    }
}

fn running(names: &[&str]) -> Runner {
    Runner(names.iter().map(|n| n.to_ascii_lowercase()).collect())
}

/// A fake computer in a temporary folder: user profile `User`, with its `Local` and `Roaming`.
struct Fake(tempfile::TempDir);

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["User/Local", "User/Roaming"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Self(dir)
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.0.path().join(rel)
    }
    fn dir(&self, rel: &str) {
        fs::create_dir_all(self.path(rel)).unwrap();
    }
    fn write(&self, rel: &str, text: &str) {
        self.dir(Path::new(rel).parent().unwrap().to_str().unwrap());
        fs::write(self.path(rel), text).unwrap();
    }
    /// A Chromium user data folder with these profiles `(folder, visible name)`.
    fn chromium(&self, vendor: &str, profiles: &[(&str, &str)]) {
        let ud = format!("User/Local/{vendor}/User Data");
        let cache: serde_json::Map<String, serde_json::Value> = profiles
            .iter()
            .map(|(d, n)| {
                (
                    d.to_string(),
                    json!({"name": n, "user_name": "someone@example.com"}),
                )
            })
            .collect();
        self.write(
            &format!("{ud}/Local State"),
            &json!({"profile": {"info_cache": cache}, "other": 1}).to_string(),
        );
        for (d, _) in profiles {
            for sub in CHROMIUM_FOLDERS {
                self.write(&format!("{ud}/{d}/{sub}/data.bin"), "12345");
            }
        }
    }
}

impl Env for Fake {
    fn root(&self, name: &str) -> Option<PathBuf> {
        Some(self.path(match name {
            "APPDATA" => "User/Roaming",
            _ => "User/Local",
        }))
    }
    fn profile(&self) -> Option<PathBuf> {
        Some(self.path("User"))
    }
}

fn spec() -> BlacklistNeverSpec {
    DevRulesCatalog::load_embedded().unwrap().blacklist_never
}

fn firefox_verified() -> Browser {
    Browser {
        todo: None,
        ..BROWSERS[3]
    }
}

/// The rules with the folders as found (absolute), which is what the engine tests run on.
fn offered(fake: &Fake) -> Found {
    active_rules_in(&BROWSERS, fake, &spec())
}

fn names(found: &Found) -> Vec<String> {
    found.rules.iter().map(|r| r.id.clone()).collect()
}

fn folders(rule: &DevRule) -> Vec<String> {
    rule.ubicacion
        .env_fallback
        .iter()
        .map(|f| {
            Path::new(f)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn several_profiles_are_listed_with_their_visible_name() {
    let fake = Fake::new();
    fake.chromium(
        "Google/Chrome",
        &[
            ("Default", "Personal"),
            ("Profile 1", "Work"),
            ("Profile 2", "Kids"),
        ],
    );
    let found = offered(&fake);
    assert_eq!(
        names(&found),
        [
            "browser-chrome-default",
            "browser-chrome-profile-1",
            "browser-chrome-profile-2"
        ]
    );
    let texts: String = found.rules.iter().map(|r| r.nombre.clone()).collect();
    assert!(texts.contains("Work") && texts.contains("Kids"), "{texts}");
    // Never an account or an email.
    assert!(!format!("{:?}", found.rules).contains("someone@example.com"));
    for r in &found.rules {
        assert_eq!(r.nivel, SafetyLevel::Seguro);
        assert_eq!(r.precondiciones.blocking_processes, ["chrome.exe"]);
        assert_eq!(folders(r), CHROMIUM_FOLDERS);
    }
}

#[test]
fn the_three_chromium_browsers_are_separate_and_firefox_waits_for_verification() {
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    fake.chromium("Microsoft/Edge", &[("Default", "B")]);
    fake.chromium("BraveSoftware/Brave-Browser", &[("Default", "C")]);
    fake.write(
        "User/Roaming/Mozilla/Firefox/profiles.ini",
        "[Profile0]\nIsRelative=1\nPath=Profiles/x.default\n",
    );
    fake.dir("User/Local/Mozilla/Firefox/Profiles/x.default/cache2");
    let found = offered(&fake);
    assert_eq!(
        names(&found),
        [
            "browser-chrome-default",
            "browser-edge-default",
            "browser-brave-default"
        ]
    );
    assert_eq!(found.waiting, 1, "Firefox has a TODO: verificar");
    assert!(BROWSERS[3]
        .todo
        .is_some_and(|t| t.starts_with("TODO: verificar")));
    let processes: Vec<_> = found
        .rules
        .iter()
        .map(|r| r.precondiciones.blocking_processes[0].clone())
        .collect();
    assert_eq!(processes, ["chrome.exe", "msedge.exe", "brave.exe"]);
}

#[test]
fn firefox_profiles_come_from_profiles_ini_and_only_cache2_under_local_is_offered() {
    let fake = Fake::new();
    fake.write(
        "User/Roaming/Mozilla/Firefox/profiles.ini",
        "[General]\nStartWithLastProfile=1\n\n[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/abc.default-release\n\n\
         [Profile1]\nName=work\nIsRelative=1\nPath=Profiles/def.work\n\n\
         [Profile2]\nName=elsewhere\nIsRelative=0\nPath=C:\\Users\\x\\Elsewhere\n\n\
         [Profile3]\nName=escape\nIsRelative=1\nPath=Profiles/../../x\n",
    );
    for p in ["abc.default-release", "def.work"] {
        fake.write(
            &format!("User/Local/Mozilla/Firefox/Profiles/{p}/cache2/entries/e1"),
            "1",
        );
        fake.write(
            &format!("User/Local/Mozilla/Firefox/Profiles/{p}/cookies.sqlite"),
            "secret",
        );
        // The roaming copy of the profile (where the user data lives) is never offered.
        fake.write(
            &format!("User/Roaming/Mozilla/Firefox/Profiles/{p}/cache2/e"),
            "1",
        );
    }
    let found = active_rules_in(&[firefox_verified()], &fake, &spec());
    assert_eq!(
        names(&found),
        [
            "browser-firefox-abc-default-release",
            "browser-firefox-def-work"
        ]
    );
    for r in &found.rules {
        assert_eq!(folders(r), ["cache2"]);
        let f = r.ubicacion.env_fallback[0].to_ascii_lowercase();
        assert!(f.contains("local") && !f.contains("roaming"), "{f}");
    }
}

#[test]
fn only_cache_folders_are_ever_selected_and_the_forbidden_ones_never() {
    assert_eq!(CHROMIUM_FOLDERS, ["Cache", "Code Cache", "GPUCache"]);
    assert_eq!(FIREFOX_FOLDERS, ["cache2"]);
    let forbidden = [
        "Cookies",
        "Network",
        "History",
        "Login Data",
        "Login Data For Account",
        "Sessions",
        "Session Storage",
        "Extensions",
        "Extension State",
        "Local Storage",
        "IndexedDB",
        "Service Worker",
        "Web Data",
        "Bookmarks",
        "Preferences",
        "Secure Preferences",
        "Local Extension Settings",
        "File System",
        "databases",
        "cookies.sqlite",
        "places.sqlite",
        "key4.db",
        "logins.json",
        "storage",
        "sessionstore-backups",
        "extensions",
    ];
    for f in forbidden {
        assert!(
            !CHROMIUM_FOLDERS
                .iter()
                .chain(&FIREFOX_FOLDERS)
                .any(|a| a.eq_ignore_ascii_case(f)),
            "{f}"
        );
    }
    // On disk: every forbidden folder exists next to the caches and none is selected.
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    for f in forbidden {
        fake.write(
            &format!("User/Local/Google/Chrome/User Data/Default/{f}/x"),
            "1",
        );
    }
    let found = offered(&fake);
    assert_eq!(found.rules.len(), 1);
    assert_eq!(folders(&found.rules[0]), CHROMIUM_FOLDERS);
    let catalog = crate::community::catalog_with(found.rules).unwrap();
    for c in crate::community::candidates(&catalog, &running(&[])) {
        let leaf = Path::new(&c.path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(CHROMIUM_FOLDERS.contains(&leaf.as_str()), "{}", c.path);
        assert!(!c.preselected && c.delete_dir_contents_only);
    }
}

#[test]
fn hostile_profile_names_are_rejected() {
    for bad in [
        "..",
        "../x",
        "..\\x",
        "a/b",
        "a\\b",
        "C:",
        "C:\\x",
        "PROGRA~1",
        "~",
        "x:y",
        "",
        " x",
        "x ",
        "x.",
        ".",
        "a*",
        "a|b",
        "con\u{0}",
        "\u{1}x",
        &"x".repeat(65),
    ] {
        assert!(!valid_dir_name(bad), "{bad:?}");
    }
    for good in [
        "Default",
        "Profile 1",
        "abc.default-release",
        "Guest Profile",
    ] {
        assert!(valid_dir_name(good), "{good}");
    }
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    let ud = "User/Local/Google/Chrome/User Data";
    fake.write(
        &format!("{ud}/Local State"),
        r#"{"profile":{"info_cache":{"Default":{"name":"A"},"..":{"name":"x"},"../Elsewhere":{"name":"y"},"C:\\Windows":{"name":"z"}}}}"#,
    );
    fake.write("User/Elsewhere/Cache/precious", "1");
    let found = offered(&fake);
    assert_eq!(names(&found), ["browser-chrome-default"]);
}

#[test]
fn corrupt_missing_or_oversized_profile_files_give_no_profiles_and_a_warning() {
    for text in [
        "",
        "{not json",
        "[]",
        "{\"profile\":1}",
        "{\"profile\":{\"info_cache\":[]}}",
    ] {
        let fake = Fake::new();
        fake.chromium("Google/Chrome", &[("Default", "A")]);
        fake.write("User/Local/Google/Chrome/User Data/Local State", text);
        let found = offered(&fake);
        assert!(found.rules.is_empty(), "{text:?}");
        assert_eq!(found.warnings.len(), 1, "{text:?}");
    }
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    let big = " ".repeat(MAX_FILE_BYTES as usize + 1);
    fake.write("User/Local/Google/Chrome/User Data/Local State", &big);
    let found = offered(&fake);
    assert!(found.rules.is_empty() && found.warnings.len() == 1);
    // Not installed (no `Local State`): nothing and no warning.
    let fake = Fake::new();
    fake.dir("User/Local/Google/Chrome/User Data/Default/Cache");
    let found = offered(&fake);
    assert!(found.rules.is_empty() && found.warnings.is_empty());
    // Control: the same computer with a good file offers the profile.
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    assert_eq!(offered(&fake).rules.len(), 1);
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
fn a_profile_or_cache_folder_behind_a_junction_is_not_offered() {
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A"), ("Profile 1", "B")]);
    fake.write("User/Elsewhere/precious.bin", "1");
    let ud = "User/Local/Google/Chrome/User Data";
    // A cache folder that is a junction: that folder is left out, the real ones stay.
    fs::remove_dir_all(fake.path(&format!("{ud}/Default/GPUCache"))).unwrap();
    junction(
        &fake.path(&format!("{ud}/Default/GPUCache")),
        &fake.path("User/Elsewhere"),
    );
    // A whole profile that is a junction.
    fs::remove_dir_all(fake.path(&format!("{ud}/Profile 1"))).unwrap();
    junction(
        &fake.path(&format!("{ud}/Profile 1")),
        &fake.path("User/Elsewhere"),
    );
    let found = offered(&fake);
    assert_eq!(names(&found), ["browser-chrome-default"]);
    assert_eq!(folders(&found.rules[0]), ["Cache", "Code Cache"]);
}

#[test]
fn with_the_browser_open_the_rule_is_left_out_and_only_that_browser() {
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    fake.chromium("Microsoft/Edge", &[("Default", "B")]);
    fake.chromium("BraveSoftware/Brave-Browser", &[("Default", "C")]);
    let catalog = crate::community::catalog_with(offered(&fake).rules).unwrap();
    for (open, left) in [
        (
            "chrome.exe",
            ["browser-edge-default", "browser-brave-default"],
        ),
        (
            "msedge.exe",
            ["browser-chrome-default", "browser-brave-default"],
        ),
        (
            "brave.exe",
            ["browser-chrome-default", "browser-edge-default"],
        ),
    ] {
        let all = crate::community::candidates(&catalog, &running(&[open]));
        assert_eq!(all.len(), 9);
        let (closed, omitted) = split_open(all, true);
        assert_eq!(omitted.len(), 3, "{open}");
        assert!(omitted.iter().all(|o| o.processes == [open]));
        let mut rules: Vec<_> = closed.iter().map(|c| c.rule_id.as_str()).collect();
        rules.dedup();
        assert_eq!(rules, left, "{open}");
    }
    // Control: nothing open, nothing left out.
    let all = crate::community::candidates(&catalog, &running(&["notepad.exe"]));
    assert!(split_open(all, true).1.is_empty());
}

#[test]
fn a_browser_that_opens_after_the_plan_is_skipped_by_the_execution_and_never_closed() {
    use crate::dev_cleaner::executor::{build_dev_cleanup_plan, execute_dev_cleanup_plan};
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    let catalog = crate::community::catalog_with(offered(&fake).rules).unwrap();
    let items = crate::community::candidates(&catalog, &running(&[]))
        .into_iter()
        .map(|candidate| DevPreviewItemInput {
            candidate,
            use_recycle_bin: true,
        })
        .collect();
    let plan = build_dev_cleanup_plan(DevPreviewRequest { items }, &catalog, &running(&[]));
    assert_eq!(plan.items.len(), 3);
    let result = execute_dev_cleanup_plan(
        &plan,
        &catalog,
        &running(&["chrome.exe"]),
        Some(&fake.path("logs")),
        None,
    );
    assert!(result
        .outcomes
        .iter()
        .all(|o| o.status == "skipped" && o.freed_bytes == 0));
    assert!(fake
        .path("User/Local/Google/Chrome/User Data/Default/Cache/data.bin")
        .exists());
}

#[test]
fn the_recheck_drops_what_the_other_view_already_cleaned_and_refuses_changed_folders() {
    use crate::dev_cleaner::executor::build_dev_cleanup_plan;
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    let found = offered(&fake);
    let catalog = crate::community::catalog_with(found.rules.clone()).unwrap();
    let items = crate::community::candidates(&catalog, &running(&[]))
        .into_iter()
        .map(|candidate| DevPreviewItemInput {
            candidate,
            use_recycle_bin: true,
        })
        .collect();
    let plan = build_dev_cleanup_plan(DevPreviewRequest { items }, &catalog, &running(&[]));
    assert_eq!(plan.items.len(), 3);
    // Unchanged: nothing dropped.
    let mut same = plan.clone();
    assert_eq!(recheck_plan(&mut same, &found.rules), Ok(0));
    // One folder disappears (the other view cleaned it): dropped, no error.
    let ud = "User/Local/Google/Chrome/User Data/Default";
    fs::remove_dir_all(fake.path(&format!("{ud}/GPUCache"))).unwrap();
    let mut gone = plan.clone();
    let now = offered(&fake);
    assert_eq!(recheck_plan(&mut gone, &now.rules), Ok(1));
    assert_eq!(gone.items.len(), 2);
    // A folder that is still there but is no longer a checked cache folder stops the execution.
    fake.write("User/Elsewhere/precious.bin", "1");
    fs::remove_dir_all(fake.path(&format!("{ud}/Cache"))).unwrap();
    junction(
        &fake.path(&format!("{ud}/Cache")),
        &fake.path("User/Elsewhere"),
    );
    let mut swapped = plan.clone();
    let now = offered(&fake);
    assert!(recheck_plan(&mut swapped, &now.rules).is_err());
    assert!(fake.path("User/Elsewhere/precious.bin").exists());
}

#[test]
fn the_community_catalog_and_winapp2_still_refuse_browsers() {
    use crate::community::paths::Template;
    for p in [
        r"%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache",
        r"%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache",
        r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache",
        r"%APPDATA%\Mozilla\Firefox\Profiles\x\cache2",
    ] {
        assert!(Template::parse(p).is_err(), "{p}");
    }
}

/// A computer whose user folder has a non-ASCII name.
struct Jose(tempfile::TempDir);

impl Env for Jose {
    fn root(&self, name: &str) -> Option<PathBuf> {
        Some(self.0.path().join("José").join(if name == "APPDATA" {
            "Roaming"
        } else {
            "Local"
        }))
    }
    fn profile(&self) -> Option<PathBuf> {
        Some(self.0.path().join("José"))
    }
}

fn jose(profiles: &[&str]) -> Jose {
    let dir = tempfile::tempdir().unwrap();
    let ud = dir.path().join("José/Local/Google/Chrome/User Data");
    let info: serde_json::Map<String, serde_json::Value> = profiles
        .iter()
        .map(|p| (p.to_string(), json!({"name": p})))
        .collect();
    fs::create_dir_all(dir.path().join("José/Roaming")).unwrap();
    fs::create_dir_all(&ud).unwrap();
    fs::write(
        ud.join("Local State"),
        json!({"profile": {"info_cache": info}}).to_string(),
    )
    .unwrap();
    for p in profiles {
        for sub in CHROMIUM_FOLDERS {
            fs::create_dir_all(ud.join(p).join(sub)).unwrap();
        }
    }
    Jose(dir)
}

#[test]
fn the_engine_gets_percent_templates_so_a_non_ascii_user_or_profile_does_not_break_it() {
    // The premise: the engine inserts the value of the variable whole, so `José` survives there.
    std::env::set_var("SC_TEST_BROWSERS_ROOT", r"C:\Users\José\AppData\Local");
    let expanded = crate::dev_cleaner::resolver::expand_env_vars(r"%SC_TEST_BROWSERS_ROOT%\Cache");
    assert_eq!(
        expanded,
        Some(PathBuf::from(r"C:\Users\José\AppData\Local\Cache"))
    );
    // User `José` (non-ASCII root) and a profile with a non-ASCII folder.
    let pc = jose(&["Default", "Perfil é"]);
    let found = active_rules(&pc, &spec());
    assert_eq!(names(&found), ["browser-chrome-default"]);
    let folders = &found.rules[0].ubicacion.env_fallback;
    assert_eq!(
        folders,
        &[
            r"%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache",
            r"%LOCALAPPDATA%\Google\Chrome\User Data\Default\Code Cache",
            r"%LOCALAPPDATA%\Google\Chrome\User Data\Default\GPUCache",
        ]
    );
    assert!(folders.iter().all(|f| f.is_ascii()));
    // The profile left out is said, not silent.
    assert_eq!(found.warnings.len(), 1, "{:?}", found.warnings);
    assert!(found.warnings[0].contains("browsers.warning.path"));
    // Control: with only ASCII profiles there is no warning.
    assert!(active_rules(&jose(&["Default"]), &spec())
        .warnings
        .is_empty());
}

#[test]
fn the_scheduled_catalog_always_has_one_fixed_rule_per_enabled_browser() {
    use crate::scheduled::profile::{CleanProfile, ProfileRule};
    use crate::scheduled::rules::{NoComputer, ScheduledCatalog};
    // No browser on the computer: the rules are there, with nothing to clean.
    let none = ScheduledCatalog::load_with(&NoComputer).unwrap();
    for id in ["browser-chrome", "browser-edge", "browser-brave"] {
        let rule = none.get(id).unwrap_or_else(|| panic!("{id}"));
        assert!(rule.ubicacion.env_fallback.is_empty());
        assert_eq!(rule.nivel, SafetyLevel::Seguro);
        assert!(none.is_schedulable(rule));
    }
    assert!(
        none.get("browser-firefox").is_none(),
        "Firefox waits for verification"
    );
    // A saved profile with such a rule stays valid when the browser or a profile goes away.
    let mut profile = CleanProfile::default_weekly();
    assert!(
        !profile
            .reglas
            .iter()
            .any(|r| r.rule_id.starts_with("browser-")),
        "not by default"
    );
    profile
        .reglas
        .push(ProfileRule::new("browser-chrome", None));
    profile.validate(&none).unwrap();
    // With profiles, the same rule covers all of them.
    let pc = jose(&["Default", "Profile 1"]);
    let rules = scheduled_rules(&pc, &spec());
    let chrome = rules.iter().find(|r| r.id == "browser-chrome").unwrap();
    assert_eq!(chrome.ubicacion.env_fallback.len(), 6);
    assert!(rules
        .iter()
        .filter(|r| r.id != "browser-chrome")
        .all(|r| r.ubicacion.env_fallback.is_empty()));
}

#[test]
fn percent_in_a_profile_folder_and_accounts_as_names_are_refused() {
    assert!(!valid_dir_name("%LOCALAPPDATA%"));
    assert!(!valid_dir_name("a%b"));
    assert_eq!(visible_name("me@example.com", "Profile 1"), "Profile 1");
    assert_eq!(visible_name("Work", "Profile 1"), "Work");
}

#[test]
fn profiles_whose_slugs_collide_get_different_ids_and_both_are_offered() {
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Profile 1", "A"), ("profile-1", "B")]);
    let found = offered(&fake);
    let mut ids = names(&found);
    ids.sort();
    assert_eq!(
        ids,
        ["browser-chrome-profile-1", "browser-chrome-profile-1-2"]
    );
}

#[test]
fn if_the_list_of_processes_cannot_be_read_nothing_is_taken_as_closed() {
    let fake = Fake::new();
    fake.chromium("Google/Chrome", &[("Default", "A")]);
    let catalog = crate::community::catalog_with(offered(&fake).rules).unwrap();
    let all = crate::community::candidates(&catalog, &running(&[]));
    assert_eq!(all.len(), 3);
    let (closed, omitted) = split_open(all.clone(), false);
    assert!(closed.is_empty() && omitted.len() == 3);
    assert_eq!(split_open(all, true).0.len(), 3);
}

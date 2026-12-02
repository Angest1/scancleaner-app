use super::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

type Values = BTreeMap<String, String>;

/// In-memory HKCU: keys with their values.
#[derive(Default)]
struct Fake {
    keys: RefCell<BTreeMap<String, Values>>,
    writes_left: Cell<Option<u32>>,
}

impl Fake {
    /// With the keys of other programs next to ours.
    fn with_others() -> Self {
        let reg = Self::default();
        for key in OTHERS {
            reg.write(key, "", "ajena").unwrap();
        }
        reg
    }
    fn get(&self, key: &str, name: &str) -> Option<String> {
        self.keys.borrow().get(key)?.get(name).cloned()
    }
    fn own(&self) -> Vec<String> {
        let keys = self.keys.borrow();
        keys.keys()
            .filter(|k| !OTHERS.contains(&k.as_str()))
            .cloned()
            .collect()
    }
}

impl UserRegistry for Fake {
    fn read(&self, key: &str, name: &str) -> Result<Option<String>, String> {
        Ok(self.get(key, name))
    }
    fn write(&self, key: &str, name: &str, data: &str) -> Result<(), String> {
        if let Some(left) = self.writes_left.get() {
            if left == 0 {
                return Err("denegado".to_string());
            }
            self.writes_left.set(Some(left - 1));
        }
        let mut keys = self.keys.borrow_mut();
        let values = keys.entry(key.to_string()).or_default();
        values.insert(name.to_string(), data.to_string());
        Ok(())
    }
    fn delete_key(&self, key: &str) -> Result<(), String> {
        let mut keys = self.keys.borrow_mut();
        let inside = format!("{key}\\");
        if keys.keys().any(|k| k.starts_with(&inside)) {
            return Err("tiene subclaves".to_string());
        }
        keys.remove(key);
        Ok(())
    }
}

const OTHERS: [&str; 4] = [
    r"Software\Classes\Directory\shell\Otra",
    r"Software\Classes\Directory\shell\ScanCleanerOtro\command",
    r"Software\Classes\Drive\shell\Otra",
    r"Software\Classes\Directory\Background\shell\Otra",
];
const KEYS: [&str; 6] = [
    r"Software\Classes\Directory\Background\shell\ScanCleaner",
    r"Software\Classes\Directory\Background\shell\ScanCleaner\command",
    r"Software\Classes\Directory\shell\ScanCleaner",
    r"Software\Classes\Directory\shell\ScanCleaner\command",
    r"Software\Classes\Drive\shell\ScanCleaner",
    r"Software\Classes\Drive\shell\ScanCleaner\command",
];
const EXE: &str = r"C:\Mis programas\scancleaner.exe";
const MOVED: &str = r"D:\Portátil\scancleaner.exe";
const TEXT: &str = "Analizar con ScanCleaner";

fn exe() -> &'static Path {
    Path::new(EXE)
}

fn commands(reg: &Fake) -> Vec<Option<String>> {
    KEYS.iter()
        .filter(|k| k.ends_with("command"))
        .map(|k| reg.get(k, ""))
        .collect()
}

fn pointing_at(exe: &str) -> Vec<Option<String>> {
    vec![Some(format!("\"{exe}\" --explore \"%V\"")); 3]
}

#[test]
fn registers_exactly_its_three_entries() {
    let reg = Fake::with_others();
    apply(&reg, true, exe(), TEXT).unwrap();
    assert_eq!(reg.own(), KEYS);
    assert_eq!(commands(&reg), pointing_at(EXE));
    for key in KEYS.iter().filter(|k| !k.ends_with("command")) {
        assert_eq!(reg.get(key, "").as_deref(), Some(TEXT));
        assert_eq!(reg.get(key, "Icon"), Some(format!("\"{EXE}\",0")));
    }
}

#[test]
fn turning_it_off_removes_every_entry_and_nothing_else() {
    for owner in [EXE, MOVED] {
        let reg = Fake::with_others();
        apply(&reg, true, Path::new(owner), TEXT).unwrap();
        apply(&reg, false, exe(), TEXT).unwrap();
        assert!(reg.own().is_empty());
        for key in OTHERS {
            assert_eq!(reg.get(key, "").as_deref(), Some("ajena"));
        }
        assert_eq!(apply(&reg, false, exe(), TEXT), Ok(()));
    }
}

#[test]
fn a_failure_half_way_leaves_no_entry() {
    let reg = Fake::default();
    reg.writes_left.set(Some(4));
    assert!(apply(&reg, true, exe(), TEXT).is_err());
    assert!(reg.own().is_empty());
}

#[test]
fn one_entry_that_cannot_be_removed_does_not_keep_the_others() {
    let reg = Fake::default();
    apply(&reg, true, exe(), TEXT).unwrap();
    let foreign = r"Software\Classes\Directory\shell\ScanCleaner\ajena";
    reg.write(foreign, "", "x").unwrap();
    assert!(apply(&reg, false, exe(), TEXT).is_err());
    assert_eq!(
        reg.own(),
        [r"Software\Classes\Directory\shell\ScanCleaner", foreign]
    );
}

#[test]
fn a_moved_executable_updates_the_entries() {
    let reg = Fake::default();
    apply(&reg, true, exe(), TEXT).unwrap();
    let start = |exe: &str| repair(&reg, Some(true), Path::new(exe), TEXT);
    assert_eq!(start(EXE), Ok(Repair::Nothing));
    assert_eq!(start(MOVED), Ok(Repair::Rewritten));
    assert_eq!(commands(&reg), pointing_at(MOVED));
    reg.delete_key(KEYS[5]).unwrap();
    assert_eq!(start(MOVED), Ok(Repair::Rewritten));
    assert_eq!(commands(&reg), pointing_at(MOVED));
}

#[test]
fn starting_never_brings_back_removed_entries() {
    let reg = Fake::default();
    for (setting, expected) in [
        (Some(true), Repair::TurnedOff),
        (Some(false), Repair::Nothing),
        (None, Repair::Nothing),
    ] {
        assert_eq!(repair(&reg, setting, exe(), TEXT), Ok(expected));
        assert!(reg.own().is_empty());
    }
}

#[test]
fn the_language_changes_only_the_text_of_entries_that_exist() {
    let english = crate::i18n::resolve_in("en", "[[explorerMenu.verb]]");
    let spanish = crate::i18n::resolve_in("es", "[[explorerMenu.verb]]");
    assert_eq!(english, "Analyze with ScanCleaner");
    assert_eq!(spanish, "Analizar con ScanCleaner");

    let reg = Fake::default();
    relabel(&reg, exe(), &english).unwrap();
    assert!(reg.own().is_empty());

    apply(&reg, true, exe(), &spanish).unwrap();
    relabel(&reg, exe(), &english).unwrap();
    assert_eq!(commands(&reg), pointing_at(EXE));
    for key in KEYS.iter().filter(|k| !k.ends_with("command")) {
        assert_eq!(reg.get(key, ""), Some(english.clone()));
    }

    // The entries belong to another copy.
    relabel(&reg, Path::new(MOVED), &spanish).unwrap();
    assert_eq!(reg.get(KEYS[2], ""), Some(english));
}

#[test]
fn the_installer_turns_it_on_unless_the_user_had_turned_it_off() {
    for before in [None, Some(true)] {
        let reg = Fake::default();
        assert_eq!(install(&reg, before, exe(), TEXT), Ok(Some(true)));
        assert_eq!(reg.own(), KEYS);
    }
    let reg = Fake::default();
    assert_eq!(install(&reg, Some(false), exe(), TEXT), Ok(Some(false)));
    assert!(reg.own().is_empty());
}

#[test]
fn the_uninstaller_removes_the_entries_of_its_copy() {
    let reg = Fake::with_others();
    apply(&reg, true, exe(), TEXT).unwrap();
    unregister_own(&reg, Path::new(MOVED)).unwrap();
    assert_eq!(reg.own(), KEYS);
    unregister_own(&reg, &exe().with_file_name("SCANCLEANER.EXE")).unwrap();
    assert!(reg.own().is_empty());
    assert_eq!(reg.get(OTHERS[0], "").as_deref(), Some("ajena"));
}

#[test]
fn refuses_a_path_explorer_would_expand() {
    let reg = Fake::default();
    assert!(apply(&reg, true, Path::new(r"C:\100%V\a.exe"), TEXT).is_err());
    assert!(reg.own().is_empty());
}

/// What Explorer starts, split as Windows does, with the folder in place of `%V`.
#[test]
fn the_folder_survives_the_command_line() {
    use crate::startup::{parse_startup_args, StartupMode};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    let long = format!(r"C:\{}", vec!["carpeta larga"; 60].join("\\"));
    assert!(long.len() > 260);
    for folder in [
        r"C:\",
        r"D:\Mis cosas\a & b ^ %PATH%",
        r"E:\Proyectos\Ñandú 日本語 😀",
        &long,
    ] {
        let line = wide(&command(exe()).unwrap().replace("%V", folder));
        let args: Vec<String> = unsafe {
            let mut count = 0;
            let argv = CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count);
            assert!(!argv.is_null());
            std::slice::from_raw_parts(argv, count as usize)
                .iter()
                .map(|a| a.to_string().unwrap())
                .collect()
        };
        assert_eq!(args[0], EXE);
        assert_eq!(
            parse_startup_args(&args[1..]),
            StartupMode::Explore {
                folder: Some(folder.to_string())
            }
        );
    }
}

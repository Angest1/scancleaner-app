//! Gaming section: cleanup rules, guided settings and checklist. It reads the system and opens
//! native pages; it never changes a setting. Details in `docs/GAMING.md`.

pub mod activity;
pub mod catalog;
pub mod checklist;
pub mod cleaning;
pub mod hardware;
pub mod settings;
pub mod steam;
pub mod vmp;
mod wmi;

#[cfg(test)]
mod tests {
    /// Everything this section is made of.
    const SOURCES: [(&str, &str); 10] = [
        ("activity.rs", include_str!("activity.rs")),
        ("catalog.rs", include_str!("catalog.rs")),
        ("checklist.rs", include_str!("checklist.rs")),
        ("cleaning.rs", include_str!("cleaning.rs")),
        ("hardware.rs", include_str!("hardware.rs")),
        ("settings.rs", include_str!("settings.rs")),
        ("steam.rs", include_str!("steam.rs")),
        ("vmp.rs", include_str!("vmp.rs")),
        ("wmi.rs", include_str!("wmi.rs")),
        ("commands/gaming.rs", include_str!("../commands/gaming.rs")),
    ];

    /// Registry writes, policies, services, features, boot options, power and display changes,
    /// downloads, scripts and direct deletions.
    const FORBIDDEN: [&str; 33] = [
        "RegSetValue",
        "RegSetKeyValue",
        "RegCreateKey",
        "RegDelete",
        "RegOpenKey",
        "RegSaveKey",
        "GroupPolicy",
        "ChangeServiceConfig",
        "ControlService",
        "OpenSCManager",
        "Dism",
        "dism.exe",
        "reg.exe",
        "sc.exe",
        "bcdedit.exe",
        "powercfg",
        "powershell",
        "cmd.exe",
        "PowerSetActive",
        "PowerWrite",
        "ChangeDisplaySettings",
        "SetDisplayConfig",
        "SetSystemPowerState",
        "ExitWindows",
        "InitiateSystemShutdown",
        "ExecMethod",
        "PutInstance",
        "URLDownload",
        "http://",
        "WinHttp",
        "remove_file",
        "remove_dir",
        "Command::new",
    ];

    fn production(text: &str) -> &str {
        text.split("#[cfg(test)]").next().unwrap()
    }

    #[test]
    fn nothing_here_can_change_the_system() {
        for (file, text) in SOURCES {
            for word in FORBIDDEN {
                assert!(!production(text).contains(word), "{file}: {word}");
            }
        }
    }

    #[test]
    fn every_file_of_the_section_is_checked() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/gaming");
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".rs") && name != "mod.rs" {
                assert!(SOURCES.iter().any(|(f, _)| *f == name), "{name}");
            }
        }
    }

    #[test]
    fn games_are_never_uninstalled_by_this_section() {
        for (file, text) in SOURCES {
            assert!(!production(text).contains("steam://"), "{file}");
        }
        assert!(!include_str!("catalog.json").contains("\"destino\": \"steam://"));
    }
}

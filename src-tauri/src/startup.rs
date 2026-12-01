//! Command-line contract of the app. Privileged verbs are parsed strictly: any extra or
//! malformed argument next to them is rejected instead of ignored.

use crate::service::protocol::parse_user_sid;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppArgs {
    pub drive: Option<String>,
    pub relaunch: bool,
    /// `--background`: start in the tray, without window.
    pub background: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupMode {
    App(AppArgs),
    InstallService {
        allowed_sid: String,
    },
    UninstallService,
    /// Scheduled run of one profile, without window.
    ScheduledClean {
        profile_id: String,
        /// 0 for the scheduled run; 1 and up for the retries of a postponed one.
        attempt: u8,
    },
    /// Elevated scheduled run; only the elevated task starts it.
    ElevatedClean {
        profile_id: String,
        plan: String,
    },
    RegisterElevatedTask {
        user_sid: String,
        spec: String,
    },
    DeleteElevatedTask {
        profile_id: String,
    },
    /// Used by the uninstaller.
    RemoveScheduledTasks,
    CreateRestorePoint,
    /// Toast buttons.
    OpenRun {
        run_id: String,
    },
    PauseScheduled {
        token: String,
    },
    /// Button of a background toast: shows one of [`OPEN_PAGES`].
    OpenPage {
        page: String,
    },
    /// "Limpiar ahora" of a background toast.
    QuickClean {
        token: String,
    },
    /// "Analyze with ScanCleaner" of Explorer; `None` if the folder cannot be opened.
    Explore {
        folder: Option<String>,
    },
    /// Used by the installer and the uninstaller.
    InstallExplorerMenu,
    RemoveExplorerMenu,
    Invalid,
}

pub const RUN_URI_PREFIX: &str = "scancleaner://run/";
pub const PAUSE_URI_PREFIX: &str = "scancleaner://pause/";
pub const OPEN_URI_PREFIX: &str = "scancleaner://open/";
pub const QUICK_CLEAN_URI_PREFIX: &str = "scancleaner://quick-clean/";
/// Views a toast or the tray can open.
pub const OPEN_PAGES: [&str; 3] = ["home", "dev_cleaner", "settings"];

const SCHEDULED_VERB: &str = "--scheduled-clean";
const REGISTER_TASK_VERB: &str = "--register-elevated-task";
const DELETE_TASK_VERB: &str = "--delete-elevated-task";
const REMOVE_TASKS_VERB: &str = "--remove-scheduled-tasks";
const RESTORE_POINT_VERB: &str = "--create-restore-point";
pub const EXPLORE_VERB: &str = "--explore";
const INSTALL_MENU_VERB: &str = "--install-explorer-menu";
const REMOVE_MENU_VERB: &str = "--remove-explorer-menu";
/// Bytes. Escaped for the pipe between instances it still fits in one frame.
pub const MAX_FOLDER: usize = 1900;
const MAX_HEX_ARG: usize = 24 * 1024;

/// Lowercase slug: safe in a task name, a command line and a file name.
pub fn is_valid_profile_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

fn is_hex_arg(text: &str) -> bool {
    (2..=MAX_HEX_ARG).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Toast links. Windows may add a trailing slash.
fn parse_uri(uri: &str) -> StartupMode {
    let clean = uri.trim_end_matches('/');
    if let Some(id) = clean.strip_prefix(RUN_URI_PREFIX) {
        if let Ok(run) = uuid::Uuid::parse_str(id) {
            return StartupMode::OpenRun {
                run_id: run.to_string(),
            };
        }
    }
    let is_token = |t: &&str| t.len() == 32 && t.bytes().all(|b| b.is_ascii_hexdigit());
    if let Some(token) = clean.strip_prefix(PAUSE_URI_PREFIX).filter(is_token) {
        return StartupMode::PauseScheduled {
            token: token.to_string(),
        };
    }
    if let Some(token) = clean.strip_prefix(QUICK_CLEAN_URI_PREFIX).filter(is_token) {
        return StartupMode::QuickClean {
            token: token.to_string(),
        };
    }
    if let Some(page) = clean
        .strip_prefix(OPEN_URI_PREFIX)
        .filter(|p| OPEN_PAGES.contains(p))
    {
        return StartupMode::OpenPage {
            page: page.to_string(),
        };
    }
    StartupMode::Invalid
}

const INSTALL_VERB: &str = "--install-service";
const UNINSTALL_VERB: &str = "--uninstall-service";

pub fn parse_startup_args(args: &[String]) -> StartupMode {
    let parts: Vec<&str> = args.iter().map(String::as_str).collect();
    match parts.as_slice() {
        [INSTALL_VERB, "--allowed-sid", sid] => match parse_user_sid(sid) {
            Ok(allowed_sid) => StartupMode::InstallService { allowed_sid },
            Err(_) => StartupMode::Invalid,
        },
        [UNINSTALL_VERB] => StartupMode::UninstallService,
        [SCHEDULED_VERB, "--profile", id] if is_valid_profile_id(id) => {
            StartupMode::ScheduledClean {
                profile_id: (*id).to_string(),
                attempt: 0,
            }
        }
        [SCHEDULED_VERB, "--profile", id, "--retry", attempt @ ("1" | "2" | "3" | "4")]
            if is_valid_profile_id(id) =>
        {
            StartupMode::ScheduledClean {
                profile_id: (*id).to_string(),
                attempt: attempt.parse().unwrap_or(0),
            }
        }
        [SCHEDULED_VERB, "--profile", id, "--elevated", "--plan", plan]
            if is_valid_profile_id(id) && is_hex_arg(plan) =>
        {
            StartupMode::ElevatedClean {
                profile_id: (*id).to_string(),
                plan: (*plan).to_string(),
            }
        }
        [REGISTER_TASK_VERB, "--user-sid", sid, "--spec", spec] if is_hex_arg(spec) => {
            match parse_user_sid(sid) {
                Ok(user_sid) => StartupMode::RegisterElevatedTask {
                    user_sid,
                    spec: (*spec).to_string(),
                },
                Err(_) => StartupMode::Invalid,
            }
        }
        [DELETE_TASK_VERB, "--profile", id] if is_valid_profile_id(id) => {
            StartupMode::DeleteElevatedTask {
                profile_id: (*id).to_string(),
            }
        }
        [REMOVE_TASKS_VERB] => StartupMode::RemoveScheduledTasks,
        [RESTORE_POINT_VERB] => StartupMode::CreateRestorePoint,
        [EXPLORE_VERB, raw] if !raw.starts_with('-') => StartupMode::Explore {
            folder: folder_argument(raw),
        },
        [INSTALL_MENU_VERB] => StartupMode::InstallExplorerMenu,
        [REMOVE_MENU_VERB] => StartupMode::RemoveExplorerMenu,
        [uri] if uri.starts_with("scancleaner:") => parse_uri(uri),
        // `--service` belongs to the separate index service binary, never to the app.
        other
            if other.iter().any(|a| {
                [
                    INSTALL_VERB,
                    UNINSTALL_VERB,
                    "--service",
                    "--allowed-sid",
                    SCHEDULED_VERB,
                    REGISTER_TASK_VERB,
                    DELETE_TASK_VERB,
                    REMOVE_TASKS_VERB,
                    RESTORE_POINT_VERB,
                    EXPLORE_VERB,
                    INSTALL_MENU_VERB,
                    REMOVE_MENU_VERB,
                ]
                .contains(a)
                    || a.starts_with("scancleaner:")
            }) =>
        {
            StartupMode::Invalid
        }
        other => StartupMode::App(parse_app_args(other)),
    }
}

fn parse_app_args(args: &[&str]) -> AppArgs {
    let mut out = AppArgs::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match *arg {
            "--relaunch" => out.relaunch = true,
            // The second spelling was written to the Run key by earlier versions.
            "--background" | "--minimized-tray" => out.background = true,
            "--drive" => out.drive = it.next().and_then(|v| normalize_drive_arg(v)),
            _ => {}
        }
    }
    out
}

/// Accepts exactly `X:` or `X:\` and returns `X:\`; anything else is discarded.
pub fn normalize_drive_arg(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let letter = trimmed.chars().next().filter(char::is_ascii_alphabetic)?;
    matches!(&trimmed[1..], ":" | ":\\").then(|| format!("{}:\\", letter.to_ascii_uppercase()))
}

/// The folder as Explorer passes it: `"C:\"` is read back as `C:"`, because `\"` is a quote.
fn folder_argument(raw: &str) -> Option<String> {
    match raw.strip_suffix('"') {
        Some(start) => check_folder(&format!("{start}\\")),
        None => check_folder(raw),
    }
}

/// Accepts only a plain `X:\...` path and returns it without the last separator. Network, device
/// and relative paths, streams and `..` are discarded. Does not touch the disk.
pub fn check_folder(raw: &str) -> Option<String> {
    let mut chars = raw.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    let rest = chars.as_str().strip_prefix(":\\")?;
    let invalid = |c: char| c.is_control() || "<>:\"/|?*".contains(c);
    if raw.len() > MAX_FOLDER || rest.contains(invalid) {
        return None;
    }
    let rest = rest.strip_suffix('\\').unwrap_or(rest);
    if !rest.is_empty() && rest.split('\\').any(|p| matches!(p, "" | "." | "..")) {
        return None;
    }
    Some(format!("{}:\\{rest}", letter.to_ascii_uppercase()))
}

/// Parameters used to relaunch elevated. Only a validated drive letter crosses the boundary.
pub fn relaunch_parameters(active_drive: Option<&str>) -> String {
    match active_drive.and_then(normalize_drive_arg) {
        Some(drive) => format!("--relaunch --drive {}", drive.trim_end_matches('\\')),
        None => "--relaunch".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-3623811015-3361044348-30300820-1013";

    fn parse(args: &[&str]) -> StartupMode {
        parse_startup_args(&args.iter().map(|s| (*s).to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn privileged_verbs_accept_only_their_exact_form() {
        assert_eq!(
            parse(&["--install-service", "--allowed-sid", SID]),
            StartupMode::InstallService {
                allowed_sid: SID.to_string()
            }
        );
        assert_eq!(
            parse(&["--uninstall-service"]),
            StartupMode::UninstallService
        );
        for bad in [
            vec!["--install-service"],
            vec!["--install-service", "--allowed-sid", "S-1-1-0"],
            vec!["--install-service", "--allowed-sid", SID, "--drive"],
            vec!["--relaunch", "--install-service", "--allowed-sid", SID],
            vec!["--uninstall-service", "--relaunch"],
            vec!["--service", "--allowed-sid", SID],
        ] {
            assert_eq!(parse(&bad), StartupMode::Invalid, "{bad:?}");
        }
    }

    #[test]
    fn drive_argument_never_carries_anything_but_a_letter() {
        assert_eq!(normalize_drive_arg("d:"), Some("D:\\".to_string()));
        assert_eq!(normalize_drive_arg("D:\\"), Some("D:\\".to_string()));
        for bad in [
            "",
            "D",
            "D:\\x",
            "D:\" --uninstall-service",
            "1:",
            "ñ:",
            "\\\\s\\c",
        ] {
            assert_eq!(normalize_drive_arg(bad), None, "{bad}");
        }
        assert_eq!(relaunch_parameters(Some("c:\\")), "--relaunch --drive C:");
        assert_eq!(
            relaunch_parameters(Some("C:\" --install-service \"")),
            "--relaunch"
        );
        assert_eq!(
            parse(&["--relaunch", "--drive", "C:"]),
            StartupMode::App(AppArgs {
                drive: Some("C:\\".to_string()),
                relaunch: true,
                background: false
            })
        );
    }

    #[test]
    fn scheduled_verbs_accept_only_their_exact_form() {
        let profile_id = "mantenimiento-semanal".to_string();
        assert_eq!(
            parse(&["--scheduled-clean", "--profile", &profile_id]),
            StartupMode::ScheduledClean {
                profile_id: profile_id.clone(),
                attempt: 0
            }
        );
        for (text, attempt) in [("1", 1), ("4", 4)] {
            assert_eq!(
                parse(&["--scheduled-clean", "--profile", "p", "--retry", text]),
                StartupMode::ScheduledClean {
                    profile_id: "p".to_string(),
                    attempt
                }
            );
        }
        let elevated = [
            "--scheduled-clean",
            "--profile",
            "p",
            "--elevated",
            "--plan",
            "7b7d",
        ];
        assert_eq!(
            parse(&elevated),
            StartupMode::ElevatedClean {
                profile_id: "p".to_string(),
                plan: "7b7d".to_string()
            }
        );
        assert_eq!(
            parse(&["--remove-scheduled-tasks"]),
            StartupMode::RemoveScheduledTasks
        );
        for bad in [
            vec!["--scheduled-clean"],
            vec!["--scheduled-clean", "--profile", "../x"],
            vec!["--scheduled-clean", "--profile", "p", "--drive", "C:"],
            vec!["--scheduled-clean", "--profile", "p", "--elevated"],
            vec!["--scheduled-clean", "--profile", "p", "--retry"],
            vec!["--scheduled-clean", "--profile", "p", "--retry", "0"],
            vec!["--scheduled-clean", "--profile", "p", "--retry", "5"],
            vec!["--scheduled-clean", "--profile", "p", "--retry", "01"],
            vec!["--scheduled-clean", "--profile", "../x", "--retry", "1"],
            vec![
                "--register-elevated-task",
                "--user-sid",
                SID,
                "--spec",
                "zz",
            ],
            vec![
                "--register-elevated-task",
                "--user-sid",
                "S-1-1-0",
                "--spec",
                "7b7d",
            ],
            vec!["--remove-scheduled-tasks", "--relaunch"],
            vec!["--relaunch", "--create-restore-point"],
        ] {
            assert_eq!(parse(&bad), StartupMode::Invalid, "{bad:?}");
        }
    }

    #[test]
    fn toast_links_carry_only_an_id_or_a_token() {
        let id = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
        let run = format!("scancleaner://run/{id}/");
        assert_eq!(
            parse(&[&run]),
            StartupMode::OpenRun {
                run_id: id.to_string()
            }
        );
        for bad in [
            "scancleaner://run/C:/x",
            "scancleaner://pause/corto",
            "scancleaner://clean/all",
            "scancleaner://open/history",
            "scancleaner://open/../settings",
            "scancleaner://quick-clean/",
            "scancleaner://quick-clean/zz504e04f8941d39a0c0305e82c33011",
            "scancleaner:",
        ] {
            assert_eq!(parse(&[bad]), StartupMode::Invalid, "{bad}");
        }
        assert_eq!(parse(&["--relaunch", &run]), StartupMode::Invalid);
        assert_eq!(
            parse(&["scancleaner://open/dev_cleaner/"]),
            StartupMode::OpenPage {
                page: "dev_cleaner".to_string()
            }
        );
        let token = "3f2504e04f8941d39a0c0305e82c3301".to_string();
        assert_eq!(
            parse(&[&format!("scancleaner://quick-clean/{token}")]),
            StartupMode::QuickClean { token }
        );
    }

    #[test]
    fn the_folder_of_explorer_is_a_plain_local_path() {
        for (raw, folder) in [
            (r#"c:""#, r"C:\"),
            (r"C:\", r"C:\"),
            (r"D:\Mis cosas\ñandú\", r"D:\Mis cosas\ñandú"),
        ] {
            assert_eq!(
                parse(&["--explore", raw]),
                StartupMode::Explore {
                    folder: Some(folder.to_string())
                }
            );
        }
        for bad in [
            "",
            "C:",
            "C:a",
            r"a\b",
            r"\a",
            r"\\servidor\carpeta",
            r"\\.\C:\",
            r"\\?\C:\a",
            r"\\.\PhysicalDrive0",
            "C:/a",
            r"C:\a\..\b",
            r"C:\a\.",
            r"C:\a\\b",
            r"C:\a:flujo",
            r#"C:\a" --uninstall-service"#,
            "C:\\a\n",
            "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        ] {
            let folder = None;
            assert_eq!(
                parse(&["--explore", bad]),
                StartupMode::Explore { folder },
                "{bad}"
            );
        }
        let longest = format!(r"C:\{}", "a".repeat(MAX_FOLDER - 3));
        assert_eq!(check_folder(&longest), Some(longest.clone()));
        assert_eq!(check_folder(&format!("{longest}a")), None);
        // Only the command line has the quote of a drive.
        assert_eq!(check_folder(r#"C:""#), None);
    }

    #[test]
    fn explorer_verbs_never_mix_with_others() {
        assert_eq!(
            parse(&["--install-explorer-menu"]),
            StartupMode::InstallExplorerMenu
        );
        assert_eq!(
            parse(&["--remove-explorer-menu"]),
            StartupMode::RemoveExplorerMenu
        );
        for bad in [
            vec!["--explore"],
            vec!["--explore", "--install-service"],
            vec!["--explore", r"C:\a", r"C:\b"],
            vec!["--explore", r"C:\a", "--relaunch"],
            vec!["--relaunch", "--explore", r"C:\a"],
            vec!["--install-explorer-menu", r"C:\a"],
            vec!["--remove-explorer-menu", "--relaunch"],
        ] {
            assert_eq!(parse(&bad), StartupMode::Invalid, "{bad:?}");
        }
    }

    #[test]
    fn background_start_accepts_the_spelling_of_earlier_versions() {
        for flag in ["--background", "--minimized-tray"] {
            assert_eq!(
                parse(&[flag]),
                StartupMode::App(AppArgs {
                    background: true,
                    ..AppArgs::default()
                })
            );
        }
    }
}

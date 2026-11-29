//! Command-line contract of the app. Privileged verbs are parsed strictly: any extra or
//! malformed argument next to them is rejected instead of ignored.

use crate::service::protocol::parse_user_sid;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppArgs {
    pub drive: Option<String>,
    pub relaunch: bool,
    pub minimized_tray: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupMode {
    App(AppArgs),
    InstallService { allowed_sid: String },
    UninstallService,
    /// Scheduled run of one profile, without window.
    ScheduledClean {
        profile_id: String,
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
    Invalid,
}

pub const RUN_URI_PREFIX: &str = "scancleaner://run/";
pub const PAUSE_URI_PREFIX: &str = "scancleaner://pause/";

const SCHEDULED_VERB: &str = "--scheduled-clean";
const REGISTER_TASK_VERB: &str = "--register-elevated-task";
const DELETE_TASK_VERB: &str = "--delete-elevated-task";
const REMOVE_TASKS_VERB: &str = "--remove-scheduled-tasks";
const RESTORE_POINT_VERB: &str = "--create-restore-point";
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
    if let Some(token) = clean.strip_prefix(PAUSE_URI_PREFIX) {
        if token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return StartupMode::PauseScheduled {
                token: token.to_string(),
            };
        }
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
            "--minimized-tray" => out.minimized_tray = true,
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
                minimized_tray: false
            })
        );
    }

    #[test]
    fn scheduled_verbs_accept_only_their_exact_form() {
        let profile_id = "mantenimiento-semanal".to_string();
        assert_eq!(
            parse(&["--scheduled-clean", "--profile", &profile_id]),
            StartupMode::ScheduledClean {
                profile_id: profile_id.clone()
            }
        );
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
            vec!["--register-elevated-task", "--user-sid", SID, "--spec", "zz"],
            vec!["--register-elevated-task", "--user-sid", "S-1-1-0", "--spec", "7b7d"],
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
            "scancleaner:",
        ] {
            assert_eq!(parse(&[bad]), StartupMode::Invalid, "{bad}");
        }
        assert_eq!(parse(&["--relaunch", &run]), StartupMode::Invalid);
    }
}

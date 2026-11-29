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
    Invalid,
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
        // `--service` belongs to the separate index service binary, never to the app.
        other
            if other.iter().any(|a| {
                [INSTALL_VERB, UNINSTALL_VERB, "--service", "--allowed-sid"].contains(a)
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
}

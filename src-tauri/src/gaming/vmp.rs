//! What stops working without the Virtual Machine Platform.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::dev_cleaner::process::CommandRunner;

const WSL_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VmpConflicts {
    pub detectados: Vec<String>,
    /// Checks that gave no answer: the warning says so instead of implying "nothing".
    pub sin_comprobar: Vec<String>,
}

/// Folders to look in, so the tests never depend on this computer.
pub struct Places {
    pub program_files: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
    pub android_sdks: Vec<PathBuf>,
}

impl Places {
    pub fn real() -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let local_app_data = var("LOCALAPPDATA");
        let mut android_sdks: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
            .into_iter()
            .filter_map(var)
            .collect();
        android_sdks.extend(
            local_app_data
                .as_ref()
                .map(|l| l.join("Android").join("Sdk")),
        );
        Self {
            program_files: var("ProgramFiles"),
            local_app_data,
            android_sdks,
        }
    }
}

pub fn detect(runner: &dyn CommandRunner, places: &Places) -> VmpConflicts {
    let mut out = VmpConflicts::default();
    let distros = wsl_distros(runner);
    let docker_distro = distros
        .as_ref()
        .is_ok_and(|d| d.iter().any(|(name, _)| name.starts_with("docker-desktop")));
    match &distros {
        Ok(list) => {
            let v2: Vec<&str> = list
                .iter()
                .filter(|(name, version)| *version == 2 && !name.starts_with("docker-desktop"))
                .map(|(name, _)| name.as_str())
                .collect();
            if !v2.is_empty() {
                out.detectados.push(format!("WSL2 ({})", v2.join(", ")));
            }
        }
        Err(()) => out.sin_comprobar.push("WSL2".into()),
    }

    let docker_exe = Path::new("Docker")
        .join("Docker")
        .join("Docker Desktop.exe");
    let docker_installed = places
        .program_files
        .iter()
        .chain(places.local_app_data.iter())
        .any(|base| base.join(&docker_exe).is_file());
    if docker_distro
        || docker_installed
        || runner.running_processes().contains("docker desktop.exe")
    {
        out.detectados.push("Docker Desktop".into());
    }

    let emulator = Path::new("emulator").join("emulator.exe");
    if places
        .android_sdks
        .iter()
        .any(|sdk| sdk.join(&emulator).is_file())
    {
        out.detectados
            .push("[[gaming.settings.androidEmulator]]".into());
    }
    out
}

/// Distributions and their WSL version. Without WSL there are none; any other failure is unknown.
fn wsl_distros(runner: &dyn CommandRunner) -> Result<Vec<(String, u32)>, ()> {
    let out = runner.run("wsl.exe", &["--list", "--verbose"], None, WSL_TIMEOUT);
    if out.not_found {
        return Ok(Vec::new());
    }
    if out.timed_out || !out.success {
        return Err(());
    }
    parse_wsl_list(&out.stdout).ok_or(())
}

/// `NAME STATE VERSION` rows; the header is translated, so only the shape matters. `wsl.exe`
/// answers in UTF-16, which reaches here with a NUL after each character.
fn parse_wsl_list(stdout: &str) -> Option<Vec<(String, u32)>> {
    let text: String = stdout
        .chars()
        .filter(|c| *c != '\0' && *c != '\u{feff}' && *c != '\u{fffd}')
        .collect();
    let mut rows = text.lines().filter(|l| !l.trim().is_empty());
    rows.next()?;
    rows.map(|row| {
        let words: Vec<&str> = row
            .trim()
            .trim_start_matches('*')
            .split_whitespace()
            .collect();
        match words.as_slice() {
            [name, _, .., version] => Some((name.to_string(), version.parse().ok()?)),
            _ => None,
        }
    })
    .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::dev_cleaner::process::CommandOutput;
    use std::collections::HashSet;

    pub struct FakeWsl {
        pub stdout: Result<&'static str, bool>,
        pub processes: Vec<&'static str>,
    }

    impl CommandRunner for FakeWsl {
        fn run(
            &self,
            program: &str,
            args: &[&str],
            _: Option<&Path>,
            _: Duration,
        ) -> CommandOutput {
            assert_eq!((program, args), ("wsl.exe", &["--list", "--verbose"][..]));
            CommandOutput {
                success: self.stdout.is_ok(),
                exit_code: None,
                // The same bytes `wsl.exe` writes, read as UTF-8.
                stdout: self
                    .stdout
                    .map(|s| s.chars().flat_map(|c| [c, '\0']).collect())
                    .unwrap_or_default(),
                stderr: String::new(),
                timed_out: false,
                not_found: self.stdout == Err(true),
            }
        }
        fn running_processes(&self) -> HashSet<String> {
            self.processes.iter().map(|p| p.to_string()).collect()
        }
    }

    pub fn nowhere() -> Places {
        Places {
            program_files: None,
            local_app_data: None,
            android_sdks: vec![],
        }
    }

    const LIST: &str = "  NAME              STATE           VERSION\r\n* Ubuntu            Running         2\r\n  Vieja             Stopped         1\r\n  docker-desktop    Stopped         2\r\n";

    #[test]
    fn wsl2_docker_and_the_emulator_are_all_listed() {
        let sdk = tempfile::tempdir().unwrap();
        std::fs::create_dir(sdk.path().join("emulator")).unwrap();
        std::fs::write(sdk.path().join("emulator/emulator.exe"), b"").unwrap();
        let found = detect(
            &FakeWsl {
                stdout: Ok(LIST),
                processes: vec![],
            },
            &Places {
                android_sdks: vec![sdk.path().to_path_buf()],
                ..nowhere()
            },
        );
        let names: Vec<_> = found
            .detectados
            .iter()
            .map(|d| crate::i18n::resolve_in("es", d))
            .collect();
        assert_eq!(
            names,
            ["WSL2 (Ubuntu)", "Docker Desktop", "Emulador de Android"]
        );
        assert!(found.sin_comprobar.is_empty());
    }

    #[test]
    fn a_translated_header_and_wsl1_do_not_count() {
        let found = detect(
            &FakeWsl {
                stdout: Ok("  NOMBRE  ESTADO  VERSIÓN\r\n* Vieja  Detenido  1\r\n"),
                processes: vec![],
            },
            &nowhere(),
        );
        assert_eq!(found, VmpConflicts::default());
    }

    #[test]
    fn docker_is_also_found_by_its_folder_or_process() {
        let base = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(base.path().join("Docker/Docker")).unwrap();
        std::fs::write(base.path().join("Docker/Docker/Docker Desktop.exe"), b"").unwrap();
        let installed = Places {
            program_files: Some(base.path().to_path_buf()),
            ..nowhere()
        };
        let quiet = |processes| FakeWsl {
            stdout: Err(true),
            processes,
        };
        assert_eq!(
            detect(&quiet(vec![]), &installed).detectados,
            ["Docker Desktop"]
        );
        assert_eq!(
            detect(&quiet(vec!["docker desktop.exe"]), &nowhere()).detectados,
            ["Docker Desktop"]
        );
    }

    #[test]
    fn without_wsl_there_is_nothing_but_a_failure_is_reported() {
        let with = |stdout| {
            detect(
                &FakeWsl {
                    stdout,
                    processes: vec![],
                },
                &nowhere(),
            )
        };
        assert_eq!(with(Err(true)), VmpConflicts::default());
        assert_eq!(with(Err(false)).sin_comprobar, ["WSL2"]);
        assert_eq!(with(Ok("CABECERA\nalgo raro\n")).sin_comprobar, ["WSL2"]);
    }
}

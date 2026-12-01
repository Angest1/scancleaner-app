//! The app as a command line tool: `scan`, `duplicates`, `clean`, `--version` and `--help`.
//!
//! It is the same executable as the window, started with one of these words first. No window,
//! tray or single instance is involved. Output goes to the console of the caller, unless the
//! caller redirected it. Exit codes: 0 ok, 1 error, 2 partial, 3 invalid arguments.

mod args;
mod clean;
mod console;
mod scan;
mod target;

use serde::Serialize;

use crate::i18n;
pub use args::{is_cli_command, parse, CleanMode, Command};
pub use scan::group_entries;

pub const OK: i32 = 0;
pub const ERROR: i32 = 1;
pub const PARTIAL: i32 = 2;
pub const USAGE: i32 = 3;

/// A command that did not finish: the exit code and a message (an encoded one, translated when
/// it is shown).
#[derive(Debug)]
pub struct Failure {
    pub code: i32,
    pub message: String,
}

impl Failure {
    pub fn usage(message: String) -> Self {
        Self {
            code: USAGE,
            message,
        }
    }

    pub fn error(message: String) -> Self {
        Self {
            code: ERROR,
            message,
        }
    }
}

pub fn human_bytes(bytes: u64) -> String {
    i18n::format_bytes(i18n::current(), bytes)
}

fn print_json<T: Serialize>(value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => println!("{text}"),
        Err(e) => eprintln!("{e}"),
    }
}

fn dispatch(command: &Command) -> Result<i32, Failure> {
    match command {
        Command::Help => {
            println!("{}", crate::t!("cli.help"));
            Ok(OK)
        }
        Command::Version => {
            println!("ScanCleaner {}", env!("CARGO_PKG_VERSION"));
            Ok(OK)
        }
        Command::Scan(a) => scan::scan(a),
        Command::Duplicates(a) => scan::duplicates(a),
        Command::Clean(a) => clean::clean(a),
    }
}

/// Runs the command if the first argument is one; `None` leaves the start to the window.
pub fn try_run(args: &[String]) -> Option<i32> {
    if !args.first().is_some_and(|a| is_cli_command(a)) {
        return None;
    }
    console::attach();
    i18n::set_language(i18n::SYSTEM);
    let code = run_args(args);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Some(code)
}

/// Parses, runs and reports to the user; returns the exit code.
fn run_args(args: &[String]) -> i32 {
    let result = match parse(args) {
        Ok(command) => dispatch(&command),
        Err(message) => Err(Failure::usage(message)),
    };
    match result {
        Ok(code) => code,
        Err(failure) => {
            eprintln!("{}", i18n::resolve(&failure.message));
            if failure.code == USAGE {
                eprintln!("{}", crate::t!("cli.error.seeHelp"));
            }
            failure.code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> i32 {
        run_args(&args.iter().map(|s| (*s).to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_word_that_is_not_ours_leaves_the_start_to_the_window() {
        assert_eq!(try_run(&["--background".to_string()]), None);
        assert_eq!(try_run(&[]), None);
    }

    #[test]
    fn exit_codes_0_1_and_3() {
        let dir = tempfile::TempDir::new().unwrap();
        let folder = dir.path().to_string_lossy().into_owned();
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();
        assert_eq!(run(&["--version"]), OK);
        assert_eq!(run(&["--help"]), OK);
        assert_eq!(run(&["scan", &folder, "--json"]), OK);
        // Invalid arguments.
        assert_eq!(run(&["scan"]), USAGE);
        assert_eq!(run(&["scan", &folder, "--nope"]), USAGE);
        assert_eq!(run(&["scan", &format!(r"{folder}\missing")]), USAGE);
        assert_eq!(run(&["duplicates", &folder, "--top", "1"]), USAGE);
        assert_eq!(run(&["clean", "--profile", "no/such"]), USAGE);
        let taken = dir.path().join("out.json");
        std::fs::write(&taken, "mine").unwrap();
        assert_eq!(
            run(&["scan", &folder, "--export", &taken.to_string_lossy()]),
            USAGE
        );
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "mine");
        // A name Windows cannot create passes the checks and fails when written: an error.
        let bad = dir.path().join("a*.csv");
        assert_eq!(
            run(&["scan", &folder, "--export", &bad.to_string_lossy()]),
            ERROR
        );
    }
}

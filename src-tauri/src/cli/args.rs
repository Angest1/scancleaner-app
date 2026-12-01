//! Arguments of the command line: `scan`, `duplicates`, `clean`, `--version`, `--help`.
//! Strict: an unknown or repeated option, a missing value or an extra word is an error.

use std::path::PathBuf;

/// Largest depth the listing accepts.
pub const MAX_DEPTH: u32 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Scan(ScanArgs),
    Duplicates(DuplicatesArgs),
    Clean(CleanArgs),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanArgs {
    pub target: String,
    pub export: Option<PathBuf>,
    pub min_size: u64,
    pub top: Option<usize>,
    pub depth: u32,
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicatesArgs {
    pub folder: String,
    pub export: Option<PathBuf>,
    pub min_size: u64,
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanArgs {
    pub profile: String,
    pub dry_run: bool,
    pub yes: bool,
    pub json: bool,
}

/// `true` when the first argument is one of the commands of this module.
pub fn is_cli_command(first: &str) -> bool {
    matches!(
        first,
        "scan" | "duplicates" | "clean" | "--version" | "-V" | "--help" | "-h" | "help"
    )
}

/// The size of the option `--min-size`: `4096`, `500KB`, `1.5GB`, `10MiB`. Units are of 1024.
pub fn parse_size(text: &str) -> Option<u64> {
    let t = text.trim();
    let split = t
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(t.len());
    let (number, unit) = t.split_at(split);
    if number.is_empty() || number.starts_with('.') || number.ends_with('.') {
        return None;
    }
    let factor: f64 = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    let value = number.parse::<f64>().ok()? * factor;
    (value.is_finite() && value >= 0.0 && value < u64::MAX as f64).then_some(value as u64)
}

/// Words and options of one command. Each option is taken at most once.
struct Parsed {
    words: Vec<String>,
    options: Vec<(String, Option<String>)>,
}

fn split(args: &[String], with_value: &[&str], flags: &[&str]) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        words: Vec::new(),
        options: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if !arg.starts_with("--") {
            parsed.words.push(arg.clone());
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        if parsed.options.iter().any(|(n, _)| n == name) {
            return Err(crate::msg!("cli.error.repeated", option = name));
        }
        if flags.contains(&name) {
            if inline.is_some() {
                return Err(crate::msg!("cli.error.noValue", option = name));
            }
            parsed.options.push((name.to_string(), None));
        } else if with_value.contains(&name) {
            let value = match inline {
                Some(v) => v,
                None => it
                    .next()
                    .cloned()
                    .ok_or_else(|| crate::msg!("cli.error.missingValue", option = name))?,
            };
            parsed.options.push((name.to_string(), Some(value)));
        } else {
            return Err(crate::msg!("cli.error.unknownOption", option = name));
        }
    }
    Ok(parsed)
}

impl Parsed {
    fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|(n, _)| n == name)
    }
    fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }
    fn size(&self) -> Result<u64, String> {
        match self.value("--min-size") {
            None => Ok(0),
            Some(v) => parse_size(v).ok_or_else(|| {
                crate::msg!("cli.error.invalidValue", option = "--min-size", value = v)
            }),
        }
    }
    fn number(&self, name: &str) -> Result<Option<u64>, String> {
        match self.value(name) {
            None => Ok(None),
            Some(v) => v
                .parse::<u64>()
                .map(Some)
                .map_err(|_| crate::msg!("cli.error.invalidValue", option = name, value = v)),
        }
    }
    fn export(&self) -> Option<PathBuf> {
        self.value("--export").map(PathBuf::from)
    }
    /// The only word, or the error that says what is missing or left over.
    fn one_word(&self, what: &str) -> Result<String, String> {
        match self.words.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(crate::msg!("cli.error.missingArgument", what = what)),
            [_, extra, ..] => Err(crate::msg!("cli.error.unexpected", word = extra)),
        }
    }
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((first, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match first.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
        "scan" => {
            let p = split(
                rest,
                &["--export", "--min-size", "--top", "--depth"],
                &["--json"],
            )?;
            let depth = match p.number("--depth")? {
                None => 1,
                Some(d) if (1..=u64::from(MAX_DEPTH)).contains(&d) => d as u32,
                Some(d) => {
                    return Err(crate::msg!(
                        "cli.error.invalidValue",
                        option = "--depth",
                        value = d
                    ))
                }
            };
            let top = match p.number("--top")? {
                None => None,
                Some(0) => {
                    return Err(crate::msg!(
                        "cli.error.invalidValue",
                        option = "--top",
                        value = 0
                    ))
                }
                Some(n) => Some(usize::try_from(n).unwrap_or(usize::MAX)),
            };
            Ok(Command::Scan(ScanArgs {
                target: p.one_word("<drive|folder>")?,
                export: p.export(),
                min_size: p.size()?,
                top,
                depth,
                json: p.flag("--json"),
            }))
        }
        "duplicates" => {
            let p = split(rest, &["--export", "--min-size"], &["--json"])?;
            Ok(Command::Duplicates(DuplicatesArgs {
                folder: p.one_word("<folder>")?,
                export: p.export(),
                min_size: p.size()?,
                json: p.flag("--json"),
            }))
        }
        "clean" => {
            let p = split(rest, &["--profile"], &["--dry-run", "--yes", "--json"])?;
            if let Some(word) = p.words.first() {
                return Err(crate::msg!("cli.error.unexpected", word = word));
            }
            let profile = p
                .value("--profile")
                .ok_or_else(|| crate::msg!("cli.error.missingArgument", what = "--profile <id>"))?;
            Ok(Command::Clean(CleanArgs {
                profile: profile.to_string(),
                dry_run: p.flag("--dry-run"),
                yes: p.flag("--yes"),
                json: p.flag("--json"),
            }))
        }
        other => Err(crate::msg!("cli.error.unknownCommand", command = other)),
    }
}

/// What `clean` does with these flags. Only `--yes` without `--dry-run` deletes anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanMode {
    DryRun,
    Execute,
}

impl CleanArgs {
    pub fn mode(&self) -> CleanMode {
        if self.yes && !self.dry_run {
            CleanMode::Execute
        } else {
            CleanMode::DryRun
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, String> {
        parse(&args.iter().map(|s| (*s).to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn scan_takes_its_options() {
        let Ok(Command::Scan(a)) = p(&[
            "scan",
            "C:\\x",
            "--export",
            "out.csv",
            "--min-size=1MB",
            "--top",
            "5",
            "--depth",
            "3",
            "--json",
        ]) else {
            panic!("scan");
        };
        assert_eq!(a.target, "C:\\x");
        assert_eq!(a.export, Some(PathBuf::from("out.csv")));
        assert_eq!(
            (a.min_size, a.top, a.depth, a.json),
            (1 << 20, Some(5), 3, true)
        );
        let Ok(Command::Scan(d)) = p(&["scan", "D:"]) else {
            panic!("scan");
        };
        assert_eq!((d.min_size, d.top, d.depth, d.json), (0, None, 1, false));
    }

    #[test]
    fn duplicates_and_clean_take_their_options() {
        let Ok(Command::Duplicates(d)) = p(&[
            "duplicates",
            "C:\\x",
            "--min-size",
            "10KB",
            "--export",
            "d.json",
        ]) else {
            panic!("duplicates");
        };
        assert_eq!(
            (d.min_size, d.export),
            (10_240, Some(PathBuf::from("d.json")))
        );
        let Ok(Command::Clean(c)) = p(&["clean", "--profile", "weekly", "--yes", "--json"]) else {
            panic!("clean");
        };
        assert_eq!(
            (c.profile.as_str(), c.yes, c.dry_run, c.json),
            ("weekly", true, false, true)
        );
    }

    #[test]
    fn help_and_version() {
        assert_eq!(p(&["--help"]), Ok(Command::Help));
        assert_eq!(p(&["-h"]), Ok(Command::Help));
        assert_eq!(p(&["--version"]), Ok(Command::Version));
        assert_eq!(p(&[]), Ok(Command::Help));
    }

    #[test]
    fn bad_arguments_are_errors() {
        for bad in [
            vec!["scan"],
            vec!["scan", "a", "b"],
            vec!["scan", "a", "--top", "0"],
            vec!["scan", "a", "--top", "x"],
            vec!["scan", "a", "--depth", "0"],
            vec!["scan", "a", "--depth", "65"],
            vec!["scan", "a", "--min-size", "5XB"],
            vec!["scan", "a", "--export"],
            vec!["scan", "a", "--json=1"],
            vec!["scan", "a", "--json", "--json"],
            vec!["scan", "a", "--nope"],
            vec!["duplicates"],
            vec!["duplicates", "a", "--top", "3"],
            vec!["clean"],
            vec!["clean", "--yes"],
            vec!["clean", "--profile"],
            vec!["clean", "--profile", "a", "extra"],
            vec!["clean", "--profile", "a", "--force"],
            vec!["frobnicate"],
        ] {
            assert!(p(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("4096"), Some(4096));
        assert_eq!(parse_size("1.5GB"), Some(1_610_612_736));
        assert_eq!(parse_size("2 mib"), Some(2 << 20));
        for bad in ["", "KB", "-1", ".5", "1.", "1XB", "1e3"] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_yes_without_dry_run_deletes() {
        let mode = |dry_run, yes| {
            CleanArgs {
                profile: "p".into(),
                dry_run,
                yes,
                json: false,
            }
            .mode()
        };
        assert_eq!(mode(false, false), CleanMode::DryRun);
        assert_eq!(mode(true, false), CleanMode::DryRun);
        assert_eq!(mode(true, true), CleanMode::DryRun);
        assert_eq!(mode(false, true), CleanMode::Execute);
    }

    #[test]
    fn the_first_word_decides_if_it_is_ours() {
        for c in ["scan", "duplicates", "clean", "--version", "--help"] {
            assert!(is_cli_command(c));
        }
        for c in [
            "--relaunch",
            "--background",
            "--scheduled-clean",
            "scancleaner://x",
        ] {
            assert!(!is_cli_command(c));
        }
    }
}

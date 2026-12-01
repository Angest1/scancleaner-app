//! `clean --profile <id> [--dry-run] [--yes]`: the profiles of the scheduled cleanup, from the
//! command line. Without `--yes`, or with `--dry-run` next to it, it only evaluates and lists what
//! a run would delete. With `--yes` it runs exactly as the Task Scheduler would: same conditions,
//! same protections, same log, delegating to the open app when there is one.

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::time::Duration;

use super::args::{CleanArgs, CleanMode};
use super::{human_bytes, print_json, Failure, ERROR, OK, PARTIAL};
use crate::dev_cleaner::process::SystemCommandRunner;
use crate::dev_cleaner::resolver::expand_env_vars;
use crate::dev_cleaner::scan_dev_cleanup_from_trees;
use crate::dev_cleaner::schema::DevCleanerConfig;
use crate::gaming::activity::{GameAwareRunner, WinActivity};
use crate::gaming::steam::steam_root;
use crate::protection::user_protection_config_path;
use crate::scanner::model::ScanTree;
use crate::scheduled::cli::{fixed_drives, load_index, run_headless};
use crate::scheduled::delegate::{run_or_delegate, WinLink};
use crate::scheduled::evaluate::{
    allowed_drives, evaluate_profile, EvalDeps, Evaluation, IndexView,
};
use crate::scheduled::history::{read_runs, runs_dir};
use crate::scheduled::profile::{check_user_protection_file, CleanProfile, ScheduledConfig};
use crate::scheduled::recycle::ShellRecycleBin;
use crate::scheduled::rules::{RunMode, ScheduledCatalog};
use crate::scheduled::runner::{CachedProcessRunner, RunOutcome, RunSummary};
use crate::scheduled::stop::{RuntimeProbe, WinProbe};
use crate::scheduled::toast;
use crate::startup::is_valid_profile_id;

const SCHEMA: u32 = 1;

/// Exit code of the process for the outcome of a run.
pub fn exit_code(outcome: RunOutcome) -> i32 {
    match outcome {
        RunOutcome::Exito => OK,
        RunOutcome::Error | RunOutcome::Interrumpida => ERROR,
        // Stopped, postponed or not started: something was left undone.
        RunOutcome::Parcial | RunOutcome::Omitida | RunOutcome::Pospuesta => PARTIAL,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileRef {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RuleLine {
    rule_id: String,
    name: String,
    category: String,
    items: usize,
    bytes: u64,
    upper_bound: bool,
    /// Why the rule would not run; empty if it would.
    skipped: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ItemLine {
    path: String,
    rule_id: String,
    size_bytes: u64,
    upper_bound: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DryRunReport {
    schema_version: u32,
    command: &'static str,
    mode: &'static str,
    profile: ProfileRef,
    /// `false` when the profile would not run now (no drive meets its conditions).
    would_run: bool,
    estimated_bytes: u64,
    review_bytes: u64,
    rules: Vec<RuleLine>,
    items: Vec<ItemLine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunReport {
    schema_version: u32,
    command: &'static str,
    mode: &'static str,
    profile: ProfileRef,
    outcome: RunOutcome,
    exit_code: i32,
    reason: Option<String>,
    /// `None` when the run did not start (another one in progress, conditions not met).
    summary: Option<RunSummary>,
}

fn load_profile(
    args: &CleanArgs,
) -> Result<(CleanProfile, ScheduledConfig, ScheduledCatalog), Failure> {
    if !is_valid_profile_id(&args.profile) {
        return Err(Failure::usage(crate::msg!(
            "cli.error.invalidProfile",
            profile = args.profile
        )));
    }
    let config = ScheduledConfig::load().map_err(Failure::error)?;
    let catalog = ScheduledCatalog::load().map_err(Failure::error)?;
    let profile = config.profile(&args.profile).cloned().ok_or_else(|| {
        Failure::usage(crate::msg!(
            "cli.error.unknownProfile",
            profile = args.profile
        ))
    })?;
    profile.validate(&catalog).map_err(|e| {
        Failure::usage(crate::msg!(
            "cli.error.badProfile",
            profile = args.profile,
            reason = e
        ))
    })?;
    check_user_protection_file(&user_protection_config_path()).map_err(Failure::error)?;
    Ok((profile, config, catalog))
}

/// The same evaluation a run does, on the saved index brought up to date, without deleting.
fn evaluate(profile: &CleanProfile, catalog: &ScheduledCatalog) -> Evaluation {
    let (trees, _) = load_index(profile, catalog);
    let refs: Vec<&ScanTree> = trees.iter().collect();
    let view = IndexView {
        trees: refs.clone(),
    };
    let system = SystemCommandRunner;
    let game_aware = GameAwareRunner {
        inner: &system,
        probe: &WinActivity,
    };
    let runner = CachedProcessRunner::new(&game_aware);
    let deps = EvalDeps {
        catalog,
        view: &view,
        dev_config: DevCleanerConfig::load(),
        report: &|cfg| scan_dev_cleanup_from_trees(cfg, &refs),
        runner: &runner,
        recycle: &ShellRecycleBin,
        expand: &expand_env_vars,
        drives: fixed_drives(),
        steam_root: steam_root(),
        now_ts: Utc::now().timestamp(),
    };
    evaluate_profile(profile, RunMode::User, &deps)
}

fn dry_run_report(profile: &CleanProfile, catalog: &ScheduledCatalog) -> DryRunReport {
    let would_run = !allowed_drives(profile, &fixed_drives()).is_empty();
    let eval = if would_run {
        evaluate(profile, catalog)
    } else {
        Evaluation::default()
    };
    DryRunReport {
        schema_version: SCHEMA,
        command: "clean",
        mode: "dry-run",
        profile: ProfileRef {
            id: profile.id.clone(),
            name: profile.nombre.clone(),
        },
        would_run,
        estimated_bytes: eval.estimated_bytes(),
        review_bytes: eval.review_bytes,
        rules: eval
            .rules
            .iter()
            .map(|r| RuleLine {
                rule_id: r.rule_id.clone(),
                name: r.nombre.clone(),
                category: r.categoria.clone(),
                items: r.items,
                bytes: r.bytes,
                upper_bound: r.upper_bound,
                skipped: r.skipped.as_deref().map(crate::i18n::resolve),
            })
            .collect(),
        items: eval
            .items
            .iter()
            .map(|i| ItemLine {
                path: i.candidate.path.clone(),
                rule_id: i.candidate.rule_id.clone(),
                size_bytes: i.candidate.size_bytes,
                upper_bound: i.upper_bound,
            })
            .collect(),
    }
}

fn dry_run(
    args: &CleanArgs,
    profile: &CleanProfile,
    catalog: &ScheduledCatalog,
) -> Result<i32, Failure> {
    let report = dry_run_report(profile, catalog);
    let would_run = report.would_run;
    if args.json {
        print_json(&report);
    } else {
        println!(
            "{}",
            crate::t!(
                "cli.clean.dryRun",
                profile = profile.nombre,
                size = crate::i18n::bytes(report.estimated_bytes),
                count = crate::i18n::count(report.items.len())
            )
        );
        if !would_run {
            println!("{}", crate::t!("cli.clean.noDrive"));
        }
        for r in &report.rules {
            match &r.skipped {
                Some(why) => println!("  {}: {why}", r.name),
                None => println!("  {:>10}  {} ({})", human_bytes(r.bytes), r.name, r.items),
            }
        }
        println!("{}", crate::t!("cli.clean.nothingDeleted"));
    }
    Ok(OK)
}

/// The summary the run saved, if it saved one after `since`.
fn saved_summary(profile_id: &str, since: DateTime<Utc>) -> Option<RunSummary> {
    read_runs(&runs_dir()).into_iter().find(|r| {
        r.profile_id == profile_id
            && DateTime::parse_from_rfc3339(&r.started_at)
                .is_ok_and(|t| t.with_timezone(&Utc) >= since)
    })
}

fn execute(
    args: &CleanArgs,
    profile: &CleanProfile,
    config: &ScheduledConfig,
    catalog: &ScheduledCatalog,
) -> Result<i32, Failure> {
    // Same rule as the Task Scheduler: a profile that is off or paused is not run.
    if !(config.enabled && profile.activo && !profile.pausado) {
        return Err(Failure::error(crate::msg!(
            "cli.error.profileInactive",
            profile = profile.id
        )));
    }
    let since = Utc::now();
    let outcome = if WinProbe::default().game_running() {
        RunOutcome::Pospuesta
    } else {
        let max_wait = Duration::from_secs(u64::from(profile.condiciones.limite_min) * 60);
        run_or_delegate(&WinLink::default(), &profile.id, max_wait, || {
            run_headless(profile, catalog)
        })
        .map_err(Failure::error)?
    };
    toast::flush();
    let summary = saved_summary(&profile.id, since);
    let code = exit_code(outcome);
    let reason = summary
        .as_ref()
        .and_then(|s| s.reason.as_deref())
        .map(crate::i18n::resolve);
    if args.json {
        print_json(&RunReport {
            schema_version: SCHEMA,
            command: "clean",
            mode: "run",
            profile: ProfileRef {
                id: profile.id.clone(),
                name: profile.nombre.clone(),
            },
            outcome,
            exit_code: code,
            reason,
            summary,
        });
    } else {
        let key = match outcome {
            RunOutcome::Exito => "exito",
            RunOutcome::Parcial => "parcial",
            RunOutcome::Error | RunOutcome::Interrumpida => "error",
            RunOutcome::Omitida => "omitida",
            RunOutcome::Pospuesta => "pospuesta",
        };
        let outcome_text = crate::i18n::resolve(&format!("[[cli.clean.outcome.{key}]]"));
        println!(
            "{}",
            crate::t!(
                "cli.clean.result",
                profile = profile.nombre,
                outcome = outcome_text
            )
        );
        if let Some(s) = &summary {
            println!(
                "{}",
                crate::t!(
                    "cli.clean.freed",
                    size = crate::i18n::bytes(s.freed_bytes),
                    count = crate::i18n::count(s.items_ok),
                    failed = crate::i18n::count(s.items_failed)
                )
            );
        }
        if let Some(why) = reason {
            println!("{why}");
        }
    }
    Ok(code)
}

/// The only place that chooses between listing and deleting: `execute` is called only when the
/// arguments say `--yes` without `--dry-run`.
fn decide(
    args: &CleanArgs,
    profile: &CleanProfile,
    catalog: &ScheduledCatalog,
    execute: impl FnOnce() -> Result<i32, Failure>,
) -> Result<i32, Failure> {
    match args.mode() {
        CleanMode::DryRun => dry_run(args, profile, catalog),
        CleanMode::Execute => execute(),
    }
}

pub fn clean(args: &CleanArgs) -> Result<i32, Failure> {
    let (profile, config, catalog) = load_profile(args)?;
    decide(args, &profile, &catalog, || {
        execute(args, &profile, &config, &catalog)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_follow_the_documented_table() {
        assert_eq!(exit_code(RunOutcome::Exito), 0);
        assert_eq!(exit_code(RunOutcome::Error), 1);
        assert_eq!(exit_code(RunOutcome::Interrumpida), 1);
        for partial in [
            RunOutcome::Parcial,
            RunOutcome::Omitida,
            RunOutcome::Pospuesta,
        ] {
            assert_eq!(exit_code(partial), 2);
        }
    }

    #[test]
    fn a_profile_that_is_not_a_slug_is_an_argument_error_before_anything_is_read() {
        for bad in ["../x", "A", "", "a b", "-a"] {
            let args = CleanArgs {
                profile: bad.into(),
                dry_run: false,
                yes: true,
                json: false,
            };
            assert_eq!(
                clean(&args).err().map(|f| f.code),
                Some(super::super::USAGE),
                "{bad}"
            );
        }
    }

    fn limited_profile() -> CleanProfile {
        use crate::scheduled::profile::ProfileRule;
        let mut p = CleanProfile::default_weekly();
        p.reglas = vec![ProfileRule::new("sys-user-temp", Some(24))];
        // A drive that is not there: the dry run answers without reading any index.
        p.unidades = vec!["Q:\\".to_string()];
        p
    }

    fn args(dry_run: bool, yes: bool) -> CleanArgs {
        CleanArgs {
            profile: "mantenimiento-semanal".into(),
            dry_run,
            yes,
            json: true,
        }
    }

    #[test]
    fn without_yes_or_with_dry_run_nothing_is_run_and_nothing_is_written() {
        let catalog =
            ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).expect("catalog");
        let profile = limited_profile();
        profile.validate(&catalog).expect("profile");
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("precious.txt");
        std::fs::write(&file, "keep me").unwrap();
        let runs_before = read_runs(&runs_dir()).len();
        for (dry_run, yes) in [(false, false), (true, false), (true, true)] {
            let called = std::cell::Cell::new(false);
            let code = decide(&args(dry_run, yes), &profile, &catalog, || {
                called.set(true);
                Ok(OK)
            });
            assert_eq!(code.ok(), Some(OK), "dry_run={dry_run} yes={yes}");
            assert!(!called.get(), "dry_run={dry_run} yes={yes}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep me");
        }
        assert_eq!(read_runs(&runs_dir()).len(), runs_before);
        // With `--yes` alone the run is the one asked for.
        let called = std::cell::Cell::new(false);
        let _ = decide(&args(false, true), &profile, &catalog, || {
            called.set(true);
            Ok(OK)
        });
        assert!(called.get());
    }

    #[test]
    fn the_dry_run_report_is_valid_json_with_its_fields() {
        let catalog =
            ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).expect("catalog");
        let report = dry_run_report(&limited_profile(), &catalog);
        let v: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
        for key in [
            "schemaVersion",
            "command",
            "mode",
            "profile",
            "wouldRun",
            "estimatedBytes",
            "reviewBytes",
            "rules",
            "items",
        ] {
            assert!(v.get(key).is_some(), "{key}");
        }
        assert_eq!(v["mode"], "dry-run");
        let run = serde_json::to_value(RunReport {
            schema_version: SCHEMA,
            command: "clean",
            mode: "run",
            profile: ProfileRef {
                id: "p".into(),
                name: "P".into(),
            },
            outcome: RunOutcome::Parcial,
            exit_code: 2,
            reason: None,
            summary: None,
        })
        .unwrap();
        assert_eq!(run["outcome"], "parcial");
        assert_eq!(run["exitCode"], 2);
    }
}

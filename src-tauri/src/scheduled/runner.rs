//! Runs one profile: evaluate, delete through the existing pipeline, measure and summarize.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::cleaner::guardrails::is_reparse_point;
use crate::deletion::fast_delete::{delete_tree_parallel_fast, TRASH_STAGING_DIR_NAME};
use crate::dev_cleaner::executor::{
    build_dev_cleanup_plan, execute_dev_cleanup_plan_with_progress,
};
use crate::dev_cleaner::process::{CommandOutput, CommandRunner};
use crate::dev_cleaner::schema::{DevCandidate, DevPreviewItemInput, DevPreviewRequest};
use crate::protection::is_protected_default;
use crate::reconcile::triggers::DiskSpaceProvider;
use crate::scanner::derived::volume_root_of_path;
use crate::storage::{append_cleanup_log, with_scheduled_log, CleanupLogEntry};

use super::evaluate::{
    evaluate_profile, recheck_path, EvalDeps, EvalItem, Evaluation, ItemKind, RulePreview,
};
use super::profile::{CleanProfile, NotifyPolicy};
use super::rules::{RunMode, ScheduledCatalog};
use super::stop::{RuntimeProbe, StopGuard, StopReason};

const MAX_LISTED: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Exito,
    Parcial,
    Error,
    /// Nothing was done: another run in progress, or the conditions were not met.
    Omitida,
    /// A game was running: what is left is tried again later.
    Pospuesta,
    /// The process ended before writing its summary.
    Interrumpida,
}

impl RunOutcome {
    /// Process exit code, kept by the Task Scheduler as the last result.
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Exito => 0,
            Self::Parcial => 3,
            Self::Error | Self::Interrumpida => 4,
            Self::Omitida => 5,
            Self::Pospuesta => 6,
        }
    }

    /// Of a run that could not start for `reason`.
    pub fn not_started(reason: StopReason) -> Self {
        match reason {
            StopReason::Game => Self::Pospuesta,
            _ => Self::Omitida,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryFreed {
    pub categoria: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRule {
    pub nombre: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub run_id: String,
    pub started_at: String,
    pub finished_at: String,
    pub origen: String,
    pub profile_id: String,
    pub profile_name: String,
    pub elevated: bool,
    pub outcome: RunOutcome,
    pub reason: Option<String>,
    pub estimated_bytes: u64,
    pub freed_bytes: u64,
    pub real_freed_bytes: u64,
    pub review_bytes: u64,
    pub items_ok: usize,
    pub items_failed: usize,
    pub items_skipped: usize,
    pub categories: Vec<CategoryFreed>,
    pub skipped_rules: Vec<SkippedRule>,
    pub errors: Vec<String>,
    pub pending_items: usize,
    #[serde(skip)]
    pub touched_paths: Vec<PathBuf>,
}

impl RunSummary {
    pub fn new(profile: &CleanProfile, mode: RunMode, run_id: &str) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            run_id: run_id.to_string(),
            started_at: now.clone(),
            finished_at: now,
            origen: crate::storage::ORIGEN_PROGRAMADO.to_string(),
            profile_id: profile.id.clone(),
            profile_name: profile.nombre.clone(),
            elevated: mode == RunMode::Elevated,
            outcome: RunOutcome::Exito,
            reason: None,
            estimated_bytes: 0,
            freed_bytes: 0,
            real_freed_bytes: 0,
            review_bytes: 0,
            items_ok: 0,
            items_failed: 0,
            items_skipped: 0,
            categories: Vec::new(),
            skipped_rules: Vec::new(),
            errors: Vec::new(),
            pending_items: 0,
            touched_paths: Vec::new(),
        }
    }

    pub fn finish(mut self, outcome: RunOutcome, reason: Option<String>) -> Self {
        self.outcome = outcome;
        self.reason = reason;
        self.finished_at = Utc::now().to_rfc3339();
        self
    }
}

/// Errors and partial runs always notify; the rest follows the profile.
pub fn should_notify(policy: &NotifyPolicy, s: &RunSummary) -> bool {
    match s.outcome {
        RunOutcome::Error | RunOutcome::Parcial | RunOutcome::Interrumpida => true,
        RunOutcome::Omitida | RunOutcome::Pospuesta => false,
        RunOutcome::Exito => match policy {
            NotifyPolicy::Siempre => true,
            NotifyPolicy::Nunca => false,
            NotifyPolicy::SiLiberaMas { mb } => s.real_freed_bytes > mb.saturating_mul(1024 * 1024),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemOutcome {
    /// Same vocabulary as the Dev cleanup log.
    pub status: String,
    pub freed: u64,
    pub detail: Option<String>,
}

/// What actually deletes. The real one is the existing Dev cleanup pipeline.
pub trait CleanupExecutor: Send + Sync {
    /// Logs its own outcome.
    fn run(&self, candidate: &DevCandidate, run_id: &str) -> ItemOutcome;
    fn drain_trash(&self, path: &Path) -> Result<(), String>;
}

pub struct PipelineExecutor<'a> {
    pub catalog: &'a ScheduledCatalog,
    pub runner: &'a dyn CommandRunner,
    pub log_dir: PathBuf,
}

impl CleanupExecutor for PipelineExecutor<'_> {
    fn run(&self, candidate: &DevCandidate, run_id: &str) -> ItemOutcome {
        let request = DevPreviewRequest {
            items: vec![DevPreviewItemInput {
                candidate: candidate.clone(),
                use_recycle_bin: false,
            }],
        };
        let mut plan = build_dev_cleanup_plan(request, &self.catalog.catalog, self.runner);
        // One id per run: a single staging folder and a single group in the history.
        plan.plan_id = run_id.to_string();
        if let Some(blocked) = plan.blocked_items.first() {
            let out = ItemOutcome {
                status: "blocked".to_string(),
                freed: 0,
                detail: Some(blocked.reason.clone()),
            };
            let _ = append_cleanup_log(&self.log_dir, &log_entry(run_id, candidate, &out));
            return out;
        }
        let (result, _) = execute_dev_cleanup_plan_with_progress(
            &plan,
            &self.catalog.catalog,
            self.runner,
            Some(&self.log_dir),
            None,
            false,
            None,
        );
        result.outcomes.into_iter().next().map_or_else(
            || ItemOutcome {
                status: "failed".to_string(),
                freed: 0,
                detail: Some("[[errors.scheduled.noResult]]".to_string()),
            },
            |o| ItemOutcome {
                status: o.status,
                freed: o.freed_bytes,
                detail: o.detail,
            },
        )
    }

    fn drain_trash(&self, path: &Path) -> Result<(), String> {
        let parent_ok = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n.eq_ignore_ascii_case(TRASH_STAGING_DIR_NAME));
        if !parent_ok || is_reparse_point(path) {
            return Err("[[errors.scheduled.notTrash]]".to_string());
        }
        let prot = is_protected_default(path);
        if prot.protected {
            return Err(prot
                .reason
                .unwrap_or_else(|| "[[guard.protectedPath]]".to_string()));
        }
        delete_tree_parallel_fast(path, None, None, true).map(|_| ())
    }
}

pub(super) fn log_entry(run_id: &str, c: &DevCandidate, out: &ItemOutcome) -> CleanupLogEntry {
    CleanupLogEntry {
        timestamp: Utc::now().to_rfc3339(),
        plan_id: run_id.to_string(),
        path: c.path.clone(),
        category: format!("dev:{:?}", c.categoria).to_ascii_lowercase(),
        bytes: out.freed,
        mode: "borrado-permanente".to_string(),
        status: out.status.clone(),
        detail: out.detail.clone(),
        rule_id: Some(c.rule_id.clone()),
        estimated_bytes: Some(c.size_bytes),
        real_freed_bytes: None,
        command: None,
        origen: None,
        perfil_id: None,
    }
}

/// Process list refreshed every few seconds instead of once per deleted file.
pub struct CachedProcessRunner<'a> {
    inner: &'a dyn CommandRunner,
    cache: Mutex<Option<(Instant, HashSet<String>)>>,
}

impl<'a> CachedProcessRunner<'a> {
    pub fn new(inner: &'a dyn CommandRunner) -> Self {
        Self {
            inner,
            cache: Mutex::new(None),
        }
    }
}

impl CommandRunner for CachedProcessRunner<'_> {
    fn run(
        &self,
        program: &str,
        args: &[&str],
        cwd: Option<&Path>,
        timeout: Duration,
    ) -> CommandOutput {
        self.inner.run(program, args, cwd, timeout)
    }

    fn running_processes(&self) -> HashSet<String> {
        let Ok(mut cache) = self.cache.lock() else {
            return self.inner.running_processes();
        };
        match &*cache {
            Some((at, list)) if at.elapsed() < Duration::from_secs(3) => list.clone(),
            _ => {
                let list = self.inner.running_processes();
                *cache = Some((Instant::now(), list.clone()));
                list
            }
        }
    }
}

pub struct RunDeps<'a> {
    pub eval: EvalDeps<'a>,
    pub executor: &'a dyn CleanupExecutor,
    pub space: &'a dyn DiskSpaceProvider,
    pub probe: &'a dyn RuntimeProbe,
    pub in_use: &'a dyn Fn(&Path) -> bool,
    pub log_dir: PathBuf,
    /// "Run now" from the app.
    pub attended: bool,
    pub on_progress: &'a dyn Fn(usize, usize),
}

fn log_skipped_rule(deps: &RunDeps, run_id: &str, rule: &RulePreview, reason: &str) {
    let _ = append_cleanup_log(
        &deps.log_dir,
        &CleanupLogEntry {
            timestamp: Utc::now().to_rfc3339(),
            plan_id: run_id.to_string(),
            path: rule.nombre.clone(),
            category: format!("dev:{}", rule.categoria).to_ascii_lowercase(),
            bytes: 0,
            mode: "regla".to_string(),
            status: "skipped".to_string(),
            detail: Some(reason.to_string()),
            rule_id: Some(rule.rule_id.clone()),
            estimated_bytes: Some(0),
            real_freed_bytes: None,
            command: None,
            origen: None,
            perfil_id: None,
        },
    );
}

/// Deletes one evaluated item, after checking it again. Empty result: nothing left to do.
fn run_item(deps: &RunDeps, item: &EvalItem, run_id: &str) -> Vec<ItemOutcome> {
    let spec = &deps.eval.catalog.catalog.blacklist_never;
    let done = |r: Result<(), String>, bytes: u64| ItemOutcome {
        status: if r.is_ok() {
            "deleted_permanent"
        } else {
            "failed"
        }
        .to_string(),
        freed: if r.is_ok() { bytes } else { 0 },
        detail: r.err(),
    };
    match &item.kind {
        ItemKind::Pipeline => vec![deps.executor.run(&item.candidate, run_id)],
        ItemKind::Aged { cutoff, whole_only } => {
            let path = Path::new(&item.candidate.path);
            let pieces = recheck_path(path, *cutoff, *whole_only, deps.in_use, spec);
            if pieces.is_empty() {
                let out = ItemOutcome {
                    status: "skipped".to_string(),
                    freed: 0,
                    detail: Some("[[errors.scheduled.inUse]]".to_string()),
                };
                let _ =
                    append_cleanup_log(&deps.log_dir, &log_entry(run_id, &item.candidate, &out));
                return vec![out];
            }
            pieces
                .into_iter()
                .map(|p| {
                    let mut c = item.candidate.clone();
                    c.path = p.path.to_string_lossy().into_owned();
                    c.size_bytes = p.bytes;
                    deps.executor.run(&c, run_id)
                })
                .collect()
        }
        ItemKind::Recycle(entry) => {
            let prot = is_protected_default(&entry.original_path);
            let out = if prot.protected {
                ItemOutcome {
                    status: "blocked".to_string(),
                    freed: 0,
                    detail: prot.reason,
                }
            } else {
                done(deps.eval.recycle.remove(entry), entry.bytes)
            };
            let _ = append_cleanup_log(&deps.log_dir, &log_entry(run_id, &item.candidate, &out));
            vec![out]
        }
        ItemKind::TrashJob => {
            let r = deps.executor.drain_trash(Path::new(&item.candidate.path));
            let out = done(r, item.candidate.size_bytes);
            let _ = append_cleanup_log(&deps.log_dir, &log_entry(run_id, &item.candidate, &out));
            vec![out]
        }
    }
}

fn free_by_drive(deps: &RunDeps) -> Vec<(String, u64)> {
    deps.eval
        .drives
        .iter()
        .filter_map(|d| {
            let (_, free) = deps.space.query_space(&d.root)?;
            Some((d.root.clone(), free))
        })
        .collect()
}

/// Space actually gained, adding only the drives that gained some.
fn real_freed(deps: &RunDeps, before: &[(String, u64)]) -> u64 {
    before
        .iter()
        .filter_map(|(root, was)| {
            let (_, now) = deps.space.query_space(root)?;
            Some(now.saturating_sub(*was))
        })
        .sum()
}

fn execute(
    deps: &RunDeps,
    guard: &StopGuard,
    eval: &Evaluation,
    s: &mut RunSummary,
) -> Option<StopReason> {
    let mut by_category: BTreeMap<String, u64> = BTreeMap::new();
    let total = eval.items.len();
    let mut stopped = None;
    for (idx, item) in eval.items.iter().enumerate() {
        if let Some(reason) = guard.check_running() {
            s.pending_items = total - idx;
            stopped = Some(reason);
            break;
        }
        (deps.on_progress)(idx, total);
        let path = PathBuf::from(&item.candidate.path);
        if volume_root_of_path(&path).is_some() {
            if let Some(parent) = path.parent() {
                s.touched_paths.push(parent.to_path_buf());
            }
        }
        for out in run_item(deps, item, &s.run_id) {
            match out.status.as_str() {
                "deleted_permanent" | "recycled" | "command_ok" => {
                    s.items_ok += 1;
                    s.freed_bytes = s.freed_bytes.saturating_add(out.freed);
                    *by_category
                        .entry(format!("{:?}", item.candidate.categoria))
                        .or_default() += out.freed;
                }
                "skipped" | "blocked" => s.items_skipped += 1,
                _ => {
                    s.items_failed += 1;
                    if s.errors.len() < MAX_LISTED {
                        s.errors.push(format!(
                            "{}: {}",
                            item.candidate.path,
                            out.detail
                                .unwrap_or_else(|| "[[errors.unknown]]".to_string())
                        ));
                    }
                }
            }
        }
    }
    s.categories = by_category
        .into_iter()
        .filter(|(_, bytes)| *bytes > 0)
        .map(|(categoria, bytes)| CategoryFreed { categoria, bytes })
        .collect();
    stopped
}

pub fn run_profile(
    profile: &CleanProfile,
    mode: RunMode,
    deps: &RunDeps,
    run_id: &str,
) -> RunSummary {
    with_scheduled_log(&profile.id, || {
        let mut s = RunSummary::new(profile, mode, run_id);
        let guard = StopGuard::new(&profile.condiciones, deps.probe, deps.attended);
        if let Err(reason) = guard.wait_until_ready() {
            return s.finish(
                RunOutcome::not_started(reason),
                Some(reason.message().to_string()),
            );
        }
        let drives = super::evaluate::allowed_drives(profile, &deps.eval.drives);
        if drives.is_empty() {
            return s.finish(
                RunOutcome::Omitida,
                Some("[[scheduled.skip.noDrive]]".to_string()),
            );
        }

        let eval = evaluate_profile(profile, mode, &deps.eval);
        s.estimated_bytes = eval.estimated_bytes();
        s.review_bytes = eval.review_bytes;
        for rule in &eval.rules {
            if let Some(reason) = &rule.skipped {
                log_skipped_rule(deps, run_id, rule, reason);
                s.skipped_rules.push(SkippedRule {
                    nombre: rule.nombre.clone(),
                    motivo: reason.clone(),
                });
            }
        }

        let before = free_by_drive(deps);
        let stopped = execute(deps, &guard, &eval, &mut s);
        // Empty by now; left behind by the staged deletions of this run.
        for root in &drives {
            let trash = Path::new(root).join(TRASH_STAGING_DIR_NAME);
            let _ = std::fs::remove_dir(trash.join(run_id));
        }
        s.real_freed_bytes = real_freed(deps, &before);

        match (stopped, s.items_failed, s.items_ok) {
            (Some(reason), _, _) => {
                let pending = s.pending_items;
                let reason_text = reason.message();
                s.finish(
                    match reason {
                        StopReason::Game => RunOutcome::Pospuesta,
                        _ => RunOutcome::Parcial,
                    },
                    Some(crate::msg!(
                        "scheduled.result.stopped",
                        reason = reason_text,
                        count = crate::i18n::count(pending)
                    )),
                )
            }
            (None, 0, _) => s.finish(RunOutcome::Exito, None),
            (None, failed, 0) => s.finish(
                RunOutcome::Error,
                Some(crate::msg!(
                    "scheduled.result.allFailed",
                    count = crate::i18n::count(failed)
                )),
            ),
            (None, failed, _) => s.finish(
                RunOutcome::Parcial,
                Some(crate::msg!(
                    "scheduled.result.someFailed",
                    count = crate::i18n::count(failed)
                )),
            ),
        }
    })
}

#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;

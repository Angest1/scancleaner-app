//! "Historial de limpiezas": run summaries plus the manual runs already in the cleanup log.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::storage::{app_data_dir, CleanupLogEntry, ORIGEN_PROGRAMADO};

use super::runner::{RunOutcome, RunSummary};

const FILE_NAME: &str = "runs.jsonl";
const MAX_RUNS: usize = 500;

pub fn runs_dir() -> PathBuf {
    app_data_dir().join("scheduled")
}

pub fn append_run(dir: &Path, run: &RunSummary) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let line = serde_json::to_string(run).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(FILE_NAME))
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

/// Newest first. Unreadable lines are ignored.
pub fn read_runs(dir: &Path) -> Vec<RunSummary> {
    let raw = fs::read_to_string(dir.join(FILE_NAME)).unwrap_or_default();
    raw.lines()
        .rev()
        .filter_map(|l| serde_json::from_str(l).ok())
        .take(MAX_RUNS)
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRun {
    pub run_id: String,
    pub date: String,
    /// `manual` or `programado`.
    pub origen: String,
    pub profile_name: Option<String>,
    pub elevated: bool,
    pub outcome: RunOutcome,
    pub reason: Option<String>,
    pub estimated_bytes: u64,
    pub freed_bytes: u64,
    pub real_freed_bytes: Option<u64>,
    pub review_bytes: u64,
    pub items: usize,
    pub errors: Vec<String>,
    pub categories: Vec<super::runner::CategoryFreed>,
    pub skipped_rules: Vec<super::runner::SkippedRule>,
}

impl From<RunSummary> for HistoryRun {
    fn from(r: RunSummary) -> Self {
        Self {
            items: r.items_ok + r.items_failed + r.items_skipped,
            run_id: r.run_id,
            date: r.started_at,
            origen: r.origen,
            profile_name: Some(r.profile_name),
            elevated: r.elevated,
            outcome: r.outcome,
            reason: r.reason,
            estimated_bytes: r.estimated_bytes,
            freed_bytes: r.freed_bytes,
            real_freed_bytes: Some(r.real_freed_bytes),
            review_bytes: r.review_bytes,
            errors: r.errors,
            categories: r.categories,
            skipped_rules: r.skipped_rules,
        }
    }
}

fn from_log(run_id: &str, entries: &[&CleanupLogEntry]) -> HistoryRun {
    let failed: Vec<&&CleanupLogEntry> = entries.iter().filter(|e| e.status == "failed").collect();
    let scheduled = entries
        .iter()
        .any(|e| e.origen.as_deref() == Some(ORIGEN_PROGRAMADO));
    let outcome = if scheduled {
        // A scheduled run that finished has its own summary.
        RunOutcome::Interrumpida
    } else if failed.is_empty() {
        RunOutcome::Exito
    } else if failed.len() == entries.len() {
        RunOutcome::Error
    } else {
        RunOutcome::Parcial
    };
    HistoryRun {
        run_id: run_id.to_string(),
        date: entries
            .iter()
            .map(|e| e.timestamp.clone())
            .min()
            .unwrap_or_default(),
        origen: if scheduled {
            ORIGEN_PROGRAMADO
        } else {
            "manual"
        }
        .to_string(),
        profile_name: entries.iter().find_map(|e| e.perfil_id.clone()),
        elevated: false,
        outcome,
        reason: None,
        estimated_bytes: entries
            .iter()
            .map(|e| e.estimated_bytes.unwrap_or(e.bytes))
            .sum(),
        freed_bytes: entries.iter().map(|e| e.bytes).sum(),
        // Every entry of a plan carries the measure of the whole plan.
        real_freed_bytes: entries.iter().filter_map(|e| e.real_freed_bytes).max(),
        review_bytes: 0,
        items: entries.len(),
        errors: failed
            .iter()
            .take(20)
            .map(|e| format!("{}: {}", e.path, e.detail.clone().unwrap_or_default()))
            .collect(),
        categories: Vec::new(),
        skipped_rules: Vec::new(),
    }
}

/// Newest first.
pub fn build_history(runs: Vec<RunSummary>, logs: &[CleanupLogEntry]) -> Vec<HistoryRun> {
    let known: std::collections::HashSet<String> = runs.iter().map(|r| r.run_id.clone()).collect();
    let mut groups: HashMap<&str, Vec<&CleanupLogEntry>> = HashMap::new();
    for e in logs.iter().filter(|e| !known.contains(&e.plan_id)) {
        groups.entry(e.plan_id.as_str()).or_default().push(e);
    }
    let mut out: Vec<HistoryRun> = runs
        .into_iter()
        .map(HistoryRun::from)
        .chain(groups.into_iter().map(|(id, list)| from_log(id, &list)))
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(timestamp(&r.date)));
    out.truncate(MAX_RUNS);
    out
}

fn timestamp(date: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(date).map_or(0, |d| d.timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduled::profile::CleanProfile;
    use crate::scheduled::rules::RunMode;

    fn entry(plan: &str, ts: &str, status: &str, perfil: Option<&str>) -> CleanupLogEntry {
        CleanupLogEntry {
            timestamp: ts.to_string(),
            plan_id: plan.to_string(),
            path: "D:\\x".to_string(),
            category: "dev:node".to_string(),
            bytes: 10,
            mode: "papelera".to_string(),
            status: status.to_string(),
            detail: Some("bloqueado".to_string()),
            rule_id: None,
            estimated_bytes: Some(20),
            real_freed_bytes: Some(7),
            command: None,
            origen: perfil.map(|_| ORIGEN_PROGRAMADO.to_string()),
            perfil_id: perfil.map(str::to_string),
        }
    }

    #[test]
    fn mixes_manual_and_scheduled_runs_and_flags_interrupted_ones() {
        let dir = tempfile::tempdir().unwrap();
        let profile = CleanProfile::default_weekly();
        let mut run = RunSummary::new(&profile, RunMode::User, "r1");
        run.started_at = "2026-03-02T10:00:00+00:00".to_string();
        append_run(dir.path(), &run).unwrap();

        let logs = vec![
            entry(
                "r1",
                "2026-03-02T10:00:01+00:00",
                "deleted_permanent",
                Some("p"),
            ),
            entry("m1", "2026-03-03T10:00:00+00:00", "recycled", None),
            entry("m1", "2026-03-03T10:00:01+00:00", "failed", None),
            entry(
                "r2",
                "2026-03-01T10:00:00+00:00",
                "deleted_permanent",
                Some("p"),
            ),
        ];
        let h = build_history(read_runs(dir.path()), &logs);
        let ids: Vec<&str> = h.iter().map(|r| r.run_id.as_str()).collect();
        assert_eq!(ids, ["m1", "r1", "r2"]);
        assert_eq!(h[0].origen, "manual");
        assert_eq!(h[0].outcome, RunOutcome::Parcial);
        assert_eq!(h[0].estimated_bytes, 40);
        assert_eq!(h[0].real_freed_bytes, Some(7));
        assert_eq!(h[0].errors.len(), 1);
        assert_eq!(h[1].profile_name.as_deref(), Some("Mantenimiento semanal"));
        assert_eq!(h[2].origen, ORIGEN_PROGRAMADO);
        assert_eq!(h[2].outcome, RunOutcome::Interrumpida);
    }
}

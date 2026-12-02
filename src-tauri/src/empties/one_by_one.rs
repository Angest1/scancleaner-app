//! Permanent mode of the Empties view. Nothing can be recovered there, so every item is asked
//! about again on the disk right before it goes, one at a time: the usual pipeline gets plans of
//! a single item, and an item that changed while the ones before it were deleted is left alone.

use std::future::Future;

use crate::cleaner::executor::{CleanupItemOutcome, CleanupPlan, CleanupResult};
use crate::duplicates::select::restrict;

use super::{disk, Finding};

/// An item left out right before its turn: path, category and reason.
pub type Refused = (String, &'static str, String);

fn add(total: &mut CleanupResult, part: CleanupResult) {
    total.freed_bytes = total.freed_bytes.saturating_add(part.freed_bytes);
    total.estimated_bytes = total.estimated_bytes.saturating_add(part.estimated_bytes);
    total.real_freed_bytes = match (total.real_freed_bytes, part.real_freed_bytes) {
        (Some(a), Some(b)) => Some(a.saturating_add(b)),
        (a, b) => a.or(b),
    };
    if part.discrepancy_explanation.is_some() {
        total.discrepancy_explanation = part.discrepancy_explanation;
    }
    if part.background_job_id.is_some() {
        total.background_job_id = part.background_job_id;
    }
    total.succeeded_count += part.succeeded_count;
    total.failed_count += part.failed_count;
    total.skipped_count += part.skipped_count;
    total.outcomes.extend(part.outcomes);
}

/// Runs `plan` one item at a time through `run`, each right after `disk::recheck` says it is
/// still what the scan found. `total` starts empty and gathers every part. If `run` fails, the
/// item and the ones after it are reported as failed and left on the disk.
pub async fn run<F, Fut>(
    plan: &CleanupPlan,
    items: Vec<Finding>,
    mut total: CleanupResult,
    mut run: F,
) -> (CleanupResult, Vec<Refused>)
where
    F: FnMut(CleanupPlan) -> Fut,
    Fut: Future<Output = Result<CleanupResult, String>>,
{
    let mut refused = Vec::new();
    let mut stopped: Option<String> = None;
    for f in items {
        let path = f.path.to_string_lossy().into_owned();
        if let Some(e) = &stopped {
            total.failed_count += 1;
            total.outcomes.push(CleanupItemOutcome {
                path,
                bytes: 0,
                status: "failed".to_string(),
                detail: Some(e.clone()),
            });
            continue;
        }
        let check = f.clone();
        let still = tauri::async_runtime::spawn_blocking(move || disk::recheck(&check))
            .await
            .unwrap_or_else(|e| Err(crate::msg!("errors.cleanup.run", e = e)));
        if let Err(reason) = still {
            refused.push((path, f.category(), reason));
            continue;
        }
        let one = restrict(plan, std::slice::from_ref(&f.path));
        if one.items.is_empty() {
            continue;
        }
        match run(one).await {
            Ok(part) => add(&mut total, part),
            Err(e) => {
                stopped = Some(e.clone());
                total.failed_count += 1;
                total.outcomes.push(CleanupItemOutcome {
                    path,
                    bytes: 0,
                    status: "failed".to_string(),
                    detail: Some(e),
                });
            }
        }
    }
    (total, refused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::executor::{CleanupMode, PlannedItem};
    use crate::empties::{Kind, State};
    use std::path::Path;
    use tempfile::TempDir;

    fn folder(path: &Path) -> Finding {
        Finding {
            id: 0,
            path: path.to_path_buf(),
            kind: Kind::Folder,
            state: State::Empty,
            target: None,
            modified_ts: 0,
        }
    }

    fn empty(mode: CleanupMode) -> CleanupResult {
        CleanupResult {
            plan_id: "p".into(),
            mode,
            freed_bytes: 0,
            estimated_bytes: 0,
            real_freed_bytes: None,
            discrepancy_explanation: None,
            background_job_id: None,
            succeeded_count: 0,
            failed_count: 0,
            skipped_count: 0,
            outcomes: Vec::new(),
        }
    }

    #[test]
    fn an_item_that_changed_while_the_one_before_was_deleted_is_left_alone() {
        let dir = TempDir::new().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let plan = CleanupPlan {
            plan_id: "p".into(),
            mode: CleanupMode::Permanent,
            items: [&a, &b]
                .iter()
                .map(|p| PlannedItem {
                    path: p.to_string_lossy().into_owned(),
                    category: "empty_folder".into(),
                    bytes: 0,
                })
                .collect(),
            blocked_items: Vec::new(),
            total_bytes: 0,
            warnings: Vec::new(),
        };
        let mut sent = Vec::new();
        let new_file = b.join("new.txt");
        let (total, refused) = tauri::async_runtime::block_on(run(
            &plan,
            vec![folder(&a), folder(&b)],
            empty(plan.mode),
            |one| {
                assert_eq!(one.items.len(), 1, "one item per call");
                let p = std::path::PathBuf::from(&one.items[0].path);
                sent.push(p.clone());
                // Deleting the first one takes a while; meanwhile something lands in the second.
                std::fs::remove_dir(&p).unwrap();
                std::fs::write(&new_file, b"x").unwrap();
                let mut r = empty(CleanupMode::Permanent);
                r.succeeded_count = 1;
                async move { Ok(r) }
            },
        ));
        assert_eq!(sent, vec![a.clone()]);
        assert_eq!(total.succeeded_count, 1);
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].0, b.to_string_lossy());
        assert!(new_file.exists());
    }

    #[test]
    fn after_a_failure_the_rest_is_reported_and_not_sent() {
        let dir = TempDir::new().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let plan = CleanupPlan {
            plan_id: "p".into(),
            mode: CleanupMode::Permanent,
            items: [&a, &b]
                .iter()
                .map(|p| PlannedItem {
                    path: p.to_string_lossy().into_owned(),
                    category: "empty_folder".into(),
                    bytes: 0,
                })
                .collect(),
            blocked_items: Vec::new(),
            total_bytes: 0,
            warnings: Vec::new(),
        };
        let mut calls = 0;
        let (total, _) = tauri::async_runtime::block_on(run(
            &plan,
            vec![folder(&a), folder(&b)],
            empty(plan.mode),
            |_| {
                calls += 1;
                async { Err("boom".to_string()) }
            },
        ));
        assert_eq!(calls, 1);
        assert_eq!(total.failed_count, 2);
        assert!(a.exists() && b.exists());
    }
}

//! The stop request is process-wide and never cleared, so this file holds a single test.

use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use scancleaner_lib::cleaner::executor::{
    build_cleanup_plan, execute_cleanup_plan_with_progress, CleanupMode, CleanupTargetInput,
    PreviewCleanupRequest,
};
use scancleaner_lib::cleaner::guardrails::SandboxGuard;
use scancleaner_lib::deletion::stop_signal;
use scancleaner_lib::dev_cleaner::executor::execute_dev_cleanup_plan_with_progress;
use scancleaner_lib::dev_cleaner::process::SystemCommandRunner;
use scancleaner_lib::dev_cleaner::schema::{
    CleanMethodKind, DevCleanupPlan, DevPlannedItem, DevRulesCatalog, SafetyLevel,
};

fn folder(root: &TempDir, name: &str) -> PathBuf {
    let dir = root.path().join(name).join("node_modules");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bundle.js"), vec![b'a'; 8192]).unwrap();
    dir
}

#[test]
fn leaving_finishes_the_current_item_and_starts_no_other() {
    let tmp = TempDir::new().unwrap();
    let logs = tmp.path().join("logs");
    let guard = SandboxGuard::new(tmp.path());
    let dirs = [folder(&tmp, "a"), folder(&tmp, "b"), folder(&tmp, "c")];
    let plan = build_cleanup_plan(PreviewCleanupRequest {
        targets: dirs
            .iter()
            .map(|d| CleanupTargetInput {
                path: d.to_string_lossy().into_owned(),
                category: "dev_artifact".to_string(),
                is_temp_dir_contents: false,
            })
            .collect(),
        mode: CleanupMode::Permanent,
    });
    assert_eq!(plan.items.len(), 3);

    // The user leaves once the first item is done.
    let (result, _) = execute_cleanup_plan_with_progress(
        &plan,
        true,
        Some(&logs),
        Some(&guard),
        None,
        false,
        Some(&|ev| {
            if ev.completed_items >= 1 {
                stop_signal::request();
            }
        }),
    )
    .unwrap();

    let deleted = dirs.iter().filter(|d| !d.exists()).count();
    assert!((1..3).contains(&deleted), "se borraron {deleted}");
    for o in &result.outcomes {
        let exists = PathBuf::from(&o.path).exists();
        assert_eq!(o.status == "failed", exists, "{}: {}", o.path, o.status);
        assert_eq!(
            o.detail.as_deref() == Some(stop_signal::STOPPED_DETAIL),
            exists
        );
    }

    // Developer cleanups look at the same request.
    let catalog = DevRulesCatalog::load_embedded().unwrap();
    let rule = catalog.rules.first().unwrap();
    let kept = folder(&tmp, "dev");
    let dev_plan = DevCleanupPlan {
        plan_id: "p".to_string(),
        items: vec![DevPlannedItem {
            id: "i".to_string(),
            rule_id: rule.id.clone(),
            nombre: rule.nombre.clone(),
            categoria: rule.categoria,
            nivel: SafetyLevel::Seguro,
            path: kept.to_string_lossy().into_owned(),
            extra_paths: Vec::new(),
            delete_dir_contents_only: false,
            estimated_bytes: 8192,
            effective_method: CleanMethodKind::BorradoPermanente,
            command: None,
            pre_commands: Vec::new(),
            blocking_processes_spec: Vec::new(),
            requires_admin: false,
            como_regenerar: String::new(),
        }],
        blocked_items: Vec::new(),
        total_estimated_bytes: 8192,
        warnings: Vec::new(),
    };
    let (dev, _) = execute_dev_cleanup_plan_with_progress(
        &dev_plan,
        &catalog,
        &SystemCommandRunner,
        Some(&logs),
        Some(&guard),
        false,
        None,
    );
    assert!(kept.exists());
    assert_eq!(dev.outcomes[0].status, "skipped");
    assert_eq!(
        dev.outcomes[0].detail.as_deref(),
        Some(stop_signal::STOPPED_DETAIL)
    );
}

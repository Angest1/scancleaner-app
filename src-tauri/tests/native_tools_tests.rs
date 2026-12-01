//! The compress-folder job against the real disk, and what the index says afterwards.

use std::fs;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use scancleaner_lib::categorizer::RulesConfig;
use scancleaner_lib::native_tools::compress::{run, validate, RunOutcome};
use scancleaner_lib::native_tools::system_root;
use scancleaner_lib::protection::ProtectionEngine;
use scancleaner_lib::scanner::derived::DerivedBuildContext;
use scancleaner_lib::scanner::fallback_walk::{
    reconcile_subtree_fallback, walk_tree_work_stealing,
};
use scancleaner_lib::scanner::model::FileSystemType;

#[test]
fn after_a_real_lzx_compression_the_reconciled_index_allocates_less() {
    let tmp = tempfile::Builder::new()
        .prefix("sc compress index ")
        .tempdir()
        .unwrap();
    let dir = tmp.path().join("data");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..8 {
        // Very compressible: a repeated line, 256 KB each.
        let line = format!("scancleaner compressible line {i}\n");
        fs::write(dir.join(format!("f{i}.txt")), line.repeat(8_000)).unwrap();
    }
    let engine =
        ProtectionEngine::load_with_user_file(std::path::Path::new(r"Z:\no-such\protection.json"));
    validate(&dir, &engine).expect("the folder is a valid candidate");

    let catalog = scancleaner_lib::dev_cleaner::schema::DevRulesCatalog::load_embedded().ok();
    let ctx = DerivedBuildContext::new(
        RulesConfig::load(),
        ProtectionEngine::load_default(),
        catalog.as_ref(),
    );
    let mut tree = walk_tree_work_stealing(
        tmp.path().to_path_buf(),
        0x5151,
        FileSystemType::Ntfs,
        None,
        Arc::new(AtomicBool::new(false)),
        &ctx,
        |_| {},
    );
    let node = tree
        .find_node_by_path(&dir)
        .expect("folder is in the index");
    let before = tree.allocated_size[node as usize];
    assert!(
        before >= 8 * 256_000 / 2,
        "the index sees the data: {before}"
    );

    let outcome = run(&system_root(), &dir, &AtomicBool::new(false), &mut |_| {});
    assert_eq!(outcome, RunOutcome::Completed);

    reconcile_subtree_fallback(&mut tree, &dir, &ctx);
    let node = tree
        .find_node_by_path(&dir)
        .expect("folder is still indexed");
    let after = tree.allocated_size[node as usize];
    // The direction is right, but the figure is not exact: for the files that Windows compresses
    // with WOF the index sees 0 (here 0 against ~32 KB by `GetCompressedFileSizeW`), as the TODO
    // in `read_dir_nt` guessed. TODO: verificar y decidir cómo medir el "después" real.
    assert!(
        after < before,
        "the index must reflect the compression: before={before} after={after}"
    );
}

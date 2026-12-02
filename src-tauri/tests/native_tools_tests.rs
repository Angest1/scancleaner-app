//! The compress-folder job against the real disk, measured with `GetCompressedFileSizeW`.

use std::fs;
use std::sync::atomic::AtomicBool;

use scancleaner_lib::native_tools::compress::{measure_real, run, validate, RunOutcome};
use scancleaner_lib::native_tools::system_root;
use scancleaner_lib::protection::ProtectionEngine;

#[test]
fn a_real_lzx_compression_lowers_the_measured_allocated_size() {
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

    let measure = || measure_real(&dir, &AtomicBool::new(false));
    let before = measure().expect("the folder can be measured");
    assert!(
        before >= 8 * 256_000,
        "uncompressed data takes its size: {before}"
    );

    let outcome = run(&system_root(), &dir, &AtomicBool::new(false), &mut |_| {});
    assert_eq!(outcome, RunOutcome::Completed);

    // The real size on the disk (what the dialog shows) drops, and it is not 0.
    let after = measure().expect("the compressed folder can be measured");
    assert!(
        after > 0 && after < before,
        "before={before} after={after}: nothing was compressed"
    );
    // TODO: verificar y decidir cómo mide el índice los archivos WOF: tras reconciliar da 0 para
    // estos archivos (el escáner usa AllocationSize del flujo principal), así que el resto de la
    // app puede mostrar menos tamaño del real. Aquí no se toca el índice.
}

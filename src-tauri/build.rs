use std::path::PathBuf;
use std::process::Command;

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_os == "windows" && target_env == "gnu" {
        if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
            let specs = PathBuf::from(&manifest_dir)
                .join(".cargo")
                .join("no-default-manifest.specs");
            println!("cargo:rerun-if-changed={}", specs.display());
            println!("cargo:rustc-link-arg=-specs={}", specs.display());
        }

        // Cargo tests (`--lib` / `--test`) do not receive tauri-build's `rustc-link-arg-bins`
        // resource object, yet `tao` imports `TaskDialogIndirect` from ComCtl32 v6.
        // Embed a Common-Controls v6 manifest specifically for test executables on GNU.
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let out = PathBuf::from(out_dir);
            let rc_path = out.join("test_manifest.rc");
            let obj_path = out.join("test_manifest.o");
            let rc_content = r#"1 24
{
" <assembly xmlns=""urn:schemas-microsoft-com:asm.v1"" manifestVersion=""1.0""> "
" <dependency> "
" <dependentAssembly> "
" <assemblyIdentity type=""win32"" name=""Microsoft.Windows.Common-Controls"" version=""6.0.0.0"" processorArchitecture=""*"" publicKeyToken=""6595b64144ccf1df"" language=""*"" /> "
" </dependentAssembly> "
" </dependency> "
" </assembly> "
}
"#;
            if std::fs::write(&rc_path, rc_content).is_ok() {
                let windres_ok = Command::new("windres")
                    .args([
                        rc_path.to_string_lossy().as_ref(),
                        "-O",
                        "coff",
                        "-o",
                        obj_path.to_string_lossy().as_ref(),
                    ])
                    .status()
                    .is_ok_and(|s| s.success());
                if windres_ok {
                    let lib_path = out.join("libtestmanifest.a");
                    let ar_ok = Command::new("ar")
                        .args([
                            "rcs",
                            lib_path.to_string_lossy().as_ref(),
                            obj_path.to_string_lossy().as_ref(),
                        ])
                        .status()
                        .is_ok_and(|s| s.success());
                    if ar_ok {
                        println!("cargo:rustc-link-search=native={}", out.display());
                    }
                    println!("cargo:rustc-link-arg-tests={}", obj_path.display());
                }
            }
        }
    }

    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");

    embed_locales();

    if std::env::var_os("CARGO_FEATURE_GUI").is_some() {
        embed_index_service();
        tauri_build::build();
    }
}

/// Copies the separately built index service into `OUT_DIR` so the app can embed it.
/// Without it (tests, `cargo check`) the payload is empty and installing reports an error.
fn embed_index_service() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let built = manifest_dir
        .join("target")
        .join("index-service")
        .join("release")
        .join("scancleaner-index-service.exe");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("index-service.bin");
    println!("cargo:rerun-if-changed={}", built.display());

    let bytes = std::fs::read(&built).unwrap_or_default();
    // A privileged binary must never depend on the WebView loader: it would be resolved
    // next to the executable.
    assert!(
        !contains(&bytes, b"WebView2Loader.dll"),
        "{} imports WebView2Loader.dll; build it with --no-default-features",
        built.display()
    );
    std::fs::write(out, bytes).expect("write index-service.bin");
}

/// Embeds every file of `locales/`; `src/i18n` keeps the ones in the registry (`index.json`).
fn embed_locales() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest_dir.join("..").join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("read locales/")
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let mut code = String::from("pub static LOCALES: &[(&str, &str)] = &[\n");
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let name = path.file_stem().unwrap().to_string_lossy();
        if name != "index" {
            code += &format!("    ({name:?}, include_str!({path:?})),\n");
        }
    }
    code += &format!(
        "];\npub static INDEX: &str = include_str!({:?});\n",
        dir.join("index.json")
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("locales.rs");
    std::fs::write(out, code).expect("write locales.rs");
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

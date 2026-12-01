//! Commands of the quick look. They only read, and the file is named by the window.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::preview::{self, Preview};

/// The newest request: an older one that finishes later is dropped, and its slow steps skipped.
static LATEST: AtomicU64 = AtomicU64::new(0);

#[tauri::command]
pub async fn cmd_preview_file(path: String, request_id: u64) -> Result<Preview, String> {
    let path = preview::validate_path(&path)?;
    LATEST.fetch_max(request_id, Ordering::SeqCst);
    let out = tauri::async_runtime::spawn_blocking(move || {
        preview::preview(&path, &|| LATEST.load(Ordering::SeqCst) != request_id)
    })
    .await
    .map_err(|e| e.to_string())??;
    if LATEST.load(Ordering::SeqCst) == request_id {
        Ok(out)
    } else {
        Err("[[errors.preview.superseded]]".into())
    }
}

#[tauri::command]
pub async fn cmd_preview_open_default(path: String) -> Result<(), String> {
    let path = preview::validate_path(&path)?;
    tauri::async_runtime::spawn_blocking(move || preview::open_default(&path))
        .await
        .map_err(|e| e.to_string())?
}

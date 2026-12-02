//! Commands of the quick look. They only read, and the file is named by the window.

use crate::preview::{self, Latest, Preview};

/// The newest request of the newest session: an older one that finishes later is dropped, and its
/// slow steps skipped.
static LATEST: Latest = Latest::new();

#[tauri::command]
pub async fn cmd_preview_file(
    path: String,
    request_id: u64,
    session: String,
) -> Result<Preview, String> {
    let path = preview::validate_path(&path)?;
    if session.is_empty() || session.len() > 64 {
        return Err("[[errors.preview.badPath]]".into());
    }
    LATEST.claim(&session, request_id);
    let sess = session.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        preview::preview(&path, &|| !LATEST.is_current(&sess, request_id))
    })
    .await
    .map_err(|e| e.to_string())??;
    if LATEST.is_current(&session, request_id) {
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

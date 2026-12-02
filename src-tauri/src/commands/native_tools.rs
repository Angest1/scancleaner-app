//! Commands of the Windows tools section: readings, shortcuts and "compress folder". Nothing here
//! deletes anything of Windows; compressing revalidates the folder in the engine before it starts.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, State};

use super::begin_cleaning;
use crate::elevation::is_elevated;
use crate::native_tools::compress::{self, RunOutcome};
use crate::native_tools::shadow::{self, ShadowStorageStatus};
use crate::native_tools::{self, windows_old_path, CompactOsStatus, NativeTool, WindowsOldStatus};
use crate::protection::ProtectionEngine;
use crate::reconcile::queue::{
    ReconcileOrigin, ReconcilePriority, ReconcileRequest, ReconciliationQueue,
};
use crate::scanner::derived::volume_root_of_path;
use crate::state::AppState;

#[derive(Default)]
pub struct NativeToolsState {
    job: Mutex<Option<Arc<AtomicBool>>>,
}

struct JobGuard<'a>(&'a NativeToolsState);

impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        *self.0.job.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeToolsReport {
    pub is_elevated: bool,
    pub shadow: ShadowStorageStatus,
    pub windows_old: WindowsOldStatus,
    pub compact_os: CompactOsStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressPreview {
    pub path: String,
    pub files: u64,
    pub logical_bytes: u64,
    /// Real allocated size on the disk; `None`: it could not be measured.
    pub allocated_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressProgress {
    pub path: String,
    pub phase: &'static str,
    pub elapsed_ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressResult {
    pub path: String,
    /// `completed`, `partial`, `cancelled` or `failed`.
    pub status: &'static str,
    pub detail: Option<String>,
    /// Real allocated sizes (`GetCompressedFileSizeW`); `None`: it could not be measured.
    pub before_bytes: Option<u64>,
    pub after_bytes: Option<u64>,
}

/// Allocated size of a folder as the index has it now. `None`: the volume or the folder is not in it.
fn index_allocated(state: &AppState, path: &Path) -> Option<u64> {
    let vol = volume_root_of_path(path)?;
    let slot = state.get_volume_slot(Some(&vol))?;
    let guard = slot.read().ok()?;
    if !guard.available
        || !guard
            .tree
            .root_path
            .to_string_lossy()
            .eq_ignore_ascii_case(&vol)
    {
        return None;
    }
    let node = guard.tree.find_node_by_path(path)?;
    guard.tree.allocated_size.get(node as usize).copied()
}

#[tauri::command]
pub async fn cmd_native_tools_report(
    state: State<'_, AppState>,
) -> Result<NativeToolsReport, String> {
    let elevated = is_elevated();
    let old = windows_old_path();
    let exists = old.is_dir();
    let allocated_bytes = if exists {
        index_allocated(&state, &old)
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || NativeToolsReport {
        is_elevated: elevated,
        shadow: shadow::read(elevated),
        windows_old: WindowsOldStatus {
            exists,
            path: exists.then(|| old.to_string_lossy().into_owned()),
            allocated_bytes,
        },
        compact_os: native_tools::query_compact_os(&native_tools::system_root()),
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_native_tool_open(tool: NativeTool) -> Result<(), String> {
    native_tools::open_tool(tool)
}

#[tauri::command]
pub async fn cmd_compress_preview(path: String) -> Result<CompressPreview, String> {
    let dir = PathBuf::from(&path);
    let found = tauri::async_runtime::spawn_blocking(move || {
        compress::validate(&dir, &ProtectionEngine::load_default())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|r| r.message())?;
    Ok(CompressPreview {
        path,
        files: found.files,
        logical_bytes: found.logical_bytes,
        allocated_bytes: found.allocated_bytes,
    })
}

#[tauri::command]
pub fn cmd_compress_cancel(tools: State<'_, NativeToolsState>) {
    if let Some(flag) = tools.job.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
}

fn enqueue_reconcile(queue: &Mutex<ReconciliationQueue>, dir: &Path) {
    let Some(volume) = volume_root_of_path(dir) else {
        return;
    };
    if let Ok(mut q) = queue.lock() {
        q.enqueue(
            ReconcileRequest {
                volume,
                paths: vec![dir.to_path_buf()],
                origin: ReconcileOrigin::OfficialCommand,
                priority: ReconcilePriority::High,
            },
            Instant::now(),
        );
    }
}

#[tauri::command]
pub async fn cmd_compress_execute(
    path: String,
    confirmed: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    tools: State<'_, NativeToolsState>,
) -> Result<CompressResult, String> {
    if !confirmed {
        return Err("[[errors.nativeTools.compress.needsConfirmation]]".into());
    }
    let _cleaning = begin_cleaning(&app)?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut job = tools.job.lock().unwrap_or_else(|e| e.into_inner());
        if job.is_some() {
            return Err("[[errors.nativeTools.compress.busy]]".into());
        }
        *job = Some(cancel.clone());
    }
    let _job = JobGuard(&tools);
    let dir = PathBuf::from(&path);
    let emit = {
        let app = app.clone();
        let path = path.clone();
        move |phase: &'static str, elapsed: Duration| {
            let _ = app.emit(
                "native-compress-progress",
                CompressProgress {
                    path: path.clone(),
                    phase,
                    elapsed_ms: elapsed.as_millis() as u64,
                },
            );
        }
    };
    // Everything runs off the async threads. The engine checks again, on the disk as it is now,
    // whatever the preview said; the "before" is that same walk.
    let (checked, outcome, after_bytes) = tauri::async_runtime::spawn_blocking(move || {
        let checked =
            compress::validate(&dir, &ProtectionEngine::load_default()).map_err(|r| r.message())?;
        emit("compressing", Duration::ZERO);
        let outcome = compress::run(
            &native_tools::system_root(),
            &checked.dir,
            &cancel,
            &mut |t| emit("compressing", t),
        );
        // Finished, cancelled or failed, part of the folder may have changed: measure what is there.
        emit("measuring", Duration::ZERO);
        let after = compress::measure_real(&checked.dir, &AtomicBool::new(false));
        Ok::<_, String>((checked, outcome, after))
    })
    .await
    .map_err(|e| e.to_string())??;
    enqueue_reconcile(&state.reconcile_queue, &checked.dir);
    let (status, detail) = match outcome {
        RunOutcome::Completed => ("completed", None),
        RunOutcome::Cancelled => ("cancelled", None),
        RunOutcome::Partial(code) => (
            "partial",
            Some(crate::msg!(
                "errors.nativeTools.compress.exitCode",
                code = code
            )),
        ),
        RunOutcome::Failed(why) => ("failed", Some(why)),
    };
    Ok(CompressResult {
        path,
        status,
        detail,
        before_bytes: checked.allocated_bytes,
        after_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compressing_enqueues_the_reconciliation_of_the_folder() {
        let queue = Mutex::new(ReconciliationQueue::new(
            Duration::from_millis(0),
            PathBuf::from(r"Z:\ignored"),
        ));
        enqueue_reconcile(&queue, Path::new(r"C:\Users\x\big"));
        let mut q = queue.lock().unwrap();
        assert_eq!(q.pending_count(), 1);
        let batch = q.flush_all_ready().pop().unwrap();
        assert_eq!(batch.volume, r"C:\");
        assert_eq!(batch.paths, vec![PathBuf::from(r"C:\Users\x\big")]);
        assert_eq!(batch.origins, vec![ReconcileOrigin::OfficialCommand]);
        assert_eq!(batch.priority, ReconcilePriority::High);
    }
}

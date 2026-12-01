//! Exports of the window: the current view, a selection, the results of a search or the
//! duplicates, as CSV or JSON, with the same columns as the command line.

use serde::Deserialize;
use tauri::State;

use super::duplicates::{export_entries as duplicate_entries, DuplicatesState};
use super::search::{export_entries as search_entries, SearchRowRef, SearchState};
use crate::dev_cleaner::folder_picker::pick_folder_native;
use crate::duplicates::select::Selection;
use crate::export::{self, Entry, Format};
use crate::scanner::model::{NodeFlags, NodeId};
use crate::state::AppState;

/// Most rows one file holds.
const MAX_ROWS: usize = 2_000_000;

#[derive(Debug, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum ExportSource {
    /// What the Explorer shows: the items inside a folder.
    View {
        drive_root: Option<String>,
        node_id: NodeId,
    },
    Search {
        search_id: u64,
        selection: Option<Vec<SearchRowRef>>,
    },
    /// The copies of the duplicates view, or only the marked ones.
    Duplicates {
        scan_id: u64,
        selection: Option<Vec<Selection>>,
    },
}

fn parse_format(text: &str) -> Result<Format, String> {
    match text {
        "csv" => Ok(Format::Csv),
        "json" => Ok(Format::Json),
        other => Err(crate::msg!("export.invalidFormat", format = other)),
    }
}

fn tree_entries(
    state: &AppState,
    drive_root: Option<&str>,
    pick: impl FnOnce(&crate::scanner::model::ScanTree) -> Vec<NodeId>,
) -> Result<Vec<Entry>, String> {
    let slot = state
        .get_volume_slot(drive_root)
        .ok_or_else(|| "[[errors.scan.none]]".to_string())?;
    let guard = slot.read().map_err(|e| e.to_string())?;
    let tree = &guard.tree;
    let hidden = NodeFlags::TOMBSTONE | NodeFlags::OPTIMISTIC_HIDDEN | NodeFlags::PENDING_TRASH;
    Ok(pick(tree)
        .into_iter()
        .filter(|id| (*id as usize) < tree.len() && !tree.flags_of(*id).intersects(hidden))
        .take(MAX_ROWS)
        .map(|id| export::entry_of(tree, id))
        .collect())
}

/// Writes the rows in a folder the user picks. `None` if they cancel or there is nothing to write.
/// The rows are fixed first, so exporting changes neither the results nor the selection.
#[tauri::command]
pub async fn cmd_export_entries(
    source: ExportSource,
    format: String,
    state: State<'_, AppState>,
    search: State<'_, SearchState>,
    duplicates: State<'_, DuplicatesState>,
) -> Result<Option<String>, String> {
    let format = parse_format(&format)?;
    let entries = match source {
        ExportSource::View {
            drive_root,
            node_id,
        } => tree_entries(&state, drive_root.as_deref(), |t| {
            t.children_iter(node_id).collect()
        })?,
        ExportSource::Search {
            search_id,
            selection,
        } => search_entries(&search, search_id, selection)?,
        ExportSource::Duplicates { scan_id, selection } => {
            duplicate_entries(&duplicates, &state, scan_id, selection)?
        }
    };
    if entries.is_empty() {
        return Err("[[export.none]]".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = pick_folder_native()? else {
            return Ok(None);
        };
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string();
        let path = export::free_name(std::path::Path::new(&dir), "export", &stamp, format)
            .ok_or_else(|| "[[errors.search.tooManyExports]]".to_string())?;
        export::write_new(&path, &entries, format)?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

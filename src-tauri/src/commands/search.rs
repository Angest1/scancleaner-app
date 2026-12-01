//! Commands of the search. A search keeps its sorted rows here and the window asks for them by
//! page, so the list can be long without sending it all. Opening a location, protecting and
//! deleting use the commands that already exist.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::Instant;
use tauri::State;

use crate::dev_cleaner::folder_picker::pick_folder_native;
use crate::protection::{ProtectionEngine, UiProtection};
use crate::scanner::derived::normalize_volume_key;
use crate::scanner::model::{NodeFlags, NodeKind, ScanTree};
use crate::search::export::{write_csv, ExportRow};
use crate::search::saved::{self, SavedSearch};
use crate::search::{node_identity, run, Cancelled, Hit, SearchQuery, MAX_ROWS};
use crate::state::{AppState, VolumeSlot};

/// Rows the window may ask for in one page.
const MAX_PAGE: usize = 2_000;

type Slot = Arc<RwLock<VolumeSlot>>;

/// The rows of the last search that finished, and the means to cancel the one that is running.
#[derive(Default)]
pub struct SearchState {
    /// Number of the newest search that started.
    latest: AtomicU64,
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    session: Mutex<Option<Arc<Session>>>,
}

struct Session {
    id: u64,
    /// `volume` of each hit points here. The search does not own the trees: when the app drops
    /// one (a rescan, the index leaving memory) the rows that pointed at it expire.
    volumes: Vec<(String, Weak<RwLock<VolumeSlot>>)>,
    rows: Vec<Hit>,
    /// `node_identity` of each row when it was found, so a number the tree reuses is not taken for
    /// the item that had it.
    identity: Vec<u64>,
}

impl Session {
    fn new(id: u64, volumes: &[(String, Slot)], rows: Vec<Hit>, identity: Vec<u64>) -> Self {
        Self {
            id,
            volumes: volumes
                .iter()
                .map(|(k, s)| (k.clone(), Arc::downgrade(s)))
                .collect(),
            rows,
            identity,
        }
    }
}

impl SearchState {
    /// A new search starts: the one that was running is told to stop.
    fn begin(&self) -> (u64, Arc<AtomicBool>) {
        let mut cancel = self.cancel.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(previous) = cancel.take() {
            previous.store(true, Ordering::Relaxed);
        }
        let id = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        let flag = Arc::new(AtomicBool::new(false));
        *cancel = Some(flag.clone());
        (id, flag)
    }

    /// Keeps the rows unless a newer search started in the meantime.
    fn finish(&self, session: Session) -> bool {
        if self.latest.load(Ordering::SeqCst) != session.id {
            return false;
        }
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(session));
        true
    }

    fn current(&self, id: u64) -> Result<Arc<Session>, String> {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .filter(|s| s.id == id)
            .ok_or_else(|| "[[errors.search.expired]]".to_string())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSummaryDto {
    pub search_id: u64,
    pub total_matches: u64,
    pub file_matches: u64,
    pub folder_matches: u64,
    pub total_bytes: u64,
    /// Rows the window can ask for.
    pub shown: usize,
    pub truncated: bool,
    /// The query had no criterion: nothing was searched.
    pub empty_query: bool,
    /// A newer search replaced this one.
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRowDto {
    pub drive_root: String,
    pub node_id: u32,
    pub name: String,
    pub full_path: String,
    pub kind: String,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
    pub last_write_ts: i64,
    pub type_cat: String,
    pub origin_cat: String,
    pub is_protected: bool,
    pub protection_reason: Option<String>,
    pub is_cloud_only: bool,
    pub is_compressed: bool,
    pub is_hidden: bool,
    pub is_system: bool,
    /// The item left the index after the search: the row is kept so the list does not shift.
    pub gone: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRowRef {
    pub drive_root: String,
    pub node_id: u32,
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The volumes to search, with the root that names each, in a fixed order.
fn volumes_to_search(
    state: &AppState,
    drive_root: Option<&str>,
) -> Result<Vec<(String, Slot)>, String> {
    let map = state.volumes.read().map_err(|e| e.to_string())?;
    let mut found: Vec<(String, Slot)> = match drive_root {
        Some(root) => {
            let key = normalize_volume_key(root);
            let slot = map
                .get(&key)
                .ok_or_else(|| "[[errors.scan.none]]".to_string())?;
            vec![(key, slot.clone())]
        }
        None => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
    };
    found.retain(|(_, s)| s.read().map(|g| g.available).unwrap_or(false));
    if found.is_empty() {
        return Err("[[errors.scan.none]]".to_string());
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

#[tauri::command]
pub async fn cmd_search_run(
    query: SearchQuery,
    state: State<'_, AppState>,
    search: State<'_, SearchState>,
) -> Result<SearchSummaryDto, String> {
    // A query that cannot run says why before anything else, and leaves the last results alone.
    let compiled = query.compile(now_secs())?;
    let (id, cancel) = search.begin();
    if query.is_empty() {
        return Ok(SearchSummaryDto {
            search_id: id,
            empty_query: true,
            ..Default::default()
        });
    }
    let volumes = volumes_to_search(&state, query.drive_root.as_deref())?;
    let started = Instant::now();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let guards: Vec<_> = volumes
            .iter()
            .map(|(_, s)| s.read().map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        let trees: Vec<&ScanTree> = guards.iter().map(|g| &g.tree).collect();
        let result = run(&trees, &query, &compiled, &cancel);
        let identity: Vec<u64> = result.as_ref().map_or_else(
            |_| Vec::new(),
            |o| {
                o.rows
                    .iter()
                    .map(|h| node_identity(trees[h.volume as usize], h.node))
                    .collect()
            },
        );
        drop(guards);
        Ok::<_, String>((volumes, result, identity))
    })
    .await
    .map_err(|e| e.to_string())??;

    let (volumes, result, identity) = outcome;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let outcome = match result {
        Ok(o) => o,
        Err(Cancelled) => {
            return Ok(SearchSummaryDto {
                search_id: id,
                cancelled: true,
                elapsed_ms,
                ..Default::default()
            })
        }
    };
    let summary = SearchSummaryDto {
        search_id: id,
        total_matches: outcome.total_matches,
        file_matches: outcome.file_matches,
        folder_matches: outcome.folder_matches,
        total_bytes: outcome.total_bytes,
        shown: outcome.rows.len(),
        truncated: outcome.truncated,
        empty_query: false,
        cancelled: false,
        elapsed_ms,
    };
    let kept = search.finish(Session::new(id, &volumes, outcome.rows, identity));
    Ok(SearchSummaryDto {
        cancelled: !kept,
        ..summary
    })
}

fn gone_row(drive_root: &str, node: u32) -> SearchRowDto {
    SearchRowDto {
        drive_root: drive_root.to_string(),
        node_id: node,
        name: String::new(),
        full_path: String::new(),
        kind: "file".to_string(),
        allocated_bytes: 0,
        logical_bytes: 0,
        last_write_ts: 0,
        type_cat: "other".to_string(),
        origin_cat: "userother".to_string(),
        is_protected: false,
        protection_reason: None,
        is_cloud_only: false,
        is_compressed: false,
        is_hidden: false,
        is_system: false,
        gone: true,
    }
}

/// The row of `node`, or a `gone` one if it left the index or its number now names another item.
/// The path comes back with the row so the protection is asked after the locks are released: it
/// is only what the flags of the tree say here.
fn row_dto(
    tree: &ScanTree,
    drive_root: &str,
    node: u32,
    identity: u64,
) -> (SearchRowDto, Option<PathBuf>) {
    let idx = node as usize;
    let gone = idx >= tree.len()
        || tree.flags_of(node).intersects(
            NodeFlags::TOMBSTONE | NodeFlags::OPTIMISTIC_HIDDEN | NodeFlags::PENDING_TRASH,
        )
        || node_identity(tree, node) != identity;
    if gone {
        return (gone_row(drive_root, node), None);
    }
    let flags = tree.flags_of(node);
    let full_path = tree.reconstruct_path(node);
    let is_protected = flags.contains(NodeFlags::PROTECTED_DESCENDANT);
    let dto = SearchRowDto {
        drive_root: drive_root.to_string(),
        node_id: node,
        name: tree.node_name(node).to_string(),
        full_path: full_path.to_string_lossy().into_owned(),
        kind: format!("{:?}", tree.kind_of(node)).to_ascii_lowercase(),
        allocated_bytes: tree.allocated_size[idx],
        logical_bytes: tree.logical_size[idx],
        last_write_ts: tree.last_write_ts_of(node),
        type_cat: format!("{:?}", tree.type_cat_of(node)).to_ascii_lowercase(),
        origin_cat: format!("{:?}", tree.origin_cat_of(node)).to_ascii_lowercase(),
        is_protected,
        protection_reason: None,
        is_cloud_only: flags.contains(NodeFlags::CLOUD_ONLY)
            || tree.kind_of(node) == NodeKind::CloudPlaceholder,
        is_compressed: flags.contains(NodeFlags::COMPRESSED),
        is_hidden: flags.contains(NodeFlags::HIDDEN),
        is_system: flags.contains(NodeFlags::SYSTEM),
        gone: false,
    };
    (dto, Some(full_path))
}

/// Builds the rows at positions `at` of the session reading each tree once. A tree the app no
/// longer holds means the search expired.
fn rows_at(
    session: &Session,
    at: impl IntoIterator<Item = usize>,
    engine: &ProtectionEngine,
) -> Result<Vec<SearchRowDto>, String> {
    let slots: Vec<Slot> = session
        .volumes
        .iter()
        .map(|(_, w)| {
            w.upgrade()
                .ok_or_else(|| "[[errors.search.expired]]".to_string())
        })
        .collect::<Result<_, _>>()?;
    let guards: Vec<_> = slots
        .iter()
        .map(|s| s.read().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let rows: Vec<(SearchRowDto, Option<PathBuf>)> = at
        .into_iter()
        .filter_map(|i| {
            let hit = session.rows.get(i)?;
            let v = hit.volume as usize;
            Some(row_dto(
                &guards[v].tree,
                &session.volumes[v].0,
                hit.node,
                session.identity[i],
            ))
        })
        .collect();
    // The locks are released before the protection is asked, once per page and not per row.
    drop(guards);
    drop(slots);
    // What the user protects or frees after the scan is not in the flags of the tree: the engine
    // is asked for the item itself. A folder that holds protected items stays protected for
    // deleting, as in the Explorer.
    let protection: UiProtection = engine.compile_ui();
    Ok(rows
        .into_iter()
        .map(|(mut dto, path)| {
            if let Some(path) = path {
                let verdict = protection.check(&path);
                if verdict.protected {
                    dto.is_protected = true;
                    dto.protection_reason = verdict.reason;
                }
            }
            dto
        })
        .collect())
}

#[tauri::command]
pub async fn cmd_search_page(
    search_id: u64,
    offset: usize,
    limit: usize,
    search: State<'_, SearchState>,
) -> Result<Vec<SearchRowDto>, String> {
    let session = search.current(search_id)?;
    let end = offset
        .saturating_add(limit.clamp(1, MAX_PAGE))
        .min(session.rows.len());
    let start = offset.min(end);
    tauri::async_runtime::spawn_blocking(move || {
        rows_at(&session, start..end, &ProtectionEngine::load_default())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The positions of the rows of the search whose path is one of `paths`.
fn positions_of_paths(session: &Session, paths: &[String]) -> Result<Vec<usize>, String> {
    let wanted: HashSet<&str> = paths.iter().take(MAX_ROWS).map(String::as_str).collect();
    let slots: Vec<Slot> = session
        .volumes
        .iter()
        .map(|(_, w)| {
            w.upgrade()
                .ok_or_else(|| "[[errors.search.expired]]".to_string())
        })
        .collect::<Result<_, _>>()?;
    let guards: Vec<_> = slots
        .iter()
        .map(|s| s.read().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    Ok(session
        .rows
        .iter()
        .enumerate()
        .filter(|(_, h)| {
            let path = guards[h.volume as usize].tree.reconstruct_path(h.node);
            wanted.contains(path.to_string_lossy().as_ref())
        })
        .map(|(i, _)| i)
        .collect())
}

/// Revalidates a selection after a refresh without reading the list again: of the rows of the
/// search, only those whose path is in `paths`, as they are now. A path that is no longer a row
/// (or whose row is gone) is left out.
#[tauri::command]
pub async fn cmd_search_revalidate(
    search_id: u64,
    paths: Vec<String>,
    search: State<'_, SearchState>,
) -> Result<Vec<SearchRowDto>, String> {
    let session = search.current(search_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let at = positions_of_paths(&session, &paths)?;
        let rows = rows_at(&session, at, &ProtectionEngine::load_default())?;
        Ok(rows.into_iter().filter(|r| !r.gone).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The rows to export, as they are now: all of the search or only `selection`. A reference that
/// is not a row of this search is ignored, so the file never holds anything the user did not see.
fn export_rows(
    session: &Session,
    selection: Option<Vec<SearchRowRef>>,
    engine: &ProtectionEngine,
) -> Result<Vec<ExportRow>, String> {
    let at: Vec<usize> = match selection {
        None => (0..session.rows.len()).collect(),
        Some(refs) => {
            let position: HashMap<(u16, u32), usize> = session
                .rows
                .iter()
                .enumerate()
                .map(|(i, h)| ((h.volume, h.node), i))
                .collect();
            let mut seen = HashSet::new();
            refs.iter()
                .take(MAX_ROWS)
                .filter_map(|r| {
                    let root = normalize_volume_key(&r.drive_root);
                    let volume = session.volumes.iter().position(|(k, _)| *k == root)?;
                    position.get(&(volume as u16, r.node_id)).copied()
                })
                .filter(|i| seen.insert(*i))
                .collect()
        }
    };
    Ok(rows_at(session, at, engine)?
        .into_iter()
        .filter(|r| !r.gone)
        .map(|r| ExportRow {
            kind: if r.kind == "dir" || r.kind == "junction" {
                "folder"
            } else {
                "file"
            },
            path: r.full_path,
            name: r.name,
            allocated_bytes: r.allocated_bytes,
            logical_bytes: r.logical_bytes,
            modified_ts: r.last_write_ts,
            protected: r.is_protected,
        })
        .collect())
}

/// The rows of the search (or only `selection`) with the columns of every export, as they are now.
pub(crate) fn export_entries(
    search: &SearchState,
    search_id: u64,
    selection: Option<Vec<SearchRowRef>>,
) -> Result<Vec<crate::export::Entry>, String> {
    let session = search.current(search_id)?;
    let at: Vec<usize> = match selection {
        None => (0..session.rows.len()).collect(),
        Some(refs) => {
            let position: HashMap<(u16, u32), usize> = session
                .rows
                .iter()
                .enumerate()
                .map(|(i, h)| ((h.volume, h.node), i))
                .collect();
            let mut seen = HashSet::new();
            refs.iter()
                .take(MAX_ROWS)
                .filter_map(|r| {
                    let root = normalize_volume_key(&r.drive_root);
                    let volume = session.volumes.iter().position(|(k, _)| *k == root)?;
                    position.get(&(volume as u16, r.node_id)).copied()
                })
                .filter(|i| seen.insert(*i))
                .collect()
        }
    };
    Ok(rows_at(&session, at, &ProtectionEngine::load_default())?
        .into_iter()
        .filter(|r| !r.gone)
        .map(|r| {
            crate::export::Entry::new(
                r.full_path,
                r.name,
                r.logical_bytes,
                Some(r.allocated_bytes),
                r.last_write_ts,
                &r.type_cat,
                r.kind == "dir" || r.kind == "junction",
            )
        })
        .collect())
}

/// Fixes the rows first and only then asks where to write, so what the user sees when they press
/// export is what the file holds, however long the dialog stays open.
fn export_with(
    session: &Session,
    selection: Option<Vec<SearchRowRef>>,
    engine: &ProtectionEngine,
    pick_folder: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    let export = export_rows(session, selection, engine)?;
    let Some(dir) = pick_folder()? else {
        return Ok(None);
    };
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string();
    write_csv(std::path::Path::new(&dir), &export, &stamp)
        .map(|p| Some(p.to_string_lossy().into_owned()))
}

/// Writes the rows of the search (or only `selection`) as a CSV in a folder the user picks.
/// `None` if they cancel.
#[tauri::command]
pub async fn cmd_search_export(
    search_id: u64,
    selection: Option<Vec<SearchRowRef>>,
    search: State<'_, SearchState>,
) -> Result<Option<String>, String> {
    let session = search.current(search_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        export_with(
            &session,
            selection,
            &ProtectionEngine::load_default(),
            pick_folder_native,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Changes the saved searches and the file together: if the file cannot be written, nothing changes.
fn change_saved(
    state: &AppState,
    change: impl FnOnce(&mut Vec<SavedSearch>) -> Result<(), String>,
) -> Result<Vec<SavedSearch>, String> {
    let mut guard = state.settings.write().map_err(|e| e.to_string())?;
    let mut next = guard.clone();
    change(&mut next.saved_searches)?;
    next.save()?;
    *guard = next;
    Ok(guard.saved_searches.clone())
}

#[tauri::command]
pub fn cmd_search_saved_list(state: State<'_, AppState>) -> Vec<SavedSearch> {
    state
        .settings
        .read()
        .map(|g| g.saved_searches.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn cmd_search_saved_save(
    name: String,
    query: SearchQuery,
    state: State<'_, AppState>,
) -> Result<Vec<SavedSearch>, String> {
    change_saved(&state, |list| saved::upsert(list, &name, query, now_secs()))
}

#[tauri::command]
pub fn cmd_search_saved_delete(
    id: String,
    state: State<'_, AppState>,
) -> Result<Vec<SavedSearch>, String> {
    change_saved(&state, |list| {
        saved::remove(list, &id);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: u64) -> Session {
        Session::new(id, &[], Vec::new(), Vec::new())
    }

    #[test]
    fn a_new_search_cancels_the_one_before() {
        let state = SearchState::default();
        let (first, first_flag) = state.begin();
        assert!(!first_flag.load(Ordering::Relaxed));
        let (second, second_flag) = state.begin();
        assert!(second > first);
        assert!(
            first_flag.load(Ordering::Relaxed),
            "the old one is told to stop"
        );
        assert!(!second_flag.load(Ordering::Relaxed));
    }

    #[test]
    fn typing_fast_only_the_last_search_keeps_its_rows() {
        let state = SearchState::default();
        let (a, _) = state.begin();
        let (b, _) = state.begin();
        let (c, _) = state.begin();
        // The old ones finish late: they are discarded and cannot replace the newest.
        assert!(!state.finish(session(a)));
        assert!(!state.finish(session(b)));
        assert!(state.current(a).is_err());
        assert!(state.finish(session(c)));
        assert!(state.current(c).is_ok());
        assert!(state.current(a).is_err() && state.current(b).is_err());
        // A late one does not take the place of the one that is shown either.
        assert!(!state.finish(session(a)));
        assert!(state.current(c).is_ok());
    }

    /// What the window does when the user types `f`, `fi`, `fil` without pausing: each keystroke
    /// starts a search and the engine of the one before has to stop, not just be ignored.
    #[test]
    fn typing_fast_stops_the_engine_of_every_search_but_the_last() {
        use crate::scanner::model::{FileSystemType, NodeFlags, NodeKind, ScanTree};
        use crate::search::query::{NameFilter, NameMode};
        use std::sync::mpsc;

        // Enough files that a search is still working when the next key arrives.
        let mut tree = ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs);
        let dir = tree.add_child(0, "d", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
        for i in 0..300_000 {
            let name = format!("file{i}.txt");
            tree.add_child(dir, &name, NodeKind::File, 1, 1, 1, NodeFlags::empty());
        }
        tree.aggregate_bottom_up();
        let tree = &tree;
        let state = SearchState::default();

        let outcomes = std::thread::scope(|scope| {
            let mut running = Vec::new();
            for text in ["f", "fi", "fil"] {
                let (id, cancel) = state.begin();
                let (started_tx, started_rx) = mpsc::channel();
                running.push(scope.spawn(move || {
                    let query = SearchQuery {
                        name: NameFilter {
                            text: text.to_string(),
                            mode: NameMode::Contains,
                        },
                        ..Default::default()
                    };
                    let compiled = query.compile(0).unwrap();
                    started_tx.send(()).unwrap();
                    (id, run(&[tree], &query, &compiled, &cancel))
                }));
                // The next key arrives once this search has begun.
                started_rx.recv().unwrap();
            }
            running
                .into_iter()
                .map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });

        let (_, last) = outcomes.last().unwrap();
        assert_eq!(last.as_ref().unwrap().total_matches, 300_000);
        for (id, result) in &outcomes[..2] {
            assert!(
                matches!(result, Err(Cancelled)),
                "the engine of search {id} was told to stop and did"
            );
            assert!(!state.finish(session(*id)), "and it keeps no rows");
        }
        assert!(state.finish(session(outcomes[2].0)));
    }

    #[test]
    fn a_page_of_an_old_search_is_refused_with_a_translatable_message() {
        let state = SearchState::default();
        let (a, _) = state.begin();
        assert!(state.finish(session(a)));
        let (b, _) = state.begin();
        assert!(state.finish(session(b)));
        assert_eq!(state.current(a).err().unwrap(), "[[errors.search.expired]]");
    }

    use crate::protection::{ProtectedEntry, ProtectionOrigin, ProtectionType};
    use crate::scanner::model::FileSystemType;
    use crate::search::query::{NameFilter, NameMode};

    /// A volume `C:\d` holding the given files, and the number of `d`.
    fn volume_with(files: &[&str]) -> (Slot, u32) {
        let mut tree = ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs);
        let dir = tree.add_child(0, "d", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
        for name in files {
            tree.add_child(dir, name, NodeKind::File, 5, 5, 1, NodeFlags::empty());
        }
        tree.aggregate_bottom_up();
        let slot = VolumeSlot {
            tree,
            available: true,
            stale: false,
            real_used_at_scan_bytes: None,
        };
        (Arc::new(RwLock::new(slot)), dir)
    }

    fn contains(text: &str) -> SearchQuery {
        SearchQuery {
            name: NameFilter {
                text: text.to_string(),
                mode: NameMode::Contains,
            },
            ..Default::default()
        }
    }

    /// The session the window would hold after searching `text` in `slot`.
    fn searched(slot: &Slot, text: &str) -> Session {
        let query = contains(text);
        let compiled = query.compile(0).unwrap();
        let guard = slot.read().unwrap();
        let outcome = run(&[&guard.tree], &query, &compiled, &AtomicBool::new(false)).unwrap();
        let identity = outcome
            .rows
            .iter()
            .map(|h| node_identity(&guard.tree, h.node))
            .collect();
        Session::new(
            1,
            &[("C:\\".to_string(), slot.clone())],
            outcome.rows,
            identity,
        )
    }

    fn engine() -> ProtectionEngine {
        ProtectionEngine::load_with_user_file(std::path::Path::new(r"Z:\no-such\protection.json"))
    }

    fn protect(engine: &mut ProtectionEngine, pattern: &str) {
        engine.user_entries.push(ProtectedEntry {
            id: "user-test".to_string(),
            patron: pattern.to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Usuario,
            motivo: "test".to_string(),
            todas_las_unidades: false,
        });
    }

    #[test]
    fn a_number_the_tree_reuses_is_not_the_item_that_had_it() {
        let (slot, dir) = volume_with(&["a.tmp", "b.tmp"]);
        let session = searched(&slot, ".tmp");
        let rows = rows_at(&session, 0..2, &engine()).unwrap();
        assert!(rows.iter().all(|r| !r.gone), "both are there when found");
        let victim = rows[0].node_id;

        {
            let mut guard = slot.write().unwrap();
            guard.tree.remove_subtree(victim);
            // The tree gives the number it freed to the next file, which is not a match.
            let reborn = guard.tree.add_child(
                dir,
                "thesis.docx",
                NodeKind::File,
                9,
                9,
                1,
                NodeFlags::empty(),
            );
            assert_eq!(reborn, victim, "the number is reused");
        }

        let rows = rows_at(&session, 0..2, &engine()).unwrap();
        assert!(rows[0].gone, "the row does not turn into thesis.docx");
        assert!(rows[0].full_path.is_empty());
        assert!(!rows[1].gone, "the other one is untouched");
    }

    #[test]
    fn a_recycled_parent_does_not_make_another_file_the_row() {
        let (slot, _) = volume_with(&[]);
        let (cache, data) = {
            let mut guard = slot.write().unwrap();
            let cache =
                guard
                    .tree
                    .add_child(0, "cache", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
            let data = guard.tree.add_child(
                cache,
                "data.json",
                NodeKind::File,
                5,
                5,
                1,
                NodeFlags::empty(),
            );
            (cache, data)
        };
        let session = searched(&slot, "data.json");
        assert!(!rows_at(&session, 0..1, &engine()).unwrap()[0].gone);

        let mut guard = slot.write().unwrap();
        guard.tree.remove_subtree(data);
        guard.tree.remove_subtree(cache);
        let thesis = guard
            .tree
            .add_child(0, "Thesis", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
        let reborn = guard.tree.add_child(
            thesis,
            "data.json",
            NodeKind::File,
            5,
            5,
            1,
            NodeFlags::empty(),
        );
        assert_eq!((thesis, reborn), (cache, data), "both numbers are reused");
        drop(guard);

        let rows = rows_at(&session, 0..1, &engine()).unwrap();
        assert!(rows[0].gone, "same name, same numbers, other folder");
    }

    #[test]
    fn ten_thousand_rows_resolve_in_reasonable_time() {
        let names: Vec<String> = (0..10_000).map(|i| format!("f{i}.tmp")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let (slot, _) = volume_with(&refs);
        let session = searched(&slot, ".tmp");
        let mut engine = engine();
        protect(&mut engine, r"C:\d\f1.tmp");
        let started = Instant::now();
        let rows = rows_at(&session, 0..10_000, &engine).unwrap();
        let took = started.elapsed();
        assert_eq!(rows.len(), 10_000);
        assert!(rows.iter().any(|r| r.is_protected) && rows.iter().any(|r| !r.is_protected));
        // Resolving each pattern for each row took seconds (about 4 ms a row).
        assert!(took.as_secs() < 5, "{took:?}");
    }

    #[test]
    fn revalidating_returns_only_the_rows_asked_for_by_path() {
        let (slot, _) = volume_with(&["a.tmp", "b.tmp", "c.tmp"]);
        let session = searched(&slot, ".tmp");
        let paths = vec![r"C:\d\b.tmp".to_string(), r"C:\d\nope.tmp".to_string()];
        let at = positions_of_paths(&session, &paths).unwrap();
        let rows = rows_at(&session, at, &engine()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "b.tmp");
    }

    #[test]
    fn a_volume_the_app_dropped_expires_the_search() {
        let (slot, _) = volume_with(&["a.tmp"]);
        let session = searched(&slot, ".tmp");
        assert_eq!(rows_at(&session, 0..1, &engine()).unwrap().len(), 1);
        // The index leaves memory: the search must not keep it alive.
        assert_eq!(Arc::strong_count(&slot), 1);
        drop(slot);
        assert_eq!(
            rows_at(&session, 0..1, &engine()).err().unwrap(),
            "[[errors.search.expired]]"
        );
    }

    #[test]
    fn protecting_or_freeing_a_path_shows_in_the_next_page() {
        let (slot, _) = volume_with(&["a.tmp"]);
        let session = searched(&slot, ".tmp");
        let mut engine = engine();
        assert!(!rows_at(&session, 0..1, &engine).unwrap()[0].is_protected);

        protect(&mut engine, r"C:\d");
        let row = rows_at(&session, 0..1, &engine).unwrap().remove(0);
        assert!(row.is_protected, "a protection added after the scan counts");
        assert!(row.protection_reason.is_some());

        engine.user_entries.clear();
        assert!(!rows_at(&session, 0..1, &engine).unwrap()[0].is_protected);
    }

    #[test]
    fn the_export_holds_the_rows_as_they_were_when_it_was_asked_for() {
        let (slot, _) = volume_with(&["a.tmp", "b.tmp"]);
        let session = searched(&slot, ".tmp");
        let dir = std::env::temp_dir().join(format!("sc-export-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let victim = rows_at(&session, 0..1, &engine()).unwrap()[0].node_id;

        let written = export_with(&session, None, &engine(), || {
            // While the dialog is open the file disappears and its number is reused.
            let mut guard = slot.write().unwrap();
            guard.tree.remove_subtree(victim);
            guard.tree.add_child(
                1,
                "thesis.docx",
                NodeKind::File,
                9,
                9,
                1,
                NodeFlags::empty(),
            );
            Ok(Some(dir.to_string_lossy().into_owned()))
        })
        .unwrap()
        .unwrap();

        let csv = std::fs::read_to_string(&written).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(csv.contains("a.tmp") && csv.contains("b.tmp"), "{csv}");
        assert!(!csv.contains("thesis.docx"), "{csv}");
    }

    #[test]
    fn a_selection_outside_the_search_is_not_exported() {
        let (slot, dir) = volume_with(&["a.tmp"]);
        let session = searched(&slot, ".tmp");
        let other = slot.write().unwrap().tree.add_child(
            dir,
            "secret.txt",
            NodeKind::File,
            1,
            1,
            1,
            NodeFlags::empty(),
        );
        let refs = vec![SearchRowRef {
            drive_root: "C:\\".to_string(),
            node_id: other,
        }];
        assert!(export_rows(&session, Some(refs), &engine())
            .unwrap()
            .is_empty());
    }
}

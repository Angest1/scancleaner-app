//! The points of the app that take a snapshot. Taking one never fails, delays or changes what the
//! caller does: an error is logged and the caller goes on.

use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

use super::capture::capture;
use super::store::{history_dir, record, SystemClock};
use super::{HistorySettings, Kind, Snapshot};
use crate::diagnostics;
use crate::index::default_index_dir;
use crate::reconcile::triggers::{DiskSpaceProvider, WinDiskSpaceProvider};
use crate::scanner::model::ScanTree;
use crate::settings::AppSettings;
use crate::state::{AppState, VolumeSlot};

/// How long a cleanup waits for its pre-cleanup snapshot.
const PRE_CLEAN_WAIT: Duration = Duration::from_secs(2);
const FIRST_CHECK: Duration = Duration::from_secs(45);
const CHECK_EVERY: Duration = Duration::from_secs(10 * 60);

fn guarded(what: &str, f: impl FnOnce() -> Result<bool, String>) {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => diagnostics::log_warn(&format!("History ({what}): {e}")),
        Err(_) => diagnostics::log_warn(&format!("History ({what}): internal error")),
    }
}

/// One snapshot of a volume. `make` builds it from the tree, which it holds only while it does.
fn take(
    root: &str,
    serial: u32,
    kind: Kind,
    cfg: &HistorySettings,
    make: impl FnOnce(i64, Option<(u64, u64)>) -> Option<Snapshot>,
) {
    let disk = WinDiskSpaceProvider.query_space(root);
    let dir = history_dir(&default_index_dir());
    guarded(root, || {
        record(&dir, (root, serial), kind, cfg, &SystemClock, |now| {
            make(now, disk)
        })
    });
}

/// Snapshots of trees the caller owns (the headless scheduled run).
pub fn snapshot_trees(trees: &[ScanTree], kind: Kind) {
    let cfg = AppSettings::load().history;
    for tree in trees {
        let root = tree.root_path.to_string_lossy().into_owned();
        take(&root, tree.volume_serial, kind, &cfg, |now, disk| {
            Some(capture(tree, &cfg, disk, kind, now))
        });
    }
}

/// Snapshots of the volumes of the open index.
pub fn snapshot_slots(slots: &[Arc<RwLock<VolumeSlot>>], kind: Kind) {
    let cfg = AppSettings::load().history;
    for slot in slots {
        let Some((root, serial)) = slot.read().ok().map(|g| {
            (
                g.tree.root_path.to_string_lossy().into_owned(),
                g.tree.volume_serial,
            )
        }) else {
            continue;
        };
        take(&root, serial, kind, &cfg, |now, disk| {
            let g = slot.read().ok()?;
            Some(capture(&g.tree, &cfg, disk, kind, now))
        });
    }
}

/// Before a cleanup: waits a moment for the snapshot, then the cleanup goes on either way.
pub fn before_clean_slots(slots: &[Arc<RwLock<VolumeSlot>>]) {
    let slots = slots.to_vec();
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("history-pre-clean".to_string())
        .spawn(move || {
            snapshot_slots(&slots, Kind::PreClean);
            let _ = tx.send(());
        });
    if spawned.is_ok() {
        let _ = rx.recv_timeout(PRE_CLEAN_WAIT);
    }
}

pub fn before_clean(app: &AppHandle) {
    before_clean_slots(&app.state::<AppState>().all_available_volume_slots());
}

/// Takes the daily snapshot of every loaded volume once a day: whichever of opening the app, the
/// tray or a scheduled cleanup loads the index first, this sees it.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("history-daily".to_string())
        .spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            loop {
                let slots = app.state::<AppState>().all_available_volume_slots();
                snapshot_slots(&slots, Kind::Daily);
                std::thread::sleep(CHECK_EVERY);
            }
        });
}

/// The headless scheduled run: it is the first thing of the day that saw the index, so it takes
/// the daily snapshot too, and then the pre-cleanup one.
pub fn before_headless_clean(trees: &[ScanTree]) {
    snapshot_trees(trees, Kind::Daily);
    snapshot_trees(trees, Kind::PreClean);
}

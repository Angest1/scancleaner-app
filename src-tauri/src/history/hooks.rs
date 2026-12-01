//! The points of the app that take a snapshot. Taking one never fails, delays or changes what the
//! caller does: an error is logged and the caller goes on.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

use super::capture::capture;
use super::store::{history_dir, record, SystemClock};
use super::{HistorySettings, Kind, Snapshot};
use crate::background::Background;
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
    dir: &Path,
    root: &str,
    serial: u32,
    kind: Kind,
    cfg: &HistorySettings,
    make: impl FnOnce(i64, Option<(u64, u64)>) -> Option<Snapshot>,
) {
    let disk = WinDiskSpaceProvider.query_space(root);
    guarded(root, || {
        record(dir, (root, serial), kind, cfg, &SystemClock, |now| {
            make(now, disk)
        })
    });
}

fn default_dir() -> PathBuf {
    history_dir(&default_index_dir())
}

/// Snapshots of trees the caller owns (the headless scheduled run).
fn snapshot_trees_in<'a>(dir: &Path, trees: impl Iterator<Item = &'a ScanTree>, kind: Kind) {
    let cfg = AppSettings::load().history;
    for tree in trees {
        let root = tree.root_path.to_string_lossy().into_owned();
        take(dir, &root, tree.volume_serial, kind, &cfg, |now, disk| {
            Some(capture(tree, &cfg, disk, kind, now))
        });
    }
}

/// Snapshots of the volumes of the open index. A daily one is never taken of an index that is
/// stale or being loaded, rescanned or synced (`index_busy`): the day would keep an old picture.
/// `cancelled` drops a snapshot built after the caller stopped waiting for it.
fn snapshot_slots_in(
    dir: &Path,
    slots: &[Arc<RwLock<VolumeSlot>>],
    kind: Kind,
    index_busy: bool,
    cancelled: &AtomicBool,
) {
    if kind == Kind::Daily && index_busy {
        return;
    }
    let cfg = AppSettings::load().history;
    for slot in slots {
        let Some((root, serial, stale)) = slot.read().ok().map(|g| {
            (
                g.tree.root_path.to_string_lossy().into_owned(),
                g.tree.volume_serial,
                g.stale,
            )
        }) else {
            continue;
        };
        if kind == Kind::Daily && stale {
            continue;
        }
        take(dir, &root, serial, kind, &cfg, |now, disk| {
            if cancelled.load(Ordering::SeqCst) {
                return None;
            }
            let g = slot.read().ok()?;
            let snapshot = capture(&g.tree, &cfg, disk, kind, now);
            (!cancelled.load(Ordering::SeqCst)).then_some(snapshot)
        });
    }
}

/// Before a cleanup: waits `wait` for the snapshot, then the cleanup goes on either way. A snapshot
/// that was not ready by then is dropped: the cleanup has already started changing the index.
fn before_clean_in(
    dir: PathBuf,
    slots: &[Arc<RwLock<VolumeSlot>>],
    wait: Duration,
) -> Option<std::thread::JoinHandle<()>> {
    let slots = slots.to_vec();
    let cancelled = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let flag = cancelled.clone();
    let spawned = std::thread::Builder::new()
        .name("history-pre-clean".to_string())
        .spawn(move || {
            snapshot_slots_in(&dir, &slots, Kind::PreClean, false, &flag);
            let _ = tx.send(());
        })
        .ok()?;
    if rx.recv_timeout(wait).is_err() {
        cancelled.store(true, Ordering::SeqCst);
    }
    Some(spawned)
}

pub fn before_clean_slots(slots: &[Arc<RwLock<VolumeSlot>>]) {
    before_clean_in(default_dir(), slots, PRE_CLEAN_WAIT);
}

pub fn before_clean(app: &AppHandle) {
    before_clean_slots(&app.state::<AppState>().all_available_volume_slots());
}

/// A scan holds a copy of the flag the state keeps to cancel it.
fn scan_running(cancel: &Option<Arc<AtomicBool>>) -> bool {
    cancel.as_ref().is_some_and(|f| Arc::strong_count(f) > 1)
}

fn index_busy(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    app.state::<Background>().index.is_loading()
        || state.sync_status.lock().map_or(true, |s| s.syncing)
        || state.cancel_flag.lock().map_or(true, |c| scan_running(&c))
}

/// Takes the daily snapshot of every loaded volume once a day: whichever of opening the app, the
/// tray or a scheduled cleanup loads the index first, this sees it. It tries again every
/// `CHECK_EVERY` while the index is not ready.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("history-daily".to_string())
        .spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            loop {
                let slots = app.state::<AppState>().all_available_volume_slots();
                let busy = index_busy(&app);
                snapshot_slots_in(
                    &default_dir(),
                    &slots,
                    Kind::Daily,
                    busy,
                    &AtomicBool::new(false),
                );
                std::thread::sleep(CHECK_EVERY);
            }
        });
}

/// The headless scheduled run: the pre-cleanup snapshot of every tree, and the daily one only of
/// the trees that were brought up to date (`up_to_date`, in the order of `trees`).
pub fn before_headless_clean(trees: &[ScanTree], up_to_date: &[bool]) {
    headless_in(&default_dir(), trees, up_to_date);
}

fn headless_in(dir: &Path, trees: &[ScanTree], up_to_date: &[bool]) {
    let current = trees.iter().zip(up_to_date).filter(|(_, ok)| **ok);
    snapshot_trees_in(dir, current.map(|(t, _)| t), Kind::Daily);
    snapshot_trees_in(dir, trees.iter(), Kind::PreClean);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::store::load_drive;
    use crate::scanner::model::{FileSystemType, NodeFlags, NodeKind};

    fn tree() -> ScanTree {
        let mut t = ScanTree::new(PathBuf::from("C:\\"), 1, FileSystemType::Ntfs);
        t.add_child(0, "big", NodeKind::Dir, 0, 0, 0, NodeFlags::empty());
        t
    }

    fn slot(stale: bool) -> Arc<RwLock<VolumeSlot>> {
        Arc::new(RwLock::new(VolumeSlot {
            tree: tree(),
            available: true,
            stale,
            real_used_at_scan_bytes: None,
        }))
    }

    fn stored(dir: &Path) -> Vec<Kind> {
        load_drive(dir, "C:\\").iter().map(|s| s.kind).collect()
    }

    fn not_cancelled() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn a_stale_index_gets_no_daily_snapshot_but_a_current_one_does() {
        let dir = tempfile::tempdir().unwrap();
        snapshot_slots_in(
            dir.path(),
            &[slot(true)],
            Kind::Daily,
            false,
            &not_cancelled(),
        );
        assert!(stored(dir.path()).is_empty());
        snapshot_slots_in(
            dir.path(),
            &[slot(false)],
            Kind::Daily,
            false,
            &not_cancelled(),
        );
        assert_eq!(stored(dir.path()), [Kind::Daily]);
    }

    #[test]
    fn no_daily_snapshot_while_the_index_is_busy_and_the_next_try_takes_it() {
        let dir = tempfile::tempdir().unwrap();
        let slots = [slot(false)];
        snapshot_slots_in(dir.path(), &slots, Kind::Daily, true, &not_cancelled());
        assert!(stored(dir.path()).is_empty());
        snapshot_slots_in(dir.path(), &slots, Kind::Daily, false, &not_cancelled());
        assert_eq!(stored(dir.path()), [Kind::Daily]);
    }

    #[test]
    fn a_stale_index_still_gets_the_pre_cleanup_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        snapshot_slots_in(
            dir.path(),
            &[slot(true)],
            Kind::PreClean,
            true,
            &not_cancelled(),
        );
        assert_eq!(stored(dir.path()), [Kind::PreClean]);
    }

    #[test]
    fn headless_takes_the_daily_snapshot_only_of_trees_that_are_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        headless_in(dir.path(), &[tree()], &[false]);
        assert_eq!(stored(dir.path()), [Kind::PreClean]);
        let dir = tempfile::tempdir().unwrap();
        headless_in(dir.path(), &[tree()], &[true]);
        assert_eq!(stored(dir.path()), [Kind::Daily, Kind::PreClean]);
    }

    #[test]
    fn a_pre_cleanup_snapshot_that_was_not_ready_in_time_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let slots = [slot(false)];
        // The index is busy being written: the capture has to wait for it.
        let writing = slots[0].write().unwrap();
        let worker =
            before_clean_in(dir.path().to_path_buf(), &slots, Duration::from_millis(50)).unwrap();
        drop(writing);
        worker.join().unwrap();
        assert!(stored(dir.path()).is_empty());
        // With time enough it is kept.
        before_clean_in(dir.path().to_path_buf(), &slots, Duration::from_secs(5))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(stored(dir.path()), [Kind::PreClean]);
    }

    #[test]
    fn a_running_scan_is_told_from_an_idle_one() {
        let flag = Arc::new(AtomicBool::new(false));
        let kept = Some(flag.clone());
        drop(flag);
        assert!(!scan_running(&kept));
        let scan_copy = kept.clone().unwrap();
        assert!(scan_running(&kept));
        drop(scan_copy);
        assert!(!scan_running(&None));
    }
}

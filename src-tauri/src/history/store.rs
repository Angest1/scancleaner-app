//! Where the snapshots go, when one may be taken and which ones are kept.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::codec;
use super::{day_of, HistorySettings, Kind, Snapshot};

/// More than this many pre-cleanup snapshots in a day are not taken.
const MAX_PRE_CLEAN_PER_DAY: usize = 50;

/// Local wall-clock time as seconds (see `Snapshot::taken_at`). Injected so tests are deterministic.
pub trait Clock {
    fn now(&self) -> i64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        chrono::Local::now().naive_local().and_utc().timestamp()
    }
}

/// `history` folder next to the index files.
pub fn history_dir(index_dir: &Path) -> PathBuf {
    index_dir.join("history")
}

fn tag_of(drive_root: &str) -> String {
    let tag: String = drive_root
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if tag.is_empty() {
        "VOL".to_string()
    } else {
        tag.to_ascii_uppercase()
    }
}

pub fn file_for(dir: &Path, drive_root: &str, volume_serial: u32) -> PathBuf {
    dir.join(format!(
        "hist_{}_{volume_serial:08X}.schist",
        tag_of(drive_root)
    ))
}

/// The history of a drive letter. If the letter had several volumes, the most recent one.
pub fn load_drive(dir: &Path, drive_root: &str) -> Vec<Snapshot> {
    let prefix = format!("hist_{}_", tag_of(drive_root));
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with(&prefix) && n.ends_with(".schist")
        })
        .map(|e| codec::load(&e.path()))
        .max_by_key(|s| s.iter().map(|x| x.taken_at).max())
        .unwrap_or_default()
}

/// Every snapshot of the last `daily_days` days, then one per week for the weeks of
/// `weekly_months`. The newest snapshot always stays, whatever the clock says.
pub fn retain(mut all: Vec<Snapshot>, now: i64, cfg: &HistorySettings) -> Vec<Snapshot> {
    all.sort_by_key(|s| s.taken_at);
    let today = day_of(now);
    let newest = all.last().map(|s| s.taken_at);
    let mut last_week: Option<i64> = None;
    all.retain(|s| {
        let age = today - day_of(s.taken_at);
        if Some(s.taken_at) == newest || age <= cfg.daily_days() {
            return true;
        }
        if s.kind == Kind::Daily && age <= cfg.weekly_days() {
            let week = day_of(s.taken_at).div_euclid(7);
            return last_week.replace(week) != Some(week);
        }
        false
    });
    all
}

static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Moves `path` aside (not over an earlier one), so that it is kept whatever is written next.
fn keep_aside(path: &Path, why: &str, copy: bool) -> Result<(), String> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut aside = path.with_file_name(format!("{name}.{why}"));
    if aside.exists() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        aside = path.with_file_name(format!("{name}.{why}-{nanos}"));
    }
    let done = if copy {
        std::fs::copy(path, &aside).map(|_| ())
    } else {
        std::fs::rename(path, &aside)
    };
    done.map_err(|e| e.to_string())
}

/// The snapshots of a file about to be written over. Only a missing file is an empty history: if
/// the file cannot be read now nothing is written, and a file that is not ours, or that lost a
/// frame, is kept aside first.
fn existing(path: &Path) -> Result<Vec<Snapshot>, String> {
    match codec::read(path) {
        Ok(read) => {
            if read.damaged {
                keep_aside(path, "damaged", true)?;
            }
            Ok(read.snapshots)
        }
        Err(codec::ReadError::Transient(e)) => Err(format!("could not read the history: {e}")),
        Err(codec::ReadError::Foreign) => {
            keep_aside(path, "unreadable", false)?;
            Ok(Vec::new())
        }
    }
}

/// Takes and saves a snapshot if the rules allow it. `Ok(false)`: nothing to take.
/// A daily one is taken once per local day, and never if the clock went back behind one already
/// taken; pre-cleanup ones are always taken (up to a daily bound).
///
/// `make` builds the snapshot from the tree at the time it receives, so the tree is only held for
/// that long: checking and writing the file happen outside of it.
pub fn record(
    dir: &Path,
    volume: (&str, u32),
    kind: Kind,
    cfg: &HistorySettings,
    clock: &dyn Clock,
    make: impl FnOnce(i64) -> Option<Snapshot>,
) -> Result<bool, String> {
    let now = clock.now();
    let path = file_for(dir, volume.0, volume.1);
    // The daily and the pre-cleanup snapshots come from different threads.
    let _one = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = existing(&path)?;
    let today = day_of(now);
    let allowed = match kind {
        Kind::Daily => !all
            .iter()
            .any(|s| s.kind == Kind::Daily && day_of(s.taken_at) >= today),
        Kind::PreClean => {
            all.iter()
                .filter(|s| s.kind == Kind::PreClean && day_of(s.taken_at) == today)
                .count()
                < MAX_PRE_CLEAN_PER_DAY
        }
    };
    if !allowed {
        return Ok(false);
    }
    let Some(snapshot) = make(now) else {
        return Ok(false);
    };
    all.push(snapshot);
    codec::save(&path, &retain(all, now, cfg))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::capture::{capture, tests::sample_tree};
    use super::super::codec::tests::snap;
    use super::*;
    use std::cell::Cell;

    const DAY: i64 = 86_400;

    struct Fake(Cell<i64>);
    impl Clock for Fake {
        fn now(&self) -> i64 {
            self.0.get()
        }
    }

    /// 2024-01-31 23:50 local.
    const END_OF_JAN: i64 = 1_706_745_000;

    fn rec(dir: &Path, clock: &Fake, kind: Kind) -> bool {
        let cfg = HistorySettings::default();
        let tree = sample_tree();
        record(dir, ("C:\\", 1), kind, &cfg, clock, |now| {
            Some(capture(&tree, &cfg, Some((10, 4)), kind, now))
        })
        .unwrap()
    }

    fn stored(dir: &Path) -> Vec<Snapshot> {
        load_drive(dir, "C:\\")
    }

    #[test]
    fn one_daily_snapshot_per_local_day() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        assert!(rec(dir.path(), &clock, Kind::Daily));
        clock.0.set(END_OF_JAN + 11 * 60);
        // Eleven minutes later it is already the next day (and month).
        assert!(rec(dir.path(), &clock, Kind::Daily));
        clock.0.set(END_OF_JAN + 20 * 60);
        assert!(!rec(dir.path(), &clock, Kind::Daily));
        assert_eq!(stored(dir.path()).len(), 2);
    }

    #[test]
    fn pre_clean_snapshots_are_not_limited_to_one_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        assert!(rec(dir.path(), &clock, Kind::Daily));
        assert!(rec(dir.path(), &clock, Kind::PreClean));
        assert!(rec(dir.path(), &clock, Kind::PreClean));
        let kinds: Vec<Kind> = stored(dir.path()).iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Daily, Kind::PreClean, Kind::PreClean]);
    }

    #[test]
    fn a_clock_that_goes_back_does_not_add_or_remove_anything() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        assert!(rec(dir.path(), &clock, Kind::Daily));
        clock.0.set(END_OF_JAN - 40 * DAY);
        assert!(!rec(dir.path(), &clock, Kind::Daily));
        assert_eq!(stored(dir.path()).len(), 1);
        // Back on time, a new day is taken again.
        clock.0.set(END_OF_JAN + DAY);
        assert!(rec(dir.path(), &clock, Kind::Daily));
    }

    #[test]
    fn retention_deletes_the_old_ones() {
        let cfg = HistorySettings::default();
        let now = 400 * DAY;
        let day = |n: i64, kind| snap(now - n * DAY, kind, &[]);
        let all = vec![
            day(300, Kind::Daily),
            day(100, Kind::Daily),
            day(50, Kind::PreClean),
            day(40, Kind::Daily),
            day(40, Kind::Daily),
            day(38, Kind::Daily),
            day(30, Kind::Daily),
            day(29, Kind::PreClean),
            day(0, Kind::Daily),
        ];
        let ages: Vec<i64> = retain(all, now, &cfg)
            .iter()
            .map(|s| (now - s.taken_at) / DAY)
            .collect();
        // 300 days is past six months, a pre-cleanup past 30 days goes, one per week in between.
        assert_eq!(ages, [100, 40, 30, 29, 0]);
    }

    #[test]
    fn retention_never_removes_the_newest_even_with_a_wild_clock() {
        let cfg = HistorySettings::default();
        let kept = retain(vec![snap(10 * DAY, Kind::Daily, &[])], 5000 * DAY, &cfg);
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn retention_runs_when_recording() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        for _ in 0..3 {
            rec(dir.path(), &clock, Kind::Daily);
            clock.0.set(clock.0.get() + 100 * DAY);
        }
        // Only the last one is within the daily window; the first is more than 200 days old.
        assert_eq!(stored(dir.path()).len(), 2);
    }

    fn history_file(dir: &Path) -> PathBuf {
        file_for(dir, "C:\\", 1)
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    }

    #[test]
    fn a_file_that_cannot_be_read_now_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        // A folder in place of the file: reading fails with something other than "not found".
        std::fs::create_dir(history_file(dir.path())).unwrap();
        let cfg = HistorySettings::default();
        let tree = sample_tree();
        let result = record(dir.path(), ("C:\\", 1), Kind::Daily, &cfg, &clock, |now| {
            Some(capture(&tree, &cfg, None, Kind::Daily, now))
        });
        assert!(result.is_err());
        assert!(history_file(dir.path()).is_dir());
    }

    #[test]
    fn a_file_of_another_version_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        let mut foreign = codec::encode_file(&[snap(1, Kind::Daily, &[("a", 1)])]);
        foreign[7] = 9;
        std::fs::write(history_file(dir.path()), &foreign).unwrap();
        assert!(rec(dir.path(), &clock, Kind::Daily));
        assert_eq!(stored(dir.path()).len(), 1);
        let aside = history_file(dir.path()).with_extension("schist.unreadable");
        assert_eq!(std::fs::read(aside).unwrap(), foreign);
    }

    #[test]
    fn a_damaged_frame_keeps_the_rest_and_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Fake(Cell::new(END_OF_JAN));
        let all: Vec<Snapshot> = (1..=3)
            .map(|d| snap(END_OF_JAN - (4 - d) * DAY, Kind::Daily, &[("a", 1)]))
            .collect();
        let first = codec::encode_file(&all[..1]).len();
        let mut bytes = codec::encode_file(&all);
        bytes[first + 12 + 3] ^= 0xFF;
        std::fs::write(history_file(dir.path()), &bytes).unwrap();
        assert!(rec(dir.path(), &clock, Kind::Daily));
        let days: Vec<i64> = stored(dir.path()).iter().map(|s| s.taken_at).collect();
        assert_eq!(days, [all[0].taken_at, all[2].taken_at, END_OF_JAN]);
        let aside = history_file(dir.path()).with_extension("schist.damaged");
        assert_eq!(std::fs::read(aside).unwrap(), bytes);
    }

    #[test]
    fn snapshots_from_several_threads_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = HistorySettings::default();
        let tree = sample_tree();
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    record(
                        dir.path(),
                        ("C:\\", 1),
                        Kind::PreClean,
                        &cfg,
                        &SyncClock,
                        |now| Some(capture(&tree, &cfg, None, Kind::PreClean, now)),
                    )
                    .unwrap();
                });
            }
        });
        assert_eq!(stored(dir.path()).len(), 8);
        // No temporary files are left.
        assert_eq!(names(dir.path()).len(), 1);
    }

    struct SyncClock;
    impl Clock for SyncClock {
        fn now(&self) -> i64 {
            END_OF_JAN
        }
    }
}

//! Where the snapshots go, when one may be taken and which ones are kept.

use std::path::{Path, PathBuf};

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
    let mut all = codec::load(&path);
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
}

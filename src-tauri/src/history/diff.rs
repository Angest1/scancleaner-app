//! What grew between two snapshots.

use std::collections::{HashMap, HashSet};

use super::{day_of, Snapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    Yesterday,
    Days(i64),
    /// A local day (days since 1970-01-01).
    Day(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Changed,
    /// Not in the older snapshot: new, renamed or just over the threshold.
    Added,
    /// Not in the newer one: deleted, renamed or just under the threshold.
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    pub path: String,
    pub old: u64,
    pub new: u64,
    pub status: Status,
}

impl Delta {
    pub fn delta(&self) -> i64 {
        self.new as i64 - self.old as i64
    }
}

/// The snapshot to compare the newest against: the last one taken on or before the wanted day.
/// If the history does not go back that far, the oldest one, flagged as approximate.
pub fn baseline(all: &[Snapshot], since: Since) -> Option<(&Snapshot, bool)> {
    let newest = all.iter().max_by_key(|s| s.taken_at)?;
    let target = match since {
        Since::Yesterday => day_of(newest.taken_at) - 1,
        Since::Days(n) => day_of(newest.taken_at) - n,
        Since::Day(d) => d,
    };
    let before = all
        .iter()
        .filter(|s| day_of(s.taken_at) <= target && s.taken_at < newest.taken_at)
        .max_by_key(|s| s.taken_at);
    match before {
        Some(s) => Some((s, false)),
        None => all
            .iter()
            .filter(|s| s.taken_at < newest.taken_at)
            .min_by_key(|s| s.taken_at)
            .map(|s| (s, true)),
    }
}

pub fn newest(all: &[Snapshot]) -> Option<&Snapshot> {
    all.iter().max_by_key(|s| s.taken_at)
}

/// Every folder that differs. A folder that changed name shows as a removal and an addition.
pub fn folders(old: &Snapshot, new: &Snapshot) -> Vec<Delta> {
    let key = |p: &str| p.to_lowercase();
    let before: HashMap<String, (&str, u64)> = old
        .folders
        .iter()
        .map(|(p, b)| (key(p), (p.as_str(), *b)))
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (path, bytes) in &new.folders {
        seen.insert(key(path));
        match before.get(&key(path)) {
            Some((_, o)) if o == bytes => {}
            Some((_, o)) => out.push(Delta {
                path: path.clone(),
                old: *o,
                new: *bytes,
                status: Status::Changed,
            }),
            None => out.push(Delta {
                path: path.clone(),
                old: 0,
                new: *bytes,
                status: Status::Added,
            }),
        }
    }
    for (k, (path, bytes)) in &before {
        if !seen.contains(k) {
            out.push(Delta {
                path: path.to_string(),
                old: *bytes,
                new: 0,
                status: Status::Removed,
            });
        }
    }
    out
}

/// A folder whose change is almost all inside one of its subfolders is left out: the subfolder is
/// the news.
pub fn without_explained_parents(deltas: Vec<Delta>) -> Vec<Delta> {
    // Per parent: the biggest growth and the biggest shrink among its direct changed children.
    let mut children: HashMap<String, (i64, i64)> = HashMap::new();
    for d in &deltas {
        if let Some((parent, _)) = d.path.rsplit_once('\\') {
            let slot = children.entry(parent.to_lowercase()).or_insert((0, 0));
            slot.0 = slot.0.max(d.delta());
            slot.1 = slot.1.min(d.delta());
        }
    }
    deltas
        .into_iter()
        .filter(|d| {
            let (up, down) = children
                .get(&d.path.to_lowercase())
                .copied()
                .unwrap_or((0, 0));
            let own = d.delta() as f64;
            !((own > 0.0 && up as f64 >= own * 0.8) || (own < 0.0 && down as f64 <= own * 0.8))
        })
        .collect()
}

pub fn percent(d: &Delta) -> Option<f64> {
    (d.old > 0).then(|| d.delta() as f64 / d.old as f64 * 100.0)
}

#[cfg(test)]
mod tests {
    use super::super::codec::tests::snap;
    use super::super::Kind;
    use super::*;

    const DAY: i64 = 86_400;

    fn find<'a>(d: &'a [Delta], path: &str) -> &'a Delta {
        d.iter().find(|x| x.path == path).unwrap()
    }

    #[test]
    fn new_deleted_and_grown_folders() {
        let old = snap(0, Kind::Daily, &[("a", 100), ("gone", 500), ("same", 7)]);
        let new = snap(DAY, Kind::Daily, &[("a", 150), ("fresh", 300), ("same", 7)]);
        let d = folders(&old, &new);
        assert_eq!(d.len(), 3);
        assert_eq!(find(&d, "a").delta(), 50);
        assert_eq!(percent(find(&d, "a")), Some(50.0));
        assert_eq!(find(&d, "fresh").status, Status::Added);
        assert_eq!(percent(find(&d, "fresh")), None);
        assert_eq!(find(&d, "gone").delta(), -500);
        assert_eq!(find(&d, "gone").status, Status::Removed);
    }

    #[test]
    fn a_rename_is_a_removal_plus_an_addition() {
        let old = snap(0, Kind::Daily, &[("Old", 400)]);
        let new = snap(DAY, Kind::Daily, &[("New", 400)]);
        let d = folders(&old, &new);
        assert_eq!(find(&d, "Old").status, Status::Removed);
        assert_eq!(find(&d, "New").status, Status::Added);
    }

    #[test]
    fn paths_match_regardless_of_case() {
        let old = snap(0, Kind::Daily, &[("Users", 100)]);
        let new = snap(DAY, Kind::Daily, &[("users", 100)]);
        assert!(folders(&old, &new).is_empty());
    }

    #[test]
    fn a_parent_explained_by_its_child_is_left_out() {
        let old = snap(0, Kind::Daily, &[("a", 100), ("a\\b", 100), ("c", 10)]);
        let new = snap(DAY, Kind::Daily, &[("a", 300), ("a\\b", 290), ("c", 50)]);
        let d = without_explained_parents(folders(&old, &new));
        let paths: Vec<&str> = d.iter().map(|x| x.path.as_str()).collect();
        assert!(paths.contains(&"a\\b") && paths.contains(&"c") && !paths.contains(&"a"));
    }

    #[test]
    fn picks_the_baseline_by_day() {
        let all = vec![
            snap(DAY, Kind::Daily, &[]),
            snap(5 * DAY, Kind::Daily, &[]),
            snap(9 * DAY + 100, Kind::Daily, &[]),
            snap(10 * DAY, Kind::Daily, &[]),
        ];
        let at = |s: Since| baseline(&all, s).map(|(b, approx)| (b.taken_at / DAY, approx));
        assert_eq!(at(Since::Yesterday), Some((9, false)));
        assert_eq!(at(Since::Days(5)), Some((5, false)));
        assert_eq!(at(Since::Days(30)), Some((1, true)));
        assert_eq!(at(Since::Day(6)), Some((5, false)));
    }

    #[test]
    fn a_single_snapshot_has_nothing_to_compare() {
        assert!(baseline(&[snap(DAY, Kind::Daily, &[])], Since::Yesterday).is_none());
    }
}

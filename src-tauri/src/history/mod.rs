//! Disk-usage history: light snapshots (drive totals, categories, big folders) kept next to the
//! index, and the comparison between two of them. Never keeps the index trees alive.

pub mod capture;
pub mod codec;
pub mod diff;
#[cfg(feature = "gui")]
pub mod hooks;
pub mod store;

use serde::{Deserialize, Serialize};

/// Settings of the history (`AppSettings.history`). Values outside the limits are clamped on use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    /// Folders at least this big (MB) are recorded.
    pub threshold_mb: u32,
    /// Deepest folder level recorded (1 = the children of the root).
    pub max_depth: u8,
    /// Every snapshot is kept this many days.
    pub daily_days: u32,
    /// After that, one per week is kept for this many months.
    pub weekly_months: u32,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            threshold_mb: 100,
            max_depth: 6,
            daily_days: 30,
            weekly_months: 6,
        }
    }
}

impl HistorySettings {
    pub fn threshold_bytes(&self) -> u64 {
        u64::from(self.threshold_mb.clamp(1, 1_000_000)) * 1024 * 1024
    }
    pub fn depth(&self) -> u32 {
        u32::from(self.max_depth.clamp(1, 12))
    }
    pub fn daily_days(&self) -> i64 {
        i64::from(self.daily_days.clamp(1, 365))
    }
    pub fn weekly_days(&self) -> i64 {
        i64::from(self.weekly_months.min(36)) * 30
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Daily = 0,
    PreClean = 1,
}

/// What is kept of a volume at one moment. `taken_at` is the local wall-clock time counted as if it
/// were UTC, so its day is the local day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub kind: Kind,
    pub taken_at: i64,
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// Allocated bytes the index knew about.
    pub indexed_bytes: u64,
    /// `TypeCategory as u8` and its allocated bytes.
    pub categories: Vec<(u8, u64)>,
    /// Path relative to the root, with its allocated bytes. Sorted by lowercase path.
    pub folders: Vec<(String, u64)>,
}

pub fn day_of(taken_at: i64) -> i64 {
    taken_at.div_euclid(86_400)
}

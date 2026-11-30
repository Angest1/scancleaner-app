//! What the tray says: tooltip, menu and icon state, computed from a snapshot.

use super::icons::IconKind;
use crate::i18n::{self, bytes, resolve_in};
use crate::msg;

/// The shell's buffer holds 128 UTF-16 units including the terminator.
const TOOLTIP_UNITS: usize = 127;

pub const OPEN: &str = "open";
pub const STATUS: &str = "status";
pub const QUICK_CLEAN: &str = "quick_clean";
pub const REVIEW: &str = "review";
pub const NEXT_RUN: &str = "next_run";
pub const PAUSE: &str = "pause";
pub const SETTINGS: &str = "settings";
pub const QUIT: &str = "quit";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayDrive {
    /// `C:\`
    pub root: String,
    pub total: u64,
    pub free: u64,
    pub low: bool,
}

impl TrayDrive {
    fn letter(&self) -> &str {
        self.root.trim_end_matches('\\')
    }
    fn text(&self) -> String {
        msg!(
            "tray.drive",
            drive = self.letter(),
            free = bytes(self.free),
            total = bytes(self.total)
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Work {
    #[default]
    Idle,
    Syncing,
    /// With the percentage once it is known.
    Cleaning(Option<u8>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Schedule {
    #[default]
    Off,
    Paused,
    /// Already formatted; `None` when it depends on an event.
    On(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Changing it is enough for the tray to show the new texts.
    pub lang: &'static str,
    pub drives: Vec<TrayDrive>,
    pub system_root: String,
    pub work: Work,
    pub last_run_failed: bool,
    pub review_bytes: u64,
    pub schedule: Schedule,
    /// The app is leaving: nothing new starts.
    pub leaving: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            lang: i18n::current(),
            drives: Vec::new(),
            system_root: String::new(),
            work: Work::default(),
            last_run_failed: false,
            review_bytes: 0,
            schedule: Schedule::default(),
            leaving: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item {
        id: String,
        text: String,
        enabled: bool,
    },
    Separator,
}

impl Snapshot {
    fn item(&self, id: &str, message: &str, enabled: bool) -> Entry {
        Entry::Item {
            id: id.to_string(),
            text: resolve_in(self.lang, message),
            enabled,
        }
    }

    fn status(&self) -> String {
        match self.work {
            Work::Cleaning(Some(p)) => msg!("tray.status.cleaningPercent", percent = p),
            Work::Cleaning(None) => msg!("tray.status.cleaning"),
            Work::Syncing => msg!("tray.status.syncing"),
            Work::Idle => msg!("tray.status.idle"),
        }
    }

    fn alerts(&self) -> Vec<String> {
        let low: Vec<&str> = self
            .drives
            .iter()
            .filter(|d| d.low)
            .map(TrayDrive::letter)
            .collect();
        let mut out = Vec::new();
        if !low.is_empty() {
            out.push(msg!("tray.alert.lowSpace", drives = low.join(", ")));
        }
        if self.last_run_failed {
            out.push(msg!("tray.alert.lastRunFailed"));
        }
        out
    }

    pub fn icon(&self) -> IconKind {
        if self.work != Work::Idle {
            IconKind::Working
        } else if self.alerts().is_empty() {
            IconKind::Normal
        } else {
            IconKind::Alert
        }
    }

    pub fn tooltip(&self) -> String {
        let mut lines = vec!["ScanCleaner".to_string()];
        if let Some(d) = self.drives.iter().find(|d| d.root == self.system_root) {
            lines.push(d.text());
        }
        if self.work != Work::Idle {
            lines.push(self.status());
        }
        lines.extend(self.alerts());
        clip(&resolve_in(self.lang, &lines.join("\n")))
    }

    pub fn menu(&self) -> Vec<Entry> {
        let mut out = vec![
            self.item(OPEN, "[[tray.menu.open]]", true),
            Entry::Separator,
        ];
        for d in &self.drives {
            out.push(self.item(&format!("drive_{}", d.letter()), &d.text(), false));
        }
        out.push(self.item(STATUS, &self.status(), false));
        out.push(Entry::Separator);
        let cleaning = matches!(self.work, Work::Cleaning(_));
        out.push(self.item(
            QUICK_CLEAN,
            "[[tray.menu.quickClean]]",
            !cleaning && !self.leaving,
        ));
        if self.review_bytes > 0 {
            let text = msg!("tray.menu.review", size = bytes(self.review_bytes));
            out.push(self.item(REVIEW, &text, true));
        }
        let next = match &self.schedule {
            Schedule::Off => msg!("tray.menu.nextRun.off"),
            Schedule::Paused => msg!("tray.menu.nextRun.paused"),
            Schedule::On(Some(when)) => msg!("tray.menu.nextRun.at", when = when),
            Schedule::On(None) => msg!("tray.menu.nextRun.event"),
        };
        out.push(self.item(NEXT_RUN, &next, false));
        out.push(match self.schedule {
            Schedule::Paused => self.item(PAUSE, "[[tray.menu.resume]]", true),
            Schedule::On(_) => self.item(PAUSE, "[[tray.menu.pause]]", true),
            Schedule::Off => self.item(PAUSE, "[[tray.menu.pause]]", false),
        });
        out.extend([
            Entry::Separator,
            self.item(SETTINGS, "[[tray.menu.settings]]", true),
            self.item(QUIT, "[[tray.menu.exit]]", !self.leaving),
        ]);
        out
    }
}

fn clip(text: &str) -> String {
    if text.encode_utf16().count() <= TOOLTIP_UNITS {
        return text.to_string();
    }
    let mut units = 1; // the ellipsis
    let mut out = String::new();
    for c in text.chars() {
        units += c.len_utf16();
        if units > TOOLTIP_UNITS {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// Same items in the same order: only texts and states change, so the open menu can stay.
pub fn same_shape(a: &[Entry], b: &[Entry]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (x, y) {
            (Entry::Separator, Entry::Separator) => true,
            (Entry::Item { id: x, .. }, Entry::Item { id: y, .. }) => x == y,
            _ => false,
        })
}

#[cfg(test)]
#[path = "tray_model_tests.rs"]
mod tests;

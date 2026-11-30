//! What the tray says: tooltip, menu and icon state, computed from a snapshot.

use super::icons::IconKind;
use crate::scheduled::toast::human_bytes;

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
        format!(
            "{} {} libres de {}",
            self.letter(),
            human_bytes(self.free),
            human_bytes(self.total)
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub drives: Vec<TrayDrive>,
    pub system_root: String,
    pub work: Work,
    pub last_run_failed: bool,
    pub review_bytes: u64,
    pub schedule: Schedule,
    /// The app is leaving: nothing new starts.
    pub leaving: bool,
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

fn item(id: &str, text: impl Into<String>, enabled: bool) -> Entry {
    Entry::Item {
        id: id.to_string(),
        text: text.into(),
        enabled,
    }
}

impl Snapshot {
    fn status(&self) -> String {
        match self.work {
            Work::Cleaning(Some(p)) => format!("Limpieza en curso: {p} %"),
            Work::Cleaning(None) => "Limpieza en curso…".to_string(),
            Work::Syncing => "Sincronizando…".to_string(),
            Work::Idle => "Al día".to_string(),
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
            out.push(format!("Poco espacio: {}", low.join(", ")));
        }
        if self.last_run_failed {
            out.push("La última limpieza falló".to_string());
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
        clip(&lines.join("\n"))
    }

    pub fn menu(&self) -> Vec<Entry> {
        let mut out = vec![item(OPEN, "Abrir ScanCleaner", true), Entry::Separator];
        for d in &self.drives {
            out.push(item(&format!("drive_{}", d.letter()), d.text(), false));
        }
        out.push(item(STATUS, self.status(), false));
        out.push(Entry::Separator);
        let cleaning = matches!(self.work, Work::Cleaning(_));
        out.push(item(
            QUICK_CLEAN,
            "Limpieza rápida",
            !cleaning && !self.leaving,
        ));
        if self.review_bytes > 0 {
            out.push(item(
                REVIEW,
                format!(
                    "Ver ítems para revisar ({})",
                    human_bytes(self.review_bytes)
                ),
                true,
            ));
        }
        out.push(item(
            NEXT_RUN,
            format!(
                "Próxima limpieza programada: {}",
                match &self.schedule {
                    Schedule::Off => "Desactivada",
                    Schedule::Paused => "En pausa",
                    Schedule::On(Some(when)) => when,
                    Schedule::On(None) => "según la condición del perfil",
                }
            ),
            false,
        ));
        out.push(match self.schedule {
            Schedule::Paused => item(PAUSE, "Reanudar limpiezas programadas", true),
            Schedule::On(_) => item(PAUSE, "Pausar limpiezas programadas", true),
            Schedule::Off => item(PAUSE, "Pausar limpiezas programadas", false),
        });
        out.extend([
            Entry::Separator,
            item(SETTINGS, "Configuración", true),
            item(QUIT, "Salir", !self.leaving),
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

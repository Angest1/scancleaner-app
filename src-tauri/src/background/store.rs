//! What the background mode remembers between runs.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::low_space::AlertMark;
use crate::storage::app_data_dir;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Store {
    /// The first trip to the tray was explained.
    pub hint_shown: bool,
    /// Last low space alert by drive root.
    pub alerts: BTreeMap<String, AlertMark>,
}

pub fn store_path() -> PathBuf {
    app_data_dir().join("background.json")
}

impl Store {
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_a_missing_or_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("background.json");
        assert_eq!(Store::load_from(&path), Store::default());
        let mut store = Store {
            hint_shown: true,
            ..Store::default()
        };
        store.alerts.insert(
            r"C:\".to_string(),
            AlertMark {
                at: 5,
                percent: 7.5,
            },
        );
        store.save_to(&path).unwrap();
        assert_eq!(Store::load_from(&path), store);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Store::load_from(&path), Store::default());
    }
}

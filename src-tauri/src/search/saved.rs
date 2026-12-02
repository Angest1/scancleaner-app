//! Searches the user keeps. They live in the settings file, next to the rest of the configuration.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::query::SearchQuery;
use crate::startup::normalize_drive_arg;

pub const MAX_SAVED: usize = 50;
pub const MAX_NAME_CHARS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSearch {
    pub id: String,
    pub name: String,
    pub query: SearchQuery,
}

/// Reads the saved searches one by one: one that cannot be read (a file edited by hand, a filter
/// of a later version) is dropped and the rest of the settings load as they are, instead of the
/// whole file being taken for unreadable.
pub fn lenient_list<'de, D>(deserializer: D) -> Result<Vec<SavedSearch>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let serde_json::Value::Array(items) = value else {
        return Ok(Vec::new());
    };
    let total = items.len();
    let kept: Vec<SavedSearch> = items
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect();
    if kept.len() != total {
        crate::diagnostics::log_warn(&format!(
            "Settings: {} of {total} saved searches could not be read and were dropped.",
            total - kept.len()
        ));
    }
    Ok(kept)
}

/// Saves `query` under `name`, replacing the search that already has that name (ignoring case).
/// Only a query that can be run is kept. `now` is Unix seconds.
pub fn upsert(
    list: &mut Vec<SavedSearch>,
    name: &str,
    mut query: SearchQuery,
    now: i64,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(crate::msg!("errors.search.savedName", max = MAX_NAME_CHARS));
    }
    if query.is_empty() {
        return Err("[[errors.search.savedEmpty]]".to_string());
    }
    query.compile(now)?;
    if let Some(root) = query.drive_root.as_deref() {
        query.drive_root = Some(
            normalize_drive_arg(root)
                .ok_or_else(|| crate::msg!("errors.invalidDrive", drive = root))?,
        );
    }
    match list
        .iter_mut()
        .find(|s| s.name.to_lowercase() == name.to_lowercase())
    {
        Some(existing) => {
            existing.name = name.to_string();
            existing.query = query;
        }
        None => {
            if list.len() >= MAX_SAVED {
                return Err(crate::msg!("errors.search.tooManySaved", max = MAX_SAVED));
            }
            list.push(SavedSearch {
                id: Uuid::new_v4().to_string(),
                name: name.to_string(),
                query,
            });
        }
    }
    Ok(())
}

/// Removes the search with that id; `false` if there was none.
pub fn remove(list: &mut Vec<SavedSearch>, id: &str) -> bool {
    let before = list.len();
    list.retain(|s| s.id != id);
    list.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::query::{NameFilter, NameMode};

    fn query(text: &str) -> SearchQuery {
        SearchQuery {
            name: NameFilter {
                text: text.to_string(),
                mode: NameMode::Contains,
            },
            ..Default::default()
        }
    }

    #[test]
    fn a_name_saves_once_and_is_replaced_ignoring_case() {
        let mut list = Vec::new();
        upsert(&mut list, "Logs", query("log"), 0).unwrap();
        upsert(&mut list, "logs", query("trace"), 0).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "logs");
        assert_eq!(list[0].query.name.text, "trace");
        let id = list[0].id.clone();
        assert!(remove(&mut list, &id));
        assert!(!remove(&mut list, &id));
    }

    #[test]
    fn only_what_can_run_is_saved() {
        let mut list = Vec::new();
        assert!(upsert(&mut list, " ", query("a"), 0).is_err());
        assert!(upsert(&mut list, "empty", SearchQuery::default(), 0).is_err());
        assert!(upsert(&mut list, "bad", query("a*"), 0).is_err());
        let mut drive = query("a");
        drive.drive_root = Some("nope".to_string());
        assert!(upsert(&mut list, "drive", drive, 0).is_err());
        let mut drive = query("a");
        drive.drive_root = Some("d:".to_string());
        upsert(&mut list, "drive", drive, 0).unwrap();
        assert_eq!(list[0].query.drive_root.as_deref(), Some("D:\\"));
        assert!(!list.is_empty());
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut list = Vec::new();
        for i in 0..MAX_SAVED {
            upsert(&mut list, &format!("s{i}"), query("a"), 0).unwrap();
        }
        assert!(upsert(&mut list, "one more", query("a"), 0).is_err());
        // An existing name can still be replaced.
        upsert(&mut list, "s0", query("b"), 0).unwrap();
    }

    #[test]
    fn saving_the_settings_keeps_the_saved_searches_of_the_file() {
        use crate::settings::AppSettings;
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let mut stored = AppSettings::default();
        upsert(&mut stored.saved_searches, "Kept", query("log"), 0).unwrap();
        stored.save_to(&path).unwrap();

        // The window sends the settings it had before the search was saved, or a changed list.
        let mut stale = AppSettings {
            include_ads: true,
            ..AppSettings::default()
        };
        upsert(&mut stale.saved_searches, "Sent", query("tmp"), 0).unwrap();
        stale.save_keeping_searches_to(&path).unwrap();
        let loaded = AppSettings::load_from(&path);
        assert!(loaded.include_ads);
        let names: Vec<&str> = loaded
            .saved_searches
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Kept"]);
        assert_eq!(stale.saved_searches.len(), 1);
        assert_eq!(stale.saved_searches[0].name, "Kept");
    }

    #[test]
    fn saved_searches_live_in_the_settings_file_and_old_files_still_load() {
        use crate::settings::AppSettings;
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("settings.json");

        let mut settings = AppSettings::default();
        let mut q = query("log");
        q.modified.within = Some(crate::search::query::RelativeSpan {
            amount: 24,
            unit: crate::search::query::RelativeUnit::Hours,
        });
        upsert(&mut settings.saved_searches, "Recent logs", q.clone(), 0).unwrap();
        settings.save_to(&path).unwrap();

        let loaded = AppSettings::load_from(&path);
        assert_eq!(loaded.saved_searches.len(), 1);
        assert_eq!(loaded.saved_searches[0].name, "Recent logs");
        // A relative date is kept as such, not as the moment it was saved.
        assert_eq!(loaded.saved_searches[0].query, q);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"savedSearches\""));

        // One saved search that cannot be read does not take the rest of the settings with it.
        std::fs::write(
            &path,
            r#"{"includeAds": true, "minimizeToTray": true, "savedSearches": [
                {"id": "a", "name": "good", "query": {"name": {"text": "log", "mode": "contains"}}},
                {"id": "b", "name": "bad", "query": {"sort": {"key": "from-the-future"}}},
                "junk",
                {"id": 7}
            ]}"#,
        )
        .unwrap();
        let partly = AppSettings::load_from(&path);
        assert!(partly.include_ads && partly.minimize_to_tray);
        assert_eq!(partly.saved_searches.len(), 1);
        assert_eq!(partly.saved_searches[0].name, "good");
        std::fs::write(&path, r#"{"includeAds": true, "savedSearches": 5}"#).unwrap();
        assert!(AppSettings::load_from(&path).include_ads);

        // A settings file written before this existed has no such field.
        std::fs::write(&path, r#"{"includeAds": true}"#).unwrap();
        let old = AppSettings::load_from(&path);
        assert!(old.include_ads && old.saved_searches.is_empty());
    }
}

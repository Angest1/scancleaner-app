//! Results as CSV or JSON, with the same seven columns for the window and the command line.
//!
//! The columns, in this order: path, name, size, size on disk, modified, category and whether it
//! is a folder or a file. The names of the columns and the values of the category do not change
//! with the language, so a script can rely on them.

use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use crate::scanner::model::{NodeKind, ScanTree, TypeCategory};
use crate::search::export::cell;

const HEADER: &str = "path,name,size_bytes,allocated_bytes,modified_utc,category,type";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Json,
}

impl Format {
    /// From the extension of the file: `.csv` or `.json`, in any case.
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "json" => Some(Self::Json),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    /// `null` when the system does not say.
    pub allocated_bytes: Option<u64>,
    /// Unix seconds; 0 when unknown.
    #[serde(skip)]
    pub modified_ts: i64,
    /// `RFC 3339` in UTC; empty when unknown.
    pub modified_utc: String,
    /// Stable identifier, never translated: `video`, `image`, `other`...
    pub category: String,
    /// `folder` or `file`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Only the exports of duplicates: the group the copy belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

impl Entry {
    pub fn new(
        path: String,
        name: String,
        size_bytes: u64,
        allocated_bytes: Option<u64>,
        modified_ts: i64,
        category: &str,
        is_folder: bool,
    ) -> Self {
        let modified_utc = if modified_ts > 0 {
            chrono::DateTime::from_timestamp(modified_ts, 0)
                .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        Self {
            path,
            name,
            size_bytes,
            allocated_bytes,
            modified_ts,
            modified_utc,
            category: category.to_string(),
            kind: if is_folder { "folder" } else { "file" },
            group: None,
        }
    }

    pub fn in_group(mut self, group: u32) -> Self {
        self.group = Some(group);
        self
    }
}

/// Identifier of the type of a file, the one the interface also uses.
pub fn category_id(cat: TypeCategory) -> String {
    serde_json::to_value(cat)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "other".to_string())
}

/// Identifier of the type of a file by its extension, for files that are not in an index.
pub fn category_of_path(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    category_id(crate::categorizer::classify_extension(
        &ext,
        &crate::categorizer::CustomRulesFile::default(),
    ))
}

/// One node of the index as a row.
pub fn entry_of(tree: &ScanTree, id: u32) -> Entry {
    let is_folder = tree.kind_of(id) != NodeKind::File;
    Entry::new(
        tree.reconstruct_path(id).to_string_lossy().into_owned(),
        tree.node_name(id).to_string(),
        tree.logical_size[id as usize],
        Some(tree.allocated_size[id as usize]),
        tree.last_write_ts_of(id),
        &category_id(tree.type_cat_of(id)),
        is_folder,
    )
}

pub fn to_csv(entries: &[Entry]) -> String {
    let grouped = entries.iter().any(|e| e.group.is_some());
    let mut out = String::with_capacity(96 * entries.len() + 128);
    out.push_str(HEADER);
    if grouped {
        out.push_str(",group");
    }
    out.push_str("\r\n");
    for e in entries {
        let modified = e.modified_utc.replace('T', " ").replace('Z', "");
        let allocated = e.allocated_bytes.map(|b| b.to_string()).unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{},{},{},{}",
            cell(&e.path),
            cell(&e.name),
            e.size_bytes,
            allocated,
            modified,
            e.category,
            e.kind
        ));
        if let Some(g) = e.group {
            out.push_str(&format!(",{g}"));
        }
        out.push_str("\r\n");
    }
    out
}

pub fn to_json(entries: &[Entry]) -> String {
    serde_json::to_string_pretty(entries).unwrap_or_else(|_| "[]".to_string())
}

/// Writes the file without ever replacing one that is already there.
pub fn write_new(path: &Path, entries: &[Entry], format: Format) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| crate::msg!("errors.search.exportFailed", e = e))?;
    let result = match format {
        // The byte order mark makes Excel read the accents as UTF-8.
        Format::Csv => file
            .write_all(b"\xEF\xBB\xBF")
            .and_then(|()| file.write_all(to_csv(entries).as_bytes())),
        Format::Json => file.write_all(to_json(entries).as_bytes()),
    };
    result.map_err(|e| crate::msg!("errors.search.exportFailed", e = e))
}

/// A name for a file in `dir` that is free, `scancleaner-<what>-<stamp>[ (n)].<ext>`.
pub fn free_name(
    dir: &Path,
    what: &str,
    stamp: &str,
    format: Format,
) -> Option<std::path::PathBuf> {
    (1..100)
        .map(|n| {
            let suffix = if n == 1 {
                String::new()
            } else {
                format!(" ({n})")
            };
            dir.join(format!(
                "scancleaner-{what}-{stamp}{suffix}.{}",
                format.extension()
            ))
        })
        .find(|p| !p.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Entry> {
        vec![
            Entry::new(
                "C:\\Música\\canción, ñandú.mp3".into(),
                "canción, ñandú.mp3".into(),
                10,
                Some(4096),
                1_767_225_600,
                "audio",
                false,
            ),
            Entry::new(
                "=HYPERLINK(1)".into(),
                "x".into(),
                0,
                None,
                0,
                "other",
                true,
            ),
        ]
    }

    #[test]
    fn csv_has_the_seven_columns_and_keeps_the_accents() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("a.csv");
        write_new(&path, &sample(), Format::Csv).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..3], b"\xEF\xBB\xBF");
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], HEADER);
        assert_eq!(HEADER.split(',').count(), 7);
        assert_eq!(
            lines[1],
            "\"C:\\Música\\canción, ñandú.mp3\",\"canción, ñandú.mp3\",10,4096,2026-01-01 00:00:00,audio,file"
        );
        // A cell that a spreadsheet could take for a formula is neutralised.
        assert!(lines[2].starts_with("'=HYPERLINK(1),x,0,,,other,folder"));
    }

    #[test]
    fn duplicates_add_the_group_after_the_seven_columns_and_an_unknown_size_is_empty() {
        let rows: Vec<Entry> = sample()
            .into_iter()
            .enumerate()
            .map(|(i, e)| e.in_group(i as u32 + 1))
            .collect();
        let csv = to_csv(&rows);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], format!("{HEADER},group"));
        assert!(lines[1].ends_with(",audio,file,1"));
        assert_eq!(lines[2], "'=HYPERLINK(1),x,0,,,other,folder,2");
        let json: serde_json::Value = serde_json::from_str(&to_json(&rows)).unwrap();
        assert_eq!(json[0]["group"], 1);
        assert!(json[1]["allocatedBytes"].is_null());
        // The other exports have no group at all.
        assert!(!to_csv(&sample()).lines().next().unwrap().contains("group"));
        assert!(
            serde_json::from_str::<serde_json::Value>(&to_json(&sample())).unwrap()[0]
                .get("group")
                .is_none()
        );
    }

    #[test]
    fn json_is_valid_and_stable() {
        let json = to_json(&sample());
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let first = &value[0];
        let mut keys: Vec<&str> = first
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "allocatedBytes",
                "category",
                "modifiedUtc",
                "name",
                "path",
                "sizeBytes",
                "type"
            ]
        );
        assert_eq!(first["type"], "file");
        assert_eq!(first["modifiedUtc"], "2026-01-01T00:00:00Z");
        assert_eq!(value[1]["type"], "folder");
        assert_eq!(to_json(&sample()), json);
    }

    #[test]
    fn an_existing_file_is_never_replaced() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("a.json");
        std::fs::write(&path, "mine").unwrap();
        assert!(write_new(&path, &sample(), Format::Json).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
    }

    #[test]
    fn the_format_comes_from_the_extension() {
        assert_eq!(Format::from_path(Path::new("a.CSV")), Some(Format::Csv));
        assert_eq!(Format::from_path(Path::new("a.json")), Some(Format::Json));
        assert_eq!(Format::from_path(Path::new("a.txt")), None);
        assert_eq!(Format::from_path(Path::new("a")), None);
    }
}

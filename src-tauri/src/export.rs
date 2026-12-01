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
    pub allocated_bytes: u64,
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
}

impl Entry {
    pub fn new(
        path: String,
        name: String,
        size_bytes: u64,
        allocated_bytes: u64,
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
        }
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

/// Space a file of `size` bytes takes in clusters of 4 KB. The real value is only known to the
/// index; a copy found by the duplicate finder is read from the disk, which does not say it.
pub fn estimated_allocated(size: u64) -> u64 {
    size.div_ceil(4096).saturating_mul(4096)
}

/// One node of the index as a row.
pub fn entry_of(tree: &ScanTree, id: u32) -> Entry {
    let is_folder = tree.kind_of(id) != NodeKind::File;
    Entry::new(
        tree.reconstruct_path(id).to_string_lossy().into_owned(),
        tree.node_name(id).to_string(),
        tree.logical_size[id as usize],
        tree.allocated_size[id as usize],
        tree.last_write_ts_of(id),
        &category_id(tree.type_cat_of(id)),
        is_folder,
    )
}

pub fn to_csv(entries: &[Entry]) -> String {
    let mut out = String::with_capacity(96 * entries.len() + 128);
    out.push_str(HEADER);
    out.push_str("\r\n");
    for e in entries {
        let modified = e.modified_utc.replace('T', " ").replace('Z', "");
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\r\n",
            cell(&e.path),
            cell(&e.name),
            e.size_bytes,
            e.allocated_bytes,
            modified,
            e.category,
            e.kind
        ));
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
                4096,
                1_767_225_600,
                "audio",
                false,
            ),
            Entry::new("=HYPERLINK(1)".into(), "x".into(), 0, 0, 0, "other", true),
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
        assert!(lines[2].starts_with("'=HYPERLINK(1),x,0,0,,other,folder"));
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

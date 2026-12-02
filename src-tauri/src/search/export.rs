//! Results as a CSV file the user can open in a spreadsheet.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// One line of the file.
#[derive(Debug, Clone)]
pub struct ExportRow {
    pub path: String,
    pub name: String,
    /// `file` or `folder`.
    pub kind: &'static str,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
    /// Unix seconds; 0 when unknown.
    pub modified_ts: i64,
    pub protected: bool,
}

const HEADER: &str = "path,name,type,size_on_disk_bytes,size_bytes,modified_utc,protected";

/// A cell is quoted when it needs it. One that a spreadsheet could take for a formula gets a
/// quote in front, so that opening the file never runs anything.
pub(crate) fn cell(text: &str) -> String {
    let mut s = text.to_string();
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        s.insert(0, '\'');
    }
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

pub fn to_csv(rows: &[ExportRow]) -> String {
    let mut out = String::with_capacity(64 * rows.len() + 128);
    out.push_str(HEADER);
    out.push_str("\r\n");
    for r in rows {
        let modified = if r.modified_ts > 0 {
            chrono::DateTime::from_timestamp(r.modified_ts, 0)
                .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\r\n",
            cell(&r.path),
            cell(&r.name),
            r.kind,
            r.allocated_bytes,
            r.logical_bytes,
            modified,
            r.protected
        ));
    }
    out
}

/// Writes the file in `dir` without ever replacing one that is already there.
pub fn write_csv(dir: &Path, rows: &[ExportRow], stamp: &str) -> Result<PathBuf, String> {
    let text = to_csv(rows);
    for n in 1..100 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = dir.join(format!("scancleaner-search-{stamp}{suffix}.csv"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                // The byte order mark makes Excel read the accents as UTF-8.
                return file
                    .write_all(b"\xEF\xBB\xBF")
                    .and_then(|()| file.write_all(text.as_bytes()))
                    .map(|()| path)
                    .map_err(|e| crate::msg!("errors.search.exportFailed", e = e));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(crate::msg!("errors.search.exportFailed", e = e)),
        }
    }
    Err("[[errors.search.tooManyExports]]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str) -> ExportRow {
        ExportRow {
            path: path.to_string(),
            name: "n".to_string(),
            kind: "file",
            allocated_bytes: 4096,
            logical_bytes: 10,
            modified_ts: 0,
            protected: false,
        }
    }

    #[test]
    fn cells_are_quoted_and_cannot_become_formulas() {
        let csv = to_csv(&[row(r#"C:\a,b\"x".txt"#), row("=HYPERLINK(1)")]);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], HEADER);
        assert!(lines[1].starts_with(r#""C:\a,b\""x"".txt",n,file,4096,10,,false"#));
        assert!(lines[2].starts_with("'=HYPERLINK(1),"));
    }

    #[test]
    fn the_file_never_replaces_another() {
        let dir = tempfile::TempDir::new().unwrap();
        let a = write_csv(dir.path(), &[row("C:\\a")], "2026-01-01").unwrap();
        let b = write_csv(dir.path(), &[row("C:\\b")], "2026-01-01").unwrap();
        assert_ne!(a, b);
        assert!(fs::read_to_string(&a).unwrap().contains("C:\\a"));
        assert!(fs::read_to_string(&b).unwrap().contains("C:\\b"));
    }
}

//! The groups as a CSV file, one line per copy.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::scan::Group;
use crate::search::export::cell;

pub fn to_csv(groups: &[Group]) -> String {
    let mut out =
        String::from("group,size_bytes,wasted_bytes,path,drive,modified_utc,hard_links\r\n");
    for g in groups {
        for m in &g.members {
            let path = m.path.to_string_lossy();
            out.push_str(&format!(
                "{},{},{},{},{},{},{}\r\n",
                g.id + 1,
                g.size,
                g.wasted(),
                cell(&path),
                cell(path.get(..3).unwrap_or("")),
                chrono::DateTime::from_timestamp(unix_seconds(m.facts.modified), 0)
                    .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_default(),
                m.facts.links
            ));
        }
    }
    out
}

/// From the time of the file system (100 ns since 1601) to Unix seconds.
pub fn unix_seconds(filetime: u64) -> i64 {
    (filetime / 10_000_000) as i64 - 11_644_473_600
}

/// Writes the file in `dir` without ever replacing one that is already there.
pub fn write(dir: &Path, groups: &[Group], stamp: &str) -> Result<PathBuf, String> {
    let path = dir.join(format!("scancleaner-duplicates-{stamp}.csv"));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| {
            // The byte order mark makes Excel read the accents as UTF-8.
            f.write_all(b"\xEF\xBB\xBF")?;
            f.write_all(to_csv(groups).as_bytes())
        })
        .map(|()| path)
        .map_err(|e| crate::msg!("errors.search.exportFailed", e = e))
}

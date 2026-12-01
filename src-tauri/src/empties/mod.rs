//! Empty folders, empty files and broken links. [`scan`] reads only the index; [`links`] looks at
//! where a link points; [`disk`] checks one item again on the disk right before it is deleted.
//! Deleting is the usual cleanup pipeline: this module never removes anything.

pub mod disk;
pub mod links;
pub mod policy;
pub mod scan;

use std::path::PathBuf;

use serde::Serialize;

/// Files that are empty on purpose. The window may send its own list.
pub const DEFAULT_MARKERS: [&str; 4] = [".gitkeep", ".keep", "__init__.py", ".nomedia"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Folder,
    File,
    /// Symbolic link or junction.
    Link,
    /// `.lnk` shortcut.
    Shortcut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Empty,
    Broken,
    /// The target is on a drive that is absent, removable, remote or unreadable: not broken.
    Unavailable,
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub id: u32,
    pub path: PathBuf,
    pub kind: Kind,
    pub state: State,
    pub target: Option<String>,
    pub modified_ts: i64,
}

impl Finding {
    /// Only what is known to be empty or broken can be deleted. Symbolic links and junctions are
    /// listed but not deleted: the cleanup pipeline drops a dangling one (`exists()` follows it)
    /// and rejects a live one, and it must not change for this.
    pub fn deletable(&self) -> bool {
        self.state != State::Unavailable && self.kind != Kind::Link
    }

    pub fn category(&self) -> &'static str {
        match self.kind {
            Kind::Folder => "empty_folder",
            Kind::File => "empty_file",
            Kind::Link => "broken_link",
            Kind::Shortcut => "broken_shortcut",
        }
    }
}

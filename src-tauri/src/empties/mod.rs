//! Empty folders, empty files and broken links. [`scan`] reads only the index; [`links`] looks at
//! where a link points; [`disk`] checks one item again on the disk right before it is deleted.
//! Deleting is the usual cleanup pipeline: this module never removes anything.

pub mod disk;
pub mod links;
#[cfg(feature = "gui")]
pub mod one_by_one;
pub mod policy;
pub mod scan;
pub mod unlink;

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
    /// Only what is known to be empty or broken can be deleted. A broken symbolic link or
    /// junction is removed by [`unlink`], never by the usual pipeline (`exists()` follows it).
    pub fn deletable(&self) -> bool {
        self.state != State::Unavailable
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

/// A name Windows reads as another one when it is not written with the `\?\` prefix: it ends in
/// a dot or a space, is a reserved device name (with or without extension) or has a character a
/// name cannot have. Anything with such a component is neither offered nor planned.
pub fn odd_name(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
    {
        return true;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |p: &str| {
        stem.strip_prefix(p).is_some_and(|n| {
            matches!(
                n,
                "1" | "2"
                    | "3"
                    | "4"
                    | "5"
                    | "6"
                    | "7"
                    | "8"
                    | "9"
                    | "\u{b9}"
                    | "\u{b2}"
                    | "\u{b3}"
            )
        })
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
}

/// Every component of the path is an ordinary name.
pub fn plain_path(path: &std::path::Path) -> bool {
    path.components().all(|c| match c {
        std::path::Component::Normal(n) => !odd_name(&n.to_string_lossy()),
        std::path::Component::ParentDir | std::path::Component::CurDir => false,
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_link_can_be_deleted_and_one_whose_target_is_unavailable_cannot() {
        let f = |kind, state| Finding {
            id: 0,
            path: PathBuf::from(r"C:\l"),
            kind,
            state,
            target: None,
            modified_ts: 0,
        };
        assert!(f(Kind::Link, State::Broken).deletable());
        assert!(!f(Kind::Link, State::Unavailable).deletable());
        assert!(f(Kind::Shortcut, State::Broken).deletable());
    }

    #[test]
    fn names_windows_would_read_as_another_are_odd() {
        for n in [
            "a.", "a ", "CON", "nul.txt", "Com1", "lpt9.log", "a/b", "x:y", "q*",
        ] {
            assert!(odd_name(n), "{n}");
        }
        for n in [
            "a", "a.b", "console", "com10", "COM0", ".gitkeep", "my file",
        ] {
            assert!(!odd_name(n), "{n}");
        }
    }

    #[test]
    fn a_path_is_plain_only_if_every_component_is() {
        assert!(plain_path(std::path::Path::new(
            r"C:\Users\me\Docs\a b.txt"
        )));
        assert!(!plain_path(std::path::Path::new(
            r"C:\Users\me\Docs.\a.txt"
        )));
        assert!(!plain_path(std::path::Path::new(r"C:\Users\me\aux\a.txt")));
        assert!(!plain_path(std::path::Path::new(r"C:\Users\me\..\a.txt")));
    }
}

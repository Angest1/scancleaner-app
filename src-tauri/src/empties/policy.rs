//! Where nothing is offered: the roots themselves, AppData, Windows, the program folders and what
//! the protection list covers.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use windows::core::{GUID, PWSTR};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_RoamingAppData, FOLDERID_Videos,
    SHGetKnownFolderPath, KF_FLAG_DEFAULT,
};

use crate::cleaner::guardrails::normalize_lexical_lower;
use crate::duplicates::files::{inside, is_system_place};
use crate::protection::ProtectionEngine;

/// A Known Folder by its ID, wherever it is (a redirected one too). Nothing is read from it.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is ours to free once it has been copied.
    unsafe {
        let ptr: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.as_ptr().cast()));
        s.map(PathBuf::from)
    }
}

/// The folders of the user that are looked in.
pub fn user_roots() -> Vec<PathBuf> {
    [
        &FOLDERID_Documents,
        &FOLDERID_Desktop,
        &FOLDERID_Downloads,
        &FOLDERID_Pictures,
        &FOLDERID_Videos,
        &FOLDERID_Music,
    ]
    .into_iter()
    .filter_map(known_folder)
    .collect()
}

pub struct Policy {
    /// Folders that are never offered themselves: the roots and the profile.
    roots: HashSet<String>,
    /// Folders in which nothing is offered.
    excluded: Vec<String>,
    engine: Option<ProtectionEngine>,
    system_places: bool,
}

impl Policy {
    /// The policy of a real scan of `roots` (the user folders and the project roots).
    pub fn system(roots: &[PathBuf]) -> Self {
        let mut keep: Vec<PathBuf> = roots.to_vec();
        keep.extend(known_folder(&FOLDERID_Profile));
        let mut excluded: Vec<PathBuf> = [&FOLDERID_RoamingAppData, &FOLDERID_LocalAppData]
            .into_iter()
            .filter_map(known_folder)
            .collect();
        excluded.extend(known_folder(&FOLDERID_Profile).map(|p| p.join("AppData")));
        let mut policy = Self::with(&keep, &excluded, Some(ProtectionEngine::load_default()));
        policy.system_places = true;
        policy
    }

    /// An explicit policy. Without an engine nothing is protected; without `system_places` neither
    /// Windows nor the program folders are excluded.
    pub fn with(roots: &[PathBuf], excluded: &[PathBuf], engine: Option<ProtectionEngine>) -> Self {
        Self {
            roots: roots.iter().map(|p| normalize_lexical_lower(p)).collect(),
            excluded: excluded
                .iter()
                .map(|p| normalize_lexical_lower(p))
                .collect(),
            engine,
            system_places: false,
        }
    }

    pub fn is_root(&self, norm_lower: &str) -> bool {
        self.roots.contains(norm_lower.trim_end_matches('\\'))
    }

    /// Inside (or being) a place where nothing is offered.
    pub fn is_excluded(&self, norm_lower: &str) -> bool {
        (self.system_places && is_system_place(norm_lower))
            || self.excluded.iter().any(|b| inside(norm_lower, b))
    }

    /// Protected itself or because of something protected inside it.
    pub fn is_protected(&self, path: &Path) -> bool {
        self.engine
            .as_ref()
            .is_some_and(|e| e.is_protected_for_ui(path).protected)
    }

    /// A folder that must not be offered, nor count as empty for the one that contains it.
    pub fn blocks_folder(&self, path: &Path, norm_lower: &str) -> bool {
        self.is_root(norm_lower) || self.is_excluded(norm_lower) || self.is_protected(path)
    }
}

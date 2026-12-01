//! The protection check of the search rows: the rules of `ProtectionEngine::is_protected_for_ui`
//! with the pattern of each entry resolved once per request, to ask about many paths in a row
//! without resolving every pattern for each one. Nothing here is used by the deletion layers, and
//! `is_protected_for_ui` itself is untouched: the tests compare the two.

use std::path::Path;

use super::{
    glob_matches_path, normalize_lexical_lower, resolve_entry_pattern_norm, strip_drive_prefix,
    ProtectedEntry, ProtectionEngine, ProtectionResult, ProtectionType,
};

type Resolved<'a> = Vec<(&'a ProtectedEntry, Option<String>)>;

pub struct UiProtection<'a> {
    user: Resolved<'a>,
    critical: Resolved<'a>,
    sys_exception_prefixes: Vec<String>,
}

impl ProtectionEngine {
    /// The UI rules with their patterns resolved once, for many paths in a row.
    pub fn compile_ui(&self) -> UiProtection<'_> {
        UiProtection::new(self)
    }
}

/// Same comparison as `entry_matches_normalized`, with the pattern already resolved (`resolved`
/// is only read for the entries that name one path).
fn entry_matches_resolved(
    entry: &ProtectedEntry,
    resolved: Option<&str>,
    norm_lower: &str,
) -> bool {
    match entry.tipo {
        ProtectionType::Archivo => {
            if entry.todas_las_unidades {
                let rel_pat = entry
                    .patron
                    .trim()
                    .trim_start_matches(['\\', '/'])
                    .replace('/', "\\")
                    .to_ascii_lowercase();
                if let Some(rel_target) = strip_drive_prefix(norm_lower) {
                    return rel_target == rel_pat;
                }
                false
            } else {
                let Some(pat_norm) = resolved else {
                    return false;
                };
                norm_lower == pat_norm
            }
        }
        ProtectionType::CarpetaRecursiva => {
            if entry.todas_las_unidades {
                let rel_pat = entry
                    .patron
                    .trim()
                    .trim_matches(['\\', '/'])
                    .replace('/', "\\")
                    .to_ascii_lowercase();
                if let Some(rel_target) = strip_drive_prefix(norm_lower) {
                    return rel_target == rel_pat
                        || rel_target.starts_with(&format!(r"{rel_pat}\"));
                }
                false
            } else {
                let Some(pat_norm) = resolved else {
                    return false;
                };
                let pat_clean = pat_norm.trim_end_matches('\\');
                norm_lower == pat_clean || norm_lower.starts_with(&format!(r"{pat_clean}\"))
            }
        }
        ProtectionType::Glob => glob_matches_path(&entry.patron, norm_lower),
    }
}

impl<'a> UiProtection<'a> {
    fn new(engine: &'a ProtectionEngine) -> Self {
        let resolve = |entries: &'a [ProtectedEntry]| -> Resolved<'a> {
            entries
                .iter()
                .map(|e| {
                    let resolved = if e.tipo != ProtectionType::Glob && !e.todas_las_unidades {
                        resolve_entry_pattern_norm(&e.patron)
                    } else {
                        None
                    };
                    (e, resolved)
                })
                .collect()
        };
        Self {
            user: resolve(&engine.user_entries),
            critical: resolve(&engine.critical_entries),
            sys_exception_prefixes: engine
                .system_exceptions
                .iter()
                .map(|exc| format!(r"{}\", exc.base_dir_norm.trim_end_matches('\\')))
                .collect(),
        }
    }

    fn first(
        entries: &Resolved<'a>,
        norm_lower: &str,
        globs_only: bool,
    ) -> Option<&'a ProtectedEntry> {
        entries
            .iter()
            .find(|(e, r)| {
                (!globs_only || e.tipo == ProtectionType::Glob)
                    && entry_matches_resolved(e, r.as_deref(), norm_lower)
            })
            .map(|(e, _)| *e)
    }

    fn concrete_descendant(
        entries: &Resolved<'a>,
        dir_norm_lower: &str,
    ) -> Option<&'a ProtectedEntry> {
        let dir_prefix = if dir_norm_lower.ends_with('\\') {
            dir_norm_lower.to_string()
        } else {
            format!(r"{dir_norm_lower}\")
        };
        for (entry, resolved) in entries {
            if entry.tipo == ProtectionType::Glob {
                continue;
            }
            if entry.todas_las_unidades {
                if dir_norm_lower.len() == 3 && dir_norm_lower.ends_with(r":\") {
                    return Some(entry);
                }
                continue;
            }
            let Some(entry_norm) = resolved else {
                continue;
            };
            if entry_norm.starts_with(&dir_prefix) {
                return Some(entry);
            }
        }
        None
    }

    pub fn check(&self, path: &Path) -> ProtectionResult {
        let form = normalize_lexical_lower(path);

        if let Some(entry) = Self::first(&self.user, &form, false) {
            return ProtectionResult::blocked(
                entry.clone(),
                crate::msg!("guard.userProtected", reason = entry.motivo),
            );
        }

        let inside_sys_exception = self
            .sys_exception_prefixes
            .iter()
            .any(|p| form.starts_with(p.as_str()));

        if !inside_sys_exception {
            if let Some(entry) = Self::first(&self.critical, &form, false) {
                return ProtectionResult::blocked(
                    entry.clone(),
                    crate::msg!("guard.criticalPath", reason = entry.motivo),
                );
            }
        } else if let Some(entry) = Self::first(&self.critical, &form, true) {
            return ProtectionResult::blocked(
                entry.clone(),
                crate::msg!("guard.criticalPattern", reason = entry.motivo),
            );
        }

        if let Some(entry) = Self::concrete_descendant(&self.user, &form) {
            return ProtectionResult::blocked(
                entry.clone(),
                crate::msg!(
                    "guard.containsUser",
                    pattern = entry.patron,
                    reason = entry.motivo
                ),
            );
        }
        if !inside_sys_exception {
            if let Some(entry) = Self::concrete_descendant(&self.critical, &form) {
                return ProtectionResult::blocked(
                    entry.clone(),
                    crate::msg!(
                        "guard.containsCritical",
                        pattern = entry.patron,
                        reason = entry.motivo
                    ),
                );
            }
        }

        ProtectionResult::allowed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protection::ProtectionOrigin;
    use std::path::PathBuf;

    fn user(id: &str, patron: &str, tipo: ProtectionType, all: bool) -> ProtectedEntry {
        ProtectedEntry {
            id: id.to_string(),
            patron: patron.to_string(),
            tipo,
            origen: ProtectionOrigin::Usuario,
            motivo: "test".to_string(),
            todas_las_unidades: all,
        }
    }

    fn same(engine: &ProtectionEngine, ui: &UiProtection, path: &Path) -> bool {
        let want = engine.is_protected_for_ui(path);
        let got = ui.check(path);
        assert_eq!(got.protected, want.protected, "{path:?}");
        assert_eq!(
            got.entry.as_ref().map(|e| e.id.clone()),
            want.entry.as_ref().map(|e| e.id.clone()),
            "{path:?}"
        );
        assert_eq!(got.reason, want.reason, "{path:?}");
        want.protected
    }

    /// A path inside the entry and one more level down, to try as they are.
    fn probes(entry: &ProtectedEntry) -> Vec<PathBuf> {
        let base = if entry.tipo == ProtectionType::Glob {
            let leaf = entry
                .patron
                .trim()
                .replace('/', "\\")
                .replace(['*', '?'], "x");
            PathBuf::from(r"C:\proj").join(leaf.trim_start_matches(r"xx\"))
        } else if entry.todas_las_unidades {
            PathBuf::from(r"D:\").join(entry.patron.trim_matches(['\\', '/']))
        } else {
            match resolve_entry_pattern_norm(&entry.patron) {
                Some(p) => PathBuf::from(p),
                None => return Vec::new(),
            }
        };
        vec![base.join("child.txt"), base]
    }

    #[test]
    fn the_compiled_check_answers_as_is_protected_for_ui() {
        let mut engine =
            ProtectionEngine::load_with_user_file(Path::new(r"Z:\no-such\protection.json"));
        engine.user_entries = vec![
            user(
                "u-dir",
                r"C:\Users\Test\Docs",
                ProtectionType::CarpetaRecursiva,
                false,
            ),
            user(
                "u-file",
                r"C:\Data\keep.txt",
                ProtectionType::Archivo,
                false,
            ),
            user("u-glob", r"**\.git", ProtectionType::Glob, false),
            user("u-all", r"Secrets", ProtectionType::CarpetaRecursiva, true),
            user(
                "u-env",
                r"%TEMP%\mine",
                ProtectionType::CarpetaRecursiva,
                false,
            ),
        ];
        let ui = engine.compile_ui();
        let mut paths: Vec<PathBuf> = [
            r"C:\Users\Test\Docs",
            r"C:\Users\Test\Docs\a\b.txt",
            r"C:\USERS\TEST\DOCS\A\B.TXT",
            r"C:/Users/Test/Docs/a/b.txt",
            r"C:\Users\Test",
            r"C:\Users",
            r"C:\",
            r"D:\",
            r"D:\Secrets\x.txt",
            r"E:\Secrets",
            r"C:\Data\keep.txt",
            r"C:\Data\other.txt",
            r"C:\Data",
            r"C:\proj\.git\config",
            r"C:\proj\src\main.rs",
            r"C:\Windows",
            r"C:\WINDOWS\System32\config\SAM",
            r"C:\Windows\Temp\x.tmp",
            r"C:\Windows\Temp\.git\x",
            r"C:\Program Files",
            r"C:\PROGRA~1\app\x.dll",
            r"C:\PROGRA~2\app",
            r"C:\Users\TEST~1\Docs\a.txt",
            r"C:\WINDOW~1\System32",
            r"D:\other\file.txt",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        for e in engine
            .user_entries
            .iter()
            .chain(engine.critical_entries.iter())
        {
            paths.extend(probes(e));
        }
        let protected = paths.iter().filter(|p| same(&engine, &ui, p)).count();
        assert!(protected > 5 && protected < paths.len());
        assert!(
            engine.critical_entries.len() > 10 && paths.len() > 2 * engine.critical_entries.len()
        );
    }
}

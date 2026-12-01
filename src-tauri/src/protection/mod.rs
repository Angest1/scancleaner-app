use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetLongPathNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_MULTI_SZ,
    REG_SZ, REG_VALUE_TYPE,
};

use crate::cleaner::guardrails::{is_reparse_point, normalize_lexical_lower};
use crate::dev_cleaner::blacklist::matches_simple_glob;
use crate::dev_cleaner::resolver::expand_env_vars;
use crate::scanner::model::ScanTree;
use crate::storage::app_data_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtectionType {
    Archivo,
    CarpetaRecursiva,
    Glob,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtectionOrigin {
    #[serde(rename = "crítica")]
    Critica,
    Usuario,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedEntry {
    pub id: String,
    pub patron: String,
    pub tipo: ProtectionType,
    pub origen: ProtectionOrigin,
    pub motivo: String,
    pub todas_las_unidades: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionResult {
    pub protected: bool,
    pub entry: Option<ProtectedEntry>,
    pub reason: Option<String>,
}

impl ProtectionResult {
    pub fn allowed() -> Self {
        Self {
            protected: false,
            entry: None,
            reason: None,
        }
    }

    pub fn blocked(entry: ProtectedEntry, reason: String) -> Self {
        Self {
            protected: true,
            entry: Some(entry),
            reason: Some(reason),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemException {
    pub id: String,
    pub base_dir_norm: String,
    pub description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserProtectionFile {
    #[serde(default)]
    entries: Vec<ProtectedEntry>,
}

pub fn user_protection_config_path() -> PathBuf {
    app_data_dir().join("protected-paths.json")
}

/// Immutable factory critical entries + runtime paging files from Registry.
pub fn factory_critical_entries() -> Vec<ProtectedEntry> {
    let mut entries = vec![
        // Files across all drives
        ProtectedEntry {
            id: "crit-pagefile".to_string(),
            patron: "pagefile.sys".to_string(),
            tipo: ProtectionType::Archivo,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.pagefile]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-swapfile".to_string(),
            patron: "swapfile.sys".to_string(),
            tipo: ProtectionType::Archivo,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.swapfile]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-hiberfil".to_string(),
            patron: "hiberfil.sys".to_string(),
            tipo: ProtectionType::Archivo,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.hiberfil]]".to_string(),
            todas_las_unidades: true,
        },
        // System folders
        ProtectedEntry {
            id: "crit-windows".to_string(),
            patron: "%SystemRoot%".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.windows]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-program-files".to_string(),
            patron: "%ProgramFiles%".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.programFiles]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-program-files-x86".to_string(),
            patron: "%ProgramFiles(x86)%".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.programFilesX86]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-programdata".to_string(),
            patron: "%ProgramData%".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.programData]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-svi".to_string(),
            patron: "System Volume Information".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.systemVolumeInformation]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-recycle-bin".to_string(),
            patron: "$Recycle.Bin".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.recycleBin]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-recovery".to_string(),
            patron: "Recovery".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.recovery]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-boot".to_string(),
            patron: "Boot".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.boot]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-winreagent".to_string(),
            patron: "$WinREAgent".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.winreAgent]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-windows-old".to_string(),
            patron: "Windows.old".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.windowsOld]]".to_string(),
            todas_las_unidades: true,
        },
        ProtectedEntry {
            id: "crit-windows-bt".to_string(),
            patron: "$Windows.~BT".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.windowsUpdate]]".to_string(),
            todas_las_unidades: true,
        },
        // Boot files on system drive root
        ProtectedEntry {
            id: "crit-bootmgr".to_string(),
            patron: "%SystemDrive%\\bootmgr".to_string(),
            tipo: ProtectionType::Archivo,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.bootmgr]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-bootnxt".to_string(),
            patron: "%SystemDrive%\\BOOTNXT".to_string(),
            tipo: ProtectionType::Archivo,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.bootFile]]".to_string(),
            todas_las_unidades: false,
        },
        // User sensitive data
        ProtectedEntry {
            id: "crit-user-ssh".to_string(),
            patron: "%USERPROFILE%\\.ssh".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.ssh]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-user-gnupg".to_string(),
            patron: "%USERPROFILE%\\.gnupg".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.gpg]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-roaming-credentials".to_string(),
            patron: "%APPDATA%\\Microsoft\\Credentials".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.credentialsRoaming]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-local-credentials".to_string(),
            patron: "%LOCALAPPDATA%\\Microsoft\\Credentials".to_string(),
            tipo: ProtectionType::CarpetaRecursiva,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.credentialsLocal]]".to_string(),
            todas_las_unidades: false,
        },
        // Glob patterns
        ProtectedEntry {
            id: "crit-glob-git".to_string(),
            patron: r"**\.git".to_string(),
            tipo: ProtectionType::Glob,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.git]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-glob-env".to_string(),
            patron: r"**\.env*".to_string(),
            tipo: ProtectionType::Glob,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.env]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-glob-jks".to_string(),
            patron: r"**\*.jks".to_string(),
            tipo: ProtectionType::Glob,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.jks]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-glob-keystore".to_string(),
            patron: r"**\*.keystore".to_string(),
            tipo: ProtectionType::Glob,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.keystore]]".to_string(),
            todas_las_unidades: false,
        },
        ProtectedEntry {
            id: "crit-glob-local-properties".to_string(),
            patron: r"**\local.properties".to_string(),
            tipo: ProtectionType::Glob,
            origen: ProtectionOrigin::Critica,
            motivo: "[[protection.critical.localProperties]]".to_string(),
            todas_las_unidades: false,
        },
    ];

    // Append runtime paging files read from Registry
    for (idx, pf) in read_registry_paging_files().into_iter().enumerate() {
        let already = entries
            .iter()
            .any(|e| e.patron.eq_ignore_ascii_case(&pf.0) && e.todas_las_unidades == pf.1);
        if !already {
            entries.push(ProtectedEntry {
                id: format!("crit-reg-pagefile-{idx}"),
                patron: pf.0,
                tipo: ProtectionType::Archivo,
                origen: ProtectionOrigin::Critica,
                motivo: "[[protection.critical.pagingRegistry]]".to_string(),
                todas_las_unidades: pf.1,
            });
        }
    }

    entries
}

/// Reads `PagingFiles` and `ExistingPageFiles` from
/// `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management`.
/// Returns `(path_or_rel_name, todas_las_unidades)`.
pub fn read_registry_paging_files() -> Vec<(String, bool)> {
    let mut results = Vec::new();
    let subkey: Vec<u16> = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\0"
        .encode_utf16()
        .collect();
    let mut hkey = HKEY::default();
    let open_res = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if open_res.is_err() {
        return results;
    }

    for value_name in ["PagingFiles", "ExistingPageFiles"] {
        for raw_entry in query_reg_multi_or_sz(hkey, value_name) {
            if let Some(parsed) = parse_registry_pagefile_entry(&raw_entry) {
                if !results.iter().any(|(p, all): &(String, bool)| {
                    p.eq_ignore_ascii_case(&parsed.0) && *all == parsed.1
                }) {
                    results.push(parsed);
                }
            }
        }
    }

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    results
}

pub fn parse_registry_pagefile_entry(raw: &str) -> Option<(String, bool)> {
    let first_token = raw.split_whitespace().next()?.trim();
    if first_token.is_empty() {
        return None;
    }
    let stripped = first_token
        .strip_prefix(r"\??\")
        .or_else(|| first_token.strip_prefix(r"\\?\"))
        .unwrap_or(first_token);

    if let Some(rel) = stripped.strip_prefix(r"?:\") {
        if !rel.is_empty() {
            return Some((rel.to_string(), true));
        }
    }
    Some((stripped.to_string(), false))
}

fn query_reg_multi_or_sz(hkey: HKEY, name: &str) -> Vec<String> {
    let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut reg_type = REG_VALUE_TYPE(0);
    let mut byte_len = 0u32;

    let size_res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut reg_type),
            None,
            Some(&mut byte_len),
        )
    };
    if size_res.is_err() || byte_len < 2 {
        return Vec::new();
    }

    let mut buf = vec![0u8; byte_len as usize];
    let read_res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr()),
            Some(&mut byte_len),
        )
    };
    if read_res.is_err() {
        return Vec::new();
    }

    let u16_slice: Vec<u16> = buf[..byte_len as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .collect();

    if reg_type == REG_MULTI_SZ {
        u16_slice
            .split(|&c| c == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    } else if reg_type == REG_SZ {
        let end = u16_slice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(u16_slice.len());
        let s = String::from_utf16_lossy(&u16_slice[..end]);
        if s.is_empty() {
            Vec::new()
        } else {
            vec![s]
        }
    } else {
        Vec::new()
    }
}

/// Code-only bounded system exceptions (never editable by the user).
/// User entries ALWAYS take precedence over these exceptions.
pub fn factory_system_exceptions() -> Vec<SystemException> {
    let mut out = Vec::new();
    let templates = [
        (
            "exc-win-temp",
            r"%SystemRoot%\Temp",
            "[[protection.exception.windowsTemp]]",
        ),
        (
            "exc-wer-archive",
            r"%ProgramData%\Microsoft\Windows\WER\ReportArchive",
            "[[protection.exception.werArchive]]",
        ),
        (
            "exc-wer-queue",
            r"%ProgramData%\Microsoft\Windows\WER\ReportQueue",
            "[[protection.exception.werQueue]]",
        ),
        (
            "exc-wer-temp",
            r"%ProgramData%\Microsoft\Windows\WER\Temp",
            "[[protection.exception.werTemp]]",
        ),
    ];
    for (id, tmpl, desc) in templates {
        if let Some(p) = expand_env_vars(tmpl) {
            out.push(SystemException {
                id: id.to_string(),
                base_dir_norm: normalize_for_match_raw(&p),
                description: desc.to_string(),
            });
        }
    }
    out
}

/// Converts a Windows 8.3 short path to its long path name if the path exists on disk.
pub fn to_long_path_if_exists(path: &Path) -> PathBuf {
    let s = path.as_os_str().to_string_lossy();
    if s.is_empty() {
        return path.to_path_buf();
    }
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let needed = unsafe { GetLongPathNameW(PCWSTR(wide.as_ptr()), None) };
    if needed == 0 {
        return path.to_path_buf();
    }
    let mut buf = vec![0u16; needed as usize];
    let written = unsafe { GetLongPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buf)) };
    if written == 0 || (written as usize) >= buf.len() {
        return path.to_path_buf();
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..written as usize]))
}

/// Normalizes a path string: expands `%VAR%`, strips `\??\` / `\\?\`, resolves `.` and `..`,
/// lowercases, removes trailing backslash (except `x:\`), and resolves 8.3 short names when present.
pub fn normalize_for_match_raw(path: &Path) -> String {
    let raw_str = path.to_string_lossy();
    let expanded = if raw_str.contains('%') {
        expand_env_vars(&raw_str).unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let s = expanded.to_string_lossy();
    let stripped = s.strip_prefix(r"\??\").unwrap_or(&s);
    let long_p = to_long_path_if_exists(Path::new(stripped));
    normalize_lexical_lower(&long_p)
}

/// Returns both the original normalized path AND the resolved canonical path (following junctions/symlinks)
/// so a path can never bypass the blacklist through a junction or symlink.
pub fn candidate_normalized_forms(path: &Path) -> Vec<String> {
    let orig = normalize_for_match_raw(path);
    let mut forms = vec![orig.clone()];

    // Resolve via canonicalize (follows junctions & symlinks)
    let raw_str = path.to_string_lossy();
    let expanded = if raw_str.contains('%') {
        expand_env_vars(&raw_str).unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    if let Ok(canon) = fs::canonicalize(&expanded) {
        let long_c = to_long_path_if_exists(&canon);
        let norm_c = normalize_lexical_lower(&long_c);
        if !norm_c.is_empty() && norm_c != orig {
            forms.push(norm_c);
        }
    }
    forms
}

#[derive(Debug, Clone)]
pub struct ProtectionEngine {
    pub critical_entries: Vec<ProtectedEntry>,
    pub user_entries: Vec<ProtectedEntry>,
    pub system_exceptions: Vec<SystemException>,
}

impl ProtectionEngine {
    pub fn load_default() -> Self {
        Self::load_with_user_file(&user_protection_config_path())
    }

    pub fn load_with_user_file(user_file: &Path) -> Self {
        static CACHED_CRITICAL: OnceLock<Vec<ProtectedEntry>> = OnceLock::new();
        static CACHED_EXCEPTIONS: OnceLock<Vec<SystemException>> = OnceLock::new();

        let critical_entries = CACHED_CRITICAL
            .get_or_init(factory_critical_entries)
            .clone();
        let system_exceptions = CACHED_EXCEPTIONS
            .get_or_init(factory_system_exceptions)
            .clone();
        let critical_ids: HashSet<String> = critical_entries
            .iter()
            .map(|e| e.id.to_ascii_lowercase())
            .collect();

        let user_entries = if user_file.exists() {
            fs::read_to_string(user_file)
                .ok()
                .and_then(|s| serde_json::from_str::<UserProtectionFile>(&s).ok())
                .map(|f| {
                    // Strictly ignore any attempt to override/inject critical entries in user config
                    f.entries
                        .into_iter()
                        .filter(|e| {
                            e.origen == ProtectionOrigin::Usuario
                                && !critical_ids.contains(&e.id.to_ascii_lowercase())
                                && !e.patron.trim().is_empty()
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        Self {
            critical_entries,
            user_entries,
            system_exceptions,
        }
    }

    pub fn save_user_entries(&self, user_file: &Path) -> Result<(), String> {
        if let Some(parent) = user_file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let only_user: Vec<ProtectedEntry> = self
            .user_entries
            .iter()
            .filter(|e| e.origen == ProtectionOrigin::Usuario)
            .cloned()
            .collect();
        let data = UserProtectionFile { entries: only_user };
        let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        fs::write(user_file, json).map_err(|e| e.to_string())
    }

    pub fn all_entries(&self) -> Vec<ProtectedEntry> {
        let mut all = self.critical_entries.clone();
        all.extend(self.user_entries.clone());
        all
    }

    /// Fast, non-I/O protection check for UI rendering (Treemap / TopEntriesTable).
    /// Evaluates exact/recursive/glob/concrete-descendant rules purely lexically so rendering
    /// hundreds of rows never blocks the UI thread with disk walks or `canonicalize()`.
    /// Deletion layers ALWAYS use the full `is_protected()` check (including 8.3, junctions,
    /// and recursive descendant scanning).
    pub fn is_protected_for_ui(&self, path: &Path) -> ProtectionResult {
        self.compile_ui().check(path)
    }

    /// The rules of `is_protected_for_ui` with their patterns resolved once, to ask about many
    /// paths in a row (a page of a search) without resolving every pattern for each one.
    pub fn compile_ui(&self) -> UiProtection<'_> {
        UiProtection::new(self)
    }

    /// Central protection check following strict precedence:
    /// 1. `usuario` entry (always blocks, even over a system exception)
    /// 2. `SystemException` (bounded code-only exception inside a critical root)
    /// 3. `crítica` entry
    ///
    /// Also blocks if deleting a directory would delete a protected descendant.
    pub fn is_protected(&self, path: &Path) -> ProtectionResult {
        let forms = candidate_normalized_forms(path);

        // 1. Check user entries first (highest precedence — overrides system exceptions)
        for form in &forms {
            if let Some(entry) = self.match_entries(form, &self.user_entries) {
                return ProtectionResult::blocked(
                    entry.clone(),
                    crate::msg!("guard.userProtected", reason = entry.motivo),
                );
            }
        }

        // 2. Check bounded system exceptions (e.g. C:\Windows\Temp\*).
        // If ALL forms fall strictly inside a system exception (not the exception root itself
        // unless allowed, actually children inside exception dir), skip critical root match,
        // while STILL checking glob/descendant protections below!
        let inside_sys_exception = forms.iter().all(|f| self.matches_system_exception(f));

        // 3. Check critical entries
        if !inside_sys_exception {
            for form in &forms {
                if let Some(entry) = self.match_entries(form, &self.critical_entries) {
                    return ProtectionResult::blocked(
                        entry.clone(),
                        crate::msg!("guard.criticalPath", reason = entry.motivo),
                    );
                }
            }
        } else {
            // Even inside a system exception (like C:\Windows\Temp), still block critical globs
            // such as `.git`, `.env*`, `*.jks`, `*.keystore` if someone placed them there.
            for form in &forms {
                if let Some(entry) = self.match_glob_entries(form, &self.critical_entries) {
                    return ProtectionResult::blocked(
                        entry.clone(),
                        crate::msg!("guard.criticalPattern", reason = entry.motivo),
                    );
                }
            }
        }

        // 4. Containment check: would deleting `path` delete a protected entry inside it?
        for form in &forms {
            if let Some(entry) = self.find_protected_concrete_descendant(form, &self.user_entries) {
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
                if let Some(entry) =
                    self.find_protected_concrete_descendant(form, &self.critical_entries)
                {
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
        }

        // 5. If target is an existing directory, scan bounded for protected glob descendants (e.g. `.git`, `.env`)
        if path.is_dir() && !is_reparse_point(path) {
            if let Some((entry, found_path)) = self.find_protected_glob_in_dir(path) {
                return ProtectionResult::blocked(
                    entry.clone(),
                    crate::msg!(
                        "guard.containsItem",
                        path = found_path.display(),
                        pattern = entry.patron,
                        reason = entry.motivo
                    ),
                );
            }
        }

        ProtectionResult::allowed()
    }

    fn matches_system_exception(&self, norm_lower: &str) -> bool {
        for exc in &self.system_exceptions {
            let prefix = format!(r"{}\", exc.base_dir_norm.trim_end_matches('\\'));
            if norm_lower.starts_with(&prefix) {
                return true;
            }
        }
        false
    }

    fn match_entries<'a>(
        &self,
        norm_lower: &str,
        entries: &'a [ProtectedEntry],
    ) -> Option<&'a ProtectedEntry> {
        entries
            .iter()
            .find(|entry| entry_matches_normalized(entry, norm_lower))
    }

    fn match_glob_entries<'a>(
        &self,
        norm_lower: &str,
        entries: &'a [ProtectedEntry],
    ) -> Option<&'a ProtectedEntry> {
        entries.iter().find(|entry| {
            entry.tipo == ProtectionType::Glob && entry_matches_normalized(entry, norm_lower)
        })
    }

    fn find_protected_concrete_descendant<'a>(
        &self,
        dir_norm_lower: &str,
        entries: &'a [ProtectedEntry],
    ) -> Option<&'a ProtectedEntry> {
        let dir_prefix = if dir_norm_lower.ends_with('\\') {
            dir_norm_lower.to_string()
        } else {
            format!(r"{dir_norm_lower}\")
        };

        for entry in entries {
            if entry.tipo == ProtectionType::Glob {
                continue;
            }
            if entry.todas_las_unidades {
                // If dir is a drive root like `d:\`, it contains `d:\<patron>`
                if dir_norm_lower.len() == 3 && dir_norm_lower.ends_with(r":\") {
                    return Some(entry);
                }
                continue;
            }
            let Some(entry_norm) = resolve_entry_pattern_norm(&entry.patron) else {
                continue;
            };
            if entry_norm.starts_with(&dir_prefix) {
                return Some(entry);
            }
        }
        None
    }

    fn find_protected_glob_in_dir(&self, root_dir: &Path) -> Option<(ProtectedEntry, PathBuf)> {
        let mut glob_entries: Vec<(&ProtectedEntry, String, bool)> = self
            .user_entries
            .iter()
            .chain(self.critical_entries.iter())
            .filter(|e| e.tipo == ProtectionType::Glob)
            .map(|e| {
                let pat = e.patron.trim().replace('/', "\\").to_ascii_lowercase();
                let has_sep = pat.contains('\\');
                (e, pat, has_sep)
            })
            .collect();
        if glob_entries.is_empty() {
            return None;
        }
        // Keep user globs before critical globs
        glob_entries.sort_by_key(|(e, _, _)| {
            if e.origen == ProtectionOrigin::Usuario {
                0
            } else {
                1
            }
        });

        let mut stack = vec![(root_dir.to_path_buf(), 0usize)];
        let mut visited = 0usize;
        const MAX_DEPTH: usize = 6;
        const MAX_VISITED: usize = 5_000;

        while let Some((dir, depth)) = stack.pop() {
            if depth > MAX_DEPTH || visited >= MAX_VISITED {
                continue;
            }
            // Zero-stat Win32 directory enumeration (`FindFirstFileExW` + `FIND_FIRST_EX_LARGE_FETCH`)
            let Ok(entries) = crate::scanner::fallback_walk::read_dir_win32(&dir) else {
                continue;
            };
            for entry in entries {
                visited += 1;
                if visited >= MAX_VISITED {
                    break;
                }
                let leaf_low = entry.name.to_ascii_lowercase();
                for (rule, pat, has_sep) in &glob_entries {
                    let matched = if !*has_sep {
                        matches_simple_glob(pat, &leaf_low)
                    } else {
                        let p = dir.join(&entry.name);
                        let norm = normalize_lexical_lower(&p);
                        entry_matches_normalized(rule, &norm)
                    };
                    if matched {
                        return Some(((*rule).clone(), dir.join(&entry.name)));
                    }
                }
                if entry.is_dir && !entry.is_reparse && depth < MAX_DEPTH {
                    stack.push((dir.join(&entry.name), depth + 1));
                }
            }
        }
        None
    }

    /// Precompiles all protection rules once (expanding all `%ENV%` paths upfront) so tree
    /// finalization can tag millions of nodes in < 100ms with zero heap allocations per node.
    pub fn compile_fast_matcher(&self) -> CompiledFastProtection {
        CompiledFastProtection::from_engine(self)
    }

    /// Counts how many nodes in the active `ScanTree` would match a candidate entry.
    pub fn preview_matches_in_tree(tree: &ScanTree, entry: &ProtectedEntry) -> usize {
        let mut count = 0usize;
        for idx in 1..tree.len() {
            let nid = idx as u32;
            let flags = tree.flags_of(nid);
            if flags.contains(crate::scanner::model::NodeFlags::TOMBSTONE)
                || flags.contains(crate::scanner::model::NodeFlags::OPTIMISTIC_HIDDEN)
            {
                continue;
            }
            let p = tree.reconstruct_path(nid);
            let norm = normalize_lexical_lower(&p);
            if entry_matches_normalized(entry, &norm) {
                count += 1;
            }
        }
        count
    }
}

/// Precompiled zero-allocation lexical protection matcher used during single-pass `ScanTree`
/// finalization (millions of nodes). Execution layers still call full `ProtectionEngine::is_protected()`.
#[derive(Clone, Default)]
pub struct CompiledFastProtection {
    user_exact_files: Vec<String>,
    user_dir_prefixes: Vec<String>,
    user_all_drive_rel_files: Vec<String>,
    user_all_drive_rel_dirs: Vec<String>,
    user_leaf_globs: Vec<String>,
    sys_exception_prefixes: Vec<String>,
    crit_exact_files: Vec<String>,
    crit_dir_prefixes: Vec<String>,
    crit_all_drive_rel_files: Vec<String>,
    crit_all_drive_rel_dirs: Vec<String>,
    crit_leaf_globs: Vec<String>,
}

impl CompiledFastProtection {
    pub fn from_engine(engine: &ProtectionEngine) -> Self {
        let mut out = Self::default();
        for exc in &engine.system_exceptions {
            out.sys_exception_prefixes
                .push(format!(r"{}\", exc.base_dir_norm.trim_end_matches('\\')));
        }
        for e in &engine.user_entries {
            Self::push_entry(
                e,
                &mut out.user_exact_files,
                &mut out.user_dir_prefixes,
                &mut out.user_all_drive_rel_files,
                &mut out.user_all_drive_rel_dirs,
                &mut out.user_leaf_globs,
            );
        }
        for e in &engine.critical_entries {
            Self::push_entry(
                e,
                &mut out.crit_exact_files,
                &mut out.crit_dir_prefixes,
                &mut out.crit_all_drive_rel_files,
                &mut out.crit_all_drive_rel_dirs,
                &mut out.crit_leaf_globs,
            );
        }
        out
    }

    fn push_entry(
        entry: &ProtectedEntry,
        exact_files: &mut Vec<String>,
        dir_prefixes: &mut Vec<String>,
        rel_files: &mut Vec<String>,
        rel_dirs: &mut Vec<String>,
        leaf_globs: &mut Vec<String>,
    ) {
        match entry.tipo {
            ProtectionType::Archivo => {
                if entry.todas_las_unidades {
                    let rel = entry
                        .patron
                        .trim()
                        .trim_start_matches(['\\', '/'])
                        .replace('/', "\\")
                        .to_ascii_lowercase();
                    if !rel.is_empty() {
                        rel_files.push(rel);
                    }
                } else if let Some(n) = resolve_entry_pattern_norm(&entry.patron) {
                    exact_files.push(n);
                }
            }
            ProtectionType::CarpetaRecursiva => {
                if entry.todas_las_unidades {
                    let rel = entry
                        .patron
                        .trim()
                        .trim_matches(['\\', '/'])
                        .replace('/', "\\")
                        .to_ascii_lowercase();
                    if !rel.is_empty() {
                        rel_dirs.push(rel);
                    }
                } else if let Some(n) = resolve_entry_pattern_norm(&entry.patron) {
                    dir_prefixes.push(n.trim_end_matches('\\').to_string());
                }
            }
            ProtectionType::Glob => {
                let pat = entry.patron.trim().replace('/', "\\").to_ascii_lowercase();
                if !pat.is_empty() && !pat.contains('\\') {
                    leaf_globs.push(pat);
                }
            }
        }
    }

    #[inline]
    fn matches_dir_prefix(norm_lower: &str, base: &str) -> bool {
        norm_lower == base
            || (norm_lower.starts_with(base)
                && norm_lower.as_bytes().get(base.len()) == Some(&b'\\'))
    }

    #[inline]
    pub fn is_protected_lower(&self, norm_lower: &str, leaf_lower: &str) -> bool {
        let rel = strip_drive_prefix(norm_lower);

        // 1. User entries (highest precedence)
        if self.user_exact_files.iter().any(|f| f == norm_lower)
            || self
                .user_dir_prefixes
                .iter()
                .any(|d| Self::matches_dir_prefix(norm_lower, d))
            || self
                .user_leaf_globs
                .iter()
                .any(|g| matches_simple_glob(g, leaf_lower))
        {
            return true;
        }
        if let Some(r) = rel {
            if self.user_all_drive_rel_files.iter().any(|f| f == r)
                || self
                    .user_all_drive_rel_dirs
                    .iter()
                    .any(|d| Self::matches_dir_prefix(r, d))
            {
                return true;
            }
        }

        // 2. Critical leaf globs always apply (even inside system exceptions)
        if self
            .crit_leaf_globs
            .iter()
            .any(|g| matches_simple_glob(g, leaf_lower))
        {
            return true;
        }

        // 3. System exceptions override critical roots
        if self
            .sys_exception_prefixes
            .iter()
            .any(|p| norm_lower.starts_with(p))
        {
            return false;
        }

        // 4. Critical roots/files
        if self.crit_exact_files.iter().any(|f| f == norm_lower)
            || self
                .crit_dir_prefixes
                .iter()
                .any(|d| Self::matches_dir_prefix(norm_lower, d))
        {
            return true;
        }
        if let Some(r) = rel {
            if self.crit_all_drive_rel_files.iter().any(|f| f == r)
                || self
                    .crit_all_drive_rel_dirs
                    .iter()
                    .any(|d| Self::matches_dir_prefix(r, d))
            {
                return true;
            }
        }

        false
    }
}

/// `ProtectionEngine::is_protected_for_ui` with the pattern of each entry resolved once. Same
/// precedence and same answers; only the cost per path changes. The deletion layers do not use it.
pub struct UiProtection<'a> {
    user: Vec<(&'a ProtectedEntry, Option<String>)>,
    critical: Vec<(&'a ProtectedEntry, Option<String>)>,
    sys_exception_prefixes: Vec<String>,
}

type ResolvedEntries<'a, 'b> = &'b [(&'a ProtectedEntry, Option<String>)];

impl<'a> UiProtection<'a> {
    fn new(engine: &'a ProtectionEngine) -> Self {
        let resolve = |entries: &'a [ProtectedEntry]| -> Vec<(&'a ProtectedEntry, Option<String>)> {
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
        entries: ResolvedEntries<'a, '_>,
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
        entries: ResolvedEntries<'a, '_>,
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

fn resolve_entry_pattern_norm(patron: &str) -> Option<String> {
    let trimmed = patron.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = if trimmed.contains('%') {
        expand_env_vars(trimmed)?
    } else {
        PathBuf::from(trimmed)
    };
    Some(normalize_for_match_raw(&path))
}

fn strip_drive_prefix(norm_lower: &str) -> Option<&str> {
    if norm_lower.len() >= 3
        && norm_lower.as_bytes()[0].is_ascii_alphabetic()
        && &norm_lower[1..3] == r":\"
    {
        Some(&norm_lower[3..])
    } else {
        None
    }
}

pub fn entry_matches_normalized(entry: &ProtectedEntry, norm_lower: &str) -> bool {
    let resolved = if entry.tipo != ProtectionType::Glob && !entry.todas_las_unidades {
        resolve_entry_pattern_norm(&entry.patron)
    } else {
        None
    };
    entry_matches_resolved(entry, resolved.as_deref(), norm_lower)
}

/// `entry_matches_normalized` with the pattern of the entry already resolved (`resolved` is the
/// result of `resolve_entry_pattern_norm`, only read for the entries that name one path).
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

/// Supports glob patterns such as `**\.git`, `**\.env*`, `**\*.jks`, `C:\dev\**\secret*`, etc.
/// If a glob matches a directory segment (e.g. `**\.git`), it also protects all descendants
/// inside that directory (`C:\proj\.git\config`).
pub fn glob_matches_path(pattern: &str, norm_lower: &str) -> bool {
    let expanded = if pattern.contains('%') {
        expand_env_vars(pattern)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| pattern.to_string())
    } else {
        pattern.to_string()
    };
    let pat_norm = expanded
        .trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    if pat_norm.is_empty() {
        return false;
    }

    let segments: Vec<&str> = norm_lower.split('\\').filter(|s| !s.is_empty()).collect();

    // Fast path for common `**\<segment_glob>` patterns: matches if ANY path segment matches
    // (which also automatically covers everything inside a matched folder like `**\.git`).
    if let Some(seg_pat) = pat_norm.strip_prefix(r"**\") {
        if !seg_pat.contains('\\') {
            return segments.iter().any(|&seg| wildcard_match(seg_pat, seg));
        }
    }

    // General path-level glob matching on the target or any of its ancestor prefixes
    if wildcard_path_match(&pat_norm, norm_lower) {
        return true;
    }
    let mut cur = norm_lower;
    while let Some(pos) = cur.rfind('\\') {
        cur = &cur[..pos];
        if cur.len() <= 2 {
            break;
        }
        if wildcard_path_match(&pat_norm, cur) {
            return true;
        }
    }
    false
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn wildcard_path_match(pattern: &str, path: &str) -> bool {
    let pat_parts: Vec<&str> = pattern.split('\\').filter(|s| !s.is_empty()).collect();
    let path_parts: Vec<&str> = path.split('\\').filter(|s| !s.is_empty()).collect();
    match_segments(&pat_parts, &path_parts)
}

fn match_segments(pat: &[&str], path: &[&str]) -> bool {
    if pat.is_empty() {
        return path.is_empty();
    }
    if pat[0] == "**" {
        // Match 0 or more segments
        if match_segments(&pat[1..], path) {
            return true;
        }
        if !path.is_empty() && match_segments(pat, &path[1..]) {
            return true;
        }
        return false;
    }
    if path.is_empty() {
        return false;
    }
    if wildcard_match(pat[0], path[0]) {
        match_segments(&pat[1..], &path[1..])
    } else {
        false
    }
}

/// Convenience entry point using the default persisted user configuration + factory critical rules.
pub fn is_protected_default(path: &Path) -> ProtectionResult {
    let engine = ProtectionEngine::load_default();
    engine.is_protected(path)
}

#[cfg(test)]
mod ui_protection_tests {
    use super::*;

    /// The check as it was written before the patterns were resolved once per request.
    fn reference(engine: &ProtectionEngine, path: &Path) -> ProtectionResult {
        let form = normalize_lexical_lower(path);
        if let Some(e) = engine.match_entries(&form, &engine.user_entries) {
            return ProtectionResult::blocked(e.clone(), format!("user:{}", e.id));
        }
        let inside = engine.matches_system_exception(&form);
        if !inside {
            if let Some(e) = engine.match_entries(&form, &engine.critical_entries) {
                return ProtectionResult::blocked(e.clone(), format!("crit:{}", e.id));
            }
        } else if let Some(e) = engine.match_glob_entries(&form, &engine.critical_entries) {
            return ProtectionResult::blocked(e.clone(), format!("critglob:{}", e.id));
        }
        if let Some(e) = engine.find_protected_concrete_descendant(&form, &engine.user_entries) {
            return ProtectionResult::blocked(e.clone(), format!("containsuser:{}", e.id));
        }
        if !inside {
            if let Some(e) =
                engine.find_protected_concrete_descendant(&form, &engine.critical_entries)
            {
                return ProtectionResult::blocked(e.clone(), format!("containscrit:{}", e.id));
            }
        }
        ProtectionResult::allowed()
    }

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

    #[test]
    fn the_compiled_check_answers_as_the_per_path_one_did() {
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
        let paths = [
            r"C:\Users\Test\Docs",
            r"C:\Users\Test\Docs\a\b.txt",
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
            r"C:\Windows\System32\config\SAM",
            r"C:\Windows\Temp\x.tmp",
            r"C:\Windows\Temp\.git\x",
            r"C:\Program Files",
            r"D:\other\file.txt",
        ];
        for p in paths {
            let want = reference(&engine, Path::new(p));
            let got = engine.compile_ui().check(Path::new(p));
            assert_eq!(got.protected, want.protected, "{p}");
            assert_eq!(
                got.entry.as_ref().map(|e| e.id.clone()),
                want.entry.as_ref().map(|e| e.id.clone()),
                "{p}"
            );
        }
        // The cases above are not all one answer.
        let protected = paths
            .iter()
            .filter(|p| engine.compile_ui().check(Path::new(p)).protected)
            .count();
        assert!(protected > 5 && protected < paths.len());
        assert!(engine
            .compile_ui()
            .check(Path::new(r"D:\other\file.txt"))
            .entry
            .is_none());
    }
}

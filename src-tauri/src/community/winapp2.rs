//! Import of a `winapp2.ini` the user picks. Nothing is downloaded and the file is not part of
//! the repository. Only plain folder entries survive: every `FileKey` must be a whole folder
//! (`*.*` with `RECURSE`) inside the allowed roots and the folder of an app. `RegKey` lines are ignored (never read, never
//! deleted); `ExcludeKey`, wildcards other than `*.*`, `REMOVESELF`, `SpecialDetect` and anything
//! this reader does not know drop the whole entry. Imported entries are always level `revisar`.
//! Licence of winapp2.ini: TODO: verificar (see docs/COMMUNITY_CLEANERS.md).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::paths::{resolve_checked, Env, Template};
use super::{check_never_list, engine_rule};
use crate::cleaner::guardrails::is_reparse_point;
use crate::dev_cleaner::schema::{BlacklistNeverSpec, DevRule, SafetyLevel};

pub const MAX_BYTES: u64 = 5 * 1024 * 1024;
const MAX_KEYS_PER_ENTRY: usize = 20;
/// Id prefix of every imported rule; the origin label «winapp2 (comunidad)» is derived from it.
pub const ID_PREFIX: &str = "winapp2-";

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Each folder with the app folder it must stay inside.
    pub routes: Vec<(Template, Template)>,
}

#[derive(Debug, Default)]
pub struct Imported {
    pub entries: Vec<Entry>,
    /// Entries left out because they were not plain folder entries or had any doubt.
    pub discarded: usize,
}

pub fn read_file(path: &Path) -> Result<Imported, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || is_reparse_point(path) {
        return Err("[[errors.community.notAFile]]".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("[[errors.community.tooBig]]".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    Ok(parse(
        &String::from_utf8_lossy(&bytes),
        &crate::dev_cleaner::schema::DevRulesCatalog::load_embedded()?.blacklist_never,
    ))
}

pub fn parse(text: &str, spec: &BlacklistNeverSpec) -> Imported {
    let mut out = Imported::default();
    let mut section: Option<(String, Vec<(String, String)>)> = None;
    let mut seen_ids = HashSet::new();
    let mut finish = |s: Option<(String, Vec<(String, String)>)>, out: &mut Imported| {
        let Some((name, keys)) = s else { return };
        match entry(&name, &keys, out.entries.len() + out.discarded, spec) {
            Some(e) if seen_ids.insert(e.id.clone()) => out.entries.push(e),
            _ => out.discarded += 1,
        }
    };
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            finish(section.take(), &mut out);
            section = Some((name.to_string(), Vec::new()));
        } else if let (Some((_, keys)), Some((k, v))) = (section.as_mut(), line.split_once('=')) {
            keys.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    finish(section.take(), &mut out);
    out
}

fn entry(
    name: &str,
    keys: &[(String, String)],
    n: usize,
    spec: &BlacklistNeverSpec,
) -> Option<Entry> {
    let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
    let name = name.trim_end_matches('*').trim().to_string();
    if name.is_empty() || keys.len() > MAX_KEYS_PER_ENTRY {
        return None;
    }
    let mut routes: Vec<(Template, Template)> = Vec::new();
    for (key, value) in keys {
        let low = key.to_ascii_lowercase();
        let kind = low.trim_end_matches(|c: char| c.is_ascii_digit());
        match kind {
            "filekey" => {
                let route = file_key(value, spec)?;
                if !routes.contains(&route) {
                    routes.push(route);
                }
            }
            // Registry: never read, never deleted.
            "regkey" | "detect" | "detectfile" | "langsecref" | "default" | "section" => {}
            // A `Warning` says something is lost that this reader cannot show: doubt.
            // Exclusions we do not apply, special detectors and anything unknown: doubt.
            _ => return None,
        }
    }
    if routes.is_empty() {
        return None;
    }
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Some(Entry {
        id: format!("{ID_PREFIX}{n}-{}", slug.trim_matches('-')),
        name,
        routes,
    })
}

/// `path|*.*|RECURSE`, a folder strictly inside the folder of an app.
fn file_key(value: &str, spec: &BlacklistNeverSpec) -> Option<(Template, Template)> {
    let mut parts = value.split('|');
    let path = parts.next()?.trim();
    let pattern = parts.next().map(str::trim).unwrap_or("*.*");
    let flags = parts.next().map(str::trim).unwrap_or("");
    if parts.next().is_some()
        || !(pattern == "*.*" || pattern == "*")
        // Without RECURSE winapp2 means only the files of that folder; the engine empties it all.
        || !flags.eq_ignore_ascii_case("RECURSE")
    {
        return None;
    }
    let route = Template::parse(path.trim_end_matches('\\')).ok()?;
    let keep = if route
        .segments
        .first()
        .is_some_and(|s| s.eq_ignore_ascii_case("packages"))
    {
        2
    } else {
        1
    };
    let app = Template {
        root: route.root,
        segments: route.segments.iter().take(keep).cloned().collect(),
    };
    app.check_as_app_folder().ok()?;
    (route.strictly_inside(&app) && check_never_list(&route, spec).is_ok()).then_some((route, app))
}

/// Rules for the entries whose folders are really there. The same checks as the catalog.
pub fn rules(entries: &[Entry], env: &dyn Env, spec: &BlacklistNeverSpec) -> Vec<DevRule> {
    entries
        .iter()
        .filter_map(|e| {
            let folders: Vec<PathBuf> = e
                .routes
                .iter()
                .filter_map(|(route, app)| resolve_checked(route, app, env))
                .filter(|p| {
                    crate::dev_cleaner::blacklist::validate_dev_target_path(p, spec).is_ok()
                })
                .collect();
            (!folders.is_empty()).then(|| {
                engine_rule(
                    e.id.clone(),
                    e.name.clone(),
                    "[[community.winapp2.loses]]".into(),
                    SafetyLevel::Revisar,
                    Vec::new(),
                    &folders,
                )
            })
        })
        .collect()
}

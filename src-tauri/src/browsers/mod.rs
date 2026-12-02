//! Cache of the browsers, per profile. Only a closed list of cache folders is ever offered; cookies,
//! history, passwords, sessions, extensions and site storage are never named here. Profile names
//! come from files the browser writes (`Local State`, `profiles.ini`) and are untrusted data: every
//! folder is checked, canonical = declared, with no link on the way. The result is an ordinary
//! `DevRule` (folder contents, Recycle Bin, the browser process as blocking process), so plans,
//! blocks and deletion are the ones of the Dev cleaner and the scheduled cleaning.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::community::paths::{norm, Env};
use crate::community::{engine_rule, portable_rule};
use crate::dev_cleaner::blacklist::validate_dev_target_path;
use crate::dev_cleaner::schema::{
    BlacklistNeverSpec, DevCandidate, DevCleanupPlan, DevPlannedItem, DevRule, SafetyLevel,
};

/// The only folders cleaned inside a Chromium profile.
pub const CHROMIUM_FOLDERS: [&str; 3] = ["Cache", "Code Cache", "GPUCache"];
/// The only folder cleaned inside a Firefox profile (under `%LOCALAPPDATA%`).
pub const FIREFOX_FOLDERS: [&str; 1] = ["cache2"];

/// `Local State` of a Brave with many extensions is under 100 KB.
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PROFILES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Chromium,
    Firefox,
}

#[derive(Debug, Clone, Copy)]
pub struct Browser {
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    /// Process that must be closed. Distinct per browser: Chrome, Edge and Brave never mix.
    pub process: &'static str,
    /// Chromium: folders under `%LOCALAPPDATA%` up to `User Data`.
    pub user_data: &'static [&'static str],
    /// `Some("TODO: verificar ...")`: paths not seen on a real system, so not offered.
    pub todo: Option<&'static str>,
}

pub const BROWSERS: [Browser; 4] = [
    Browser {
        id: "chrome",
        name: "Google Chrome",
        family: Family::Chromium,
        process: "chrome.exe",
        user_data: &["Google", "Chrome", "User Data"],
        todo: None,
    },
    Browser {
        id: "edge",
        name: "Microsoft Edge",
        family: Family::Chromium,
        process: "msedge.exe",
        user_data: &["Microsoft", "Edge", "User Data"],
        todo: None,
    },
    Browser {
        id: "brave",
        name: "Brave",
        family: Family::Chromium,
        process: "brave.exe",
        user_data: &["BraveSoftware", "Brave-Browser", "User Data"],
        todo: None,
    },
    Browser {
        id: "firefox",
        name: "Mozilla Firefox",
        family: Family::Firefox,
        process: "firefox.exe",
        user_data: &[],
        todo: Some(
            "TODO: verificar - Firefox is not installed on the build machine: profiles.ini and \
             %LOCALAPPDATA%\\Mozilla\\Firefox\\Profiles\\<profile>\\cache2 were not seen.",
        ),
    },
];

/// Rules found on this computer.
#[derive(Debug, Default)]
pub struct Found {
    pub rules: Vec<DevRule>,
    /// Messages for the user: unreadable or corrupt profile files, profiles skipped.
    pub warnings: Vec<String>,
    /// Browsers in the list that are not offered until their paths are verified.
    pub waiting: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Profile {
    dir: String,
    name: String,
}

/// A profile folder is one plain segment: no separators, `..`, `~`, `:` or wildcards.
fn valid_dir_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.contains("..")
        && !s.starts_with(' ')
        && !s.ends_with(['.', ' '])
        && !s
            .chars()
            .any(|c| "\\/:*?\"<>|~%".contains(c) || c.is_control())
}

/// The name the user gave the profile; never an account or an email.
fn visible_name(name: &str, dir: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    let clean = clean.trim();
    // An `@` means an account was used as the name: show the folder instead.
    if clean.is_empty() || clean.contains('@') {
        dir.to_string()
    } else {
        clean.to_string()
    }
}

/// `Ok(None)`: the file is not there. `Err`: too big, not a regular file or not text.
fn read_limited(path: &Path) -> Result<Option<String>, ()> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(None);
    };
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err(());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| ())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(());
    }
    let text = String::from_utf8(bytes).map_err(|_| ())?;
    Ok(Some(text.trim_start_matches('\u{feff}').to_string()))
}

/// Profiles of a Chromium `Local State`. Only the keys of `profile.info_cache` and each `name`
/// are taken; nothing else of the file is used.
fn chromium_profiles(text: &str) -> Result<Vec<Profile>, ()> {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|_| ())?;
    let cache = json
        .get("profile")
        .and_then(|p| p.get("info_cache"))
        .and_then(|c| c.as_object())
        .ok_or(())?;
    Ok(cache
        .iter()
        .filter(|(dir, _)| valid_dir_name(dir))
        .take(MAX_PROFILES)
        .map(|(dir, info)| Profile {
            dir: dir.clone(),
            name: visible_name(info.get("name").and_then(|n| n.as_str()).unwrap_or(""), dir),
        })
        .collect())
}

/// Profiles of `profiles.ini`: only `[ProfileN]` sections with `IsRelative=1` and a path of the
/// form `Profiles/<folder>`. Anything else (absolute paths included) is ignored.
fn firefox_profiles(text: &str) -> Vec<Profile> {
    let mut out = Vec::new();
    let mut section: Option<(String, Option<String>, Option<String>)> = None;
    let close = |s: Option<(String, Option<String>, Option<String>)>, out: &mut Vec<Profile>| {
        let Some((relative, path, name)) = s else {
            return;
        };
        let Some(path) = path.filter(|_| relative == "1") else {
            return;
        };
        let parts: Vec<&str> = path.split(['/', '\\']).collect();
        if let [first, dir] = parts[..] {
            if first.eq_ignore_ascii_case("Profiles") && valid_dir_name(dir) {
                out.push(Profile {
                    dir: dir.to_string(),
                    name: visible_name(name.as_deref().unwrap_or(""), dir),
                });
            }
        }
    };
    for line in text.lines().map(str::trim) {
        if let Some(head) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            close(section.take(), &mut out);
            let digits = head
                .get(..7)
                .filter(|p| p.eq_ignore_ascii_case("Profile"))
                .map(|_| &head[7..]);
            if digits.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) {
                section = Some((String::new(), None, None));
            }
        } else if let (Some(s), Some((k, v))) = (section.as_mut(), line.split_once('=')) {
            match k.trim().to_ascii_lowercase().as_str() {
                "isrelative" => s.0 = v.trim().to_string(),
                "path" => s.1 = Some(v.trim().to_string()),
                "name" => s.2 = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    close(section.take(), &mut out);
    out.truncate(MAX_PROFILES);
    out
}

/// A root that is a real folder strictly inside the user profile (never a drive root).
fn base(env: &dyn Env, name: &str) -> Option<PathBuf> {
    let root = fs::canonicalize(env.root(name)?).ok()?;
    let profile = fs::canonicalize(env.profile()?).ok()?;
    let (r, p) = (norm(&root), norm(&profile));
    (root.parent().is_some()
        && profile.parent().is_some()
        && r.len() > p.len()
        && r.starts_with(&p)
        && r.as_bytes()[p.len()] == b'\\')
        .then_some(root)
}

/// Canonical = declared: a link, junction or 8.3 alias anywhere on the way makes them differ.
fn real_dir(declared: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(declared).ok()?;
    (norm(&real) == norm(declared) && real.is_dir()).then_some(real)
}

fn slug(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Where the profiles of a browser live and which of them there are, or a warning.
fn locate(
    b: &Browser,
    env: &dyn Env,
    warnings: &mut Vec<String>,
) -> Option<(PathBuf, Vec<Profile>)> {
    let warn = |w: &mut Vec<String>| {
        w.push(crate::msg!("browsers.warning.profiles", browser = b.name));
    };
    match b.family {
        Family::Chromium => {
            let mut dir = base(env, "LOCALAPPDATA")?;
            dir.extend(b.user_data);
            let dir = real_dir(&dir)?;
            match read_limited(&dir.join("Local State")) {
                Ok(None) => None,
                Ok(Some(text)) => match chromium_profiles(&text) {
                    Ok(p) => Some((dir, p)),
                    Err(()) => {
                        warn(warnings);
                        None
                    }
                },
                Err(()) => {
                    warn(warnings);
                    None
                }
            }
        }
        Family::Firefox => {
            let roaming = real_dir(&base(env, "APPDATA")?.join("Mozilla").join("Firefox"))?;
            let profiles = match read_limited(&roaming.join("profiles.ini")) {
                Ok(None) => return None,
                Ok(Some(text)) => firefox_profiles(&text),
                Err(()) => {
                    warn(warnings);
                    return None;
                }
            };
            let mut local = base(env, "LOCALAPPDATA")?;
            local.extend(["Mozilla", "Firefox", "Profiles"]);
            Some((real_dir(&local)?, profiles))
        }
    }
}

/// Rules of the browsers in `browsers`, as found on this computer right now.
pub fn active_rules_in(browsers: &[Browser], env: &dyn Env, spec: &BlacklistNeverSpec) -> Found {
    let mut found = Found::default();
    let mut ids = HashSet::new();
    for b in browsers {
        if b.todo.is_some() {
            found.waiting += 1;
            continue;
        }
        let Some((container, profiles)) = locate(b, env, &mut found.warnings) else {
            continue;
        };
        let names: &[&str] = match b.family {
            Family::Chromium => &CHROMIUM_FOLDERS,
            Family::Firefox => &FIREFOX_FOLDERS,
        };
        for p in profiles {
            let Some(profile_dir) = real_dir(&container.join(&p.dir)) else {
                continue;
            };
            let folders: Vec<PathBuf> = names
                .iter()
                .filter_map(|n| real_dir(&profile_dir.join(n)))
                .filter(|f| validate_dev_target_path(f, spec).is_ok())
                .collect();
            if folders.is_empty() {
                continue;
            }
            // Two folders can give the same slug ("Profile 1", "profile-1"): the id stays unique.
            let base = format!("browser-{}-{}", b.id, slug(&p.dir));
            let id = (1..)
                .map(|n| {
                    if n == 1 {
                        base.clone()
                    } else {
                        format!("{base}-{n}")
                    }
                })
                .find(|id| ids.insert(id.clone()))
                .unwrap_or(base);
            found.rules.push(engine_rule(
                id,
                crate::msg!("browsers.rule.name", browser = b.name, profile = p.name),
                crate::msg!("browsers.loses", browser = b.name),
                SafetyLevel::Seguro,
                vec![b.process.to_string()],
                &folders,
            ));
        }
    }
    found
}

/// The rules for the engine: folders written as `%ROOT%\...`, and a warning for a profile left
/// out (or reduced) because a folder cannot be written so (see `community::portable_rule`).
pub fn active_rules(env: &dyn Env, spec: &BlacklistNeverSpec) -> Found {
    let mut found = active_rules_in(&BROWSERS, env, spec);
    let mut rules = Vec::new();
    for rule in std::mem::take(&mut found.rules) {
        let name = rule.nombre.clone();
        let (rule, skipped) = portable_rule(rule, env);
        if skipped > 0 {
            found
                .warnings
                .push(crate::msg!("browsers.warning.path", name = name));
        }
        if !rule.ubicacion.env_fallback.is_empty() {
            rules.push(rule);
        }
    }
    found.rules = rules;
    found
}

/// One rule per browser for the scheduled catalog, with a fixed id (`browser-chrome`) that covers
/// every profile. It is always there, with no folders when the browser or its profiles are not:
/// a saved profile must never point to a rule that disappears. Browsers waiting for verification
/// are not listed.
pub fn scheduled_rules(env: &dyn Env, spec: &BlacklistNeverSpec) -> Vec<DevRule> {
    BROWSERS
        .iter()
        .filter(|b| b.todo.is_none())
        .map(|b| {
            let folders: Vec<PathBuf> = active_rules_in(&[*b], env, spec)
                .rules
                .iter()
                .flat_map(|r| r.ubicacion.env_fallback.iter().map(PathBuf::from))
                .collect();
            let rule = engine_rule(
                format!("browser-{}", b.id),
                crate::msg!("browsers.rule.all", browser = b.name),
                crate::msg!("browsers.loses", browser = b.name),
                SafetyLevel::Seguro,
                vec![b.process.to_string()],
                &folders,
            );
            portable_rule(rule, env).0
        })
        .collect()
}

/// A candidate left out of a plan because its browser is open.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Omitted {
    pub nombre: String,
    pub processes: Vec<String>,
}

/// Right before planning: what is left of `candidates` with their browser closed, and what is
/// omitted because it is open. The browser is never closed from here. `processes_known` is false
/// when the list of processes could not be read (a real system always has some): then nothing is
/// known to be closed and everything is omitted.
pub fn split_open(
    candidates: Vec<DevCandidate>,
    processes_known: bool,
) -> (Vec<DevCandidate>, Vec<Omitted>) {
    let (open, closed): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|c| !processes_known || !c.blocking_processes_running.is_empty());
    let omitted = open
        .into_iter()
        .map(|c| Omitted {
            nombre: c.nombre,
            processes: c.blocking_processes_running,
        })
        .collect();
    (closed, omitted)
}

/// Right before executing: every item must still be a folder of an active browser rule. An item
/// whose folder is gone (the other cleaning view already emptied it) is dropped from the plan,
/// not an error; a folder that is there but is no longer a checked cache folder stops everything.
/// Returns how many items were dropped.
pub fn recheck_plan(plan: &mut DevCleanupPlan, rules: &[DevRule]) -> Result<usize, String> {
    let expand = crate::dev_cleaner::resolver::expand_env_vars;
    let known = |item: &DevPlannedItem| {
        item.delete_dir_contents_only
            && rules.iter().any(|r| {
                r.id == item.rule_id
                    && r.ubicacion
                        .env_fallback
                        .iter()
                        .any(|f| expand(f).is_some_and(|p| norm(&p) == norm(Path::new(&item.path))))
            })
    };
    let before = plan.items.len();
    let mut kept = Vec::with_capacity(before);
    for item in std::mem::take(&mut plan.items) {
        if known(&item) {
            kept.push(item);
        } else if Path::new(&item.path).exists() {
            return Err("[[errors.community.changed]]".into());
        }
    }
    plan.items = kept;
    plan.total_estimated_bytes = plan.items.iter().map(|i| i.estimated_bytes).sum();
    Ok(before - plan.items.len())
}

#[cfg(test)]
mod tests;

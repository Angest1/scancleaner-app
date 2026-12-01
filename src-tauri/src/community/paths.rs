//! Where a community cleaner may point. The same rules are checked by `scripts/validate-cleaners.mjs`
//! in CI; here they are applied again when the catalog loads, when a path is resolved and right
//! before a plan is executed.

use std::fs;
use std::path::{Path, PathBuf};

/// The only roots a cleaner may use, as written in the files.
pub const ROOTS: [&str; 3] = ["LOCALAPPDATA", "APPDATA", "TEMP"];

/// First folders that belong to Windows or to many apps at once, never "the folder of an app".
const GENERIC: [&str; 12] = [
    "microsoft",
    "packages",
    "programs",
    "temp",
    "google",
    "mozilla",
    "low",
    "publishers",
    "connecteddevicesplatform",
    "d3dscache",
    "crashdumps",
    "history",
];

/// `%ROOT%\a\b`: a root and plain folder names, nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub root: &'static str,
    pub segments: Vec<String>,
}

impl Template {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > 260 || text.contains("..") || text.contains('/') {
            return Err(format!("invalid path: {text}"));
        }
        let rest = text
            .strip_prefix('%')
            .ok_or_else(|| format!("path must start with an allowed root: {text}"))?;
        let (var, rest) = rest
            .split_once('%')
            .ok_or_else(|| format!("unterminated variable: {text}"))?;
        let root = ROOTS
            .iter()
            .find(|r| r.eq_ignore_ascii_case(var))
            .ok_or_else(|| {
                format!("root not allowed (only LOCALAPPDATA, APPDATA, TEMP): {text}")
            })?;
        if rest.contains('%') {
            return Err(format!("only one variable is allowed: {text}"));
        }
        let rest = rest
            .strip_prefix('\\')
            .ok_or_else(|| format!("path must go below its root: {text}"))?;
        let mut segments = Vec::new();
        for seg in rest.split('\\') {
            if seg.is_empty()
                || seg.ends_with('.')
                || seg.ends_with(' ')
                || seg
                    .chars()
                    .any(|c| "*?<>\"|:".contains(c) || c.is_control())
            {
                return Err(format!("invalid folder name «{seg}» in {text}"));
            }
            segments.push(seg.to_string());
        }
        Ok(Self { root, segments })
    }

    /// Is `self` strictly below `app`, so never the app folder itself nor outside it?
    pub fn strictly_inside(&self, app: &Template) -> bool {
        self.root == app.root
            && self.segments.len() > app.segments.len()
            && app
                .segments
                .iter()
                .zip(&self.segments)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
    }

    /// An app folder is a real folder of the app: not the root, not a generic parent.
    pub fn check_as_app_folder(&self) -> Result<(), String> {
        let first = self.segments.first().map(|s| s.to_ascii_lowercase());
        let needs = if first.as_deref() == Some("packages") {
            2
        } else {
            1
        };
        if self.segments.len() < needs
            || (needs == 1 && first.as_deref().is_some_and(|f| GENERIC.contains(&f)))
        {
            return Err(format!("not the folder of an app: {}", self.display()));
        }
        Ok(())
    }

    pub fn display(&self) -> String {
        format!("%{}%\\{}", self.root, self.segments.join("\\"))
    }
}

/// Where the variables point; tests use temporary folders.
pub trait Env {
    fn root(&self, name: &str) -> Option<PathBuf>;
    /// Names in Windows' installed programs list.
    fn uninstall_names(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct SystemEnv;

impl Env for SystemEnv {
    fn root(&self, name: &str) -> Option<PathBuf> {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    }
    fn uninstall_names(&self) -> Vec<String> {
        crate::apps::uninstall_display_names()
    }
}

impl Template {
    pub fn expand(&self, env: &dyn Env) -> Option<PathBuf> {
        let mut path = env.root(self.root)?;
        path.extend(&self.segments);
        Some(path)
    }
}

pub fn norm(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// The folder a route points to, only if it is really there: inside its root and inside the
/// folder of the app, never through a link (the canonical path must be the one written).
pub fn resolve_checked(route: &Template, app: &Template, env: &dyn Env) -> Option<PathBuf> {
    if !route.strictly_inside(app) {
        return None;
    }
    let root = fs::canonicalize(env.root(route.root)?).ok()?;
    let app_dir = fs::canonicalize(app.expand(env)?).ok()?;
    let real = fs::canonicalize(route.expand(env)?).ok()?;
    let mut expected = app_dir.clone();
    expected.extend(&route.segments[app.segments.len()..]);
    let inside = |inner: &Path, outer: &Path| {
        let (i, o) = (norm(inner), norm(outer));
        i.len() > o.len() && i.starts_with(&o) && i.as_bytes()[o.len()] == b'\\'
    };
    (norm(&real) == norm(&expected)
        && inside(&app_dir, &root)
        && inside(&real, &app_dir)
        && real.is_dir())
    .then_some(real)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_roots_without_tricks_are_accepted() {
        for ok in [
            r"%LOCALAPPDATA%\Discord\Cache",
            r"%appdata%\discord\Code Cache",
            r"%TEMP%\Zoom\x",
        ] {
            assert!(Template::parse(ok).is_ok(), "{ok}");
        }
        for bad in [
            r"C:\Users\x\AppData\Local\Discord",
            r"%USERPROFILE%\AppData\Local\Discord",
            r"%PROGRAMFILES%\Discord",
            r"%LOCALAPPDATA%",
            r"%LOCALAPPDATA%\",
            r"%LOCALAPPDATA%\Discord\..\..\Windows",
            r"%LOCALAPPDATA%\*\Cache",
            r"%LOCALAPPDATA%\Discord\*.log",
            r"%LOCALAPPDATA%\%APPDATA%\x",
            r"%LOCALAPPDATA%\Discord/Cache",
            r"%LOCALAPPDATA%\\Discord",
            r"%LOCALAPPDATA%\Discord\Cache.",
            r"HKEY_CURRENT_USER\Software\Discord",
        ] {
            assert!(Template::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_app_folder_is_a_folder_of_the_app() {
        for bad in [
            r"%LOCALAPPDATA%\Microsoft",
            r"%LOCALAPPDATA%\Packages",
            r"%TEMP%\Temp",
        ] {
            assert!(Template::parse(bad).unwrap().check_as_app_folder().is_err());
        }
        for ok in [
            r"%LOCALAPPDATA%\Discord",
            r"%LOCALAPPDATA%\Packages\MSTeams_8wekyb3d8bbwe",
        ] {
            assert!(Template::parse(ok).unwrap().check_as_app_folder().is_ok());
        }
    }

    #[test]
    fn a_route_must_be_strictly_inside_the_app_folder() {
        let app = Template::parse(r"%APPDATA%\discord").unwrap();
        let inside = Template::parse(r"%APPDATA%\Discord\Cache").unwrap();
        assert!(inside.strictly_inside(&app));
        for other in [
            r"%APPDATA%\discord",
            r"%APPDATA%\discordcanary\Cache",
            r"%LOCALAPPDATA%\discord\Cache",
        ] {
            assert!(!Template::parse(other).unwrap().strictly_inside(&app));
        }
    }
}

//! Languages of the interface. The texts live in `locales/*.json`, shared with the window.
//!
//! The engine does not return translated texts: it returns a message, `[[key]]` or
//! `[[key|name=value&…]]`, inside an ordinary `String`. The window, the tray and the toasts
//! translate it when they show it, so stored messages follow the language of the moment.

mod format;
mod message;
mod system;

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{LazyLock, RwLock};

pub use format::{format_bytes, format_date_time, format_number};
pub use message::{bytes, count, encode, resolve_in};
pub use system::preferred_languages;

/// The base language: every key exists here first.
pub const BASE: &str = "en";
/// Value of the setting that follows Windows.
pub const SYSTEM: &str = "system";

// `LOCALES: &[(&str, &str)]`, one entry per file in `locales/`, and `INDEX`, the registry.
include!(concat!(env!("OUT_DIR"), "/locales.rs"));

struct Language {
    code: &'static str,
    texts: Value,
}

/// The registered languages with a valid file.
static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    let index: BTreeMap<String, String> = serde_json::from_str(INDEX).unwrap_or_default();
    LOCALES
        .iter()
        .filter(|(code, _)| index.contains_key(*code))
        .filter_map(|(code, json)| {
            Some(Language {
                code,
                texts: serde_json::from_str(json).ok()?,
            })
        })
        .collect()
});

static CURRENT: RwLock<&'static str> = RwLock::new(BASE);

pub fn codes() -> Vec<&'static str> {
    LANGUAGES.iter().map(|l| l.code).collect()
}

/// The language of the process: English until [`set_language`] says otherwise.
pub fn current() -> &'static str {
    CURRENT.read().map(|c| *c).unwrap_or(BASE)
}

/// Applies the stored choice (`system` or a code) and returns the resulting language.
pub fn set_language(setting: &str) -> &'static str {
    let code = choose(setting, &preferred_languages(), &codes());
    if let Ok(mut c) = CURRENT.write() {
        *c = code;
    }
    code
}

/// The manual choice wins; `system` and unknown codes follow Windows.
pub fn choose(setting: &str, preferred: &[String], available: &[&'static str]) -> &'static str {
    available
        .iter()
        .find(|c| c.eq_ignore_ascii_case(setting))
        .copied()
        .unwrap_or_else(|| detect(preferred, available))
}

/// First preferred language the app has: the exact variant, or any variant of the same language.
pub fn detect(preferred: &[String], available: &[&'static str]) -> &'static str {
    fn primary(code: &str) -> &str {
        code.split('-').next().unwrap_or(code)
    }
    fn first(
        available: &[&'static str],
        same: impl Fn(&'static str) -> bool,
    ) -> Option<&'static str> {
        available.iter().copied().find(|c| same(c))
    }
    preferred
        .iter()
        .find_map(|p| {
            first(available, |c| c.eq_ignore_ascii_case(p))
                .or_else(|| first(available, |c| c.eq_ignore_ascii_case(primary(p))))
                .or_else(|| first(available, |c| primary(c).eq_ignore_ascii_case(primary(p))))
        })
        .unwrap_or(BASE)
}

fn lookup(lang: &str, key: &str) -> Option<&'static str> {
    let texts = &LANGUAGES.iter().find(|l| l.code == lang)?.texts;
    key.split('.')
        .try_fold(texts, |node, part| node.get(part))?
        .as_str()
}

/// A missing key is shown in English.
fn text(lang: &str, key: &str) -> Option<&'static str> {
    lookup(lang, key).or_else(|| lookup(BASE, key))
}

/// Translates a message into the language of the process.
pub fn resolve(text: &str) -> String {
    resolve_in(current(), text)
}

/// Message without translating: `msg!("errors.x")`, `msg!("errors.x", path = p, count = count(n))`.
#[macro_export]
macro_rules! msg {
    ($key:literal) => {
        concat!("[[", $key, "]]").to_string()
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::encode($key, &[$((stringify!($name), $value.to_string())),+])
    };
}

/// Text in the language of the process, for what Windows shows directly.
#[macro_export]
macro_rules! t {
    ($($message:tt)+) => {
        $crate::i18n::resolve(&$crate::msg!($($message)+))
    };
}

#[cfg(test)]
mod tests;

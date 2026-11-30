//! How a message travels inside a `String`. `src/lib/messages.ts` reads the same format.

use std::fmt;

use super::{format_bytes, format_number, text};

/// Marks a value that is formatted in the language of the reader.
const TYPED: char = '\u{1}';
/// Messages inside messages: enough for an error that carries its cause.
const MAX_DEPTH: u8 = 4;

/// Plural selector and number. Use it as `count = count(n)`.
pub struct Count(i64);
pub struct Bytes(u64);

pub fn count(n: impl TryInto<i64>) -> Count {
    Count(n.try_into().unwrap_or(i64::MAX))
}

pub fn bytes(n: u64) -> Bytes {
    Bytes(n)
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{TYPED}n{}", self.0)
    }
}

impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{TYPED}b{}", self.0)
    }
}

pub fn encode(key: &str, vars: &[(&str, String)]) -> String {
    let vars: Vec<String> = vars
        .iter()
        .map(|(name, value)| format!("{name}={}", escape(value)))
        .collect();
    format!("[[{key}|{}]]", vars.join("&"))
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '%' | '&' | '=' | '[' | ']' | '|' => out.push_str(&format!("%{:02X}", c as u32)),
            c if c < ' ' => out.push_str(&format!("%{:02X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let raw = value.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let hex = (raw[i] == b'%')
            .then(|| value.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(raw[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Replaces every message in `input`. Anything else is left as it is.
pub fn resolve_in(lang: &str, input: &str) -> String {
    resolve_depth(lang, input, 0)
}

fn resolve_depth(lang: &str, input: &str, depth: u8) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let translated = rest[2..]
            .find("]]")
            .and_then(|end| Some((translate(lang, &rest[2..2 + end], depth)?, end + 4)));
        match translated {
            Some((t, len)) => {
                out.push_str(&t);
                rest = &rest[len..];
            }
            None => {
                out.push_str("[[");
                rest = &rest[2..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn translate(lang: &str, body: &str, depth: u8) -> Option<String> {
    let (key, raw) = body.split_once('|').unwrap_or((body, ""));
    let vars: Vec<(&str, String)> = raw
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name, unescape(value)))
        .collect();
    let typed = |value: &str, kind: char| -> Option<i64> {
        value.strip_prefix(TYPED)?.strip_prefix(kind)?.parse().ok()
    };
    let n = vars
        .iter()
        .find(|(name, _)| *name == "count")
        .and_then(|(_, v)| typed(v, 'n'));
    let template = match n {
        Some(n) => {
            let form = if n == 1 { "one" } else { "other" };
            text(lang, &format!("{key}_{form}")).or_else(|| text(lang, key))
        }
        None => text(lang, key),
    }?;
    let value = |name: &str| -> Option<String> {
        let (_, raw) = vars.iter().find(|(n, _)| *n == name)?;
        Some(if let Some(n) = typed(raw, 'n') {
            format_number(lang, n)
        } else if let Some(b) = typed(raw, 'b') {
            format_bytes(lang, b.unsigned_abs())
        } else if depth < MAX_DEPTH {
            resolve_depth(lang, raw, depth + 1)
        } else {
            raw.clone()
        })
    };
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = rest
            .find('}')
            .and_then(|end| Some((value(&rest[1..end])?, end + 1)));
        match found {
            Some((v, len)) => {
                out.push_str(&v);
                rest = &rest[len..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Some(out)
}

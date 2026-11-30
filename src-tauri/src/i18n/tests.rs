use super::*;
use chrono::{Local, TimeZone};
use serde_json::Map;
use std::collections::BTreeSet;

const GIB: u64 = 1024 * 1024 * 1024;

fn prefer(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_language_of_windows_is_detected_with_the_registry() {
    let available = codes();
    for (preferred, expected) in [
        (vec!["es-CL"], "es"),
        (vec!["es"], "es"),
        (vec!["ES-mx"], "es"),
        (vec!["en-US"], "en"),
        (vec!["fr-FR"], "en"),
        (vec![], "en"),
        // The first one that matches.
        (vec!["fr-FR", "es-ES", "en-US"], "es"),
        (vec!["en-GB", "es-ES"], "en"),
        // Not a variant of Spanish.
        (vec!["est-EE"], "en"),
    ] {
        assert_eq!(
            detect(&prefer(&preferred), &available),
            expected,
            "{preferred:?}"
        );
    }
}

#[test]
fn a_new_language_is_detected_without_touching_the_code() {
    let available = ["en", "es", "pt-BR"];
    assert_eq!(detect(&prefer(&["pt-BR"]), &available), "pt-BR");
    assert_eq!(detect(&prefer(&["pt-PT"]), &available), "pt-BR");
}

#[test]
fn the_manual_choice_wins_over_the_system() {
    let available = codes();
    let spanish = prefer(&["es-CL"]);
    assert_eq!(choose("en", &spanish, &available), "en");
    assert_eq!(choose("es", &prefer(&["en-US"]), &available), "es");
    assert_eq!(choose(SYSTEM, &spanish, &available), "es");
    // A language that no longer exists is not an error.
    assert_eq!(choose("xx", &spanish, &available), "es");
}

#[test]
fn every_registered_language_has_a_valid_file() {
    let index: BTreeMap<String, String> = serde_json::from_str(INDEX).unwrap();
    let registered: BTreeSet<_> = index.keys().map(String::as_str).collect();
    assert_eq!(registered, codes().into_iter().collect());
    assert!(registered.contains(BASE) && registered.contains("es"));
}

#[test]
fn messages_are_translated_with_their_values() {
    let message = msg!(
        "tray.drive",
        drive = "C:",
        free = bytes(9 * GIB + GIB / 2),
        total = bytes(500 * GIB)
    );
    assert_eq!(resolve_in("es", &message), "C: 9,5 GB libres de 500 GB");
    assert_eq!(resolve_in("en", &message), "C: 9.5 GB free of 500 GB");
}

#[test]
fn plurals_follow_the_count() {
    let others = |n: u64| msg!("treemap.others", count = count(n));
    assert_eq!(resolve_in("en", &others(1)), "Others (1 item)");
    assert_eq!(resolve_in("en", &others(12_345)), "Others (12,345 items)");
    assert_eq!(resolve_in("es", &others(1)), "Otros (1 elemento)");
    assert_eq!(
        resolve_in("es", &others(12_345)),
        "Otros (12.345 elementos)"
    );
}

#[test]
fn values_survive_whatever_they_contain() {
    for value in [r"C:\a [b]]|c=d&e%20\ñ", "[[", "{path}", "a\nb", "100%"] {
        let message = msg!("errors.delete.volume", path = value);
        let shown = resolve_in("en", &message);
        assert_eq!(shown, format!("Could not determine the volume of {value}"));
    }
}

#[test]
fn a_message_can_carry_another_one_and_plain_text() {
    let cause = msg!("errors.profile.notFound");
    let message = format!("a {} b", msg!("errors.cleanup.run", e = cause));
    assert_eq!(
        resolve_in("es", &message),
        "a Error ejecutando limpieza: Perfil no encontrado. b"
    );
    // Not a message.
    for plain in ["[[x]] [[a.b]]", "[[", "arr[[0]]", "texto"] {
        assert_eq!(resolve_in("es", plain), plain);
    }
}

#[test]
fn a_missing_key_is_shown_in_english() {
    // No file for this language: every key is missing in it.
    assert_eq!(text("xx", "tray.menu.exit"), Some("Exit"));
    assert_eq!(resolve_in("xx", "[[tray.menu.exit]]"), "Exit");
}

#[test]
fn numbers_and_dates_follow_the_language() {
    assert_eq!(format_number("en", 1_234_567), "1,234,567");
    assert_eq!(format_number("es", -1_234_567), "-1.234.567");
    assert_eq!(format_bytes("es", 1536 * 1024), "1,5 MB");
    assert_eq!(format_bytes("en", 1536 * 1024), "1.5 MB");
    let at = Local.with_ymd_and_hms(2026, 12, 1, 13, 5, 0).unwrap();
    assert!(format_date_time("es", at).contains("13:05"));
    assert!(format_date_time("en", at).contains("1:05"));
}

fn keys(node: &Map<String, Value>, prefix: &str, out: &mut BTreeMap<String, BTreeSet<String>>) {
    for (k, v) in node {
        let key = format!("{prefix}{k}");
        match v {
            Value::Object(children) => keys(children, &format!("{key}."), out),
            Value::String(text) => {
                let vars = text
                    .split('{')
                    .skip(1)
                    .filter_map(|s| Some(s.split_once('}')?.0.to_string()))
                    .collect();
                out.insert(key, vars);
            }
            other => panic!("{key}: {other}"),
        }
    }
}

#[test]
fn english_and_spanish_have_the_same_keys_and_variables() {
    let read = |code: &str| {
        let (_, json) = LOCALES.iter().find(|(c, _)| *c == code).unwrap();
        let mut out = BTreeMap::new();
        keys(&serde_json::from_str(json).unwrap(), "", &mut out);
        out
    };
    assert_eq!(read("en"), read("es"));
}

/// Every key written in the engine, also in its catalogs, exists in English.
#[test]
fn every_key_of_the_engine_exists() {
    fn visit(dir: &std::path::Path, found: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !path.ends_with("i18n") {
                    visit(&path, found);
                }
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            for (open, close) in [("[[", "]]"), ("msg!(", ")"), ("t!(", ")")] {
                for part in source.split(open).skip(1) {
                    let part = part.trim_start();
                    let key = match open {
                        "[[" => part.split(close).next(),
                        _ => part.strip_prefix('"').and_then(|p| p.split('"').next()),
                    };
                    let Some(key) = key else { continue };
                    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
                    if key.contains('.') && key.chars().all(plain) {
                        found.insert(key.to_string());
                    }
                }
            }
        }
    }
    let mut found = BTreeSet::new();
    visit(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.len() > 400, "{}", found.len());
    let missing: Vec<_> = found
        .iter()
        .filter(|k| {
            text(BASE, k)
                .or(text(BASE, &format!("{k}_other")))
                .is_none()
        })
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

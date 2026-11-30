//! Steam libraries and installed games, read from its own manifests. Read only.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::w;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use super::hardware::read_string;

/// Manifests are a few KB; anything larger is not one.
const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
/// "Steamworks Common Redistributables": shared components, not a game.
const REDISTRIBUTABLES: u32 = 228_980;
const DAY: i64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledGame {
    pub app_id: u32,
    pub nombre: String,
    pub biblioteca: String,
    pub size_bytes: u64,
    /// Unix seconds; `None` when Steam has never recorded a session.
    pub ultima_partida: Option<i64>,
    pub dias_sin_jugar: Option<i64>,
    /// Not played for at least the chosen days. Only a suggestion.
    pub sugerido: bool,
}

#[derive(Debug, PartialEq)]
enum Token {
    Text(String),
    Open,
    Close,
}

/// Valve's key-value text: quoted strings and braces, `//` comments.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(e) => s.push(e),
                            None => break,
                        },
                        _ => s.push(c),
                    }
                }
                out.push(Token::Text(s));
            }
            _ => {}
        }
    }
    out
}

/// Pairs of a key with a text value, with the depth of the block they are in.
fn pairs(text: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut key: Option<String> = None;
    for token in tokens(text) {
        match token {
            Token::Open => {
                depth += 1;
                key = None;
            }
            Token::Close => {
                depth = depth.saturating_sub(1);
                key = None;
            }
            Token::Text(t) => match key.take() {
                Some(k) => out.push((depth, k, t)),
                None => key = Some(t),
            },
        }
    }
    out
}

fn read_text(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn library_paths(steam_root: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam_root.to_path_buf()];
    if let Some(text) = read_text(&steam_root.join("steamapps").join("libraryfolders.vdf")) {
        for (depth, key, value) in pairs(&text) {
            let path = PathBuf::from(&value);
            let known = out.iter().any(|p| {
                p.to_string_lossy()
                    .replace('/', "\\")
                    .eq_ignore_ascii_case(&value.replace('/', "\\"))
            });
            if depth == 2 && key.eq_ignore_ascii_case("path") && path.is_absolute() && !known {
                out.push(path);
            }
        }
    }
    out
}

fn parse_manifest(text: &str, library: &Path, now: i64, min_days: u32) -> Option<InstalledGame> {
    let fields = pairs(text);
    let get = |name: &str| {
        fields
            .iter()
            .find(|(depth, k, _)| *depth == 1 && k.eq_ignore_ascii_case(name))
            .map(|(_, _, v)| v.as_str())
    };
    let app_id: u32 = get("appid")?.parse().ok()?;
    if app_id == REDISTRIBUTABLES {
        return None;
    }
    let nombre = get("name").filter(|n| !n.trim().is_empty())?.to_string();
    let ultima_partida = get("LastPlayed")
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|ts| *ts > 0 && *ts <= now);
    let dias_sin_jugar = ultima_partida.map(|ts| (now - ts) / DAY);
    Some(InstalledGame {
        app_id,
        nombre,
        biblioteca: library.to_string_lossy().replace('/', "\\"),
        size_bytes: get("SizeOnDisk").and_then(|v| v.parse().ok()).unwrap_or(0),
        ultima_partida,
        dias_sin_jugar,
        // No recorded session is not "unplayed for N days": it stays a neutral entry.
        sugerido: dias_sin_jugar.is_some_and(|d| d >= i64::from(min_days)),
    })
}

/// Games of every library, the longest unplayed first.
pub fn installed_games(steam_root: &Path, now: i64, min_days: u32) -> Vec<InstalledGame> {
    let mut out: Vec<InstalledGame> = Vec::new();
    for library in library_paths(steam_root) {
        let Ok(entries) = fs::read_dir(library.join("steamapps")) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let game =
                read_text(&entry.path()).and_then(|t| parse_manifest(&t, &library, now, min_days));
            if let Some(game) = game {
                if !out.iter().any(|g| g.app_id == game.app_id) {
                    out.push(game);
                }
            }
        }
    }
    out.sort_by_key(|g| (std::cmp::Reverse(g.dias_sin_jugar), g.nombre.clone()));
    out
}

/// Folder of the Steam client, from the value its own installer writes.
pub fn steam_root() -> Option<PathBuf> {
    let path = PathBuf::from(read_string(
        HKEY_CURRENT_USER,
        w!(r"Software\Valve\Steam"),
        w!("SteamPath"),
    )?);
    (path.is_absolute() && path.join("steamapps").is_dir()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn manifest(id: u32, name: &str, last: i64) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"LastPlayed\"\t\t\"{last}\"\n\t\"SizeOnDisk\"\t\t\"1024\"\n\t\"UserConfig\"\n\t{{\n\t\t\"name\"\t\t\"otro\"\n\t}}\n}}\n"
        )
    }

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let second = dir.path().join("Biblioteca ñ");
        for lib in [dir.path().to_path_buf(), second.clone()] {
            fs::create_dir_all(lib.join("steamapps")).unwrap();
        }
        let path = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            dir.path().join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\" \"{}\"\n\"apps\"\n{{\n\"10\" \"5\"\n}}\n}}\n\"1\"\n{{\n\"path\" \"{}\"\n}}\n}}",
                path(dir.path()),
                path(&second)
            ),
        )
        .unwrap();
        fs::write(
            dir.path().join("steamapps/appmanifest_10.acf"),
            manifest(10, "Juego \\\"A\\\"", NOW - 100 * DAY),
        )
        .unwrap();
        fs::write(
            second.join("steamapps/appmanifest_20.acf"),
            manifest(20, "Juego B", NOW - 89 * DAY),
        )
        .unwrap();
        fs::write(
            second.join("steamapps/appmanifest_30.acf"),
            manifest(30, "Nunca jugado", 0),
        )
        .unwrap();
        fs::write(
            second.join("steamapps/appmanifest_228980.acf"),
            manifest(REDISTRIBUTABLES, "Redistribuibles", 0),
        )
        .unwrap();
        fs::write(second.join("steamapps/appmanifest_40.acf"), "roto {{{").unwrap();
        dir
    }

    #[test]
    fn lists_games_of_every_library_and_suggests_the_unplayed_ones() {
        let dir = fixture();
        let games = installed_games(dir.path(), NOW, 90);
        let ids: Vec<u32> = games.iter().map(|g| g.app_id).collect();
        assert_eq!(ids, [10, 20, 30]);
        assert_eq!(games[0].nombre, "Juego \"A\"");
        assert_eq!(games[0].size_bytes, 1024);
        assert_eq!(
            games.iter().map(|g| g.sugerido).collect::<Vec<_>>(),
            [true, false, false]
        );
        assert_eq!(games[2].ultima_partida, None);
        assert!(games[1].biblioteca.ends_with("Biblioteca ñ"));
    }

    #[test]
    fn the_threshold_is_the_chosen_number_of_days() {
        let dir = fixture();
        let suggested = |days| {
            installed_games(dir.path(), NOW, days)
                .iter()
                .filter(|g| g.sugerido)
                .count()
        };
        assert_eq!(suggested(89), 2);
        assert_eq!(suggested(101), 0);
    }

    #[test]
    fn a_session_in_the_future_is_not_trusted() {
        let game = parse_manifest(&manifest(1, "X", NOW + DAY), Path::new(r"C:\S"), NOW, 1);
        assert_eq!(game.unwrap().ultima_partida, None);
    }

    #[test]
    fn a_missing_steam_gives_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        assert!(installed_games(dir.path(), NOW, 90).is_empty());
    }

    #[test]
    fn listing_games_changes_nothing_on_disk() {
        let dir = fixture();
        let snapshot = || {
            let mut files = Vec::new();
            let mut stack = vec![dir.path().to_path_buf()];
            while let Some(d) = stack.pop() {
                for e in fs::read_dir(d).unwrap().flatten() {
                    if e.path().is_dir() {
                        stack.push(e.path());
                    }
                    files.push((e.path(), fs::read(e.path()).ok()));
                }
            }
            files.sort();
            files
        };
        let before = snapshot();
        installed_games(dir.path(), NOW, 1);
        assert_eq!(before, snapshot());
    }
}

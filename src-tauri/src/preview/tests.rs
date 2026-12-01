use super::*;
use std::io::Write;
use tempfile::TempDir;

fn never() -> bool {
    false
}

fn write(dir: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn only_absolute_plain_paths_are_accepted() {
    for ok in [
        r"C:\Users\a\file.txt",
        "C:/Users/a/file.txt",
        r"\\server\share\a.txt",
    ] {
        assert!(validate_path(ok).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "file.txt",
        r"..\file.txt",
        r"C:\a\..\b.txt",
        r"\\.\PhysicalDrive0",
        r"\\?\C:\a.txt",
        r"\\.\C:\a.txt",
        r"C:\a.txt:stream",
        r"C:\a\b*.txt",
        r"\\server\a.txt",
        "C:\\a\u{0}.txt",
    ] {
        assert!(validate_path(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn programs_and_scripts_are_never_offered_to_open() {
    for name in [
        "a.exe", "a.BAT", "a.ps1", "a.vbs", "a.js", "a.msi", "a.lnk", "a.reg", "a.exe ", "a.exe.",
        "noext",
    ] {
        assert!(is_runnable(Path::new(name)), "{name}");
    }
    for name in ["a.txt", "a.png", "a.pdf", "a.mp4"] {
        assert!(!is_runnable(Path::new(name)), "{name}");
    }
}

#[test]
fn open_default_refuses_a_program_before_asking_windows() {
    let dir = TempDir::new().unwrap();
    let exe = write(&dir, "tool.exe", b"MZ");
    assert_eq!(
        open_default(&exe).unwrap_err(),
        "[[errors.preview.cannotOpen]]"
    );
    let folder = dir.path().join("sub");
    std::fs::create_dir(&folder).unwrap();
    assert!(open_default(&folder).is_err());
}

#[test]
fn a_big_text_is_cut_at_the_limit() {
    let dir = TempDir::new().unwrap();
    let body = "linea de texto\n".repeat(40_000);
    let path = write(&dir, "big.log", body.as_bytes());
    let p = preview(&path, &never).unwrap();
    assert_eq!(p.kind, Kind::Text);
    assert!(p.truncated);
    assert_eq!(p.size, body.len() as u64);
    let shown = p.text.unwrap();
    assert!(shown.len() <= TEXT_LIMIT && shown.len() > TEXT_LIMIT - 64);
}

#[test]
fn a_small_text_is_whole_and_html_stays_text() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "page.html", b"<script>alert(1)</script>");
    let p = preview(&path, &never).unwrap();
    assert_eq!((p.kind, p.truncated), (Kind::Text, false));
    assert_eq!(p.text.as_deref(), Some("<script>alert(1)</script>"));
    assert!(p.image.is_none());
}

#[test]
fn the_content_decides_not_the_name() {
    let dir = TempDir::new().unwrap();
    let mut exe = b"MZ\x90\0".to_vec();
    exe.extend([0u8; 64]);
    let fake = write(&dir, "notes.txt", &exe);
    assert_eq!(preview(&fake, &never).unwrap().kind, Kind::Other);
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(2u32.to_be_bytes());
    png.extend(3u32.to_be_bytes());
    let real = write(&dir, "picture.dat", &png);
    let p = preview(&real, &never).unwrap();
    assert_eq!((p.kind, p.width, p.height), (Kind::Image, Some(2), Some(3)));
    assert!(p.image.unwrap().starts_with("data:image/png;base64,"));
}

#[test]
fn a_decompression_bomb_is_not_sent() {
    let dir = TempDir::new().unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(60_000u32.to_be_bytes());
    png.extend(60_000u32.to_be_bytes());
    let path = write(&dir, "bomb.png", &png);
    let p = preview(&path, &never).unwrap();
    assert_eq!(p.kind, Kind::Image);
    assert!(p.image.is_none());
    assert_eq!(p.note, Some("imageHuge"));
}

#[test]
fn svg_is_shown_as_text_never_as_an_image() {
    let dir = TempDir::new().unwrap();
    let path = write(
        &dir,
        "a.svg",
        b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>",
    );
    let p = preview(&path, &never).unwrap();
    assert_eq!(p.kind, Kind::Text);
    assert!(p.image.is_none());
}

#[test]
fn a_file_another_program_holds_still_shows() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "held.txt", b"hello");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0)
        .open(&path)
        .unwrap();
    assert_eq!(
        preview(&path, &never).unwrap().text.as_deref(),
        Some("hello")
    );
    drop(held);
}

#[test]
fn a_locked_file_says_so() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "locked.txt", b"secret");
    let mut held = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    held.write_all(b"x").unwrap();
    assert_eq!(
        preview(&path, &never).unwrap_err(),
        "[[errors.preview.locked]]"
    );
}

#[test]
fn a_missing_file_and_a_folder_are_refused() {
    let dir = TempDir::new().unwrap();
    assert_eq!(
        preview(&dir.path().join("none.txt"), &never).unwrap_err(),
        "[[errors.pathGone]]"
    );
    assert_eq!(
        preview(dir.path(), &never).unwrap_err(),
        "[[errors.preview.notFile]]"
    );
}

#[test]
fn placeholders_and_links_are_classified_without_reading() {
    assert_eq!(
        placeholder_kind(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0),
        Some(Kind::Cloud)
    );
    assert_eq!(
        placeholder_kind(FILE_ATTRIBUTE_RECALL_ON_OPEN.0),
        Some(Kind::Cloud)
    );
    assert_eq!(
        placeholder_kind(FILE_ATTRIBUTE_OFFLINE.0),
        Some(Kind::Cloud)
    );
    assert_eq!(
        placeholder_kind(FILE_ATTRIBUTE_REPARSE_POINT.0),
        Some(Kind::Unsupported)
    );
    assert_eq!(placeholder_kind(0x20), None);
}

#[test]
fn base64_matches_the_known_vectors() {
    assert_eq!(data_url("a/b", b""), "data:a/b;base64,");
    assert_eq!(data_url("a/b", b"f"), "data:a/b;base64,Zg==");
    assert_eq!(data_url("a/b", b"fo"), "data:a/b;base64,Zm8=");
    assert_eq!(data_url("a/b", b"foobar"), "data:a/b;base64,Zm9vYmFy");
}

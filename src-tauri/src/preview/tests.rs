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

fn set_offline(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a path of our own temporary folder that ends in a NUL.
    unsafe {
        windows::Win32::Storage::FileSystem::SetFileAttributesW(
            windows::core::PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(
                FILE_ATTRIBUTE_OFFLINE.0 | 0x20,
            ),
        )
        .unwrap();
    }
}

#[test]
fn an_offline_file_is_described_and_never_opened() {
    let dir = TempDir::new().unwrap();
    for name in ["cloud.txt", "cloud.mp4", "cloud.png"] {
        let path = write(&dir, name, b"secret content");
        set_offline(&path);
        // Nobody else may open it: any attempt to read it would fail with "locked".
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path);
        let p = preview(&path, &never).unwrap();
        assert_eq!(p.kind, Kind::Cloud, "{name}");
        assert!(p.text.is_none() && p.image.is_none(), "{name}");
        assert!(p.media.is_none() && p.thumbnail.is_none(), "{name}");
        // It is not offered to open: that would bring it down.
        assert_eq!(
            open_default(&path).unwrap_err(),
            "[[errors.preview.cannotOpen]]"
        );
        drop(held);
    }
}

#[test]
fn a_denied_and_a_locked_open_say_so() {
    let denied = std::io::Error::from_raw_os_error(5);
    assert_eq!(open_error(&denied), "[[errors.preview.denied]]");
    for code in [32, 33] {
        let e = std::io::Error::from_raw_os_error(code);
        assert_eq!(open_error(&e), "[[errors.preview.locked]]");
    }
}

#[test]
fn a_new_session_wins_even_if_its_counter_starts_over() {
    let latest = Latest::new();
    latest.claim("window-1", 41);
    latest.claim("window-1", 42);
    assert!(latest.is_current("window-1", 42));
    assert!(!latest.is_current("window-1", 41));
    // The window is created again: its counter is 1 again, and it is the one that counts.
    latest.claim("window-2", 1);
    assert!(latest.is_current("window-2", 1));
    assert!(!latest.is_current("window-1", 42));
    latest.claim("window-2", 2);
    assert!(!latest.is_current("window-2", 1));
}

#[test]
fn only_the_closed_list_of_files_can_be_opened() {
    for ok in [
        "a.txt", "b.pdf", "c.docx", "d.png", "e.mp3", "f.mp4", "g.xlsx", "FOTO.JPG", "a.TXT",
        "B.Pdf",
    ] {
        assert!(may_open(Path::new(ok)), "{ok}");
    }
    for no in [
        "noext",
        "a.txt.",
        "a.txt ",
        "a.txt:stream",
        "a.{0002E510-0000-0000-C000-000000000046}",
        "a.docm",
        "a.doc",
        "a.XLS",
        "a.ppt",
        "a.svg",
        "a.html",
        "a.xml",
        "a.zip",
        "a.xyz",
        "a.exe",
        "a.js",
        "a.url",
        "a.cpl",
    ] {
        assert!(!may_open(Path::new(no)), "{no}");
    }
}

#[test]
fn a_named_pipe_through_a_share_is_not_a_path() {
    assert!(validate_path(r"\\server\pipe\lsarpc").is_err());
    assert!(validate_path(r"\\server\PIPE\x\y").is_err());
    assert!(validate_path(r"\\server\mailslot\x\y").is_err());
    assert!(validate_path(r"\\server\data\x.txt").is_ok());
}

/// A one-page PDF of 200 × 100 points with a black box, written byte by byte.
fn minimal_pdf() -> Vec<u8> {
    let content = b"0 0 0 rg 20 20 160 60 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_string(),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            String::from_utf8_lossy(content)
        ),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn the_first_page_of_a_pdf_is_shown_as_a_png() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "doc.pdf", &minimal_pdf());
    let p = preview(&path, &never).unwrap();
    assert_eq!(p.kind, Kind::Pdf);
    let image = p.image.expect("the page as an image");
    assert!(
        image.starts_with("data:image/png;base64,"),
        "{}",
        &image[..40]
    );
    // 200 × 100 points at 96 DPI keep their shape.
    let (w, h) = (p.width.unwrap(), p.height.unwrap());
    assert!(w > h && w <= 1600, "{w} × {h}");
}

#[test]
fn a_pdf_windows_cannot_draw_falls_back_to_the_thumbnail_and_properties() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "broken.pdf", b"%PDF-1.4\nnot really a pdf\n");
    let p = preview(&path, &never).unwrap();
    assert_eq!(p.kind, Kind::Pdf);
    assert!(p.image.is_none());
    assert_eq!(p.size, 26);
}

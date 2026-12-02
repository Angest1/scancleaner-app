//! Quick look at a file: what is inside it, read-only and bounded. The file is opened once, what
//! it is is checked on that handle, and no more than the limit of its type is read. A cloud
//! placeholder or a link is never read, and nothing here runs a file: only the explicit "open"
//! asks Windows to, and never for a program or a script.

mod image;
mod pdf;
mod shell;
mod text;

use std::ffi::c_void;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FileStandardInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_NO_RECALL,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_SEQUENTIAL_SCAN, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FILE_STANDARD_INFO,
};

use crate::duplicates::files::{is_readable, long};
use crate::scanner::fallback_walk::filetime_to_unix_secs;
pub use shell::Media;

/// Text shown from the start of a file.
pub const TEXT_LIMIT: usize = 256 * 1024;
/// Largest image read and sent to the window.
pub const IMAGE_MAX_BYTES: u64 = 50 * 1024 * 1024;
/// Largest picture, in pixels, the window is asked to decode.
pub const IMAGE_MAX_PIXELS: u64 = 40_000_000;

const CLOUD: u32 = FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

/// Extensions that run code, or that carry a script, whatever the file holds.
const RUNNABLE: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "psd1",
    "ps1xml",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "msi",
    "msp",
    "mst",
    "scr",
    "lnk",
    "hta",
    "reg",
    "pif",
    "cpl",
    "dll",
    "sys",
    "jar",
    "url",
    "appx",
    "msix",
    "appxbundle",
    "msixbundle",
    "application",
    "gadget",
    "inf",
    "scf",
    "msc",
    "chm",
    "py",
    "pyw",
    "sh",
    "docm",
    "xlsm",
    "pptm",
    "diagcab",
    "settingcontent-ms",
];
const TEXT_EXT: &[&str] = &[
    "txt",
    "md",
    "markdown",
    "log",
    "json",
    "jsonc",
    "xml",
    "yml",
    "yaml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "csv",
    "tsv",
    "html",
    "htm",
    "css",
    "scss",
    "svg",
    "ts",
    "tsx",
    "jsx",
    "mjs",
    "cjs",
    "rs",
    "c",
    "h",
    "cpp",
    "hpp",
    "cs",
    "java",
    "kt",
    "go",
    "rb",
    "php",
    "sql",
    "lua",
    "swift",
    "gitignore",
    "env",
    "properties",
    "gradle",
    "tex",
    "srt",
    "vtt",
    "diff",
    "patch",
    "rst",
];
const MEDIA_EXT: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "aac", "wma", "aiff", "mp4", "m4v", "mkv",
    "avi", "mov", "wmv", "webm", "mpg", "mpeg", "flv", "3gp", "mts", "m2ts",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Image,
    Text,
    Pdf,
    Media,
    Other,
    /// A cloud placeholder: nothing was read.
    Cloud,
    /// A link or another reparse point: nothing was read.
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub allocated: Option<u64>,
    pub created: Option<i64>,
    pub modified: Option<i64>,
    pub accessed: Option<i64>,
    pub text: Option<String>,
    pub truncated: bool,
    pub encoding: Option<&'static str>,
    /// A `data:` URL of the image itself.
    pub image: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub media: Option<Media>,
    /// A `data:` URL of the thumbnail Windows gave.
    pub thumbnail: Option<String>,
    /// Why something that could be shown is not: a key under `preview.note` of the texts.
    pub note: Option<&'static str>,
    /// The file can be opened with its default app.
    pub can_open: bool,
}

/// Which request is the newest. A window that is created again starts with a new session, and the
/// newest session wins, so a counter that starts over never leaves a request waiting for ever.
pub struct Latest(std::sync::Mutex<(String, u64)>);

impl Latest {
    pub const fn new() -> Self {
        Self(std::sync::Mutex::new((String::new(), 0)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (String, u64)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn claim(&self, session: &str, id: u64) {
        let mut g = self.lock();
        if g.0 != session {
            *g = (session.to_string(), id);
        } else if id > g.1 {
            g.1 = id;
        }
    }

    pub fn is_current(&self, session: &str, id: u64) -> bool {
        let g = self.lock();
        g.0 == session && g.1 == id
    }
}

impl Default for Latest {
    fn default() -> Self {
        Self::new()
    }
}

/// A path from the window: absolute, of a drive or a share, never a device or a stream.
pub fn validate_path(raw: &str) -> Result<PathBuf, String> {
    let bad = || Err("[[errors.preview.badPath]]".to_string());
    if raw.is_empty() || raw.len() > 32_000 || raw.chars().any(|c| c.is_control()) {
        return bad();
    }
    let norm = raw.replace('/', "\\");
    if norm.starts_with(r"\\.\") || norm.starts_with(r"\\?\") || norm.starts_with(r"\??\") {
        return bad();
    }
    let drive = {
        let b = norm.as_bytes();
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
    };
    let share =
        norm.starts_with(r"\\") && norm[2..].split('\\').filter(|s| !s.is_empty()).count() >= 3;
    if !(drive || share) {
        return bad();
    }
    // A colon after the drive is a data stream; the rest cannot be in a Windows name.
    let rest = if drive { &norm[2..] } else { &norm[..] };
    if rest.contains([':', '*', '?', '"', '<', '>', '|']) {
        return bad();
    }
    // A named pipe or a mail slot is not a file, even when it is reached through a share.
    if share {
        let name = norm[2..]
            .split('\\')
            .filter(|s| !s.is_empty())
            .nth(1)
            .unwrap_or("");
        if name.eq_ignore_ascii_case("pipe") || name.eq_ignore_ascii_case("mailslot") {
            return bad();
        }
    }
    let path = PathBuf::from(&norm);
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return bad();
    }
    Ok(path)
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| {
            e.to_string_lossy()
                .trim_end_matches([' ', '.'])
                .to_ascii_lowercase()
        })
        .unwrap_or_default()
}

/// Whether opening the file would run something: a program, a script or a macro document.
pub fn is_runnable(path: &Path) -> bool {
    let ext = extension(path);
    if ext.is_empty() || RUNNABLE.contains(&ext.as_str()) {
        return true;
    }
    std::env::var("PATHEXT").is_ok_and(|v| {
        v.split(';')
            .any(|e| e.trim().trim_start_matches('.').eq_ignore_ascii_case(&ext))
    })
}

/// The only files that can be opened from here: documents without macros, pictures, sound, video
/// and plain text. Everything else is only shown in Explorer.
const OPENABLE: &[&str] = &[
    "txt", "md", "log", "csv", "tsv", "json", "yml", "yaml", "pdf", "docx", "xlsx", "pptx", "odt",
    "ods", "odp", "rtf", "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "tif", "tiff", "heic",
    "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "aac", "wma", "aiff", "mp4", "m4v", "mkv",
    "avi", "mov", "wmv", "webm", "mpg", "mpeg",
];

/// Whether the file may be opened with its default app. The name is taken as it is: no extension,
/// a dot or a space at the end, a stream or a CLSID in the extension are all a no.
pub fn may_open(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return false;
    };
    if name.ends_with(['.', ' ']) || name.contains([':', '{', '}']) {
        return false;
    }
    let Some(ext) = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) else {
        return false;
    };
    if !OPENABLE.contains(&ext.as_str()) || is_runnable(path) {
        return false;
    }
    // Windows has the last word on an association it knows to be dangerous.
    let dotted: Vec<u16> = format!(".{ext}\0").encode_utf16().collect();
    // SAFETY: NUL-terminated and alive for the call.
    !unsafe { windows::Win32::UI::Shell::AssocIsDangerous(windows::core::PCWSTR(dotted.as_ptr())) }
        .as_bool()
}

struct Facts {
    attributes: u32,
    size: u64,
    allocated: Option<u64>,
    created: Option<i64>,
    modified: Option<i64>,
    accessed: Option<i64>,
}

fn secs(ft: windows::Win32::Foundation::FILETIME) -> Option<i64> {
    let v = (i64::from(ft.dwHighDateTime) << 32) | i64::from(ft.dwLowDateTime);
    (v > 0).then(|| filetime_to_unix_secs(v)).filter(|s| *s > 0)
}

/// What the handle says, not what the path said a moment ago.
fn facts_of_handle(file: &File) -> Result<Facts, String> {
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle lives as long as `file` is borrowed and the buffer is ours.
    unsafe { GetFileInformationByHandle(handle, &mut info) }.map_err(|e| e.to_string())?;
    let mut std = FILE_STANDARD_INFO::default();
    // SAFETY: as above, with the size of the structure the class asks for.
    let allocated = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileStandardInfo,
            (&raw mut std).cast::<c_void>(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .ok()
    .and_then(|()| u64::try_from(std.AllocationSize).ok());
    Ok(Facts {
        attributes: info.dwFileAttributes,
        size: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        allocated,
        created: secs(info.ftCreationTime),
        modified: secs(info.ftLastWriteTime),
        accessed: secs(info.ftLastAccessTime),
    })
}

fn open_error(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(5) => "[[errors.preview.denied]]".into(),
        Some(32 | 33) => "[[errors.preview.locked]]".into(),
        Some(2 | 3) => "[[errors.pathGone]]".into(),
        _ => crate::msg!("errors.preview.failed", e = e),
    }
}

fn blank(path: &Path, kind: Kind, f: &Facts) -> Preview {
    Preview {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        kind,
        size: f.size,
        allocated: f.allocated,
        created: f.created,
        modified: f.modified,
        accessed: f.accessed,
        text: None,
        truncated: false,
        encoding: None,
        image: None,
        width: None,
        height: None,
        media: None,
        thumbnail: None,
        note: None,
        can_open: false,
    }
}

/// Facts of a file that is not opened: a link or a placeholder is described, never read.
fn facts_of_path(path: &Path) -> Result<Facts, String> {
    use std::os::windows::fs::MetadataExt;
    let m = std::fs::symlink_metadata(long(path)).map_err(|e| open_error(&e))?;
    let ft = |v: u64| {
        secs(windows::Win32::Foundation::FILETIME {
            dwLowDateTime: v as u32,
            dwHighDateTime: (v >> 32) as u32,
        })
    };
    Ok(Facts {
        attributes: m.file_attributes(),
        size: m.len(),
        allocated: None,
        created: ft(m.creation_time()),
        modified: ft(m.last_write_time()),
        accessed: ft(m.last_access_time()),
    })
}

fn not_a_file(attrs: u32) -> bool {
    attrs & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0 != 0
}

fn placeholder_kind(attrs: u32) -> Option<Kind> {
    if attrs & CLOUD != 0 {
        Some(Kind::Cloud)
    } else if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        Some(Kind::Unsupported)
    } else {
        None
    }
}

/// Reads up to `max` bytes from the current position.
fn read_up_to(file: &mut File, max: usize) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    file.by_ref()
        .take(max as u64)
        .read_to_end(&mut buf)
        .map_err(|e| open_error(&e))?;
    Ok(buf)
}

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 32);
    out.push_str("data:");
    out.push_str(mime);
    out.push_str(";base64,");
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            ABC[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            ABC[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Binary formats that are never text, whatever their name.
fn binary_signature(head: &[u8]) -> bool {
    const SIGNATURES: &[&[u8]] = &[
        b"MZ",
        b"PK\x03\x04",
        b"\x7fELF",
        b"\xD0\xCF\x11\xE0",
        b"Rar!",
        b"7z\xBC\xAF",
        b"\x1F\x8B",
        b"%PDF",
    ];
    SIGNATURES.iter().any(|s| head.starts_with(s))
}

fn media_signature(head: &[u8]) -> bool {
    head.starts_with(b"ID3")
        || head.starts_with(b"OggS")
        || head.starts_with(b"fLaC")
        || head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3])
        || (head.len() >= 12 && &head[4..8] == b"ftyp")
        || (head.len() >= 12
            && &head[..4] == b"RIFF"
            && (&head[8..12] == b"WAVE" || &head[8..12] == b"AVI "))
}

/// What the file is and everything the window may show about it. `stale` says the window already
/// asked for another file, so the slow steps are skipped.
pub fn preview(path: &Path, stale: &dyn Fn() -> bool) -> Result<Preview, String> {
    let meta = facts_of_path(path)?;
    if not_a_file(meta.attributes) {
        return Err("[[errors.preview.notFile]]".into());
    }
    // Placeholders and links are described from the path and never opened.
    if let Some(kind) = placeholder_kind(meta.attributes) {
        return Ok(blank(path, kind, &meta));
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0)
        .custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT.0
                | FILE_FLAG_OPEN_NO_RECALL.0
                | FILE_FLAG_SEQUENTIAL_SCAN.0,
        )
        .open(long(path))
        .map_err(|e| open_error(&e))?;
    // The same questions again on the handle: it is the file that will be read.
    let facts = facts_of_handle(&file)?;
    if !is_readable(facts.attributes) {
        let kind = placeholder_kind(facts.attributes).unwrap_or(Kind::Unsupported);
        return Ok(blank(path, kind, &facts));
    }
    let ext = extension(path);
    let head = read_up_to(&mut file, TEXT_LIMIT)?;
    let cut = facts.size > head.len() as u64;
    let mut out = blank(path, Kind::Other, &facts);
    out.can_open = may_open(path);

    if let Some(format) = image::sniff(&head) {
        out.kind = Kind::Image;
        return Ok(image_of(out, format, &head, &mut file, facts.size, stale));
    }
    if head.starts_with(b"%PDF") {
        out.kind = Kind::Pdf;
        // The first page, drawn from the bytes of this handle, within the limits of an image.
        if facts.size <= IMAGE_MAX_BYTES && !stale() {
            let bytes = file
                .seek(SeekFrom::Start(0))
                .map_err(|e| e.to_string())
                .and_then(|_| read_up_to(&mut file, IMAGE_MAX_BYTES as usize + 1));
            drop(file);
            if let Some(page) = bytes
                .ok()
                .filter(|b| b.len() as u64 <= IMAGE_MAX_BYTES)
                .and_then(pdf::first_page)
            {
                out.image = Some(data_url("image/png", &page.png));
                out.width = Some(page.width);
                out.height = Some(page.height);
                return Ok(out);
            }
        }
        // Otherwise the thumbnail and the properties, as before.
        if !stale() {
            out.thumbnail = shell::thumbnail(path);
        }
        return Ok(out);
    }
    if MEDIA_EXT.contains(&ext.as_str()) || media_signature(&head) {
        out.kind = Kind::Media;
        drop(file);
        if !stale() {
            out.media = shell::media_facts(path);
            out.thumbnail = shell::thumbnail(path);
        }
        return Ok(out);
    }
    if !binary_signature(&head) {
        let known = TEXT_EXT.contains(&ext.as_str());
        if let Some(d) = text::decode(&head, cut, known) {
            out.kind = Kind::Text;
            out.text = Some(d.text);
            out.truncated = cut;
            out.encoding = Some(d.encoding.label());
        }
    }
    Ok(out)
}

fn image_of(
    mut out: Preview,
    format: image::Format,
    head: &[u8],
    file: &mut File,
    size: u64,
    stale: &dyn Fn() -> bool,
) -> Preview {
    let Some((w, h)) = image::dimensions(format, head) else {
        out.note = Some("imageUnreadable");
        return out;
    };
    out.width = Some(w);
    out.height = Some(h);
    if size > IMAGE_MAX_BYTES {
        out.note = Some("imageTooBig");
    } else if u64::from(w) * u64::from(h) > IMAGE_MAX_PIXELS {
        out.note = Some("imageHuge");
    } else if !stale() {
        let bytes = file
            .seek(SeekFrom::Start(0))
            .map_err(|e| e.to_string())
            .and_then(|_| read_up_to(file, IMAGE_MAX_BYTES as usize + 1));
        match bytes {
            Ok(b) if b.len() as u64 <= IMAGE_MAX_BYTES => {
                out.image = Some(data_url(format.mime(), &b));
            }
            _ => out.note = Some("imageUnreadable"),
        }
    }
    out
}

/// Opens the file with its default app, if it is a plain file that is not a program or a script.
pub fn open_default(path: &Path) -> Result<(), String> {
    let meta = facts_of_path(path)?;
    if not_a_file(meta.attributes) || placeholder_kind(meta.attributes).is_some() {
        return Err("[[errors.preview.cannotOpen]]".into());
    }
    if !may_open(path) {
        return Err("[[errors.preview.cannotOpen]]".into());
    }
    shell::open_default(path)
}

#[cfg(test)]
mod tests;

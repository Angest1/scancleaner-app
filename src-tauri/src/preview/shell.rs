//! What the Windows shell knows about a file: its media properties, its thumbnail and the default
//! app. Every call runs on a thread of its own with COM and a time limit, so a slow handler never
//! holds the window. What cannot be had in time is "not available", never made up.

use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_FASTPROPERTIESONLY, PROPERTYKEY,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, ShellExecuteW, SIIGBF,
    SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const LIMIT: Duration = Duration::from_secs(4);
/// Threads that did not answer in time stay behind; past this many nothing new is asked.
const MAX_STUCK: usize = 4;
static BUSY: AtomicUsize = AtomicUsize::new(0);
const THUMB: i32 = 256;

/// Counts a shell thread for as long as it lives, even if its job panics.
struct Busy;

impl Busy {
    fn enter() -> Option<Self> {
        if BUSY.load(Ordering::SeqCst) >= MAX_STUCK {
            return None;
        }
        BUSY.fetch_add(1, Ordering::SeqCst);
        Some(Self)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, Ordering::SeqCst);
    }
}

pub enum Outcome<T> {
    Done(T),
    TimedOut,
    Unavailable,
}

/// Runs `job` on a thread with COM.
pub fn run_outcome<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Outcome<T> {
    let Some(busy) = Busy::enter() else {
        return Outcome::Unavailable;
    };
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("preview-shell".into())
        .spawn(move || {
            let _busy = busy;
            // SAFETY: balanced below on this same thread, after `job` dropped its COM objects.
            let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let value = job();
            if init.is_ok() {
                unsafe { CoUninitialize() };
            }
            let _ = tx.send(value);
        });
    if spawned.is_err() {
        return Outcome::Unavailable;
    }
    match rx.recv_timeout(LIMIT) {
        Ok(v) => Outcome::Done(v),
        Err(_) => Outcome::TimedOut,
    }
}

/// `None`: it did not finish in time or could not start.
pub fn run_with_com<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    match run_outcome(job) {
        Outcome::Done(v) => Some(v),
        _ => None,
    }
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
}

const fn key(set: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY {
        fmtid: GUID::from_u128(set),
        pid,
    }
}

const MEDIA_SET: u128 = 0x64440490_4C8B_11D1_8B70_080036B11A03;
const VIDEO_SET: u128 = 0x64440491_4C8B_11D1_8B70_080036B11A03;
const DURATION: PROPERTYKEY = key(MEDIA_SET, 3);
const AUDIO_FORMAT: PROPERTYKEY = key(MEDIA_SET, 2);
const AUDIO_BITRATE: PROPERTYKEY = key(MEDIA_SET, 4);
const FRAME_WIDTH: PROPERTYKEY = key(VIDEO_SET, 3);
const FRAME_HEIGHT: PROPERTYKEY = key(VIDEO_SET, 4);
const VIDEO_CODEC: PROPERTYKEY = key(VIDEO_SET, 10);
const VIDEO_BITRATE: PROPERTYKEY = key(VIDEO_SET, 8);

/// Media properties from the property store, without asking for anything slow.
pub fn media_facts(path: &Path) -> Option<Media> {
    let path = path.to_path_buf();
    run_with_com(move || read_media(&path)).flatten()
}

fn read_media(path: &Path) -> Option<Media> {
    let w = wide(path);
    // SAFETY: `w` is NUL-terminated and outlives the call.
    let store: IPropertyStore = unsafe {
        SHGetPropertyStoreFromParsingName(PCWSTR(w.as_ptr()), None, GPS_FASTPROPERTIESONLY)
    }
    .ok()?;
    let get = |k: &PROPERTYKEY| unsafe { store.GetValue(k) }.ok();
    let number = |k: &PROPERTYKEY| get(k).and_then(|v| u64::try_from(&v).ok());
    let text = |k: &PROPERTYKEY| {
        get(k)
            .and_then(|v| windows::core::BSTR::try_from(&v).ok())
            .map(|b| b.to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let small = |k: &PROPERTYKEY| {
        number(k)
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v > 0)
    };
    let media = Media {
        // 100 ns units.
        duration_ms: number(&DURATION).map(|d| d / 10_000).filter(|d| *d > 0),
        width: small(&FRAME_WIDTH),
        height: small(&FRAME_HEIGHT),
        codec: text(&VIDEO_CODEC).or_else(|| text(&AUDIO_FORMAT)),
        bitrate: small(&VIDEO_BITRATE).or_else(|| small(&AUDIO_BITRATE)),
    };
    let any = media.duration_ms.is_some()
        || media.width.is_some()
        || media.codec.is_some()
        || media.bitrate.is_some();
    any.then_some(media)
}

/// The thumbnail Windows has or can make for the file, never an icon, as a BMP data URL.
pub fn thumbnail(path: &Path) -> Option<String> {
    let path = path.to_path_buf();
    let bmp = run_with_com(move || read_thumbnail(&path)).flatten()?;
    Some(super::data_url("image/bmp", &bmp))
}

fn read_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let w = wide(path);
    // SAFETY: as above.
    let item: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None) }.ok()?;
    let flags = SIIGBF(SIIGBF_THUMBNAILONLY.0 | SIIGBF_BIGGERSIZEOK.0);
    let bitmap = unsafe {
        item.GetImage(
            SIZE {
                cx: THUMB,
                cy: THUMB,
            },
            flags,
        )
    }
    .ok()?;
    let out = bitmap_to_bmp(bitmap);
    // SAFETY: the bitmap is ours and no longer used.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
    }
    out
}

fn bitmap_to_bmp(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut info = BITMAP::default();
    // SAFETY: the buffer is a BITMAP and its size is passed.
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(bitmap.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut info).cast::<c_void>()),
        )
    };
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    if got == 0 || w <= 0 || h <= 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    // SAFETY: `pixels` holds `h` lines of 32 bits and the screen context is released below.
    let lines = unsafe {
        let dc = GetDC(HWND::default());
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            h as u32,
            Some(pixels.as_mut_ptr().cast::<c_void>()),
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(HWND::default(), dc);
        lines
    };
    if lines == 0 {
        return None;
    }
    // A thumbnail is painted on the window's own background, so it is made opaque.
    for px in pixels.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    let offset = 14 + size_of::<BITMAPINFOHEADER>() as u32;
    let mut bmp = Vec::with_capacity(offset as usize + pixels.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(offset + pixels.len() as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&offset.to_le_bytes());
    let head = &header.bmiHeader;
    bmp.extend_from_slice(&head.biSize.to_le_bytes());
    bmp.extend_from_slice(&head.biWidth.to_le_bytes());
    bmp.extend_from_slice(&head.biHeight.to_le_bytes());
    bmp.extend_from_slice(&head.biPlanes.to_le_bytes());
    bmp.extend_from_slice(&head.biBitCount.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    bmp.extend_from_slice(&pixels);
    Some(bmp)
}

/// Opens the file with the app Windows has for it. The path is a file, with no arguments.
pub fn open_default(path: &Path) -> Result<(), String> {
    let path = path.to_path_buf();
    let result = run_outcome(move || {
        let w = wide(&path);
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        // SAFETY: both strings are NUL-terminated and outlive the call.
        let code = unsafe {
            ShellExecuteW(
                HWND::default(),
                PCWSTR(verb.as_ptr()),
                PCWSTR(w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        code.0 as usize > 32
    });
    match result {
        // Slow is not failed: the app may still come up, and saying it failed would be false.
        Outcome::Done(true) | Outcome::TimedOut => Ok(()),
        _ => Err("[[errors.preview.openFailed]]".into()),
    }
}

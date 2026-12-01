//! The product name in the version information of an `.exe`. The file is never run, and a cloud
//! placeholder or a link is never opened. `.msi`, `.msix` and `.appx` have no version resource, so
//! they have no product name here and are not labeled.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

use crate::duplicates::files::{facts_at, is_readable, long};

/// Larger files are not looked at: the version information is read through a mapping of the file.
pub const MAX_BYTES: u64 = 512 * 1024 * 1024;
/// Version information of any real program is far smaller.
const MAX_INFO: u32 = 1 << 20;

/// `ProductName` of the `.exe` at `path`, if it has one and is small enough.
pub fn product_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    if !name.ends_with(".exe") {
        return None;
    }
    // `facts_at` refuses links, placeholders and folders before anything is opened.
    let facts = facts_at(path).ok()?;
    if !is_readable(facts.attributes) || facts.size == 0 || facts.size > MAX_BYTES {
        return None;
    }
    let wide: Vec<u16> = long(path)
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let file = PCWSTR(wide.as_ptr());
    // SAFETY: `file` is NUL-terminated and outlives the calls, the buffer has the size asked for,
    // and the pointers returned by `VerQueryValueW` point inside that buffer, which is not touched
    // while they are read.
    unsafe {
        let len = GetFileVersionInfoSizeW(file, None);
        if len == 0 || len > MAX_INFO {
            return None;
        }
        let mut block = vec![0u8; len as usize];
        GetFileVersionInfoW(file, 0, len, block.as_mut_ptr().cast()).ok()?;
        let mut langs = translations(&block);
        langs.extend(["040904B0", "040904E4", "000004B0"].map(String::from));
        langs.iter().find_map(|l| {
            query(&block, &format!(r"\StringFileInfo\{l}\ProductName"))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
    }
}

/// The language and code page pairs the file declares, as the 8 hex digits the string table uses.
///
/// # Safety
/// `block` must be a buffer filled by `GetFileVersionInfoW`.
unsafe fn translations(block: &[u8]) -> Vec<String> {
    let mut ptr = std::ptr::null_mut();
    let mut len = 0u32;
    let key: Vec<u16> = r"\VarFileInfo\Translation"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    if !VerQueryValueW(
        block.as_ptr().cast(),
        PCWSTR(key.as_ptr()),
        &mut ptr,
        &mut len,
    )
    .as_bool()
    {
        return Vec::new();
    }
    let pairs = (len as usize / 4).min(8);
    (0..pairs)
        .map(|n| {
            let p = ptr.cast::<u16>().add(n * 2);
            format!(
                "{:04X}{:04X}",
                p.read_unaligned(),
                p.add(1).read_unaligned()
            )
        })
        .collect()
}

/// A string of the version information.
///
/// # Safety
/// `block` must be a buffer filled by `GetFileVersionInfoW`.
unsafe fn query(block: &[u8], path: &str) -> Option<String> {
    let key: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut ptr = std::ptr::null_mut();
    let mut len = 0u32;
    if !VerQueryValueW(
        block.as_ptr().cast(),
        PCWSTR(key.as_ptr()),
        &mut ptr,
        &mut len,
    )
    .as_bool()
        || len == 0
    {
        return None;
    }
    let units = std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize);
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn a_program_with_version_information_gives_its_product_name() {
        // A copy of a program of Windows in a temporary folder: it is read, never run.
        let sys = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .unwrap();
        let dir = TempDir::new().unwrap();
        let copy = dir.path().join("Some Setup.exe");
        std::fs::copy(sys.join("System32").join("cmd.exe"), &copy).unwrap();
        let name = product_name(&copy).expect("cmd.exe has version information");
        assert!(name.contains("Windows"), "{name}");
    }

    #[test]
    fn a_file_without_version_information_or_of_another_kind_has_no_name() {
        let dir = TempDir::new().unwrap();
        let fake = dir.path().join("fake.exe");
        std::fs::write(&fake, b"not a program").unwrap();
        assert_eq!(product_name(&fake), None);
        let empty = dir.path().join("empty.exe");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(product_name(&empty), None);
        let msi = dir.path().join("a.msi");
        std::fs::write(&msi, b"x").unwrap();
        assert_eq!(product_name(&msi), None);
        assert_eq!(product_name(&dir.path().join("missing.exe")), None);
    }
}

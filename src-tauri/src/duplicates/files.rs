//! Reading files without ever bringing a cloud placeholder down, and who a file is on the disk.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FileIdInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_FLAG_SEQUENTIAL_SCAN, FILE_ID_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

use crate::cleaner::guardrails::normalize_lexical_lower;

/// Who a file is, whatever its path: every hard link of a file has the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileKey {
    pub volume: u64,
    pub id: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    pub key: FileKey,
    pub size: u64,
    /// 100 ns units since 1601, as the file system keeps it.
    pub modified: u64,
    pub attributes: u32,
    pub links: u32,
}

/// Who else may have the file open while we hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Share {
    /// Anyone: a scan never gets in the way of other programs.
    All,
    /// Nobody can change its content, but it can be renamed or deleted.
    NoWrite,
    /// Nobody can change, rename or delete it.
    ReadOnly,
}

/// Cloud placeholders and reparse points are never opened for reading, and folders are not files.
pub fn is_readable(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE.0
            | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
            | FILE_ATTRIBUTE_REPARSE_POINT.0
            | FILE_ATTRIBUTE_DIRECTORY.0)
        == 0
}

/// The path with the prefix that lifts the length limit.
pub fn long(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if s.len() >= 3 && s.as_bytes()[1] == b':' {
        PathBuf::from(format!(r"\\?\{}", s.replace('/', "\\")))
    } else {
        path.to_path_buf()
    }
}

/// Opens a file for reading. Its attributes are read first, without opening its data, and again
/// from the handle before the caller can read a byte.
pub fn open(path: &Path, share: Share) -> Result<(File, FileFacts), String> {
    let path = long(path);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !is_readable(meta.file_attributes()) {
        return Err("[[errors.duplicates.notReadable]]".into());
    }
    let share = match share {
        Share::All => FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0,
        Share::NoWrite => FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0,
        Share::ReadOnly => FILE_SHARE_READ.0,
    };
    let file = OpenOptions::new()
        .read(true)
        .share_mode(share)
        .custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT.0
                | FILE_FLAG_OPEN_NO_RECALL.0
                | FILE_FLAG_SEQUENTIAL_SCAN.0,
        )
        .open(&path)
        .map_err(|e| e.to_string())?;
    let facts = facts_of(&file)?;
    if !is_readable(facts.attributes) {
        return Err("[[errors.duplicates.notReadable]]".into());
    }
    Ok((file, facts))
}

pub fn facts_of(file: &File) -> Result<FileFacts, String> {
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open for as long as `file` is borrowed and the buffer is ours.
    unsafe { GetFileInformationByHandle(handle, &mut info) }.map_err(|e| e.to_string())?;
    let mut ids = FILE_ID_INFO::default();
    // SAFETY: as above, with the size of the structure the class asks for.
    let wide = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&raw mut ids).cast::<c_void>(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    let key = if wide.is_ok() {
        FileKey {
            volume: ids.VolumeSerialNumber,
            id: u128::from_le_bytes(ids.FileId.Identifier),
        }
    } else {
        FileKey {
            volume: u64::from(info.dwVolumeSerialNumber),
            id: (u128::from(info.nFileIndexHigh) << 32) | u128::from(info.nFileIndexLow),
        }
    };
    Ok(FileFacts {
        key,
        size: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        modified: (u64::from(info.ftLastWriteTime.dwHighDateTime) << 32)
            | u64::from(info.ftLastWriteTime.dwLowDateTime),
        attributes: info.dwFileAttributes,
        links: info.nNumberOfLinks,
    })
}

/// The facts of a path now.
pub fn facts_at(path: &Path) -> Result<FileFacts, String> {
    open(path, Share::All).map(|(_, f)| f)
}

/// The whole content of both, byte by byte, from where each one is.
pub fn same_content(a: &mut File, b: &mut File, stop: impl Fn() -> bool) -> Result<bool, String> {
    const CHUNK: usize = 1 << 20;
    let (mut x, mut y) = (vec![0u8; CHUNK], vec![0u8; CHUNK]);
    loop {
        if stop() {
            return Err("[[errors.stoppedOnExit]]".into());
        }
        let n = fill(a, &mut x)?;
        let m = fill(b, &mut y)?;
        if n != m || x[..n] != y[..m] {
            return Ok(false);
        }
        if n < CHUNK {
            return Ok(true);
        }
    }
}

/// Reads until the buffer is full or the file ends.
pub fn fill(file: &mut File, buf: &mut [u8]) -> Result<usize, String> {
    let mut n = 0;
    while n < buf.len() {
        match file.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(n)
}

/// Windows, the program folders and the folders the system reserves, on any drive. Takes a path
/// already in lower case.
pub fn is_system_place(norm_lower: &str) -> bool {
    let rest = norm_lower.get(3..).unwrap_or("");
    let top = rest.split('\\').next().unwrap_or("");
    if matches!(
        top,
        "windows"
            | "windows.old"
            | "$recycle.bin"
            | "system volume information"
            | ".scancleaner-trash"
            | "recovery"
            | "boot"
    ) || top.starts_with("program files")
        || top.starts_with("progra~")
    {
        return true;
    }
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
    ]
    .iter()
    .filter_map(std::env::var_os)
    .any(|v| inside(norm_lower, &normalize_lexical_lower(Path::new(&v))))
}

pub fn inside(norm_lower: &str, base: &str) -> bool {
    let base = base.trim_end_matches('\\');
    !base.is_empty()
        && norm_lower.starts_with(base)
        && matches!(norm_lower.as_bytes().get(base.len()), None | Some(b'\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_placeholders_links_and_folders_are_not_readable() {
        for bit in [0x1000, 0x40000, 0x400000, 0x400, 0x10] {
            assert!(!is_readable(0x20 | bit), "{bit:#x}");
        }
        assert!(is_readable(0x20));
        assert!(is_readable(0x80));
    }

    #[test]
    fn an_offline_file_is_refused_before_it_is_opened() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("cloud.bin");
        std::fs::write(&path, b"content").unwrap();
        assert!(open(&path, Share::All).is_ok());
        let wide: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str())
            .chain(Some(0))
            .collect();
        // SAFETY: a path of our own temporary folder that ends in a NUL.
        unsafe {
            windows::Win32::Storage::FileSystem::SetFileAttributesW(
                windows::core::PCWSTR(wide.as_ptr()),
                FILE_ATTRIBUTE_OFFLINE,
            )
        }
        .unwrap();
        let refused = open(&path, Share::All).unwrap_err();
        assert_eq!(refused, "[[errors.duplicates.notReadable]]");
    }

    #[test]
    fn windows_and_programs_are_system_places_on_any_drive() {
        for p in [
            r"c:\windows",
            r"d:\windows\x.dll",
            r"e:\program files (x86)\a\b.exe",
            r"c:\program files\a",
            r"c:\$recycle.bin\x",
        ] {
            assert!(is_system_place(p), "{p}");
        }
        for p in [r"c:\users\me\windows\x", r"d:\windowsapps-backup\x", r"d:\"] {
            assert!(!is_system_place(p), "{p}");
        }
    }
}

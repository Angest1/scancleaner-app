//! "Compress folder": `compact.exe /C /S:<dir> /I /Q /EXE:LZX` over a folder, after checking the real
//! disk. It frees space and loses nothing, but the files cost more CPU to read.

use std::ffi::OsString;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, SetLastError, HANDLE, WIN32_ERROR};
use windows::Win32::Storage::FileSystem::{
    GetCompressedFileSizeW, GetVolumeInformationW, FILE_ATTRIBUTE_ENCRYPTED,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

use super::{system32_exe, CREATE_NO_WINDOW};
use crate::protection::ProtectionEngine;
use crate::scanner::derived::volume_root_of_path;

const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const POLL: Duration = Duration::from_millis(250);
const TICK: Duration = Duration::from_millis(500);
/// Folders of Windows and of the installed programs: never compressed, whatever the protection says.
const SYSTEM_ROOT_NAMES: [&str; 3] = ["windows", "programdata", "$recycle.bin"];

/// What the real folder holds, measured on the disk (also its allocated size, not the index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub dir: PathBuf,
    pub files: u64,
    pub logical_bytes: u64,
    /// What the files take on the disk now (`GetCompressedFileSizeW`); `None` if any could not be read.
    pub allocated_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NotAbsolute,
    Missing,
    NotDirectory,
    DriveRoot,
    SystemFolder,
    Protected(String),
    NotNtfs,
    ReparsePoint(PathBuf),
    CloudPlaceholder(PathBuf),
    Encrypted(PathBuf),
    Unreadable(String),
}

impl Refusal {
    pub fn message(&self) -> String {
        match self {
            Self::NotAbsolute => crate::msg!("errors.nativeTools.compress.notAbsolute"),
            Self::Missing => crate::msg!("errors.nativeTools.compress.missing"),
            Self::NotDirectory => crate::msg!("errors.nativeTools.compress.notDirectory"),
            Self::DriveRoot => crate::msg!("errors.nativeTools.compress.driveRoot"),
            Self::SystemFolder => crate::msg!("errors.nativeTools.compress.systemFolder"),
            Self::Protected(reason) => {
                crate::msg!("errors.nativeTools.compress.protected", reason = reason)
            }
            Self::NotNtfs => crate::msg!("errors.nativeTools.compress.notNtfs"),
            Self::ReparsePoint(p) => {
                crate::msg!("errors.nativeTools.compress.reparse", path = p.display())
            }
            Self::CloudPlaceholder(p) => {
                crate::msg!("errors.nativeTools.compress.cloud", path = p.display())
            }
            Self::Encrypted(p) => {
                crate::msg!("errors.nativeTools.compress.encrypted", path = p.display())
            }
            Self::Unreadable(e) => crate::msg!("errors.nativeTools.compress.unreadable", e = e),
        }
    }
}

fn lexical(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn inside(path: &str, root: &str) -> bool {
    !root.is_empty()
        && (path == root
            || path
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('\\')))
}

/// `Windows`, `Program Files*` and `ProgramData` of any drive, and wherever the environment says.
pub fn is_system_folder(dir: &Path) -> bool {
    let norm = lexical(dir);
    let mut parts = norm.split('\\').skip(1);
    if let Some(first) = parts.next() {
        if SYSTEM_ROOT_NAMES.contains(&first) || first.starts_with("program files") {
            return true;
        }
    }
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
    ]
    .iter()
    .filter_map(std::env::var_os)
    .any(|v| inside(&norm, &lexical(Path::new(&v))))
}

fn is_drive_root(dir: &Path) -> bool {
    let norm = lexical(dir);
    norm.len() <= 2 || volume_root_of_path(dir).is_some_and(|v| lexical(Path::new(&v)) == norm)
}

fn is_ntfs(dir: &Path) -> bool {
    let Some(root) = volume_root_of_path(dir) else {
        return false;
    };
    let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
    let mut fs = [0u16; 32];
    unsafe { GetVolumeInformationW(PCWSTR(wide.as_ptr()), None, None, None, None, Some(&mut fs)) }
        .is_ok()
        && String::from_utf16_lossy(&fs)
            .trim_end_matches('\0')
            .eq_ignore_ascii_case("NTFS")
}

fn check_attributes(path: &Path, attributes: u32) -> Result<(), Refusal> {
    let cloud = FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    if attributes & cloud != 0 {
        return Err(Refusal::CloudPlaceholder(path.to_path_buf()));
    }
    // Junctions, symbolic links and also the files that Windows already compressed (WOF).
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(Refusal::ReparsePoint(path.to_path_buf()));
    }
    if attributes & FILE_ATTRIBUTE_ENCRYPTED.0 != 0 {
        return Err(Refusal::Encrypted(path.to_path_buf()));
    }
    Ok(())
}

/// Every check, on the real disk. It is run for the preview and again right before compressing.
pub fn validate(dir: &Path, engine: &ProtectionEngine) -> Result<Candidate, Refusal> {
    if !dir.is_absolute() || dir.to_string_lossy().starts_with(r"\\") {
        return Err(Refusal::NotAbsolute);
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|_| Refusal::Missing)?;
    check_attributes(dir, meta.file_attributes())?;
    if !meta.is_dir() {
        return Err(Refusal::NotDirectory);
    }
    if is_drive_root(dir) {
        return Err(Refusal::DriveRoot);
    }
    if is_system_folder(dir) {
        return Err(Refusal::SystemFolder);
    }
    // Also refuses a folder that holds something protected.
    let verdict = engine.is_protected(dir);
    if verdict.protected {
        return Err(Refusal::Protected(verdict.reason.unwrap_or_default()));
    }
    if !is_ntfs(dir) {
        return Err(Refusal::NotNtfs);
    }
    // The whole tree is walked anyway: each entry is checked, however deep it is.
    let ui = engine.compile_ui();
    let (mut files, mut logical_bytes) = (0u64, 0u64);
    let mut allocated_bytes = Some(0u64);
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .map_err(|e| Refusal::Unreadable(format!("{}: {e}", current.display())))?;
        for entry in entries {
            let entry = entry.map_err(|e| Refusal::Unreadable(e.to_string()))?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path)
                .map_err(|e| Refusal::Unreadable(format!("{}: {e}", path.display())))?;
            check_attributes(&path, meta.file_attributes())?;
            let verdict = ui.check(&path);
            if verdict.protected {
                return Err(Refusal::Protected(verdict.reason.unwrap_or_default()));
            }
            if meta.is_dir() {
                pending.push(path);
            } else {
                files += 1;
                logical_bytes += meta.len();
                allocated_bytes = allocated_bytes
                    .zip(compressed_size(&path))
                    .map(|(sum, size)| sum + size);
            }
        }
    }
    Ok(Candidate {
        dir: dir.to_path_buf(),
        files,
        logical_bytes,
        allocated_bytes,
    })
}

/// Bytes a file takes on the disk, as Windows says (also for compressed and WOF files). An error
/// is `None`, never 0: `INVALID_FILE_SIZE` is also a valid low half, so `GetLastError` decides.
fn compressed_size(path: &Path) -> Option<u64> {
    let s = path.as_os_str().to_string_lossy();
    let extended = if s.starts_with(r"\\?\") {
        s.into_owned()
    } else {
        format!(r"\\?\{s}")
    };
    let wide: Vec<u16> = extended.encode_utf16().chain(Some(0)).collect();
    let mut high = 0u32;
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let low = GetCompressedFileSizeW(PCWSTR(wide.as_ptr()), Some(&mut high));
        if low == u32::MAX && GetLastError() != WIN32_ERROR(0) {
            return None;
        }
        Some((u64::from(high) << 32) | u64::from(low))
    }
}

/// The real allocated size of every file under `dir`, measured on the disk. It opens no content,
/// follows no reparse point folder and brings no cloud file down. Files that Windows compressed
/// (WOF) are reparse points and are measured. A hard link counts once per name.
/// `None`: it could not be measured, or `cancel` was set. Not 0.
pub fn measure_real(dir: &Path, cancel: &AtomicBool) -> Option<u64> {
    let cloud = FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    let mut total = 0u64;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current).ok()? {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let path = entry.ok()?.path();
            let meta = std::fs::symlink_metadata(&path).ok()?;
            let attributes = meta.file_attributes();
            if attributes & cloud != 0 {
                return None;
            }
            if meta.is_dir() {
                if attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                    return None;
                }
                pending.push(path);
            } else {
                total += compressed_size(&path)?;
            }
        }
    }
    Some(total)
}

/// One argument per item, no shell. `/S:` takes the folder without a trailing backslash.
pub fn compact_args(dir: &Path) -> Vec<OsString> {
    let mut scope = OsString::from("/S:");
    scope.push(dir.as_os_str().to_string_lossy().trim_end_matches('\\'));
    vec![
        "/C".into(),
        scope,
        "/I".into(),
        "/Q".into(),
        "/EXE:LZX".into(),
    ]
}

/// A job object that ends its processes when its last handle closes (also if the app dies).
struct KillOnClose(HANDLE);

impl KillOnClose {
    fn adopt(child: &std::process::Child) -> Option<Self> {
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(info).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if set.is_err() || AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).is_err()
            {
                let _ = CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }
}

impl Drop for KillOnClose {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
    Completed,
    Cancelled,
    /// The tool ended with a code other than 0: some files may have been left as they were.
    Partial(i32),
    Failed(String),
}

/// Runs `System32\compact.exe` in the background and waits for it. `tick` receives the time so far:
/// the tool reports no progress. Cancelling stops it; what was compressed stays compressed.
pub fn run(
    root: &Path,
    dir: &Path,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Duration),
) -> RunOutcome {
    let exe = system32_exe(root, "compact.exe");
    if !exe.is_file() {
        return RunOutcome::Failed(crate::msg!(
            "errors.nativeTools.toolMissing",
            tool = exe.display()
        ));
    }
    let spawned = Command::new(&exe)
        .args(compact_args(dir))
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => return RunOutcome::Failed(crate::msg!("errors.nativeTools.openFailed", e = e)),
    };
    // Closing the app closes the job, and Windows ends the tool with it.
    let _job = KillOnClose::adopt(&child);
    let started = Instant::now();
    let mut last_tick = started;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return RunOutcome::Cancelled;
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return RunOutcome::Completed,
            Ok(Some(status)) => return RunOutcome::Partial(status.code().unwrap_or(-1)),
            Ok(None) => {}
            Err(e) => return RunOutcome::Failed(e.to_string()),
        }
        if last_tick.elapsed() >= TICK {
            last_tick = Instant::now();
            tick(started.elapsed());
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn engine_with_user_entry(dir: &Path, pattern: &Path) -> ProtectionEngine {
        let file = dir.join("protected-paths.json");
        let entry = serde_json::json!({ "entries": [{
            "id": "t1", "patron": pattern.to_string_lossy(), "tipo": "carpeta-recursiva",
            "origen": "usuario", "motivo": "test", "todasLasUnidades": false
        }]});
        fs::write(&file, entry.to_string()).unwrap();
        ProtectionEngine::load_with_user_file(&file)
    }

    fn engine() -> ProtectionEngine {
        ProtectionEngine::load_with_user_file(Path::new(r"Z:\no-such\protection.json"))
    }

    fn work() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("sc compress ")
            .tempdir()
            .unwrap()
    }

    #[test]
    fn a_plain_folder_is_accepted_and_counted_from_the_disk() {
        let tmp = work();
        let dir = tmp.path().join("plain");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), b"12345").unwrap();
        fs::write(dir.join("sub").join("b.txt"), b"123").unwrap();
        let c = validate(&dir, &engine()).unwrap();
        assert_eq!((c.files, c.logical_bytes), (2, 8));
        // Tiny files can live in the MFT and take 0 clusters: only that it was read matters.
        assert!(c.allocated_bytes.is_some());
        assert_eq!(
            c.allocated_bytes,
            measure_real(&dir, &AtomicBool::new(false))
        );
    }

    #[test]
    fn protected_paths_are_refused_and_so_are_folders_that_contain_them() {
        let tmp = work();
        let parent = tmp.path().join("parent");
        let protected = parent.join("keep");
        fs::create_dir_all(&protected).unwrap();
        let engine = engine_with_user_entry(tmp.path(), &protected);
        assert!(matches!(
            validate(&protected, &engine),
            Err(Refusal::Protected(_))
        ));
        assert!(matches!(
            validate(&parent, &engine),
            Err(Refusal::Protected(_))
        ));
    }

    #[test]
    fn a_secret_or_repository_deeper_than_the_protection_look_ahead_is_refused() {
        let tmp = work();
        for name in [".git", ".env"] {
            let dir = tmp
                .path()
                .join(format!("deep-{}", name.trim_start_matches('.')));
            let deep = dir.join("a/b/c/d/e/f/g/h");
            fs::create_dir_all(&deep).unwrap();
            fs::write(deep.join("ok.txt"), b"x").unwrap();
            assert!(validate(&dir, &engine()).is_ok(), "baseline for {name}");
            if name == ".git" {
                fs::create_dir_all(deep.join(".git")).unwrap();
            } else {
                fs::write(deep.join(".env"), b"K=1").unwrap();
            }
            assert!(
                matches!(validate(&dir, &engine()), Err(Refusal::Protected(_))),
                "{name} at depth 9 must refuse the folder"
            );
        }
    }

    #[test]
    fn windows_program_files_programdata_and_drive_roots_are_refused() {
        for p in [
            r"C:\Windows",
            r"C:\Windows\System32\drivers",
            r"C:\Program Files",
            r"C:\Program Files (x86)\App",
            r"D:\ProgramData\Tool",
        ] {
            assert!(is_system_folder(Path::new(p)), "{p}");
        }
        assert!(!is_system_folder(Path::new(r"C:\Users\x\Documents")));
        assert!(!is_system_folder(Path::new(r"C:\Windows2")));
        assert!(is_drive_root(Path::new(r"C:\")));
        assert!(is_drive_root(Path::new("D:")));
        assert!(!is_drive_root(Path::new(r"C:\Users")));
        assert_eq!(
            validate(Path::new(r"C:\"), &engine()),
            Err(Refusal::DriveRoot)
        );
        assert_eq!(
            validate(Path::new(r"C:\Windows"), &engine()),
            Err(Refusal::SystemFolder)
        );
    }

    #[test]
    fn relative_missing_and_file_paths_are_refused() {
        let tmp = work();
        let file = tmp.path().join("f.txt");
        fs::write(&file, b"x").unwrap();
        assert_eq!(
            validate(Path::new("relative"), &engine()),
            Err(Refusal::NotAbsolute)
        );
        assert_eq!(
            validate(&tmp.path().join("nope"), &engine()),
            Err(Refusal::Missing)
        );
        assert_eq!(validate(&file, &engine()), Err(Refusal::NotDirectory));
    }

    #[test]
    fn a_junction_inside_or_as_the_folder_is_refused_on_the_real_disk() {
        let tmp = work();
        let target = tmp.path().join("target");
        let dir = tmp.path().join("dir");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let link = dir.join("link");
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink /J failed");
        assert!(matches!(
            validate(&dir, &engine()),
            Err(Refusal::ReparsePoint(_))
        ));
        assert!(matches!(
            validate(&link, &engine()),
            Err(Refusal::ReparsePoint(_))
        ));
    }

    #[test]
    fn cloud_and_encrypted_attributes_are_refused() {
        let p = Path::new(r"C:\x");
        assert!(matches!(
            check_attributes(p, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0),
            Err(Refusal::CloudPlaceholder(_))
        ));
        assert!(matches!(
            check_attributes(p, FILE_ATTRIBUTE_OFFLINE.0),
            Err(Refusal::CloudPlaceholder(_))
        ));
        assert!(matches!(
            check_attributes(p, FILE_ATTRIBUTE_ENCRYPTED.0),
            Err(Refusal::Encrypted(_))
        ));
        assert_eq!(check_attributes(p, 0x20), Ok(()));
    }

    #[test]
    fn a_size_that_cannot_be_read_is_none_not_zero() {
        let tmp = work();
        assert_eq!(compressed_size(&tmp.path().join("nope.bin")), None);
        assert_eq!(
            measure_real(&tmp.path().join("nope"), &AtomicBool::new(false)),
            None
        );
        let empty = tmp.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(measure_real(&empty, &AtomicBool::new(false)), Some(0));
        fs::write(empty.join("a.txt"), b"x").unwrap();
        assert_eq!(measure_real(&empty, &AtomicBool::new(true)), None);
    }

    #[test]
    fn arguments_are_a_list_and_the_folder_has_no_trailing_backslash() {
        let args = compact_args(Path::new(r"C:\My Folder\"));
        let args: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, ["/C", r"/S:C:\My Folder", "/I", "/Q", "/EXE:LZX"]);
    }

    #[test]
    fn compact_runs_on_a_temp_folder_and_can_be_cancelled() {
        let tmp = work();
        let dir = tmp.path().join("data dir");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), vec![b'a'; 200_000]).unwrap();
        validate(&dir, &engine()).unwrap();
        let root = super::super::system_root();
        let outcome = run(&root, &dir, &AtomicBool::new(false), &mut |_| {});
        assert_eq!(outcome, RunOutcome::Completed);
        assert_eq!(fs::read(dir.join("a.txt")).unwrap().len(), 200_000);
        let outcome = run(&root, &dir, &AtomicBool::new(true), &mut |_| {});
        assert_eq!(outcome, RunOutcome::Cancelled);
    }
}

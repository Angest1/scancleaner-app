//! Windows tools that only they can manage: shadow copies, `Windows.old`, CompactOS and the classic
//! disk cleanup. This module reads and opens tools; it never deletes a shadow copy, a restore point
//! or `Windows.old`, and never changes the system protection.

pub mod compress;
pub mod shadow;

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// What the tool printed is shown as is, but never more than this.
const TEXT_MAX_CHARS: usize = 500;

/// How a reading ended. Nothing is deduced when it is not `Ok`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadStatus {
    Ok,
    NeedsAdmin,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsOldStatus {
    pub exists: bool,
    pub path: Option<String>,
    /// Allocated size from the index; `None` when the index has no answer.
    pub allocated_bytes: Option<u64>,
}

/// The text of `compact.exe /CompactOS:query` as the tool printed it, in the language of the system.
/// It is not interpreted: it is the only source of the state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactOsStatus {
    pub status: ReadStatus,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeTool {
    SystemProtection,
    DiskCleanup,
    StorageSettings,
}

pub fn system_root() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// An executable of `System32` by absolute path, never by `PATH`.
pub fn system32_exe(root: &Path, name: &str) -> PathBuf {
    root.join("System32").join(name)
}

/// What `ShellExecuteExW` opens for a tool: the file and nothing else on the command line.
pub fn tool_target(tool: NativeTool, root: &Path) -> String {
    let exe = |name| system32_exe(root, name).to_string_lossy().into_owned();
    match tool {
        NativeTool::SystemProtection => exe("SystemPropertiesProtection.exe"),
        NativeTool::DiskCleanup => exe("cleanmgr.exe"),
        // TODO: verificar que Windows 10 y 11 abren Almacenamiento con este URI.
        NativeTool::StorageSettings => "ms-settings:storagesense".to_string(),
    }
}

/// Opens a tool of Windows. Its own manifest asks for administrator if it needs it (no `runas`).
pub fn open_tool(tool: NativeTool) -> Result<(), String> {
    let target = tool_target(tool, &system_root());
    if !target.starts_with("ms-settings:") && !Path::new(&target).is_file() {
        return Err(crate::msg!("errors.nativeTools.toolMissing", tool = target));
    }
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NO_CONSOLE,
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut sei) }
        .map_err(|e| crate::msg!("errors.nativeTools.openFailed", e = e))?;
    Ok(())
}

pub fn windows_old_path() -> PathBuf {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    PathBuf::from(format!(r"{drive}\Windows.old"))
}

/// Decodes what a console tool printed with the OEM code page of the system.
fn decode_oem(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    unsafe {
        let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
        let n = MultiByteToWideChar(CP_OEMCP, flags, bytes, None);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut wide = vec![0u16; n as usize];
        MultiByteToWideChar(CP_OEMCP, flags, bytes, Some(&mut wide));
        String::from_utf16_lossy(&wide)
    }
}

fn clean_text(raw: &str) -> Option<String> {
    let text: String = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        None
    } else {
        Some(text.chars().take(TEXT_MAX_CHARS).collect())
    }
}

/// Runs `System32\compact.exe /CompactOS:query` without a window. The answer is localized text, so
/// it is returned as printed and never turned into a state. TODO: verificar un método sin texto
/// localizado (API de WOF) para decidir si CompactOS está activo.
pub fn query_compact_os(root: &Path) -> CompactOsStatus {
    let unavailable = CompactOsStatus {
        status: ReadStatus::Unavailable,
        text: None,
    };
    let exe = system32_exe(root, "compact.exe");
    if !exe.is_file() {
        return unavailable;
    }
    let Ok(mut child) = Command::new(&exe)
        .arg("/CompactOS:query")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return unavailable;
    };
    let Some(mut out) = child.stdout.take() else {
        let _ = child.kill();
        return unavailable;
    };
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.by_ref().take(64 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + QUERY_TIMEOUT;
    let exited = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let bytes = reader.join().unwrap_or_default();
    match (exited, clean_text(&decode_oem(&bytes))) {
        // The tool answers with exit codes other than 0 (102 on a system that is not compact), so
        // the code does not say whether it worked: only that it printed something.
        // TODO: verificar el significado de los códigos de salida 100-102 de CompactOS:query.
        (Some(_), Some(text)) => CompactOsStatus {
            status: ReadStatus::Ok,
            text: Some(text),
        },
        _ => unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_open_by_absolute_system32_path() {
        let root = Path::new(r"C:\Windows");
        for tool in [NativeTool::SystemProtection, NativeTool::DiskCleanup] {
            let target = tool_target(tool, root);
            assert!(
                target.starts_with(r"C:\Windows\System32\"),
                "not absolute: {target}"
            );
        }
        assert_eq!(
            tool_target(NativeTool::DiskCleanup, root),
            r"C:\Windows\System32\cleanmgr.exe"
        );
        assert!(tool_target(NativeTool::StorageSettings, root).starts_with("ms-settings:"));
    }

    #[test]
    fn tool_text_is_trimmed_and_bounded() {
        assert_eq!(
            clean_text("  \r\n a  b \r\n\r\n c \r\n").as_deref(),
            Some("a  b c")
        );
        assert_eq!(clean_text(" \r\n "), None);
        let long = "x".repeat(2_000);
        assert_eq!(
            clean_text(&long).map(|t| t.chars().count()),
            Some(TEXT_MAX_CHARS)
        );
    }

    #[test]
    fn the_real_compactos_query_returns_its_text_whatever_its_exit_code() {
        let status = query_compact_os(&system_root());
        assert_eq!(status.status, ReadStatus::Ok);
        assert!(status.text.is_some_and(|t| !t.is_empty()));
    }

    #[test]
    fn oem_text_is_decoded_without_panicking() {
        assert_eq!(decode_oem(b"Compact"), "Compact");
        assert_eq!(decode_oem(b""), "");
    }
}

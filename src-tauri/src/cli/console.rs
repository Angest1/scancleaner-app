//! The executable is built for the Windows subsystem, so it starts without a console. A command
//! writes to the one of the process that launched it, unless that process already redirected the
//! output (a pipe or a file), which is left alone.

use windows::core::w;
use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Console::{
    AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_HANDLE,
    STD_OUTPUT_HANDLE,
};

fn is_open(which: STD_HANDLE) -> bool {
    match unsafe { GetStdHandle(which) } {
        Ok(h) => !h.is_invalid() && h != HANDLE::default() && h != INVALID_HANDLE_VALUE,
        Err(_) => false,
    }
}

fn point_to_console(which: STD_HANDLE) {
    let opened = unsafe {
        CreateFileW(
            w!("CONOUT$"),
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    if let Ok(handle) = opened {
        let _ = unsafe { SetStdHandle(which, handle) };
    }
}

/// Connects the output to the console of the parent, only for the streams nobody redirected.
pub fn attach() {
    let need_out = !is_open(STD_OUTPUT_HANDLE);
    let need_err = !is_open(STD_ERROR_HANDLE);
    if !need_out && !need_err {
        return;
    }
    // Fails without a parent console (launched from Explorer): the output is then discarded.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return;
    }
    if need_out {
        point_to_console(STD_OUTPUT_HANDLE);
    }
    if need_err {
        point_to_console(STD_ERROR_HANDLE);
    }
}

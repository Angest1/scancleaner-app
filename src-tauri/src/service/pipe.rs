//! Overlapped named-pipe I/O: every operation has a deadline and can be cancelled.

use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
    FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PeekNamedPipe, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::protocol::PIPE_CLIENT_ACCESS;
use super::security::{wide, OwnedHandle, SecurityDescriptor};

const IO_CHUNK: usize = 64 * 1024;
const OUT_BUFFER: u32 = 256 * 1024;
const IN_BUFFER: u32 = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeError {
    Timeout,
    Stopped,
    Closed,
    Os(String),
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => f.write_str("timed out"),
            Self::Stopped => f.write_str("operation canceled"),
            Self::Closed => f.write_str("connection closed"),
            Self::Os(m) => f.write_str(m),
        }
    }
}

fn new_event() -> Result<OwnedHandle, String> {
    unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map(OwnedHandle)
        .map_err(|e| format!("CreateEventW failed: {e}"))
}

/// Manual-reset event that cancels every pending pipe operation once set.
pub struct StopSignal(OwnedHandle);

impl StopSignal {
    pub fn new() -> Result<Self, String> {
        Ok(Self(new_event()?))
    }

    pub fn set(&self) {
        unsafe {
            let _ = SetEvent(self.0 .0);
        }
    }

    pub fn is_set(&self) -> bool {
        self.wait(Duration::ZERO)
    }

    /// Waits up to `timeout`; true if the signal is set.
    pub fn wait(&self, timeout: Duration) -> bool {
        unsafe { WaitForSingleObject(self.0 .0, timeout.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

/// One connected (or listening) end of a pipe. Not `Sync`: one operation at a time.
pub struct PipeStream<'a> {
    handle: OwnedHandle,
    event: OwnedHandle,
    stop: Option<&'a StopSignal>,
}

impl<'a> PipeStream<'a> {
    pub fn handle(&self) -> HANDLE {
        self.handle.0
    }

    fn overlapped_io(
        &self,
        deadline: Option<Instant>,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> Result<u32, PipeError> {
        unsafe {
            let _ = ResetEvent(self.event.0);
        }
        // Lives until the operation has finished: every path below waits for completion.
        let mut ov = OVERLAPPED {
            hEvent: self.event.0,
            ..Default::default()
        };
        let ov_ptr: *mut OVERLAPPED = &mut ov;

        if let Err(e) = start(ov_ptr) {
            if e.code() == ERROR_PIPE_CONNECTED.to_hresult() {
                return Ok(0);
            }
            if e.code() != ERROR_IO_PENDING.to_hresult() {
                return Err(classify(&e));
            }
            let timeout = match deadline {
                None => INFINITE,
                Some(d) => d
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(u128::from(INFINITE - 1)) as u32,
            };
            let mut handles = vec![self.event.0];
            if let Some(stop) = self.stop {
                handles.push(stop.0 .0);
            }
            let waited = unsafe { WaitForMultipleObjects(&handles, false, timeout) };
            if waited != WAIT_OBJECT_0 {
                let mut ignored = 0u32;
                unsafe {
                    let _ = CancelIoEx(self.handle.0, Some(ov_ptr));
                    let _ = GetOverlappedResult(self.handle.0, ov_ptr, &mut ignored, true);
                }
                return Err(if waited == WAIT_TIMEOUT {
                    PipeError::Timeout
                } else {
                    PipeError::Stopped
                });
            }
        }

        let mut transferred = 0u32;
        unsafe { GetOverlappedResult(self.handle.0, ov_ptr, &mut transferred, true) }
            .map_err(|e| classify(&e))?;
        Ok(transferred)
    }

    fn read_some(&self, buf: &mut [u8], deadline: Instant) -> Result<usize, PipeError> {
        let handle = self.handle.0;
        let n = self.overlapped_io(Some(deadline), |ov| unsafe {
            ReadFile(handle, Some(buf), None, Some(ov))
        })?;
        if n == 0 {
            return Err(PipeError::Closed);
        }
        Ok(n as usize)
    }

    pub fn read_exact(&self, buf: &mut [u8], deadline: Instant) -> Result<(), PipeError> {
        let mut off = 0;
        while off < buf.len() {
            let end = buf.len().min(off + IO_CHUNK);
            off += self.read_some(&mut buf[off..end], deadline)?;
        }
        Ok(())
    }

    pub fn write_all(&self, data: &[u8], deadline: Instant) -> Result<(), PipeError> {
        let handle = self.handle.0;
        let mut off = 0;
        while off < data.len() {
            let end = data.len().min(off + IO_CHUNK);
            let chunk = &data[off..end];
            let n = self.overlapped_io(Some(deadline), |ov| unsafe {
                WriteFile(handle, Some(chunk), None, Some(ov))
            })?;
            if n == 0 {
                return Err(PipeError::Closed);
            }
            off += n as usize;
        }
        Ok(())
    }

    /// Waits until the peer closes its end, so buffered bytes are not discarded.
    pub fn wait_peer_close(&self, deadline: Instant) {
        let mut byte = [0u8; 1];
        let _ = self.read_some(&mut byte, deadline);
    }

    /// Cheap liveness probe for long operations.
    pub fn peer_alive(&self) -> bool {
        unsafe { PeekNamedPipe(self.handle.0, None, 0, None, None, None) }.is_ok()
    }

    /// Server side: waits for a client on this listening instance.
    pub fn accept(&self) -> Result<(), PipeError> {
        let handle = self.handle.0;
        loop {
            match self.overlapped_io(None, |ov| unsafe { ConnectNamedPipe(handle, Some(ov)) }) {
                // The client connected and left before we looked: reuse the instance.
                Err(PipeError::Closed) => self.disconnect(),
                other => return other.map(|_| ()),
            }
        }
    }

    pub fn disconnect(&self) {
        unsafe {
            let _ = DisconnectNamedPipe(self.handle.0);
        }
    }
}

fn classify(e: &windows::core::Error) -> PipeError {
    use windows::Win32::Foundation::{
        ERROR_BROKEN_PIPE, ERROR_HANDLE_EOF, ERROR_PIPE_NOT_CONNECTED,
    };
    let code = e.code();
    if [
        ERROR_BROKEN_PIPE,
        ERROR_NO_DATA,
        ERROR_PIPE_NOT_CONNECTED,
        ERROR_HANDLE_EOF,
    ]
    .iter()
    .any(|w| w.to_hresult() == code)
    {
        PipeError::Closed
    } else {
        PipeError::Os(e.to_string())
    }
}

/// Creates a local-only listening instance. With `first`, fails if the name already exists.
pub fn create_server_instance<'a>(
    pipe_name: &str,
    sddl: &str,
    first: bool,
    max_instances: u32,
    stop: &'a StopSignal,
) -> Result<PipeStream<'a>, String> {
    let sd = SecurityDescriptor::from_sddl(sddl)?;
    let sa = sd.attributes();
    let name_w = wide(pipe_name);
    let mut open_mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name_w.as_ptr()),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            max_instances,
            OUT_BUFFER,
            IN_BUFFER,
            0,
            Some(&sa),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(format!(
            "CreateNamedPipeW failed: {}",
            windows::core::Error::from_win32()
        ));
    }
    Ok(PipeStream {
        handle: OwnedHandle(handle),
        event: new_event()?,
        stop: Some(stop),
    })
}

/// Opens the client end. The server may identify the caller, never impersonate it.
/// True if a server listens on `pipe_name`. It only asks Windows; it never connects, so what is
/// behind the name does not see a client.
pub fn pipe_exists(pipe_name: &str) -> bool {
    let name_w = wide(pipe_name);
    unsafe {
        WaitNamedPipeW(PCWSTR(name_w.as_ptr()), 1).as_bool()
            || GetLastError() != ERROR_FILE_NOT_FOUND
    }
}

pub fn connect_client(pipe_name: &str, timeout: Duration) -> Result<PipeStream<'static>, String> {
    let name_w = wide(pipe_name);
    let deadline = Instant::now() + timeout;
    loop {
        let opened = unsafe {
            CreateFileW(
                PCWSTR(name_w.as_ptr()),
                PIPE_CLIENT_ACCESS,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        match opened {
            Ok(handle) => {
                return Ok(PipeStream {
                    handle: OwnedHandle(handle),
                    event: new_event()?,
                    stop: None,
                })
            }
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() && Instant::now() < deadline => unsafe {
                let _ = WaitNamedPipeW(PCWSTR(name_w.as_ptr()), 200);
            },
            Err(e) => return Err(crate::msg!("errors.service.pipe", e = e)),
        }
    }
}

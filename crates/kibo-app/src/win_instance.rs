//! Windows single-instance election and command forwarding.
//!
//! Windows does not rely on D-Bus or `gdbus.exe`. The first Kibo process owns
//! a session-scoped named mutex and serves a named pipe; later invocations
//! send their command line through the pipe and exit with its result. Commands
//! execute on the GTK main thread through the default GLib main context.

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gtk4::Application;
use gtk4::glib;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, GENERIC_READ,
    GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
    ReadFile, WriteFile,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};

use crate::Runtime;
use crate::ipc_codec;

const FORWARD_TIMEOUT: Duration = Duration::from_secs(10);
const PIPE_BUFFER: u32 = 8192;

struct Handler {
    app: Application,
    runtime: Runtime,
    test_io: bool,
}

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// Install the main-thread state used by remote single-instance commands.
pub(crate) fn set_handler(app: Application, runtime: Runtime, test_io: bool) {
    HANDLER.with(|cell| {
        *cell.borrow_mut() = Some(Handler {
            app,
            runtime,
            test_io,
        });
    });
}

/// Drop the main-thread handler after the GTK main loop exits.
pub(crate) fn clear_handler() {
    HANDLER.with(|cell| {
        cell.borrow_mut().take();
    });
}

struct OwnedHandle(HANDLE);

// SAFETY: a handle is owned by one owner at a time and used sequentially.
unsafe impl Send for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: `self.0` is a valid handle owned by this wrapper.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

struct Names {
    mutex: Vec<u16>,
    pipe: Vec<u16>,
}

/// Result of claiming or forwarding to the single Kibo instance.
pub(crate) enum Launch {
    /// Another instance handled the command line; exit with this status.
    Forwarded(i32),
    /// This process owns the single-instance mutex and must serve commands.
    Primary(PrimaryGuard),
}

/// Keeps the single-instance mutex alive while the primary instance runs.
pub(crate) struct PrimaryGuard {
    _mutex: OwnedHandle,
    pipe: Vec<u16>,
}

impl PrimaryGuard {
    /// Start the named-pipe listener thread. Call once from the GTK main loop.
    pub(crate) fn start_server(&self) -> Result<(), String> {
        // SAFETY: `self.pipe` is a NUL-terminated UTF-16 name that lives for
        // the call, and the remaining arguments are valid for a local duplex
        // byte-mode pipe rejected for remote clients.
        let handle = unsafe {
            CreateNamedPipeW(
                self.pipe.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!(
                "CreateNamedPipeW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let pipe = OwnedHandle(handle);
        std::thread::Builder::new()
            .name("kibo-instance".to_string())
            .spawn(move || serve_loop(pipe))
            .map_err(|err| format!("cannot start single-instance listener: {err}"))?;
        Ok(())
    }
}

/// Claim the single-instance mutex or forward `args` to the running instance.
pub(crate) fn connect_or_claim(args: &[String]) -> Result<Launch, String> {
    let payload = ipc_codec::encode_argv(args)
        .ok_or_else(|| "command line is too long to forward".to_string())?;
    let names = scoped_names();
    let deadline = Instant::now() + FORWARD_TIMEOUT;
    loop {
        // SAFETY: `names.mutex` is a valid NUL-terminated UTF-16 name.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, names.mutex.as_ptr()) };
        if mutex.is_null() {
            return Err(format!(
                "CreateMutexW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: the error code belongs to the CreateMutexW call above.
        if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return Ok(Launch::Primary(PrimaryGuard {
                _mutex: OwnedHandle(mutex),
                pipe: names.pipe,
            }));
        }
        // SAFETY: this process does not own the existing mutex; dropping its
        // duplicate handle does not affect the primary instance.
        unsafe {
            CloseHandle(mutex);
        }
        if let Ok(code) = forward(&names.pipe, &payload) {
            return Ok(Launch::Forwarded(code));
        }
        if Instant::now() >= deadline {
            return Err("another Kibo instance did not accept the command".to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn forward(pipe: &[u16], payload: &[u8]) -> Result<i32, ()> {
    // SAFETY: `pipe` is a valid NUL-terminated UTF-16 pipe name.
    let raw = unsafe {
        CreateFileW(
            pipe.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(());
    }
    let handle = OwnedHandle(raw);
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    write_all(handle.0, &frame)?;
    let mut reply = [0u8; 4];
    read_exact(handle.0, &mut reply)?;
    Ok(i32::from_le_bytes(reply))
}

fn serve_loop(pipe: OwnedHandle) {
    let handle = pipe.0;
    loop {
        // SAFETY: `handle` is an open named-pipe server handle.
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
        // SAFETY: the error code belongs to the ConnectNamedPipe call above.
        let error = unsafe { GetLastError() };
        if connected == 0 && error != ERROR_PIPE_CONNECTED && error != ERROR_NO_DATA {
            break;
        }
        if let Some(words) = read_request(handle) {
            let code = dispatch(words);
            let _ = write_all(handle, &code.to_le_bytes());
        }
        // SAFETY: flush and disconnect only affect this pipe instance.
        unsafe {
            FlushFileBuffers(handle);
            DisconnectNamedPipe(handle);
        }
    }
}

fn read_request(handle: HANDLE) -> Option<Vec<String>> {
    let mut header = [0u8; 4];
    read_exact(handle, &mut header).ok()?;
    let len = u32::from_le_bytes(header) as usize;
    if len > ipc_codec::MAX_PAYLOAD {
        return None;
    }
    let mut payload = vec![0u8; len];
    read_exact(handle, &mut payload).ok()?;
    ipc_codec::decode_argv(&payload)
}

fn dispatch(words: Vec<String>) -> i32 {
    let (tx, rx) = mpsc::sync_channel(1);
    glib::MainContext::default().invoke(move || {
        let code = HANDLER.with(|cell| {
            let handler = cell.borrow();
            match handler.as_ref() {
                Some(handler) => crate::handle_command_line(
                    &handler.app,
                    &handler.runtime,
                    &words,
                    handler.test_io,
                ),
                None => 1,
            }
        });
        let _ = tx.send(code);
    });
    rx.recv().unwrap_or(1)
}

fn read_exact(handle: HANDLE, mut buf: &mut [u8]) -> Result<(), ()> {
    while !buf.is_empty() {
        let mut read = 0u32;
        // SAFETY: `buf` is valid for writes of `buf.len()` bytes and `read`
        // is a valid out-pointer; the pipe is synchronous.
        let ok = unsafe {
            ReadFile(
                handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut read,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || read == 0 {
            return Err(());
        }
        buf = &mut buf[read as usize..];
    }
    Ok(())
}

fn write_all(handle: HANDLE, mut buf: &[u8]) -> Result<(), ()> {
    while !buf.is_empty() {
        let mut written = 0u32;
        // SAFETY: `buf` is valid for reads of `buf.len()` bytes and `written`
        // is a valid out-pointer; the pipe is synchronous.
        let ok = unsafe {
            WriteFile(
                handle,
                buf.as_ptr(),
                buf.len() as u32,
                &mut written,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || written == 0 {
            return Err(());
        }
        buf = &buf[written as usize..];
    }
    Ok(())
}

fn scoped_names() -> Names {
    let suffix = format!("{}.{}", session_id(), user_hex());
    Names {
        mutex: to_wide(&format!("Local\\io.github.alaa91h.Kibo.{suffix}.mutex")),
        pipe: to_wide(&format!(
            "\\\\.\\pipe\\io.github.alaa91h.Kibo.{suffix}.instance"
        )),
    }
}

fn session_id() -> u32 {
    let mut session = 0u32;
    // SAFETY: `session` is a valid out-pointer for one u32.
    let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    if ok == 0 { 0 } else { session }
}

fn user_hex() -> String {
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    use std::fmt::Write as _;
    let mut hex = String::new();
    for byte in user.as_bytes().iter().take(64) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

//! Clipboard history watcher for Windows, using the Win32 clipboard API.

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

use crate::inject::BackendKind;
use crate::probe::{WaylandCaps, X11Caps};

const CF_UNICODETEXT: u32 = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardBackend {
    WindowsClipboard,
}

impl ClipboardBackend {
    pub fn label(self) -> &'static str {
        match self {
            ClipboardBackend::WindowsClipboard => "win32-clipboard",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardEvent {
    Text(String),
    Error(String),
}

/// Pick the clipboard backend; Windows always has the Win32 clipboard.
pub fn choose(
    _backend: BackendKind,
    _wayland: Option<&WaylandCaps>,
    _x11: Option<&X11Caps>,
) -> Option<ClipboardBackend> {
    Some(ClipboardBackend::WindowsClipboard)
}

fn read_wide(ptr: *const u16) -> String {
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

/// Files currently on the clipboard as a file list (CF_HDROP), for example
/// files copied in Explorer. Empty when the clipboard has no file list.
pub fn read_file_list() -> Vec<std::path::PathBuf> {
    const CF_HDROP: u32 = 15;
    use windows_sys::Win32::UI::Shell::DragQueryFileW;
    let mut paths = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 || OpenClipboard(std::ptr::null_mut()) == 0 {
            return paths;
        }
        let handle = GetClipboardData(CF_HDROP);
        if !handle.is_null() {
            let count = DragQueryFileW(handle, u32::MAX, std::ptr::null_mut(), 0);
            for index in 0..count {
                let len = DragQueryFileW(handle, index, std::ptr::null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buffer = vec![0u16; len as usize + 1];
                let copied =
                    DragQueryFileW(handle, index, buffer.as_mut_ptr(), buffer.len() as u32);
                if copied > 0 {
                    paths.push(std::path::PathBuf::from(String::from_utf16_lossy(
                        &buffer[..copied as usize],
                    )));
                }
            }
        }
        CloseClipboard();
    }
    paths
}

/// Current clipboard text, or `None` when no text is available.
pub fn read_text() -> Option<String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            CloseClipboard();
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            CloseClipboard();
            return None;
        }
        let locked = GlobalLock(handle as HGLOBAL);
        if locked.is_null() {
            CloseClipboard();
            return None;
        }
        let text = read_wide(locked as *const u16);
        GlobalUnlock(handle as HGLOBAL);
        CloseClipboard();
        Some(text)
    }
}

/// Replace the clipboard text.
pub fn write_text(_backend: ClipboardBackend, text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("OpenClipboard failed".into());
        }
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err("EmptyClipboard failed".into());
        }
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() {
            CloseClipboard();
            return Err("GlobalAlloc failed".into());
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            GlobalFree(handle);
            CloseClipboard();
            return Err("GlobalLock failed".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), locked as *mut u16, wide.len());
        GlobalUnlock(handle);
        if SetClipboardData(CF_UNICODETEXT, handle).is_null() {
            GlobalFree(handle);
            CloseClipboard();
            return Err("SetClipboardData failed".into());
        }
        CloseClipboard();
    }
    Ok(())
}

/// Replace the clipboard with a dropped file list (CF_HDROP) and a link text
/// (CF_UNICODETEXT). The file is the main format and stays even if the link
/// cannot be added. Clipboard managers can hold the clipboard briefly, so the
/// open is retried a few times.
pub fn write_file_and_text(path: &std::path::Path, link: &str) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    #[repr(C)]
    struct DropFiles {
        p_files: u32,
        x: i32,
        y: i32,
        f_nc: i32,
        f_wide: i32,
    }
    let path_text = path.to_string_lossy();
    let wide_path: Vec<u16> = path_text
        .encode_utf16()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();
    let header = DropFiles {
        p_files: std::mem::size_of::<DropFiles>() as u32,
        x: 0,
        y: 0,
        f_nc: 0,
        f_wide: 1,
    };
    // DROPFILES header followed by a double-NUL-terminated UTF-16 path list.
    let mut drop_bytes = Vec::with_capacity(std::mem::size_of::<DropFiles>() + wide_path.len() * 2);
    unsafe {
        drop_bytes.extend_from_slice(std::slice::from_raw_parts(
            (&header as *const DropFiles).cast::<u8>(),
            std::mem::size_of::<DropFiles>(),
        ));
    }
    for unit in &wide_path {
        drop_bytes.extend_from_slice(&unit.to_ne_bytes());
    }
    let text: Vec<u16> = link.encode_utf16().chain(std::iter::once(0)).collect();
    let text_bytes = text.len() * std::mem::size_of::<u16>();
    unsafe fn set_format(format: u32, source: &[u8]) -> Result<(), String> {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, source.len());
            if handle.is_null() {
                return Err("GlobalAlloc failed".into());
            }
            let locked = GlobalLock(handle);
            if locked.is_null() {
                GlobalFree(handle);
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(source.as_ptr(), locked.cast::<u8>(), source.len());
            GlobalUnlock(handle);
            if SetClipboardData(format, handle).is_null() {
                GlobalFree(handle);
                return Err("SetClipboardData failed".into());
            }
            Ok(())
        }
    }
    unsafe {
        let mut opened = false;
        for attempt in 0..8 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            if attempt < 7 {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        if !opened {
            return Err("OpenClipboard failed".into());
        }
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err("EmptyClipboard failed".into());
        }
        let link_result = if link.is_empty() {
            Ok(())
        } else {
            set_format(
                CF_UNICODETEXT,
                std::slice::from_raw_parts(text.as_ptr().cast::<u8>(), text_bytes),
            )
        };
        let file_result = set_format(CF_HDROP, &drop_bytes);
        CloseClipboard();
        if file_result.is_err() {
            return Err("file format was not copied".into());
        }
        let _ = link_result;
    }
    Ok(())
}

#[derive(Clone)]
struct ClipboardSink {
    tx: Sender<ClipboardEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl ClipboardSink {
    fn send(&self, event: ClipboardEvent) {
        if self.tx.send(event).is_ok() {
            (self.notify)();
        }
    }

    fn deliver(&self, text: String) {
        if !text.is_empty() {
            self.send(ClipboardEvent::Text(text));
        }
    }
}

/// Start the clipboard watcher thread. It polls the Win32 clipboard for new
/// text and calls `notify` after every event.
pub fn spawn_with_notify<F>(_backend: ClipboardBackend, tx: Sender<ClipboardEvent>, notify: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let sink = ClipboardSink {
        tx,
        notify: Arc::new(notify),
    };
    let worker_sink = sink.clone();
    let spawned = std::thread::Builder::new()
        .name("vk-clipboard".into())
        .spawn(move || {
            let mut last = read_text();
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let Some(text) = read_text() else {
                    continue;
                };
                if last.as_deref() == Some(text.as_str()) {
                    continue;
                }
                last = Some(text.clone());
                worker_sink.deliver(text);
            }
        });
    if let Err(err) = spawned {
        sink.send(ClipboardEvent::Error(format!(
            "cannot start the clipboard watcher thread: {err}"
        )));
    }
}

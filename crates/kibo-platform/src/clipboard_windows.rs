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
        .name("kibo-clipboard".into())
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

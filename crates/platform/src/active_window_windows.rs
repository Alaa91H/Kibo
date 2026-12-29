//! Focused application identity on Windows: foreground window process name.

use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
};

/// Identity of the focused application window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    /// Lowercase executable stem, e.g. `notepad`.
    pub app_id: String,
    /// Window title when readable (never logged by default).
    pub title: Option<String>,
}

fn title_of(hwnd: HWND) -> Option<String> {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return None;
    }
    let mut buffer = vec![0u16; len as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if copied <= 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..copied as usize]))
}

fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            0 as PROCESS_NAME_FORMAT,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe {
        CloseHandle(process);
    }
    if ok == 0 || size == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buffer[..size as usize]);
    Path::new(&full)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
}

/// Focused window application id and title, when available.
pub fn active_window() -> Option<ActiveWindow> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let app_id = process_name(hwnd)?;
    Some(ActiveWindow {
        app_id,
        title: title_of(hwnd),
    })
}

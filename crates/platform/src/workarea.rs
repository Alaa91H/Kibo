//! Desktop work area (the monitor rectangle that excludes the taskbar or
//! panel). Used so the keyboard sits directly above the taskbar by default.

/// Work area as `(x, y, width, height)` in screen pixels.
#[cfg(target_os = "windows")]
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: SPI_GETWORKAREA writes one RECT into the provided pointer and
    // takes no other parameters.
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut RECT).cast(), 0) };
    if ok == 0 {
        return None;
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    (width > 0 && height > 0).then_some((rect.left, rect.top, width, height))
}

/// Work area is only queried on Windows; other desktops report their monitor
/// geometry through GTK and have no separate taskbar overlap in this build.
#[cfg(not(target_os = "windows"))]
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    None
}

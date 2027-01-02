//! Native window helpers for Windows and macOS.
//!
//! Linux uses X11 WM hints and wlr-layer-shell. Windows and macOS have no
//! layer-shell, so these helpers set the native window style and move the
//! window with the platform API:
//!
//! * Windows: tool window without activation (`WS_EX_NOACTIVATE`), optionally
//!   topmost, moved with `SetWindowPos`.
//! * macOS: floating `NSWindow` that joins all spaces, shown with
//!   `orderFrontRegardless`, moved with `setContentSize`/`setFrameOrigin`.
//!
//! Both paths are best-effort: the compositor may still give focus once on
//! the first map, and macOS needs the Accessibility permission for synthetic
//! key events.

#![cfg(not(target_os = "linux"))]

use gtk4 as gtk;
use gtk4::prelude::*;

/// Remove decorations and apply the no-focus native style when the window is
/// realized and mapped.
pub(crate) fn prepare_keyboard_window(window: &gtk::ApplicationWindow, above: bool) {
    window.set_decorated(false);
    let realize_window = window.clone();
    window.connect_realize(move |_| apply_style(&realize_window, above));
    let map_window = window.clone();
    window.connect_map(move |_| {
        apply_style(&map_window, above);
        order_front(&map_window);
    });
}

/// Same as [`prepare_keyboard_window`] for the translation bar (always above).
pub(crate) fn prepare_translate_window(window: &gtk::ApplicationWindow) {
    window.set_decorated(false);
    let realize_window = window.clone();
    window.connect_realize(move |_| apply_style(&realize_window, true));
    let map_window = window.clone();
    window.connect_map(move |_| {
        apply_style(&map_window, true);
        order_front(&map_window);
    });
}

/// Show an already realized window without asking for focus.
pub(crate) fn show_no_focus(window: &gtk::ApplicationWindow, above: bool) {
    window.set_visible(true);
    apply_style(window, above);
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IsIconic, SW_RESTORE, SW_SHOWNOACTIVATE, ShowWindow,
        };
        if let Some(hwnd) = hwnd_of(window) {
            unsafe {
                // A window minimized by Windows/GTK must be restored first;
                // SW_SHOWNOACTIVATE alone can leave it minimized or move it.
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
    order_front(window);
}

/// Current outer window size in logical pixels. On Windows the native
/// rectangle answers immediately after SetWindowPos, before GTK's cached
/// allocation catches up.
#[cfg(target_os = "windows")]
pub(crate) fn native_outer_size(window: &gtk::ApplicationWindow) -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let hwnd = hwnd_of(window)?;
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetWindowRect(hwnd, &mut rect) };
    if ok == 0 {
        return None;
    }
    let scale = f64::from(window.scale_factor()).max(1.0);
    let width = (f64::from(rect.right - rect.left) / scale).round() as i32;
    let height = (f64::from(rect.bottom - rect.top) / scale).round() as i32;
    Some((width, height))
}

/// Update the always-on-top state of the keyboard window.
pub(crate) fn set_always_on_top(window: &gtk::ApplicationWindow, above: bool) {
    apply_style(window, above);
}

/// Put an overlay window back into the topmost band without moving,
/// resizing or activating it. Used by the periodic always-on-top guard so the
/// keyboard and its bars stay above other topmost/fullscreen windows.
pub(crate) fn reassert_above(window: &gtk::ApplicationWindow) {
    apply_style(window, true);
}

/// Move and resize the window to the given logical screen rectangle.
pub(crate) fn place_window(
    window: &gtk::ApplicationWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    above: bool,
) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        let Some(hwnd) = hwnd_of(window) else {
            return;
        };
        let scale = f64::from(window.scale_factor()).max(1.0);
        let px = (f64::from(x) * scale).round() as i32;
        let py = (f64::from(y) * scale).round() as i32;
        let pw = (f64::from(width) * scale).round() as i32;
        let ph = (f64::from(height) * scale).round() as i32;
        let insert_after = if above {
            HWND_TOPMOST
        } else {
            std::ptr::null_mut()
        };
        let flags = SWP_NOACTIVATE | if above { 0 } else { SWP_NOZORDER };
        unsafe {
            SetWindowPos(hwnd, insert_after, px, py, pw, ph, flags);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = above;
        let Some(ns_window) = macos_window(window) else {
            return;
        };
        let screen_height = crate::app::monitor_geometry()
            .map(|area| area.height())
            .unwrap_or(1080);
        let origin_y = f64::from(screen_height - y - height);
        unsafe {
            mac_set_size(ns_window, f64::from(width.max(1)), f64::from(height.max(1)));
            mac_set_origin(ns_window, f64::from(x), origin_y);
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (window, x, y, width, height, above);
    }
}

/// Assert the topmost band for a normal window without calling present().
pub(crate) fn raise_topmost_only(window: &gtk::Window) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowLongPtrW,
            SetWindowPos, WS_EX_TOPMOST,
        };
        let Some(surface) = window.surface() else {
            return;
        };
        let Ok(win32) = surface.downcast::<gdk4_win32::Win32Surface>() else {
            return;
        };
        let hwnd = win32.handle().0 as windows_sys::Win32::Foundation::HWND;
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_TOPMOST as isize);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_NOOWNERZORDER
                    | SWP_SHOWWINDOW
                    | SWP_FRAMECHANGED,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// Put a normal window (settings) in front of everything, including the
/// topmost keyboard band, without changing how it is activated.
pub(crate) fn raise_and_topmost(window: &gtk::Window) {
    window.present();
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos,
        };
        let Some(surface) = window.surface() else {
            return;
        };
        let Ok(win32) = surface.downcast::<gdk4_win32::Win32Surface>() else {
            return;
        };
        let hwnd = win32.handle().0 as windows_sys::Win32::Foundation::HWND;
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
    }
}

fn apply_style(window: &gtk::ApplicationWindow, above: bool) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongPtrW,
            SetWindowPos, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        };
        let Some(hwnd) = hwnd_of(window) else {
            return;
        };
        unsafe {
            let mut style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            style |= (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
            style &= !(WS_EX_APPWINDOW as isize);
            if above {
                style |= WS_EX_TOPMOST as isize;
            } else {
                style &= !(WS_EX_TOPMOST as isize);
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            // SetWindowPos must receive HWND_TOPMOST / HWND_NOTOPMOST: a null
            // insert-after (the old code) did not actually promote the window
            // into the topmost band, so other topmost windows covered it.
            let insert_after = if above { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let Some(ns_window) = macos_window(window) else {
            return;
        };
        // NSWindowCollectionBehaviorCanJoinAllSpaces |
        // NSWindowCollectionBehaviorStationary |
        // NSWindowCollectionBehaviorIgnoresCycle |
        // NSWindowCollectionBehaviorFullScreenAuxiliary
        const BEHAVIOR: isize = 1 | (1 << 4) | (1 << 6) | (1 << 8);
        let level: isize = if above { 25 } else { 3 };
        unsafe {
            mac_set_level(ns_window, level);
            mac_set_collection_behavior(ns_window, BEHAVIOR);
            mac_set_hides_on_deactivate(ns_window, 0);
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = (window, above);
}

fn order_front(window: &gtk::ApplicationWindow) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
        if let Some(hwnd) = hwnd_of(window) {
            unsafe {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(ns_window) = macos_window(window) {
            unsafe {
                mac_order_front(ns_window);
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = window;
}

#[cfg(target_os = "windows")]
fn hwnd_of(window: &gtk::ApplicationWindow) -> Option<windows_sys::Win32::Foundation::HWND> {
    let surface = window.surface()?;
    let win32 = surface.downcast::<gdk4_win32::Win32Surface>().ok()?;
    Some(win32.handle().0 as windows_sys::Win32::Foundation::HWND)
}

#[cfg(target_os = "macos")]
fn macos_window(window: &gtk::ApplicationWindow) -> Option<*mut std::ffi::c_void> {
    let surface = window.surface()?;
    let macos = surface.downcast::<gdk4_macos::MacosSurface>().ok()?;
    let native = macos.native();
    if native.is_null() { None } else { Some(native) }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void};
    use std::sync::OnceLock;

    pub type Id = *mut c_void;
    type Sel = *const c_void;

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_msgSend();
        fn sel_registerName(name: *const c_char) -> Sel;
    }

    fn selector(name: &'static str) -> Sel {
        // Cache raw addresses as `usize` so the static stays `Sync`.
        static CACHE: OnceLock<std::sync::Mutex<Vec<(&'static str, usize)>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
        let mut guard = cache.lock().unwrap_or_else(|err| err.into_inner());
        if let Some((_, sel)) = guard.iter().find(|(key, _)| *key == name) {
            return *sel as Sel;
        }
        let c_name = std::ffi::CString::new(name).expect("selector has no NUL");
        let sel = unsafe { sel_registerName(c_name.as_ptr()) };
        guard.push((name, sel as usize));
        sel
    }

    pub unsafe fn send_int(obj: Id, name: &'static str, value: isize) {
        let sel = selector(name);
        let send: unsafe extern "C" fn(Id, Sel, isize) =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe {
            send(obj, sel, value);
        }
    }

    pub unsafe fn send_two_floats(obj: Id, name: &'static str, a: f64, b: f64) {
        let sel = selector(name);
        // Variadic call so the compiler sets the vector-register count on x86_64.
        let send: unsafe extern "C" fn(Id, Sel, ...) =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe {
            let _ = send(obj, sel, a, b);
        }
    }

    pub unsafe fn send_void(obj: Id, name: &'static str) {
        let sel = selector(name);
        let send: unsafe extern "C" fn(Id, Sel) =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe {
            send(obj, sel);
        }
    }
}

#[cfg(target_os = "macos")]
unsafe fn mac_set_level(window: *mut std::ffi::c_void, level: isize) {
    unsafe { mac::send_int(window, "setLevel:", level) };
}

#[cfg(target_os = "macos")]
unsafe fn mac_set_collection_behavior(window: *mut std::ffi::c_void, behavior: isize) {
    unsafe { mac::send_int(window, "setCollectionBehavior:", behavior) };
}

#[cfg(target_os = "macos")]
unsafe fn mac_set_hides_on_deactivate(window: *mut std::ffi::c_void, value: isize) {
    unsafe { mac::send_int(window, "setHidesOnDeactivate:", value) };
}

#[cfg(target_os = "macos")]
unsafe fn mac_set_size(window: *mut std::ffi::c_void, width: f64, height: f64) {
    unsafe { mac::send_two_floats(window, "setContentSize:", width, height) };
}

#[cfg(target_os = "macos")]
unsafe fn mac_set_origin(window: *mut std::ffi::c_void, x: f64, y: f64) {
    unsafe { mac::send_two_floats(window, "setFrameOrigin:", x, y) };
}

#[cfg(target_os = "macos")]
unsafe fn mac_order_front(window: *mut std::ffi::c_void) {
    unsafe { mac::send_void(window, "orderFrontRegardless") };
}

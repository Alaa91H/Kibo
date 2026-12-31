//! Kibo platform integration for Linux desktop, Windows and macOS.

#[cfg(target_os = "linux")]
pub mod active_window;
#[cfg(target_os = "windows")]
#[path = "active_window_windows.rs"]
pub mod active_window;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "active_window_other.rs"]
pub mod active_window;

#[cfg(target_os = "linux")]
pub mod clipboard;
#[cfg(target_os = "windows")]
#[path = "clipboard_windows.rs"]
pub mod clipboard;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "clipboard_other.rs"]
pub mod clipboard;

#[cfg(target_os = "linux")]
mod clipboard_wayland;
#[cfg(target_os = "linux")]
mod clipboard_x11;
pub mod doctor;
pub mod gamepad;
pub mod gif;
pub mod haptics;
pub mod inject;
#[cfg(target_os = "macos")]
mod inject_macos;
#[cfg(target_os = "windows")]
mod inject_windows;
#[cfg(target_os = "linux")]
pub mod input_source;
#[cfg(not(target_os = "linux"))]
#[path = "input_source_other.rs"]
pub mod input_source;
#[cfg(target_os = "linux")]
pub mod keymap_text;
#[cfg(target_os = "linux")]
pub mod probe;
#[cfg(not(target_os = "linux"))]
#[path = "probe_other.rs"]
pub mod probe;
#[cfg(target_os = "linux")]
pub mod protocol;
pub mod translate;
mod translate_apertium;
mod translate_deepl;
mod translate_google;
mod translate_http;
mod translate_libretranslate;
mod translate_lingva;
mod translate_microsoft;
mod translate_mozhi;
mod translate_mymemory;

#[cfg(target_os = "linux")]
pub mod tray;
#[cfg(target_os = "windows")]
#[path = "tray_windows.rs"]
pub mod tray;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "tray_other.rs"]
pub mod tray;

#[cfg(target_os = "linux")]
mod vkbd;
pub mod voice;
#[cfg(target_os = "windows")]
#[path = "voice_capture_windows.rs"]
pub mod voice_capture;
#[cfg(not(target_os = "windows"))]
pub mod voice_capture;
pub mod workarea;

/// Work area of the primary monitor, or `None` when unavailable.
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    workarea::work_area()
}
#[cfg(target_os = "linux")]
mod xtest;

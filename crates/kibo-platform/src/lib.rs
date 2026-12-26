//! Kibo platform integration (Linux desktop: Wayland wlroots, X11).

pub mod clipboard;
mod clipboard_wayland;
mod clipboard_x11;
mod doctor;
pub mod inject;
pub mod input_source;
pub mod keymap_text;
pub mod probe;
pub mod protocol;
pub mod translate;
mod translate_http;
mod translate_libretranslate;
mod translate_mymemory;
pub mod tray;
mod vkbd;
mod xtest;

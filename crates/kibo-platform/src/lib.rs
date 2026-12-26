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
pub mod tray;
mod vkbd;
mod xtest;

//! macOS key injection through CoreGraphics `CGEvent`.
//!
//! Text is posted as Unicode keyboard events, so the active input source does
//! not affect what Kibo types. Posting events needs the Accessibility or
//! Input Monitoring permission in System Settings → Privacy & Security.

use std::ffi::c_void;
use std::ptr;
use std::thread;
use std::time::Duration;

use anyhow::{Result, bail};

use crate::inject::{ControlKey, Modifier};

type CGEventRef = *mut c_void;

const K_CG_HID_EVENT_TAP: u32 = 0;
const MASK_SHIFT: u64 = 0x0002_0000;
const MASK_CONTROL: u64 = 0x0004_0000;
const MASK_ALTERNATE: u64 = 0x0008_0000;
const MASK_COMMAND: u64 = 0x0010_0000;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGEventCreateKeyboardEvent(
        source: *mut c_void,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventKeyboardSetUnicodeString(event: CGEventRef, length: usize, text: *const u16);
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventPost(tap: u32, event: CGEventRef);
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
}

/// True when this process may post synthetic keyboard events.
pub fn post_event_access() -> bool {
    unsafe { CGPreflightPostEventAccess() }
}

fn post_text_chunk(units: &[u16]) {
    unsafe {
        for key_down in [true, false] {
            let event = CGEventCreateKeyboardEvent(ptr::null_mut(), 0, key_down);
            if event.is_null() {
                continue;
            }
            CGEventKeyboardSetUnicodeString(event, units.len(), units.as_ptr());
            CGEventSetFlags(event, 0);
            CGEventPost(K_CG_HID_EVENT_TAP, event);
            CFRelease(event as *const c_void);
        }
    }
}

fn control_keycode(key: ControlKey) -> u16 {
    match key {
        ControlKey::KeyA => 0x00,
        ControlKey::KeyZ => 0x06,
        ControlKey::KeyX => 0x07,
        ControlKey::KeyC => 0x08,
        ControlKey::KeyV => 0x09,
        ControlKey::KeyY => 0x10,
        ControlKey::Enter => 0x24,
        ControlKey::Tab => 0x30,
        ControlKey::Backspace => 0x33,
        ControlKey::Escape => 0x35,
        ControlKey::F5 => 0x60,
        ControlKey::F6 => 0x61,
        ControlKey::F7 => 0x62,
        ControlKey::F3 => 0x63,
        ControlKey::F8 => 0x64,
        ControlKey::F9 => 0x65,
        ControlKey::F11 => 0x67,
        ControlKey::F10 => 0x6D,
        ControlKey::F12 => 0x6F,
        ControlKey::Home => 0x73,
        ControlKey::PageUp => 0x74,
        ControlKey::Delete => 0x75,
        ControlKey::F4 => 0x76,
        ControlKey::End => 0x77,
        ControlKey::F2 => 0x78,
        ControlKey::PageDown => 0x79,
        ControlKey::F1 => 0x7A,
        ControlKey::Left => 0x7B,
        ControlKey::Right => 0x7C,
        ControlKey::Down => 0x7D,
        ControlKey::Up => 0x7E,
    }
}

fn modifier_mask(modifier: Modifier) -> u64 {
    match modifier {
        Modifier::Ctrl => MASK_CONTROL,
        Modifier::Alt => MASK_ALTERNATE,
        Modifier::Shift => MASK_SHIFT,
        Modifier::Super => MASK_COMMAND,
    }
}

fn post_key(keycode: u16, flags: u64) -> Result<()> {
    if !post_event_access() {
        bail!(
            "macOS Accessibility permission is required: System Settings → Privacy & Security → Accessibility"
        );
    }
    unsafe {
        for key_down in [true, false] {
            let event = CGEventCreateKeyboardEvent(ptr::null_mut(), keycode, key_down);
            if event.is_null() {
                bail!("CoreGraphics could not create a keyboard event");
            }
            CGEventSetFlags(event, flags);
            CGEventPost(K_CG_HID_EVENT_TAP, event);
            CFRelease(event as *const c_void);
        }
    }
    Ok(())
}

pub struct MacosInjector;

impl MacosInjector {
    pub fn connect() -> Result<Self> {
        if !post_event_access() {
            bail!(
                "macOS Accessibility permission is required: System Settings → Privacy & Security → Accessibility"
            );
        }
        Ok(Self)
    }

    pub fn type_text<F: Fn() -> bool>(&mut self, text: &str, cancelled: &F) -> Result<()> {
        if !post_event_access() {
            bail!(
                "macOS Accessibility permission is required: System Settings → Privacy & Security → Accessibility"
            );
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        for chunk in units.chunks(16) {
            if cancelled() {
                bail!("cancelled");
            }
            post_text_chunk(chunk);
            thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }

    pub fn tap_control(&mut self, key: ControlKey) -> Result<()> {
        post_key(control_keycode(key), 0)
    }

    pub fn tap_chord(&mut self, mods: &[Modifier], key: ControlKey) -> Result<()> {
        let flags = mods
            .iter()
            .fold(0u64, |mask, modifier| mask | modifier_mask(*modifier));
        post_key(control_keycode(key), flags)
    }
}

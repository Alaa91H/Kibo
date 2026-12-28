//! Windows key injection through `SendInput`.
//!
//! Text is sent as Unicode key events, so the active keyboard layout never
//! changes what Kibo types. Control keys and chords use virtual-key codes.

use std::mem::size_of;
use std::thread;
use std::time::Duration;

use anyhow::{Result, bail};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_F1, VK_HOME, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT,
    VK_TAB, VK_UP,
};

use crate::inject::{ControlKey, Modifier};

fn key_event(vk: u16, up: bool, extended: bool) -> INPUT {
    let mut flags = 0u32;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode_event(unit: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != inputs.len() {
        bail!("SendInput failed: {}", std::io::Error::last_os_error());
    }
    Ok(())
}

fn press_key(vk: u16, extended: bool) -> Result<()> {
    send(&[
        key_event(vk, false, extended),
        key_event(vk, true, extended),
    ])
}

fn control_vk(key: ControlKey) -> (u16, bool) {
    let code = match key {
        ControlKey::Backspace => VK_BACK,
        ControlKey::Tab => VK_TAB,
        ControlKey::Enter => VK_RETURN,
        ControlKey::Delete => VK_DELETE,
        ControlKey::Left => VK_LEFT,
        ControlKey::Right => VK_RIGHT,
        ControlKey::Up => VK_UP,
        ControlKey::Down => VK_DOWN,
        ControlKey::Home => VK_HOME,
        ControlKey::End => VK_END,
        ControlKey::PageUp => VK_PRIOR,
        ControlKey::PageDown => VK_NEXT,
        ControlKey::Escape => VK_ESCAPE,
        ControlKey::F1 => VK_F1,
        ControlKey::F2 => VK_F1 + 1,
        ControlKey::F3 => VK_F1 + 2,
        ControlKey::F4 => VK_F1 + 3,
        ControlKey::F5 => VK_F1 + 4,
        ControlKey::F6 => VK_F1 + 5,
        ControlKey::F7 => VK_F1 + 6,
        ControlKey::F8 => VK_F1 + 7,
        ControlKey::F9 => VK_F1 + 8,
        ControlKey::F10 => VK_F1 + 9,
        ControlKey::F11 => VK_F1 + 10,
        ControlKey::F12 => VK_F1 + 11,
        ControlKey::KeyA => b'A' as u16,
        ControlKey::KeyC => b'C' as u16,
        ControlKey::KeyV => b'V' as u16,
        ControlKey::KeyX => b'X' as u16,
        ControlKey::KeyY => b'Y' as u16,
        ControlKey::KeyZ => b'Z' as u16,
    };
    let extended = matches!(
        key,
        ControlKey::Delete
            | ControlKey::Left
            | ControlKey::Right
            | ControlKey::Up
            | ControlKey::Down
            | ControlKey::Home
            | ControlKey::End
            | ControlKey::PageUp
            | ControlKey::PageDown
    );
    (code, extended)
}

fn modifier_vk(modifier: Modifier) -> u16 {
    match modifier {
        Modifier::Ctrl => VK_CONTROL,
        Modifier::Alt => VK_MENU,
        Modifier::Shift => VK_SHIFT,
        Modifier::Super => VK_LWIN,
    }
}

pub struct WindowsInjector;

impl WindowsInjector {
    pub fn connect() -> Result<Self> {
        Ok(Self)
    }

    pub fn type_text<F: Fn() -> bool>(&mut self, text: &str, cancelled: &F) -> Result<()> {
        for ch in text.chars() {
            if cancelled() {
                bail!("cancelled");
            }
            let mut units = [0u16; 2];
            let encoded = ch.encode_utf16(&mut units);
            let mut events = Vec::with_capacity(4);
            if encoded.len() == 2 {
                events.push(unicode_event(encoded[0], false));
                events.push(unicode_event(encoded[1], false));
                events.push(unicode_event(encoded[1], true));
                events.push(unicode_event(encoded[0], true));
            } else if let Some(unit) = encoded.first().copied() {
                events.push(unicode_event(unit, false));
                events.push(unicode_event(unit, true));
            } else {
                continue;
            }
            send(&events)?;
            thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    pub fn tap_control(&mut self, key: ControlKey) -> Result<()> {
        let (vk, extended) = control_vk(key);
        press_key(vk, extended)
    }

    pub fn tap_chord(&mut self, mods: &[Modifier], key: ControlKey) -> Result<()> {
        let (vk, extended) = control_vk(key);
        let mut events = Vec::new();
        for modifier in mods {
            events.push(key_event(modifier_vk(*modifier), false, false));
        }
        events.push(key_event(vk, false, extended));
        events.push(key_event(vk, true, extended));
        for modifier in mods.iter().rev() {
            events.push(key_event(modifier_vk(*modifier), true, false));
        }
        send(&events)
    }
}

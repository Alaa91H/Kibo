/// Injection backend selected at runtime by capability probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    #[cfg(target_os = "linux")]
    WaylandVkbd,
    #[cfg(target_os = "linux")]
    X11Xtest,
    #[cfg(target_os = "windows")]
    WindowsSendInput,
    #[cfg(target_os = "macos")]
    MacosQuartz,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    Unsupported,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            BackendKind::WaylandVkbd => "wayland-vkbd",
            #[cfg(target_os = "linux")]
            BackendKind::X11Xtest => "x11-xtest",
            #[cfg(target_os = "windows")]
            BackendKind::WindowsSendInput => "win32-sendinput",
            #[cfg(target_os = "macos")]
            BackendKind::MacosQuartz => "macos-quartz",
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            BackendKind::Unsupported => "unsupported",
        }
    }
}

/// Special keys that are sent as key events, not as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKey {
    Backspace,
    Tab,
    Enter,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    KeyA,
    KeyC,
    KeyV,
    KeyX,
    KeyY,
    KeyZ,
}

/// Modifier keys held around another key (chords and shortcuts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    /// Linux evdev key code (LeftCtrl 29, LeftAlt 56, LeftShift 42, LeftMeta 125).
    pub fn evdev(self) -> u16 {
        match self {
            Modifier::Ctrl => 29,
            Modifier::Alt => 56,
            Modifier::Shift => 42,
            Modifier::Super => 125,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "ctrl",
            Modifier::Alt => "alt",
            Modifier::Shift => "shift",
            Modifier::Super => "super",
        }
    }

    /// XKB effective modifier mask for the standard `us` keymap
    /// (Shift 1, Control 4, Mod1/Alt 8, Mod4/Super 64).
    pub fn xkb_mask(self) -> u32 {
        match self {
            Modifier::Shift => 1,
            Modifier::Ctrl => 4,
            Modifier::Alt => 8,
            Modifier::Super => 64,
        }
    }
}

impl ControlKey {
    /// Linux evdev key code (Backspace 14, Tab 15, Enter 28, Home 102, Up 103,
    /// PageUp 104, Left 105, Right 106, End 107, Down 108, PageDown 109,
    /// Delete 111).
    pub fn evdev(self) -> u16 {
        match self {
            ControlKey::Backspace => 14,
            ControlKey::Tab => 15,
            ControlKey::Enter => 28,
            ControlKey::Home => 102,
            ControlKey::Up => 103,
            ControlKey::PageUp => 104,
            ControlKey::Left => 105,
            ControlKey::Right => 106,
            ControlKey::End => 107,
            ControlKey::Down => 108,
            ControlKey::PageDown => 109,
            ControlKey::Delete => 111,
            ControlKey::Escape => 1,
            ControlKey::F1 => 59,
            ControlKey::F2 => 60,
            ControlKey::F3 => 61,
            ControlKey::F4 => 62,
            ControlKey::F5 => 63,
            ControlKey::F6 => 64,
            ControlKey::F7 => 65,
            ControlKey::F8 => 66,
            ControlKey::F9 => 67,
            ControlKey::F10 => 68,
            ControlKey::F11 => 87,
            ControlKey::F12 => 88,
            ControlKey::KeyA => 30,
            ControlKey::KeyC => 46,
            ControlKey::KeyV => 47,
            ControlKey::KeyX => 45,
            ControlKey::KeyY => 21,
            ControlKey::KeyZ => 44,
        }
    }

    /// Name used in `VKBD key control=<name>` log lines and error messages.
    pub fn name(self) -> &'static str {
        match self {
            ControlKey::Backspace => "backspace",
            ControlKey::Tab => "tab",
            ControlKey::Enter => "enter",
            ControlKey::Delete => "delete",
            ControlKey::Left => "left",
            ControlKey::Right => "right",
            ControlKey::Up => "up",
            ControlKey::Down => "down",
            ControlKey::Home => "home",
            ControlKey::End => "end",
            ControlKey::PageUp => "pageup",
            ControlKey::PageDown => "pagedown",
            ControlKey::Escape => "escape",
            ControlKey::F1 => "f1",
            ControlKey::F2 => "f2",
            ControlKey::F3 => "f3",
            ControlKey::F4 => "f4",
            ControlKey::F5 => "f5",
            ControlKey::F6 => "f6",
            ControlKey::F7 => "f7",
            ControlKey::F8 => "f8",
            ControlKey::F9 => "f9",
            ControlKey::F10 => "f10",
            ControlKey::F11 => "f11",
            ControlKey::F12 => "f12",
            ControlKey::KeyA => "a",
            ControlKey::KeyC => "c",
            ControlKey::KeyV => "v",
            ControlKey::KeyX => "x",
            ControlKey::KeyY => "y",
            ControlKey::KeyZ => "z",
        }
    }

    /// Letter key for a single lowercase ASCII letter, when a chord can use it.
    pub fn letter(ch: char) -> Option<ControlKey> {
        match ch {
            'a' => Some(ControlKey::KeyA),
            'c' => Some(ControlKey::KeyC),
            'v' => Some(ControlKey::KeyV),
            'x' => Some(ControlKey::KeyX),
            'y' => Some(ControlKey::KeyY),
            'z' => Some(ControlKey::KeyZ),
            _ => None,
        }
    }
}

//! Key injection backend abstraction (ADR-0001).

use std::time::Duration;

use anyhow::Result;

use crate::vkbd::Vkbd;
use crate::xtest::Xtest;

/// Injection backend selected at runtime by capability probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    WaylandVkbd,
    X11Xtest,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            BackendKind::WaylandVkbd => "wayland-vkbd",
            BackendKind::X11Xtest => "x11-xtest",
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
}

impl ControlKey {
    /// Linux evdev key code (Backspace 14, Tab 15, Enter 28, Left 105,
    /// Right 106, Delete 111).
    pub fn evdev(self) -> u16 {
        match self {
            ControlKey::Backspace => 14,
            ControlKey::Tab => 15,
            ControlKey::Enter => 28,
            ControlKey::Left => 105,
            ControlKey::Right => 106,
            ControlKey::Delete => 111,
        }
    }

    /// Name used in `KIBO key control=<name>` log lines and error messages.
    pub fn name(self) -> &'static str {
        match self {
            ControlKey::Backspace => "backspace",
            ControlKey::Tab => "tab",
            ControlKey::Enter => "enter",
            ControlKey::Delete => "delete",
            ControlKey::Left => "left",
            ControlKey::Right => "right",
        }
    }
}

enum Inner {
    Wayland(Box<Vkbd>),
    X11(Box<Xtest>),
}

pub struct Injector {
    inner: Inner,
}

impl Injector {
    pub fn connect(kind: BackendKind) -> Result<Self> {
        let inner = match kind {
            BackendKind::WaylandVkbd => Inner::Wayland(Box::new(Vkbd::connect()?)),
            BackendKind::X11Xtest => Inner::X11(Box::new(Xtest::connect()?)),
        };
        Ok(Self { inner })
    }

    /// Type text into the focused application.
    pub fn type_text(&mut self, text: &str) -> Result<()> {
        match &mut self.inner {
            Inner::Wayland(vkbd) => vkbd.type_text(text, Duration::from_millis(8)),
            Inner::X11(xtest) => xtest.type_text(text, Duration::from_millis(60)),
        }
    }

    /// Send a control key (Backspace, Tab, Enter, Delete, Left, Right) to the
    /// focused application.
    pub fn tap_control(&mut self, key: ControlKey) -> Result<()> {
        match &mut self.inner {
            Inner::Wayland(vkbd) => vkbd.tap_layout_key(key.evdev(), Duration::from_millis(8)),
            Inner::X11(xtest) => xtest.tap_evdev(key.evdev(), Duration::from_millis(40)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_key_evdev_codes() {
        assert_eq!(ControlKey::Backspace.evdev(), 14);
        assert_eq!(ControlKey::Tab.evdev(), 15);
        assert_eq!(ControlKey::Enter.evdev(), 28);
        assert_eq!(ControlKey::Left.evdev(), 105);
        assert_eq!(ControlKey::Right.evdev(), 106);
        assert_eq!(ControlKey::Delete.evdev(), 111);
    }

    #[test]
    fn control_key_names() {
        assert_eq!(ControlKey::Backspace.name(), "backspace");
        assert_eq!(ControlKey::Tab.name(), "tab");
        assert_eq!(ControlKey::Enter.name(), "enter");
        assert_eq!(ControlKey::Delete.name(), "delete");
        assert_eq!(ControlKey::Left.name(), "left");
        assert_eq!(ControlKey::Right.name(), "right");
    }

    #[test]
    fn backend_labels() {
        assert_eq!(BackendKind::WaylandVkbd.label(), "wayland-vkbd");
        assert_eq!(BackendKind::X11Xtest.label(), "x11-xtest");
    }
}

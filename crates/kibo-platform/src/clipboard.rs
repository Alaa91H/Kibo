//! Clipboard watching without keyboard focus (S6).
//!
//! * wlroots Wayland: `zwlr_data_control_manager_v1` (Sway, Hyprland).
//! * X11: XFixes CLIPBOARD selection notifications.
//!
//! The watcher runs in its own thread and reports every text selection as a
//! [`ClipboardEvent`]. Text larger than [`MAX_TEXT_CHARS`] characters is
//! refused with an error event instead of being truncated silently.

use std::sync::mpsc::Sender;

use crate::inject::BackendKind;
use crate::probe::{WaylandCaps, X11Caps};
use crate::{clipboard_wayland, clipboard_x11};

/// Longest clipboard text Kibo keeps in its history (characters).
pub const MAX_TEXT_CHARS: usize = 2000;

/// KDE password-manager hint target/MIME type. Password managers add this to
/// the clipboard selection; consumers must not store or display such text.
pub const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";

/// True when an offered MIME/target list includes the KDE password hint
/// (matched case-insensitively).
pub fn has_password_hint<'a>(items: impl IntoIterator<Item = &'a str>) -> bool {
    items
        .into_iter()
        .any(|item| item.eq_ignore_ascii_case(PASSWORD_HINT))
}

/// Clipboard backend chosen at runtime from capability probe results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardBackend {
    WlrDataControl,
    XFixes,
}

impl ClipboardBackend {
    pub fn label(self) -> &'static str {
        match self {
            ClipboardBackend::WlrDataControl => "wlr-data-control",
            ClipboardBackend::XFixes => "x11-xfixes",
        }
    }
}

/// Events sent from the clipboard watcher thread to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardEvent {
    Text(String),
    Error(String),
}

/// Pick the clipboard backend for a session from the probed capabilities.
///
/// This is the single source of that decision: the app uses it to start the
/// watcher and `doctor` uses it to report what the build supports.
pub fn choose(
    backend: BackendKind,
    wayland: Option<&WaylandCaps>,
    x11: Option<&X11Caps>,
) -> Option<ClipboardBackend> {
    match backend {
        BackendKind::WaylandVkbd => wayland
            .filter(|caps| caps.data_control_wlr)
            .map(|_| ClipboardBackend::WlrDataControl),
        BackendKind::X11Xtest => x11
            .filter(|caps| caps.xfixes)
            .map(|_| ClipboardBackend::XFixes),
    }
}

/// Start the clipboard watcher thread for `backend`.
///
/// Errors after start (lost compositor, unreadable selection, oversized text)
/// arrive as [`ClipboardEvent::Error`].
pub fn spawn(backend: ClipboardBackend, tx: Sender<ClipboardEvent>) {
    let worker_tx = tx.clone();
    let worker = move || {
        let result = match backend {
            ClipboardBackend::WlrDataControl => clipboard_wayland::watch(worker_tx.clone()),
            ClipboardBackend::XFixes => clipboard_x11::watch(worker_tx.clone()),
        };
        if let Err(err) = result {
            let _ = worker_tx.send(ClipboardEvent::Error(format!("{err:#}")));
        }
    };
    if let Err(err) = std::thread::Builder::new()
        .name("kibo-clipboard".into())
        .spawn(worker)
    {
        let _ = tx.send(ClipboardEvent::Error(format!(
            "cannot start the clipboard watcher thread: {err}"
        )));
    }
}

/// Send a text selection to the app after the size check (both backends).
pub(crate) fn deliver(tx: &Sender<ClipboardEvent>, text: String) {
    if text.is_empty() {
        return;
    }
    let count = text.chars().count();
    if count > MAX_TEXT_CHARS {
        let _ = tx.send(ClipboardEvent::Error(format!(
            "clipboard text is too large ({count} characters, limit {MAX_TEXT_CHARS})"
        )));
        return;
    }
    let _ = tx.send(ClipboardEvent::Text(text));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn backend_labels() {
        assert_eq!(ClipboardBackend::WlrDataControl.label(), "wlr-data-control");
        assert_eq!(ClipboardBackend::XFixes.label(), "x11-xfixes");
    }

    #[test]
    fn choose_follows_capabilities() {
        let wlr = WaylandCaps {
            data_control_wlr: true,
            ..Default::default()
        };
        let ext_only = WaylandCaps {
            data_control_ext: true,
            ..Default::default()
        };
        assert_eq!(
            choose(BackendKind::WaylandVkbd, Some(&wlr), None),
            Some(ClipboardBackend::WlrDataControl)
        );
        assert_eq!(
            choose(BackendKind::WaylandVkbd, Some(&ext_only), None),
            None
        );
        let x11 = X11Caps {
            xtest: true,
            xfixes: true,
            xkb: true,
            screen: "1280x800".into(),
        };
        let no_xfixes = X11Caps {
            xfixes: false,
            ..x11.clone()
        };
        assert_eq!(
            choose(BackendKind::X11Xtest, None, Some(&x11)),
            Some(ClipboardBackend::XFixes)
        );
        assert_eq!(choose(BackendKind::X11Xtest, None, Some(&no_xfixes)), None);
    }

    #[test]
    fn password_hint_is_detected_case_insensitively() {
        assert!(has_password_hint([
            "text/plain;charset=utf-8",
            "x-kde-passwordManagerHint"
        ]));
        assert!(has_password_hint(["X-KDE-PASSWORDMANAGERHINT"]));
        assert!(!has_password_hint(["text/plain", "UTF8_STRING"]));
        assert!(!has_password_hint(Vec::<&str>::new()));
    }

    #[test]
    fn deliver_sends_text_and_drops_empty_text() {
        let (tx, rx) = mpsc::channel();
        deliver(&tx, String::new());
        assert!(rx.try_recv().is_err());
        deliver(&tx, "hello".into());
        assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text("hello".into())));
    }

    #[test]
    fn deliver_refuses_oversized_text_with_an_error() {
        let (tx, rx) = mpsc::channel();
        let huge = "a".repeat(MAX_TEXT_CHARS + 1);
        deliver(&tx, huge);
        match rx.try_recv() {
            Ok(ClipboardEvent::Error(message)) => {
                assert!(message.contains("too large"), "{message}");
                assert!(message.contains(&MAX_TEXT_CHARS.to_string()));
            }
            other => panic!("expected an error event, got {other:?}"),
        }
    }
}

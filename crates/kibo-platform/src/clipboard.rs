//! Clipboard watching without keyboard focus (S6).
//!
//! * wlroots Wayland: `zwlr_data_control_manager_v1` (Sway, Hyprland).
//! * X11: XFixes CLIPBOARD selection notifications.
//!
//! The watcher runs in its own thread and reports every text selection as a
//! [`ClipboardEvent`]. The watcher has no size limit: text of any length is
//! delivered whole (X11 large selections use `INCR` transfers, ADR-0016).

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::inject::BackendKind;
use crate::probe::{WaylandCaps, X11Caps};
use crate::{clipboard_wayland, clipboard_x11};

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

/// Sender used by both watchers: a successful send also wakes the UI, so a
/// delivered selection can never sit unread in the channel.
#[derive(Clone)]
pub(crate) struct ClipboardSink {
    tx: Sender<ClipboardEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl ClipboardSink {
    pub(crate) fn new(tx: Sender<ClipboardEvent>, notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { tx, notify }
    }

    pub(crate) fn send(&self, event: ClipboardEvent) {
        if self.tx.send(event).is_ok() {
            (self.notify)();
        }
    }

    /// Send a text selection to the app (both backends). Empty text is dropped.
    pub(crate) fn deliver(&self, text: String) {
        if !text.is_empty() {
            self.send(ClipboardEvent::Text(text));
        }
    }
}

/// Replace the system clipboard text.
///
/// Wayland uses `wl-copy`; X11 uses `xclip`. Both fork into the background to
/// own the selection, so stdout/stderr are not piped. A short pause lets the
/// new owner publish the selection before a paste shortcut runs.
pub fn write_text(backend: ClipboardBackend, text: &str) -> Result<(), String> {
    let (program, args): (&str, &[&str]) = match backend {
        ClipboardBackend::WlrDataControl => ("wl-copy", &[]),
        ClipboardBackend::XFixes => ("xclip", &["-selection", "clipboard", "-i"]),
    };
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("{program}: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|err| format!("{program} stdin: {err}"))?;
    }
    let status = child.wait().map_err(|err| format!("{program}: {err}"))?;
    if !status.success() {
        return Err(format!("{program} exited with {status}"));
    }
    std::thread::sleep(std::time::Duration::from_millis(120));
    Ok(())
}

/// Start the clipboard watcher thread and call `notify` after every event is
/// queued (text or error). The notifier is required so a caller cannot queue
/// clipboard events without waking its consumer. Errors after start (lost
/// compositor, unreadable selection, oversized text) arrive as
/// [`ClipboardEvent::Error`].
pub fn spawn_with_notify<F>(backend: ClipboardBackend, tx: Sender<ClipboardEvent>, notify: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let sink = ClipboardSink::new(tx, Arc::new(notify));
    let worker_sink = sink.clone();
    let worker = move || {
        let result = match backend {
            ClipboardBackend::WlrDataControl => clipboard_wayland::watch(worker_sink.clone()),
            ClipboardBackend::XFixes => clipboard_x11::watch(worker_sink.clone()),
        };
        if let Err(err) = result {
            worker_sink.send(ClipboardEvent::Error(format!("{err:#}")));
        }
    };
    if let Err(err) = std::thread::Builder::new()
        .name("kibo-clipboard".into())
        .spawn(worker)
    {
        sink.send(ClipboardEvent::Error(format!(
            "cannot start the clipboard watcher thread: {err}"
        )));
    }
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
        let sink = ClipboardSink::new(tx, Arc::new(|| {}));
        sink.deliver(String::new());
        assert!(rx.try_recv().is_err());
        sink.deliver("hello".into());
        assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text("hello".into())));
    }

    #[test]
    fn deliver_keeps_long_text_whole() {
        let (tx, rx) = mpsc::channel();
        let sink = ClipboardSink::new(tx, Arc::new(|| {}));
        let huge = "a".repeat(300_000);
        sink.deliver(huge.clone());
        assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text(huge)));
    }

    #[test]
    fn sink_wakes_after_each_queued_event_and_not_when_dropped() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (tx, rx) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let sink = ClipboardSink::new(
            tx,
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        sink.deliver(String::new());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        sink.deliver("first".into());
        sink.send(ClipboardEvent::Error("lost owner".into()));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text("first".into())));
        assert_eq!(
            rx.try_recv(),
            Ok(ClipboardEvent::Error("lost owner".into()))
        );
        drop(rx);
        sink.deliver("after close".into());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}

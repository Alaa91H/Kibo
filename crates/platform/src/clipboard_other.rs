//! Clipboard history watcher for macOS and other Unix desktops.
//!
//! macOS copies go through `pbcopy`/`pbpaste`, which are present on every Mac.

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::inject::BackendKind;
use crate::probe::{WaylandCaps, X11Caps};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardBackend {
    MacosPasteboard,
}

impl ClipboardBackend {
    pub fn label(self) -> &'static str {
        match self {
            ClipboardBackend::MacosPasteboard => "macos-pasteboard",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardEvent {
    Text(String),
    Error(String),
}

/// Pick the clipboard backend; macOS always has the general pasteboard.
pub fn choose(
    _backend: BackendKind,
    _wayland: Option<&WaylandCaps>,
    _x11: Option<&X11Caps>,
) -> Option<ClipboardBackend> {
    Some(ClipboardBackend::MacosPasteboard)
}

/// Files on the clipboard are only read on Windows (CF_HDROP).
pub fn read_file_list() -> Vec<std::path::PathBuf> {
    Vec::new()
}

fn read_text() -> Option<String> {
    let output = Command::new("/usr/bin/pbpaste").output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Replace the clipboard text through `pbcopy`.
pub fn write_text(_backend: ClipboardBackend, text: &str) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("pbcopy: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|err| format!("pbcopy stdin: {err}"))?;
    }
    let status = child.wait().map_err(|err| format!("pbcopy: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("pbcopy exited with {status}"))
    }
}

#[derive(Clone)]
struct ClipboardSink {
    tx: Sender<ClipboardEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl ClipboardSink {
    fn send(&self, event: ClipboardEvent) {
        if self.tx.send(event).is_ok() {
            (self.notify)();
        }
    }

    fn deliver(&self, text: String) {
        if !text.is_empty() {
            self.send(ClipboardEvent::Text(text));
        }
    }
}

/// Start the clipboard watcher thread, polling the macOS pasteboard.
pub fn spawn_with_notify<F>(_backend: ClipboardBackend, tx: Sender<ClipboardEvent>, notify: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let sink = ClipboardSink {
        tx,
        notify: Arc::new(notify),
    };
    let worker_sink = sink.clone();
    let spawned = std::thread::Builder::new()
        .name("vk-clipboard".into())
        .spawn(move || {
            let mut last = read_text();
            loop {
                std::thread::sleep(Duration::from_millis(300));
                let Some(text) = read_text() else {
                    continue;
                };
                if last.as_deref() == Some(text.as_str()) {
                    continue;
                }
                last = Some(text.clone());
                worker_sink.deliver(text);
            }
        });
    if let Err(err) = spawned {
        sink.send(ClipboardEvent::Error(format!(
            "cannot start the clipboard watcher thread: {err}"
        )));
    }
}

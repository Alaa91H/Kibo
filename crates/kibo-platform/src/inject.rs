//! Key injection backend abstraction (ADR-0001).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
#[cfg(target_os = "linux")]
use std::time::Duration;

use anyhow::{Context as _, Result, bail};

#[cfg(target_os = "macos")]
use crate::inject_macos::MacosInjector;
#[cfg(target_os = "windows")]
use crate::inject_windows::WindowsInjector;
#[cfg(target_os = "linux")]
use crate::vkbd::Vkbd;
#[cfg(target_os = "linux")]
use crate::xtest::Xtest;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use std::marker::PhantomData;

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

    /// Name used in `KIBO key control=<name>` log lines and error messages.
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

enum Inner {
    #[cfg(target_os = "linux")]
    Wayland(Box<Vkbd>),
    #[cfg(target_os = "linux")]
    X11(Box<Xtest>),
    #[cfg(target_os = "windows")]
    Windows(Box<WindowsInjector>),
    #[cfg(target_os = "macos")]
    Macos(Box<MacosInjector>),
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    Unsupported(PhantomData<()>),
}

pub struct Injector {
    inner: Inner,
}

impl Injector {
    pub fn connect(kind: BackendKind) -> Result<Self> {
        let inner = match kind {
            #[cfg(target_os = "linux")]
            BackendKind::WaylandVkbd => Inner::Wayland(Box::new(Vkbd::connect()?)),
            #[cfg(target_os = "linux")]
            BackendKind::X11Xtest => Inner::X11(Box::new(Xtest::connect()?)),
            #[cfg(target_os = "windows")]
            BackendKind::WindowsSendInput => Inner::Windows(Box::new(WindowsInjector::connect()?)),
            #[cfg(target_os = "macos")]
            BackendKind::MacosQuartz => Inner::Macos(Box::new(MacosInjector::connect()?)),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            BackendKind::Unsupported => bail!("key injection is not supported on this platform"),
        };
        Ok(Self { inner })
    }

    /// Type text into the focused application. `cancelled` is checked between
    /// characters; when it returns true the call fails with `cancelled`.
    pub fn type_text<F: Fn() -> bool>(&mut self, text: &str, cancelled: &F) -> Result<()> {
        match &mut self.inner {
            #[cfg(target_os = "linux")]
            Inner::Wayland(vkbd) => vkbd.type_text(text, Duration::from_millis(1), cancelled),
            #[cfg(target_os = "linux")]
            Inner::X11(xtest) => xtest.type_text(text, Duration::from_millis(10), cancelled),
            #[cfg(target_os = "windows")]
            Inner::Windows(injector) => injector.type_text(text, cancelled),
            #[cfg(target_os = "macos")]
            Inner::Macos(injector) => injector.type_text(text, cancelled),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            Inner::Unsupported(_) => bail!("key injection is not supported on this platform"),
        }
    }

    /// Send a control key (Backspace, Tab, Enter, Delete, arrows, Home, End,
    /// PageUp, PageDown, Escape, F1–F12, or a chord letter) to the focused
    /// application.
    pub fn tap_control(&mut self, key: ControlKey) -> Result<()> {
        match &mut self.inner {
            #[cfg(target_os = "linux")]
            Inner::Wayland(vkbd) => vkbd.tap_layout_key(key.evdev(), Duration::from_millis(8)),
            #[cfg(target_os = "linux")]
            Inner::X11(xtest) => xtest.tap_evdev(key.evdev(), Duration::from_millis(8)),
            #[cfg(target_os = "windows")]
            Inner::Windows(injector) => injector.tap_control(key),
            #[cfg(target_os = "macos")]
            Inner::Macos(injector) => injector.tap_control(key),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            Inner::Unsupported(_) => bail!("key injection is not supported on this platform"),
        }
    }

    /// Hold the given modifiers around one key tap (Ctrl+C, Shift+Left, ...).
    pub fn tap_chord(&mut self, mods: &[Modifier], key: ControlKey) -> Result<()> {
        match &mut self.inner {
            #[cfg(target_os = "linux")]
            Inner::Wayland(vkbd) => vkbd.tap_chord(mods, key.evdev()),
            #[cfg(target_os = "linux")]
            Inner::X11(xtest) => xtest.tap_chord(mods, key.evdev()),
            #[cfg(target_os = "windows")]
            Inner::Windows(injector) => injector.tap_chord(mods, key),
            #[cfg(target_os = "macos")]
            Inner::Macos(injector) => injector.tap_chord(mods, key),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            Inner::Unsupported(_) => bail!("key injection is not supported on this platform"),
        }
    }

    /// Type a block of text: normalize line endings, turn tabs into spaces and
    /// send Enter between lines (control characters are never sent as text).
    pub fn type_block<F: Fn() -> bool>(&mut self, text: &str, cancelled: &F) -> Result<()> {
        let normalized = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', " ");
        let mut lines = normalized.split('\n');
        if let Some(first) = lines.next() {
            self.type_text(first, cancelled)?;
        }
        for line in lines {
            if cancelled() {
                bail!("cancelled");
            }
            self.tap_control(ControlKey::Enter)?;
            self.type_text(line, cancelled)?;
        }
        Ok(())
    }
}

/// One action queued on the injection worker thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InjectAction {
    /// Type text; line breaks become Enter and tabs become spaces.
    TypeText(String),
    /// Send one control key event.
    TapControl(ControlKey),
    /// Replace the last `backspaces` characters with `text` (used when a
    /// suggestion differs from the typed prefix in Arabic hamza forms).
    Replace { backspaces: usize, text: String },
    /// Hold modifiers around one key tap.
    TapChord {
        mods: Vec<Modifier>,
        key: ControlKey,
    },
}

/// Result of one queued injection action, in the same order as queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InjectDone {
    pub id: u64,
    pub result: std::result::Result<(), String>,
}

/// Error message of an action stopped by [`InjectHandle::cancel`].
const CANCELLED: &str = "cancelled";

/// True when a job was queued before the latest cancel request.
///
/// Every queued action carries the cancel generation it was queued in, and
/// [`InjectHandle::cancel`] advances the generation, so actions queued
/// afterwards still run.
fn job_cancelled(generation: &AtomicU64, job: u64) -> bool {
    generation.load(Ordering::SeqCst) != job
}

/// Handle to the key-injection worker thread.
///
/// The backend connection lives on its own thread, so typing long text (a long
/// clipboard entry or a translation result) never blocks the GTK main loop.
pub struct InjectHandle {
    tx: Sender<(u64, u64, InjectAction)>,
    cancel_generation: Arc<AtomicU64>,
}

impl InjectHandle {
    /// Connect the requested backend and start its worker thread. The returned
    /// receiver gets one [`InjectDone`] for every queued action, in order.
    pub fn spawn(kind: BackendKind) -> Result<(Self, Receiver<InjectDone>)> {
        Self::spawn_with_notify(kind, || {})
    }

    /// Like [`InjectHandle::spawn`], and call `notify` on the worker thread
    /// after every [`InjectDone`] is sent so the UI can drain the receiver on
    /// its own main loop instead of polling it with a timer.
    pub fn spawn_with_notify<F>(
        kind: BackendKind,
        notify: F,
    ) -> Result<(Self, Receiver<InjectDone>)>
    where
        F: Fn() + Send + 'static,
    {
        let (job_tx, job_rx) = mpsc::channel::<(u64, u64, InjectAction)>();
        let (done_tx, done_rx) = mpsc::channel::<InjectDone>();
        let (ready_tx, ready_rx) = mpsc::channel::<std::result::Result<(), String>>();
        let cancel_generation = Arc::new(AtomicU64::new(0));
        let worker_generation = Arc::clone(&cancel_generation);
        thread::Builder::new()
            .name("kibo-inject".into())
            .spawn(move || {
                let mut injector = match Injector::connect(kind) {
                    Ok(injector) => {
                        let _ = ready_tx.send(Ok(()));
                        injector
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(format!("{err:#}")));
                        return;
                    }
                };
                while let Ok((id, generation, action)) = job_rx.recv() {
                    let cancelled = || job_cancelled(&worker_generation, generation);
                    let result = if cancelled() {
                        Err(CANCELLED.to_string())
                    } else {
                        match action {
                            InjectAction::TypeText(text) => injector.type_block(&text, &cancelled),
                            InjectAction::TapControl(key) => injector.tap_control(key),
                            InjectAction::TapChord { mods, key } => injector.tap_chord(&mods, key),
                            InjectAction::Replace { backspaces, text } => (|| {
                                for _ in 0..backspaces {
                                    if cancelled() {
                                        bail!("cancelled");
                                    }
                                    injector.tap_control(ControlKey::Backspace)?;
                                }
                                injector.type_block(&text, &cancelled)
                            })(
                            ),
                        }
                        .map_err(|err| format!("{err:#}"))
                    };
                    if done_tx.send(InjectDone { id, result }).is_err() {
                        break;
                    }
                    notify();
                }
            })
            .context("cannot start the key injection thread")?;
        match ready_rx
            .recv()
            .context("key injection thread stopped before it was ready")?
        {
            Ok(()) => Ok((
                Self {
                    tx: job_tx,
                    cancel_generation,
                },
                done_rx,
            )),
            Err(message) => bail!("{message}"),
        }
    }

    /// Queue one action. Returns an error string when the worker has stopped.
    pub fn send(&self, id: u64, action: InjectAction) -> std::result::Result<(), String> {
        let generation = self.cancel_generation.load(Ordering::SeqCst);
        self.tx
            .send((id, generation, action))
            .map_err(|_| "key injection thread is not running".to_string())
    }

    /// Stop the action being executed and drop every action queued before this
    /// call. Actions queued afterwards run normally. Stopped actions report
    /// `Err("cancelled")` on the done receiver.
    pub fn cancel(&self) {
        self.cancel_generation.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(all(test, target_os = "linux"))]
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
        assert_eq!(ControlKey::Up.evdev(), 103);
        assert_eq!(ControlKey::Down.evdev(), 108);
        assert_eq!(ControlKey::Home.evdev(), 102);
        assert_eq!(ControlKey::End.evdev(), 107);
        assert_eq!(ControlKey::PageUp.evdev(), 104);
        assert_eq!(ControlKey::PageDown.evdev(), 109);
    }

    #[test]
    fn phase2_keys_and_modifiers_have_codes_and_names() {
        assert_eq!(ControlKey::Escape.evdev(), 1);
        assert_eq!(ControlKey::F1.evdev(), 59);
        assert_eq!(ControlKey::F10.evdev(), 68);
        assert_eq!(ControlKey::F11.evdev(), 87);
        assert_eq!(ControlKey::F12.evdev(), 88);
        assert_eq!(ControlKey::KeyC.evdev(), 46);
        assert_eq!(ControlKey::KeyV.evdev(), 47);
        assert_eq!(ControlKey::F12.name(), "f12");
        assert_eq!(Modifier::Shift.xkb_mask(), 1);
        assert_eq!(Modifier::Ctrl.xkb_mask(), 4);
        assert_eq!(Modifier::Alt.xkb_mask(), 8);
        assert_eq!(Modifier::Super.xkb_mask(), 64);
        assert_eq!(ControlKey::letter('c'), Some(ControlKey::KeyC));
        assert_eq!(ControlKey::letter('q'), None);
        assert_eq!(Modifier::Ctrl.evdev(), 29);
        assert_eq!(Modifier::Alt.evdev(), 56);
        assert_eq!(Modifier::Shift.evdev(), 42);
        assert_eq!(Modifier::Super.evdev(), 125);
        assert_eq!(Modifier::Super.name(), "super");
    }

    #[test]
    fn control_key_names() {
        assert_eq!(ControlKey::Backspace.name(), "backspace");
        assert_eq!(ControlKey::Tab.name(), "tab");
        assert_eq!(ControlKey::Enter.name(), "enter");
        assert_eq!(ControlKey::Delete.name(), "delete");
        assert_eq!(ControlKey::Left.name(), "left");
        assert_eq!(ControlKey::Right.name(), "right");
        assert_eq!(ControlKey::Up.name(), "up");
        assert_eq!(ControlKey::Down.name(), "down");
        assert_eq!(ControlKey::Home.name(), "home");
        assert_eq!(ControlKey::End.name(), "end");
        assert_eq!(ControlKey::PageUp.name(), "pageup");
        assert_eq!(ControlKey::PageDown.name(), "pagedown");
    }

    #[test]
    fn backend_labels() {
        assert_eq!(BackendKind::WaylandVkbd.label(), "wayland-vkbd");
        assert_eq!(BackendKind::X11Xtest.label(), "x11-xtest");
    }

    #[test]
    fn cancel_generation_only_stops_jobs_queued_before_the_cancel() {
        let generation = AtomicU64::new(0);
        let first = generation.load(Ordering::SeqCst);
        assert!(!job_cancelled(&generation, first));
        generation.fetch_add(1, Ordering::SeqCst);
        assert!(job_cancelled(&generation, first));
        let second = generation.load(Ordering::SeqCst);
        assert!(!job_cancelled(&generation, second));
    }
}

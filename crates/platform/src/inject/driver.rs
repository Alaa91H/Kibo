use super::*;

pub(crate) enum Inner {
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

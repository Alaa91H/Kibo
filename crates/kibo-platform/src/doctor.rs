//! Doctor-style capability report (`kibo doctor`): what THIS build supports.

#[cfg(target_os = "linux")]
use crate::clipboard::{self, ClipboardBackend};
#[cfg(target_os = "linux")]
use crate::inject::BackendKind;
use crate::probe::Capabilities;

impl Capabilities {
    /// Doctor-style capability lines: `(name, status, detail)`.
    ///
    /// The status describes what THIS build of Kibo supports, not only what
    /// the platform offers: capabilities the product does not implement yet
    /// are reported as `unsupported` with `not implemented in this build`.
    pub fn report_lines(&self) -> Vec<(&'static str, &'static str, String)> {
        let backend = self.backend();
        let mut lines = vec![("key injection", backend.status, backend.detail.clone())];

        #[cfg(target_os = "linux")]
        {
            if self.session == "wayland" {
                if self.wayland.as_ref().is_some_and(|w| w.layer_shell) {
                    lines.push(("no focus steal", "supported", "wlr-layer-shell-v1".into()));
                } else {
                    lines.push((
                        "no focus steal",
                        "unsupported",
                        "no zwlr_layer_shell_v1; no verified no-focus overlay path".into(),
                    ));
                }
            } else if self.session == "x11" {
                lines.push((
                    "no focus steal",
                    "partial",
                    "X11 WM hints (WM_HINTS.input=False, no WM_TAKE_FOCUS); the first map takes focus once and Kibo restores the previous window; depends on the window manager"
                        .into(),
                ));
            } else {
                lines.push(("no focus steal", "unsupported", "no session".into()));
            }
        }
        #[cfg(target_os = "windows")]
        lines.push((
            "no focus steal",
            "partial",
            "Win32 tool window with WS_EX_NOACTIVATE and HWND_TOPMOST; typing goes to the foreground window and depends on it"
                .into(),
        ));
        #[cfg(target_os = "macos")]
        lines.push((
            "no focus steal",
            "partial",
            "AppKit floating window with NSWindowCollectionBehavior; best-effort only, depends on the frontmost app and Accessibility permission"
                .into(),
        ));
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        lines.push(("no focus steal", "unsupported", "no session".into()));

        #[cfg(target_os = "linux")]
        let clipboard: (&'static str, &'static str, String) = match self.session.as_str() {
            "wayland" => {
                if clipboard::choose(BackendKind::WaylandVkbd, self.wayland.as_ref(), None)
                    .is_some()
                {
                    (
                        "clipboard watch",
                        "supported",
                        format!(
                            "{} (history panel)",
                            ClipboardBackend::WlrDataControl.label()
                        ),
                    )
                } else if self.wayland.as_ref().is_some_and(|w| w.data_control_ext) {
                    (
                        "clipboard watch",
                        "partial",
                        "ext-data-control advertised; only wlr-data-control is implemented".into(),
                    )
                } else {
                    (
                        "clipboard watch",
                        "unsupported",
                        "no data-control manager".into(),
                    )
                }
            }
            "x11" => {
                if clipboard::choose(BackendKind::X11Xtest, None, self.x11.as_ref()).is_some() {
                    (
                        "clipboard watch",
                        "supported",
                        "XFixes (CLIPBOARD text only)".into(),
                    )
                } else {
                    (
                        "clipboard watch",
                        "unsupported",
                        "X server has no XFixes extension".into(),
                    )
                }
            }
            _ => ("clipboard watch", "unsupported", "no session".into()),
        };
        #[cfg(target_os = "windows")]
        let clipboard: (&'static str, &'static str, String) = (
            "clipboard watch",
            "supported",
            "Win32 clipboard polling (history panel)".into(),
        );
        #[cfg(target_os = "macos")]
        let clipboard: (&'static str, &'static str, String) = (
            "clipboard watch",
            "supported",
            "macOS pasteboard polling via pbpaste (history panel)".into(),
        );
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        let clipboard: (&'static str, &'static str, String) =
            ("clipboard watch", "unsupported", "no session".into());
        lines.push(clipboard);

        lines.push((
            "emoji panel",
            "supported",
            "built-in emoji browser (full Unicode emoji data set)".into(),
        ));
        lines.push((
            "translation",
            "partial",
            "online services only: 12 free/keyless providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre, LibreTranslate with a custom URL); in-window panel + CLI; availability checks with a fixed hello probe; network providers need consent for user text; no local engine by design"
                .into(),
        ));
        lines.push((
            "writing aid",
            "partial",
            "local word suggestions from data word lists (English + Arabic) plus an optional personal dictionary, a small profanity filter, optional learned usage counts, optional autocorrect (off by default), curated grammar and tashkeel hints (not a full grammar checker)"
                .into(),
        ));
        let (voice_status, voice_detail) =
            crate::voice::voice_capability(kibo_core::voice::DEFAULT_MODEL);
        lines.push(("voice input", voice_status, voice_detail));
        lines.push((
            "gif search",
            "partial",
            "KLIPY client present; off by default; needs gifs.enabled, gifs.network_consent and an API key".into(),
        ));

        #[cfg(target_os = "linux")]
        {
            if self.sway_ipc {
                lines.push(("input source", "supported", "sway IPC".into()));
            } else if self.hyprland_ipc {
                lines.push((
                    "input source",
                    "partial",
                    "Hyprland IPC present; adapter not implemented yet".into(),
                ));
            } else if self.session == "x11" && self.x11.as_ref().is_some_and(|x| x.xkb) {
                lines.push(("input source", "supported", "X11 XKB groups".into()));
            } else {
                lines.push((
                    "input source",
                    "unsupported",
                    "no verified layout adapter for this session".into(),
                ));
            }
        }
        #[cfg(not(target_os = "linux"))]
        lines.push((
            "input source",
            "unsupported",
            "keyboard layout reading and switching are not implemented in this build".into(),
        ));

        #[cfg(target_os = "linux")]
        {
            let tray = match self.tray.as_str() {
                "supported" => (
                    "tray",
                    "supported",
                    "StatusNotifierWatcher + host".to_string(),
                ),
                "no-host" => (
                    "tray",
                    "unsupported",
                    "StatusNotifierWatcher present but no host".into(),
                ),
                "no-watcher" => ("tray", "unsupported", "no StatusNotifierWatcher".into()),
                _ => ("tray", "unsupported", "no session D-Bus".into()),
            };
            lines.push(tray);
        }
        #[cfg(target_os = "windows")]
        lines.push((
            "tray",
            "supported",
            "Windows notification area icon (Shell_NotifyIconW)".into(),
        ));
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        lines.push((
            "tray",
            "unsupported",
            "system tray integration is not implemented in this build".into(),
        ));
        lines
    }

    /// True when the doctor lines mark a feature as supported.
    pub fn feature_supported(&self, name: &str) -> bool {
        self.report_lines()
            .iter()
            .any(|(feature, status, _)| *feature == name && *status == "supported")
    }

    /// Multi-line `kibo doctor` output.
    pub fn doctor_text(&self) -> String {
        let mut out = String::new();
        let desktop = self.desktop.as_deref().unwrap_or("unknown desktop");
        out.push_str(&format!(
            "Kibo {} · {} · {}\n",
            env!("CARGO_PKG_VERSION"),
            self.session,
            desktop
        ));
        for (name, status, detail) in self.report_lines() {
            let dots = ".".repeat(18usize.saturating_sub(name.len()));
            out.push_str(&format!("{name} {dots} {status:<11} ({detail})\n"));
        }
        out
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::probe::{WaylandCaps, X11Caps};

    fn caps(session: &str) -> Capabilities {
        Capabilities {
            session: session.into(),
            session_type_env: None,
            wayland_display: None,
            display: None,
            desktop: None,
            sway_ipc: false,
            hyprland_ipc: false,
            wayland: None,
            wayland_error: None,
            x11: None,
            x11_error: None,
            tray: "no-watcher".into(),
            remote_desktop_portal: None,
        }
    }

    #[test]
    fn doctor_does_not_claim_unimplemented_features() {
        let mut c = caps("x11");
        c.x11 = Some(X11Caps {
            xtest: true,
            xfixes: true,
            xkb: true,
            screen: "1280x800".into(),
        });
        let lines = c.report_lines();
        let voice = lines
            .iter()
            .find(|(name, _, _)| *name == "voice input")
            .expect("voice input line present");
        assert_ne!(voice.1, "supported");
        assert!(voice.2.contains("whisper"), "{}", voice.2);
        let gif = lines
            .iter()
            .find(|(name, _, _)| *name == "gif search")
            .expect("gif search line present");
        assert_eq!(gif.1, "partial");
        assert!(gif.2.contains("off by default"), "{}", gif.2);
        let writing = lines
            .iter()
            .find(|(name, _, _)| *name == "writing aid")
            .expect("writing aid line present");
        assert_eq!(writing.1, "partial");
        assert!(writing.2.contains("word suggestions"), "{}", writing.2);
        assert!(writing.2.contains("autocorrect"), "{}", writing.2);
        assert!(writing.2.contains("off by default"), "{}", writing.2);
        assert!(writing.2.contains("profanity filter"), "{}", writing.2);
        assert!(writing.2.contains("grammar"), "{}", writing.2);
        assert!(!c.feature_supported("writing aid"));
        let translation = lines
            .iter()
            .find(|(name, _, _)| *name == "translation")
            .expect("translation line present");
        assert_eq!(translation.1, "partial");
        assert!(
            translation.2.contains("online services only"),
            "{}",
            translation.2
        );
        assert!(
            translation.2.contains("no local engine"),
            "{}",
            translation.2
        );
        assert!(!c.feature_supported("translation"));
        assert!(c.feature_supported("key injection"));
        assert!(c.feature_supported("emoji panel"));
        assert!(c.feature_supported("clipboard watch"));
    }

    #[test]
    fn clipboard_watch_follows_backend_support() {
        let mut c = caps("wayland");
        c.wayland = Some(WaylandCaps {
            data_control_wlr: true,
            ..Default::default()
        });
        let line = |c: &Capabilities| {
            c.report_lines()
                .into_iter()
                .find(|(name, _, _)| *name == "clipboard watch")
                .expect("clipboard line present")
        };
        assert_eq!(line(&c).1, "supported");
        c.wayland = Some(WaylandCaps {
            data_control_ext: true,
            ..Default::default()
        });
        assert_eq!(line(&c).1, "partial");
        c.wayland = Some(WaylandCaps::default());
        assert_eq!(line(&c).1, "unsupported");

        let mut c = caps("x11");
        c.x11 = Some(X11Caps {
            xtest: true,
            xfixes: false,
            xkb: true,
            screen: "1280x800".into(),
        });
        assert_eq!(line(&c).1, "unsupported");
        c.x11 = Some(X11Caps {
            xtest: true,
            xfixes: true,
            xkb: true,
            screen: "1280x800".into(),
        });
        assert_eq!(line(&c).1, "supported");
    }
}

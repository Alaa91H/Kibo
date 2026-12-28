//! Capability probe (`kibo doctor`) for Windows and macOS.

use serde::Serialize;

use crate::inject::BackendKind;

#[derive(Debug, Clone, Default, Serialize)]
pub struct WaylandCaps {
    pub virtual_keyboard: bool,
    pub layer_shell: bool,
    pub data_control_wlr: bool,
    pub data_control_ext: bool,
    pub input_method_v2: bool,
    pub fractional_scale: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct X11Caps {
    pub xtest: bool,
    pub xfixes: bool,
    pub xkb: bool,
    pub screen: String,
}

/// Result of probing the running session. No sensitive data is collected.
#[derive(Debug, Clone, Serialize)]
pub struct Capabilities {
    pub session: String,
    pub session_type_env: Option<String>,
    pub wayland_display: Option<String>,
    pub display: Option<String>,
    pub desktop: Option<String>,
    pub sway_ipc: bool,
    pub hyprland_ipc: bool,
    pub wayland: Option<WaylandCaps>,
    pub wayland_error: Option<String>,
    pub x11: Option<X11Caps>,
    pub x11_error: Option<String>,
    pub tray: String,
    pub remote_desktop_portal: Option<u32>,
}

/// Backend choice with the reason shown to the user.
#[derive(Debug, Clone)]
pub struct BackendChoice {
    pub status: &'static str,
    pub kind: Option<BackendKind>,
    pub detail: String,
}

impl Capabilities {
    /// Probe the running platform.
    pub fn detect() -> Self {
        #[cfg(target_os = "windows")]
        let (session, desktop) = ("windows".to_string(), Some("Windows".to_string()));
        #[cfg(target_os = "macos")]
        let (session, desktop) = ("macos".to_string(), Some("macOS".to_string()));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let (session, desktop) = ("unknown".to_string(), None);
        #[cfg(target_os = "windows")]
        let tray = "windows".into();
        #[cfg(not(target_os = "windows"))]
        let tray = "platform".into();
        Self {
            session,
            session_type_env: None,
            wayland_display: None,
            display: None,
            desktop,
            sway_ipc: false,
            hyprland_ipc: false,
            wayland: None,
            wayland_error: None,
            x11: None,
            x11_error: None,
            tray,
            remote_desktop_portal: None,
        }
    }

    /// Pick the key injection backend for this platform.
    pub fn backend(&self) -> BackendChoice {
        #[cfg(target_os = "windows")]
        {
            BackendChoice {
                status: "supported",
                kind: Some(BackendKind::WindowsSendInput),
                detail: "Win32 SendInput (Unicode text)".into(),
            }
        }
        #[cfg(target_os = "macos")]
        {
            if crate::inject_macos::post_event_access() {
                BackendChoice {
                    status: "supported",
                    kind: Some(BackendKind::MacosQuartz),
                    detail: "CoreGraphics CGEvent (Accessibility permission granted)".into(),
                }
            } else {
                BackendChoice {
                    status: "partial",
                    kind: None,
                    detail: "CoreGraphics CGEvent; grant Accessibility permission in System Settings → Privacy & Security → Accessibility".into(),
                }
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            BackendChoice {
                status: "unsupported",
                kind: None,
                detail: "key injection is not implemented on this platform".into(),
            }
        }
    }
}

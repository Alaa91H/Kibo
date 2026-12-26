//! Capability probe (`kibo doctor`) and runtime backend selection.

use serde::Serialize;
use wayland_client::Connection;
use wayland_client::Dispatch;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::ConnectionExt as _;
use zbus::OwnedVariant as OwnedValue;

use crate::inject::BackendKind;

const WATCHER_BUS_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_INTERFACE: &str = "org.kde.StatusNotifierWatcher";
const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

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

/// Backend choice with the reason shown to the user (WM-03).
#[derive(Debug, Clone)]
pub struct BackendChoice {
    pub status: &'static str,
    pub kind: Option<BackendKind>,
    pub detail: String,
}

struct ProbeState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ProbeState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

fn probe_wayland() -> (Option<WaylandCaps>, Option<String>) {
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(err) => return (None, Some(format!("{err}"))),
    };
    let (globals, _queue) = match registry_queue_init::<ProbeState>(&conn) {
        Ok(result) => result,
        Err(err) => return (None, Some(format!("{err}"))),
    };
    let list = globals.contents().clone_list();
    let has = |name: &str| list.iter().any(|global| global.interface == name);
    (
        Some(WaylandCaps {
            virtual_keyboard: has("zwp_virtual_keyboard_manager_v1"),
            layer_shell: has("zwlr_layer_shell_v1"),
            data_control_wlr: has("zwlr_data_control_manager_v1"),
            data_control_ext: has("ext_data_control_manager_v1"),
            input_method_v2: has("zwp_input_method_manager_v2"),
            fractional_scale: has("wp_fractional_scale_manager_v1"),
        }),
        None,
    )
}

fn probe_x11() -> (Option<X11Caps>, Option<String>) {
    let (conn, _screen) = match x11rb::connect(None) {
        Ok(result) => result,
        Err(err) => return (None, Some(format!("{err}"))),
    };
    let present = |name: &[u8]| -> bool {
        conn.query_extension(name)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.present)
            .unwrap_or(false)
    };
    let screen = &conn.setup().roots[0];
    (
        Some(X11Caps {
            xtest: present(b"XTEST"),
            xfixes: present(b"XFIXES"),
            xkb: present(b"XKEYBOARD"),
            screen: format!("{}x{}", screen.width_in_pixels, screen.height_in_pixels),
        }),
        None,
    )
}

fn probe_bus() -> (String, Option<u32>) {
    let conn = match futures_executor::block_on(zbus::Connection::session()) {
        Ok(conn) => conn,
        Err(_) => return ("no-bus".into(), None),
    };
    let has_owner = |name: &str| -> bool {
        futures_executor::block_on(conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &(name,),
        ))
        .ok()
        .and_then(|reply| reply.body().deserialize::<bool>().ok())
        .unwrap_or(false)
    };
    let tray = if !has_owner(WATCHER_BUS_NAME) {
        "no-watcher".to_string()
    } else {
        let host = futures_executor::block_on(conn.call_method(
            Some(WATCHER_BUS_NAME),
            WATCHER_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(WATCHER_INTERFACE, "IsStatusNotifierHostRegistered"),
        ))
        .ok()
        .and_then(|reply| reply.body().deserialize::<OwnedValue>().ok())
        .and_then(|value| bool::try_from(value).ok())
        .unwrap_or(false);
        if host {
            "supported".to_string()
        } else {
            "no-host".to_string()
        }
    };
    let portal = if has_owner(PORTAL_BUS_NAME) {
        futures_executor::block_on(conn.call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.portal.RemoteDesktop", "version"),
        ))
        .ok()
        .and_then(|reply| reply.body().deserialize::<OwnedValue>().ok())
        .and_then(|value| u32::try_from(value).ok())
    } else {
        None
    };
    (tray, portal)
}

impl Capabilities {
    /// Probe the current session (Wayland globals, X11 extensions, D-Bus).
    pub fn detect() -> Self {
        let session_type_env = env_nonempty("XDG_SESSION_TYPE");
        let wayland_display = env_nonempty("WAYLAND_DISPLAY");
        let display = env_nonempty("DISPLAY");
        let session = if wayland_display.is_some() || session_type_env.as_deref() == Some("wayland")
        {
            "wayland"
        } else if display.is_some() || session_type_env.as_deref() == Some("x11") {
            "x11"
        } else {
            "unknown"
        };
        let (wayland, wayland_error) = if wayland_display.is_some() {
            probe_wayland()
        } else {
            (None, None)
        };
        let (x11, x11_error) = if display.is_some() {
            probe_x11()
        } else {
            (None, None)
        };
        let (tray, remote_desktop_portal) = probe_bus();
        Self {
            session: session.into(),
            session_type_env,
            wayland_display,
            display,
            desktop: env_nonempty("XDG_CURRENT_DESKTOP"),
            sway_ipc: env_nonempty("SWAYSOCK").is_some(),
            hyprland_ipc: env_nonempty("HYPRLAND_INSTANCE_SIGNATURE").is_some(),
            wayland,
            wayland_error,
            x11,
            x11_error,
            tray,
            remote_desktop_portal,
        }
    }

    /// Pick the key injection backend from capabilities, not the desktop name.
    pub fn backend(&self) -> BackendChoice {
        let has = |f: fn(&Self) -> bool| f(self);
        if self.session == "wayland" {
            if has(|c| c.wayland.as_ref().is_some_and(|w| w.virtual_keyboard)) {
                BackendChoice {
                    status: "supported",
                    kind: Some(BackendKind::WaylandVkbd),
                    detail: "virtual-keyboard-v1".into(),
                }
            } else if self.remote_desktop_portal.is_some() {
                BackendChoice {
                    status: "partial",
                    kind: None,
                    detail:
                        "RemoteDesktop portal present; libei/Notify path is not implemented yet"
                            .into(),
                }
            } else {
                BackendChoice {
                    status: "unsupported",
                    kind: None,
                    detail: "no zwp_virtual_keyboard_manager_v1 and no RemoteDesktop portal".into(),
                }
            }
        } else if self.session == "x11" {
            if has(|c| c.x11.as_ref().is_some_and(|x| x.xtest)) {
                BackendChoice {
                    status: "supported",
                    kind: Some(BackendKind::X11Xtest),
                    detail: "XTest".into(),
                }
            } else {
                BackendChoice {
                    status: "unsupported",
                    kind: None,
                    detail: "XTest extension is not available".into(),
                }
            }
        } else {
            BackendChoice {
                status: "unsupported",
                kind: None,
                detail: "no Wayland or X11 session detected".into(),
            }
        }
    }

    /// Doctor-style capability lines: `(name, status, detail)`.
    ///
    /// The status describes what THIS build of Kibo supports, not only what
    /// the platform offers: capabilities the product does not implement yet
    /// are reported as `unsupported` with `not implemented in this build`.
    pub fn report_lines(&self) -> Vec<(&'static str, &'static str, String)> {
        let backend = self.backend();
        let mut lines = vec![("key injection", backend.status, backend.detail.clone())];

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

        // Clipboard watching exists in the Phase 0 platform layer only; the
        // product does not wire it yet, so doctor says so instead of claiming it.
        let clipboard_offer = match self.session.as_str() {
            "wayland" => self.wayland.as_ref().and_then(|w| {
                if w.data_control_ext {
                    Some("ext-data-control-v1")
                } else if w.data_control_wlr {
                    Some("wlr-data-control-v1")
                } else {
                    None
                }
            }),
            "x11" if self.x11.as_ref().is_some_and(|x| x.xfixes) => Some("XFixes"),
            _ => None,
        };
        let clipboard_detail = match clipboard_offer {
            Some(name) => format!("not implemented in this build; the platform offers {name}"),
            None => "not implemented in this build".into(),
        };
        lines.push(("clipboard watch", "unsupported", clipboard_detail));

        for (name, detail) in [
            ("translation", "not implemented in this build"),
            ("emoji panel", "not implemented in this build"),
            ("writing aid", "not implemented in this build"),
            ("voice input", "not implemented in this build"),
        ] {
            lines.push((name, "unsupported", detail.into()));
        }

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn wayland_with_virtual_keyboard_selects_vkbd() {
        let mut c = caps("wayland");
        c.wayland = Some(WaylandCaps {
            virtual_keyboard: true,
            layer_shell: true,
            ..Default::default()
        });
        let choice = c.backend();
        assert_eq!(choice.status, "supported");
        assert_eq!(choice.kind, Some(BackendKind::WaylandVkbd));
    }

    #[test]
    fn wayland_without_vkbd_is_partial_or_unsupported_with_reason() {
        let mut c = caps("wayland");
        c.wayland = Some(WaylandCaps::default());
        assert_eq!(c.backend().status, "unsupported");
        assert!(
            c.backend()
                .detail
                .contains("no zwp_virtual_keyboard_manager_v1")
        );
        c.remote_desktop_portal = Some(2);
        assert_eq!(c.backend().status, "partial");
        assert_eq!(c.backend().kind, None);
    }

    #[test]
    fn x11_needs_xtest() {
        let mut c = caps("x11");
        c.x11 = Some(X11Caps {
            xtest: false,
            xfixes: true,
            xkb: true,
            screen: "1280x800".into(),
        });
        assert_eq!(c.backend().status, "unsupported");
        c.x11 = Some(X11Caps {
            xtest: true,
            xfixes: true,
            xkb: true,
            screen: "1280x800".into(),
        });
        assert_eq!(c.backend().kind, Some(BackendKind::X11Xtest));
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
        for feature in [
            "clipboard watch",
            "translation",
            "emoji panel",
            "voice input",
        ] {
            let line = lines
                .iter()
                .find(|(name, _, _)| *name == feature)
                .expect("feature line present");
            assert_eq!(
                line.1, "unsupported",
                "{feature} must not be reported as supported"
            );
            assert!(line.2.contains("not implemented"), "{feature}: {}", line.2);
        }
        assert!(c.feature_supported("key injection"));
        assert!(!c.feature_supported("clipboard watch"));
    }
}

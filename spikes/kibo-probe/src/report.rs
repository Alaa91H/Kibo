//! Capability rules and doctor-style text output for the probe.

use crate::{Capability, Report};

fn capability(id: &'static str, status: &'static str, detail: impl Into<String>) -> Capability {
    Capability {
        id,
        status,
        detail: detail.into(),
    }
}

pub(crate) fn build_capabilities(report: &Report) -> Vec<Capability> {
    let mut caps = Vec::new();
    let is_wayland = report.session == "wayland";
    let is_x11 = report.session == "x11";
    let wl = report.wayland.as_ref();
    let x11 = report.x11.as_ref();

    // Key injection.
    if is_wayland {
        if wl.map(|c| c.virtual_keyboard).unwrap_or(false) {
            caps.push(capability(
                "key injection",
                "supported",
                "virtual-keyboard-v1",
            ));
        } else if report.bus.remote_desktop_version.is_some() {
            caps.push(capability(
                "key injection",
                "partial",
                "RemoteDesktop portal present; libei/Notify path is not implemented in Phase 0",
            ));
        } else {
            caps.push(capability(
                "key injection",
                "unsupported",
                "no zwp_virtual_keyboard_manager_v1 and no RemoteDesktop portal",
            ));
        }
    } else if is_x11 && x11.map(|c| c.xtest).unwrap_or(false) {
        caps.push(capability("key injection", "supported", "XTest"));
    } else {
        caps.push(capability(
            "key injection",
            "unsupported",
            "no supported injection path",
        ));
    }

    // Overlay above windows without focus steal.
    if is_wayland {
        if wl.map(|c| c.layer_shell).unwrap_or(false) {
            caps.push(capability(
                "no focus steal",
                "supported",
                "wlr-layer-shell-v1",
            ));
        } else {
            caps.push(capability(
                "no focus steal",
                "unsupported",
                "no zwlr_layer_shell_v1; no verified no-focus overlay path for this compositor yet",
            ));
        }
    } else if is_x11 {
        caps.push(capability(
            "no focus steal",
            "partial",
            "X11 WM hints (WM_HINTS.input=False, no WM_TAKE_FOCUS, _NET_WM_STATE_ABOVE); depends on the window manager",
        ));
    } else {
        caps.push(capability(
            "no focus steal",
            "unsupported",
            "no Wayland or X11 session",
        ));
    }

    // Clipboard monitoring.
    if is_wayland {
        let dc = wl
            .map(|c| {
                if c.data_control_ext {
                    Some("ext-data-control-v1")
                } else if c.data_control_wlr {
                    Some("wlr-data-control-v1")
                } else {
                    None
                }
            })
            .unwrap_or(None);
        match dc {
            Some(name) => caps.push(capability("clipboard watch", "supported", name)),
            None if report.bus.clipboard_portal_version.is_some() => caps.push(capability(
                "clipboard watch",
                "partial",
                "portal Clipboard interface present; not implemented in Phase 0",
            )),
            None => caps.push(capability(
                "clipboard watch",
                "unsupported",
                "no data-control manager and no Clipboard portal",
            )),
        }
    } else if is_x11 && x11.map(|c| c.xfixes).unwrap_or(false) {
        caps.push(capability("clipboard watch", "supported", "XFixes"));
    } else {
        caps.push(capability(
            "clipboard watch",
            "unsupported",
            "no data-control or XFixes",
        ));
    }

    // Input source.
    if report.sway_ipc {
        caps.push(capability("input source", "supported", "sway IPC"));
    } else if report.hyprland_ipc {
        caps.push(capability(
            "input source",
            "partial",
            "Hyprland IPC socket present; adapter not verified in Phase 0",
        ));
    } else if is_x11 && x11.map(|c| c.xkb).unwrap_or(false) {
        caps.push(capability("input source", "supported", "X11 XKB groups"));
    } else {
        caps.push(capability(
            "input source",
            "unsupported",
            "no verified layout adapter for this session",
        ));
    }

    // Tray.
    let tray = match report.bus.tray.as_str() {
        "supported" => capability(
            "tray",
            "supported",
            "StatusNotifierWatcher + host registered",
        ),
        "no-host" => capability(
            "tray",
            "unsupported",
            "StatusNotifierWatcher present but no host",
        ),
        "no-watcher" => capability("tray", "unsupported", "no StatusNotifierWatcher"),
        _ => capability("tray", "unsupported", "no session D-Bus"),
    };
    caps.push(tray);

    // Screen capture / audio are out of Phase 0 scope; report only what was probed.
    caps
}

pub(crate) fn print_text(report: &Report) {
    let desktop = report.desktop.as_deref().unwrap_or("unknown desktop");
    println!("Kibo Phase 0 probe · {} · {}", report.session, desktop);
    println!(
        "env: XDG_SESSION_TYPE={} WAYLAND_DISPLAY={} DISPLAY={} SWAYSOCK={} HYPRLAND={}",
        report.session_type_env.as_deref().unwrap_or("(unset)"),
        report.wayland_display.as_deref().unwrap_or("(unset)"),
        report.display.as_deref().unwrap_or("(unset)"),
        report.sway_ipc,
        report.hyprland_ipc,
    );
    if let Some(err) = &report.wayland_error {
        println!("wayland: error ({err})");
    }
    if let Some(c) = &report.wayland {
        println!(
            "wayland globals: vkbd={} vptr={} layer-shell={} data-control(wlr/ext)={}/{} im-v2={} im-v1={} fractional-scale={}",
            c.virtual_keyboard,
            c.virtual_pointer,
            c.layer_shell,
            c.data_control_wlr,
            c.data_control_ext,
            c.input_method_v2,
            c.input_method_v1,
            c.fractional_scale
        );
    }
    if let Some(err) = &report.x11_error {
        println!("x11: error ({err})");
    }
    if let Some(c) = &report.x11 {
        println!(
            "x11: XTEST={} XFIXES={} XKEYBOARD={} screen={}",
            c.xtest, c.xfixes, c.xkb, c.screen
        );
    }
    println!(
        "bus: connected={} tray={} remote-desktop-portal={} clipboard-portal={}",
        report.bus.connected,
        report.bus.tray,
        report
            .bus
            .remote_desktop_version
            .map(|v| format!("v{v}"))
            .unwrap_or_else(|| "absent".into()),
        report
            .bus
            .clipboard_portal_version
            .map(|v| format!("v{v}"))
            .unwrap_or_else(|| "absent".into()),
    );
    println!();
    for cap in &report.capabilities {
        let dots = ".".repeat(18usize.saturating_sub(cap.id.len()));
        println!("{} {} {:<11} ({})", cap.id, dots, cap.status, cap.detail);
    }
}

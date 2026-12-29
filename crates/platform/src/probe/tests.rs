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

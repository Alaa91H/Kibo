//! X11 window hints for the keyboard window: stay above and never take keyboard
//! focus (same approach that passed the Phase 0 X11 spike).

use anyhow::{Context, Result, anyhow};
use gtk4::ApplicationWindow;
use gtk4::prelude::*;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

/// Apply X11 hints so the window stays above and never accepts keyboard focus.
pub(crate) fn apply_x11_hints(xid: u32) -> Result<()> {
    let (conn, screen) = x11rb::connect(None).context("x11rb connect")?;
    let root = conn.setup().roots[screen].root;
    let intern = |name: &str| -> Result<u32> {
        Ok(conn
            .intern_atom(false, name.as_bytes())?
            .reply()
            .with_context(|| format!("cannot intern atom {name}"))?
            .atom)
    };

    // WM_HINTS: InputHint (1<<0) | StateHint (1<<1), input = 0, initial_state = NormalState (1)
    let hints: [u32; 9] = [0b11, 0, 1, 0, 0, 0, 0, 0, 0];
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        AtomEnum::WM_HINTS,
        AtomEnum::WM_HINTS,
        &hints,
    )?
    .check()
    .context("set WM_HINTS")?;

    let net_wm_state = intern("_NET_WM_STATE")?;
    let above = intern("_NET_WM_STATE_ABOVE")?;
    let skip_taskbar = intern("_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = intern("_NET_WM_STATE_SKIP_PAGER")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        net_wm_state,
        AtomEnum::ATOM,
        &[above, skip_taskbar, skip_pager],
    )?
    .check()
    .context("set _NET_WM_STATE")?;

    let net_wm_window_type = intern("_NET_WM_WINDOW_TYPE")?;
    let utility = intern("_NET_WM_WINDOW_TYPE_UTILITY")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        net_wm_window_type,
        AtomEnum::ATOM,
        &[utility],
    )?
    .check()
    .context("set _NET_WM_WINDOW_TYPE")?;

    // _MOTIF_WM_HINTS: flags = decorations(2), decorations = 0 (no title bar/border).
    let motif_hints = intern("_MOTIF_WM_HINTS")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        motif_hints,
        motif_hints,
        &[2, 0, 0, 0, 0],
    )?
    .check()
    .context("set _MOTIF_WM_HINTS")?;

    // GTK advertises WM_TAKE_FOCUS, which makes the window "globally active":
    // a click then sends WM_TAKE_FOCUS and GTK focuses the window itself.
    // Remove it so the window is a plain "No Input" window (input=False, no
    // WM_TAKE_FOCUS) and window managers never focus it on click.
    let wm_protocols = intern("WM_PROTOCOLS")?;
    let wm_take_focus = intern("WM_TAKE_FOCUS")?;
    let reply = conn
        .get_property(false, xid, wm_protocols, AtomEnum::ATOM, 0, 64)?
        .reply()
        .context("read WM_PROTOCOLS")?;
    if let Some(values) = reply.value32() {
        let kept: Vec<u32> = values.filter(|atom| *atom != wm_take_focus).collect();
        conn.change_property32(PropMode::REPLACE, xid, wm_protocols, AtomEnum::ATOM, &kept)?
            .check()
            .context("rewrite WM_PROTOCOLS without WM_TAKE_FOCUS")?;
    }

    // EWMH: after the window is managed, state changes go through a
    // ClientMessage to the root window (_NET_WM_STATE_ADD = 1, source = pager).
    let add_event = ClientMessageEvent::new(
        32,
        xid,
        net_wm_state,
        [1, above, skip_taskbar, skip_pager, 1],
    );
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        add_event,
    )?
    .check()
    .context("send _NET_WM_STATE client message")?;

    conn.flush().context("flush X11 property changes")?;
    Ok(())
}

/// Move an override-style keyboard window to an absolute screen position.
pub(crate) fn place_x11(xid: u32, x: i32, y: i32) -> Result<()> {
    let (conn, _screen) = x11rb::connect(None).context("x11rb connect")?;
    conn.configure_window(xid, &ConfigureWindowAux::new().x(x).y(y))?
        .check()
        .context("configure_window")?;
    conn.flush().context("flush configure_window")?;
    Ok(())
}

pub(crate) fn x11_window_id(window: &ApplicationWindow) -> Result<u32> {
    let surface = window
        .surface()
        .ok_or_else(|| anyhow!("window has no GDK surface yet"))?;
    let x11 = surface
        .downcast::<gdk4_x11::X11Surface>()
        .map_err(|_| anyhow!("GDK surface is not an X11 surface"))?;
    u32::try_from(x11.xid()).map_err(|_| anyhow!("X11 window id does not fit in 32 bits"))
}

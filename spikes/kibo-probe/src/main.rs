//! Kibo Phase 0 capability probe (`kibo doctor` prototype).
//!
//! Decides what Kibo can do from capabilities, not from the desktop name
//! (PROMPT.md section 3.2):
//! * session kind from `XDG_SESSION_TYPE` / `WAYLAND_DISPLAY` / `DISPLAY`
//! * Wayland globals offered by the compositor
//! * X11 extensions (XTEST, XFIXES, XKEYBOARD)
//! * session D-Bus: StatusNotifierWatcher host, RemoteDesktop and Clipboard portals
//!
//! It never connects to remote services, reads clipboard contents or performs
//! input injection; it only inspects capabilities.

mod report;

use report::{build_capabilities, print_text};

use anyhow::{Context as _, Result};
use clap::Parser;
use serde::Serialize;
use wayland_client::Connection;
use wayland_client::Dispatch;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::ConnectionExt as _;
use zbus::OwnedVariant as OwnedValue;

const WATCHER_BUS_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_INTERFACE: &str = "org.kde.StatusNotifierWatcher";
const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

#[derive(Parser, Debug)]
#[command(name = "kibo-probe", about = "Kibo Phase 0 capability probe")]
struct Args {
    /// Print the report as JSON instead of the doctor-style text.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Serialize, Default)]
struct WaylandCaps {
    virtual_keyboard: bool,
    virtual_pointer: bool,
    layer_shell: bool,
    data_control_wlr: bool,
    data_control_ext: bool,
    input_method_v2: bool,
    input_method_v1: bool,
    fractional_scale: bool,
}

#[derive(Debug, Serialize)]
struct X11Caps {
    xtest: bool,
    xfixes: bool,
    xkb: bool,
    screen: String,
}

#[derive(Debug, Serialize)]
struct BusCaps {
    connected: bool,
    error: Option<String>,
    tray: String,
    remote_desktop_version: Option<u32>,
    clipboard_portal_version: Option<u32>,
}

#[derive(Debug, Serialize)]
struct Capability {
    id: &'static str,
    status: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct Report {
    session: String,
    session_type_env: Option<String>,
    wayland_display: Option<String>,
    display: Option<String>,
    desktop: Option<String>,
    sway_ipc: bool,
    hyprland_ipc: bool,
    wayland_globals: Vec<String>,
    wayland: Option<WaylandCaps>,
    wayland_error: Option<String>,
    x11: Option<X11Caps>,
    x11_error: Option<String>,
    bus: BusCaps,
    capabilities: Vec<Capability>,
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
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn probe_wayland() -> (Option<WaylandCaps>, Option<String>, Vec<String>) {
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(err) => return (None, Some(format!("{err}")), Vec::new()),
    };
    let (globals, _queue) = match registry_queue_init::<ProbeState>(&conn) {
        Ok(g) => g,
        Err(err) => return (None, Some(format!("{err}")), Vec::new()),
    };
    let list = globals.contents().clone_list();
    let mut names: Vec<String> = list.iter().map(|g| g.interface.clone()).collect();
    names.sort();
    names.dedup();
    let has = |name: &str| list.iter().any(|g| g.interface == name);
    let caps = WaylandCaps {
        virtual_keyboard: has("zwp_virtual_keyboard_manager_v1"),
        virtual_pointer: has("zwlr_virtual_pointer_manager_v1"),
        layer_shell: has("zwlr_layer_shell_v1"),
        data_control_wlr: has("zwlr_data_control_manager_v1"),
        data_control_ext: has("ext_data_control_manager_v1"),
        input_method_v2: has("zwp_input_method_manager_v2"),
        input_method_v1: has("zwp_input_method_manager_v1"),
        fractional_scale: has("wp_fractional_scale_manager_v1"),
    };
    (Some(caps), None, names)
}

fn probe_x11() -> (Option<X11Caps>, Option<String>) {
    let conn = match x11rb::connect(None) {
        Ok((c, _screen)) => c,
        Err(err) => return (None, Some(format!("{err}"))),
    };
    let present = |name: &[u8]| -> bool {
        conn.query_extension(name)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|r| r.present)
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

fn bus_get_version(conn: &zbus::Connection, interface: &str, property: &str) -> Option<u32> {
    let reply = futures_executor::block_on(conn.call_method(
        Some(PORTAL_BUS_NAME),
        PORTAL_PATH,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(interface, property),
    ))
    .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    u32::try_from(value).ok()
}

fn probe_bus() -> BusCaps {
    let mut caps = BusCaps {
        connected: false,
        error: None,
        tray: "unknown".into(),
        remote_desktop_version: None,
        clipboard_portal_version: None,
    };
    let conn = match futures_executor::block_on(zbus::Connection::session()) {
        Ok(c) => c,
        Err(err) => {
            caps.error = Some(format!("{err}"));
            caps.tray = "no-bus".into();
            return caps;
        }
    };
    caps.connected = true;

    let has_owner = |name: &str| -> bool {
        let reply = futures_executor::block_on(conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &(name,),
        ));
        reply
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    };

    caps.tray = if !has_owner(WATCHER_BUS_NAME) {
        "no-watcher".into()
    } else {
        let host = futures_executor::block_on(conn.call_method(
            Some(WATCHER_BUS_NAME),
            WATCHER_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(WATCHER_INTERFACE, "IsStatusNotifierHostRegistered"),
        ))
        .ok()
        .and_then(|r| r.body().deserialize::<OwnedValue>().ok())
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false);
        if host {
            "supported".into()
        } else {
            "no-host".into()
        }
    };

    if has_owner(PORTAL_BUS_NAME) {
        caps.remote_desktop_version =
            bus_get_version(&conn, "org.freedesktop.portal.RemoteDesktop", "version");
        caps.clipboard_portal_version =
            bus_get_version(&conn, "org.freedesktop.portal.Clipboard", "version");
    }
    caps
}

fn probe() -> Report {
    let session_type_env = env_nonempty("XDG_SESSION_TYPE");
    let wayland_display = env_nonempty("WAYLAND_DISPLAY");
    let display = env_nonempty("DISPLAY");
    let session = if wayland_display.is_some() || session_type_env.as_deref() == Some("wayland") {
        "wayland"
    } else if display.is_some() || session_type_env.as_deref() == Some("x11") {
        "x11"
    } else {
        "unknown"
    };
    let sway_ipc = env_nonempty("SWAYSOCK").is_some();
    let hyprland_ipc = env_nonempty("HYPRLAND_INSTANCE_SIGNATURE").is_some();

    let (wayland, wayland_error, wayland_globals) = if wayland_display.is_some() {
        probe_wayland()
    } else {
        (None, None, Vec::new())
    };
    let (x11, x11_error) = if display.is_some() {
        probe_x11()
    } else {
        (None, None)
    };
    let bus = probe_bus();

    let mut report = Report {
        session: session.into(),
        session_type_env,
        wayland_display,
        display,
        desktop: env_nonempty("XDG_CURRENT_DESKTOP"),
        sway_ipc,
        hyprland_ipc,
        wayland_globals,
        wayland,
        wayland_error,
        x11,
        x11_error,
        bus,
        capabilities: Vec::new(),
    };
    report.capabilities = build_capabilities(&report);
    report
}

fn main() -> Result<()> {
    let args = Args::parse();
    let report = probe();
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).context("encode report")?
        );
    } else {
        print_text(&report);
    }
    Ok(())
}

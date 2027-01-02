//! X11 XKB adapter (test S5): read the core keyboard group and its names,
//! switch to the next group with `XkbLatchLockState`, and observe external
//! changes through XKB `StateNotify` events (no polling).

use crate::error::Unavailable;
use crate::text::quote;
use anyhow::{Context, Result};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xkb::{
    self, ConnectionExt as _, DeviceSpec, EventType, MapPart, NameDetail, SelectEventsAux,
    SelectEventsAuxStateNotify, StatePart,
};
use x11rb::protocol::xproto::{ConnectionExt as _, ModMask};
use x11rb::rust_connection::{DefaultStream, RustConnection};

fn core_keyboard() -> DeviceSpec {
    xkb::ID::USE_CORE_KBD.into()
}

/// Connect to the X server named by DISPLAY.
///
/// The normal path is `x11rb::connect` (filesystem socket or TCP). Some minimal
/// environments (for example Xvfb on a system whose `/tmp/.X11-unix` directory
/// is not mode 1777) expose the display only through the Linux abstract socket
/// namespace; libxcb-based clients such as xdpyinfo still connect there, so we
/// fall back to the same abstract address to keep the spike testable.
fn connect() -> Result<RustConnection> {
    let first_error = match x11rb::connect(None) {
        Ok((conn, _screen)) => return Ok(conn),
        Err(err) => err,
    };
    match connect_abstract() {
        Ok(conn) => Ok(conn),
        Err(fallback_error) => Err(anyhow::anyhow!(
            "cannot connect to the X11 display (check DISPLAY): {first_error}; abstract socket fallback: {fallback_error:#}"
        )),
    }
}

fn connect_abstract() -> Result<RustConnection> {
    use std::os::linux::net::SocketAddrExt as _;

    let raw = std::env::var("DISPLAY").context("DISPLAY is not set")?;
    let raw = raw.strip_prefix("unix:").unwrap_or(&raw);
    let number = raw
        .strip_prefix(':')
        .and_then(|rest| rest.split('.').next())
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .context("DISPLAY is not a local display")?;
    let name = format!("/tmp/.X11-unix/X{number}");
    let address = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())
        .context("invalid abstract socket name")?;
    let stream = std::os::unix::net::UnixStream::connect_addr(&address)
        .with_context(|| format!("cannot connect to abstract socket @{name}"))?;
    let (stream, _peer) =
        DefaultStream::from_unix_stream(stream).context("cannot wrap X11 stream")?;
    RustConnection::connect_to_stream(stream, 0).context("X11 handshake failed")
}

fn connect_xkb() -> Result<RustConnection> {
    let conn = connect()?;
    let reply = conn
        .xkb_use_extension(1, 0)
        .context("XKB UseExtension request failed")?
        .reply()
        .context("XKB UseExtension reply failed")?;
    if !reply.supported {
        return Err(Unavailable(format!(
            "this X server does not support the XKB extension (server {}.{})",
            reply.server_major, reply.server_minor
        ))
        .into());
    }
    Ok(conn)
}

struct LayoutState {
    group: u8,
    num_groups: u8,
    names: Vec<String>,
}

impl LayoutState {
    fn name_of(&self, group: u8) -> String {
        self.names
            .get(usize::from(group))
            .cloned()
            .unwrap_or_else(|| format!("group{}", group + 1))
    }

    fn active_name(&self) -> String {
        self.name_of(self.group)
    }
}

fn read_state(conn: &RustConnection) -> Result<LayoutState> {
    let spec = core_keyboard();
    let state = conn
        .xkb_get_state(spec)
        .context("XkbGetState request failed")?
        .reply()
        .context("XkbGetState reply failed")?;
    let controls = conn
        .xkb_get_controls(spec)
        .context("XkbGetControls request failed")?
        .reply()
        .context("XkbGetControls reply failed")?;
    let names_reply = conn
        .xkb_get_names(spec, NameDetail::GROUP_NAMES)
        .context("XkbGetNames request failed")?
        .reply()
        .context("XkbGetNames reply failed")?;
    let num_groups = controls.num_groups.max(1);
    let mut names = Vec::with_capacity(usize::from(num_groups));
    if let Some(atoms) = names_reply.value_list.groups {
        for atom in atoms.into_iter().take(usize::from(num_groups)) {
            let name = conn
                .get_atom_name(atom)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| String::from_utf8_lossy(&reply.name).into_owned())
                .unwrap_or_default();
            names.push(name);
        }
    }
    while names.len() < usize::from(num_groups) {
        names.push(format!("group{}", names.len() + 1));
    }
    let group: u8 = state.group.into();
    Ok(LayoutState {
        group: group.min(num_groups - 1),
        num_groups,
        names,
    })
}

/// `--check`: print the active group and the configured XKB group names.
pub fn check() -> Result<()> {
    let conn = connect_xkb()?;
    let state = read_state(&conn)?;
    println!(
        "adapter=x11 status=supported group={} num_groups={} layout=\"{}\" groups=\"{}\"",
        state.group,
        state.num_groups,
        quote(&state.active_name()),
        quote(&state.names.join("|")),
    );
    if state.num_groups <= 1 {
        println!(
            "note=\"only one XKB group is configured; start the X server with setxkbmap -layout us,ara to test switching\""
        );
    }
    Ok(())
}

/// `--next`: lock the core keyboard to the next XKB group and verify it.
pub fn next() -> Result<()> {
    let conn = connect_xkb()?;
    let before = read_state(&conn)?;
    if before.num_groups <= 1 {
        return Err(Unavailable(format!(
            "only one XKB group is configured ({}); nothing to switch to",
            before.active_name()
        ))
        .into());
    }
    let target = (before.group + 1) % before.num_groups;
    let no_mods = ModMask::from(0u8);
    conn.xkb_latch_lock_state(
        core_keyboard(),
        no_mods,
        no_mods,
        true,
        xkb::Group::from(target),
        no_mods,
        false,
        0,
    )
    .context("XkbLatchLockState request failed")?
    .check()
    .context("XkbLatchLockState failed")?;
    conn.flush().context("X11 flush failed")?;

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut after = read_state(&conn)?;
    while after.group != target && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
        after = read_state(&conn)?;
    }
    println!(
        "status=switched before={} after={} target={} num_groups={} changed={} layout=\"{}\"",
        before.group,
        after.group,
        target,
        before.num_groups,
        after.group == target,
        quote(&after.active_name()),
    );
    if after.group != target {
        anyhow::bail!(
            "group did not change after XkbLatchLockState (still {} instead of {})",
            after.group,
            target
        );
    }
    Ok(())
}

/// `--watch`: select XKB StateNotify group events and print group changes.
pub fn watch(seconds: u64) -> Result<()> {
    let conn = connect_xkb()?;
    let spec = core_keyboard();
    let initial = read_state(&conn)?;
    let parts = StatePart::GROUP_STATE
        | StatePart::GROUP_BASE
        | StatePart::GROUP_LATCH
        | StatePart::GROUP_LOCK;
    let aux = SelectEventsAux::default().state_notify(SelectEventsAuxStateNotify {
        affect_state: parts,
        state_details: parts,
    });
    // `SelectEventsAux::serialize_into` (x11rb 0.14.0) asserts that the
    // details mask equals `affect_which & !clear & !select_all`, while the
    // request sets `affect_which = details | clear | select_all`. Passing a
    // non-empty `select_all` that overlaps the details therefore panics in
    // the client library. We select StateNotify purely through the details
    // (affect_which = STATE_NOTIFY, clear = 0, select_all = 0), which is the
    // same XKB request on the wire.
    conn.xkb_select_events(
        spec,
        EventType::default(),
        EventType::default(),
        MapPart::default(),
        MapPart::default(),
        &aux,
    )
    .context("XkbSelectEvents request failed")?
    .check()
    .context("XkbSelectEvents failed")?;
    conn.flush().context("X11 flush failed")?;

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        loop {
            match conn.wait_for_event() {
                Ok(Event::XkbStateNotify(event)) => {
                    let group: u8 = event.group.into();
                    let changed = u16::from(event.changed);
                    if tx.send(Ok((group, changed))).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    let _ = tx.send(Err(err.to_string()));
                    break;
                }
            }
        }
    });

    println!(
        "status=watching adapter=x11 seconds={seconds} group={} layout=\"{}\"",
        initial.group,
        quote(&initial.active_name()),
    );
    let mut last = initial.group;
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        match rx.recv_timeout(deadline.saturating_duration_since(now)) {
            Ok(Ok((group, changed))) => {
                if group != last {
                    println!(
                        "event group={} previous={} layout=\"{}\" changed_bits=0x{:04x}",
                        group,
                        last,
                        quote(&initial.name_of(group)),
                        changed
                    );
                    last = group;
                }
            }
            Ok(Err(message)) => {
                println!("event error=\"{}\"", quote(&message));
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                println!("status=stream-closed");
                break;
            }
        }
    }
    println!(
        "status=watch-finished adapter=x11 final_group={last} final_layout=\"{}\"",
        quote(&initial.name_of(last))
    );
    Ok(())
}

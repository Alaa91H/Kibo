//! Input source adapters: read, switch and observe the active keyboard layout.
//!
//! * Sway: Sway IPC is the single source of truth (`get_inputs`,
//!   `input <id> xkb_switch_layout next`).
//! * Hyprland: `hyprctl -j devices` reports each keyboard's active keymap and
//!   `hyprctl switchxkblayout <device> next` switches it.
//! * X11: XKB group state on the core keyboard (`XkbGetState`,
//!   `XkbLatchLockState`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use swayipc::{Connection as SwayConnection, Input};
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _, DeviceSpec, NameDetail};
use x11rb::protocol::xproto::{ConnectionExt as _, ModMask};
use x11rb::rust_connection::RustConnection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AdapterKind {
    Sway,
    Hyprland,
    X11,
}

/// Selected input-source adapter.
#[derive(Debug, Clone, Copy)]
pub struct InputSource {
    kind: AdapterKind,
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

impl InputSource {
    /// Choose an adapter by capability: Sway IPC socket first, then X11.
    pub fn detect() -> Option<Self> {
        if env_nonempty("SWAYSOCK").is_some() || env_nonempty("I3SOCK").is_some() {
            return Some(Self {
                kind: AdapterKind::Sway,
            });
        }
        // Hyprland sets DISPLAY for XWayland too, so check it before X11.
        if env_nonempty("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            return Some(Self {
                kind: AdapterKind::Hyprland,
            });
        }
        if env_nonempty("DISPLAY").is_some() {
            return Some(Self {
                kind: AdapterKind::X11,
            });
        }
        None
    }

    pub fn describe(&self) -> &'static str {
        match self.kind {
            AdapterKind::Sway => "sway IPC",
            AdapterKind::Hyprland => "Hyprland IPC",
            AdapterKind::X11 => "X11 XKB",
        }
    }

    /// Display name of the active layout, e.g. `English (US)` or `Arabic`.
    pub fn active_layout(&self) -> Result<String> {
        match self.kind {
            AdapterKind::Sway => sway_active_layout(),
            AdapterKind::Hyprland => hyprland_active_layout(),
            AdapterKind::X11 => x11_active_layout(),
        }
    }

    /// Ask the system to switch to the next layout and return
    /// `(before, after)` names read back from system state (IN-01).
    /// `before == after` means the session has no other layout to switch to
    /// (or the switch did not take effect); callers must not report success.
    pub fn next_layout(&self) -> Result<(String, String)> {
        match self.kind {
            AdapterKind::Sway => sway_next_layout(),
            AdapterKind::Hyprland => hyprland_next_layout(),
            AdapterKind::X11 => x11_next_layout(),
        }
    }
}

// ------------------------------- Sway -------------------------------------

fn sway_connect() -> Result<SwayConnection> {
    SwayConnection::new().context("cannot connect to Sway IPC (SWAYSOCK/I3SOCK is not usable)")
}

fn sway_keyboards(conn: &mut SwayConnection) -> Result<Vec<Input>> {
    let inputs = conn.get_inputs().context("sway get_inputs failed")?;
    let keyboards: Vec<Input> = inputs
        .into_iter()
        .filter(|input| input.input_type == "keyboard")
        .collect();
    if keyboards.is_empty() {
        bail!("no keyboard device is present in Sway");
    }
    Ok(keyboards)
}

/// True for keyboards created by injection clients (including Kibo itself).
/// Their keymap is client-controlled, so they are not the system layout source
/// when a real keyboard exists.
fn is_virtual_keyboard(keyboard: &Input) -> bool {
    let id = keyboard.identifier.to_lowercase();
    id.contains("virtual_keyboard") || id.contains("virtual-keyboard") || id.contains("kibo")
}

fn sway_layout_keyboard(keyboards: &[Input]) -> &Input {
    keyboards
        .iter()
        .find(|keyboard| !is_virtual_keyboard(keyboard))
        .unwrap_or(&keyboards[0])
}

fn with_sway_connection<T>(f: impl FnOnce(&mut SwayConnection) -> Result<T>) -> Result<T> {
    thread_local! {
        static CACHE: RefCell<Option<SwayConnection>> = const { RefCell::new(None) };
    }
    CACHE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(sway_connect()?);
        }
        let Some(conn) = slot.as_mut() else {
            bail!("Sway IPC connection is not available");
        };
        match f(conn) {
            Ok(value) => Ok(value),
            Err(err) => {
                *slot = None;
                Err(err)
            }
        }
    })
}

fn sway_active_layout() -> Result<String> {
    with_sway_connection(|conn| {
        let keyboards = sway_keyboards(conn)?;
        Ok(sway_layout_keyboard(&keyboards)
            .xkb_active_layout_name
            .clone()
            .unwrap_or_default())
    })
}

/// Escape a keyboard identifier for a double-quoted Sway command argument.
fn sway_command_arg(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn sway_next_layout() -> Result<(String, String)> {
    let before = with_sway_connection(|conn| {
        let keyboards = sway_keyboards(conn)?;
        let before = sway_layout_keyboard(&keyboards)
            .xkb_active_layout_name
            .clone()
            .unwrap_or_default();
        // Prefer a real keyboard; Kibo's own virtual keyboard only controls its
        // keymap while injecting text, so when it is the only keyboard the switch
        // applies to all keyboards of the session.
        let command = match keyboards
            .iter()
            .find(|keyboard| !is_virtual_keyboard(keyboard))
        {
            Some(real) => format!(
                "input \"{}\" xkb_switch_layout next",
                sway_command_arg(&real.identifier)
            ),
            None => "input type:keyboard xkb_switch_layout next".to_string(),
        };
        let outcomes = conn
            .run_command(&command)
            .with_context(|| format!("sway command failed: {command}"))?;
        let failures: Vec<String> = outcomes
            .into_iter()
            .filter_map(Result::err)
            .map(|err| err.to_string())
            .collect();
        if !failures.is_empty() {
            bail!("sway rejected \"{command}\": {}", failures.join("; "));
        }
        Ok(before)
    })?;
    let after = sway_active_layout()?;
    Ok((before, after))
}

// ------------------------------ Hyprland ----------------------------------

fn hyprctl(args: &[&str]) -> Result<String> {
    let output = Command::new("hyprctl")
        .args(args)
        .output()
        .context("cannot run hyprctl (is Hyprland installed and on PATH?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let message = if stderr.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        bail!("hyprctl {} failed: {}", args.join(" "), message);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Parse `hyprctl -j devices` JSON into `(keyboard name, active keymap)`.
/// Keyboards created by Kibo or other injection clients are skipped when a
/// real keyboard exists. Returns an error when no keyboard is listed.
fn parse_hyprland_devices(json: &str) -> Result<(String, String)> {
    let value: serde_json::Value =
        serde_json::from_str(json).context("hyprctl devices returned invalid JSON")?;
    let keyboards = value
        .get("keyboards")
        .and_then(serde_json::Value::as_array)
        .context("hyprctl devices has no keyboards list")?;
    let mut parsed: Vec<(String, String)> = Vec::new();
    for keyboard in keyboards {
        let Some(name) = keyboard.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let active = keyboard
            .get("active_keymap")
            .and_then(serde_json::Value::as_str)
            .or_else(|| keyboard.get("layout").and_then(serde_json::Value::as_str))
            .unwrap_or("")
            .to_string();
        parsed.push((name.to_string(), active));
    }
    if parsed.is_empty() {
        bail!("no keyboard device is present in Hyprland");
    }
    let is_virtual = |name: &str| {
        let lower = name.to_lowercase();
        lower.contains("kibo") || lower.contains("virtual") || lower.contains("sway")
    };
    let chosen = parsed
        .iter()
        .find(|(name, _)| !is_virtual(name))
        .unwrap_or(&parsed[0]);
    Ok((chosen.0.clone(), chosen.1.clone()))
}

fn hyprland_keyboard() -> Result<(String, String)> {
    let output = hyprctl(&["-j", "devices"])?;
    parse_hyprland_devices(&output)
}

fn hyprland_active_layout() -> Result<String> {
    Ok(hyprland_keyboard()?.1)
}

fn hyprland_next_layout() -> Result<(String, String)> {
    let (device, before) = hyprland_keyboard()?;
    let reply = hyprctl(&["switchxkblayout", &device, "next"])?;
    let trimmed = reply.trim();
    if !trimmed.is_empty() && trimmed.to_lowercase().contains("not found") {
        bail!("hyprctl rejected keyboard '{device}': {trimmed}");
    }
    // Read the state back; give a slow compositor a moment to apply it.
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut after = hyprland_active_layout()?;
    while after == before && Instant::now() < deadline {
        sleep(Duration::from_millis(25));
        after = hyprland_active_layout()?;
    }
    Ok((before, after))
}

// -------------------------------- X11 -------------------------------------

fn core_keyboard() -> DeviceSpec {
    xkb::ID::USE_CORE_KBD.into()
}

fn x11_connect_xkb() -> Result<RustConnection> {
    let (conn, _screen) = x11rb::connect(None).context("cannot connect to X11 display")?;
    let reply = conn
        .xkb_use_extension(1, 0)
        .context("XKB UseExtension request failed")?
        .reply()
        .context("XKB UseExtension reply failed")?;
    if !reply.supported {
        bail!(
            "this X server does not support the XKB extension (server {}.{})",
            reply.server_major,
            reply.server_minor
        );
    }
    Ok(conn)
}

struct X11LayoutState {
    group: u8,
    num_groups: u8,
    names: Vec<String>,
}

impl X11LayoutState {
    fn active_name(&self) -> String {
        self.names
            .get(usize::from(self.group))
            .cloned()
            .unwrap_or_default()
    }
}

/// A persistent X11 XKB connection plus a cache of atom names. The watcher
/// reads the active layout about once per second; reusing the connection and
/// the atom-name lookups avoids repeated setup round trips while idle.
struct X11SourceCache {
    conn: RustConnection,
    atom_names: HashMap<u32, String>,
}

fn with_x11_source<T>(
    f: impl FnOnce(&RustConnection, &mut HashMap<u32, String>) -> Result<T>,
) -> Result<T> {
    thread_local! {
        static CACHE: RefCell<Option<X11SourceCache>> = const { RefCell::new(None) };
    }
    CACHE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(X11SourceCache {
                conn: x11_connect_xkb()?,
                atom_names: HashMap::new(),
            });
        }
        let Some(cache) = slot.as_mut() else {
            bail!("X11 XKB connection is not available");
        };
        let result = f(&cache.conn, &mut cache.atom_names);
        if result.is_err() {
            *slot = None;
        }
        result
    })
}

fn x11_read_state(
    conn: &RustConnection,
    atom_names: &mut HashMap<u32, String>,
) -> Result<X11LayoutState> {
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
            let name = if let Some(cached) = atom_names.get(&atom) {
                cached.clone()
            } else {
                let name = conn
                    .get_atom_name(atom)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .map(|reply| String::from_utf8_lossy(&reply.name).into_owned())
                    .unwrap_or_default();
                atom_names.insert(atom, name.clone());
                name
            };
            names.push(name);
        }
    }
    while names.len() < usize::from(num_groups) {
        names.push(String::new());
    }
    let group: u8 = state.group.into();
    Ok(X11LayoutState {
        group: group.min(num_groups - 1),
        num_groups,
        names,
    })
}

fn x11_active_layout() -> Result<String> {
    with_x11_source(|conn, atom_names| Ok(x11_read_state(conn, atom_names)?.active_name()))
}

fn x11_next_layout() -> Result<(String, String)> {
    with_x11_source(|conn, atom_names| {
        let before = x11_read_state(conn, atom_names)?;
        let before_name = before.active_name();
        if before.num_groups <= 1 {
            return Ok((before_name.clone(), before_name));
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
        let mut after = x11_read_state(conn, atom_names)?;
        while after.group != target && Instant::now() < deadline {
            sleep(Duration::from_millis(25));
            after = x11_read_state(conn, atom_names)?;
        }
        if after.group != target {
            bail!(
                "XKB group did not change after XkbLatchLockState (still {} instead of {})",
                after.group,
                target
            );
        }
        Ok((before_name, after.active_name()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HYPR_DEVICES: &str = r#"{
        "mice": [],
        "keyboards": [
            {"name": "kibo-virtual-keyboard", "layout": "us", "active_keymap": "English (US)"},
            {"name": "at-translated-set-2-keyboard", "layout": "us,ara", "active_keymap": "English (US)"},
            {"name": "hdmi-keyboard", "layout": "ara", "active_keymap": "Arabic"}
        ],
        "tablets": []
    }"#;

    #[test]
    fn hyprland_devices_parse_prefers_a_real_keyboard() {
        let (name, active) = parse_hyprland_devices(HYPR_DEVICES).expect("parse");
        assert_eq!(name, "at-translated-set-2-keyboard");
        assert_eq!(active, "English (US)");
    }

    #[test]
    fn hyprland_devices_fall_back_to_layout_and_skip_missing_fields() {
        let json = r#"{"keyboards": [
            {"name": "", "active_keymap": "X"},
            {"name": "kibo-vk", "layout": "ara"}
        ]}"#;
        let (name, active) = parse_hyprland_devices(json).expect("parse");
        assert_eq!(name, "kibo-vk");
        assert_eq!(active, "ara");
        assert!(parse_hyprland_devices(r#"{"keyboards": []}"#).is_err());
        assert!(parse_hyprland_devices(r#"{"mice": []}"#).is_err());
        assert!(parse_hyprland_devices("not json").is_err());
    }
}

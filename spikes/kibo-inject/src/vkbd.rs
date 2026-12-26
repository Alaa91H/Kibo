//! `zwp_virtual_keyboard_v1` injection for wlroots compositors (Sway, Hyprland).

use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

use crate::keymap::{LayoutKeymap, MAX_TEXT_SLOTS, XKB_EVDEV_OFFSET, build_text_keymap};
use crate::protocol::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use crate::protocol::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;

/// `WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1`.
const KEYMAP_FORMAT_XKB_V1: u32 = 1;
const EVDEV_MAX_KEYCODE: u16 = 127;

pub struct WaylandState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_seat::WlSeat,
        _event: wl_seat::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpVirtualKeyboardManagerV1,
        _event: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpVirtualKeyboardV1,
        _event: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

pub struct Vkbd {
    conn: Connection,
    queue: EventQueue<WaylandState>,
    state: WaylandState,
    keyboard: ZwpVirtualKeyboardV1,
    _seat: wl_seat::WlSeat,
    start: Instant,
    last_time: u32,
}

impl Vkbd {
    /// Connect to the compositor and create a virtual keyboard.
    pub fn connect() -> Result<Self> {
        let conn = Connection::connect_to_env()
            .context("cannot connect to the Wayland display (check WAYLAND_DISPLAY)")?;
        let (globals, queue) =
            registry_queue_init::<WaylandState>(&conn).context("cannot read Wayland globals")?;
        let qh = queue.handle();
        let manager: ZwpVirtualKeyboardManagerV1 = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| anyhow!("compositor does not offer zwp_virtual_keyboard_manager_v1"))?;
        let seat: wl_seat::WlSeat = globals
            .bind(&qh, 1..=5, ())
            .map_err(|_| anyhow!("compositor offers no wl_seat"))?;
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        conn.flush().context("flush Wayland requests")?;
        Ok(Self {
            conn,
            queue,
            state: WaylandState,
            keyboard,
            _seat: seat,
            start: Instant::now(),
            last_time: 0,
        })
    }

    fn tick(&mut self) -> u32 {
        let now = self.start.elapsed().as_millis() as u32;
        let t = if now > self.last_time {
            now
        } else {
            self.last_time + 1
        };
        self.last_time = t;
        t
    }

    /// Upload a keymap, reset all modifiers and wait until the compositor has processed it.
    pub fn set_keymap(&mut self, keymap: &str) -> Result<()> {
        let bytes = keymap.as_bytes();
        let fd = rustix::fs::memfd_create("kibo-keymap", rustix::fs::MemfdFlags::CLOEXEC)
            .context("cannot create keymap memfd")?;
        let mut file = std::fs::File::from(fd);
        file.write_all(bytes).context("cannot write keymap")?;
        let fd: OwnedFd = file.into();
        self.keyboard
            .keymap(KEYMAP_FORMAT_XKB_V1, fd.as_fd(), bytes.len() as u32);
        self.keyboard.modifiers(0, 0, 0, 0);
        self.queue
            .roundtrip(&mut self.state)
            .context("roundtrip after keymap upload")?;
        drop(fd);
        Ok(())
    }

    /// Set the modifier state seen by the focused client.
    pub fn set_modifiers(
        &mut self,
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    ) -> Result<()> {
        self.keyboard.modifiers(depressed, latched, locked, group);
        self.queue
            .roundtrip(&mut self.state)
            .context("roundtrip after modifiers")?;
        Ok(())
    }

    /// Send one press + release for an XKB key code.
    ///
    /// `zwp_virtual_keyboard_v1.key` carries the Linux evdev code, which is
    /// the XKB key code minus 8.
    pub fn tap_xkb_keycode(&mut self, xkb_keycode: u32, delay: Duration) -> Result<()> {
        if xkb_keycode <= XKB_EVDEV_OFFSET || xkb_keycode as u16 - 8 > EVDEV_MAX_KEYCODE {
            bail!("XKB key code {xkb_keycode} is outside the supported range");
        }
        let evdev = xkb_keycode - XKB_EVDEV_OFFSET;
        let press_time = self.tick();
        self.keyboard.key(press_time, evdev, 1);
        self.conn.flush().context("flush key press")?;
        sleep(delay);
        let release_time = self.tick();
        self.keyboard.key(release_time, evdev, 0);
        self.conn.flush().context("flush key release")?;
        sleep(delay);
        Ok(())
    }

    /// Inject arbitrary text through a temporary keymap generated for its code points.
    pub fn type_text(&mut self, text: &str, delay: Duration) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        for ch in text.chars() {
            if ch.is_control() {
                bail!(
                    "text contains control character U+{:04X}; not injected",
                    ch as u32
                );
            }
        }

        // Assign every distinct character to a slot, in order of first use.
        let mut unique: Vec<char> = Vec::new();
        for ch in text.chars() {
            if !unique.contains(&ch) {
                unique.push(ch);
            }
        }
        let batches: Vec<&[char]> = unique.chunks(MAX_TEXT_SLOTS).collect();
        let mut keymaps = Vec::with_capacity(batches.len());
        for batch in &batches {
            keymaps.push(build_text_keymap(batch)?);
        }

        let batch_of = |ch: char| -> Option<usize> {
            unique
                .iter()
                .position(|c| *c == ch)
                .map(|index| index / MAX_TEXT_SLOTS)
        };

        let mut current_batch: Option<usize> = None;
        for ch in text.chars() {
            let batch_index =
                batch_of(ch).ok_or_else(|| anyhow!("character U+{:04X} has no slot", ch as u32))?;
            if current_batch != Some(batch_index) {
                self.set_keymap(&keymaps[batch_index].text)?;
                current_batch = Some(batch_index);
            }
            let (_, evdev) = keymaps[batch_index]
                .slots
                .iter()
                .find(|(slot_ch, _)| *slot_ch == ch)
                .ok_or_else(|| anyhow!("character U+{:04X} missing from keymap", ch as u32))?;
            let xkb_keycode = *evdev as u32 + XKB_EVDEV_OFFSET;
            self.tap_xkb_keycode(xkb_keycode, delay)?;
        }
        Ok(())
    }

    /// Upload a layout keymap and type the raw key that produces `keysym_name`.
    pub fn type_layout_key(
        &mut self,
        layout: &str,
        variant: &str,
        keysym_name: &str,
        shift: bool,
        delay: Duration,
    ) -> Result<(u32, String)> {
        let keymap = LayoutKeymap::load(layout, variant)?;
        let (keysym, xkb_keycode) = keymap
            .find_keysym_name(keysym_name, shift)
            .ok_or_else(|| anyhow!("keysym '{keysym_name}' is not on layout '{layout}'"))?;
        self.set_keymap(&keymap.text)?;
        if shift {
            self.set_modifiers(1, 0, 0, 0)?;
        }
        self.tap_xkb_keycode(xkb_keycode, delay)?;
        if shift {
            self.set_modifiers(0, 0, 0, 0)?;
        }
        Ok((keysym.raw(), format!("{:#x}", keysym.raw())))
    }
}

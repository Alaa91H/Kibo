//! `zwlr_virtual_pointer_v1` helper for automated pointer clicks and drags on
//! wlroots compositors (used by the Phase 0 S1/S4 tests).

use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer::ButtonState, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

/// Linux evdev `BTN_LEFT`.
pub const BTN_LEFT: u32 = 0x110;

struct PointerState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for PointerState {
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

impl Dispatch<wl_seat::WlSeat, ()> for PointerState {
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

impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for PointerState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrVirtualPointerManagerV1,
        _event: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerV1, ()> for PointerState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrVirtualPointerV1,
        _event: <ZwlrVirtualPointerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

pub struct VirtualPointer {
    conn: Connection,
    queue: EventQueue<PointerState>,
    state: PointerState,
    pointer: ZwlrVirtualPointerV1,
    start: Instant,
    last_time: u32,
    width: u32,
    height: u32,
}

impl VirtualPointer {
    pub fn connect(width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(anyhow!("screen extent must be non-zero"));
        }
        let conn = Connection::connect_to_env()
            .context("cannot connect to the Wayland display (check WAYLAND_DISPLAY)")?;
        let (globals, queue) =
            registry_queue_init::<PointerState>(&conn).context("cannot read Wayland globals")?;
        let qh = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 = globals
            .bind(&qh, 1..=2, ())
            .map_err(|_| anyhow!("compositor does not offer zwlr_virtual_pointer_manager_v1"))?;
        let seat: wl_seat::WlSeat = globals
            .bind(&qh, 1..=5, ())
            .map_err(|_| anyhow!("compositor offers no wl_seat"))?;
        let pointer = manager.create_virtual_pointer(Some(&seat), &qh, ());
        conn.flush().context("flush Wayland requests")?;
        Ok(Self {
            conn,
            queue,
            state: PointerState,
            pointer,
            start: Instant::now(),
            last_time: 0,
            width,
            height,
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

    fn sync(&mut self, pause_ms: u64) -> Result<()> {
        self.conn.flush().context("flush pointer requests")?;
        self.queue
            .roundtrip(&mut self.state)
            .context("pointer roundtrip")?;
        sleep(Duration::from_millis(pause_ms));
        Ok(())
    }

    fn move_to(&mut self, x: i32, y: i32) -> Result<()> {
        let x = x.clamp(0, self.width as i32 - 1) as u32;
        let y = y.clamp(0, self.height as i32 - 1) as u32;
        let t = self.tick();
        self.pointer
            .motion_absolute(t, x, y, self.width, self.height);
        self.pointer.frame();
        self.sync(40)
    }

    fn button(&mut self, state: ButtonState) -> Result<()> {
        let t = self.tick();
        self.pointer.button(t, BTN_LEFT, state);
        self.pointer.frame();
        self.sync(50)
    }

    /// Move the cursor to `(x, y)` (output coordinates) and click the left button.
    pub fn click_at(&mut self, x: i32, y: i32) -> Result<()> {
        self.move_to(x, y)?;
        self.button(ButtonState::Pressed)?;
        self.button(ButtonState::Released)?;
        Ok(())
    }

    /// Press the left button at `(x, y)`, hold it for `ms`, then release
    /// (used by the long-press tests).
    pub fn hold_at(&mut self, x: i32, y: i32, ms: u64) -> Result<()> {
        self.move_to(x, y)?;
        self.button(ButtonState::Pressed)?;
        sleep(Duration::from_millis(ms));
        self.button(ButtonState::Released)?;
        Ok(())
    }

    /// Press at `(from)`, move in steps to `(to)`, then release.
    pub fn drag(&mut self, from: (i32, i32), to: (i32, i32), steps: u32) -> Result<()> {
        let steps = steps.max(2);
        self.move_to(from.0, from.1)?;
        self.button(ButtonState::Pressed)?;
        for step in 1..=steps {
            let x = from.0 + (to.0 - from.0) * step as i32 / steps as i32;
            let y = from.1 + (to.1 - from.1) * step as i32 / steps as i32;
            self.move_to(x, y)?;
        }
        sleep(Duration::from_millis(60));
        self.button(ButtonState::Released)?;
        Ok(())
    }
}

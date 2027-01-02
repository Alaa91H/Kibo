//! S6 (Wayland): watch clipboard selection changes without focus through
//! `zwlr_data_control_manager_v1` (wlroots / sway).
//!
//! Sway 1.9 advertises `zwlr_data_control_manager_v1` v2 and no
//! `ext_data_control_manager_v1`, so the wlr protocol is the one bound here.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use rustix::pipe::pipe;
use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self, Event as DeviceEvent, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_offer_v1::{Event as OfferEvent, ZwlrDataControlOfferV1},
};

/// Preferred text MIME types, best first.
const TEXT_MIMES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain;charset=UTF-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];

const READ_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct State {
    offers: HashMap<ObjectId, Vec<String>>,
    pending_selection: Vec<ZwlrDataControlOfferV1>,
    finished: bool,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &WlSeat,
        _event: <WlSeat as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrDataControlManagerV1, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrDataControlManagerV1,
        _event: <ZwlrDataControlManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _proxy: &ZwlrDataControlDeviceV1,
        event: DeviceEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            DeviceEvent::DataOffer { id } => {
                state.offers.entry(id.id()).or_default();
            }
            DeviceEvent::Selection { id } => match id {
                Some(offer) => state.pending_selection.push(offer),
                None => println!("selection: cleared"),
            },
            DeviceEvent::PrimarySelection { .. } => {}
            DeviceEvent::Finished => state.finished = true,
            _ => {}
        }
    }

    event_created_child!(State, ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, ()),
    ]);
}

impl Dispatch<ZwlrDataControlOfferV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrDataControlOfferV1,
        event: OfferEvent,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let OfferEvent::Offer { mime_type } = event {
            state.offers.entry(proxy.id()).or_default().push(mime_type);
        }
    }
}

fn pick_text_mime(mimes: &[String]) -> Option<String> {
    for preferred in TEXT_MIMES {
        if let Some(found) = mimes.iter().find(|m| m.eq_ignore_ascii_case(preferred)) {
            return Some(found.clone());
        }
    }
    mimes
        .iter()
        .find(|m| m.to_ascii_lowercase().starts_with("text/plain"))
        .cloned()
}

fn read_fd_with_timeout(fd: std::os::fd::OwnedFd) -> Result<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut file = File::from(fd);
        let mut buf = Vec::new();
        let result = file
            .read_to_end(&mut buf)
            .map(|_| buf)
            .map_err(|e| e.to_string());
        let _ = tx.send(result);
    });
    match rx.recv_timeout(READ_TIMEOUT) {
        Ok(Ok(buf)) => Ok(buf),
        Ok(Err(e)) => bail!("reading clipboard pipe failed: {e}"),
        Err(_) => bail!("timed out after {READ_TIMEOUT:?} waiting for clipboard data"),
    }
}

#[derive(Debug, Default)]
pub struct WatchSummary {
    pub selections: usize,
    pub seconds: f64,
}

/// Watch the Wayland clipboard for `seconds`, printing every text selection.
/// Returns `Ok(None)` when the compositor offers no data-control manager.
pub fn watch(seconds: u64, quiet: bool) -> Result<Option<WatchSummary>> {
    let conn = Connection::connect_to_env()
        .context("connect to Wayland display (WAYLAND_DISPLAY is not reachable)")?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).context("enumerate Wayland globals")?;
    let qh = queue.handle();

    let list = globals.contents().clone_list();
    let Some(manager_global) = list
        .iter()
        .find(|g| g.interface == "zwlr_data_control_manager_v1")
    else {
        if list
            .iter()
            .any(|g| g.interface == "ext_data_control_manager_v1")
        {
            println!("backend: ext-data-control (advertised, not implemented in this spike)");
        }
        return Ok(None);
    };

    let bind_version = manager_global.version.clamp(1, 2);
    println!("backend: wlr-data-control");
    println!(
        "manager: zwlr_data_control_manager_v1 (advertised v{}, bound v{})",
        manager_global.version, bind_version
    );

    let manager: ZwlrDataControlManagerV1 = globals
        .bind(&qh, 1..=bind_version, ())
        .context("bind zwlr_data_control_manager_v1")?;
    let seat_global = list
        .iter()
        .find(|g| g.interface == "wl_seat")
        .context("compositor has no wl_seat global")?;
    let seat_version = seat_global.version.clamp(1, 6);
    let seat: WlSeat = globals
        .bind(&qh, 1..=seat_version, ())
        .context("bind wl_seat")?;
    // The watcher creates no surface, so it never has keyboard focus.
    let device = manager.get_data_device(&seat, &qh, ());
    let mut state = State::default();
    queue.roundtrip(&mut state).context("initial roundtrip")?;

    let started = Instant::now();
    let deadline = started + Duration::from_secs(seconds);
    let mut summary = WatchSummary::default();

    while Instant::now() < deadline && !state.finished {
        queue.roundtrip(&mut state).context("Wayland roundtrip")?;
        for offer in std::mem::take(&mut state.pending_selection) {
            let mimes = state.offers.get(&offer.id()).cloned().unwrap_or_default();
            let Some(mime) = pick_text_mime(&mimes) else {
                if !quiet {
                    println!("selection: no text MIME in offer {mimes:?}");
                }
                continue;
            };
            let (reader, writer) = pipe().context("create pipe")?;
            offer.receive(mime.clone(), writer.as_fd());
            // Flush the receive request while `writer` is still alive so the
            // compositor forwards the fd to the selection owner, which then
            // writes into the pipe.
            let flushed = queue.roundtrip(&mut state);
            drop(writer);
            if let Err(err) = flushed {
                if !quiet {
                    println!("selection: receive failed: {err}");
                }
                continue;
            }
            match read_fd_with_timeout(reader) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    summary.selections += 1;
                    if !quiet {
                        println!(
                            "selection: mime={mime} bytes={} text={}",
                            bytes.len(),
                            serde_json::to_string(&text)?
                        );
                    }
                }
                Err(err) => {
                    if !quiet {
                        println!("selection: mime={mime} read error: {err}");
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    device.destroy();
    manager.destroy();
    let _ = conn.flush();
    summary.seconds = started.elapsed().as_secs_f64();
    Ok(Some(summary))
}

//! S6 (X11): watch the CLIPBOARD selection through XFixes
//! (`XFixesSelectSelectionInput` + `ConvertSelection`).
//!
//! Limitations of this spike:
//! - transfers using INCR (large payloads) are reported, not reassembled;
//! - only CLIPBOARD is watched (PRIMARY is a separate selection).

use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{self, ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass,
};

const MAX_PROPERTY_BYTES: u32 = 1 << 20;

#[derive(Debug, Default)]
pub struct WatchSummary {
    pub selections: usize,
    pub seconds: f64,
}

fn intern(conn: &impl Connection, name: &[u8]) -> Result<Atom> {
    let reply = conn
        .intern_atom(false, name)?
        .reply()
        .with_context(|| format!("InternAtom({})", String::from_utf8_lossy(name)))?;
    Ok(reply.atom)
}

fn display_name() -> String {
    std::env::var("DISPLAY").unwrap_or_else(|_| "<unset>".into())
}

/// Fetch the clipboard text by converting CLIPBOARD to the first supported
/// text target. Returns `Ok(None)` when the owner refuses every target.
fn fetch_text(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    clipboard: Atom,
    targets: &[(Atom, &str)],
    property: Atom,
    incr: Atom,
) -> Result<Option<(String, String)>> {
    for (target, target_name) in targets {
        conn.convert_selection(requestor, clipboard, *target, property, x11rb::CURRENT_TIME)?
            .check()
            .context("ConvertSelection")?;
        conn.flush()?;

        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut notify = None;
        while Instant::now() < deadline {
            match conn.poll_for_event().context("poll X11 events")? {
                Some(Event::SelectionNotify(ev))
                    if ev.requestor == requestor && ev.selection == clipboard =>
                {
                    notify = Some(ev);
                    break;
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        let Some(ev) = notify else {
            continue;
        };
        if ev.property == x11rb::NONE {
            // Owner refused this target; try the next one.
            continue;
        }
        if ev.property == incr {
            bail!("owner answered with INCR (large payload); not handled by this spike");
        }
        let reply = conn
            .get_property(
                false,
                requestor,
                property,
                AtomEnum::ANY,
                0,
                MAX_PROPERTY_BYTES / 4,
            )?
            .reply()
            .context("GetProperty")?;
        let _ = conn.delete_property(requestor, property);
        let text = String::from_utf8_lossy(&reply.value).into_owned();
        return Ok(Some(((*target_name).to_string(), text)));
    }
    Ok(None)
}

pub fn watch(seconds: u64, quiet: bool) -> Result<WatchSummary> {
    let (conn, screen_num) = x11rb::connect(None)
        .with_context(|| format!("connect to X11 display {}", display_name()))?;
    let screen = conn
        .setup()
        .roots
        .get(screen_num)
        .ok_or_else(|| anyhow!("X11 screen {screen_num} not in setup"))?;
    let root = screen.root;

    let ext = conn
        .extension_information(xfixes::X11_EXTENSION_NAME)
        .context("query XFIXES extension")?;
    if ext.is_none() {
        bail!("X server does not provide the XFIXES extension");
    }
    let version = conn
        .xfixes_query_version(5, 0)?
        .reply()
        .context("XFixesQueryVersion")?;
    println!("backend: x11-xfixes");
    println!("display: {}", display_name());
    println!(
        "xfixes: {}.{}",
        version.major_version, version.minor_version
    );

    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let utf8_string = intern(&conn, b"UTF8_STRING")?;
    let text_utf8 = intern(&conn, b"text/plain;charset=utf-8")?;
    let text_plain = intern(&conn, b"text/plain")?;
    let property = intern(&conn, b"CLIP_SPIKE_PROPERTY")?;
    let incr = intern(&conn, b"INCR")?;

    // InputOnly requestor window that receives PropertyChange/SelectionNotify.
    let requestor = conn.generate_id().context("allocate XID")?;
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    conn.create_window(
        0,
        requestor,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &aux,
    )
    .context("create requestor window")?
    .check()
    .context("create requestor window")?;

    conn.xfixes_select_selection_input(root, clipboard, SelectionEventMask::SET_SELECTION_OWNER)
        .context("XFixesSelectSelectionInput")?
        .check()
        .context("XFixesSelectSelectionInput")?;
    conn.flush()?;

    let targets = [
        (utf8_string, "UTF8_STRING"),
        (text_utf8, "text/plain;charset=utf-8"),
        (text_plain, "text/plain"),
        (AtomEnum::STRING.into(), "STRING"),
    ];

    let started = Instant::now();
    let deadline = started + Duration::from_secs(seconds);
    let mut summary = WatchSummary::default();

    while Instant::now() < deadline {
        while let Some(event) = conn.poll_for_event().context("poll X11 events")? {
            if let Event::XfixesSelectionNotify(ev) = event {
                if ev.selection != clipboard {
                    continue;
                }
                match fetch_text(&conn, requestor, clipboard, &targets, property, incr) {
                    Ok(Some((mime, text))) => {
                        summary.selections += 1;
                        if !quiet {
                            println!(
                                "selection: owner={:#x} mime={mime} text={}",
                                ev.owner,
                                serde_json::to_string(&text)?
                            );
                        }
                    }
                    Ok(None) => {
                        if !quiet {
                            println!("selection: owner={:#x} refused all text targets", ev.owner);
                        }
                    }
                    Err(err) => {
                        if !quiet {
                            println!("selection: owner={:#x} fetch failed: {err:#}", ev.owner);
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    let _ = conn.destroy_window(requestor);
    let _ = conn.flush();
    summary.seconds = started.elapsed().as_secs_f64();
    Ok(summary)
}

/// Probe whether the current X display supports XFixes at all.
pub fn probe() -> Result<bool> {
    let (conn, _) = x11rb::connect(None).context("connect to X11 display")?;
    Ok(conn
        .extension_information(xfixes::X11_EXTENSION_NAME)
        .context("query XFIXES extension")?
        .is_some())
}

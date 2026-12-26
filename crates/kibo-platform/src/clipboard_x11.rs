//! X11 clipboard watcher through XFixes (`XFixesSelectSelectionInput` +
//! `ConvertSelection` on CLIPBOARD). Ported from the Phase 0 `kibo-clip` spike.
//!
//! Limits: CLIPBOARD text only (not PRIMARY); INCR transfers (large payloads)
//! are reported as an error instead of being reassembled.

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{self, ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass,
};

use crate::clipboard::{ClipboardEvent, deliver};

const MAX_PROPERTY_BYTES: u32 = 1 << 20;

fn intern(conn: &impl Connection, name: &[u8]) -> Result<Atom> {
    let reply = conn
        .intern_atom(false, name)?
        .reply()
        .with_context(|| format!("InternAtom({})", String::from_utf8_lossy(name)))?;
    Ok(reply.atom)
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
    again: &mut bool,
) -> Result<Option<String>> {
    for (target, _target_name) in targets {
        conn.convert_selection(requestor, clipboard, *target, property, x11rb::CURRENT_TIME)?
            .check()
            .context("ConvertSelection failed")?;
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
                Some(Event::XfixesSelectionNotify(ev)) if ev.selection == clipboard => {
                    // Another copy arrived while this one is being fetched;
                    // fetch it again once this transfer finishes.
                    *again = true;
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
            .context("GetProperty failed")?;
        let prop_type = reply.type_;
        let bytes_after = reply.bytes_after;
        let _ = conn.delete_property(requestor, property);
        // ICCCM: the INCR marker is the type of the retrieved property; the
        // real data then follows in chunks through the property.
        if prop_type == incr {
            bail!("large clipboard text (INCR transfer) is not supported");
        }
        if bytes_after > 0 {
            bail!("clipboard text is too large to read in one property");
        }
        let text = String::from_utf8_lossy(&reply.value).into_owned();
        return Ok(Some(text));
    }
    Ok(None)
}

/// Watch the X11 CLIPBOARD selection forever; every text selection goes to `tx`.
pub(crate) fn watch(tx: Sender<ClipboardEvent>) -> Result<()> {
    let (conn, screen_num) = x11rb::connect(None).context("cannot connect to X11 display")?;
    let screen = conn
        .setup()
        .roots
        .get(screen_num)
        .ok_or_else(|| anyhow!("X11 screen {screen_num} not in setup"))?;
    let root = screen.root;

    let ext = conn
        .extension_information(xfixes::X11_EXTENSION_NAME)
        .context("cannot query XFIXES extension")?;
    if ext.is_none() {
        bail!("X server does not provide the XFIXES extension");
    }
    let _version = conn
        .xfixes_query_version(5, 0)?
        .reply()
        .context("XFixesQueryVersion failed")?;

    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let utf8_string = intern(&conn, b"UTF8_STRING")?;
    let text_utf8 = intern(&conn, b"text/plain;charset=utf-8")?;
    let text_plain = intern(&conn, b"text/plain")?;
    let property = intern(&conn, b"KIBO_CLIPBOARD")?;
    let incr = intern(&conn, b"INCR")?;

    // InputOnly requestor window that receives SelectionNotify events.
    let requestor = conn.generate_id().context("cannot allocate an XID")?;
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
    .context("cannot create the requestor window")?
    .check()
    .context("cannot create the requestor window")?;

    conn.xfixes_select_selection_input(root, clipboard, SelectionEventMask::SET_SELECTION_OWNER)
        .context("XFixesSelectSelectionInput failed")?
        .check()
        .context("XFixesSelectSelectionInput failed")?;
    conn.flush()?;

    let targets = [
        (utf8_string, "UTF8_STRING"),
        (text_utf8, "text/plain;charset=utf-8"),
        (text_plain, "text/plain"),
        (AtomEnum::STRING.into(), "STRING"),
    ];

    // Report text that is already on the clipboard when Kibo starts.
    let mut again = false;
    match fetch_text(
        &conn, requestor, clipboard, &targets, property, incr, &mut again,
    ) {
        Ok(Some(text)) => deliver(&tx, text),
        Ok(None) => {}
        Err(err) => {
            let _ = tx.send(ClipboardEvent::Error(format!("{err:#}")));
        }
    }

    loop {
        while let Some(event) = conn.poll_for_event().context("poll X11 events failed")? {
            if let Event::XfixesSelectionNotify(ev) = event
                && ev.selection == clipboard
            {
                loop {
                    let mut again = false;
                    match fetch_text(
                        &conn, requestor, clipboard, &targets, property, incr, &mut again,
                    ) {
                        Ok(Some(text)) => deliver(&tx, text),
                        Ok(None) => {}
                        Err(err) => {
                            let _ = tx.send(ClipboardEvent::Error(format!("{err:#}")));
                        }
                    }
                    if !again {
                        break;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

//! X11 clipboard watcher through XFixes (`XFixesSelectSelectionInput` +
//! `ConvertSelection` on CLIPBOARD). Ported from the Phase 0 `kibo-clip` spike.
//!
//! CLIPBOARD text only (not PRIMARY). Large payloads arrive through ICCCM
//! `INCR` transfers and are reassembled whole (ADR-0016).

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{self, ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass,
};

use crate::clipboard::{ClipboardEvent, PASSWORD_HINT, deliver};

const MAX_PROPERTY_BYTES: u32 = 1 << 20;

fn intern(conn: &impl Connection, name: &[u8]) -> Result<Atom> {
    let reply = conn
        .intern_atom(false, name)?
        .reply()
        .with_context(|| format!("InternAtom({})", String::from_utf8_lossy(name)))?;
    Ok(reply.atom)
}

/// True when the TARGETS atom list advertises the KDE password-manager hint.
fn targets_have_password_hint(targets: &[u32], password_hint: Atom) -> bool {
    targets.contains(&password_hint)
}

struct SelectionAtoms {
    clipboard: Atom,
    targets_atom: Atom,
    password_hint: Atom,
    property: Atom,
    incr: Atom,
}

/// Ask the selection owner for its TARGETS atom list. Returns `Ok(None)` when
/// the owner refuses TARGETS or does not answer in time.
fn fetch_targets(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
    again: &mut bool,
) -> Result<Option<Vec<u32>>> {
    conn.convert_selection(
        requestor,
        atoms.clipboard,
        atoms.targets_atom,
        atoms.property,
        x11rb::CURRENT_TIME,
    )?
    .check()
    .context("ConvertSelection(TARGETS) failed")?;
    conn.flush()?;

    let deadline = Instant::now() + Duration::from_millis(700);
    let mut notify = None;
    while Instant::now() < deadline {
        match conn.poll_for_event().context("poll X11 events")? {
            Some(Event::SelectionNotify(ev))
                if ev.requestor == requestor && ev.selection == atoms.clipboard =>
            {
                notify = Some(ev);
                break;
            }
            Some(Event::XfixesSelectionNotify(ev)) if ev.selection == atoms.clipboard => {
                *again = true;
            }
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    let Some(ev) = notify else {
        return Ok(None);
    };
    if ev.property == x11rb::NONE {
        return Ok(None);
    }
    let reply = conn
        .get_property(false, requestor, atoms.property, AtomEnum::ANY, 0, 256)?
        .reply()
        .context("GetProperty(TARGETS) failed")?;
    let _ = conn.delete_property(requestor, atoms.property);
    let list = reply
        .value32()
        .map(|iter| iter.collect())
        .unwrap_or_default();
    Ok(Some(list))
}

/// Drain queued events; true when a newer CLIPBOARD selection arrived while
/// the current fetch was running.
fn drain_newer_selection(conn: &impl Connection, clipboard: Atom) -> Result<bool> {
    let mut newer = false;
    while let Some(event) = conn.poll_for_event().context("poll X11 events")? {
        if let Event::XfixesSelectionNotify(ev) = event
            && ev.selection == clipboard
        {
            newer = true;
        }
    }
    Ok(newer)
}

/// Fetch clipboard text after checking the password-manager hint. Returns
/// `Ok(None)` when the owner refuses every target or marks the selection as a
/// password (`x-kde-passwordManagerHint`).
fn fetch_selection(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
    targets: &[(Atom, &str)],
    again: &mut bool,
) -> Result<Option<String>> {
    if let Some(list) = fetch_targets(conn, requestor, atoms, again)?
        && targets_have_password_hint(&list, atoms.password_hint)
    {
        // Never read, log or display password-manager selections.
        return Ok(None);
    }
    let text = fetch_text(conn, requestor, atoms, targets, again)?;
    // A copy that arrived during the fetch may belong to another owner whose
    // hint was never checked; discard this text and fetch the latest instead.
    if drain_newer_selection(conn, atoms.clipboard)? {
        *again = true;
    }
    Ok(text)
}

/// Fetch the current selection, retrying while newer selections arrive during
/// a fetch so a password-hint verdict always matches the delivered text.
fn fetch_latest(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
    targets: &[(Atom, &str)],
) -> Result<Option<String>> {
    loop {
        let mut again = false;
        let fetched = fetch_selection(conn, requestor, atoms, targets, &mut again);
        if again {
            continue;
        }
        return fetched;
    }
}

/// Fetch the clipboard text by converting CLIPBOARD to the first supported
/// text target. Returns `Ok(None)` when the owner refuses every target.
fn fetch_text(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
    targets: &[(Atom, &str)],
    again: &mut bool,
) -> Result<Option<String>> {
    for (target, _target_name) in targets {
        conn.convert_selection(
            requestor,
            atoms.clipboard,
            *target,
            atoms.property,
            x11rb::CURRENT_TIME,
        )?
        .check()
        .context("ConvertSelection failed")?;
        conn.flush()?;

        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut notify = None;
        while Instant::now() < deadline {
            match conn.poll_for_event().context("poll X11 events")? {
                Some(Event::SelectionNotify(ev))
                    if ev.requestor == requestor && ev.selection == atoms.clipboard =>
                {
                    notify = Some(ev);
                    break;
                }
                Some(Event::XfixesSelectionNotify(ev)) if ev.selection == atoms.clipboard => {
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
                atoms.property,
                AtomEnum::ANY,
                0,
                MAX_PROPERTY_BYTES / 4,
            )?
            .reply()
            .context("GetProperty failed")?;
        let prop_type = reply.type_;
        if prop_type == atoms.incr {
            // ICCCM: delete the property with the INCR marker to signal the
            // owner to start sending chunks through PropertyNotify events.
            let _ = conn.delete_property(requestor, atoms.property);
            conn.flush()?;
            let text = read_incr(conn, requestor, atoms, again)?;
            return Ok(Some(text));
        }
        let mut value = reply.value;
        if reply.bytes_after > 0 {
            // Re-read the whole property in one larger request, then delete it.
            let units = (value.len() as u32)
                .saturating_add(reply.bytes_after)
                .div_ceil(4);
            let full = conn
                .get_property(false, requestor, atoms.property, AtomEnum::ANY, 0, units)?
                .reply()
                .context("GetProperty (full) failed")?;
            value = full.value;
        }
        let _ = conn.delete_property(requestor, atoms.property);
        let text = String::from_utf8_lossy(&value).into_owned();
        return Ok(Some(text));
    }
    Ok(None)
}

/// Read the whole property (one larger request when the first read left
/// `bytes_after` bytes), then delete it and flush.
fn read_property_value(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
) -> Result<Vec<u8>> {
    let first = conn
        .get_property(
            false,
            requestor,
            atoms.property,
            AtomEnum::ANY,
            0,
            MAX_PROPERTY_BYTES / 4,
        )?
        .reply()
        .context("GetProperty failed")?;
    let value = if first.bytes_after == 0 {
        first.value
    } else {
        let total = first.value.len() as u64 + u64::from(first.bytes_after);
        let units = total.div_ceil(4).min(u64::from(u32::MAX) / 4) as u32;
        conn.get_property(false, requestor, atoms.property, AtomEnum::ANY, 0, units)?
            .reply()
            .context("GetProperty (full) failed")?
            .value
    };
    let _ = conn.delete_property(requestor, atoms.property);
    conn.flush()?;
    Ok(value)
}

/// Reassemble an ICCCM `INCR` transfer: each `PropertyNotify(NewValue)` on the
/// requestor window carries one chunk in the property; an empty chunk ends the
/// transfer. Each chunk is read whole before the property is deleted (which
/// requests the next chunk). A selection change during the transfer sets
/// `again`, so the caller discards this text and fetches the newest copy.
fn read_incr(
    conn: &impl Connection,
    requestor: x11rb::protocol::xproto::Window,
    atoms: &SelectionAtoms,
    again: &mut bool,
) -> Result<String> {
    let mut out: Vec<u8> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if Instant::now() >= deadline {
            bail!("timed out waiting for INCR clipboard data");
        }
        let mut got_chunk = false;
        while let Some(event) = conn.poll_for_event().context("poll X11 events failed")? {
            match event {
                Event::PropertyNotify(ev)
                    if ev.window == requestor
                        && ev.atom == atoms.property
                        && ev.state == 0u8.into() =>
                {
                    // NewValue.
                    let value = read_property_value(conn, requestor, atoms)?;
                    if value.is_empty() {
                        return Ok(String::from_utf8_lossy(&out).into_owned());
                    }
                    out.extend_from_slice(&value);
                    got_chunk = true;
                }
                Event::XfixesSelectionNotify(ev) if ev.selection == atoms.clipboard => {
                    *again = true;
                }
                _ => {}
            }
        }
        if !got_chunk {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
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
    let atoms = SelectionAtoms {
        clipboard,
        targets_atom: intern(&conn, b"TARGETS")?,
        password_hint: intern(&conn, PASSWORD_HINT.as_bytes())?,
        property: intern(&conn, b"KIBO_CLIPBOARD")?,
        incr: intern(&conn, b"INCR")?,
    };
    let utf8_string = intern(&conn, b"UTF8_STRING")?;
    let text_utf8 = intern(&conn, b"text/plain;charset=utf-8")?;
    let text_plain = intern(&conn, b"text/plain")?;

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
    match fetch_latest(&conn, requestor, &atoms, &targets) {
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
                match fetch_latest(&conn, requestor, &atoms, &targets) {
                    Ok(Some(text)) => deliver(&tx, text),
                    Ok(None) => {}
                    Err(err) => {
                        let _ = tx.send(ClipboardEvent::Error(format!("{err:#}")));
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hint_target_is_detected() {
        let hint = 42u32;
        assert!(targets_have_password_hint(&[1, 2, hint, 3], hint));
        assert!(!targets_have_password_hint(&[1, 2, 3], hint));
        assert!(!targets_have_password_hint(&[], hint));
    }
}

//! Clipboard history panel: polls watcher events, keeps the history and updates
//! the visible rows and status line.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib::{self, ControlFlow};
use kibo_platform::clipboard::ClipboardEvent;

use crate::app::{KeyboardApp, Page, escape};
use crate::rows;

/// Read clipboard watcher events from the GLib main loop.
pub(crate) fn spawn_poller(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(150), move || {
        let mut events = Vec::new();
        {
            let s = st.borrow();
            while let Ok(event) = s.clipboard_rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            handle_event(&st, event);
        }
        prune_session(&st);
        ControlFlow::Continue
    });
}

/// Drop unpinned items older than the in-memory window (one hour) and save.
fn prune_session(state: &Rc<RefCell<KeyboardApp>>) {
    let now = kibo_core::clipboard_store::now_secs();
    let (removed, entries, save_failed, on_page) = {
        let mut s = state.borrow_mut();
        let removed = s.clip_store.prune_expired(now);
        if removed == 0 {
            return;
        }
        let entries = s.clip_store.len();
        let save_failed = match kibo_core::clipboard_store::clipboard_path() {
            Some(path) => s.clip_store.save(&path).err().map(|err| format!("{err:#}")),
            None => Some("no data directory (HOME is not set)".to_string()),
        };
        (removed, entries, save_failed, s.page == Page::Clipboard)
    };
    if let Some(err) = save_failed {
        eprintln!("kibo: cannot save clipboard history: {err}");
        println!("KIBO clipboard save_failed error=\"{}\"", escape(&err));
    }
    state.borrow().emit(&format!(
        "KIBO clipboard expired={removed} entries={entries}"
    ));
    if on_page {
        rows::rebuild_rows(state);
    }
}

fn handle_event(state: &Rc<RefCell<KeyboardApp>>, event: ClipboardEvent) {
    match event {
        ClipboardEvent::Text(text) => {
            let chars = text.chars().count();
            let converted = kibo_core::digits::latin_digits(&text);
            let (changed, on_page, paused, save_failed) = {
                let mut s = state.borrow_mut();
                // Reload first so offline `kibo clipboard ...` edits are kept.
                if let Some(path) = kibo_core::clipboard_store::clipboard_path() {
                    // Re-read the file but keep memory-only unpinned items.
                    s.clip_store.reload_keep_session(&path);
                }
                // A new copy cancels any pending Clear unpinned confirmation.
                s.clip_clear_armed = false;
                // A new copy while a converted paste is pending cancels the
                // pending restore, so the timer never overwrites newer text.
                if s.clipboard_restore_pending
                    .as_deref()
                    .is_some_and(|pending| pending != text)
                {
                    s.clipboard_restore_pending = None;
                }
                let paused = s.clip_store.paused;
                let changed = if paused {
                    false
                } else {
                    s.clip_store.push(&text)
                };
                // Remember the raw text of the newest item (in memory only) so
                // Paste can convert forbidden digits and restore the clipboard.
                if s.clip_store
                    .items
                    .first()
                    .is_some_and(|top| top.text == converted)
                {
                    s.clipboard_raw = Some(text.clone());
                } else if changed {
                    s.clipboard_raw = None;
                }
                if changed {
                    s.clipboard_status = None;
                    if s.page == Page::Clipboard {
                        s.set_status("");
                    }
                }
                let save_failed = if changed {
                    match kibo_core::clipboard_store::clipboard_path() {
                        Some(path) => s.clip_store.save(&path).err().map(|err| format!("{err:#}")),
                        None => Some("no data directory (HOME is not set)".to_string()),
                    }
                } else {
                    None
                };
                (changed, s.page == Page::Clipboard, paused, save_failed)
            };
            if let Some(err) = save_failed {
                eprintln!("kibo: cannot save clipboard history: {err}");
                println!("KIBO clipboard save_failed error=\"{}\"", escape(&err));
            }
            if changed {
                let entries = state.borrow().clip_store.len();
                println!("KIBO clipboard text chars={chars} entries={entries}");
                if on_page {
                    rows::rebuild_rows(state);
                }
            } else if paused {
                println!("KIBO clipboard ignored= paused chars={chars}");
            }
        }
        ClipboardEvent::Error(message) => {
            let mut s = state.borrow_mut();
            println!("KIBO clipboard error=\"{}\"", escape(&message));
            s.clipboard_status = Some(message);
            if s.page == Page::Clipboard {
                let msg = format!(
                    "{}: {}",
                    s.strings.clipboard_watch_failed,
                    s.clipboard_status.as_deref().unwrap_or("")
                );
                s.set_status(&msg);
            }
        }
    }
}

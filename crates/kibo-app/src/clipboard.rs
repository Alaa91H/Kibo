//! Clipboard history panel: polls watcher events, keeps the history and updates
//! the visible rows and status line.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib::{self, ControlFlow};
use kibo_platform::clipboard::ClipboardEvent;

use crate::app::{KeyboardApp, Page, escape};
use crate::rows;

/// Number of clipboard history entries kept in the panel.
const CLIPBOARD_HISTORY_LIMIT: usize = 8;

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
        ControlFlow::Continue
    });
}

fn handle_event(state: &Rc<RefCell<KeyboardApp>>, event: ClipboardEvent) {
    match event {
        ClipboardEvent::Text(text) => {
            let chars = text.chars().count();
            let converted = kibo_core::digits::latin_digits(&text);
            let (changed, on_page) = {
                let mut s = state.borrow_mut();
                let changed = kibo_core::history::push_history(
                    &mut s.clipboard_items,
                    &text,
                    CLIPBOARD_HISTORY_LIMIT,
                );
                // A new copy while a converted paste is pending cancels the
                // pending restore, so the timer never overwrites newer text.
                if s.clipboard_restore_pending
                    .as_deref()
                    .is_some_and(|pending| pending != text)
                {
                    s.clipboard_restore_pending = None;
                }
                // Remember the raw text of the newest item (in memory only) so
                // Paste can convert forbidden digits and restore the clipboard.
                if s.clipboard_items
                    .first()
                    .is_some_and(|top| top == &converted)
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
                (changed, s.page == Page::Clipboard)
            };
            if changed {
                let entries = state.borrow().clipboard_items.len();
                println!("KIBO clipboard text chars={chars} entries={entries}");
                if on_page {
                    rows::rebuild_rows(state);
                }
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

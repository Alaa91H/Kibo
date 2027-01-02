//! Clipboard history panel: drains watcher events (woken by the watcher),
//! keeps the history and updates the visible rows and status line.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use platform::clipboard::ClipboardEvent;

use domain::clipboard_chip::FreshCopy;

use crate::app::{KeyboardApp, Page, escape};
use crate::rows;

/// Drain clipboard watcher events on the GTK main loop. Called through
/// `ui_events::wake` whenever the watcher queues a text or error event.
pub(crate) fn drain_events() {
    crate::ui_events::with_app(|st| {
        let mut events = Vec::new();
        {
            let s = st.borrow();
            while let Ok(event) = s.clipboard_rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            handle_event(st, event);
        }
        prune_session(st);
        update_quick_chip(st);
    });
}

/// Low-frequency timer for expiry work that has no incoming event: prune
/// unpinned history once a minute (one-hour window) and keep a safety check
/// for the quick chip. The quick chip itself hides on a one-shot timer at its
/// exact deadline, so nothing ticks every second while idle.
pub(crate) fn spawn_expiry_timer(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_seconds_local(60, move || {
        prune_session(&st);
        update_quick_chip(&st);
        ControlFlow::Continue
    });
}

/// Schedule one refresh of the quick-paste chip at its 20-second deadline.
/// Repeated copies schedule extra checks; an early callback for a refreshed
/// chip sees it still valid and does nothing.
fn schedule_quick_chip_expiry() {
    let delay =
        Duration::from_secs(domain::clipboard_chip::QUICK_CHIP_SECS) + Duration::from_millis(50);
    glib::timeout_add_local_once(delay, || {
        crate::ui_events::with_app(update_quick_chip);
    });
}

/// Drop unpinned items older than the in-memory window (one hour) and save.
fn prune_session(state: &Rc<RefCell<KeyboardApp>>) {
    let now = domain::clipboard_store::now_secs();
    let (removed, entries, save_failed, on_page) = {
        let mut s = state.borrow_mut();
        let removed = s.clip_store.prune_expired(now);
        if removed == 0 {
            return;
        }
        let entries = s.clip_store.len();
        let save_failed = match domain::clipboard_store::clipboard_path() {
            Some(path) => s.clip_store.save(&path).err().map(|err| format!("{err:#}")),
            None => Some("no data directory (HOME is not set)".to_string()),
        };
        (removed, entries, save_failed, s.page() == Page::Clipboard)
    };
    if let Some(err) = save_failed {
        eprintln!("vkbd: cannot save clipboard history: {err}");
        println!("VKBD clipboard save_failed error=\"{}\"", escape(&err));
    }
    state.borrow().emit(&format!(
        "VKBD clipboard expired={removed} entries={entries}"
    ));
    if on_page {
        rows::rebuild_rows(state);
    }
}

/// Update the quick-paste chip widgets from `quick_chip` (20-second lifetime).
/// Hides the chip and clears the fresh item once its deadline passes.
pub(crate) fn update_quick_chip(state: &Rc<RefCell<KeyboardApp>>) {
    let (visible, label, expired) = {
        let mut s = state.borrow_mut();
        let now = Instant::now();
        let expired = s.quick_chip.expire(now).is_some();
        let current = s.quick_chip.current(now).cloned();
        let label = current.as_ref().map(FreshCopy::label);
        (current.is_some(), label, expired)
    };
    let s = state.borrow();
    if let Some(label) = label
        && s.quick_label.text().as_str() != label.as_str()
    {
        s.quick_label.set_text(&label);
        s.quick_button.set_tooltip_text(Some(&format!(
            "{}: {}",
            s.strings.quick_paste_tooltip, label
        )));
    }
    if s.quick_button.get_visible() != visible {
        s.quick_button.set_visible(visible);
    }
    if s.quick_clear_button.get_visible() != visible {
        s.quick_clear_button.set_visible(visible);
    }
    drop(s);
    if expired {
        state
            .borrow()
            .emit("VKBD clipboard quick_chip hidden reason=expired");
    }
}

/// Click on the quick-paste chip: type the fresh copy through the normal key
/// path (an OTP pastes only its digits), then hide the chip.
pub(crate) fn quick_paste(state: &Rc<RefCell<KeyboardApp>>) {
    let fresh = state.borrow_mut().quick_chip.take(Instant::now());
    let Some(fresh) = fresh else {
        return;
    };
    let chars = fresh.chars();
    state.borrow().emit(&format!(
        "VKBD clipboard quick_paste otp={} chars={chars}",
        u8::from(fresh.otp)
    ));
    rows::press_text(state, &fresh.text);
    update_quick_chip(state);
    state
        .borrow()
        .emit("VKBD clipboard quick_chip hidden reason=pasted");
}

/// Click the small ✕ beside the quick-paste chip: hide it without typing.
pub(crate) fn dismiss_quick(state: &Rc<RefCell<KeyboardApp>>) {
    let had = state
        .borrow_mut()
        .quick_chip
        .dismiss(Instant::now())
        .is_some();
    if !had {
        return;
    }
    update_quick_chip(state);
    state
        .borrow()
        .emit("VKBD clipboard quick_chip hidden reason=dismissed");
}

fn handle_event(state: &Rc<RefCell<KeyboardApp>>, event: ClipboardEvent) {
    match event {
        ClipboardEvent::Text(text) => {
            let chars = text.chars().count();
            if !state
                .borrow()
                .engine
                .allows(engine::PrivacyAction::ClipboardCapture)
            {
                println!("VKBD clipboard ignored=private chars={chars}");
                return;
            }
            if state.borrow().rule_clipboard == Some(false) {
                println!("VKBD clipboard ignored=app_rule chars={chars}");
                return;
            }
            let converted = domain::digits::latin_digits(&text);
            let (changed, on_page, paused, save_failed, fresh) = {
                let mut s = state.borrow_mut();
                // Reload first so offline `kibo clipboard ...` edits are kept.
                if let Some(path) = domain::clipboard_store::clipboard_path() {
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
                    s.transient
                        .session_text_mut()
                        .set_clipboard_raw(Some(text.clone()));
                } else if changed {
                    s.transient.session_text_mut().set_clipboard_raw(None);
                }
                // Every non-paused copy refreshes the quick-paste chip, even a
                // repeat of the newest item (which does not change the store).
                let fresh = if paused {
                    None
                } else {
                    s.quick_chip.refresh(&text, Instant::now())
                };
                if changed {
                    s.clipboard_status = None;
                    if s.page() == Page::Clipboard {
                        s.set_status("");
                    }
                }
                let save_failed = if changed {
                    match domain::clipboard_store::clipboard_path() {
                        Some(path) => s.clip_store.save(&path).err().map(|err| format!("{err:#}")),
                        None => Some("no data directory (HOME is not set)".to_string()),
                    }
                } else {
                    None
                };
                (
                    changed,
                    s.page() == Page::Clipboard,
                    paused,
                    save_failed,
                    fresh,
                )
            };
            if let Some(err) = save_failed {
                eprintln!("vkbd: cannot save clipboard history: {err}");
                println!("VKBD clipboard save_failed error=\"{}\"", escape(&err));
            }
            if changed {
                let entries = state.borrow().clip_store.len();
                println!("VKBD clipboard text chars={chars} entries={entries}");
            }
            if let Some(fresh) = fresh {
                update_quick_chip(state);
                schedule_quick_chip_expiry();
                println!(
                    "VKBD clipboard quick_chip shown otp={} chars={}",
                    u8::from(fresh.otp),
                    fresh.chars()
                );
            }
            if changed {
                if on_page {
                    rows::rebuild_rows(state);
                }
            } else if paused {
                println!("VKBD clipboard ignored= paused chars={chars}");
            }
        }
        ClipboardEvent::Error(message) => {
            let mut s = state.borrow_mut();
            println!("VKBD clipboard error=\"{}\"", escape(&message));
            s.clipboard_status = Some(message);
            if s.page() == Page::Clipboard {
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

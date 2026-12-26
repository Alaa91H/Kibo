//! Dynamic key rows, key-click handling and test geometry reports.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4 as gtk;
use gtk4::Button;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use kibo_core::keys::display_label;
use kibo_platform::inject::{ControlKey, InjectAction, InjectDone};

use crate::app::{KeyKind, KeyWidget, KeyboardApp, Page, codepoints, escape};

/// Create the key buttons for the current layout, replacing the old rows.
pub(crate) fn rebuild_rows(state: &Rc<RefCell<KeyboardApp>>) {
    let (rows_box, specs, shift_latched) = {
        let st = state.borrow();
        (st.rows_box.clone(), st.key_specs(), st.shift_latched)
    };
    while let Some(child) = rows_box.first_child() {
        rows_box.remove(&child);
    }

    let mut widgets = Vec::new();
    for (row_index, row) in specs.into_iter().enumerate() {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        row_box.set_halign(gtk::Align::Center);
        for (col_index, spec) in row.into_iter().enumerate() {
            let button = Button::with_label(&spec.label);
            button.set_focus_on_click(false);
            button.set_can_focus(false);
            button.add_css_class("kibo-key");
            match &spec.kind {
                KeyKind::Shift => {
                    if shift_latched {
                        button.add_css_class("kibo-key-active");
                    }
                    button.set_size_request(52, 44);
                }
                KeyKind::Control(ControlKey::Backspace) | KeyKind::Control(ControlKey::Delete) => {
                    button.set_size_request(56, 44)
                }
                KeyKind::Control(
                    ControlKey::Home | ControlKey::End | ControlKey::PageUp | ControlKey::PageDown,
                ) => button.set_size_request(62, 44),
                KeyKind::Control(ControlKey::Enter) => button.set_size_request(64, 44),
                KeyKind::Control(_) | KeyKind::Language(_) | KeyKind::LanguageAuto => {
                    button.set_size_request(52, 44)
                }
                KeyKind::Text(text) if text == " " => button.set_size_request(200, 44),
                KeyKind::Text(_) => {}
            }
            let click_state = Rc::clone(state);
            let kind = spec.kind.clone();
            button.connect_clicked(move |_| on_key_clicked(&click_state, &kind));
            row_box.append(&button);
            widgets.push(KeyWidget {
                row: row_index,
                col: col_index,
                label: spec.label.clone(),
                button,
            });
        }
        rows_box.append(&row_box);
    }

    {
        let mut st = state.borrow_mut();
        st.key_widgets = widgets;
        let short = st.layout.id().short_label();
        let tooltip = st.strings.switch_layout;
        st.lang_button.set_label(&format!("{short} ⇄"));
        st.lang_button.set_tooltip_text(Some(tooltip));
        let mode_label = if st.page == Page::Symbols {
            "abc"
        } else {
            "123"
        };
        st.mode_button.set_label(mode_label);
        for (button, active) in [
            (&st.mode_button, st.page == Page::Symbols),
            (&st.emoji_button, st.page == Page::Emoji),
            (&st.clip_button, st.page == Page::Clipboard),
        ] {
            if active {
                button.add_css_class("kibo-chip-active");
            } else {
                button.remove_css_class("kibo-chip-active");
            }
        }
        let hide_label = st.strings.hide;
        let hide_tooltip = st.strings.hide_tooltip;
        st.hide_button.set_label(hide_label);
        st.hide_button.set_tooltip_text(Some(hide_tooltip));
        crate::assist::refresh(&mut st);
    }
    schedule_geometry(state);
}

pub(crate) fn request_rebuild(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::idle_add_local_once(move || rebuild_rows(&st));
}

/// What to log and update when one queued injection finishes (in order).
pub(crate) enum InjectionTag {
    Key {
        label: String,
        text: String,
    },
    Control(ControlKey),
    Suggestion {
        completed: String,
        chars: usize,
    },
    Translation {
        provider: String,
        source: String,
        target: String,
        chars: usize,
    },
}

/// Queue an injection action on the worker thread. The tracker and suggestion
/// bar are updated by the callers immediately so the UI stays responsive; the
/// completion is logged here from the GTK main loop when the worker reports it.
pub(crate) fn queue_injection(st: &mut KeyboardApp, tag: InjectionTag, action: InjectAction) {
    let id = st.injection_seq;
    st.injection_seq = st.injection_seq.wrapping_add(1);
    match st.injector.send(id, action) {
        Ok(()) => {
            st.injection_tags.insert(id, tag);
        }
        Err(err) => finish_injection(st, tag, Err(err)),
    }
}

pub(crate) fn spawn_injection_poller(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(5), move || {
        let events: Vec<InjectDone> = {
            let s = st.borrow();
            let mut events = Vec::new();
            while let Ok(event) = s.injection_rx.try_recv() {
                events.push(event);
            }
            events
        };
        for event in events {
            let mut s = st.borrow_mut();
            if let Some(tag) = s.injection_tags.remove(&event.id) {
                finish_injection(&mut s, tag, event.result);
            }
        }
        ControlFlow::Continue
    });
}

/// True for the error of an action stopped by `hide` or `quit`: the log line
/// stays, but the status line must not show a failure for a user cancel.
fn is_cancel(err: &str) -> bool {
    err == "cancelled"
}

fn finish_injection(st: &mut KeyboardApp, tag: InjectionTag, result: Result<(), String>) {
    match tag {
        InjectionTag::Key { label, text } => match result {
            Ok(()) => st.emit(&format!(
                "KIBO key label=\"{}\" text=\"{}\" codepoints={} injected=true",
                escape(&label),
                escape(&text),
                codepoints(&text)
            )),
            Err(err) => {
                st.emit(&format!(
                    "KIBO key label=\"{}\" injected=false error=\"{}\"",
                    escape(&label),
                    escape(&err)
                ));
                st.tracker.on_break();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{} ({label}): {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Control(key) => match result {
            Ok(()) => st.emit(&format!("KIBO key control={} injected=true", key.name())),
            Err(err) => {
                st.emit(&format!(
                    "KIBO key control={} injected=false error=\"{}\"",
                    key.name(),
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!("{} ({}): {err}", st.strings.injection_failed, key.name());
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Suggestion { completed, chars } => match result {
            Ok(()) => st.emit(&format!(
                "KIBO suggest accept word=\"{}\" chars={chars} inserted=true",
                escape(&completed)
            )),
            Err(err) => {
                st.emit(&format!(
                    "KIBO suggest accept word=\"{}\" inserted=false error=\"{}\"",
                    escape(&completed),
                    escape(&err)
                ));
                st.tracker.on_break();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Translation {
            provider,
            source,
            target,
            chars,
        } => match result {
            Ok(()) => {
                st.set_status("");
                st.emit(&format!(
                    "KIBO translate provider={provider} source={source} target={target} chars={chars} inserted=true"
                ));
            }
            Err(err) => {
                st.emit(&format!(
                    "KIBO translate provider={provider} source={source} target={target} chars={chars} inserted=false error=\"{}\"",
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
    }
}

/// Fixed digits rule (ADR-0015): every `KeyKind::Text` source (layout keys,
/// clipboard entries, emoji and future long-press alternates) passes through
/// `clean_key_text` before it is shown, tracked or injected.
pub(crate) fn clean_key_text(raw: &str) -> String {
    kibo_core::digits::latin_digits(raw)
}

fn on_key_clicked(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    // Shift belongs to the key rows even while the translation panel is open,
    // so shifted characters (uppercase, Arabic hamza forms) work in the panel.
    if matches!(kind, KeyKind::Shift) {
        let latched = {
            let mut st = state.borrow_mut();
            st.shift_latched = !st.shift_latched;
            st.shift_latched
        };
        println!("KIBO key shift latched={}", if latched { 1 } else { 0 });
        request_rebuild(state);
        return;
    }
    if crate::translator::handle_key(state, kind) {
        return;
    }
    match kind {
        KeyKind::Shift => {}
        KeyKind::Text(raw) => {
            // Fixed digits rule (ADR-0015): keys never type Arabic digits.
            let text = clean_key_text(raw);
            let was_shift = {
                let mut st = state.borrow_mut();
                let label = display_label(&text);
                st.tracker.on_text(&text);
                crate::assist::refresh(&mut st);
                let was_shift = st.shift_latched;
                if was_shift {
                    st.shift_latched = false;
                }
                queue_injection(
                    &mut st,
                    InjectionTag::Key {
                        label,
                        text: text.clone(),
                    },
                    InjectAction::TypeText(text.clone()),
                );
                was_shift
            };
            if was_shift {
                request_rebuild(state);
            }
        }
        KeyKind::Language(code) => {
            if state.borrow().language_pick_source {
                crate::translator::set_source(state, code);
            } else {
                crate::translator::set_target(state, code);
            }
        }
        KeyKind::LanguageAuto => crate::translator::set_source_auto(state),
        KeyKind::Control(key) => {
            let key = *key;
            let mut st = state.borrow_mut();
            match key {
                ControlKey::Backspace => st.tracker.on_backspace(),
                _ => st.tracker.on_break(),
            }
            crate::assist::refresh(&mut st);
            queue_injection(
                &mut st,
                InjectionTag::Control(key),
                InjectAction::TapControl(key),
            );
        }
    }
}

fn schedule_geometry(state: &Rc<RefCell<KeyboardApp>>) {
    if !state.borrow().test_io {
        return;
    }
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(150), move || {
        emit_geometry(&st, 0, None)
    });
}

/// Snapshot of the allocated key geometry, or `None` while the layout is not
/// settled. Right after a rebuild the new buttons can still have stub
/// allocations (two rows at the same point) or the window may not have grown
/// yet, which would log wrong click points.
fn geometry_snapshot(st: &KeyboardApp) -> Option<String> {
    if st.window.width() < 2 || st.window.height() < 2 || st.key_widgets.is_empty() {
        return None;
    }
    let width = f32::from(u16::try_from(st.window.width()).unwrap_or(u16::MAX));
    let height = f32::from(u16::try_from(st.window.height()).unwrap_or(u16::MAX));
    let mut snapshot = format!("{}x{}", st.window.width(), st.window.height());
    let mut centers: Vec<(i32, i32)> = Vec::new();
    for key in &st.key_widgets {
        let bounds = key.button.compute_bounds(&st.window)?;
        if bounds.width() < 4.0
            || bounds.height() < 4.0
            || bounds.x() < -1.0
            || bounds.y() < -1.0
            || bounds.x() + bounds.width() > width + 1.0
            || bounds.y() + bounds.height() > height + 1.0
        {
            return None;
        }
        let cx = (bounds.x() + bounds.width() / 2.0).round() as i32;
        let cy = (bounds.y() + bounds.height() / 2.0).round() as i32;
        if centers.contains(&(cx, cy)) {
            return None;
        }
        centers.push((cx, cy));
        snapshot.push_str(&format!(";{}:{}:{cx},{cy}", key.row, key.col));
    }
    Some(snapshot)
}

fn emit_geometry(state: &Rc<RefCell<KeyboardApp>>, attempt: u32, previous: Option<String>) {
    let snapshot = {
        let st = state.borrow();
        if st.test_io {
            geometry_snapshot(&st)
        } else {
            None
        }
    };
    // Emit only after two consecutive checks see the same valid layout.
    if snapshot.is_none() || snapshot != previous {
        if attempt < 40 {
            let st = Rc::clone(state);
            glib::timeout_add_local_once(Duration::from_millis(100), move || {
                emit_geometry(&st, attempt + 1, snapshot);
            });
        }
        return;
    }
    let st = state.borrow();
    let window = &st.window;
    let mut lines = Vec::new();
    lines.push(format!(
        "KIBO keys_begin layout={} layout_name=\"{}\" shift={} size={}x{}",
        st.layout.id().name,
        escape(&st.layout_name),
        if st.shift_latched { 1 } else { 0 },
        window.width(),
        window.height()
    ));
    lines.push(format!("KIBO page name={}", st.page.name()));
    for key in &st.key_widgets {
        if let Some(bounds) = key.button.compute_bounds(window) {
            let x = bounds.x() + bounds.width() / 2.0;
            let y = bounds.y() + bounds.height() / 2.0;
            lines.push(format!(
                "KIBO key_geom row={} col={} label=\"{}\" x={:.0} y={:.0}",
                key.row,
                key.col,
                escape(&key.label),
                x,
                y
            ));
        }
    }
    let mut extra = Vec::new();
    let mut buttons: Vec<(&str, &Button)> = vec![
        ("mode", &st.mode_button),
        ("emoji", &st.emoji_button),
        ("clip", &st.clip_button),
        ("tr", &st.translate_button),
        ("lang", &st.lang_button),
    ];
    if st.translator_open {
        buttons.push(("tr_target", &st.translate_target));
        buttons.push(("tr_source", &st.translate_source));
        buttons.push(("tr_swap", &st.translate_swap));
        buttons.push(("tr_run", &st.translate_run));
        buttons.push(("tr_close", &st.translate_close));
    }
    for (name, button) in buttons {
        if let Some(bounds) = button.compute_bounds(window) {
            extra.push(format!(
                "KIBO button name={name} x={:.0} y={:.0}",
                bounds.x() + bounds.width() / 2.0,
                bounds.y() + bounds.height() / 2.0
            ));
        }
    }
    for (index, button) in st.suggest_buttons.iter().enumerate() {
        if let Some(bounds) = button.compute_bounds(window) {
            extra.push(format!(
                "KIBO button name=sugg{index} x={:.0} y={:.0}",
                bounds.x() + bounds.width() / 2.0,
                bounds.y() + bounds.height() / 2.0
            ));
        }
    }
    if let Some(bounds) = st.grip.compute_bounds(window) {
        extra.push(format!(
            "KIBO button name=grip x={:.0} y={:.0}",
            bounds.x() + bounds.width() / 2.0,
            bounds.y() + bounds.height() / 2.0
        ));
    }
    lines.extend(extra);
    lines.push("KIBO keys_end".into());
    for line in lines {
        st.emit(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_and_paste_text_converts_arabic_digits() {
        assert_eq!(clean_key_text("١٢٣"), "123");
        assert_eq!(clean_key_text("٤٥٦"), "456");
        assert_eq!(clean_key_text("مرحبا ٧"), "مرحبا 7");
        assert_eq!(clean_key_text("abc"), "abc");
    }

    #[test]
    fn status_errors_ignore_user_cancelled_actions() {
        assert!(is_cancel("cancelled"));
        assert!(!is_cancel("key injection thread is not running"));
        assert!(!is_cancel("cancelled by something else"));
    }
}

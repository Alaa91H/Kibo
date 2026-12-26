//! Dynamic key rows, key-click handling and test geometry reports.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4 as gtk;
use gtk4::Button;
use gtk4::glib;
use gtk4::prelude::*;
use kibo_core::keys::display_label;
use kibo_platform::inject::ControlKey;

use kibo_platform::inject::Injector;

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

fn request_rebuild(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::idle_add_local_once(move || rebuild_rows(&st));
}

/// Type text into the focused app. Line breaks become Enter key events and tabs
/// become spaces, because control characters are not sent as text.
pub(crate) fn inject_text(injector: &mut Injector, text: &str) -> anyhow::Result<()> {
    let normalized = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', " ");
    let mut lines = normalized.split('\n');
    if let Some(first) = lines.next() {
        injector.type_text(first)?;
    }
    for line in lines {
        injector.tap_control(ControlKey::Enter)?;
        injector.type_text(line)?;
    }
    Ok(())
}

fn on_key_clicked(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    if crate::translator::handle_key(state, kind) {
        return;
    }
    match kind {
        KeyKind::Shift => {
            let latched = {
                let mut st = state.borrow_mut();
                st.shift_latched = !st.shift_latched;
                st.shift_latched
            };
            println!("KIBO key shift latched={}", if latched { 1 } else { 0 });
            request_rebuild(state);
        }
        KeyKind::Text(text) => {
            let (error, was_shift, label) = {
                let mut st = state.borrow_mut();
                let label = display_label(text);
                let result = inject_text(&mut st.injector, text);
                match &result {
                    Ok(()) => st.emit(&format!(
                        "KIBO key label=\"{}\" text=\"{}\" codepoints={} injected=true",
                        escape(&label),
                        escape(text),
                        codepoints(text)
                    )),
                    Err(err) => st.emit(&format!(
                        "KIBO key label=\"{}\" injected=false error=\"{}\"",
                        escape(&label),
                        escape(&format!("{err:#}"))
                    )),
                }
                if result.is_ok() {
                    st.tracker.on_text(text);
                    crate::assist::refresh(&mut st);
                }
                let was_shift = st.shift_latched;
                if was_shift {
                    st.shift_latched = false;
                }
                (result.err().map(|e| format!("{e:#}")), was_shift, label)
            };
            if was_shift {
                request_rebuild(state);
            }
            if let Some(err) = error {
                let msg = format!(
                    "{} ({label}): {err}",
                    state.borrow().strings.injection_failed
                );
                state.borrow_mut().set_status(&msg);
            }
        }
        KeyKind::Language(code) => {
            if state.borrow().language_pick_source {
                crate::translator::set_source(state, code);
            } else {
                crate::translator::set_target(state, code);
            }
        }
        KeyKind::LanguageAuto => crate::translator::set_source(state, "auto"),
        KeyKind::Control(key) => {
            let key = *key;
            let mut st = state.borrow_mut();
            let name = key.name();
            match st.injector.tap_control(key) {
                Ok(()) => {
                    match key {
                        ControlKey::Backspace => st.tracker.on_backspace(),
                        _ => st.tracker.on_break(),
                    }
                    crate::assist::refresh(&mut st);
                    st.emit(&format!("KIBO key control={name} injected=true"));
                }
                Err(err) => {
                    st.emit(&format!(
                        "KIBO key control={name} injected=false error=\"{}\"",
                        escape(&format!("{err:#}"))
                    ));
                    let msg = format!("{} ({name}): {err:#}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        }
    }
}

fn schedule_geometry(state: &Rc<RefCell<KeyboardApp>>) {
    if !state.borrow().test_io {
        return;
    }
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(150), move || emit_geometry(&st, 0));
}

fn emit_geometry(state: &Rc<RefCell<KeyboardApp>>, attempt: u32) {
    let ready = {
        let st = state.borrow();
        st.test_io && st.window.width() > 1 && st.window.height() > 1 && !st.key_widgets.is_empty()
    };
    if !ready {
        if attempt < 30 {
            let st = Rc::clone(state);
            glib::timeout_add_local_once(Duration::from_millis(100), move || {
                emit_geometry(&st, attempt + 1);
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

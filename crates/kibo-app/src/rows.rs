//! Dynamic key rows, key-click handling and test geometry reports.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4 as gtk;
use gtk4::Button;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use kibo_core::history::summarize;
use kibo_core::keys::display_label;
use kibo_platform::inject::{ControlKey, InjectAction, InjectDone, Modifier};

use crate::app::{AutocorrectUndo, KeyKind, KeyWidget, KeyboardApp, Page, codepoints, escape};

/// Hold time before a held key starts repeating (space, Backspace, Delete,
/// arrows only; alternates use the configured long-press delay instead).
const REPEAT_DELAY_MS: u64 = 450;
/// Interval between repeated key taps.
const REPEAT_INTERVAL_MS: u64 = 70;

fn is_repeatable(kind: &KeyKind) -> bool {
    matches!(kind, KeyKind::Text(text) if text == " ")
        || matches!(
            kind,
            KeyKind::Control(
                ControlKey::Backspace
                    | ControlKey::Delete
                    | ControlKey::Left
                    | ControlKey::Right
                    | ControlKey::Up
                    | ControlKey::Down
            )
        )
}

/// Create the key buttons for the current layout, replacing the old rows.
pub(crate) fn rebuild_rows(state: &Rc<RefCell<KeyboardApp>>) {
    let (
        rows_box,
        specs,
        shift_active,
        alternates,
        long_press,
        delay_ms,
        key_height,
        key_spacing,
        clipboard_paused,
    ) = {
        let st = state.borrow();
        (
            st.rows_box.clone(),
            st.key_specs(),
            st.shift_active(),
            crate::specs::alternate_map(&st),
            st.config.long_press.enabled,
            st.config.long_press.delay_ms,
            st.config.keyboard.key_height as i32,
            st.config.keyboard.key_spacing as i32,
            st.clip_store.paused,
        )
    };
    rows_box.set_spacing(key_spacing);
    while let Some(child) = rows_box.first_child() {
        rows_box.remove(&child);
    }
    let modifier_states: [u8; 4] = {
        let st = state.borrow();
        [
            st.modifier_state(Modifier::Ctrl),
            st.modifier_state(Modifier::Alt),
            st.modifier_state(Modifier::Shift),
            st.modifier_state(Modifier::Super),
        ]
    };
    let (edit_select, edit_terminal, page) = {
        let st = state.borrow();
        (st.edit_select_mode, st.edit_terminal_mode, st.page)
    };
    let is_clipboard_page = page == Page::Clipboard;

    let mut widgets = Vec::new();
    for (row_index, row) in specs.into_iter().enumerate() {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
        row_box.set_halign(gtk::Align::Center);
        for (col_index, spec) in row.into_iter().enumerate() {
            let button = Button::with_label(&spec.label);
            button.set_focus_on_click(false);
            button.set_can_focus(false);
            button.add_css_class("kibo-key");
            if is_clipboard_page
                && let KeyKind::Text(text) = &spec.kind
                && kibo_core::clipboard_detect::detect(text).kind
                    == kibo_core::clipboard_detect::ClipKind::Otp
            {
                button.add_css_class("kibo-key-otp");
            }
            match &spec.kind {
                KeyKind::Shift => {
                    if shift_active {
                        button.add_css_class("kibo-key-active");
                    }
                    button.set_size_request(52, key_height);
                }
                KeyKind::Modifier(modifier) => {
                    let state_code = match modifier {
                        Modifier::Ctrl => modifier_states[0],
                        Modifier::Alt => modifier_states[1],
                        Modifier::Super => modifier_states[3],
                        Modifier::Shift => modifier_states[2],
                    };
                    if state_code == 1 {
                        button.add_css_class("kibo-mod-active");
                    } else if state_code == 2 {
                        button.add_css_class("kibo-key-active");
                    }
                    button.set_size_request(58, key_height);
                }
                KeyKind::Control(ControlKey::Backspace) | KeyKind::Control(ControlKey::Delete) => {
                    button.set_size_request(56, key_height)
                }
                KeyKind::Control(
                    ControlKey::Home | ControlKey::End | ControlKey::PageUp | ControlKey::PageDown,
                ) => button.set_size_request(62, key_height),
                KeyKind::Control(ControlKey::Enter) => button.set_size_request(64, key_height),
                KeyKind::Control(
                    ControlKey::F1
                    | ControlKey::F2
                    | ControlKey::F3
                    | ControlKey::F4
                    | ControlKey::F5
                    | ControlKey::F6
                    | ControlKey::F7
                    | ControlKey::F8
                    | ControlKey::F9
                    | ControlKey::F10
                    | ControlKey::F11
                    | ControlKey::F12,
                ) => button.set_size_request(62, key_height),
                KeyKind::EditSelect | KeyKind::EditTerminal | KeyKind::EditPaste => {
                    let active = (matches!(spec.kind, KeyKind::EditSelect) && edit_select)
                        || (matches!(spec.kind, KeyKind::EditTerminal) && edit_terminal);
                    if active {
                        button.add_css_class("kibo-chip-active");
                    }
                    button.set_size_request(64, key_height);
                }
                KeyKind::Chord { .. } => button.set_size_request(58, key_height),
                KeyKind::Control(_) | KeyKind::Language(_) | KeyKind::LanguageAuto => {
                    button.set_size_request(52, key_height)
                }
                KeyKind::ClipPause => {
                    if clipboard_paused {
                        button.add_css_class("kibo-key-active");
                    }
                    button.set_size_request(130, key_height)
                }
                KeyKind::ClipPausedBanner => {
                    button.add_css_class("kibo-key-paused");
                    button.set_size_request(320, key_height)
                }
                KeyKind::ClipClear | KeyKind::ClipManage => {
                    button.set_size_request(130, key_height)
                }
                KeyKind::ClipFilter => button.set_size_request(116, key_height),
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { .. }) => {
                    button.set_size_request(78, key_height);
                    if let Some(label) = button
                        .child()
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                    {
                        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        label.set_max_width_chars(8);
                    }
                }
                KeyKind::Emoji(
                    crate::emoji_ui::EmojiAction::Prev | crate::emoji_ui::EmojiAction::Next,
                ) => button.set_size_request(52, key_height),
                KeyKind::Emoji(_) => button.set_size_request(84, key_height),
                KeyKind::Text(text) if text == " " => button.set_size_request(200, key_height),
                KeyKind::Text(_) => {}
            }
            let alternates_for_key: Vec<String> = if long_press {
                alternates.get(&spec.label).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            if is_clipboard_page
                && long_press
                && let KeyKind::Text(text) = &spec.kind
            {
                attach_clip_entry(&button, state, text.clone(), delay_ms);
            } else if !alternates_for_key.is_empty() {
                attach_alternates(
                    &button,
                    state,
                    &spec.kind,
                    &spec.label,
                    &alternates_for_key,
                    delay_ms,
                );
            } else if is_repeatable(&spec.kind) {
                attach_repeat(&button, state, &spec.kind);
            } else {
                let click_state = Rc::clone(state);
                let kind = spec.kind.clone();
                button.connect_clicked(move |_| on_key_clicked(&click_state, &kind));
            }
            // Small corner hint marks the first alternate.
            let hint = alternates_for_key.first().cloned();
            if let Some(hint_text) = &hint {
                let overlay = gtk::Overlay::new();
                overlay.set_child(Some(&button));
                let label = gtk::Label::new(Some(hint_text));
                label.add_css_class("kibo-alt-hint");
                label.set_halign(gtk::Align::End);
                label.set_valign(gtk::Align::Start);
                label.set_can_target(false);
                overlay.add_overlay(&label);
                row_box.append(&overlay);
            } else {
                row_box.append(&button);
            }
            widgets.push(KeyWidget {
                row: row_index,
                col: col_index,
                label: spec.label.clone(),
                hint,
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
            (&st.fn_button, st.page == Page::Function),
            (&st.edit_button, st.page == Page::Edit),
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

/// Hold a key with alternates: after the configured delay show the bubble and
/// treat the release as "choose an alternate", not as a normal key press. A
/// short click still sends the base key. Never takes focus.
fn attach_alternates(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    label: &str,
    options: &[String],
    delay_ms: u32,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    // Capture phase so the button's own click gesture cannot swallow the
    // press/release pair; the key action is sent from `released` instead.
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let label = label.to_string();
        let options = options.to_vec();
        let delay = Duration::from_millis(u64::from(delay_ms));
        press.connect_pressed(move |_, _, _, _| {
            fired.set(false);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let st = Rc::clone(&st);
            let label = label.clone();
            let options = options.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                fired_later.set(true);
                show_bubble(&st, &label, &options);
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = kind.clone();
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            if !fired.replace(false) {
                on_key_clicked(&st, &kind);
            }
        });
    }
    button.add_controller(press);
}

/// Clipboard entries: a short click types the text; holding opens a small
/// action bubble with Pin/Unpin and Delete. Both actions save the store.
fn attach_clip_entry(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    text: String,
    delay_ms: u32,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let text = text.clone();
        let delay = Duration::from_millis(u64::from(delay_ms.max(300)));
        press.connect_pressed(move |_, _, _, _| {
            fired.set(false);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let st = Rc::clone(&st);
            let text = text.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                fired_later.set(true);
                show_clip_bubble(&st, &text);
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = KeyKind::Text(text);
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            if !fired.replace(false) {
                on_key_clicked(&st, &kind);
            }
        });
    }
    button.add_controller(press);
}

/// Save the clipboard store after a page action; on failure show and log it.
pub(crate) fn save_clipboard(state: &Rc<RefCell<KeyboardApp>>) -> bool {
    let mut st = state.borrow_mut();
    let Some(path) = kibo_core::clipboard_store::clipboard_path() else {
        let msg = st.strings.clip_store_failed.to_string();
        st.set_status(&msg);
        st.emit("KIBO clipboard save_failed error=\"no data directory\"");
        return false;
    };
    match st.clip_store.save(&path) {
        Ok(()) => true,
        Err(err) => {
            let msg = format!("{}: {err:#}", st.strings.clip_store_failed);
            st.set_status(&msg);
            st.emit(&format!(
                "KIBO clipboard save_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Reload the store from disk before a page action so changes made by
/// `kibo clipboard ...` while the page was open are kept.
fn reload_clipboard(state: &Rc<RefCell<KeyboardApp>>) {
    if let Some(path) = kibo_core::clipboard_store::clipboard_path() {
        state.borrow_mut().clip_store.reload_keep_session(&path);
    }
}

fn show_clip_bubble(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    reload_clipboard(state);
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    let (pinned, pin_label, delete_label, chars) = {
        let st = state.borrow();
        let pin_label = if st.clip_store.is_pinned(text) {
            st.strings.clip_unpin
        } else {
            st.strings.clip_pin
        };
        (
            st.clip_store.is_pinned(text),
            pin_label,
            st.strings.clip_delete,
            text.chars().count(),
        )
    };
    let mut buttons = Vec::new();
    for label in [pin_label, delete_label] {
        let button = Button::with_label(label);
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("kibo-key");
        button.add_css_class("kibo-alt");
        bubble.append(&button);
        buttons.push(button);
    }
    if let Some(pin_button) = buttons.first() {
        let st = Rc::clone(state);
        let text = text.to_string();
        pin_button.connect_clicked(move |_| {
            hide_bubble(&st);
            click_clip_pin_text(&st, &text);
        });
    }
    if let Some(delete_button) = buttons.get(1) {
        let st = Rc::clone(state);
        let text = text.to_string();
        delete_button.connect_clicked(move |_| {
            hide_bubble(&st);
            click_clip_delete(&st, &text);
        });
    }
    bubble.set_visible(true);
    {
        let mut st = state.borrow_mut();
        st.bubble_visible = true;
        st.bubble_key = summarize(text, 30);
        st.bubble_options = vec![pin_label.to_string(), delete_label.to_string()];
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "KIBO bubble kind=clipboard chars={chars} pinned={}",
            u8::from(pinned)
        ));
    }
    schedule_geometry(state);
}

/// Toggle the pin state of a clipboard entry and rebuild the page. A failed
/// save reverts the change so the page never shows state that is not on disk.
fn click_clip_pin_text(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    reload_clipboard(state);
    let (new_state, chars, entries) = {
        let mut st = state.borrow_mut();
        let Some(pinned) = st.clip_store.toggle_pin_text(text) else {
            return;
        };
        (pinned, text.chars().count(), st.clip_store.len())
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "KIBO clipboard pin pinned={} chars={chars} entries={entries}",
            u8::from(new_state)
        ));
    } else {
        state.borrow_mut().clip_store.toggle_pin_text(text);
    }
    request_rebuild(state);
}

/// Delete one clipboard entry and rebuild the page. A failed save puts the
/// item back at its old position.
fn click_clip_delete(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    reload_clipboard(state);
    let (chars, entries, index, removed) = {
        let mut st = state.borrow_mut();
        let Some(index) = st
            .clip_store
            .items
            .iter()
            .position(|item| item.text == text)
        else {
            return;
        };
        let Some(removed) = st.clip_store.delete(index) else {
            return;
        };
        (text.chars().count(), st.clip_store.len(), index, removed)
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "KIBO clipboard delete chars={chars} entries={entries}"
        ));
    } else {
        let mut st = state.borrow_mut();
        let at = index.min(st.clip_store.items.len());
        st.clip_store.items.insert(at, removed);
    }
    request_rebuild(state);
}

fn click_clip_filter(state: &Rc<RefCell<KeyboardApp>>) {
    use kibo_core::clipboard_detect::{ClipFilter, filter_texts};
    reload_clipboard(state);
    let (filter, shown) = {
        let mut st = state.borrow_mut();
        st.clip_filter = match st.clip_filter {
            ClipFilter::All => ClipFilter::Text,
            ClipFilter::Text => ClipFilter::Links,
            ClipFilter::Links => ClipFilter::Otp,
            ClipFilter::Otp => ClipFilter::All,
        };
        let texts = st.clip_store.visible_texts(usize::MAX);
        let shown = filter_texts(&texts, st.clip_filter).len();
        (st.clip_filter, shown)
    };
    state.borrow().emit(&format!(
        "KIBO clipboard filter={} entries={shown}",
        filter.name()
    ));
    request_rebuild(state);
}

fn click_clip_pause(state: &Rc<RefCell<KeyboardApp>>) {
    reload_clipboard(state);
    let paused = {
        let mut st = state.borrow_mut();
        st.clip_store.paused = !st.clip_store.paused;
        st.clip_store.paused
    };
    if save_clipboard(state) {
        state
            .borrow()
            .emit(&format!("KIBO clipboard paused={}", u8::from(paused)));
    } else {
        // Keep the page label and the disk store in agreement.
        state.borrow_mut().clip_store.paused = !paused;
    }
    request_rebuild(state);
}

fn click_clip_clear(state: &Rc<RefCell<KeyboardApp>>) {
    reload_clipboard(state);
    let armed = {
        let mut st = state.borrow_mut();
        if !st.clip_store.items.iter().any(|item| !item.pinned) {
            return;
        }
        if !st.clip_clear_armed {
            st.clip_clear_armed = true;
            let msg = st.strings.clip_clear_confirm.to_string();
            st.set_status(&msg);
            true
        } else {
            st.clip_clear_armed = false;
            false
        }
    };
    if armed {
        return;
    }
    let (before, removed, entries) = {
        let mut st = state.borrow_mut();
        let before = st.clip_store.clone();
        let removed = st.clip_store.clear_unpinned();
        (before, removed, st.clip_store.len())
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "KIBO clipboard cleared_unpinned={removed} entries={entries}"
        ));
    } else {
        state.borrow_mut().clip_store = before;
    }
    request_rebuild(state);
}

/// Repeat a held key (space, Backspace, Delete and the arrows only). A short
/// click sends one key on release; holding repeats until release.
fn attach_repeat(button: &Button, state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let held = Rc::new(Cell::new(false));
    let repeated = Rc::new(Cell::new(false));
    let source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let held = Rc::clone(&held);
        let repeated = Rc::clone(&repeated);
        let source = Rc::clone(&source);
        let st = Rc::clone(state);
        let kind = kind.clone();
        press.connect_pressed(move |_, _, _, _| {
            held.set(true);
            repeated.set(false);
            let held = Rc::clone(&held);
            let repeated = Rc::clone(&repeated);
            let st = Rc::clone(&st);
            let kind = kind.clone();
            let mut next = Instant::now() + Duration::from_millis(REPEAT_DELAY_MS);
            let id = glib::timeout_add_local(Duration::from_millis(30), move || {
                if !held.get() {
                    return ControlFlow::Break;
                }
                if Instant::now() >= next {
                    repeated.set(true);
                    on_key_clicked(&st, &kind);
                    next = Instant::now() + Duration::from_millis(REPEAT_INTERVAL_MS);
                }
                ControlFlow::Continue
            });
            *source.borrow_mut() = Some(id);
        });
    }
    {
        let held = Rc::clone(&held);
        let repeated = Rc::clone(&repeated);
        let source = Rc::clone(&source);
        let st = Rc::clone(state);
        let kind = kind.clone();
        press.connect_released(move |_, _, _, _| {
            held.set(false);
            if let Some(id) = source.borrow_mut().take() {
                id.remove();
            }
            if !repeated.replace(false) {
                on_key_clicked(&st, &kind);
            }
        });
    }
    button.add_controller(press);
}

/// Show the alternate-symbol bubble inside the keyboard window.
pub(crate) fn show_bubble(state: &Rc<RefCell<KeyboardApp>>, label: &str, options: &[String]) {
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    let mut buttons = Vec::new();
    for option in options {
        let button = Button::with_label(&display_label(option));
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("kibo-key");
        button.add_css_class("kibo-alt");
        let option = option.clone();
        let st = Rc::clone(state);
        button.connect_clicked(move |_| {
            hide_bubble(&st);
            if !crate::emoji_ui::handle_query_text(&st, &option) {
                press_text(&st, &option);
            }
        });
        bubble.append(&button);
        buttons.push(button);
    }
    bubble.set_visible(true);
    {
        let mut st = state.borrow_mut();
        st.bubble_visible = true;
        st.bubble_key = label.to_string();
        st.bubble_options = options.to_vec();
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "KIBO bubble key=\"{}\" options=\"{}\"",
            escape(label),
            escape(&options.join("|"))
        ));
    }
    schedule_geometry(state);
}

/// Hide the alternate-symbol bubble and forget its options.
pub(crate) fn hide_bubble(state: &Rc<RefCell<KeyboardApp>>) {
    let bubble = {
        let mut st = state.borrow_mut();
        if !st.bubble_visible && st.bubble_buttons.is_empty() {
            return;
        }
        st.bubble_visible = false;
        st.bubble_key.clear();
        st.bubble_options.clear();
        st.bubble_buttons.clear();
        st.bubble_box.clone()
    };
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    bubble.set_visible(false);
    schedule_geometry(state);
}

/// What to log and update when one queued injection finishes (in order).
pub(crate) enum InjectionTag {
    Key {
        label: String,
        text: String,
    },
    Control(ControlKey),
    Chord {
        mods: String,
        key: ControlKey,
    },
    Suggestion {
        completed: String,
        chars: usize,
    },
    Autocorrect {
        from: String,
        to: String,
        undo: bool,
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
                st.break_word();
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
        InjectionTag::Chord { mods, key } => match result {
            Ok(()) => st.emit(&format!(
                "KIBO key chord mods={mods} key={} injected=true",
                key.name()
            )),
            Err(err) => {
                st.emit(&format!(
                    "KIBO key chord mods={mods} key={} injected=false error=\"{}\"",
                    key.name(),
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!(
                        "{} ({} + {}): {err}",
                        st.strings.injection_failed,
                        mods,
                        key.name()
                    );
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Suggestion { completed, chars } => match result {
            Ok(()) => {
                if st.config.keyboard.learning {
                    let count = kibo_core::usage::record_accepted(&completed);
                    if count > 0 {
                        st.emit(&format!("KIBO usage recorded count={count}"));
                    }
                }
                st.emit(&format!(
                    "KIBO suggest accept word=\"{}\" chars={chars} inserted=true",
                    escape(&completed)
                ));
            }
            Err(err) => {
                st.emit(&format!(
                    "KIBO suggest accept word=\"{}\" inserted=false error=\"{}\"",
                    escape(&completed),
                    escape(&err)
                ));
                st.break_word();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Autocorrect { from, to, undo } => match result {
            Ok(()) => st.emit(&format!(
                "KIBO autocorrect from=\"{}\" to=\"{}\" undo={undo} inserted=true",
                escape(&from),
                escape(&to)
            )),
            Err(err) => {
                st.emit(&format!(
                    "KIBO autocorrect from=\"{}\" to=\"{}\" undo={undo} inserted=false error=\"{}\"",
                    escape(&from),
                    escape(&to),
                    escape(&err)
                ));
                st.autocorrect_undo = None;
                st.break_word();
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

pub(crate) fn mods_string(mods: &[Modifier]) -> String {
    mods.iter().map(|m| m.name()).collect::<Vec<_>>().join("+")
}

/// True for the single characters that trigger autocorrect: a space or a
/// sentence separator, which already ends the tracked word.
fn is_autocorrect_separator(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some(ch), None) if matches!(ch, ' ' | '.' | ',' | '!' | '?' | '،' | '؛' | ':' | ';')
    )
}

/// Type text through the normal path (tracker, suggestions, shift and
/// one-shot modifier reset, queued injection). With `keyboard.autocorrect`
/// on, a separator after a word with exactly one correction replaces the
/// word, types the correction and the separator, and remembers one undo.
fn remember_completed_word(st: &mut KeyboardApp, word: &str) {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return;
    }
    st.prev_word = std::mem::take(&mut st.last_word);
    st.last_word = trimmed.to_lowercase();
}

fn replace_typing_word(st: &mut KeyboardApp, old_chars: usize, replacement: &str) {
    st.typing_aid.remove_chars(old_chars);
    st.typing_aid.on_text(replacement);
}

pub(crate) fn press_text(state: &Rc<RefCell<KeyboardApp>>, raw: &str) {
    // Fixed digits rule (ADR-0015): keys never type Arabic digits.
    let text = clean_key_text(raw);
    let had_latched = {
        let mut st = state.borrow_mut();
        st.autocorrect_undo = None;
        let had_latched = st.shift_latched;
        let mut applied = false;
        let separator = is_autocorrect_separator(&text);
        let typed = st.tracker.word().to_string();
        let typed_chars = typed.chars().count();
        // KBoard port K2: a second space after a word replaces the first
        // space with a period and a space.
        if st.config.typing.double_space_period
            && kibo_core::typing::is_double_space(&st.typing_aid, &text)
        {
            st.tracker.on_text(kibo_core::typing::DOUBLE_SPACE_TEXT);
            st.typing_aid.on_backspace();
            st.typing_aid.on_text(kibo_core::typing::DOUBLE_SPACE_TEXT);
            st.typing_aid.mark_auto_space();
            st.last_word.clear();
            st.prev_word.clear();
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            st.emit("KIBO typing double_space=true");
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label: ". ".to_string(),
                    text: ". ".to_string(),
                },
                InjectAction::Replace {
                    backspaces: 1,
                    text: kibo_core::typing::DOUBLE_SPACE_TEXT.to_string(),
                },
            );
            applied = true;
        }
        // KBoard port K2: smart punctuation spacing removes a stray space
        // before punctuation and keeps one space after the mark.
        if !applied
            && st.config.typing.punctuation_spacing
            && let Some(replacement) = kibo_core::typing::punctuation_spacing(&st.typing_aid, &text)
        {
            st.typing_aid.on_backspace();
            st.typing_aid.on_text(&replacement);
            st.typing_aid.mark_auto_space();
            st.tracker.on_text(&replacement);
            st.last_word.clear();
            st.prev_word.clear();
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            st.emit("KIBO typing punctuation_spacing=true");
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label: display_label(&replacement),
                    text: replacement.clone(),
                },
                InjectAction::Replace {
                    backspaces: 1,
                    text: replacement,
                },
            );
            applied = true;
        }
        if separator && !applied {
            if st.config.keyboard.autocorrect
                && let Some(corrected) = kibo_core::autocorrect::correction_for(&typed)
            {
                let backspaces = st.tracker.raw_len();
                st.tracker.replace_with(&corrected);
                st.tracker.on_text(&text);
                replace_typing_word(&mut st, typed_chars, &format!("{corrected}{text}"));
                if text == " " {
                    remember_completed_word(&mut st, &corrected);
                } else {
                    st.last_word.clear();
                    st.prev_word.clear();
                }
                crate::assist::refresh(&mut st);
                st.autocorrect_undo = Some(AutocorrectUndo {
                    corrected: corrected.clone(),
                    original: typed.clone(),
                    created: Instant::now(),
                });
                st.clear_oneshot_modifiers();
                queue_injection(
                    &mut st,
                    InjectionTag::Autocorrect {
                        from: typed,
                        to: corrected.clone(),
                        undo: false,
                    },
                    InjectAction::Replace {
                        backspaces,
                        text: format!("{corrected}{text}"),
                    },
                );
                applied = true;
            } else if st.config.keyboard.autocorrect
                && st.config.typing.nearby_correction
                && let Some(corrected) = kibo_core::typing::nearby_correction(&typed)
            {
                let backspaces = st.tracker.raw_len();
                st.tracker.replace_with(&corrected);
                st.tracker.on_text(&text);
                replace_typing_word(&mut st, typed_chars, &format!("{corrected}{text}"));
                if text == " " {
                    remember_completed_word(&mut st, &corrected);
                } else {
                    st.last_word.clear();
                    st.prev_word.clear();
                }
                crate::assist::refresh(&mut st);
                st.autocorrect_undo = Some(AutocorrectUndo {
                    corrected: corrected.clone(),
                    original: typed.clone(),
                    created: Instant::now(),
                });
                st.clear_oneshot_modifiers();
                queue_injection(
                    &mut st,
                    InjectionTag::Autocorrect {
                        from: typed,
                        to: corrected.clone(),
                        undo: false,
                    },
                    InjectAction::Replace {
                        backspaces,
                        text: format!("{corrected}{text}"),
                    },
                );
                applied = true;
            } else if st.config.typing.shortcuts
                && let Some(expanded) = kibo_core::typing::shortcut_for(&typed)
            {
                let backspaces = st.tracker.raw_len();
                st.tracker.replace_with(&expanded);
                st.tracker.on_text(&text);
                replace_typing_word(&mut st, typed_chars, &format!("{expanded}{text}"));
                if text == " " {
                    remember_completed_word(&mut st, &expanded);
                } else {
                    st.last_word.clear();
                    st.prev_word.clear();
                }
                crate::assist::refresh(&mut st);
                st.autocorrect_undo = Some(AutocorrectUndo {
                    corrected: expanded.clone(),
                    original: typed.clone(),
                    created: Instant::now(),
                });
                st.clear_oneshot_modifiers();
                st.emit(&format!(
                    "KIBO shortcut from=\"{}\" to=\"{}\" inserted=true",
                    escape(&typed),
                    escape(&expanded)
                ));
                queue_injection(
                    &mut st,
                    InjectionTag::Autocorrect {
                        from: typed,
                        to: expanded.clone(),
                        undo: false,
                    },
                    InjectAction::Replace {
                        backspaces,
                        text: format!("{expanded}{text}"),
                    },
                );
                applied = true;
            } else if text == " " {
                if !typed.is_empty() {
                    remember_completed_word(&mut st, &typed);
                }
            } else {
                st.last_word.clear();
                st.prev_word.clear();
            }
        }
        if !applied {
            // KBoard port K2: opt-in capitalization at the start of a sentence.
            let typed_text = kibo_core::typing::apply_sentence_case(
                &st.typing_aid,
                st.config.typing.capitalize_sentences,
                &text,
            );
            let label = display_label(&typed_text);
            st.tracker.on_text(&typed_text);
            st.typing_aid.on_text(&typed_text);
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label,
                    text: typed_text.clone(),
                },
                InjectAction::TypeText(typed_text),
            );
        }
        had_latched
    };
    if had_latched {
        request_rebuild(state);
    }
}

fn toggle_modifier(state: &Rc<RefCell<KeyboardApp>>, modifier: Modifier) {
    let code = {
        let mut st = state.borrow_mut();
        let Some(slot) = KeyboardApp::mod_slot(modifier) else {
            return;
        };
        if st.mod_locked[slot] {
            st.mod_locked[slot] = false;
            st.mod_once[slot] = false;
            0
        } else if st.mod_once[slot] {
            st.mod_once[slot] = false;
            st.mod_locked[slot] = true;
            2
        } else {
            st.mod_once[slot] = true;
            1
        }
    };
    let name = match code {
        1 => "once",
        2 => "locked",
        _ => "off",
    };
    state.borrow().emit(&format!(
        "KIBO key modifier name={} state={name}",
        modifier.name()
    ));
    request_rebuild(state);
}

/// Time window for two Shift taps to become Caps Lock (KBoard port Phase K0).
const SHIFT_DOUBLE_TAP: Duration = Duration::from_millis(400);

/// What a Shift tap does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShiftTransition {
    /// Caps Lock was on: turn every Shift state off.
    Unlock,
    /// Second tap within [`SHIFT_DOUBLE_TAP`]: lock Caps Lock.
    Lock,
    /// Second tap after the window: cancel the one-shot Shift.
    Cancel,
    /// Shift was off: latch one-shot Shift.
    Latch,
}

fn shift_transition(locked: bool, latched: bool, elapsed: Option<Duration>) -> ShiftTransition {
    if locked {
        ShiftTransition::Unlock
    } else if latched {
        if elapsed.is_some_and(|since| since <= SHIFT_DOUBLE_TAP) {
            ShiftTransition::Lock
        } else {
            ShiftTransition::Cancel
        }
    } else {
        ShiftTransition::Latch
    }
}

fn toggle_shift(state: &Rc<RefCell<KeyboardApp>>) {
    let (latched, locked) = {
        let mut st = state.borrow_mut();
        let now = Instant::now();
        let elapsed = st.shift_tap.map(|then| now.saturating_duration_since(then));
        match shift_transition(st.shift_locked, st.shift_latched, elapsed) {
            ShiftTransition::Unlock => {
                st.shift_locked = false;
                st.shift_latched = false;
                st.shift_tap = None;
                (false, false)
            }
            ShiftTransition::Lock => {
                st.shift_latched = false;
                st.shift_locked = true;
                st.shift_tap = None;
                (false, true)
            }
            ShiftTransition::Cancel => {
                st.shift_latched = false;
                st.shift_locked = false;
                st.shift_tap = None;
                (false, false)
            }
            ShiftTransition::Latch => {
                st.shift_latched = true;
                st.shift_locked = false;
                st.shift_tap = Some(now);
                (true, false)
            }
        }
    };
    let st = state.borrow();
    st.emit(&format!(
        "KIBO key shift latched={}",
        if latched { 1 } else { 0 }
    ));
    if locked {
        st.emit("KIBO key shift locked=1");
    } else if !latched {
        st.emit("KIBO key shift locked=0");
    }
    drop(st);
    request_rebuild(state);
}

fn on_key_clicked(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    // Any other key click cancels a pending Clear unpinned confirmation, and
    // any key except Backspace ends the one-step autocorrect undo.
    {
        let mut st = state.borrow_mut();
        if !matches!(kind, KeyKind::ClipClear) && st.clip_clear_armed {
            st.clip_clear_armed = false;
        }
        if !matches!(kind, KeyKind::Control(ControlKey::Backspace)) {
            st.autocorrect_undo = None;
        }
    }
    // An active emoji search captures text and control keys until Enter or
    // Esc; only Shift, modifier and language keys stay live.
    match kind {
        KeyKind::Text(raw) if crate::emoji_ui::handle_query_text(state, raw) => return,
        KeyKind::Control(key) if crate::emoji_ui::handle_query_control(state, *key) => return,
        _ => {}
    }
    // Shift belongs to the key rows even while the translation panel is open,
    // so shifted characters (uppercase, Arabic hamza forms) work in the panel.
    if matches!(kind, KeyKind::Shift) {
        hide_bubble(state);
        toggle_shift(state);
        return;
    }
    if let KeyKind::Modifier(modifier) = kind {
        hide_bubble(state);
        toggle_modifier(state, *modifier);
        return;
    }
    if crate::translator::handle_key(state, kind) {
        return;
    }
    hide_bubble(state);
    match kind {
        KeyKind::Shift | KeyKind::Modifier(_) => {}
        KeyKind::Chord { mods, key } => {
            let mods = mods.clone();
            let key = *key;
            let had_latched = {
                let mut st = state.borrow_mut();
                let had_latched = st.shift_latched;
                st.clear_oneshot_modifiers();
                st.break_word();
                crate::assist::refresh(&mut st);
                queue_injection(
                    &mut st,
                    InjectionTag::Chord {
                        mods: mods_string(&mods),
                        key,
                    },
                    InjectAction::TapChord {
                        mods: mods.clone(),
                        key,
                    },
                );
                had_latched
            };
            if had_latched {
                request_rebuild(state);
            }
        }
        KeyKind::EditSelect => crate::edit::toggle_select(state),
        KeyKind::EditTerminal => crate::edit::toggle_terminal(state),
        KeyKind::EditPaste => crate::edit::paste(state),
        KeyKind::ClipPause | KeyKind::ClipPausedBanner => click_clip_pause(state),
        KeyKind::ClipClear => click_clip_clear(state),
        KeyKind::ClipManage => crate::clipboard_window::open(state),
        KeyKind::ClipFilter => click_clip_filter(state),
        KeyKind::Emoji(action) => crate::emoji_ui::handle_action(state, action.clone()),
        KeyKind::Text(raw) => {
            // With Ctrl, Alt or Super held, a letter key becomes a chord
            // (Ctrl+C, Ctrl+V, Ctrl+A, Ctrl+X, Ctrl+Y, Ctrl+Z).
            let active = state.borrow().active_modifiers();
            let has_command_mod = active.iter().any(|m| !matches!(m, Modifier::Shift));
            let text = clean_key_text(raw);
            if has_command_mod && text.chars().count() == 1 {
                let ch = text.chars().next().unwrap_or(' ').to_ascii_lowercase();
                if let Some(key) = ControlKey::letter(ch) {
                    let had_latched = {
                        let mut st = state.borrow_mut();
                        let had_latched = st.shift_latched;
                        st.clear_oneshot_modifiers();
                        st.break_word();
                        crate::assist::refresh(&mut st);
                        queue_injection(
                            &mut st,
                            InjectionTag::Chord {
                                mods: mods_string(&active),
                                key,
                            },
                            InjectAction::TapChord {
                                mods: active.clone(),
                                key,
                            },
                        );
                        had_latched
                    };
                    if had_latched {
                        request_rebuild(state);
                    }
                    return;
                }
            }
            press_text(state, &text);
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
            if matches!(key, ControlKey::Backspace) {
                let undo = state.borrow_mut().autocorrect_undo.take();
                if let Some(undo) = undo
                    && undo.created.elapsed() <= kibo_core::autocorrect::UNDO_TIMEOUT
                {
                    let had_latched = {
                        let mut st = state.borrow_mut();
                        let backspaces = undo.corrected.chars().count() + 1;
                        st.tracker.replace_with(&undo.original);
                        st.typing_aid.remove_chars(backspaces);
                        st.typing_aid.on_text(&undo.original);
                        if st.last_word == undo.corrected.to_lowercase() {
                            st.last_word = undo.original.to_lowercase();
                        }
                        crate::assist::refresh(&mut st);
                        let had_latched = st.shift_latched;
                        st.clear_oneshot_modifiers();
                        queue_injection(
                            &mut st,
                            InjectionTag::Autocorrect {
                                from: undo.corrected,
                                to: undo.original.clone(),
                                undo: true,
                            },
                            InjectAction::Replace {
                                backspaces,
                                text: undo.original,
                            },
                        );
                        had_latched
                    };
                    if had_latched {
                        request_rebuild(state);
                    }
                    return;
                }
            }
            let (mods, had_latched) = {
                let mut st = state.borrow_mut();
                match key {
                    ControlKey::Backspace => {
                        st.tracker.on_backspace();
                        st.typing_aid.on_backspace();
                    }
                    _ => st.break_word(),
                }
                crate::assist::refresh(&mut st);
                let mods = st.active_modifiers();
                let had_latched = st.shift_latched;
                if mods.is_empty() {
                    queue_injection(
                        &mut st,
                        InjectionTag::Control(key),
                        InjectAction::TapControl(key),
                    );
                } else {
                    st.clear_oneshot_modifiers();
                    queue_injection(
                        &mut st,
                        InjectionTag::Chord {
                            mods: mods_string(&mods),
                            key,
                        },
                        InjectAction::TapChord {
                            mods: mods.clone(),
                            key,
                        },
                    );
                }
                (mods, had_latched)
            };
            let _ = mods;
            if had_latched {
                request_rebuild(state);
            }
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
        if st.shift_active() { 1 } else { 0 },
        window.width(),
        window.height()
    ));
    lines.push(format!("KIBO page name={}", st.page.name()));
    lines.push(format!(
        "KIBO edit mode select={} terminal={}",
        if st.edit_select_mode { 1 } else { 0 },
        if st.edit_terminal_mode { 1 } else { 0 }
    ));
    for key in &st.key_widgets {
        if let Some(bounds) = key.button.compute_bounds(window) {
            let x = bounds.x() + bounds.width() / 2.0;
            let y = bounds.y() + bounds.height() / 2.0;
            let hint = match &key.hint {
                Some(hint) => format!(" hint=\"{}\"", escape(hint)),
                None => String::new(),
            };
            lines.push(format!(
                "KIBO key_geom row={} col={} label=\"{}\" x={:.0} y={:.0}{hint}",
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
        ("fn", &st.fn_button),
        ("edit", &st.edit_button),
        ("tr", &st.translate_button),
        ("settings", &st.settings_button),
        ("lang", &st.lang_button),
    ];
    if st.quick_button.get_visible() {
        buttons.push(("quick", &st.quick_button));
    }
    if st.quick_clear_button.get_visible() {
        buttons.push(("quick_clear", &st.quick_clear_button));
    }
    if st.bubble_visible {
        for (index, button) in st.bubble_buttons.iter().enumerate() {
            if let Some(bounds) = button.compute_bounds(window) {
                extra.push(format!(
                    "KIBO button name=alt{index} x={:.0} y={:.0}",
                    bounds.x() + bounds.width() / 2.0,
                    bounds.y() + bounds.height() / 2.0
                ));
            }
        }
    }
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

    #[test]
    fn shift_second_tap_depends_on_the_400ms_window() {
        use ShiftTransition::*;
        assert_eq!(shift_transition(false, false, None), Latch);
        assert_eq!(
            shift_transition(false, true, Some(Duration::from_millis(399))),
            Lock
        );
        assert_eq!(
            shift_transition(false, true, Some(Duration::from_millis(400))),
            Lock
        );
        assert_eq!(
            shift_transition(false, true, Some(Duration::from_millis(401))),
            Cancel
        );
        assert_eq!(shift_transition(false, true, None), Cancel);
        assert_eq!(shift_transition(true, false, None), Unlock);
        assert_eq!(
            shift_transition(true, true, Some(Duration::from_millis(100))),
            Unlock
        );
    }

    #[test]
    fn autocorrect_separators_are_single_space_or_punctuation() {
        for sep in [" ", ".", ",", "!", "?", "،", "؛", ":", ";"] {
            assert!(is_autocorrect_separator(sep), "{sep:?}");
        }
        for other in ["a", "5", "", "  ", "..", "😀", "\n", "م"] {
            assert!(!is_autocorrect_separator(other), "{other:?}");
        }
    }
}

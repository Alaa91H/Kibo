//! Submodule of the dynamic key rows.

use super::*;

pub(crate) fn toggle_modifier(state: &Rc<RefCell<KeyboardApp>>, modifier: Modifier) {
    let code = {
        let mut st = state.borrow_mut();
        if matches!(modifier, Modifier::Shift) {
            return;
        }
        let engine_modifier = match modifier {
            Modifier::Ctrl => engine::Modifier::Ctrl,
            Modifier::Alt => engine::Modifier::Alt,
            Modifier::Super => engine::Modifier::Super,
            Modifier::Shift => unreachable!(),
        };
        st.engine.toggle_modifier(engine_modifier)
    };
    let name = match code {
        1 => "once",
        2 => "locked",
        _ => "off",
    };
    state.borrow().emit(&format!(
        "VKBD key modifier name={} state={name}",
        modifier.name()
    ));
    request_rebuild(state);
}

#[cfg(test)]
pub(crate) use engine::{ShiftTransition, shift_transition};

pub(crate) fn toggle_shift(state: &Rc<RefCell<KeyboardApp>>) {
    let now_ms = state.borrow().now_ms();
    let (latched, locked) = {
        let mut st = state.borrow_mut();
        let toggle = st.engine.toggle_shift(now_ms);
        (toggle.latched, toggle.locked)
    };
    let st = state.borrow();
    st.emit(&format!(
        "VKBD key shift latched={}",
        if latched { 1 } else { 0 }
    ));
    if locked {
        st.emit("VKBD key shift locked=1");
    } else if !latched {
        st.emit("VKBD key shift locked=0");
    }
    drop(st);
    request_rebuild(state);
}

/// Brief highlight on the window background when a correction or shortcut
/// replaced the typed word (`.vk-correct-flash`, KBoard K3). The window
/// background stays visible around the keys, unlike the suggestion strip
/// which is hidden when there are no suggestions.
pub(crate) fn flash_correction(st: &KeyboardApp) {
    st.window.remove_css_class("vk-correct-flash");
    st.window.add_css_class("vk-correct-flash");
    let target = st.window.clone();
    glib::timeout_add_local_once(Duration::from_millis(300), move || {
        target.remove_css_class("vk-correct-flash");
    });
}

/// True while a swipe that passed the threshold owns the current release;
/// consumes the flag so only one click can be suppressed.
pub(crate) fn consume_swipe(st: &mut KeyboardApp) -> bool {
    match st.swipe_suppress_until.take() {
        Some(until) => std::time::Instant::now() < until,
        None => false,
    }
}

/// Insert already-decided text (swipe word, voice transcript, gamepad space)
/// through the same typing pipeline as a key press, then queue it.
/// Which page a wheel notch targets; scrolling up goes back, scrolling down
/// goes forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WheelTarget {
    Emoji(bool),
    Clipboard(bool),
}

pub(crate) fn wheel_target(page: Page, delta_y: f64) -> Option<WheelTarget> {
    if delta_y == 0.0 {
        return None;
    }
    let forward = delta_y > 0.0;
    match page {
        Page::Emoji => Some(WheelTarget::Emoji(forward)),
        Page::Clipboard => Some(WheelTarget::Clipboard(forward)),
        _ => None,
    }
}

/// Mouse-wheel paging for the emoji and clipboard pages (one page per
/// wheel notch; scrolling up goes back, scrolling down goes forward).
pub(crate) fn handle_wheel(state: &Rc<RefCell<KeyboardApp>>, delta_y: f64) -> bool {
    // Copy the page out before dispatching: the handlers borrow the state
    // mutably (RefCell panics if the match guard still holds a borrow).
    let page = state.borrow().page();
    match wheel_target(page, delta_y) {
        Some(WheelTarget::Emoji(forward)) => {
            let action = if forward {
                crate::emoji_ui::EmojiAction::Next
            } else {
                crate::emoji_ui::EmojiAction::Prev
            };
            crate::emoji_ui::handle_action(state, action);
            true
        }
        Some(WheelTarget::Clipboard(forward)) => {
            click_clip_page(state, forward);
            true
        }
        None => false,
    }
}

pub(crate) fn insert_committed(st: &mut KeyboardApp, text: String) {
    let now = st.now_ms();
    st.engine.on_text(&text, now);
    st.typing_aid.on_text(&text);
    crate::assist::refresh(st);
    let label = display_label(&text);
    queue_injection(
        st,
        InjectionTag::Key {
            label,
            text: text.clone(),
        },
        InjectAction::TypeText(text),
    );
}

pub(crate) fn on_key_clicked(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    // A swipe ends with a release on its starting key; ignore that one click.
    if matches!(kind, KeyKind::Text(text)
        if text.chars().count() == 1 && text.chars().all(|c| c.is_alphabetic()))
        && consume_swipe(&mut state.borrow_mut())
    {
        return;
    }
    // Any other key click cancels a pending Clear unpinned confirmation, and
    // any key except Backspace ends the one-step autocorrect undo.
    {
        let mut st = state.borrow_mut();
        if !matches!(kind, KeyKind::ClipClear) && st.clip_clear_armed {
            st.clip_clear_armed = false;
        }
        if !matches!(kind, KeyKind::Control(ControlKey::Backspace)) {
            st.engine.clear_undo();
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
    let haptics_allowed = {
        let st = state.borrow();
        st.config.keyboard.haptics && st.engine.allows(engine::PrivacyAction::Sound)
    };
    if haptics_allowed {
        let _ = platform::haptics::pulse();
    }
    match kind {
        KeyKind::Shift | KeyKind::Modifier(_) => {}
        KeyKind::Voice => crate::voice_ui::toggle(state),
        KeyKind::SwitchLayout => crate::app::switch_language_from_ui(state),
        KeyKind::NewLine => {
            let mut st = state.borrow_mut();
            st.clear_oneshot_modifiers();
            st.break_word();
            crate::assist::refresh(&mut st);
            queue_injection(
                &mut st,
                InjectionTag::Chord {
                    mods: "Shift".to_string(),
                    key: ControlKey::Enter,
                },
                InjectAction::TapChord {
                    mods: vec![Modifier::Shift],
                    key: ControlKey::Enter,
                },
            );
        }
        KeyKind::Chord { mods, key } => {
            let mods = mods.clone();
            let key = *key;
            let had_latched = {
                let mut st = state.borrow_mut();
                let had_latched = st.engine.shift_latched();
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
        KeyKind::ClipPagePrev => click_clip_page(state, false),
        KeyKind::ClipPageNext => click_clip_page(state, true),
        KeyKind::ClipPageIndicator => {}
        KeyKind::SymbolsPage(page) => {
            let mut st = state.borrow_mut();
            if st.page() != Page::Symbols {
                let _ = st.set_page(Page::Symbols);
            }
            st.symbol_page = (*page).min(1);
            drop(st);
            request_rebuild(state);
        }
        KeyKind::LettersPage => {
            let mut st = state.borrow_mut();
            let _ = st.set_page(Page::Letters);
            st.symbol_page = 0;
            drop(st);
            request_rebuild(state);
        }
        KeyKind::Emoji(action) => crate::emoji_ui::handle_action(state, action.clone()),
        KeyKind::Text(raw) => {
            // With Ctrl, Alt or Super held, a letter key becomes a chord
            // (Ctrl+C, Ctrl+V, Ctrl+A, Ctrl+X, Ctrl+Y, Ctrl+Z).
            let active = state.borrow().active_modifiers();
            let has_command_mod = active.iter().any(|m| !matches!(m, Modifier::Shift));
            let text = {
                let st = state.borrow();
                key_text_for_injection(&st, raw)
            };
            if has_command_mod && text.chars().count() == 1 {
                let ch = text.chars().next().unwrap_or(' ').to_ascii_lowercase();
                if let Some(key) = ControlKey::letter(ch) {
                    let had_latched = {
                        let mut st = state.borrow_mut();
                        let had_latched = st.engine.shift_latched();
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
        KeyKind::LanguagePagePrev => crate::translator::prev_language_page(state),
        KeyKind::LanguagePageNext => crate::translator::next_language_page(state),
        KeyKind::LanguagePageIndicator => {}
        KeyKind::Control(key) => {
            let key = *key;
            if matches!(key, ControlKey::Backspace) {
                let now_ms = state.borrow().now_ms();
                let undo = state.borrow_mut().engine.take_undo(now_ms);
                if let Some(undo) = undo {
                    let had_latched = {
                        let mut st = state.borrow_mut();
                        let backspaces = undo.corrected.chars().count() + 1;
                        let now = st.now_ms();
                        st.engine.replace_with(&undo.original, now);
                        st.typing_aid.remove_chars(backspaces);
                        st.typing_aid.on_text(&undo.original);
                        st.engine.replace_last_word(&undo.corrected, &undo.original);
                        crate::assist::refresh(&mut st);
                        let had_latched = st.engine.shift_latched();
                        st.clear_oneshot_modifiers();
                        queue_injection(
                            &mut st,
                            InjectionTag::Autocorrect { undo: true },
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
                        let now = st.now_ms();
                        st.engine.on_backspace(now);
                        st.typing_aid.on_backspace();
                    }
                    _ => st.break_word(),
                }
                crate::assist::refresh(&mut st);
                let mods = st.active_modifiers();
                let had_latched = st.engine.shift_latched();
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

/// Add the short CSS ripple highlight on every key press (KBoard K3).
pub(crate) fn attach_ripple(button: &Button) {
    let ripple = button.clone();
    button.connect_clicked(move |_| {
        ripple.remove_css_class("vk-key-ripple");
        ripple.add_css_class("vk-key-ripple");
        let target = ripple.clone();
        glib::timeout_add_local_once(Duration::from_millis(200), move || {
            target.remove_css_class("vk-key-ripple");
        });
    });
}

/// Store the new key widgets and refresh toolbar visibility and active chips.
pub(crate) fn sync_toolbar_state(
    state: &Rc<RefCell<KeyboardApp>>,
    widgets: Vec<KeyWidget>,
    lang_label: &str,
    lang_tooltip: &str,
    show_toolbar_lang: bool,
) {
    let mut st = state.borrow_mut();
    st.key_widgets = widgets;
    let lang_tip = if lang_label.trim().is_empty() {
        lang_tooltip.to_string()
    } else {
        format!("{lang_tooltip} ({lang_label})")
    };
    st.lang_button.set_tooltip_text(Some(&lang_tip));
    st.lang_button.set_visible(show_toolbar_lang);
    // The Arabic reference mirrors the toolbar: Settings on the left, Grid on
    // the right, like Gboard in right-to-left locales.
    if let Some(toolbar) = st.mode_button.parent() {
        let direction = if st.layout.id().is_arabic_script() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        };
        toolbar.set_direction(direction);
    }
    st.emoji_button.set_visible(st.config.keyboard.emoji_button);
    for (button, active) in [
        (&st.mode_button, st.page() == Page::Symbols),
        (&st.emoji_button, st.page() == Page::Emoji),
        (&st.clip_button, st.page() == Page::Clipboard),
        (&st.fn_button, st.page() == Page::Function),
        (&st.edit_button, st.page() == Page::Edit),
        (&st.phone_button, st.page() == Page::Phone),
    ] {
        if active {
            button.add_css_class("vk-chip-active");
        } else {
            button.remove_css_class("vk-chip-active");
        }
    }
    crate::app::refresh_private_button(&mut st);
    let hide_tooltip = st.strings.hide_tooltip;
    st.hide_button.set_tooltip_text(Some(hide_tooltip));
    crate::assist::refresh(&mut st);
}

/// Keep a key label inside its button: long text ends with an ellipsis
/// instead of widening the keyboard window.
pub(crate) fn ellipsize_button_label(button: &Button, max_width_chars: i32) {
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    {
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_max_width_chars(max_width_chars);
    }
}

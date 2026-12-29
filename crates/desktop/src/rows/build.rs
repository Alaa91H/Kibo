//! Submodule of the dynamic key rows.

use super::*;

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
        split_keyboard,
        gestures,
        key_sounds,
        swipe_typing,
        lang_label,
        lang_tooltip,
        show_toolbar_lang,
    ) = {
        let st = state.borrow();
        let (lang_label, lang_tooltip) = crate::app::layout_switch_state(&st);
        let show_toolbar_lang = crate::specs::shows_toolbar_language_key(
            st.page(),
            st.config.keyboard.language_beside_space,
        );
        let key_spacing = st.config.keyboard.key_spacing as i32;
        (
            st.rows_box.clone(),
            crate::specs::key_specs_for_with_label(&st, &lang_label),
            st.shift_active(),
            crate::specs::alternate_map(&st),
            st.config.long_press.enabled,
            st.config.long_press.delay_ms,
            st.config.keyboard.key_height as i32,
            key_spacing,
            st.clip_store.paused,
            st.config.keyboard.split_keyboard,
            st.config.keyboard.gestures,
            st.config.keyboard.key_sounds,
            st.config.keyboard.swipe_typing,
            lang_label,
            lang_tooltip,
            show_toolbar_lang,
        )
    };
    rows_box.set_spacing(key_spacing);
    // The key rows stay left-to-right even in the right-to-left Arabic window
    // (`keyboard.rtl_ui`): XKB letter order must not flip.
    rows_box.set_direction(gtk::TextDirection::Ltr);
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
    let (edit_select, edit_terminal, page, emoji_tabs) = {
        let st = state.borrow();
        (
            st.edit_select_mode,
            st.edit_terminal_mode,
            st.page(),
            (
                st.emoji_view.clone(),
                st.emoji_skin_tone,
                st.emoji_favorite_mode,
                st.lang,
                st.strings,
            ),
        )
    };
    let is_clipboard_page = page == Page::Clipboard;
    let newline_tooltip = state.borrow().strings.newline_tooltip;
    // Every key page fills the keyboard width: equal-width grids (the emoji
    // grid included), a bottom row with a wide space bar, and a staggered
    // second letter row.
    let fill_page = true;

    let mut widgets = Vec::new();
    for (row_index, row) in specs.iter().enumerate() {
        let style = row_style(row, fill_page);
        let prev = row_index
            .checked_sub(1)
            .and_then(|index| specs.get(index))
            .map(Vec::as_slice);
        let inset = if style == RowStyle::Grid {
            stagger_inset(row, prev)
        } else {
            None
        };
        let mut cells: Vec<gtk::Widget> = Vec::with_capacity(row.len());
        for (col_index, spec) in row.iter().enumerate() {
            let button = Button::with_label(&spec.label);
            button.set_focus_on_click(false);
            button.set_can_focus(false);
            button.add_css_class("vk-key");
            if is_clipboard_page
                && let KeyKind::Text(text) = &spec.kind
                && domain::clipboard_detect::detect(text).kind
                    == domain::clipboard_detect::ClipKind::Otp
            {
                button.add_css_class("vk-key-otp");
            }
            match &spec.kind {
                KeyKind::Shift => {
                    if shift_active {
                        button.add_css_class("vk-key-active");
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
                        button.add_css_class("vk-mod-active");
                    } else if state_code == 2 {
                        button.add_css_class("vk-key-active");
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
                KeyKind::NewLine => {
                    button.set_size_request(PUNCT_KEY_WIDTH, key_height);
                    button.set_tooltip_text(Some(newline_tooltip));
                }
                KeyKind::SwitchLayout => {
                    button.set_size_request(64, key_height);
                    button.set_tooltip_text(Some(lang_tooltip));
                }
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
                        button.add_css_class("vk-chip-active");
                    }
                    button.set_size_request(64, key_height);
                }
                KeyKind::Chord { .. } => button.set_size_request(58, key_height),
                KeyKind::Language(_) | KeyKind::LanguageAuto => {
                    // Native language names can be long ("Chinese
                    // (Traditional)"); a smaller font and an ellipsis keep the
                    // four-column picker inside the keyboard width.
                    button.add_css_class("vk-lang-key");
                    button.set_tooltip_text(Some(&spec.label));
                    if let Some(label) = button
                        .child()
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                    {
                        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        label.set_max_width_chars(20);
                    }
                    button.set_size_request(52, key_height);
                }
                KeyKind::Control(_) | KeyKind::LanguagePagePrev | KeyKind::LanguagePageNext => {
                    button.set_size_request(52, key_height)
                }
                KeyKind::LanguagePageIndicator => button.set_size_request(72, key_height),
                KeyKind::Voice => {
                    button.set_size_request(64, key_height);
                    // The microphone is emoji: use the bundled color font and
                    // remove it if that font is unavailable.
                    crate::emoji_font::apply_mixed_button_emoji(&button, &spec.label);
                }
                KeyKind::ClipPause => {
                    if clipboard_paused {
                        button.add_css_class("vk-key-active");
                    }
                    ellipsize_button_label(&button, 10);
                    button.set_size_request(130, key_height)
                }
                KeyKind::ClipPausedBanner => {
                    button.add_css_class("vk-key-paused");
                    button.set_size_request(320, key_height)
                }
                KeyKind::ClipClear | KeyKind::ClipManage => {
                    ellipsize_button_label(&button, 14);
                    button.set_size_request(130, key_height)
                }
                KeyKind::ClipFilter => {
                    ellipsize_button_label(&button, 14);
                    button.set_size_request(116, key_height)
                }
                KeyKind::ClipPagePrev | KeyKind::ClipPageNext => {
                    button.set_size_request(44, key_height)
                }
                KeyKind::ClipPageIndicator => {
                    ellipsize_button_label(&button, 8);
                    button.set_size_request(56, key_height)
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { emoji, .. }) => {
                    button.set_size_request(78, key_height);
                    if *emoji {
                        // Emoji glyphs (including ZWJ sequences and skin
                        // variants) must never be ellipsized into "…"; the
                        // larger emoji font comes from `.vk-emoji-key`.
                        button.add_css_class("vk-emoji-key");
                        crate::emoji_font::apply_button_font(&button);
                    } else if let Some(label) = button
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
                KeyKind::Emoji(action) if crate::emoji_ui::is_tab_action(action) => {
                    button.add_css_class("vk-emoji-tab");
                    crate::emoji_font::apply_button_font(&button);
                    if crate::emoji_ui::is_active_tab(
                        action,
                        &emoji_tabs.0,
                        emoji_tabs.1,
                        emoji_tabs.2,
                    ) {
                        button.add_css_class("vk-tab-active");
                    }
                    let tip = match action {
                        crate::emoji_ui::EmojiAction::Group(id) => {
                            crate::emoji_ui::group_name(&emoji_tabs.4, id)
                        }
                        crate::emoji_ui::EmojiAction::Recent => {
                            emoji_tabs.4.emoji_recent.to_string()
                        }
                        crate::emoji_ui::EmojiAction::Favorites => {
                            emoji_tabs.4.emoji_favorites.to_string()
                        }
                        crate::emoji_ui::EmojiAction::Search => {
                            emoji_tabs.4.emoji_search.to_string()
                        }
                        crate::emoji_ui::EmojiAction::Skin => {
                            if emoji_tabs.1 == 0 {
                                emoji_tabs.4.emoji_skin.to_string()
                            } else {
                                format!(
                                    "{} {}",
                                    emoji_tabs.4.emoji_skin,
                                    crate::emoji_ui::skin_badge(emoji_tabs.1)
                                )
                            }
                        }
                        crate::emoji_ui::EmojiAction::FavoriteMode => {
                            emoji_tabs.4.emoji_fav_mode.to_string()
                        }
                        _ => String::new(),
                    };
                    if !tip.is_empty() {
                        button.set_tooltip_text(Some(&tip));
                    }
                    button.set_size_request(48, key_height);
                }
                KeyKind::Emoji(_) => button.set_size_request(84, key_height),
                KeyKind::Text(text) if text == " " => button.set_size_request(200, key_height),
                KeyKind::Text(_) => {
                    if is_clipboard_page {
                        // Clipboard badges (key, pin) are emoji inside a text
                        // label: color them only when the bundled font covers
                        // them and strip them otherwise.
                        crate::emoji_font::apply_mixed_button_emoji(&button, &spec.label);
                        ellipsize_button_label(&button, 36);
                    }
                }
            }
            let gboard_width_value = if fill_page {
                gboard_width(spec, col_index, row, style, key_spacing)
            } else {
                None
            };
            if fill_page && style != RowStyle::Centered {
                // Key pages take their widths from the row layout.
                button.set_size_request(gboard_width_value.unwrap_or(-1), key_height);
                if gboard_width_value.is_none() {
                    button.set_hexpand(true);
                    button.set_halign(gtk::Align::Fill);
                }
                button.set_valign(gtk::Align::Fill);
            }
            let mut alternates_for_key: Vec<String> = if long_press {
                alternates.get(&spec.label).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            if !alternates_for_key.is_empty() {
                let arabic_digits = state.borrow().digits_are_arabic();
                if arabic_digits {
                    for option in &mut alternates_for_key {
                        if domain::digits::is_digit_text(option) {
                            *option = domain::digits::styled_digits(option, true);
                        }
                    }
                }
            }
            let emoji_skins: Option<(String, Vec<String>)> = if long_press {
                if let KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { glyph, emoji: true }) =
                    &spec.kind
                {
                    let options = crate::emoji_ui::skin_options(glyph);
                    (!options.is_empty()).then(|| (glyph.clone(), options))
                } else {
                    None
                }
            } else {
                None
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
            } else if let Some((base, options)) = emoji_skins {
                attach_emoji_skins(
                    &button,
                    state,
                    &spec.kind,
                    &spec.label,
                    &base,
                    &options,
                    delay_ms,
                );
            } else if is_repeatable(&spec.kind) {
                attach_repeat(&button, state, &spec.kind);
            } else {
                let click_state = Rc::clone(state);
                let kind = spec.kind.clone();
                button.connect_clicked(move |_| on_key_clicked(&click_state, &kind));
            }
            if gestures {
                attach_gestures(&button, state, &spec.kind);
            }
            if swipe_typing
                && page == Page::Letters
                && matches!(&spec.kind, KeyKind::Text(text)
                    if text.chars().count() == 1 && text.chars().all(|c| c.is_alphabetic()))
            {
                crate::swipe_ui::attach(&button, state);
            }
            if key_sounds && matches!(spec.kind, KeyKind::Text(_)) {
                let sound_state = Rc::clone(state);
                button.connect_clicked(move |_| {
                    let allowed = {
                        let st = sound_state.borrow();
                        st.config.keyboard.key_sounds
                            && st.engine.allows(engine::PrivacyAction::Sound)
                    };
                    if allowed {
                        crate::sound::play_click();
                    }
                });
            }
            // Ripple: a short CSS highlight on every key press (KBoard K3).
            {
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
            // Small corner hint marks the first alternate; its size and color
            // come from `keyboard.hint_size` and `keyboard.hint_color`.
            let hint = alternates_for_key.first().cloned();
            let cell: gtk::Widget = if let Some(hint_text) = &hint {
                let overlay = gtk::Overlay::new();
                overlay.set_child(Some(&button));
                if fill_page {
                    let expand = gboard_width_value.is_none();
                    overlay.set_hexpand(expand);
                    overlay.set_halign(if expand {
                        gtk::Align::Fill
                    } else {
                        gtk::Align::Center
                    });
                    overlay.set_valign(gtk::Align::Fill);
                }
                let label = gtk::Label::new(Some(hint_text));
                label.add_css_class("vk-alt-hint");
                label.set_halign(gtk::Align::End);
                label.set_valign(gtk::Align::Start);
                label.set_can_target(false);
                overlay.add_overlay(&label);
                overlay.upcast()
            } else {
                button.clone().upcast()
            };
            cells.push(cell);
            widgets.push(KeyWidget {
                row: row_index,
                col: col_index,
                label: spec.label.clone(),
                hint,
                button,
            });
        }
        let row_box = assemble_row(row, &cells, style, key_spacing, split_keyboard);
        if let Some(inset) = inset {
            row_box.set_margin_start(inset);
            row_box.set_margin_end(inset);
        }
        rows_box.append(&row_box);
    }

    {
        let mut st = state.borrow_mut();
        st.key_widgets = widgets;
        st.lang_button.set_label(&lang_label);
        st.lang_button.set_tooltip_text(Some(lang_tooltip));
        st.lang_button.set_visible(show_toolbar_lang);
        let mode_label = if st.page() == Page::Symbols {
            "abc"
        } else if st.digits_are_arabic() {
            "١٢٣"
        } else {
            "123"
        };
        st.mode_button.set_label(mode_label);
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
        let hide_label = st.strings.hide;
        let hide_tooltip = st.strings.hide_tooltip;
        st.hide_button.set_label(hide_label);
        st.hide_button.set_tooltip_text(Some(hide_tooltip));
        crate::assist::refresh(&mut st);
    }
    schedule_geometry(state);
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

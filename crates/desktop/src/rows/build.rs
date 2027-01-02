//! Submodule of the dynamic key rows.

use super::*;

thread_local! {
    /// Vertical adjustment of the clipboard page's scrolling list, so
    /// physical arrow/Page keys can scroll it while the clipboard page is
    /// open. Cleared on every rebuild and on hide.
    static CLIPBOARD_ADJ: std::cell::RefCell<Option<gtk::Adjustment>> =
        const { std::cell::RefCell::new(None) };
}

/// Scroll the open clipboard list by `delta` pixels. Returns true when the
/// clipboard scroller is active.
#[cfg(target_os = "windows")]
pub(crate) fn scroll_clipboard(delta: f64) -> bool {
    CLIPBOARD_ADJ.with(|slot| {
        if let Some(adj) = slot.borrow().as_ref() {
            adj.set_value(adj.value() + delta);
            true
        } else {
            false
        }
    })
}

/// Forget the previous clipboard adjustment before rows are rebuilt.
pub(crate) fn clear_clipboard_scroll() {
    CLIPBOARD_ADJ.with(|slot| {
        *slot.borrow_mut() = None;
    });
    crate::window::set_keyboard_scroll_capture(false);
}

/// Create the key buttons for the current layout, replacing the old rows.
pub(crate) fn rebuild_rows(state: &Rc<RefCell<KeyboardApp>>) {
    // A disabled emoji button also closes the emoji page if it was open.
    {
        let mut st = state.borrow_mut();
        if !st.config.keyboard.emoji_button && st.page() == Page::Emoji {
            let _ = st.set_page(Page::Letters);
        }
    }
    let (
        rows_box,
        specs,
        shift_active,
        alternates,
        long_press,
        delay_ms,
        _cfg_width,
        key_width,
        _cfg_height,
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
            crate::specs::key_specs_for(&st),
            st.shift_active(),
            crate::specs::alternate_map(&st),
            st.config.long_press.enabled,
            st.config.long_press.delay_ms,
            st.config.keyboard.window_width,
            st.config.keyboard.key_width,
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
    // One unified keyboard size across every page: the expanded layout uses
    // the full monitor width and at most 40% of the screen height with taller
    // keys; the configured size is used otherwise.
    let current_page = state.borrow().page();
    clear_clipboard_scroll();
    crate::window::set_keyboard_scroll_capture(current_page == Page::Clipboard);
    // Minimum unified content height: tall enough for the emoji/clipboard
    // scrolling area (about three rows) on every page, so switching pages
    // never changes the keyboard size. It is the same lower bound that
    // `window_height` accepts, so the setting always shows the real height.
    const UNIFIED_MIN_HEIGHT: u32 = domain::config::WINDOW_HEIGHT_MIN;
    let (window_width, key_height, effective_height) = {
        let st = state.borrow();
        let (eff_w, eff_h) = crate::window::target_content_size(&st);
        // Expanded non-letter pages keep their natural (scrolling) rows; only
        // the letter rows share the expanded height budget.
        let metric_rows = if current_page == Page::Letters {
            specs.len() as i32
        } else {
            6
        };
        let eff_key_h = crate::window::effective_key_height(&st, metric_rows);
        let height = if st.expanded {
            eff_h
        } else {
            eff_h.max(UNIFIED_MIN_HEIGHT)
        };
        (eff_w, eff_key_h, height)
    };
    state
        .borrow()
        .root
        .set_size_request(window_width as i32, effective_height as i32);
    let content_px = content_width(window_width);
    let scale = key_scale(key_width);
    // Scrolling pages: emoji grid between fixed tabs and bottom bar, clipboard
    // cards between fixed header and bottom bar, languages/edit fully scroll.
    let emoji_pick = |row: &Vec<KeySpec>| {
        row.iter().any(|spec| {
            matches!(
                spec.kind,
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { .. })
                    | KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifPick { .. })
                    | KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerPick { .. })
                    | KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerOnlinePick { .. })
            )
        })
    };
    let emoji_bounds = if current_page == Page::Emoji {
        let first = specs.iter().position(emoji_pick);
        let last = specs.iter().rposition(emoji_pick);
        match (first, last) {
            (Some(a), Some(b)) => Some((a, b)),
            // GIF view with no results yet still scrolls: keep the search bar
            // and suggestion strip fixed and put the status line in the
            // scrolling area above the bottom bar.
            _ if matches!(
                state.borrow().emoji_view,
                crate::emoji_ui::EmojiView::Gif(_)
            ) && specs.len() >= 2 =>
            {
                Some((specs.len() - 2, specs.len() - 2))
            }
            _ => None,
        }
    } else {
        None
    };
    let scroll_all = matches!(current_page, Page::Languages | Page::Edit | Page::Clipboard);
    let any_scroll = scroll_all || emoji_bounds.is_some();
    // Rows use a smaller vertical gap than the horizontal key gap so the
    // keyboard fills its height with keys instead of empty bands.
    let row_gap = (key_spacing / 2).max(2);
    let top_fixed = gtk::Box::new(gtk::Orientation::Vertical, row_gap);
    let scroll_content = gtk::Box::new(gtk::Orientation::Vertical, row_gap);
    let bottom_fixed = gtk::Box::new(gtk::Orientation::Vertical, row_gap);
    for box_ in [&top_fixed, &scroll_content, &bottom_fixed] {
        box_.set_direction(gtk::TextDirection::Ltr);
        box_.set_halign(gtk::Align::Fill);
    }
    rows_box.set_spacing(if any_scroll { 0 } else { row_gap });
    // Letter rows stretch evenly to the configured keyboard height; scrolling
    // pages keep their rows natural so the page can scroll inside the window.
    // Homogeneous stretching applies to the letter rows only: expanded
    // pages with scrolling content must keep their natural fixed rows so the
    // whole window stays within the 40% height limit.
    rows_box.set_homogeneous(!any_scroll && current_page == Page::Letters);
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
    let edit_grid = page == Page::Edit;
    let rtl_text = {
        let st = state.borrow();
        (st.lang.is_rtl() && st.config.keyboard.rtl_ui)
            || st.config.keyboard.rtl_ui && st.layout.id().is_arabic_script()
    };
    let newline_tooltip = state.borrow().strings.newline_tooltip;
    let mut edit_grid_buttons: Vec<Button> = Vec::new();
    let mut edit_utility_row: Option<gtk::Widget> = None;
    // Fixed-width rows always fit the configured keyboard width at 100%;
    // smaller key widths center compact keys and larger ones expand the
    // window instead of clipping or overflowing.

    let mut widgets = Vec::new();
    for (row_index, row) in specs.iter().enumerate() {
        // GIF suggestion strip: compact chips in one horizontally scrolling
        // row under the search bar, scrollable by drag or mouse wheel.
        let gif_suggestions_row = !row.is_empty()
            && row.iter().all(|spec| {
                matches!(
                    spec.kind,
                    KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifSuggestion(_))
                )
            });
        if gif_suggestions_row {
            let strip = gtk::ScrolledWindow::new();
            strip.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
            strip.set_propagate_natural_height(true);
            strip.set_overlay_scrolling(true);
            strip.set_kinetic_scrolling(true);
            strip.set_size_request(-1, 34);
            strip.add_css_class("vk-gif-suggestions");
            let chips = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            chips.set_direction(gtk::TextDirection::Ltr);
            chips.set_margin_start(2);
            chips.set_margin_end(2);
            for spec in row {
                if let KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifSuggestion(term)) =
                    &spec.kind
                {
                    let chip = Button::with_label(&spec.label);
                    chip.set_focus_on_click(false);
                    chip.set_can_focus(false);
                    chip.add_css_class("vk-chip");
                    chip.add_css_class("vk-gif-chip");
                    chip.set_size_request(-1, 30);
                    chip.set_tooltip_text(Some(&spec.label));
                    let st_chip = Rc::clone(state);
                    let action = crate::emoji_ui::EmojiAction::GifSuggestion(term.clone());
                    chip.connect_clicked(move |_| {
                        crate::emoji_ui::handle_action(&st_chip, action.clone());
                    });
                    chips.append(&chip);
                }
            }
            strip.set_child(Some(&chips));
            let adj = strip.hadjustment();
            let drag = gtk::GestureDrag::new();
            let adj_drag = adj.clone();
            drag.set_propagation_phase(gtk::PropagationPhase::Capture);
            drag.connect_drag_update(move |_, dx, _| {
                adj_drag.set_value(adj_drag.value() - dx);
            });
            strip.add_controller(drag);
            let wheel = gtk::EventControllerScroll::new(
                gtk::EventControllerScrollFlags::VERTICAL
                    | gtk::EventControllerScrollFlags::HORIZONTAL,
            );
            let adj_wheel = adj.clone();
            wheel.connect_scroll(move |_, dx, dy| {
                let delta = if dx.abs() > 0.0 { dx } else { dy };
                adj_wheel.set_value(adj_wheel.value() + delta * 32.0);
                glib::Propagation::Stop
            });
            strip.add_controller(wheel);
            let widget: gtk::Widget = strip.upcast();
            if scroll_all {
                scroll_content.append(&widget);
            } else if let Some((first, last)) = emoji_bounds {
                if row_index < first {
                    top_fixed.append(&widget);
                } else if row_index <= last {
                    scroll_content.append(&widget);
                } else {
                    bottom_fixed.append(&widget);
                }
            } else {
                rows_box.append(&widget);
            }
            continue;
        }
        let style = row_style(row, true);
        let in_edit_grid = edit_grid && row_index == 0;
        let mut cells: Vec<gtk::Widget> = Vec::with_capacity(row.len());
        for (col_index, spec) in row.iter().enumerate() {
            let button = Button::with_label(&spec.label);
            button.set_focus_on_click(false);
            button.set_can_focus(false);
            button.add_css_class("vk-key");
            button.set_valign(gtk::Align::Center);
            if edit_grid && row_index == 1 {
                button.add_css_class("vk-edit-utility");
            }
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
                    // Gboard shift/caps-lock glyph: filled up arrow above a
                    // short baseline bar, drawn with the button text color.
                    let shift_icon =
                        crate::toolbar_icons::icon(crate::toolbar_icons::ToolbarIcon::Shift);
                    shift_icon.set_size_request(24, 24);
                    button.set_child(Some(&shift_icon));
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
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
                    button.set_size_request(-1, key_height);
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
                        button.add_css_class("vk-key-active");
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
                        label.set_max_width_chars(10);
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
                    button.add_css_class("vk-clip-icon");
                    let icon = if clipboard_paused {
                        crate::toolbar_icons::ToolbarIcon::Play
                    } else {
                        crate::toolbar_icons::ToolbarIcon::Pause
                    };
                    button.set_child(Some(&crate::toolbar_icons::icon_sized(icon, 22)));
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::ClipManage => {
                    button.add_css_class("vk-clip-icon");
                    let pencil = crate::toolbar_icons::icon_sized(
                        crate::toolbar_icons::ToolbarIcon::Pencil,
                        22,
                    );
                    button.set_child(Some(&pencil));
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::ClipPausedBanner => {
                    button.add_css_class("vk-key-paused");
                    button.set_size_request(-1, key_height)
                }
                KeyKind::ClipClear | KeyKind::ClipFilter => {
                    button.add_css_class("vk-clip-chip");
                    ellipsize_button_label(&button, 16);
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::PageTitle => {
                    button.add_css_class("vk-page-title");
                    align_page_label(&button, rtl_text);
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::SectionLabel => {
                    button.add_css_class("vk-section-label");
                    align_page_label(&button, rtl_text);
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::ClipEmpty => {
                    button.add_css_class("vk-clip-empty");
                    if let Some(label) = button
                        .child()
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                    {
                        label.set_wrap(true);
                        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                        label.set_max_width_chars(44);
                        label.set_justify(gtk::Justification::Center);
                        label.set_xalign(0.5);
                    }
                }
                KeyKind::ClipSpacer => {
                    button.add_css_class("vk-clip-spacer");
                    button.set_can_target(false);
                    button.update_property(&[gtk::accessible::Property::Label("")]);
                }
                KeyKind::ClipPagePrev | KeyKind::ClipPageNext => {
                    button.add_css_class("vk-page-chip");
                    set_ltr_text(&button);
                    button.set_size_request(-1, 30)
                }
                KeyKind::ClipPageIndicator => {
                    button.add_css_class("vk-page-chip");
                    set_ltr_text(&button);
                    ellipsize_button_label(&button, 8);
                    button.set_size_request(-1, 30)
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Search) => {
                    button.add_css_class("vk-search-bar");
                    button.set_child(Some(&crate::toolbar_icons::icon_label(
                        crate::toolbar_icons::ToolbarIcon::Search,
                        &spec.label,
                        20,
                    )));
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerSearch) => {
                    button.add_css_class("vk-search-bar");
                    button.set_child(Some(&crate::toolbar_icons::icon_label(
                        crate::toolbar_icons::ToolbarIcon::Search,
                        &spec.label,
                        20,
                    )));
                    button.set_tooltip_text(Some(emoji_tabs.4.emoji_sticker_search));
                    button.update_property(&[gtk::accessible::Property::Label(
                        emoji_tabs.4.emoji_sticker_search,
                    )]);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Recent) => {
                    button.add_css_class("vk-emoji-clock");
                    button.set_child(Some(&crate::toolbar_icons::icon_sized(
                        crate::toolbar_icons::ToolbarIcon::Clock,
                        22,
                    )));
                    if matches!(emoji_tabs.0, crate::emoji_ui::EmojiView::Recent) {
                        button.add_css_class("vk-tab-active");
                    }
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::Emoji(action) if crate::emoji_ui::is_bottom_tab(action) => {
                    button.add_css_class("vk-emoji-bottom-tab");
                    if matches!(
                        action,
                        crate::emoji_ui::EmojiAction::EmojiTab
                            | crate::emoji_ui::EmojiAction::StickerTab
                    ) {
                        button.add_css_class("vk-emoji-glyph");
                        crate::emoji_font::apply_button_font(&button);
                    } else if matches!(action, crate::emoji_ui::EmojiAction::KaomojiTab) {
                        // The `:-)` kaomoji face keeps its left-to-right order
                        // on the right-to-left keyboard.
                        set_ltr_text(&button);
                    }
                    if crate::emoji_ui::is_active_tab(
                        action,
                        &emoji_tabs.0,
                        emoji_tabs.1,
                        emoji_tabs.2,
                    ) {
                        button.add_css_class("vk-tab-active");
                    }
                    let tip = match action {
                        crate::emoji_ui::EmojiAction::KaomojiTab => ":-)",
                        crate::emoji_ui::EmojiAction::EmojiTab => emoji_tabs.4.emoji_tooltip,
                        crate::emoji_ui::EmojiAction::StickerTab => emoji_tabs.4.emoji_sticker_tab,
                        crate::emoji_ui::EmojiAction::GifTab => emoji_tabs.4.emoji_gif_tab,
                        _ => "",
                    };
                    if !tip.is_empty() {
                        button.set_tooltip_text(Some(tip));
                    }
                    button.update_property(&[gtk::accessible::Property::Label(tip)]);
                }
                KeyKind::Emoji(action @ crate::emoji_ui::EmojiAction::KaomojiCategory(_)) => {
                    button.add_css_class("vk-kaomoji-chip");
                    if crate::emoji_ui::is_active_tab(
                        action,
                        &emoji_tabs.0,
                        emoji_tabs.1,
                        emoji_tabs.2,
                    ) {
                        button.add_css_class("vk-tab-active");
                    }
                    ellipsize_button_label(&button, 10);
                    button.set_tooltip_text(Some(&spec.label));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { emoji, .. }) => {
                    button.set_size_request(78, key_height);
                    if *emoji {
                        // Emoji glyphs (including ZWJ sequences and skin
                        // variants) must never be ellipsized into "…"; the
                        // larger emoji font comes from `.vk-emoji-key`.
                        button.add_css_class("vk-emoji-key");
                        crate::emoji_font::apply_button_font(&button);
                    } else {
                        button.add_css_class("vk-kaomoji-key");
                        button.set_direction(gtk::TextDirection::Ltr);
                        if let Some(label) = button
                            .child()
                            .and_then(|child| child.downcast::<gtk::Label>().ok())
                        {
                            label.set_direction(gtk::TextDirection::Ltr);
                            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                            label.set_max_width_chars(14);
                        }
                        button.set_tooltip_text(Some(&spec.label));
                    }
                }
                KeyKind::Emoji(
                    crate::emoji_ui::EmojiAction::Prev | crate::emoji_ui::EmojiAction::Next,
                ) => {
                    button.add_css_class("vk-emoji-page-key");
                    set_ltr_text(&button);
                    button.set_tooltip_text(Some(&spec.label));
                }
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
                    button.set_size_request(34, key_height);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerPick { path, name }) => {
                    button.add_css_class("vk-sticker-card");
                    button.set_size_request(88, key_height.max(54));
                    let picture = gtk::Picture::for_filename(path);
                    picture.set_content_fit(gtk::ContentFit::Contain);
                    picture.set_can_shrink(true);
                    picture.set_can_target(false);
                    picture.set_size_request(72, 44);
                    button.set_child(Some(&picture));
                    button.set_tooltip_text(Some(name));
                    button.update_property(&[gtk::accessible::Property::Label(name)]);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerOnlinePick { url, title }) => {
                    button.add_css_class("vk-sticker-card");
                    button.set_size_request(88, key_height.max(54));
                    let preview = state
                        .try_borrow()
                        .ok()
                        .and_then(|st| st.sticker_previews.get(url).cloned());
                    if let Some(texture) = preview {
                        let picture = gtk::Picture::for_paintable(&texture);
                        picture.set_content_fit(gtk::ContentFit::Contain);
                        picture.set_can_shrink(true);
                        picture.set_can_target(false);
                        picture.set_size_request(72, 44);
                        button.set_child(Some(&picture));
                    } else {
                        ellipsize_button_label(&button, 8);
                    }
                    button.set_tooltip_text(Some(title));
                    button.update_property(&[gtk::accessible::Property::Label(title)]);
                }
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifPick { url, .. }) => {
                    button.add_css_class("vk-gif-card");
                    button.set_size_request(150, key_height);
                    let preview = state
                        .try_borrow()
                        .ok()
                        .and_then(|st| st.gif_previews.get(url).cloned());
                    if let Some(texture) = preview {
                        // Real thumbnail: the preview image beside the title.
                        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                        content.set_valign(gtk::Align::Center);
                        let picture = gtk::Picture::for_paintable(&texture);
                        picture.set_content_fit(gtk::ContentFit::Cover);
                        picture.set_size_request(52, 26);
                        picture.set_can_shrink(true);
                        let label = gtk::Label::new(Some(&spec.label));
                        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        label.set_max_width_chars(11);
                        label.set_halign(gtk::Align::Start);
                        label.set_hexpand(true);
                        content.append(&picture);
                        content.append(&label);
                        button.set_child(Some(&content));
                    } else {
                        ellipsize_button_label(&button, 16);
                    }
                    button.set_tooltip_text(Some(state.borrow().strings.emoji_gif_tap));
                    button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                }
                KeyKind::Emoji(_) => button.set_size_request(84, key_height),
                KeyKind::SymbolsPage(_) | KeyKind::LettersPage => {
                    if page == Page::Emoji {
                        button.add_css_class("vk-emoji-letter-tab");
                    }
                    button.set_size_request(-1, key_height);
                }
                KeyKind::ArabicStyle => {
                    button.set_size_request(46, key_height);
                    button.add_css_class("vk-key-special");
                    button.add_css_class("vk-lang-key");
                    button.set_tooltip_text(Some(state.borrow().strings.arabic_style_tooltip));
                }
                KeyKind::Text(text) if text == " " => button.set_size_request(200, key_height),
                KeyKind::Text(text) => {
                    if is_clipboard_page && text != " " {
                        button.add_css_class("vk-clip-card");
                        configure_clip_card_label(&button, &spec.label);
                    }
                }
            }
            // Gboard-style palette classes: teal special keys, rounded pills
            // at the bottom corners and a white line globe for the language
            // switch. The row direction stays left-to-right as in the images.
            let on_bottom = style == RowStyle::Bottom;
            if spec.label.contains('\n') {
                button.add_css_class("vk-key-two-line");
            }
            match &spec.kind {
                KeyKind::Shift
                | KeyKind::Control(ControlKey::Backspace)
                | KeyKind::Control(ControlKey::Delete) => {
                    button.add_css_class("vk-key-special");
                    button.add_css_class("vk-key-glyph");
                }
                KeyKind::Control(ControlKey::Enter) => {
                    button.add_css_class("vk-key-special");
                    button.add_css_class("vk-key-glyph");
                    if on_bottom {
                        button.add_css_class("vk-key-pill");
                    }
                }
                KeyKind::SymbolsPage(_) | KeyKind::LettersPage if page == Page::Emoji => {}
                KeyKind::SymbolsPage(_) | KeyKind::LettersPage => {
                    button.add_css_class("vk-key-special");
                    if on_bottom {
                        button.add_css_class("vk-key-pill");
                    }
                }
                KeyKind::SwitchLayout if on_bottom => {
                    let globe =
                        crate::toolbar_icons::icon(crate::toolbar_icons::ToolbarIcon::Globe);
                    globe.set_size_request(22, 22);
                    button.set_child(Some(&globe));
                }
                KeyKind::Text(text)
                    if on_bottom && matches!(text.as_str(), "." | "," | "،" | "«" | "»") =>
                {
                    button.add_css_class("vk-key-special");
                    if matches!(text.as_str(), "," | "،") {
                        button.add_css_class("vk-emoji-comma");
                    }
                }
                _ => {}
            }
            let gboard_width_value = gboard_width(
                spec,
                col_index,
                row,
                style,
                RowMetrics {
                    key_spacing,
                    content_px,
                    scale,
                    split_keyboard,
                },
            );
            if style != RowStyle::Centered && !in_edit_grid {
                // Every key box takes its explicit width and page height; the
                // row centers inside the configured keyboard width.
                button.set_size_request(
                    gboard_width_value.unwrap_or(-1),
                    page_key_height(&spec.kind, key_height, page),
                );
                button.set_halign(gtk::Align::Center);
                button.set_valign(gtk::Align::Center);
            }
            // Every key on the letter page (letters, numbers, Shift,
            // Backspace, bottom-row keys) stretches to the full height of
            // its row so all keys share one height like the reference
            // keyboard, leaving only the small row gap between rows.
            let fill_row = page == Page::Letters;
            if fill_row && style != RowStyle::Centered && !in_edit_grid {
                button.set_size_request(gboard_width_value.unwrap_or(-1), -1);
                button.set_valign(gtk::Align::Fill);
                button.set_vexpand(true);
            }
            if matches!(&spec.kind, KeyKind::Text(_))
                && spec.label.chars().count() > 1
                && !spec.label.contains('\n')
            {
                button.add_css_class("vk-key-fit");
            }
            if let KeyKind::Text(_) = &spec.kind {
                button.set_tooltip_text(None);
            }
            let alt_key = match &spec.kind {
                KeyKind::Text(text) => text.as_str(),
                _ => spec.label.as_str(),
            };
            let mut alternates_for_key: Vec<String> = if long_press {
                alternates.get(alt_key).cloned().unwrap_or_default()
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
            // Shared between the repeat and drag handlers of this key so a
            // held-and-dragged key never repeats or sends a tap.
            let dragged = std::rc::Rc::new(std::cell::Cell::new(false));
            if is_clipboard_page
                && long_press
                && let KeyKind::Text(text) = &spec.kind
                && !text.is_empty()
                && text != " "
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
                attach_repeat(&button, state, &spec.kind, Rc::clone(&dragged));
            } else if matches!(spec.kind, KeyKind::Shift) {
                attach_shift_tap(&button, state, &spec.kind);
            } else {
                let click_state = Rc::clone(state);
                let kind = spec.kind.clone();
                button.connect_clicked(move |_| on_key_clicked(&click_state, &kind));
            }
            if gestures {
                attach_gestures(&button, state, &spec.kind, Rc::clone(&dragged));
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
            attach_ripple(&button);
            // Print the secondary symbol in the top corner of the key like the
            // reference keyboard (percent, at sign, brackets, ...); the same
            // symbols are the first options of the long-press popup.
            let hint = alternates_for_key.first().cloned();
            if let Some(symbol) = hint.as_deref()
                && long_press
                && page == Page::Letters
                && matches!(spec.kind, KeyKind::Text(_))
                && spec.label.chars().any(|ch| ch.is_alphabetic())
            {
                let mut chars = symbol.chars();
                let single = chars.next().is_some() && chars.next().is_none();
                if single && !symbol.chars().any(|ch| ch.is_alphanumeric()) && symbol != spec.label
                {
                    attach_key_hint(&button, symbol);
                }
            }
            let cell: gtk::Widget = button.clone().upcast();
            cell.set_valign(if fill_row {
                gtk::Align::Fill
            } else {
                gtk::Align::Center
            });
            cells.push(cell);
            if in_edit_grid {
                edit_grid_buttons.push(button.clone());
            }
            widgets.push(KeyWidget {
                row: row_index,
                col: col_index,
                label: spec.label.clone(),
                hint,
                kind: spec.kind.clone(),
                button,
            });
        }
        if in_edit_grid {
            // Mounted as one spanning grid after the loop.
            continue;
        }
        let row_box = assemble_row(&cells, style, key_spacing, split_keyboard);
        if edit_grid {
            edit_utility_row = Some(row_box);
        } else if scroll_all {
            scroll_content.append(&row_box);
        } else if let Some((first, last)) = emoji_bounds {
            if row_index < first {
                top_fixed.append(&row_box);
            } else if row_index <= last {
                scroll_content.append(&row_box);
            } else {
                bottom_fixed.append(&row_box);
            }
        } else {
            rows_box.append(&row_box);
        }
    }
    if edit_grid {
        if !edit_grid_buttons.is_empty() {
            let grid = build_edit_grid(
                &edit_grid_buttons,
                content_px * scale,
                key_spacing,
                key_height,
            );
            scroll_content.append(&grid);
        }
        if let Some(row) = edit_utility_row {
            scroll_content.append(&row);
        }
    }
    if any_scroll {
        if top_fixed.first_child().is_some() {
            rows_box.append(&top_fixed);
        }
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_vexpand(true);
        scroller.set_hexpand(true);
        scroller.set_overlay_scrolling(true);
        scroller.set_kinetic_scrolling(true);
        scroller.add_css_class("vk-page-scroll");
        scroller.set_child(Some(&scroll_content));
        // Touch/mouse drag scrolling in addition to the mouse wheel, so the
        // clipboard list can be pulled down with a finger or the cursor.
        let adj = scroller.vadjustment();
        if current_page == Page::Clipboard {
            CLIPBOARD_ADJ.with(|slot| {
                *slot.borrow_mut() = Some(adj.clone());
            });
        }
        let drag = gtk::GestureDrag::new();
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        let adj_drag = adj.clone();
        drag.connect_drag_update(move |_, _, dy| {
            adj_drag.set_value(adj_drag.value() - dy);
        });
        scroller.add_controller(drag);
        let key_scroll = gtk::EventControllerKey::new();
        let adj_key = adj.clone();
        key_scroll.connect_key_pressed(move |_, key, _, _| {
            let page = adj_key.page_increment().max(20.0);
            let step = match key {
                gtk::gdk::Key::Up => 24.0,
                gtk::gdk::Key::Down => -24.0,
                gtk::gdk::Key::Page_Up => page,
                gtk::gdk::Key::Page_Down => -page,
                _ => return gtk::glib::Propagation::Proceed,
            };
            adj_key.set_value(adj_key.value() + step);
            gtk::glib::Propagation::Stop
        });
        scroller.add_controller(key_scroll);
        rows_box.append(&scroller);
        if bottom_fixed.first_child().is_some() {
            rows_box.append(&bottom_fixed);
        }
    }

    sync_toolbar_state(state, widgets, &lang_label, lang_tooltip, show_toolbar_lang);
    schedule_geometry(state);
}

/// Put a small secondary-symbol label in the top-end corner of a key while
/// keeping the main label centered in the full button area.
fn attach_key_hint(button: &Button, hint: &str) {
    let Some(main) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    main.set_halign(gtk::Align::Center);
    main.set_valign(gtk::Align::Center);
    main.set_hexpand(true);
    main.set_vexpand(true);
    let overlay = gtk::Overlay::new();
    // Detach the label from the button before reparenting it into the
    // overlay; GTK4 refuses to add a widget that still has a parent, which
    // would leave the button without its main label.
    button.set_child(None::<&gtk::Widget>);
    overlay.set_child(Some(&main));
    let badge = gtk::Label::new(Some(hint));
    badge.add_css_class("vk-key-hint");
    badge.set_halign(gtk::Align::End);
    badge.set_valign(gtk::Align::Start);
    badge.set_margin_end(5);
    badge.set_margin_top(1);
    badge.set_can_target(false);
    overlay.add_overlay(&badge);
    button.set_child(Some(&overlay));
}

/// Render a label with punctuation such as paging arrows and indicators in
/// left-to-right order even on the right-to-left Arabic keyboard.
fn set_ltr_text(button: &Button) {
    button.set_direction(gtk::TextDirection::Ltr);
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    {
        label.set_direction(gtk::TextDirection::Ltr);
    }
}

/// Align page titles and section labels to the start side of the text
/// direction: right in Arabic/rtl layouts, left otherwise. The label direction
/// is pinned to LTR so `xalign` is not mirrored.
fn align_page_label(button: &Button, rtl: bool) {
    let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    label.set_direction(gtk::TextDirection::Ltr);
    label.set_xalign(if rtl { 1.0 } else { 0.0 });
    label.set_justify(if rtl {
        gtk::Justification::Right
    } else {
        gtk::Justification::Left
    });
    label.set_halign(gtk::Align::Fill);
    label.set_hexpand(true);
}

/// Minimum box height of a page-specific key (cards, chips, headers and
/// labels are taller or shorter than a normal key).
fn page_key_height(kind: &KeyKind, key_height: i32, page: Page) -> i32 {
    use crate::emoji_ui::EmojiAction;
    match kind {
        KeyKind::ClipManage | KeyKind::ClipPause => (key_height + 4).max(38),
        KeyKind::ClipClear | KeyKind::ClipFilter => (key_height - 2).max(30),
        KeyKind::PageTitle => (key_height + 2).max(34),
        KeyKind::SectionLabel => 24,
        KeyKind::ClipEmpty => (key_height * 2 - 2).max(56),
        KeyKind::ClipSpacer => clip_card_height(key_height),
        KeyKind::ClipPagePrev | KeyKind::ClipPageNext | KeyKind::ClipPageIndicator => 30,
        KeyKind::Text(text) if page == Page::Clipboard && text != " " => {
            clip_card_height(key_height)
        }
        KeyKind::Emoji(EmojiAction::Search) | KeyKind::Emoji(EmojiAction::Recent) => {
            (key_height + 6).max(38)
        }
        KeyKind::Emoji(EmojiAction::KaomojiCategory(_)) => 30,
        KeyKind::Emoji(EmojiAction::Pick { emoji: false, .. }) => (key_height + 6).max(38),
        _ => key_height,
    }
}

fn clip_card_height(key_height: i32) -> i32 {
    (key_height * 2 - 4).max(56)
}

/// Card text wraps over up to three lines inside the button, aligned to the
/// text direction of the entry itself.
fn configure_clip_card_label(button: &Button, text: &str) {
    let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    let rtl = text.chars().any(|ch| {
        matches!(ch as u32,
            0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
    });
    label.set_direction(gtk::TextDirection::Ltr);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_lines(3);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(24);
    label.set_justify(if rtl {
        gtk::Justification::Right
    } else {
        gtk::Justification::Left
    });
    label.set_xalign(if rtl { 1.0 } else { 0.0 });
    label.set_halign(gtk::Align::Fill);
    label.set_hexpand(true);
}

/// Mount the eleven text-editing keys in the Gboard four-column spanning
/// grid: tall Left/Right arrows, Up/Select/Down, All/Copy/Paste and the
/// Home/End/Backspace bottom row.
fn build_edit_grid(
    buttons: &[Button],
    total_width: f32,
    key_spacing: i32,
    key_height: i32,
) -> gtk::Grid {
    use crate::toolbar_icons::ToolbarIcon;
    // (column, row, column span, row span) in an eight-column grid.
    const SLOTS: [(i32, i32, i32, i32); 11] = [
        (0, 0, 2, 3),
        (2, 0, 2, 1),
        (2, 1, 2, 1),
        (2, 2, 2, 1),
        (4, 0, 2, 3),
        (6, 0, 2, 1),
        (6, 1, 2, 1),
        (6, 2, 2, 1),
        (0, 3, 3, 1),
        (3, 3, 3, 1),
        (6, 3, 2, 1),
    ];
    let grid = gtk::Grid::new();
    grid.set_direction(gtk::TextDirection::Ltr);
    grid.set_column_homogeneous(true);
    grid.set_column_spacing(key_spacing.max(0) as u32);
    grid.set_row_spacing(key_spacing.max(0) as u32);
    grid.set_halign(gtk::Align::Center);
    grid.set_size_request(total_width.round().max(1.0) as i32, -1);
    let row_h = ((key_height as f32) * 1.7).round().max(50.0) as i32;
    let bottom_h = key_height.max(44);
    for (index, button) in buttons.iter().take(11).enumerate() {
        let (col, row, col_span, row_span) = SLOTS[index];
        let tip = button
            .label()
            .map(|text| text.to_string())
            .unwrap_or_default();
        if row == 3 {
            button.set_size_request(-1, bottom_h);
        } else if row_span == 1 {
            button.set_size_request(-1, row_h);
        } else {
            button.set_size_request(-1, -1);
        }
        button.set_hexpand(true);
        button.set_vexpand(true);
        button.set_halign(gtk::Align::Fill);
        button.set_valign(gtk::Align::Fill);
        let icon = match index {
            0 => Some((ToolbarIcon::ChevronLeft, 36)),
            1 => Some((ToolbarIcon::ArrowUp, 26)),
            3 => Some((ToolbarIcon::ArrowDown, 26)),
            4 => Some((ToolbarIcon::ChevronRight, 36)),
            8 => Some((ToolbarIcon::Home, 24)),
            9 => Some((ToolbarIcon::End, 24)),
            _ => None,
        };
        if let Some((kind, size)) = icon {
            button.set_child(Some(&crate::toolbar_icons::icon_sized(kind, size)));
            if matches!(index, 0 | 1 | 3 | 4 | 8 | 9) {
                button.add_css_class("vk-edit-arrow");
            }
        }
        if matches!(index, 0 | 4) {
            button.add_css_class("vk-edit-big");
        }
        if matches!(index, 5..=7) {
            button.add_css_class("vk-key-special");
        }
        if !tip.is_empty() {
            button.set_tooltip_text(Some(&tip));
            button.update_property(&[gtk::accessible::Property::Label(&tip)]);
        }
        grid.attach(button, col, row, col_span, row_span);
    }
    grid
}

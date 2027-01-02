//! Keyboard row construction: sizes, widgets and page scrolling.

use super::*;

mod finish;
mod helpers;
mod key_style;
mod scroll;
mod suggestion_strip;

use finish::finish_rows;
use helpers::*;
use key_style::{KeyStyle, apply_key_style};
pub(crate) use scroll::clear_clipboard_scroll;
#[cfg(target_os = "windows")]
pub(crate) use scroll::scroll_clipboard;
use suggestion_strip::build_gif_suggestion_strip;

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
            let strip = build_gif_suggestion_strip(state, row);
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
        let key_style = KeyStyle {
            page,
            style,
            key_height,
            shift_active,
            clipboard_paused,
            modifier_states,
            newline_tooltip,
            lang_tooltip,
            emoji_tabs: &emoji_tabs,
            edit_select,
            edit_terminal,
            is_clipboard_page,
            rtl_text,
            state,
        };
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
            apply_key_style(&button, spec, &key_style);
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
    finish_rows(
        &rows_box,
        &scroll_content,
        &top_fixed,
        &bottom_fixed,
        edit_grid,
        &edit_grid_buttons,
        edit_utility_row,
        any_scroll,
        current_page,
        content_px,
        scale,
        key_spacing,
        key_height,
    );
    sync_toolbar_state(state, widgets, &lang_label, lang_tooltip, show_toolbar_lang);
    schedule_geometry(state);
}

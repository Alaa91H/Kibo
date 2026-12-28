//! Dynamic key rows, key-click handling and test geometry reports.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4 as gtk;
use gtk4::Button;
use gtk4::gdk::prelude::PopupExt as _;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use kibo_core::history::summarize;
use kibo_core::keys::display_label;
use kibo_platform::inject::{ControlKey, InjectAction, InjectDone, Modifier};

use crate::app::{
    AutocorrectUndo, KeyKind, KeySpec, KeyWidget, KeyboardApp, Page, codepoints, escape,
};

/// Hold time before a held key starts repeating (space, Backspace, Delete,
/// arrows only; alternates use the configured long-press delay instead).
const REPEAT_DELAY_MS: u64 = 450;
/// Interval between repeated key taps.
const REPEAT_INTERVAL_MS: u64 = 70;
/// Extra gap in the middle of each key row for the split layout (KBoard K3).
const SPLIT_GAP_PX: i32 = 36;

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

/// Side keys (Shift, Backspace) take 1.5 key units on a Gboard-style row.
const SIDE_KEY_RATIO: f32 = 1.5;
/// Width of the punctuation and period keys in the bottom row.
const PUNCT_KEY_WIDTH: i32 = 62;
/// Width of the Enter key in the bottom row.
const ENTER_KEY_WIDTH: i32 = 82;
/// Width of the optional new-line key placed directly under Enter.
const NEWLINE_KEY_WIDTH: i32 = ENTER_KEY_WIDTH;
/// Content width of the window (768 px minus the two 8 px side margins).
const ROW_WIDTH_PX: f32 = 752.0;

/// How one key row is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowStyle {
    /// Gboard bottom row: punctuation, wide space bar, period, Enter.
    Bottom,
    /// Gboard letter row with Shift and/or Backspace at the ends.
    Sided { left: bool, right: bool },
    /// Gboard equal-width key grid that fills the window width.
    Grid,
    /// Natural-width keys centered in the row (emoji, clipboard, panels).
    Centered,
    /// Single optional new-line key aligned with the Enter key on the right.
    End,
    /// Equal-width bottom row with the language key beside Space.
    CompactBottom,
}

fn row_style(row: &[KeySpec], gboard: bool) -> RowStyle {
    let has_space = row
        .iter()
        .any(|key| matches!(&key.kind, KeyKind::Text(text) if text == " "));
    let has_enter = row
        .iter()
        .any(|key| matches!(key.kind, KeyKind::Control(ControlKey::Enter)));
    if gboard && has_space && has_enter {
        if row
            .iter()
            .any(|key| matches!(key.kind, KeyKind::SwitchLayout))
        {
            return RowStyle::CompactBottom;
        }
        return RowStyle::Bottom;
    }
    if row.len() == 1 && matches!(row[0].kind, KeyKind::NewLine) {
        return RowStyle::End;
    }
    if gboard {
        let left = matches!(row.first().map(|key| &key.kind), Some(KeyKind::Shift));
        let right = matches!(
            row.last().map(|key| &key.kind),
            Some(KeyKind::Control(ControlKey::Backspace))
        );
        if left || right {
            return RowStyle::Sided { left, right };
        }
        return RowStyle::Grid;
    }
    RowStyle::Centered
}

/// True when `row` is the staggered second letter row: all plain text keys and
/// one key shorter than a plain previous row. Returns the inset in pixels.
fn stagger_inset(row: &[KeySpec], prev: Option<&[KeySpec]>) -> Option<i32> {
    let plain = |keys: &[KeySpec]| {
        !keys.is_empty()
            && keys
                .iter()
                .all(|key| matches!(key.kind, KeyKind::Text(_)) && key.label != " ")
    };
    if !plain(row) {
        return None;
    }
    let prev = prev?;
    if !plain(prev) || prev.len() != row.len() + 1 {
        return None;
    }
    Some((ROW_WIDTH_PX / prev.len() as f32 / 2.0).round() as i32)
}

fn split_gap() -> gtk::Box {
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_size_request(SPLIT_GAP_PX, 1);
    gap
}

/// Equal-width cells that share the width they are given.
fn filled_cells(cells: &[gtk::Widget], key_spacing: i32) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
    row.set_homogeneous(true);
    for cell in cells {
        cell.set_hexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        row.append(cell);
    }
    row
}

/// Two clusters around the split-keyboard center gap. With `equal_columns`
/// and an even split the clusters use homogeneous grid columns so the gap
/// stays on the keyboard centerline and every key keeps the same width even
/// with long labels (used by the compact bottom row). Other rows keep the
/// flexible box layout so an uneven or wide grid cannot enlarge the window.
fn split_fill(
    cells: &[gtk::Widget],
    split: usize,
    key_spacing: i32,
    equal_columns: bool,
) -> gtk::Widget {
    let left = filled_cells(&cells[..split], key_spacing);
    let right = filled_cells(&cells[split..], key_spacing);
    left.set_hexpand(true);
    right.set_hexpand(true);
    if equal_columns && split * 2 == cells.len() {
        let grid = gtk::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(u32::try_from(SPLIT_GAP_PX + 2 * key_spacing).unwrap_or(0));
        grid.set_halign(gtk::Align::Fill);
        grid.set_hexpand(true);
        grid.attach(&left, 0, 0, 1, 1);
        grid.attach(&right, 1, 0, 1, 1);
        grid.upcast()
    } else {
        let outer = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
        outer.set_halign(gtk::Align::Fill);
        outer.set_hexpand(true);
        outer.append(&left);
        outer.append(&split_gap());
        outer.append(&right);
        outer.upcast()
    }
}

/// Cells that fill the available width; with a split keyboard they form two
/// equal halves around the center gap.
fn fill_area(cells: &[gtk::Widget], key_spacing: i32, split_keyboard: bool) -> gtk::Widget {
    if split_keyboard && cells.len() >= 4 {
        split_fill(cells, cells.len() / 2, key_spacing, false)
    } else {
        filled_cells(cells, key_spacing).upcast()
    }
}

/// Width of the optional new-line key: Enter's width normally, or one cell
/// of the compact bottom row when the language key sits beside Space, so the
/// new-line key aligns with Enter there too. The compact-row contract lives
/// in `compact_row`.
fn newline_key_width(language_beside_space: bool, key_spacing: i32) -> i32 {
    if language_beside_space {
        crate::compact_row::cell_width(ROW_WIDTH_PX, key_spacing)
    } else {
        NEWLINE_KEY_WIDTH
    }
}

/// Build one key row in the style chosen by [`row_style`].
fn assemble_row(
    row: &[KeySpec],
    cells: &[gtk::Widget],
    style: RowStyle,
    key_spacing: i32,
    split_keyboard: bool,
) -> gtk::Widget {
    match style {
        RowStyle::Centered => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Center);
            let split = (split_keyboard && cells.len() >= 4).then_some(cells.len() / 2);
            for (index, cell) in cells.iter().enumerate() {
                if split == Some(index) {
                    row_box.append(&split_gap());
                }
                row_box.append(cell);
            }
            row_box.upcast()
        }
        RowStyle::Grid => fill_area(cells, key_spacing, split_keyboard),
        RowStyle::CompactBottom => {
            if split_keyboard && cells.len() >= 4 {
                split_fill(
                    cells,
                    crate::compact_row::split_index(row),
                    key_spacing,
                    true,
                )
            } else {
                filled_cells(cells, key_spacing).upcast()
            }
        }
        RowStyle::End => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::End);
            row_box.set_hexpand(true);
            for cell in cells {
                row_box.append(cell);
            }
            row_box.upcast()
        }
        RowStyle::Bottom => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Fill);
            row_box.set_hexpand(true);
            let space = row
                .iter()
                .position(|key| matches!(&key.kind, KeyKind::Text(text) if text == " "));
            for (index, cell) in cells.iter().enumerate() {
                if Some(index) == space {
                    cell.set_hexpand(true);
                    cell.set_halign(gtk::Align::Fill);
                }
                row_box.append(cell);
            }
            row_box.upcast()
        }
        RowStyle::Sided { left, right } => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Fill);
            row_box.set_hexpand(true);
            let start = usize::from(left);
            let end = cells.len().saturating_sub(usize::from(right));
            if left && let Some(cell) = cells.first() {
                cell.set_valign(gtk::Align::Fill);
                row_box.append(cell);
            }
            let inner = cells.get(start..end).unwrap_or(&[]);
            if !inner.is_empty() {
                let middle = fill_area(inner, key_spacing, split_keyboard);
                middle.set_hexpand(true);
                row_box.append(&middle);
            }
            if right && let Some(cell) = cells.last() {
                cell.set_valign(gtk::Align::Fill);
                row_box.append(cell);
            }
            row_box.upcast()
        }
    }
}

/// Width available to the keys of one row after the gaps between them.
fn row_budget(total_keys: usize, key_spacing: i32) -> f32 {
    ROW_WIDTH_PX - total_keys.saturating_sub(1) as f32 * key_spacing as f32
}

/// Width of one side key (Shift/Backspace), solved from the row budget so
/// side keys take 1.5 key units and the inner keys share the remainder. The
/// two side keys of the 13-key Arabic home row and of the 9-key English row
/// both leave the inner keys above the 48 px minimum key width.
fn side_key_width(total_keys: usize, sides: usize, key_spacing: i32) -> i32 {
    if sides == 0 || total_keys <= sides {
        return 0;
    }
    let inner = (total_keys - sides) as f32;
    let width = row_budget(total_keys, key_spacing) * SIDE_KEY_RATIO
        / (inner + SIDE_KEY_RATIO * sides as f32);
    width.floor().max(0.0) as i32
}

/// Width of a Gboard-style key, or `None` when the row layout decides.
fn gboard_width(
    spec: &KeySpec,
    col: usize,
    row: &[KeySpec],
    style: RowStyle,
    key_spacing: i32,
) -> Option<i32> {
    match style {
        RowStyle::Bottom => match &spec.kind {
            KeyKind::Control(ControlKey::Enter) => Some(ENTER_KEY_WIDTH),
            KeyKind::Text(text) if text == " " => None,
            _ => Some(PUNCT_KEY_WIDTH),
        },
        RowStyle::End => Some(NEWLINE_KEY_WIDTH),
        RowStyle::Sided { left, right } => {
            let sides = usize::from(left) + usize::from(right);
            let side = side_key_width(row.len(), sides, key_spacing);
            let left_key = col == 0 && matches!(spec.kind, KeyKind::Shift);
            let right_key = col + 1 == row.len()
                && matches!(spec.kind, KeyKind::Control(ControlKey::Backspace));
            (left_key || right_key).then_some(side)
        }
        RowStyle::Grid | RowStyle::Centered | RowStyle::CompactBottom => None,
    }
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
        split_keyboard,
        gestures,
        key_sounds,
        swipe_typing,
        lang_label,
        lang_tooltip,
        show_toolbar_lang,
        newline_width,
    ) = {
        let st = state.borrow();
        let (lang_label, lang_tooltip) = crate::app::layout_switch_state(&st);
        let show_toolbar_lang = crate::specs::shows_toolbar_language_key(
            st.page,
            st.config.keyboard.language_beside_space,
        );
        let key_spacing = st.config.keyboard.key_spacing as i32;
        let newline_width =
            newline_key_width(st.config.keyboard.language_beside_space, key_spacing);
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
            newline_width,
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
            st.page,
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
                KeyKind::NewLine => {
                    button.set_size_request(newline_width, key_height);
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
                        button.add_css_class("kibo-chip-active");
                    }
                    button.set_size_request(64, key_height);
                }
                KeyKind::Chord { .. } => button.set_size_request(58, key_height),
                KeyKind::Language(_) | KeyKind::LanguageAuto => {
                    // Native language names can be long ("Chinese
                    // (Traditional)"); a smaller font and an ellipsis keep the
                    // four-column picker inside the keyboard width.
                    button.add_css_class("kibo-lang-key");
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
                KeyKind::Voice => button.set_size_request(64, key_height),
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
                KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { emoji, .. }) => {
                    button.set_size_request(78, key_height);
                    if *emoji {
                        // Emoji glyphs (including ZWJ sequences and skin
                        // variants) must never be ellipsized into "…"; the
                        // larger emoji font comes from `.kibo-emoji-key`.
                        button.add_css_class("kibo-emoji-key");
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
                    button.add_css_class("kibo-emoji-tab");
                    if crate::emoji_ui::is_active_tab(
                        action,
                        &emoji_tabs.0,
                        emoji_tabs.1,
                        emoji_tabs.2,
                    ) {
                        button.add_css_class("kibo-tab-active");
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
                KeyKind::Text(_) => {}
            }
            if style == RowStyle::CompactBottom
                && let Some(max_chars) =
                    crate::compact_row::label_max_chars(&spec.kind, &spec.label)
                && let Some(label) = button
                    .child()
                    .and_then(|child| child.downcast::<gtk::Label>().ok())
            {
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(max_chars);
                button.add_css_class(crate::compact_row::CSS_CLASS);
                // Screen readers and other assistive tools get the full label
                // even when the visible cell is ellipsized.
                button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
                if let Some(tip) =
                    crate::compact_row::key_tooltip(&spec.kind, &spec.label, lang_tooltip)
                {
                    button.set_tooltip_text(Some(&tip));
                    button.update_property(&[gtk::accessible::Property::Description(&tip)]);
                }
            }
            let gboard_width_value = if fill_page {
                if matches!(spec.kind, KeyKind::NewLine) {
                    Some(newline_width)
                } else {
                    gboard_width(spec, col_index, row, style, key_spacing)
                }
            } else {
                None
            };
            if fill_page {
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
                        if kibo_core::digits::is_digit_text(option) {
                            *option = kibo_core::digits::styled_digits(option, true);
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
                    if sound_state.borrow().config.keyboard.key_sounds {
                        crate::sound::play_click();
                    }
                });
            }
            // Ripple: a short CSS highlight on every key press (KBoard K3).
            {
                let ripple = button.clone();
                button.connect_clicked(move |_| {
                    ripple.remove_css_class("kibo-key-ripple");
                    ripple.add_css_class("kibo-key-ripple");
                    let target = ripple.clone();
                    glib::timeout_add_local_once(Duration::from_millis(200), move || {
                        target.remove_css_class("kibo-key-ripple");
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
                label.add_css_class("kibo-alt-hint");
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
        let mode_label = if st.page == Page::Symbols {
            "abc"
        } else if st.digits_are_arabic() {
            "١٢٣"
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
            (&st.phone_button, st.page == Page::Phone),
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

/// Hold a key with alternates: after the configured delay the popup opens
/// directly above that key and stays while the finger is down. Sliding over
/// an option highlights it; releasing picks the highlighted option, or the
/// base key when no option is highlighted. A short tap sends the base key.
/// The popup disappears as soon as the finger is lifted.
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
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
    let anchor_point: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let label = label.to_string();
        let options = options.to_vec();
        let delay = Duration::from_millis(u64::from(delay_ms));
        press.connect_pressed(move |_, _, x, y| {
            fired.set(false);
            selected.set(None);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            // Remember where the finger is in window coordinates so a drag
            // can be matched against the popup options.
            let window = st.borrow().window.clone();
            if let Some(point) =
                anchor.compute_point(&window, &gtk::graphene::Point::new(x as f32, y as f32))
            {
                anchor_point.set((f64::from(point.x()), f64::from(point.y())));
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let label = label.clone();
            let options = options.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page;
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                // The page may have changed or the window may have hidden
                // while the finger was down; never open a stale popup.
                if !anchor.is_mapped() || st.borrow().page != page_at_press {
                    return;
                }
                fired_later.set(true);
                show_bubble(&st, &label, &options, &anchor);
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            selected.set(None);
            hide_bubble(&st);
        });
    }
    // While the popup is open, sliding the finger over an option highlights
    // it; the highlighted option is chosen on release.
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let st = Rc::clone(state);
        let fired_cancel = Rc::clone(&fired);
        let selected_cancel = Rc::clone(&selected);
        let st_cancel = Rc::clone(&st);
        drag.connect_cancel(move |_, _| {
            fired_cancel.set(false);
            selected_cancel.set(None);
            hide_bubble(&st_cancel);
        });
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            if !fired.get() {
                return;
            }
            let (px, py) = anchor_point.get();
            let st = st.borrow();
            let hit = bubble_option_at(&st, (px + offset_x, py + offset_y));
            selected.set(hit);
            mark_bubble_option(&st, hit);
        });
    }
    button.add_controller(drag);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = kind.clone();
        let label = label.to_string();
        let options = options.to_vec();
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let was_open = fired.replace(false);
            let choice = selected.replace(None);
            if consume_swipe(&mut st.borrow_mut()) {
                hide_bubble(&st);
                return;
            }
            if !was_open {
                on_key_clicked(&st, &kind);
                return;
            }
            // The popup closes as soon as the finger is lifted.
            hide_bubble(&st);
            match choice.and_then(|index| options.get(index).cloned()) {
                Some(option) => {
                    st.borrow().emit(&format!(
                        "KIBO bubble choose key=\"{}\" option=\"{}\"",
                        escape(&label),
                        escape(&option)
                    ));
                    if !crate::emoji_ui::handle_query_text(&st, &option) {
                        press_text(&st, &option);
                    }
                }
                None => on_key_clicked(&st, &kind),
            }
        });
    }
    button.add_controller(press);
}

/// Top-left corner of the popup surface relative to the keyboard surface.
/// The popup is a separate X11/Wayland popup surface, so its options are
/// matched by converting the pointer (keyboard window coordinates) into
/// popup-local coordinates.
fn popover_origin(popover: &gtk::Popover) -> Option<(f64, f64)> {
    let surface = popover.surface()?;
    let popup = surface.downcast::<gtk::gdk::Popup>().ok()?;
    Some((f64::from(popup.position_x()), f64::from(popup.position_y())))
}

/// Index of the bubble option under window point `point`, if any.
fn bubble_option_at(st: &KeyboardApp, point: (f64, f64)) -> Option<usize> {
    let popover = st.bubble_popover.as_ref()?;
    let (origin_x, origin_y) = popover_origin(popover)?;
    let local = (point.0 - origin_x, point.1 - origin_y);
    for (index, option) in st.bubble_buttons.iter().enumerate() {
        if let Some(rect) = option.compute_bounds(popover) {
            let x = f64::from(rect.x());
            let y = f64::from(rect.y());
            if local.0 >= x
                && local.0 <= x + f64::from(rect.width())
                && local.1 >= y
                && local.1 <= y + f64::from(rect.height())
            {
                return Some(index);
            }
        }
    }
    None
}

/// Highlight one bubble option (all others lose the selected class).
fn mark_bubble_option(st: &KeyboardApp, hit: Option<usize>) {
    for (index, option) in st.bubble_buttons.iter().enumerate() {
        if Some(index) == hit {
            option.add_css_class("kibo-alt-selected");
        } else {
            option.remove_css_class("kibo-alt-selected");
        }
    }
}

/// Hold an emoji that has skin tones: after the long-press delay a popup
/// with the default glyph and the five skin variants opens above the key and
/// stays while the finger is down. Sliding over an option highlights it;
/// releasing picks the highlighted skin (stored for that emoji and typed) or
/// the normal pick when nothing is highlighted. A short tap picks normally.
fn attach_emoji_skins(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    label: &str,
    base: &str,
    options: &[String],
    delay_ms: u32,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
    let anchor_point: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let label = label.to_string();
        let options = options.to_vec();
        let delay = Duration::from_millis(u64::from(delay_ms));
        press.connect_pressed(move |_, _, x, y| {
            fired.set(false);
            selected.set(None);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let window = st.borrow().window.clone();
            if let Some(point) =
                anchor.compute_point(&window, &gtk::graphene::Point::new(x as f32, y as f32))
            {
                anchor_point.set((f64::from(point.x()), f64::from(point.y())));
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let label = label.clone();
            let options = options.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page;
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                if !anchor.is_mapped() || st.borrow().page != page_at_press {
                    return;
                }
                fired_later.set(true);
                show_bubble(&st, &label, &options, &anchor);
                st.borrow().emit(&format!(
                    "KIBO emoji skin_popup key=\"{}\" options={} anchored=key",
                    escape(&label),
                    options.len()
                ));
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            selected.set(None);
            hide_bubble(&st);
        });
    }
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let st = Rc::clone(state);
        let fired_cancel = Rc::clone(&fired);
        let selected_cancel = Rc::clone(&selected);
        let st_cancel = Rc::clone(&st);
        drag.connect_cancel(move |_, _| {
            fired_cancel.set(false);
            selected_cancel.set(None);
            hide_bubble(&st_cancel);
        });
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            if !fired.get() {
                return;
            }
            let (px, py) = anchor_point.get();
            let st = st.borrow();
            let hit = bubble_option_at(&st, (px + offset_x, py + offset_y));
            selected.set(hit);
            mark_bubble_option(&st, hit);
        });
    }
    button.add_controller(drag);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = kind.clone();
        let label = label.to_string();
        let base = base.to_string();
        let options = options.to_vec();
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let was_open = fired.replace(false);
            let choice = selected.replace(None);
            if consume_swipe(&mut st.borrow_mut()) {
                hide_bubble(&st);
                return;
            }
            if !was_open {
                on_key_clicked(&st, &kind);
                return;
            }
            // The popup closes as soon as the finger is lifted.
            hide_bubble(&st);
            match choice {
                Some(index) => {
                    let option = options.get(index).cloned().unwrap_or_default();
                    st.borrow().emit(&format!(
                        "KIBO bubble choose key=\"{}\" option=\"{}\"",
                        escape(&label),
                        escape(&option)
                    ));
                    crate::emoji_ui::pick_skin(&st, &base, index as u8);
                }
                None => on_key_clicked(&st, &kind),
            }
        });
    }
    button.add_controller(press);
}

/// Clipboard entries: a short click types the text; holding opens a small
/// action bubble with Pin/Unpin and Delete directly above the entry. Both
/// actions save the store. A left swipe deletes the entry (`keyboard.gestures`).
fn attach_clip_entry(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    text: String,
    delay_ms: u32,
) {
    // KBoard K6: a left swipe on an entry deletes it (when `keyboard.gestures`
    // is on). A drag far enough to leave the button never fires a click.
    let swipe = gtk::GestureDrag::new();
    swipe.set_button(1);
    {
        let swipe_state = Rc::clone(state);
        let swipe_text = text.clone();
        swipe.connect_drag_end(move |_, dx, dy| {
            if !swipe_state.borrow().config.keyboard.gestures {
                return;
            }
            if kibo_core::gesture::classify_clip(dx, dy)
                == kibo_core::gesture::GestureIntent::Delete
            {
                swipe_state.borrow().emit("KIBO gesture clip_delete=1");
                hide_bubble(&swipe_state);
                click_clip_delete(&swipe_state, &swipe_text);
                // Delete rebuilt the page, so this button is gone.
            }
        });
    }
    button.add_controller(swipe);
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let text = text.clone();
        let delay = Duration::from_millis(u64::from(delay_ms.max(300)));
        press.connect_pressed(move |_, _, _, _| {
            fired.set(false);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let text = text.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page;
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                if !anchor.is_mapped() || st.borrow().page != page_at_press {
                    return;
                }
                fired_later.set(true);
                show_clip_bubble(&st, &text, &anchor);
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            hide_bubble(&st);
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
            if fired.replace(false) {
                // The bubble stays for the Pin/Delete buttons; it closes on
                // their click or on the next key click.
                return;
            }
            // KBoard port K8: long clipboard entries are pasted through the
            // system clipboard (one Ctrl+V, then restore) instead of being
            // typed key by key; short entries keep the plain typing path.
            if let KeyKind::Text(text) = &kind
                && kibo_core::clipboard_store::paste_via_clipboard(text)
            {
                crate::edit::paste_long(&st, text);
            } else {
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

fn show_clip_bubble(state: &Rc<RefCell<KeyboardApp>>, text: &str, anchor: &Button) {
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
    // Pin/Delete are real buttons, so this bubble needs pointer targets.
    open_popover(state, anchor, true);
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

/// KBoard port K7: drag gestures on the space bar (move the cursor by steps)
/// and on Backspace (delete words with Ctrl+Backspace). A tap does nothing
/// here: the normal click handler already ran. Gestures are off when
/// `keyboard.gestures` is false.
fn attach_gestures(button: &Button, state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    let which = match kind {
        KeyKind::Text(text) if text == " " => kibo_core::gesture::SpaceOrBackspace::Space,
        KeyKind::Control(ControlKey::Backspace) => kibo_core::gesture::SpaceOrBackspace::Backspace,
        _ => return,
    };
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    let st = Rc::clone(state);
    drag.connect_drag_end(move |_, dx, dy| {
        if !st.borrow().config.keyboard.gestures {
            return;
        }
        match kibo_core::gesture::classify_key(which, dx, dy) {
            kibo_core::gesture::GestureIntent::Tap
            | kibo_core::gesture::GestureIntent::None
            | kibo_core::gesture::GestureIntent::Delete => {}
            kibo_core::gesture::GestureIntent::Hide => {
                st.borrow().emit("KIBO gesture hide=1");
                crate::window::hide_window(&st);
            }
            kibo_core::gesture::GestureIntent::Cursor(steps) => {
                let direction = if steps < 0 {
                    ControlKey::Left
                } else {
                    ControlKey::Right
                };
                let count = steps
                    .unsigned_abs()
                    .min(kibo_core::gesture::MAX_CURSOR_STEPS as u32);
                let mut st = st.borrow_mut();
                st.emit(&format!(
                    "KIBO gesture cursor steps={count} direction={}",
                    if steps < 0 { "left" } else { "right" }
                ));
                st.break_word();
                crate::assist::refresh(&mut st);
                for _ in 0..count {
                    queue_injection(
                        &mut st,
                        InjectionTag::Control(direction),
                        InjectAction::TapControl(direction),
                    );
                }
            }
            kibo_core::gesture::GestureIntent::WordDelete(words) => {
                let mut st = st.borrow_mut();
                st.emit(&format!("KIBO gesture backspace words={words}"));
                st.break_word();
                crate::assist::refresh(&mut st);
                for _ in 0..words {
                    queue_injection(
                        &mut st,
                        InjectionTag::Chord {
                            mods: mods_string(&[Modifier::Ctrl]),
                            key: ControlKey::Backspace,
                        },
                        InjectAction::TapChord {
                            mods: vec![Modifier::Ctrl],
                            key: ControlKey::Backspace,
                        },
                    );
                }
            }
        }
    });
    button.add_controller(drag);
}

/// Attach the shared bubble box to a floating GtkPopover centered directly
/// above `anchor` (pointing at the key's center). No arrow is drawn: the
/// popup is one rounded pill whose middle sits on the key, and it can extend
/// past the keyboard edges like the Gboard key preview.
fn open_popover(state: &Rc<RefCell<KeyboardApp>>, anchor: &Button, interactive: bool) {
    let bubble = state.borrow().bubble_box.clone();
    if bubble.parent().is_some() {
        bubble.unparent();
    }
    let popover = gtk::Popover::new();
    popover.add_css_class("kibo-bubble-popover");
    popover.set_has_arrow(false);
    popover.set_autohide(false);
    popover.set_focusable(false);
    popover.set_can_focus(false);
    popover.set_can_target(interactive);
    popover.set_position(gtk::PositionType::Top);
    popover.set_parent(anchor);
    bubble.set_can_target(interactive);
    bubble.set_visible(true);
    popover.set_child(Some(&bubble));
    let rect = gtk::gdk::Rectangle::new(0, 0, anchor.width().max(1), anchor.height().max(1));
    popover.set_pointing_to(Some(&rect));
    popover.popup();
    state.borrow_mut().bubble_popover = Some(popover);
}

/// Show the alternate popup directly above the held key. The options are
/// display-only: the held key's gesture tracks the finger and picks the
/// highlighted option on release, so the popup stays exactly while pressed.
pub(crate) fn show_bubble(
    state: &Rc<RefCell<KeyboardApp>>,
    label: &str,
    options: &[String],
    anchor: &Button,
) {
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    let mut buttons = Vec::new();
    for option in options {
        let button = Button::with_label(&display_label(option));
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.set_can_target(false);
        button.add_css_class("kibo-key");
        button.add_css_class("kibo-alt");
        bubble.append(&button);
        buttons.push(button);
    }
    open_popover(state, anchor, false);
    {
        let mut st = state.borrow_mut();
        if let Some(previous) = st.bubble_anchor.replace(anchor.clone()) {
            previous.remove_css_class("kibo-key-long-press");
        }
        anchor.add_css_class("kibo-key-long-press");
        st.bubble_visible = true;
        st.bubble_key = label.to_string();
        st.bubble_options = options.to_vec();
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "KIBO bubble key=\"{}\" options=\"{}\" anchored=key",
            escape(label),
            escape(&options.join("|"))
        ));
    }
    schedule_geometry(state);
}

/// Hide the alternate-symbol bubble and forget its options.
pub(crate) fn hide_bubble(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let mut st = state.borrow_mut();
        if !st.bubble_visible && st.bubble_buttons.is_empty() {
            return;
        }
        st.reset_bubble();
    }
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
    /// Undo of the last inserted translation (original input typed back).
    Undo {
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

/// Drain finished injections on the GTK main loop. The injection worker wakes
/// the loop after each completion, so no periodic timer is needed.
pub(crate) fn drain_injection_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<InjectDone> = {
            let s = state.borrow();
            s.injection_rx.try_iter().collect()
        };
        for event in events {
            let mut s = state.borrow_mut();
            if let Some(tag) = s.injection_tags.remove(&event.id) {
                finish_injection(&mut s, tag, event.result);
            }
        }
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
        InjectionTag::Undo { chars } => match result {
            Ok(()) => {
                st.set_status("");
                st.emit(&format!("KIBO translate undo chars={chars} inserted=true"));
            }
            Err(err) => {
                st.emit(&format!(
                    "KIBO translate undo inserted=false error=\"{}\"",
                    escape(&err)
                ));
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

/// Digits rule (ADR-0015, keyboard part superseded by ADR-0027): internal
/// text and mixed strings convert to Latin digits through `clean_key_text`.
/// Pure digit keys may follow `keyboard.digit_style` through
/// `key_text_for_injection`.
pub(crate) fn clean_key_text(raw: &str) -> String {
    kibo_core::digits::latin_digits(raw)
}

/// One decision for what a keyboard text key types: a pure digit key keeps
/// Arabic-Indic digits only while the Arabic digit style is active for the
/// current (custom or system) Arabic-script layout; every other text stays
/// Latin so labels and injected text always agree.
pub(crate) fn key_text_for_injection(st: &KeyboardApp, raw: &str) -> String {
    if st.digits_are_arabic() && kibo_core::digits::is_digit_text(raw) {
        raw.to_string()
    } else {
        clean_key_text(raw)
    }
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
    // Digits typed from keyboard digit keys follow `keyboard.digit_style`:
    // Arabic-Indic digits are kept only for pure digit text while that style
    // is active on an Arabic-script layout; every other text path stays Latin.
    let text = {
        let st = state.borrow();
        key_text_for_injection(&st, raw)
    };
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
            // KBoard port K8: grammar and tashkeel hints for the completed word
            // (and the two-word phrase). A hint only shows a suggestion in the
            // status line; it never changes the typed text.
            if st.config.typing.grammar_hints && !typed.is_empty() {
                let tail = if st.last_word.is_empty() {
                    typed.clone()
                } else {
                    format!("{} {}", st.last_word, typed)
                };
                let hint = kibo_core::grammar::hint_for(&tail).or_else(|| {
                    kibo_core::grammar::tashkeel_for(&typed).map(|suggestion| {
                        kibo_core::grammar::Hint {
                            found: "",
                            suggestion,
                            kind: kibo_core::grammar::HintKind::Tashkeel,
                        }
                    })
                });
                if let Some(hint) = hint {
                    let suggestion = kibo_core::grammar::apply_hint_case(&typed, hint.suggestion);
                    let message = format!("{}: {}", st.strings.hint_label, suggestion);
                    st.set_status(&message);
                    st.emit(&format!(
                        "KIBO hint kind={} shown=true suggestion_chars={}",
                        hint.kind.label(),
                        suggestion.chars().count()
                    ));
                }
            }
            if st.autocorrect_enabled()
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
                flash_correction(&st);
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
            } else if st.autocorrect_enabled()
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
                flash_correction(&st);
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
                flash_correction(&st);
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

/// Brief highlight on the window background when a correction or shortcut
/// replaced the typed word (`.kibo-correct-flash`, KBoard K3). The window
/// background stays visible around the keys, unlike the suggestion strip
/// which is hidden when there are no suggestions.
fn flash_correction(st: &KeyboardApp) {
    st.window.remove_css_class("kibo-correct-flash");
    st.window.add_css_class("kibo-correct-flash");
    let target = st.window.clone();
    glib::timeout_add_local_once(Duration::from_millis(300), move || {
        target.remove_css_class("kibo-correct-flash");
    });
}

/// True while a swipe that passed the threshold owns the current release;
/// consumes the flag so only one click can be suppressed.
fn consume_swipe(st: &mut KeyboardApp) -> bool {
    match st.swipe_suppress_until.take() {
        Some(until) => std::time::Instant::now() < until,
        None => false,
    }
}

/// Insert already-decided text (swipe word, voice transcript, gamepad space)
/// through the same typing pipeline as a key press, then queue it.
pub(crate) fn insert_committed(st: &mut KeyboardApp, text: String) {
    st.tracker.on_text(&text);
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

fn on_key_clicked(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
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
    if state.borrow().config.keyboard.haptics {
        let _ = kibo_platform::haptics::pulse();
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
            let text = {
                let st = state.borrow();
                key_text_for_injection(&st, raw)
            };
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
        KeyKind::LanguagePagePrev => crate::translator::prev_language_page(state),
        KeyKind::LanguagePageNext => crate::translator::next_language_page(state),
        KeyKind::LanguagePageIndicator => {}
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
        ("phone", &st.phone_button),
        ("tr", &st.translate_button),
        ("settings", &st.settings_button),
    ];
    if st.lang_button.get_visible() {
        buttons.push(("lang", &st.lang_button));
    }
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
        if button.get_visible()
            && let Some(bounds) = button.compute_bounds(window)
        {
            extra.push(format!(
                "KIBO button name=sugg{index} x={:.0} y={:.0}",
                bounds.x() + bounds.width() / 2.0,
                bounds.y() + bounds.height() / 2.0
            ));
        }
    }
    if let Some(bounds) = st.toolbar.compute_bounds(window) {
        extra.push(format!(
            "KIBO button name=toolbar x={:.0} y={:.0}",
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

    fn text_spec(label: &str) -> KeySpec {
        KeySpec {
            kind: KeyKind::Text(label.to_string()),
            label: label.to_string(),
        }
    }

    #[test]
    fn gboard_row_styles_are_chosen_per_row_shape() {
        let plain = |labels: &[&str]| labels.iter().map(|l| text_spec(l)).collect::<Vec<_>>();
        let row = plain(&["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"]);
        assert_eq!(row_style(&row, true), RowStyle::Grid);
        assert_eq!(row_style(&row, false), RowStyle::Centered);
        // Second letter row: one key shorter, all plain text.
        let second = plain(&["a", "s", "d", "f", "g", "h", "j", "k", "l"]);
        assert_eq!(stagger_inset(&second, Some(&row)), Some(38));
        assert_eq!(stagger_inset(&row, Some(&second)), None);
        // Number row on top of a QWERTY row: same length, no stagger.
        assert_eq!(stagger_inset(&row, Some(&row)), None);
        // Row with Shift and Backspace at the ends.
        let mut home = plain(&["z", "x", "c", "v", "b", "n", "m"]);
        home.insert(
            0,
            KeySpec {
                kind: KeyKind::Shift,
                label: "⇧".into(),
            },
        );
        home.push(KeySpec {
            kind: KeyKind::Control(ControlKey::Backspace),
            label: "⌫".into(),
        });
        assert_eq!(
            row_style(&home, true),
            RowStyle::Sided {
                left: true,
                right: true
            }
        );
        assert_eq!(stagger_inset(&home, Some(&second)), None);
        assert_eq!(
            gboard_width(&home[0], 0, &home, row_style(&home, true), 4),
            Some(108)
        );
        assert_eq!(
            gboard_width(
                home.last().unwrap_or(&home[0]),
                home.len() - 1,
                &home,
                row_style(&home, true),
                4
            ),
            Some(108)
        );
        // Bottom row: punctuation, space, period, Enter.
        let bottom = vec![
            text_spec(","),
            text_spec(" "),
            text_spec("."),
            KeySpec {
                kind: KeyKind::Control(ControlKey::Enter),
                label: "⏎".into(),
            },
        ];
        let style = row_style(&bottom, true);
        assert_eq!(style, RowStyle::Bottom);
        assert_eq!(gboard_width(&bottom[0], 0, &bottom, style, 4), Some(62));
        assert_eq!(gboard_width(&bottom[1], 1, &bottom, style, 4), None);
        assert_eq!(gboard_width(&bottom[3], 3, &bottom, style, 4), Some(82));
        // Compact bottom row: every key, Space included, shares the width.
        let mut compact = plain(&[",", "?", "", " ", ".", "!", ";"]);
        compact[2] = KeySpec {
            kind: KeyKind::SwitchLayout,
            label: "EN ⇄".into(),
        };
        compact.push(KeySpec {
            kind: KeyKind::Control(ControlKey::Enter),
            label: "⏎".into(),
        });
        let style = row_style(&compact, true);
        assert_eq!(style, RowStyle::CompactBottom);
        for (col, key) in compact.iter().enumerate() {
            assert_eq!(gboard_width(key, col, &compact, style, 4), None, "{col}");
        }
        // Only 8 cells at 90.5 px each inside the 752 px budget.
        let cell = row_budget(compact.len(), 4) / compact.len() as f32;
        assert!((cell - 90.5).abs() < 0.01, "compact cell {cell}");
        // Split mode leaves the language key and Space in the same cluster,
        // with four keys on each side.
        assert_eq!(crate::compact_row::split_index(&compact), 4);
        assert_eq!(compact.len(), 8);
        assert!(matches!(&compact[2].kind, KeyKind::SwitchLayout));
        assert!(matches!(&compact[3].kind, KeyKind::Text(text) if text == " "));
        // Dense Arabic-style row (Shift + 10 letters + Backspace).
        let mut ara = vec![KeySpec {
            kind: KeyKind::Shift,
            label: "⇧".into(),
        }];
        ara.extend(plain(&["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح"]));
        ara.push(KeySpec {
            kind: KeyKind::Control(ControlKey::Backspace),
            label: "⌫".into(),
        });
        let style = row_style(&ara, true);
        assert_eq!(gboard_width(&ara[0], 0, &ara, style, 4), Some(81));
    }

    #[test]
    fn newline_key_width_follows_compact_enter_cell() {
        assert_eq!(newline_key_width(false, 4), NEWLINE_KEY_WIDTH);
        // Compact bottom row: (752 - 7 * 4) / 8 = 90.5 -> 91 px.
        assert_eq!(newline_key_width(true, 4), 91);
        assert!(newline_key_width(true, 4) > 0);
    }

    #[test]
    fn gboard_widths_fit_us_and_arabic_rows() {
        // US home row: Shift + 7 letters + Backspace -> 72 px letters (same as
        // the 10-key top row) and 108 px side keys inside the 752 px budget.
        let budget = row_budget(9, 4);
        let side = side_key_width(9, 2, 4);
        let inner = (budget - 2.0 * side as f32) / 7.0;
        assert_eq!(side, 108);
        assert!((inner - 72.0).abs() < 0.01, "US letter width {inner}");
        // Arabic home row: Shift + 11 letters + Backspace must fit 752 px.
        let budget = row_budget(13, 4);
        let side = side_key_width(13, 2, 4);
        let inner = (budget - 2.0 * side as f32) / 11.0;
        assert_eq!(side, 75);
        assert!(inner >= 48.0, "Arabic letter width {inner}");
        assert!(11.0 * inner + 2.0 * side as f32 <= budget + 0.01);
        // Symbols row: 10 symbols + Backspace only.
        let side = side_key_width(11, 1, 4);
        let inner = (row_budget(11, 4) - side as f32) / 10.0;
        assert_eq!(side, 92);
        assert!(inner >= 48.0, "symbol width {inner}");
        // Equal grids: 10-key US and 12-key Arabic top rows.
        for keys in [10usize, 12] {
            let cell = row_budget(keys, 4) / keys as f32;
            assert!(cell >= 48.0, "grid cell {cell} for {keys} keys");
            assert!(cell * keys as f32 <= ROW_WIDTH_PX);
        }
        // Every row (including gaps) stays inside the 752 px content width.
        let checks = [(9usize, 2usize), (13, 2), (11, 1), (6, 0), (7, 0), (4, 0)];
        for (keys, sides) in checks {
            let side = side_key_width(keys, sides, 4);
            assert!(sides == 0 || side >= 48, "side {side} for {keys} keys");
        }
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

//! Key label, size and text-editing grid helpers.

use super::*;

/// Put a small secondary-symbol label in the top-end corner of a key while
/// keeping the main label centered in the full button area.
pub(super) fn attach_key_hint(button: &Button, hint: &str) {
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
pub(super) fn set_ltr_text(button: &Button) {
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
pub(super) fn align_page_label(button: &Button, rtl: bool) {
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
pub(super) fn page_key_height(kind: &KeyKind, key_height: i32, page: Page) -> i32 {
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

pub(super) fn clip_card_height(key_height: i32) -> i32 {
    (key_height * 2 - 4).max(56)
}

/// Card text wraps over up to three lines inside the button, aligned to the
/// text direction of the entry itself.
pub(super) fn configure_clip_card_label(button: &Button, text: &str) {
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
pub(super) fn build_edit_grid(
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

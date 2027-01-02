//! Crisp, theme-aware line icons for the keyboard toolbar.
//!
//! The icons are drawn with Cairo using the widget's current CSS foreground
//! color, so they stay sharp at every size, follow dark/light themes and need
//! no external image files or system icon theme.

use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Align, Button, DrawingArea};

mod glyphs;
use glyphs::draw;

/// Every icon used in the top toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolbarIcon {
    #[allow(dead_code)]
    Drag,
    Keypad,
    Emoji,
    Clipboard,
    Private,
    Function,
    Edit,
    Phone,
    Translate,
    Mic,
    Settings,
    Language,
    Globe,
    /// Shift/caps-lock key: filled up arrow above a baseline bar.
    Shift,
    /// Close the active keyboard page and return to the letter keys.
    Close,
    /// Pencil: edit the clipboard entry.
    Pencil,
    /// Pause clipboard watching.
    Pause,
    /// Resume clipboard watching.
    Play,
    /// Magnifier: emoji and clipboard search.
    Search,
    /// Clock: recently used emoji.
    Clock,
    /// Pushpin: pin or unpin a clipboard entry.
    Pin,
    /// Trash can: delete a clipboard entry.
    Trash,
    /// Tall chevrons for the text-editing arrows.
    ChevronLeft,
    ChevronRight,
    ArrowUp,
    ArrowDown,
    /// Jump to the start or end of the text.
    Home,
    End,
    QuickPaste,
    QuickClear,
    /// Expand the keyboard to a full-width, large layout.
    Expand,
    /// Return the expanded keyboard to its configured size.
    Collapse,
    /// Circular arrow: reset a setting to its default value.
    Reset,
    /// Letter with a sparkle: Arabic writing style.
    Style,
}

/// Create a 22 px line icon widget that uses the current text color.
pub(crate) fn icon(kind: ToolbarIcon) -> DrawingArea {
    icon_sized(kind, 22)
}

/// Create a line icon with a custom pixel size.
pub(crate) fn icon_sized(kind: ToolbarIcon, size: i32) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_size_request(size, size);
    area.set_halign(Align::Center);
    area.set_valign(Align::Center);
    area.set_can_target(false);
    area.set_can_focus(false);
    area.set_draw_func(move |area, cr, width, height| {
        let color = area.color();
        cr.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        let side = f64::from(width.min(height)).max(1.0);
        let scale = side / 24.0;
        cr.save().ok();
        cr.translate(
            (f64::from(width) - side) / 2.0,
            (f64::from(height) - side) / 2.0,
        );
        cr.scale(scale, scale);
        cr.set_line_width(1.9);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        draw(cr, kind);
        cr.restore().ok();
    });
    area
}

/// Horizontal icon + text child for menu items, the search bar and other
/// labelled controls. The child is not a pointer target so clicks stay on
/// the button.
pub(crate) fn icon_label(kind: ToolbarIcon, text: &str, icon_size: i32) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_halign(Align::Start);
    row.set_valign(Align::Center);
    row.set_can_target(false);
    let icon = icon_sized(kind, icon_size);
    row.append(&icon);
    if !text.is_empty() {
        let label = gtk::Label::new(Some(text));
        label.set_halign(Align::Start);
        label.set_can_target(false);
        row.append(&label);
    }
    row
}

/// Compact icon-only toolbar button with a tooltip that names the action.
pub(crate) fn icon_button(kind: ToolbarIcon, tooltip: &str) -> Button {
    let button = Button::new();
    button.set_focus_on_click(false);
    button.set_can_focus(false);
    button.add_css_class("vk-chip");
    button.add_css_class("vk-icon-chip");
    button.set_size_request(34, 32);
    button.set_halign(Align::Center);
    button.set_tooltip_text(Some(tooltip));
    button.set_child(Some(&icon(kind)));
    button
}

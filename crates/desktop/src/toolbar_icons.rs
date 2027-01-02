//! Crisp, theme-aware line icons for the keyboard toolbar.
//!
//! The icons are drawn with Cairo using the widget's current CSS foreground
//! color, so they stay sharp at every size, follow dark/light themes and need
//! no external image files or system icon theme.

use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Align, Button, DrawingArea};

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

fn circle(cr: &gtk::cairo::Context, x: f64, y: f64, r: f64) {
    cr.arc(x, y, r, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    );
    cr.close_path();
}

fn draw(cr: &gtk::cairo::Context, kind: ToolbarIcon) {
    match kind {
        ToolbarIcon::Drag => {
            // Two columns of three rounded grip dots.
            for row in 0..3 {
                for col in 0..2 {
                    circle(
                        cr,
                        7.5 + f64::from(col) * 9.0,
                        5.5 + f64::from(row) * 6.5,
                        1.5,
                    );
                }
            }
        }
        ToolbarIcon::Keypad => {
            // Gboard-style 2x2 grid of rounded squares.
            for row in 0..2 {
                for col in 0..2 {
                    rounded_rect(
                        cr,
                        3.5 + f64::from(col) * 9.6,
                        3.5 + f64::from(row) * 9.6,
                        7.4,
                        7.4,
                        2.0,
                    );
                    let _ = cr.fill();
                }
            }
        }
        ToolbarIcon::Emoji => {
            // Smiling face outline with two eyes and a smile.
            cr.arc(12.0, 12.0, 8.5, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            circle(cr, 9.0, 9.7, 1.35);
            circle(cr, 15.0, 9.7, 1.35);
            cr.arc(
                12.0,
                12.4,
                4.4,
                0.15 * std::f64::consts::PI,
                0.85 * std::f64::consts::PI,
            );
            let _ = cr.stroke();
        }
        ToolbarIcon::Mic => {
            // Microphone: rounded capsule, pickup arc, stem and base.
            rounded_rect(cr, 9.0, 2.6, 6.0, 10.6, 3.0);
            let _ = cr.stroke();
            cr.arc(12.0, 11.4, 5.8, 0.0, std::f64::consts::PI);
            let _ = cr.stroke();
            cr.move_to(12.0, 17.4);
            cr.line_to(12.0, 20.6);
            cr.move_to(8.4, 20.6);
            cr.line_to(15.6, 20.6);
            let _ = cr.stroke();
        }
        ToolbarIcon::Clipboard => {
            // Clipboard board with a top clip and two text lines.
            rounded_rect(cr, 5.0, 4.5, 14.0, 16.5, 2.2);
            let _ = cr.stroke();
            rounded_rect(cr, 8.5, 2.2, 7.0, 4.2, 1.4);
            let _ = cr.fill();
            cr.move_to(8.0, 11.5);
            cr.line_to(16.0, 11.5);
            cr.move_to(8.0, 15.3);
            cr.line_to(14.0, 15.3);
            let _ = cr.stroke();
        }
        ToolbarIcon::Private => {
            // Shield with a check mark: private mode.
            cr.move_to(12.0, 2.7);
            cr.line_to(19.5, 5.4);
            cr.line_to(19.5, 11.2);
            cr.curve_to(19.5, 16.2, 16.3, 19.5, 12.0, 21.3);
            cr.curve_to(7.7, 19.5, 4.5, 16.2, 4.5, 11.2);
            cr.line_to(4.5, 5.4);
            cr.close_path();
            let _ = cr.stroke();
            cr.move_to(8.3, 12.1);
            cr.line_to(11.0, 14.8);
            cr.line_to(15.9, 9.6);
            let _ = cr.stroke();
        }
        ToolbarIcon::Function => {
            // Keyboard with a highlighted top function row and space bar.
            rounded_rect(cr, 2.8, 5.0, 18.4, 14.0, 2.2);
            let _ = cr.stroke();
            for x in [6.2, 9.2, 12.0, 14.8, 17.6] {
                cr.move_to(x, 5.2);
                cr.line_to(x, 9.0);
            }
            cr.move_to(3.0, 9.2);
            cr.line_to(21.0, 9.2);
            let _ = cr.stroke();
            cr.move_to(7.5, 15.4);
            cr.line_to(16.5, 15.4);
            let _ = cr.stroke();
        }
        ToolbarIcon::Edit => {
            // Gboard text-editing cursor: left/right triangles around an I-beam.
            cr.move_to(3.0, 12.0);
            cr.line_to(8.2, 8.4);
            cr.line_to(8.2, 15.6);
            cr.close_path();
            let _ = cr.fill();
            cr.move_to(21.0, 12.0);
            cr.line_to(15.8, 8.4);
            cr.line_to(15.8, 15.6);
            cr.close_path();
            let _ = cr.fill();
            cr.move_to(12.0, 4.6);
            cr.line_to(12.0, 19.4);
            cr.move_to(8.8, 4.8);
            cr.line_to(15.2, 4.8);
            cr.move_to(8.8, 19.2);
            cr.line_to(15.2, 19.2);
            let _ = cr.stroke();
        }
        ToolbarIcon::Phone => {
            // Classic handset receiver outline.
            cr.move_to(5.0, 4.0);
            cr.curve_to(4.2, 4.0, 3.6, 4.7, 3.7, 5.6);
            cr.curve_to(4.5, 14.0, 10.0, 19.5, 18.4, 20.3);
            cr.curve_to(19.3, 20.4, 20.0, 19.8, 20.0, 19.0);
            cr.line_to(20.0, 16.0);
            cr.curve_to(20.0, 15.2, 19.5, 14.5, 18.7, 14.2);
            cr.line_to(15.9, 13.4);
            cr.curve_to(15.2, 13.2, 14.4, 13.4, 13.8, 14.0);
            cr.line_to(12.4, 15.4);
            cr.curve_to(9.9, 14.1, 8.2, 12.4, 6.9, 9.9);
            cr.line_to(8.3, 8.5);
            cr.curve_to(8.9, 7.9, 9.1, 7.1, 8.9, 6.4);
            cr.line_to(8.1, 3.6);
            cr.curve_to(7.8, 2.8, 7.1, 2.3, 6.3, 2.3);
            cr.close_path();
            let _ = cr.stroke();
        }
        ToolbarIcon::Translate => {
            // Gboard translate glyph: two overlapping language tiles (G + glyph).
            // Tile outlines and the Latin G + compact CJK-like strokes.
            rounded_rect(cr, 2.6, 3.4, 10.4, 10.0, 2.2);
            let _ = cr.stroke();
            rounded_rect(cr, 10.2, 9.0, 11.0, 11.0, 2.2);
            let _ = cr.stroke();
            cr.save().ok();
            cr.select_font_face(
                "DejaVu Sans",
                gtk::cairo::FontSlant::Normal,
                gtk::cairo::FontWeight::Bold,
            );
            cr.set_font_size(9.0);
            cr.move_to(4.3, 11.0);
            let _ = cr.show_text("G");
            cr.restore().ok();
            cr.move_to(13.2, 13.4);
            cr.line_to(18.6, 13.4);
            cr.move_to(15.9, 11.6);
            cr.line_to(15.9, 18.2);
            cr.move_to(13.4, 16.0);
            cr.line_to(18.4, 16.0);
            cr.move_to(14.2, 17.8);
            cr.line_to(17.6, 15.4);
            let _ = cr.stroke();
        }
        ToolbarIcon::Globe => {
            // Clean line globe for the bottom-row language switch.
            cr.arc(12.0, 12.0, 8.4, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.save().ok();
            cr.translate(12.0, 12.0);
            cr.scale(0.46, 1.0);
            cr.arc(0.0, 0.0, 8.4, 0.0, std::f64::consts::TAU);
            cr.restore().ok();
            let _ = cr.stroke();
            cr.move_to(3.6, 12.0);
            cr.line_to(20.4, 12.0);
            cr.move_to(5.4, 7.8);
            cr.line_to(18.6, 7.8);
            cr.move_to(5.4, 16.2);
            cr.line_to(18.6, 16.2);
            let _ = cr.stroke();
        }
        ToolbarIcon::Settings => {
            // Solid gear with eight teeth and a clear center hole.
            cr.arc(12.0, 12.0, 6.2, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            for index in 0..8 {
                let angle = f64::from(index) * std::f64::consts::FRAC_PI_4;
                let (sin, cos) = angle.sin_cos();
                let (px, py) = (-sin, cos);
                cr.move_to(12.0 + cos * 5.6 + px * 1.8, 12.0 + sin * 5.6 + py * 1.8);
                cr.line_to(12.0 + cos * 9.4 + px * 1.4, 12.0 + sin * 9.4 + py * 1.4);
                cr.line_to(12.0 + cos * 9.4 - px * 1.4, 12.0 + sin * 9.4 - py * 1.4);
                cr.line_to(12.0 + cos * 5.6 - px * 1.8, 12.0 + sin * 5.6 - py * 1.8);
                cr.close_path();
                let _ = cr.fill();
            }
            cr.save().ok();
            cr.set_operator(gtk::cairo::Operator::Clear);
            cr.arc(12.0, 12.0, 3.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            cr.restore().ok();
        }
        ToolbarIcon::Language => {
            // Two opposing arrows: switch the active writing language.
            cr.move_to(4.0, 8.0);
            cr.line_to(20.0, 8.0);
            cr.move_to(16.4, 4.4);
            cr.line_to(20.0, 8.0);
            cr.line_to(16.4, 11.6);
            cr.move_to(20.0, 16.0);
            cr.line_to(4.0, 16.0);
            cr.move_to(7.6, 12.4);
            cr.line_to(4.0, 16.0);
            cr.line_to(7.6, 19.6);
            let _ = cr.stroke();
        }
        ToolbarIcon::Shift => {
            // Gboard shift and caps-lock icon: solid up arrow with a baseline bar.
            cr.move_to(12.0, 3.4);
            cr.line_to(19.5, 10.9);
            cr.line_to(15.2, 10.9);
            cr.line_to(15.2, 16.0);
            cr.line_to(8.8, 16.0);
            cr.line_to(8.8, 10.9);
            cr.line_to(4.5, 10.9);
            cr.close_path();
            let _ = cr.fill();
            cr.set_line_width(2.4);
            cr.move_to(7.2, 19.3);
            cr.line_to(16.8, 19.3);
            let _ = cr.stroke();
        }
        ToolbarIcon::Close => {
            // Close cross used in the toolbar while a non-letter page is open.
            cr.move_to(6.0, 6.0);
            cr.line_to(18.0, 18.0);
            cr.move_to(18.0, 6.0);
            cr.line_to(6.0, 18.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Pencil => {
            // Diagonal pencil with a nib line.
            cr.move_to(4.2, 19.8);
            cr.line_to(5.2, 15.6);
            cr.line_to(15.8, 5.0);
            cr.line_to(19.0, 8.2);
            cr.line_to(8.4, 18.8);
            cr.close_path();
            let _ = cr.stroke();
            cr.move_to(13.8, 7.0);
            cr.line_to(17.0, 10.2);
            let _ = cr.stroke();
        }
        ToolbarIcon::Pause => {
            rounded_rect(cr, 6.8, 5.0, 3.6, 14.0, 1.4);
            let _ = cr.fill();
            rounded_rect(cr, 13.6, 5.0, 3.6, 14.0, 1.4);
            let _ = cr.fill();
        }
        ToolbarIcon::Play => {
            cr.move_to(8.0, 5.0);
            cr.line_to(19.0, 12.0);
            cr.line_to(8.0, 19.0);
            cr.close_path();
            let _ = cr.fill();
        }
        ToolbarIcon::Search => {
            cr.arc(10.6, 10.6, 6.2, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.set_line_width(2.3);
            cr.move_to(15.3, 15.3);
            cr.line_to(20.0, 20.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Clock => {
            cr.arc(12.0, 12.0, 8.4, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.move_to(12.0, 7.0);
            cr.line_to(12.0, 12.4);
            cr.line_to(16.0, 14.6);
            let _ = cr.stroke();
        }
        ToolbarIcon::Pin => {
            // Pushpin: head, flared body and needle.
            cr.move_to(9.2, 4.6);
            cr.line_to(14.8, 4.6);
            cr.line_to(14.0, 9.6);
            cr.line_to(17.4, 13.2);
            cr.line_to(6.6, 13.2);
            cr.line_to(10.0, 9.6);
            cr.close_path();
            let _ = cr.stroke();
            cr.move_to(12.0, 13.4);
            cr.line_to(12.0, 20.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Trash => {
            // Lid with handle above a rounded bin with three slots.
            cr.move_to(4.8, 8.0);
            cr.line_to(19.2, 8.0);
            cr.move_to(9.6, 8.0);
            cr.line_to(9.6, 5.0);
            cr.line_to(14.4, 5.0);
            cr.line_to(14.4, 8.0);
            let _ = cr.stroke();
            rounded_rect(cr, 6.6, 8.2, 10.8, 11.6, 1.8);
            let _ = cr.stroke();
            for x in [10.0, 12.0, 14.0] {
                cr.move_to(x, 11.4);
                cr.line_to(x, 16.8);
            }
            let _ = cr.stroke();
        }
        ToolbarIcon::ChevronLeft => {
            cr.set_line_width(2.5);
            cr.move_to(15.2, 5.0);
            cr.line_to(8.2, 12.0);
            cr.line_to(15.2, 19.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::ChevronRight => {
            cr.set_line_width(2.5);
            cr.move_to(8.8, 5.0);
            cr.line_to(15.8, 12.0);
            cr.line_to(8.8, 19.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::ArrowUp => {
            cr.set_line_width(2.5);
            cr.move_to(5.0, 15.0);
            cr.line_to(12.0, 8.0);
            cr.line_to(19.0, 15.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::ArrowDown => {
            cr.set_line_width(2.5);
            cr.move_to(5.0, 9.0);
            cr.line_to(12.0, 16.0);
            cr.line_to(19.0, 9.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Home => {
            // Vertical bar on the left, chevron pointing to it.
            cr.move_to(6.2, 5.4);
            cr.line_to(6.2, 18.6);
            cr.move_to(17.2, 5.8);
            cr.line_to(10.2, 12.0);
            cr.line_to(17.2, 18.2);
            let _ = cr.stroke();
        }
        ToolbarIcon::End => {
            // Vertical bar on the right, chevron pointing to it.
            cr.move_to(17.8, 5.4);
            cr.line_to(17.8, 18.6);
            cr.move_to(6.8, 5.8);
            cr.line_to(13.8, 12.0);
            cr.line_to(6.8, 18.2);
            let _ = cr.stroke();
        }
        ToolbarIcon::QuickPaste => {
            // Clipboard with a plus: paste the newest copy at once.
            rounded_rect(cr, 4.6, 4.8, 14.8, 16.0, 2.2);
            let _ = cr.stroke();
            rounded_rect(cr, 8.4, 2.4, 7.2, 4.0, 1.3);
            let _ = cr.fill();
            cr.move_to(12.0, 10.4);
            cr.line_to(12.0, 17.2);
            cr.move_to(8.6, 13.8);
            cr.line_to(15.4, 13.8);
            let _ = cr.stroke();
        }
        ToolbarIcon::QuickClear => {
            // Simple close cross for dismissing the quick-paste chip.
            cr.move_to(6.5, 6.5);
            cr.line_to(17.5, 17.5);
            cr.move_to(17.5, 6.5);
            cr.line_to(6.5, 17.5);
            let _ = cr.stroke();
        }
        ToolbarIcon::Expand => {
            // Four corner brackets pointing outward: full-width keyboard.
            cr.move_to(4.0, 9.0);
            cr.line_to(4.0, 4.0);
            cr.line_to(9.0, 4.0);
            cr.move_to(15.0, 4.0);
            cr.line_to(20.0, 4.0);
            cr.line_to(20.0, 9.0);
            cr.move_to(4.0, 15.0);
            cr.line_to(4.0, 20.0);
            cr.line_to(9.0, 20.0);
            cr.move_to(15.0, 20.0);
            cr.line_to(20.0, 20.0);
            cr.line_to(20.0, 15.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Collapse => {
            // Four corner brackets pointing inward: back to normal size.
            cr.move_to(9.0, 4.0);
            cr.line_to(4.0, 4.0);
            cr.line_to(4.0, 9.0);
            cr.move_to(15.0, 4.0);
            cr.line_to(20.0, 4.0);
            cr.line_to(20.0, 9.0);
            cr.move_to(4.0, 15.0);
            cr.line_to(4.0, 20.0);
            cr.line_to(9.0, 20.0);
            cr.move_to(15.0, 20.0);
            cr.line_to(20.0, 20.0);
            cr.line_to(20.0, 15.0);
            cr.move_to(9.0, 9.0);
            cr.line_to(4.0, 4.0);
            cr.move_to(15.0, 9.0);
            cr.line_to(20.0, 4.0);
            cr.move_to(9.0, 15.0);
            cr.line_to(4.0, 20.0);
            cr.move_to(15.0, 15.0);
            cr.line_to(20.0, 20.0);
            let _ = cr.stroke();
        }
        ToolbarIcon::Style => {
            // Letter T beside a four-point sparkle: writing style.
            cr.move_to(4.6, 4.8);
            cr.line_to(13.8, 4.8);
            cr.move_to(9.2, 4.8);
            cr.line_to(9.2, 18.6);
            cr.move_to(6.0, 18.6);
            cr.line_to(12.4, 18.6);
            cr.move_to(18.4, 3.4);
            cr.line_to(19.7, 6.3);
            cr.line_to(22.4, 7.6);
            cr.line_to(19.7, 8.9);
            cr.line_to(18.4, 11.8);
            cr.line_to(17.1, 8.9);
            cr.line_to(14.4, 7.6);
            cr.line_to(17.1, 6.3);
            cr.close_path();
            let _ = cr.stroke();
        }
        ToolbarIcon::Reset => {
            // Circular arrow: reset to the default value.
            cr.arc(
                12.0,
                12.5,
                6.8,
                -0.35 * std::f64::consts::PI,
                1.45 * std::f64::consts::PI,
            );
            let _ = cr.stroke();
            cr.move_to(8.2, 3.4);
            cr.line_to(12.6, 4.8);
            cr.line_to(9.2, 8.0);
            let _ = cr.stroke();
        }
    }
}

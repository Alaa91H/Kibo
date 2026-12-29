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
    Settings,
    Language,
    Globe,
    Hide,
    QuickPaste,
    QuickClear,
}

/// Create a 16 px line icon widget that uses the current text color.
pub(crate) fn icon(kind: ToolbarIcon) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_width(22);
    area.set_content_height(22);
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

/// Compact icon-only toolbar button with a tooltip that names the action.
pub(crate) fn icon_button(kind: ToolbarIcon, tooltip: &str) -> Button {
    let button = Button::new();
    button.set_focus_on_click(false);
    button.set_can_focus(false);
    button.add_css_class("vk-chip");
    button.add_css_class("vk-icon-chip");
    button.set_size_request(38, 32);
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
        ToolbarIcon::Hide => {
            // Downward chevron over a bar: minimize the keyboard.
            cr.move_to(6.0, 5.5);
            cr.line_to(12.0, 12.5);
            cr.line_to(18.0, 5.5);
            cr.move_to(5.0, 18.2);
            cr.line_to(19.0, 18.2);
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
    }
}

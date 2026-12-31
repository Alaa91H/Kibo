//! Custom non-focusable translation input widget.
//!
//! It draws the translation text, a placeholder, the insertion caret and a
//! caret blink without ever taking keyboard focus from the focused app. This
//! keeps key injection working while giving the translation buffer a real,
//! movable cursor (mouse click, Left/Right/Home/End/Delete).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;
use gtk4::{Align, DrawingArea, pango};

#[link(name = "pangocairo-1.0")]
unsafe extern "C" {
    fn pango_cairo_show_layout(cr: *mut std::ffi::c_void, layout: *mut std::ffi::c_void);
}

fn show_layout(cr: &gtk::cairo::Context, layout: &pango::Layout) {
    let cr_ptr = cr.to_glib_none().0.cast::<std::ffi::c_void>();
    let layout_ptr: *mut pango::ffi::PangoLayout = layout.to_glib_none().0;
    let layout_ptr = layout_ptr.cast::<std::ffi::c_void>();
    unsafe {
        pango_cairo_show_layout(cr_ptr, layout_ptr);
    }
}

const FIELD_RADIUS: f64 = 22.0;
const PAD_X: f64 = 16.0;

#[derive(Clone)]
struct Render {
    text: String,
    cursor: usize,
    placeholder: String,
    active: bool,
    blink_on: bool,
}

/// Handle to the translation input widget and its render state.
#[derive(Clone)]
pub(crate) struct TranslateInput {
    pub(crate) area: DrawingArea,
    state: Rc<RefCell<Render>>,
}

impl TranslateInput {
    pub(crate) fn new(placeholder: &str) -> Self {
        let area = DrawingArea::new();
        area.add_css_class("vk-translate-input");
        area.set_content_height(48);
        area.set_hexpand(true);
        area.set_halign(Align::Fill);
        area.set_valign(Align::Center);
        area.set_can_focus(false);
        area.set_can_target(true);
        let state = Rc::new(RefCell::new(Render {
            text: String::new(),
            cursor: 0,
            placeholder: placeholder.to_string(),
            active: true,
            blink_on: true,
        }));
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |area, cr, width, height| {
            let render = draw_state.borrow();
            draw_input(area, cr, width, height, &render);
        });
        Self { area, state }
    }

    /// Update the visible text, caret position and typing-target highlight.
    pub(crate) fn update(&self, text: &str, cursor: usize, active: bool) {
        {
            let mut render = self.state.borrow_mut();
            render.text.clear();
            render.text.push_str(text);
            render.cursor = cursor.min(text.chars().count());
            render.active = active;
            render.blink_on = true;
        }
        self.area.queue_draw();
    }

    pub(crate) fn set_placeholder(&self, placeholder: &str) {
        {
            let mut render = self.state.borrow_mut();
            render.placeholder.clear();
            render.placeholder.push_str(placeholder);
        }
        self.area.queue_draw();
    }

    /// Toggle the visible blink phase; returns true while the caret should show.
    pub(crate) fn tick_blink(&self) -> bool {
        let now = {
            let mut render = self.state.borrow_mut();
            render.blink_on = !render.blink_on;
            render.blink_on
        };
        self.area.queue_draw();
        now
    }

    pub(crate) fn reset_blink(&self) {
        let mut render = self.state.borrow_mut();
        render.blink_on = true;
        drop(render);
        self.area.queue_draw();
    }

    /// Translate a pointer x coordinate (in widget pixels) to a buffer caret
    /// position in Unicode chars. Used by the click handler on the area.
    pub(crate) fn index_at(&self, x: f64) -> usize {
        let (text, cursor) = {
            let render = self.state.borrow();
            (render.text.clone(), render.cursor)
        };
        if text.is_empty() {
            return 0;
        }
        let width = f64::from(self.area.width().max(1));
        let layout = self.area.create_pango_layout(Some(&text));
        index_from_point(&layout, &text, cursor, width, x)
    }
}

/// Shared geometry for drawing and hit-testing the input field: the text is
/// anchored to the leading edge for its direction, and the caret/scroll
/// origin come from the same calculation in both paths.
struct FieldGeometry {
    layout_h: f64,
    rtl: bool,
    caret_x: f64,
    origin_x: f64,
}

fn field_geometry(
    layout: &pango::Layout,
    display_text: &str,
    buffer_text: &str,
    cursor: usize,
    width: f64,
    placeholder: bool,
) -> FieldGeometry {
    let (layout_w_i, layout_h_i) = layout.pixel_size();
    let layout_w = f64::from(layout_w_i);
    let layout_h = f64::from(layout_h_i);
    let rtl = base_rtl(display_text);
    let caret_x = if placeholder {
        if rtl { layout_w } else { 0.0 }
    } else {
        caret_logical_x(layout, buffer_text, cursor, rtl, layout_w)
    };
    let (origin_x, _) = visual_origin(layout_w, width, rtl, caret_x);
    FieldGeometry {
        layout_h,
        rtl,
        caret_x,
        origin_x,
    }
}

/// Map a pointer x coordinate to a buffer caret position in Unicode chars.
/// Pango geometry APIs use Pango units while GTK/Cairo coordinates are pixels.
fn index_from_point(
    layout: &pango::Layout,
    text: &str,
    cursor: usize,
    width: f64,
    x: f64,
) -> usize {
    if text.is_empty() {
        return 0;
    }
    let geo = field_geometry(layout, text, text, cursor, width, false);
    let scale = f64::from(pango::SCALE);
    let local_x = ((x - geo.origin_x) * scale).round() as i32;
    let local_y = (geo.layout_h / 2.0 * scale).round() as i32;
    let (_inside, byte_index, trailing) = layout.xy_to_index(local_x, local_y);
    let mut byte = (byte_index.max(0) as usize).min(text.len());
    while byte > 0 && !text.is_char_boundary(byte) {
        byte -= 1;
    }
    if trailing != 0
        && byte < text.len()
        && let Some(ch) = text[byte..].chars().next()
    {
        byte += ch.len_utf8();
    }
    text[..byte].chars().count()
}

fn is_rtl_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0590..=0x08FF | 0x200F | 0x202B..=0x202E | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF
    )
}

fn base_rtl(text: &str) -> bool {
    text.chars()
        .find(|ch| ch.is_alphabetic())
        .is_some_and(is_rtl_char)
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

/// Logical x of the insertion caret inside the Pango layout.
fn caret_logical_x(
    layout: &pango::Layout,
    text: &str,
    cursor: usize,
    rtl: bool,
    layout_w: f64,
) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let byte = char_to_byte(text, cursor);
    if byte >= text.len() {
        return if rtl { 0.0 } else { layout_w };
    }
    let pos = layout.index_to_pos(byte as i32);
    let scale = f64::from(pango::SCALE);
    // Pango already returns the insertion boundary in layout coordinates:
    // the left edge of the next glyph in LTR text and the right edge of the
    // current glyph in RTL text (where glyph widths are negative).
    f64::from(pos.x()) / scale
}

/// Draw origin and caret screen x, scrolling just enough to keep the caret
/// inside the visible field (long text and RTL text included).
fn visual_origin(layout_w: f64, width: f64, rtl: bool, caret_x: f64) -> (f64, f64) {
    let mut origin = if rtl { width - PAD_X - layout_w } else { PAD_X };
    let lo = PAD_X + 2.0;
    let hi = (width - PAD_X - 2.0).max(lo);
    let caret = origin + caret_x;
    if caret > hi {
        origin -= caret - hi;
    } else if caret < lo {
        origin += lo - caret;
    }
    (origin, origin + caret_x)
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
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

fn draw_input(
    area: &DrawingArea,
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    render: &Render,
) {
    let w = f64::from(width);
    let h = f64::from(height);
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let color = area.color();
    let (red, green, blue) = (
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
    );
    let focused = render.active;
    // Field surface and border: a thin outline pill like the reference bar;
    // the active typing target gets a brighter outline.
    rounded_rect(cr, 1.0, 1.0, w - 2.0, h - 2.0, FIELD_RADIUS);
    cr.set_source_rgba(red, green, blue, if focused { 0.07 } else { 0.04 });
    cr.fill_preserve().ok();
    cr.set_source_rgba(red, green, blue, if focused { 0.80 } else { 0.42 });
    cr.set_line_width(if focused { 1.5 } else { 1.1 });
    cr.stroke().ok();

    let empty = render.text.is_empty();
    let source = if empty {
        render.placeholder.as_str()
    } else {
        render.text.as_str()
    };
    if source.is_empty() {
        return;
    }
    let layout = area.create_pango_layout(Some(source));
    layout.set_single_paragraph_mode(true);
    let geo = field_geometry(&layout, source, &render.text, render.cursor, w, empty);
    let origin_y = (h - geo.layout_h) / 2.0;

    cr.save().ok();
    rounded_rect(cr, 2.0, 2.0, w - 4.0, h - 4.0, FIELD_RADIUS - 1.0);
    cr.clip();
    cr.move_to(geo.origin_x, origin_y);
    if empty {
        cr.set_source_rgba(red, green, blue, 0.55);
    } else {
        cr.set_source_rgba(red, green, blue, 1.0);
    }
    show_layout(cr, &layout);
    cr.restore().ok();

    if focused && render.blink_on {
        let caret_x = if empty {
            if geo.rtl { w - PAD_X - 2.0 } else { PAD_X }
        } else {
            (geo.origin_x + geo.caret_x).clamp(PAD_X, (w - PAD_X).max(PAD_X))
        };
        let caret_h = (h - 14.0).max(12.0);
        let caret_y = (h - caret_h) / 2.0;
        cr.set_source_rgba(red, green, blue, 1.0);
        cr.rectangle(caret_x - 1.0, caret_y, 2.0, caret_h);
        cr.fill().ok();
    }
}

#[cfg(test)]
mod tests;

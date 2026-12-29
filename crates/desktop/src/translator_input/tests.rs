use super::*;
use gtk4::cairo::{Context, Format, ImageSurface};
use gtk4::glib::translate::FromGlibPtrFull;

#[link(name = "pangocairo-1.0")]
unsafe extern "C" {
    fn pango_cairo_create_layout(cr: *mut std::ffi::c_void) -> *mut pango::ffi::PangoLayout;
}

fn layout_for(text: &str) -> (ImageSurface, pango::Layout) {
    let surface =
        ImageSurface::create(Format::A8, 600, 80).unwrap_or_else(|err| panic!("surface: {err}"));
    let cr = Context::new(&surface).unwrap_or_else(|err| panic!("context: {err}"));
    let ptr = unsafe { pango_cairo_create_layout(cr.to_raw_none().cast()) };
    assert!(!ptr.is_null(), "pango layout");
    let layout = unsafe { pango::Layout::from_glib_full(ptr) };
    layout.set_text(text);
    (surface, layout)
}

fn char_boundaries(layout: &pango::Layout, text: &str, rtl: bool, layout_w: f64) -> Vec<f64> {
    let count = text.chars().count();
    (0..=count)
        .map(|cursor| caret_logical_x(layout, text, cursor, rtl, layout_w))
        .collect()
}

#[test]
fn caret_positions_follow_pango_boundaries_for_ltr_and_rtl() {
    for (text, rtl) in [("hello", false), ("مرحبا", true)] {
        let (_surface, layout) = layout_for(text);
        let (layout_w, _) = layout.pixel_size();
        let layout_w = f64::from(layout_w);
        let boundaries = char_boundaries(&layout, text, rtl, layout_w);
        let count = text.chars().count();
        assert_eq!(boundaries.len(), count + 1);
        if rtl {
            // Logical start is on the right and the caret moves left while
            // advancing through an RTL buffer.
            assert!((boundaries[0] - layout_w).abs() <= 1.0, "{boundaries:?}");
            assert!(boundaries.last().copied().unwrap_or(1.0).abs() <= 0.01);
            assert!(boundaries.windows(2).all(|pair| pair[1] < pair[0]));
        } else {
            assert!(boundaries[0].abs() <= 0.01);
            assert!((boundaries[count] - layout_w).abs() <= 0.01);
            assert!(boundaries.windows(2).all(|pair| pair[1] > pair[0]));
        }
    }
}

#[test]
fn click_positions_map_to_the_correct_caret_side_for_ltr_and_rtl() {
    const WIDTH: f64 = 800.0;
    for (text, rtl) in [("abc", false), ("مرح", true)] {
        let (_surface, layout) = layout_for(text);
        let (layout_w, _) = layout.pixel_size();
        let layout_w = f64::from(layout_w);
        let boundaries = char_boundaries(&layout, text, rtl, layout_w);
        let geo = field_geometry(&layout, text, text, 0, WIDTH, false);
        for (index, pair) in boundaries.windows(2).enumerate() {
            let span = pair[1] - pair[0];
            // The leading half of the glyph keeps the caret before it; the
            // trailing half moves the caret after it, in both directions.
            let before = index_from_point(
                &layout,
                text,
                0,
                WIDTH,
                geo.origin_x + pair[0] + span * 0.25,
            );
            let after = index_from_point(
                &layout,
                text,
                0,
                WIDTH,
                geo.origin_x + pair[0] + span * 0.75,
            );
            assert_eq!(before, index, "leading half of glyph {index} of {text:?}");
            assert_eq!(
                after,
                index + 1,
                "trailing half of glyph {index} of {text:?} (rtl={rtl})"
            );
        }
    }
}

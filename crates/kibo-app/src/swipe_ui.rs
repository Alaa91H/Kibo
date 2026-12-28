//! Swipe typing on the letter keys (completion plan Phase 9, KBoard port K4).
//!
//! A drag that starts on a single-letter key and travels across the key
//! board is recorded as pointer samples in window coordinates. On release
//! the key centres of the visible letter keys are read from the key widgets
//! (`compute_point`), the pure decoder in `kibo_core::swipe` ranks words of
//! the matching frequency list (English or Arabic by the first key), and the
//! best word is typed as one injection. The click that GTK may emit for the
//! starting key is ignored through `swipe_suppress_until`.
//!
//! The pointer path is drawn by [`SwipeTrail`], a transparent drawing layer
//! over the keys that is shown only while a drag is active; the starting key
//! also gets the `.kibo-key-swiping` class.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4 as gtk;
use gtk4::graphene;
use gtk4::prelude::*;
use gtk4::{Align, Button};

use kibo_core::swipe::{KeyPoint, SwipePoint, decode};

use crate::app::KeyboardApp;
use crate::rows;

/// Minimum drag distance (pixels) before a swipe is decoded.
const MIN_SWIPE_PX: f64 = 48.0;
/// How many words each language list offers to the decoder.
const LEXICON_LIMIT: usize = 15_000;

fn is_arabic_letter(ch: char) -> bool {
    ch.is_alphabetic()
        && matches!(ch as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

struct Capture {
    points: Vec<SwipePoint>,
}

/// Overlay layer that draws the pointer path while a swipe drag is active.
#[derive(Clone)]
pub(crate) struct SwipeTrail {
    pub(crate) area: gtk::DrawingArea,
    points: Rc<RefCell<Vec<(f64, f64)>>>,
}

impl SwipeTrail {
    pub(crate) fn new() -> Self {
        let points: Rc<RefCell<Vec<(f64, f64)>>> = Rc::new(RefCell::new(Vec::new()));
        let area = gtk::DrawingArea::new();
        area.set_can_target(false);
        area.set_hexpand(true);
        area.set_vexpand(true);
        area.set_halign(Align::Fill);
        area.set_valign(Align::Fill);
        area.set_visible(false);
        let drawn = Rc::clone(&points);
        area.set_draw_func(move |_, cr, _w, _h| {
            let pts = drawn.borrow();
            if pts.len() < 2 {
                return;
            }
            let stroke = |width: f64, rgba: (f64, f64, f64, f64)| {
                cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
                cr.set_line_width(width);
                cr.set_line_cap(gtk::cairo::LineCap::Round);
                cr.set_line_join(gtk::cairo::LineJoin::Round);
                if let Some((x, y)) = pts.first() {
                    cr.move_to(*x, *y);
                }
                for (x, y) in pts.iter().skip(1) {
                    cr.line_to(*x, *y);
                }
                let _ = cr.stroke();
            };
            // A wide translucent glow under a thin bright line.
            stroke(14.0, (0.50, 0.83, 0.92, 0.35));
            stroke(4.0, (0.88, 0.63, 0.19, 0.95));
        });
        Self { area, points }
    }

    pub(crate) fn begin(&self, x: f64, y: f64) {
        let mut pts = self.points.borrow_mut();
        pts.clear();
        pts.push((x, y));
        drop(pts);
        self.area.set_visible(true);
        self.area.queue_draw();
    }

    pub(crate) fn push(&self, x: f64, y: f64) {
        self.points.borrow_mut().push((x, y));
        self.area.queue_draw();
    }

    pub(crate) fn end(&self) {
        self.points.borrow_mut().clear();
        self.area.set_visible(false);
        self.area.queue_draw();
    }
}

/// Key centres of single-letter keys currently shown, in window coordinates.
pub(crate) fn key_points(st: &KeyboardApp) -> Vec<KeyPoint> {
    let mut out = Vec::new();
    for widget in &st.key_widgets {
        let label = widget.label.trim();
        let mut chars = label.chars();
        let Some(ch) = chars.next() else {
            continue;
        };
        if chars.next().is_some() || !ch.is_alphabetic() {
            continue;
        }
        let width = widget.button.width();
        let height = widget.button.height();
        if width <= 0 || height <= 0 {
            continue;
        }
        let centre = graphene::Point::new(width as f32 / 2.0, height as f32 / 2.0);
        if let Some(point) = widget.button.compute_point(&st.window, &centre) {
            out.push(KeyPoint {
                text: ch.to_lowercase().to_string(),
                x: point.x() as f64,
                y: point.y() as f64,
            });
        }
    }
    out
}

/// Attach the swipe gesture to one letter key.
pub(crate) fn attach(button: &Button, state: &Rc<RefCell<KeyboardApp>>) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    // Capture phase so the drag sees the pointer before the button's own
    // click gesture and before the long-press alternate controller can type
    // the starting letter. `swipe_suppress_until` is set as soon as the
    // pointer passes the swipe threshold, so both release paths ignore it.
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let capture = Rc::new(RefCell::new(Capture { points: Vec::new() }));
    let start_point = Rc::new(RefCell::new((0.0f64, 0.0f64)));
    {
        let state = Rc::clone(state);
        let button = button.clone();
        let capture = Rc::clone(&capture);
        let start_point = Rc::clone(&start_point);
        drag.connect_drag_begin(move |_, x, y| {
            let window = state.borrow().window.clone();
            let centre = graphene::Point::new(x as f32, y as f32);
            if let Some(point) = button.compute_point(&window, &centre) {
                let sx = point.x() as f64;
                let sy = point.y() as f64;
                *start_point.borrow_mut() = (sx, sy);
                let mut cap = capture.borrow_mut();
                cap.points.clear();
                cap.points.push(SwipePoint {
                    x: sx,
                    y: sy,
                    time_ms: 0,
                });
                state.borrow().swipe_trail.begin(sx, sy);
                button.add_css_class("kibo-key-swiping");
            }
        });
    }
    {
        let capture = Rc::clone(&capture);
        let start_point = Rc::clone(&start_point);
        let state = Rc::clone(state);
        drag.connect_drag_update(move |_, dx, dy| {
            let (sx, sy) = *start_point.borrow();
            capture.borrow_mut().points.push(SwipePoint {
                x: sx + dx,
                y: sy + dy,
                time_ms: 0,
            });
            state.borrow().swipe_trail.push(sx + dx, sy + dy);
            if ((dx * dx) + (dy * dy)).sqrt() >= MIN_SWIPE_PX {
                let mut st = state.borrow_mut();
                // Hold off the release click while the swipe is in progress.
                st.swipe_suppress_until = Some(Instant::now() + Duration::from_millis(120));
            }
        });
    }
    {
        let state = Rc::clone(state);
        let capture = Rc::clone(&capture);
        let button = button.clone();
        drag.connect_drag_end(move |_, dx, dy| {
            state.borrow().swipe_trail.end();
            button.remove_css_class("kibo-key-swiping");
            let (sx, sy) = *start_point.borrow();
            {
                let mut cap = capture.borrow_mut();
                cap.points.push(SwipePoint {
                    x: sx + dx,
                    y: sy + dy,
                    time_ms: 0,
                });
            }
            let points = capture.borrow().points.clone();
            if points.len() < 3 {
                return;
            }
            let travel = ((dx * dx) + (dy * dy)).sqrt();
            if travel < MIN_SWIPE_PX {
                return;
            }
            let mut st = state.borrow_mut();
            if !st.config.keyboard.swipe_typing || st.page != crate::app::Page::Letters {
                return;
            }
            let keys = key_points(&st);
            if keys.len() < 2 {
                return;
            }
            let arabic = keys
                .iter()
                .any(|key| key.text.chars().any(is_arabic_letter));
            let lexicon = if arabic {
                kibo_core::freq::top_arabic(LEXICON_LIMIT)
            } else {
                kibo_core::freq::top_english(LEXICON_LIMIT)
            };
            let Some(word) = decode(&points, &keys, &lexicon, 1).into_iter().next() else {
                st.emit("KIBO swipe result=none");
                return;
            };
            // Safety window for a click that arrives after this handler; the
            // long-press release path consumes it before it can reach a key.
            st.swipe_suppress_until = Some(Instant::now() + Duration::from_millis(120));
            st.emit(&format!(
                "KIBO swipe result=ok chars={}",
                word.chars().count()
            ));
            st.break_word();
            rows::insert_committed(&mut st, word);
        });
    }
    {
        let button = button.clone();
        let state = Rc::clone(state);
        drag.connect_cancel(move |_, _| {
            state.borrow().swipe_trail.end();
            button.remove_css_class("kibo-key-swiping");
            capture.borrow_mut().points.clear();
        });
    }
    button.add_controller(drag);
}

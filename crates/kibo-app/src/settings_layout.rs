//! Settings **Layout** page (formerly inline in `settings_ui.rs`): input
//! languages, digit style, new-line key, keyboard position with drag preview
//! and pin button, and the custom layout source/editor actions.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DrawingArea, DropDown, Label, Orientation, SpinButton, Switch,
};
use kibo_core::config::{
    Config, DIGIT_STYLE_ARABIC, INPUT_LAYOUTS, POSITION_CENTER, POSITION_CUSTOM, POSITION_FREE,
};
use kibo_core::placement::{self, MonitorRect};
use kibo_core::settings_view::SettingsPage;

use crate::app::KeyboardApp;
use crate::i18n::{Lang, Strings, input_layout_name};
use crate::settings::apply_setting;
use crate::settings_ui::{PageBuilder, RowEntry, reopen_on_layout};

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

/// Draw the position preview: a scaled monitor outline and the keyboard
/// rectangle at its computed (or currently dragged) position.
fn draw_position_preview(
    area: &DrawingArea,
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    mode: &str,
    pos: (u32, u32),
    bottom_margin: i32,
) {
    let (px, py) = pos;
    let fg = area.color();
    let pad = 6.0_f64;
    let vw = 1000.0_f64;
    let vh = 500.0_f64;
    let w = (f64::from(width) - 2.0 * pad).max(1.0);
    let h = (f64::from(height) - 2.0 * pad).max(1.0);
    let sx = w / vw;
    let sy = h / vh;
    cr.set_source_rgba(
        f64::from(fg.red()),
        f64::from(fg.green()),
        f64::from(fg.blue()),
        0.10,
    );
    rounded_rect(cr, pad, pad, w, h, 8.0);
    let _ = cr.fill();
    cr.set_source_rgba(
        f64::from(fg.red()),
        f64::from(fg.green()),
        f64::from(fg.blue()),
        0.35,
    );
    rounded_rect(cr, pad, pad, w, h, 8.0);
    let _ = cr.stroke();
    let monitor = MonitorRect {
        x: 0,
        y: 0,
        width: vw as i32,
        height: vh as i32,
    };
    let scaled_margin = (f64::from(bottom_margin.max(0)) * vh / 700.0).round() as i32;
    let kb_w = 420.0_f64;
    let kb_h = 150.0_f64;
    let (kx, ky) = placement::compute(
        mode,
        px,
        py,
        kb_w as i32,
        kb_h as i32,
        monitor,
        scaled_margin,
    );
    let x = pad + f64::from(kx) * sx;
    let y = pad + f64::from(ky) * sy;
    let kw = kb_w * sx;
    let kh = kb_h * sy;
    cr.set_source_rgba(0.878, 0.627, 0.188, 0.96);
    rounded_rect(cr, x, y, kw, kh, (6.0 * sx).max(3.0));
    let _ = cr.fill();
    cr.set_source_rgba(0.078, 0.196, 0.235, 0.55);
    for row in 0..3 {
        let ry = y + kh * (0.18 + 0.26 * row as f64);
        let rx = x + kw * 0.08;
        rounded_rect(cr, rx, ry, kw * 0.84, kh * 0.16, (2.0 * sx).max(1.0));
        let _ = cr.fill();
    }
}

fn strings_lang(config: &Config) -> Lang {
    Lang::resolve(&config.keyboard.language)
}

/// Build the Layout settings page and register its searchable rows.
pub(crate) fn build_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> GtkBox {
    let grid_state = Rc::clone(state);
    let mut customize = PageBuilder::new(SettingsPage::Layout, rows);
    customize.section(strings.settings_section_languages);
    customize.note(strings.settings_input_languages_hint);
    // Two columns of language switches in a grid that fits the settings
    // width (a homogeneous FlowBox overflowed and created horizontal scroll).
    let lang_grid = gtk::Grid::new();
    lang_grid.set_column_spacing(24);
    lang_grid.set_row_spacing(6);
    for (index, raw_code) in INPUT_LAYOUTS.iter().enumerate() {
        let code = *raw_code;
        let item = GtkBox::new(Orientation::Horizontal, 8);
        let name = Label::new(Some(input_layout_name(strings_lang(config), code)));
        name.set_halign(Align::Start);
        let switch = Switch::new();
        switch.set_active(
            config
                .keyboard
                .input_languages
                .iter()
                .any(|selected| selected == code),
        );
        switch.set_halign(Align::End);
        switch.set_tooltip_text(Some(code));
        {
            let st = Rc::clone(state);
            switch.connect_state_set(move |_, value| {
                let selected = st.borrow().config.keyboard.input_languages.clone();
                let next: Vec<String> = INPUT_LAYOUTS
                    .iter()
                    .filter(|candidate| {
                        if **candidate == code {
                            value
                        } else {
                            selected.iter().any(|chosen| chosen == *candidate)
                        }
                    })
                    .map(|candidate| candidate.to_string())
                    .collect();
                let _ = apply_setting(&st, "input_languages", &next.join(","));
                Propagation::Proceed
            });
        }
        item.append(&name);
        item.append(&switch);
        let row = (index / 2) as i32;
        let col = ((index % 2) * 2) as i32;
        lang_grid.attach(&item, col, row, 1, 1);
    }
    customize.widget_row(
        &lang_grid,
        &format!(
            "{} {}",
            strings.settings_input_languages,
            INPUT_LAYOUTS.join(" ")
        ),
        false,
    );
    let digit_box = DropDown::from_strings(&[
        strings.settings_digits_latin,
        strings.settings_digits_arabic,
    ]);
    digit_box.set_selected(u32::from(config.keyboard.digit_style == DIGIT_STYLE_ARABIC));
    digit_box.set_halign(Align::End);
    {
        let st = Rc::clone(state);
        digit_box.connect_selected_notify(move |combo| {
            let style = if combo.selected() == 1 {
                DIGIT_STYLE_ARABIC
            } else {
                kibo_core::config::DIGIT_STYLE_LATIN
            };
            let _ = apply_setting(&st, "digit_style", style);
        });
    }
    customize.add(strings.settings_digit_style, &digit_box, "digit_style");
    customize.note(strings.settings_digit_style_hint);
    customize.switch(
        &grid_state,
        strings.settings_newline_key,
        "newline_key",
        config.keyboard.newline_key,
    );

    customize.section(strings.settings_section_position);
    let mode_box = DropDown::from_strings(&[
        strings.settings_position_free,
        strings.settings_position_center,
        strings.settings_position_custom,
    ]);
    mode_box.set_selected(match config.keyboard.position_mode.as_str() {
        POSITION_CENTER => 1,
        POSITION_CUSTOM => 2,
        _ => 0,
    });
    mode_box.set_halign(Align::End);
    customize.add(strings.settings_position_mode, &mode_box, "position_mode");
    {
        let st = Rc::clone(state);
        mode_box.connect_selected_notify(move |combo| {
            let mode = match combo.selected() {
                1 => POSITION_CENTER,
                2 => POSITION_CUSTOM,
                _ => POSITION_FREE,
            };
            if st.borrow().config.keyboard.position_mode == mode {
                return;
            }
            if apply_setting(&st, "position_mode", mode).is_ok() {
                reopen_on_layout(&st);
            }
        });
    }
    customize.note(strings.settings_position_preview_hint);
    let area = DrawingArea::new();
    area.set_content_width(440);
    area.set_content_height(132);
    area.set_hexpand(true);
    area.add_css_class("kibo-position-preview");
    area.set_tooltip_text(Some(strings.settings_position_preview_hint));
    let drag_pending: Rc<RefCell<Option<(u32, u32)>>> = Rc::new(RefCell::new(None));
    {
        let st = Rc::clone(state);
        let pending = Rc::clone(&drag_pending);
        area.set_draw_func(move |area, cr, width, height| {
            let (mode, px, py, margin) = {
                let s = st.borrow();
                let (px, py) = pending
                    .borrow()
                    .unwrap_or((s.config.keyboard.position_x, s.config.keyboard.position_y));
                (
                    s.config.keyboard.position_mode.clone(),
                    px,
                    py,
                    s.config.keyboard.bottom_margin,
                )
            };
            let mode = if pending.borrow().is_some() {
                POSITION_CUSTOM
            } else {
                mode.as_str()
            };
            draw_position_preview(area, cr, width, height, mode, (px, py), margin);
        });
    }
    {
        let st = Rc::clone(state);
        let pending = Rc::clone(&drag_pending);
        let area = area.clone();
        let drag = gtk::GestureDrag::new();
        let origin: Rc<RefCell<Option<(f64, f64)>>> = Rc::new(RefCell::new(None));
        {
            let st = Rc::clone(&st);
            let origin = Rc::clone(&origin);
            let pending = Rc::clone(&pending);
            drag.connect_drag_begin(move |_, _, _| {
                let s = st.borrow();
                let monitor = MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 500,
                };
                let scaled_margin = (f64::from(s.config.keyboard.bottom_margin.max(0)) * 500.0
                    / 700.0)
                    .round() as i32;
                let (kx, ky) = placement::compute(
                    &s.config.keyboard.position_mode,
                    s.config.keyboard.position_x,
                    s.config.keyboard.position_y,
                    420,
                    150,
                    monitor,
                    scaled_margin,
                );
                *origin.borrow_mut() = Some((f64::from(kx), f64::from(ky)));
                *pending.borrow_mut() = None;
            });
        }
        {
            let pending = Rc::clone(&pending);
            let area = area.clone();
            drag.connect_drag_update(move |_, offset_x, offset_y| {
                let Some((ox, oy)) = *origin.borrow() else {
                    return;
                };
                let pad = 6.0_f64;
                let sx = (f64::from(area.width()) - 2.0 * pad).max(1.0) / 1000.0;
                let sy = (f64::from(area.height()) - 2.0 * pad).max(1.0) / 500.0;
                let vx = (ox + offset_x / sx).clamp(0.0, 580.0);
                let vy = (oy + offset_y / sy).clamp(0.0, 350.0);
                let monitor = MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 500,
                };
                *pending.borrow_mut() = Some(placement::pin_fractions(
                    vx.round() as i32,
                    vy.round() as i32,
                    420,
                    150,
                    monitor,
                ));
                area.queue_draw();
            });
        }
        {
            let st = Rc::clone(&st);
            let pending = Rc::clone(&pending);
            drag.connect_drag_end(move |_, _, _| {
                let Some((px, py)) = pending.borrow_mut().take() else {
                    return;
                };
                if apply_setting(&st, "position", &format!("{px},{py}")).is_ok() {
                    reopen_on_layout(&st);
                }
            });
        }
        area.add_controller(drag);
    }
    customize.widget_row(&area, "position preview drag", false);
    let pos_mode = config.keyboard.position_mode.as_str();
    for (title, key, current) in [
        (
            strings.settings_position_x,
            "position_x",
            config.keyboard.position_x,
        ),
        (
            strings.settings_position_y,
            "position_y",
            config.keyboard.position_y,
        ),
    ] {
        let spin = SpinButton::with_range(0.0, 100.0, 1.0);
        spin.set_value(f64::from(current));
        spin.set_numeric(true);
        spin.set_halign(Align::End);
        spin.set_sensitive(pos_mode == POSITION_CUSTOM);
        {
            let st = Rc::clone(state);
            let area = area.clone();
            spin.connect_value_changed(move |spin| {
                let text = format!("{}", spin.value_as_int());
                let _ = apply_setting(&st, key, &text);
                area.queue_draw();
            });
        }
        customize.add(title, &spin, key);
    }
    let pin_box = GtkBox::new(Orientation::Horizontal, 6);
    let pin_button = Button::with_label(strings.settings_pin_position);
    let pin_status = Label::new(None);
    pin_status.add_css_class("kibo-settings-note");
    pin_box.append(&pin_button);
    pin_box.append(&pin_status);
    {
        let st = Rc::clone(state);
        pin_button.connect_clicked(move |_| match crate::window::pin_current_position(&st) {
            Some((px, py)) => {
                if apply_setting(&st, "position", &format!("{px},{py}")).is_ok() {
                    let message = st.borrow().strings.settings_position_pinned.to_string();
                    st.borrow_mut().set_status(&message);
                    reopen_on_layout(&st);
                }
            }
            None => {
                let message = st.borrow().strings.settings_position_failed.to_string();
                pin_status.set_label(&message);
                st.borrow_mut().set_status(&message);
            }
        });
    }
    customize.widget_row(&pin_box, "position pin current", false);

    customize.section(strings.settings_section_custom_layout);
    let source_text = if config.keyboard.layout_file.is_some() {
        strings.settings_layout_source_custom
    } else {
        strings.settings_layout_source_system
    };
    let source_label = Label::new(Some(source_text));
    source_label.set_halign(Align::End);
    customize.add(
        strings.settings_layout_current,
        &source_label,
        "custom_layout layout_file",
    );
    let layout_box = GtkBox::new(Orientation::Horizontal, 6);
    let open_editor = Button::with_label(strings.settings_open_layout_editor);
    open_editor.set_hexpand(true);
    {
        let st = Rc::clone(state);
        open_editor.connect_clicked(move |_| crate::layout_editor::open(&st));
    }
    let clear_layout = Button::with_label(strings.settings_clear_custom_layout);
    clear_layout.set_sensitive(config.keyboard.layout_file.is_some());
    {
        let st = Rc::clone(state);
        clear_layout.connect_clicked(move |_| {
            if apply_setting(&st, "layout_file", "").is_ok() {
                reopen_on_layout(&st);
            }
        });
    }
    layout_box.append(&open_editor);
    layout_box.append(&clear_layout);
    customize.widget_row(
        &layout_box,
        "custom_layout layout_file layout editor",
        false,
    );
    customize.note(strings.settings_custom_layout_hint);
    customize.into_page()
}

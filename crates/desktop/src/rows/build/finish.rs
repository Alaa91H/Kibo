//! Final page assembly: edit grid, scrolling container and scroll shortcuts.

use super::helpers::build_edit_grid;
use super::scroll::CLIPBOARD_ADJ;
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn finish_rows(
    rows_box: &gtk::Box,
    scroll_content: &gtk::Box,
    top_fixed: &gtk::Box,
    bottom_fixed: &gtk::Box,
    edit_grid: bool,
    edit_grid_buttons: &[Button],
    edit_utility_row: Option<gtk::Widget>,
    any_scroll: bool,
    current_page: Page,
    content_px: f32,
    scale: f32,
    key_spacing: i32,
    key_height: i32,
) {
    if edit_grid {
        if !edit_grid_buttons.is_empty() {
            let grid = build_edit_grid(
                edit_grid_buttons,
                content_px * scale,
                key_spacing,
                key_height,
            );
            scroll_content.append(&grid);
        }
        if let Some(row) = edit_utility_row {
            scroll_content.append(&row);
        }
    }
    if any_scroll {
        if top_fixed.first_child().is_some() {
            rows_box.append(top_fixed);
        }
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_vexpand(true);
        scroller.set_hexpand(true);
        scroller.set_overlay_scrolling(true);
        scroller.set_kinetic_scrolling(true);
        scroller.add_css_class("vk-page-scroll");
        scroller.set_child(Some(scroll_content));
        // Touch/mouse drag scrolling in addition to the mouse wheel, so the
        // clipboard list can be pulled down with a finger or the cursor.
        let adj = scroller.vadjustment();
        if current_page == Page::Clipboard {
            CLIPBOARD_ADJ.with(|slot| {
                *slot.borrow_mut() = Some(adj.clone());
            });
        }
        let drag = gtk::GestureDrag::new();
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        let adj_drag = adj.clone();
        drag.connect_drag_update(move |_, _, dy| {
            adj_drag.set_value(adj_drag.value() - dy);
        });
        scroller.add_controller(drag);
        let key_scroll = gtk::EventControllerKey::new();
        let adj_key = adj.clone();
        key_scroll.connect_key_pressed(move |_, key, _, _| {
            let page = adj_key.page_increment().max(20.0);
            let step = match key {
                gtk::gdk::Key::Up => 24.0,
                gtk::gdk::Key::Down => -24.0,
                gtk::gdk::Key::Page_Up => page,
                gtk::gdk::Key::Page_Down => -page,
                _ => return gtk::glib::Propagation::Proceed,
            };
            adj_key.set_value(adj_key.value() + step);
            gtk::glib::Propagation::Stop
        });
        scroller.add_controller(key_scroll);
        rows_box.append(&scroller);
        if bottom_fixed.first_child().is_some() {
            rows_box.append(bottom_fixed);
        }
    }
}

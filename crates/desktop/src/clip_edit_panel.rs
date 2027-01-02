//! Floating clipboard edit card shown directly above the keyboard.
//!
//! Matches the reference sheet: a dark rounded card with the localized
//! "Edit" title at the trailing edge, an underlined text field, and Save /
//! Cancel actions below it. Long text scrolls inside the card with a drag,
//! the mouse wheel, or the arrow / paging keys handled by the clipboard edit
//! key handler. The card never takes focus: the keyboard keys edit the draft
//! and the separate window stays above the keyboard.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{Align, Application, ApplicationWindow, Orientation};

use crate::app::KeyboardApp;

pub(crate) struct ClipEditPanel {
    pub(crate) window: ApplicationWindow,
    pub(crate) card: gtk::Box,
    pub(crate) title: gtk::Label,
    pub(crate) scroller: gtk::ScrolledWindow,
    pub(crate) view: gtk::TextView,
    pub(crate) buffer: gtk::TextBuffer,
    pub(crate) actions: gtk::Box,
    pub(crate) save: gtk::Button,
    pub(crate) cancel: gtk::Button,
}

/// Build the hidden edit card window. It is shown only while a clipboard
/// entry is being edited.
pub(crate) fn build(
    application: &Application,
    strings: &crate::i18n::Strings,
    width: u32,
) -> ClipEditPanel {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo edit")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("vk-window");
    window.add_css_class("vk-edit-window");
    window.set_can_focus(false);

    let root = gtk::Box::new(Orientation::Vertical, 0);
    root.add_css_class("vk-edit-root");
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);

    let card = gtk::Box::new(Orientation::Vertical, 10);
    card.add_css_class("vk-edit-card");
    card.set_size_request((width as i32 - 64).max(300), -1);

    let title = gtk::Label::new(Some(strings.clip_manage));
    title.add_css_class("vk-edit-title");
    title.set_halign(Align::End);
    title.set_xalign(1.0);
    title.set_hexpand(true);
    card.append(&title);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_overlay_scrolling(true);
    scroller.set_min_content_height(44);
    scroller.add_css_class("vk-edit-scroll");
    let view = gtk::TextView::new();
    view.add_css_class("vk-edit-input");
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_editable(false);
    view.set_cursor_visible(true);
    view.set_accepts_tab(false);
    view.set_can_focus(false);
    view.set_left_margin(0);
    view.set_right_margin(0);
    view.set_top_margin(2);
    view.set_bottom_margin(4);
    view.set_pixels_above_lines(2);
    view.set_pixels_below_lines(2);
    let buffer = view.buffer();
    scroller.set_child(Some(&view));

    let underline = gtk::Box::new(Orientation::Horizontal, 0);
    underline.add_css_class("vk-edit-underline");
    underline.set_size_request(-1, 2);

    let actions = gtk::Box::new(Orientation::Horizontal, 8);
    actions.set_halign(Align::Start);
    actions.set_direction(gtk::TextDirection::Ltr);
    let save = gtk::Button::with_label(strings.clip_save);
    save.add_css_class("vk-edit-action");
    save.set_focus_on_click(false);
    save.set_can_focus(false);
    let cancel = gtk::Button::with_label(strings.clip_edit_cancel);
    cancel.add_css_class("vk-edit-action");
    cancel.add_css_class("vk-edit-cancel");
    cancel.set_focus_on_click(false);
    cancel.set_can_focus(false);
    actions.append(&save);
    actions.append(&cancel);

    card.append(&scroller);
    card.append(&underline);
    card.append(&actions);
    root.append(&card);
    window.set_child(Some(&root));
    window.set_visible(false);

    ClipEditPanel {
        window,
        card,
        title,
        scroller,
        view,
        buffer,
        actions,
        save,
        cancel,
    }
}

/// Wire the Save / Cancel buttons and the wheel / drag scrolling controllers.
pub(crate) fn wire(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let st = Rc::clone(state);
        let save = state.borrow().clip_edit_panel.save.clone();
        save.connect_clicked(move |_| crate::rows::save_clip_edit(&st));
    }
    {
        let st = Rc::clone(state);
        let cancel = state.borrow().clip_edit_panel.cancel.clone();
        cancel.connect_clicked(move |_| crate::rows::cancel_clip_edit(&st));
    }
    let (card, scroller) = {
        let st = state.borrow();
        (
            st.clip_edit_panel.card.clone(),
            st.clip_edit_panel.scroller.clone(),
        )
    };
    // Mouse wheel over the whole card scrolls the long text field.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    {
        let st = Rc::clone(state);
        wheel.connect_scroll(move |_, _, dy| {
            scroll_lines(&st, dy * 3.0);
            glib::Propagation::Stop
        });
    }
    card.add_controller(wheel);
    // Touch-like drag scroll inside the text area.
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    let start = Rc::new(Cell::new(0.0));
    {
        let scroller = scroller.clone();
        let start = Rc::clone(&start);
        drag.connect_drag_begin(move |_, _, _| {
            let adj = scroller.vadjustment();
            start.set(adj.value());
        });
    }
    {
        let scroller = scroller.clone();
        drag.connect_drag_update(move |_, _, offset_y| {
            let adj = scroller.vadjustment();
            let max = (adj.upper() - adj.page_size()).max(adj.lower());
            adj.set_value((start.get() - offset_y).clamp(adj.lower(), max));
        });
    }
    scroller.add_controller(drag);
}

/// Scroll the text field by `lines` (positive scrolls down).
pub(crate) fn scroll_lines(state: &Rc<RefCell<KeyboardApp>>, lines: f64) {
    let adj = {
        let st = state.borrow();
        st.clip_edit_panel.scroller.vadjustment()
    };
    let max = (adj.upper() - adj.page_size()).max(adj.lower());
    adj.set_value((adj.value() + lines * 24.0).clamp(adj.lower(), max));
}

/// Hide the edit card (cancel, save, hide or private mode).
pub(crate) fn hide(st: &mut KeyboardApp) {
    st.clip_edit_panel.window.set_visible(false);
}

/// Update the card contents from the draft and cursor; show or hide it.
pub(crate) fn refresh(state: &Rc<RefCell<KeyboardApp>>) {
    let (active, draft, cursor, title, save_label, cancel_label, direction) = {
        let st = state.borrow();
        let active = st.transient.clip_edit_active();
        let title = crate::rows::clip_edit_label(&st).to_string();
        let save_label = st.strings.clip_save.to_string();
        let cancel_label = st.strings.clip_edit_cancel.to_string();
        (
            active,
            st.transient.clip_edit_draft().to_string(),
            st.transient.clip_edit_cursor() as i32,
            title,
            save_label,
            cancel_label,
            st.window.direction(),
        )
    };
    {
        let st = state.borrow();
        let panel = &st.clip_edit_panel;
        if !active {
            panel.window.set_visible(false);
            return;
        }
        panel.title.set_label(&title);
        panel.save.set_label(&save_label);
        panel.cancel.set_label(&cancel_label);
        panel.card.set_direction(direction);
        // Title stays at the right edge: End/1.0 in LTR, Start/0.0 in RTL.
        // The actions box runs LTR with Save on the left, so Start pins the
        // buttons to the left edge.
        let rtl = direction == gtk::TextDirection::Rtl;
        panel
            .title
            .set_halign(if rtl { Align::Start } else { Align::End });
        panel.title.set_xalign(if rtl { 0.0 } else { 1.0 });
        panel.title.set_direction(direction);
        panel.actions.set_halign(Align::Start);
        // Follow the draft's first strong character so Latin text in an RTL
        // interface (and Arabic text in an LTR interface) reads naturally;
        // an empty or neutral draft uses the interface direction.
        panel
            .view
            .set_direction(crate::text_dir::base_direction(&draft, direction));
        // Grow the field with the draft up to the card's maximum height so a
        // long clipboard text shows several lines before it starts scrolling.
        let visual_lines: usize = draft
            .split('\n')
            .map(|line| (line.chars().count().div_ceil(30)).max(1))
            .sum();
        let field_height = ((visual_lines as i32) * 28 + 10).clamp(44, 132);
        panel.scroller.set_min_content_height(field_height);
        let (start, end) = panel.buffer.bounds();
        let current = panel.buffer.text(&start, &end, false);
        if current.as_str() != draft {
            panel.buffer.set_text(&draft);
        }
        let iter = panel
            .buffer
            .iter_at_offset(cursor.clamp(0, draft.chars().count() as i32));
        panel.buffer.place_cursor(&iter);
        panel
            .view
            .scroll_to_mark(&panel.buffer.get_insert(), 0.05, false, 0.0, 0.0);
        panel.window.set_visible(true);
    }
    place(state);
    // The first layout pass after showing can report a 1x1 window; place
    // again shortly after so the card sits directly above the keyboard.
    let later = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(90), move || {
        place(&later);
    });
}

/// Reposition the card above the keyboard when it is visible.
pub(crate) fn place(state: &Rc<RefCell<KeyboardApp>>) {
    let st = state.borrow();
    sync_panel(&st);
}

/// Same as [`place`] for callers that already hold a borrow (window move or
/// resize paths).
pub(crate) fn sync_panel(st: &KeyboardApp) {
    let panel = &st.clip_edit_panel;
    if !panel.window.is_visible() {
        return;
    }
    let panel_w = panel.window.width().max(1);
    let panel_h = panel.window.height().max(1);
    if panel_w < 4 || panel_h < 4 {
        return;
    }
    let keyboard_w = st.window.width().max(1);
    let monitor_top = crate::app::monitor_geometry()
        .map(|area| area.y())
        .unwrap_or(0);
    let (x, y) = crate::translator::bar_position(
        st.x11_pos.0,
        st.x11_pos.1,
        keyboard_w,
        panel_w,
        panel_h,
        monitor_top,
    );
    #[cfg(not(target_os = "linux"))]
    {
        let above = st.config.keyboard.always_on_top;
        crate::desktop::place_window(&panel.window, x, y, panel_w, panel_h, above);
    }
    let _ = (x, y);
}

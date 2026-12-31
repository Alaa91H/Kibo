//! Submodule of the dynamic key rows.

use super::*;

/// Top-left corner of the popup surface relative to the keyboard surface.
/// The popup is a separate X11/Wayland popup surface, so its options are
/// matched by converting the pointer (keyboard window coordinates) into
/// popup-local coordinates.
pub(crate) fn popover_origin(popover: &gtk::Popover) -> Option<(f64, f64)> {
    let surface = popover.surface()?;
    let popup = surface.downcast::<gtk::gdk::Popup>().ok()?;
    Some((f64::from(popup.position_x()), f64::from(popup.position_y())))
}

/// Index of the bubble option under window point `point`, if any.
pub(crate) fn bubble_option_at(st: &KeyboardApp, point: (f64, f64)) -> Option<usize> {
    let popover = st.bubble_popover.as_ref()?;
    let (origin_x, origin_y) = popover_origin(popover)?;
    let local = (point.0 - origin_x, point.1 - origin_y);
    for (index, option) in st.bubble_buttons.iter().enumerate() {
        if let Some(rect) = option.compute_bounds(popover) {
            let x = f64::from(rect.x());
            let y = f64::from(rect.y());
            if local.0 >= x
                && local.0 <= x + f64::from(rect.width())
                && local.1 >= y
                && local.1 <= y + f64::from(rect.height())
            {
                return Some(index);
            }
        }
    }
    None
}

/// Highlight one bubble option (all others lose the selected class).
pub(crate) fn mark_bubble_option(st: &KeyboardApp, hit: Option<usize>) {
    for (index, option) in st.bubble_buttons.iter().enumerate() {
        if Some(index) == hit {
            option.add_css_class("vk-alt-selected");
        } else {
            option.remove_css_class("vk-alt-selected");
        }
    }
}

/// Attach the shared bubble box to a floating GtkPopover centered directly
/// above `anchor` (pointing at the key's center). No arrow is drawn: the
/// popup is one rounded pill whose middle sits on the key, and it can extend
/// past the keyboard edges like the Gboard key preview.
pub(crate) fn open_popover(state: &Rc<RefCell<KeyboardApp>>, anchor: &Button, interactive: bool) {
    let bubble = state.borrow().bubble_box.clone();
    if bubble.parent().is_some() {
        bubble.unparent();
    }
    let popover = gtk::Popover::new();
    popover.add_css_class("vk-bubble-popover");
    popover.set_has_arrow(false);
    popover.set_autohide(false);
    popover.set_focusable(false);
    popover.set_can_focus(false);
    popover.set_can_target(interactive);
    popover.set_position(gtk::PositionType::Top);
    popover.set_parent(anchor);
    bubble.set_can_target(interactive);
    bubble.set_visible(true);
    popover.set_child(Some(&bubble));
    // Interactive menus (clipboard long-press) sit above the keyboard window
    // itself: the keyboard is always-on-top, so a menu that overlaps it would
    // be hidden behind the keys on Windows. Pointing the popover at the window
    // top edge keeps the whole menu visible above the keyboard.
    let mut offset_y = 0;
    if interactive {
        let window = state.borrow().window.clone();
        if let Some(bounds) = anchor.compute_bounds(&window) {
            offset_y = -(bounds.y().round() as i32);
        }
    }
    let rect = gtk::gdk::Rectangle::new(0, offset_y, anchor.width().max(1), anchor.height().max(1));
    popover.set_pointing_to(Some(&rect));
    popover.popup();
    state.borrow_mut().bubble_popover = Some(popover);
}

/// Show the alternate popup directly above the held key. The options are
/// display-only: the held key's gesture tracks the finger and picks the
/// highlighted option on release, so the popup stays exactly while pressed.
pub(crate) fn show_bubble(
    state: &Rc<RefCell<KeyboardApp>>,
    label: &str,
    options: &[String],
    anchor: &Button,
) -> bool {
    if !state
        .borrow()
        .engine
        .allows(engine::PrivacyAction::KeyPreview)
    {
        hide_bubble(state);
        return false;
    }
    // Never show a popup option the bundled color emoji font cannot draw:
    // hold keys fall back to a normal press instead of showing a symbol.
    if options.iter().any(|option| {
        crate::emoji_ui::is_emoji_glyph(option)
            && !crate::emoji_font::glyph_supported(anchor, option)
    }) {
        hide_bubble(state);
        return false;
    }
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    bubble.set_orientation(gtk::Orientation::Horizontal);
    bubble.set_spacing(4);
    bubble.remove_css_class("vk-clip-menu");
    let mut buttons = Vec::new();
    // Gboard punctuation popup: 8 columns by 2 rows. Shorter lists (Arabic
    // letter forms, skin tones) keep one tidy row above the key.
    let columns = options.len().clamp(1, 8);
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(4);
    grid.set_halign(gtk::Align::Center);
    for (index, option) in options.iter().enumerate() {
        let button = Button::with_label(&display_label(option));
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.set_can_target(false);
        button.add_css_class("vk-key");
        button.add_css_class("vk-alt");
        if crate::emoji_ui::is_emoji_glyph(option) {
            // Skin-tone choices must use the color emoji font like the held
            // emoji key; Arabic letter alternates keep the text font.
            button.add_css_class("vk-emoji-glyph");
            crate::emoji_font::apply_button_font(&button);
        }
        grid.attach(
            &button,
            (index % columns) as i32,
            (index / columns) as i32,
            1,
            1,
        );
        buttons.push(button);
    }
    bubble.append(&grid);
    open_popover(state, anchor, false);
    {
        let mut st = state.borrow_mut();
        if let Some(previous) = st.bubble_anchor.replace(anchor.clone()) {
            previous.remove_css_class("vk-key-long-press");
        }
        anchor.add_css_class("vk-key-long-press");
        st.bubble_visible = true;
        st.bubble_key = label.to_string();
        st.bubble_options = options.to_vec();
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "VKBD bubble options={} anchored=key",
            options.len()
        ));
    }
    schedule_geometry(state);
    true
}

/// Hide the alternate-symbol bubble and forget its options.
pub(crate) fn hide_bubble(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let mut st = state.borrow_mut();
        if !st.bubble_visible && st.bubble_buttons.is_empty() {
            return;
        }
        st.reset_bubble();
    }
    schedule_geometry(state);
}

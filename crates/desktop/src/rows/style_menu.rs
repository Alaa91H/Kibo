//! Floating writing-style picker shown above the keyboard.

use super::*;

/// Bubble key recorded while the style list is open (toggles on second tap).
pub(crate) const STYLE_MENU_KEY: &str = "arabic_style";
/// Height of one style row; all 14 rows fit above the keyboard on a
/// full-height display and the list scrolls on a short one.
const STYLE_ROW_HEIGHT: i32 = 30;
const STYLE_ROW_GAP: i32 = 2;
/// Maximum height of the list before it scrolls.
const STYLE_LIST_MAX_HEIGHT: i32 = 14 * (STYLE_ROW_HEIGHT + STYLE_ROW_GAP);

/// Open the full style list in the shared floating popover, or close it when
/// it is already open. `anchor` is the key or toolbar button that opened it.
pub(crate) fn toggle_style_menu(state: &Rc<RefCell<KeyboardApp>>, anchor: Option<Button>) {
    let was_open = {
        let st = state.borrow();
        st.bubble_visible && st.bubble_key == STYLE_MENU_KEY
    };
    hide_bubble(state);
    if was_open {
        return;
    }
    let anchor = anchor.unwrap_or_else(|| state.borrow().style_button.clone());
    let (strings, active, ui_dir, width) = {
        let st = state.borrow();
        let ui_dir = crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui);
        let width = (st.window.width() - 64).clamp(260, 360);
        (
            st.strings,
            st.config.keyboard.arabic_style.clone(),
            ui_dir,
            width,
        )
    };
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    bubble.set_orientation(gtk::Orientation::Vertical);
    bubble.set_spacing(4);
    bubble.set_direction(ui_dir);
    bubble.add_css_class("vk-clip-menu");

    let title = gtk::Label::new(Some(strings.arabic_style_tooltip));
    title.add_css_class("vk-style-title");
    title.set_halign(gtk::Align::Start);
    bubble.append(&title);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_overlay_scrolling(true);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(STYLE_LIST_MAX_HEIGHT);
    scroller.set_can_focus(false);

    let list = gtk::Box::new(gtk::Orientation::Vertical, STYLE_ROW_GAP);
    list.add_css_class("vk-style-list");
    let mut buttons = Vec::new();
    for style in domain::arabic_styles::STYLES {
        let button = Button::new();
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("vk-key");
        button.add_css_class("vk-clip-menu-item");
        button.add_css_class("vk-style-item");
        if style == active {
            button.add_css_class("vk-style-active");
        }
        button.set_size_request(width, STYLE_ROW_HEIGHT);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_valign(gtk::Align::Center);
        let check = gtk::Label::new(Some(if style == active { "✓" } else { "" }));
        check.add_css_class("vk-style-check");
        check.set_size_request(18, -1);
        // Each row shows the style name written in that style itself.
        let preview = crate::i18n::style_preview_name(&strings, style);
        let name = gtk::Label::new(Some(&preview));
        name.set_direction(crate::text_dir::base_direction(&preview, ui_dir));
        name.set_halign(gtk::Align::Start);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&check);
        row.append(&name);
        button.set_child(Some(&row));
        button.update_property(&[gtk::accessible::Property::Label(&preview)]);
        let click_state = Rc::clone(state);
        button.connect_clicked(move |_| select_arabic_style(&click_state, style));
        list.append(&button);
        buttons.push(button);
    }
    scroller.set_child(Some(&list));
    bubble.append(&scroller);

    open_popover(state, &anchor, true);
    {
        let mut st = state.borrow_mut();
        st.bubble_visible = true;
        st.bubble_key = STYLE_MENU_KEY.to_string();
        st.bubble_options = domain::arabic_styles::STYLES
            .iter()
            .map(|style| style.to_string())
            .collect();
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "VKBD bubble kind=arabi_style options={}",
            domain::arabic_styles::STYLES.len()
        ));
    }
    schedule_geometry(state);
}

/// Apply one style from the list, save it, show its name and refresh the keys.
pub(crate) fn select_arabic_style(state: &Rc<RefCell<KeyboardApp>>, style: &str) {
    hide_bubble(state);
    let name = {
        let st = state.borrow();
        crate::i18n::style_name(&st.strings, style)
    };
    let _ = crate::settings::apply_setting(state, "arabic_style", style);
    {
        let mut st = state.borrow_mut();
        let status = format!("{}: {name}", st.strings.arabic_style_tooltip);
        st.set_status(&status);
        st.emit(&format!(
            "VKBD arabic style={style} name=\"{name}\" via=list"
        ));
    }
}

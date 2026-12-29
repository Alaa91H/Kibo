use super::*;

pub(crate) fn build_shell(application: &Application, strings: &Strings) -> Shell {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("vk-window");
    install_css();

    // Equal 8 px margins on all four sides and one small gap between blocks:
    // no reserved status strip, no empty suggestion boxes and no bottom bar.
    let root = GtkBox::new(Orientation::Vertical, 4);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);
    // Keep the window width stable across pages (letters is the widest page;
    // emoji and clipboard pages must not shrink the window sideways).
    root.set_size_request(768, -1);

    // Toolbar: title, language switch button, hide button. The toolbar is
    // also the drag area for moving the keyboard window.
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    toolbar.add_css_class("vk-toolbar");
    toolbar.set_halign(Align::Fill);
    toolbar.set_hexpand(true);
    toolbar.set_tooltip_text(Some(strings.drag_tooltip));
    // Quick-paste chip(s) for a fresh copy: hidden unless a new copy arrives.
    // They sit before the title so showing them only shrinks the flexible
    // title; the other toolbar buttons keep their exact positions.
    let quick_button = Button::with_label("⇩");
    quick_button.set_focus_on_click(false);
    quick_button.set_can_focus(false);
    quick_button.add_css_class("vk-chip");
    quick_button.add_css_class("vk-quick");
    quick_button.set_tooltip_text(Some(strings.quick_paste_tooltip));
    quick_button.set_visible(false);
    if let Some(label) = quick_button
        .child()
        .and_then(|child| child.downcast::<Label>().ok())
    {
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_max_width_chars(16);
    }
    toolbar.append(&quick_button);
    let quick_clear_button = Button::with_label("✕");
    quick_clear_button.set_focus_on_click(false);
    quick_clear_button.set_can_focus(false);
    quick_clear_button.add_css_class("vk-chip");
    quick_clear_button.set_tooltip_text(Some(strings.quick_dismiss_tooltip));
    quick_clear_button.set_visible(false);
    toolbar.append(&quick_clear_button);
    let drag_hint = Label::new(Some("⠿"));
    drag_hint.add_css_class("vk-toolbar-drag");
    drag_hint.set_can_target(false);
    toolbar.append(&drag_hint);
    let title = Label::new(Some(strings.app_title));
    title.add_css_class("vk-title");
    // The title keeps its natural width; every toolbar button below expands
    // equally so the bar spans the whole keyboard width.
    title.set_hexpand(false);
    title.set_halign(Align::Start);
    title.set_can_target(false);
    toolbar.append(&title);

    let mode_button = Button::with_label("123");
    mode_button.set_focus_on_click(false);
    mode_button.set_can_focus(false);
    mode_button.add_css_class("vk-chip");
    mode_button.set_tooltip_text(Some(strings.symbols_tooltip));
    toolbar.append(&mode_button);

    let emoji_button = Button::with_label("😀");
    emoji_button.set_focus_on_click(false);
    emoji_button.set_can_focus(false);
    emoji_button.add_css_class("vk-chip");
    emoji_button.add_css_class("vk-emoji-chip");
    if crate::emoji_font::glyph_supported(&emoji_button, "😀") {
        crate::emoji_font::apply_button_font(&emoji_button);
    } else {
        // Never draw a tofu box or a text symbol in place of an emoji: hide
        // the emoji picker entry when the bundled color font is unavailable.
        emoji_button.set_visible(false);
    }
    emoji_button.set_tooltip_text(Some(strings.emoji_tooltip));
    toolbar.append(&emoji_button);

    let clip_button = Button::with_label("📋");
    clip_button.set_focus_on_click(false);
    clip_button.set_can_focus(false);
    clip_button.add_css_class("vk-chip");
    clip_button.add_css_class("vk-emoji-chip");
    if crate::emoji_font::glyph_supported(&clip_button, "📋") {
        crate::emoji_font::apply_button_font(&clip_button);
    } else {
        clip_button.remove_css_class("vk-emoji-chip");
        clip_button.set_label("Clip");
    }
    clip_button.set_tooltip_text(Some(strings.clipboard_tooltip));
    toolbar.append(&clip_button);

    let private_button = Button::with_label(strings.private_mode);
    private_button.set_focus_on_click(false);
    private_button.set_can_focus(false);
    private_button.add_css_class("vk-chip");
    private_button.set_tooltip_text(Some(strings.private_mode_tooltip));
    toolbar.append(&private_button);

    let fn_button = Button::with_label("Fn");
    fn_button.set_focus_on_click(false);
    fn_button.set_can_focus(false);
    fn_button.add_css_class("vk-chip");
    fn_button.set_tooltip_text(Some(strings.fn_tooltip));
    toolbar.append(&fn_button);

    let edit_button = Button::with_label("✏");
    edit_button.set_focus_on_click(false);
    edit_button.set_can_focus(false);
    edit_button.add_css_class("vk-chip");
    edit_button.set_tooltip_text(Some(strings.edit_tooltip));
    toolbar.append(&edit_button);
    let phone_button = Button::with_label("☎");
    phone_button.set_focus_on_click(false);
    phone_button.set_can_focus(false);
    phone_button.add_css_class("vk-chip");
    phone_button.set_tooltip_text(Some(strings.phone_tooltip));
    toolbar.append(&phone_button);

    let translate_button = Button::with_label("🌐");
    translate_button.set_focus_on_click(false);
    translate_button.set_can_focus(false);
    translate_button.add_css_class("vk-chip");
    translate_button.add_css_class("vk-emoji-chip");
    if crate::emoji_font::glyph_supported(&translate_button, "🌐") {
        crate::emoji_font::apply_button_font(&translate_button);
    } else {
        translate_button.remove_css_class("vk-emoji-chip");
        translate_button.set_label("Tr");
    }
    translate_button.set_tooltip_text(Some(strings.translate_tooltip));
    toolbar.append(&translate_button);

    let settings_button = Button::with_label("⚙");
    settings_button.set_focus_on_click(false);
    settings_button.set_can_focus(false);
    settings_button.add_css_class("vk-chip");
    settings_button.set_tooltip_text(Some(strings.settings_tooltip));
    toolbar.append(&settings_button);

    let lang_button = Button::with_label("EN ⇄");
    lang_button.set_focus_on_click(false);
    lang_button.set_can_focus(false);
    lang_button.add_css_class("vk-chip");
    lang_button.set_tooltip_text(Some(strings.switch_layout));
    toolbar.append(&lang_button);

    let hide_button = Button::with_label(strings.hide);
    hide_button.set_focus_on_click(false);
    hide_button.set_can_focus(false);
    hide_button.add_css_class("vk-chip");
    hide_button.set_tooltip_text(Some(strings.hide_tooltip));
    toolbar.append(&hide_button);
    // Stretch every toolbar button across the bar so it reaches the keyboard
    // edges on both sides (buttons share the free width equally).
    let mut child = toolbar.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if widget.is::<Button>() {
            widget.set_hexpand(true);
            widget.set_halign(Align::Fill);
        }
        child = next;
    }

    root.append(&toolbar);

    // Status line: hidden until a message exists, so no empty strip takes space.
    let status_label = Label::new(None);
    status_label.add_css_class("vk-status");
    status_label.set_wrap(false);
    status_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status_label.set_visible(false);
    root.append(&status_label);

    // The translation bar is its own non-focusable window placed above the
    // keyboard (built by `build_translate_bar`); the keyboard window never
    // changes height when translation opens.

    // Suggestion strip (WA-01): only non-empty slots are shown, and the whole
    // strip is hidden while there is no suggestion (no empty boxes). It lives
    // in its own window above the keyboard, so showing suggestions never
    // moves the keys or changes the keyboard height.
    let suggest_bar = GtkBox::new(Orientation::Horizontal, 6);
    suggest_bar.set_halign(Align::Center);
    suggest_bar.set_visible(false);
    let suggest_buttons: [Button; 3] = std::array::from_fn(|_| Button::new());
    for button in &suggest_buttons {
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("vk-suggest");
        button.set_size_request(210, 34);
        button.set_sensitive(false);
        button.set_visible(false);
        button.set_tooltip_text(Some(strings.suggestion_tooltip));
        suggest_bar.append(button);
    }
    let suggest_window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo suggestions")
        .decorated(false)
        .resizable(false)
        .build();
    suggest_window.add_css_class("vk-window");
    suggest_window.add_css_class("vk-suggest-window");
    suggest_window.set_can_focus(false);
    let suggest_root = GtkBox::new(Orientation::Vertical, 0);
    suggest_root.set_margin_top(4);
    suggest_root.set_margin_bottom(4);
    suggest_root.set_margin_start(4);
    suggest_root.set_margin_end(4);
    suggest_root.append(&suggest_bar);
    suggest_window.set_child(Some(&suggest_root));

    // Key rows, rebuilt from the active layout.
    let rows_box = GtkBox::new(Orientation::Vertical, 4);
    rows_box.set_halign(Align::Fill);
    rows_box.set_hexpand(true);
    root.append(&rows_box);

    // The keyboard content fills the window; only the swipe trail is an
    // overlay (the alternate bubble is a popover attached to its key), so no
    // layout row is reserved for either.
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&root));
    let swipe_trail = crate::swipe_ui::SwipeTrail::new();
    overlay.add_overlay(&swipe_trail.area);
    // The shared bubble box lives inside a floating GtkPopover attached to
    // the held key (see `rows::open_popover`), so the popup is always centered
    // above the key and can extend past the keyboard edges like Gboard.
    let bubble_box = GtkBox::new(Orientation::Horizontal, 4);
    bubble_box.add_css_class("vk-bubble");
    window.set_child(Some(&overlay));
    let bar = build_translate_bar(application, strings);
    Shell {
        window,
        rows_box,
        mode_button,
        emoji_button,
        clip_button,
        private_button,
        quick_button,
        quick_clear_button,
        fn_button,
        edit_button,
        phone_button,
        translate_button,
        bubble_box,
        swipe_trail,
        translate_window: bar.window,
        translate_target: bar.target,
        translate_source: bar.source,
        translate_swap: bar.swap,
        translate_consent: bar.consent,
        translate_entry: bar.entry,
        translate_run: bar.run,
        translate_undo: bar.undo,
        translate_close: bar.close,
        translate_provider: bar.provider,
        translate_provider_popover: bar.provider_popover,
        translate_provider_title: bar.provider_title,
        translate_provider_rows: bar.provider_rows,
        translate_provider_status: bar.provider_status,
        translate_provider_check: bar.provider_check,
        suggest_buttons,
        lang_button,
        settings_button,
        hide_button,
        status_label,
        toolbar,
        suggest_bar,
        suggest_window,
        style_provider: install_dynamic_css(),
    }
}

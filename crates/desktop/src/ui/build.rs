use super::*;

pub(crate) fn build_shell(
    application: &Application,
    strings: &Strings,
    keyboard: &domain::config::KeyboardConfig,
) -> Shell {
    let window = ApplicationWindow::builder()
        .application(application)
        .title(strings.app_title)
        .decorated(false)
        // Resizable keeps Windows able to shrink the window when leaving
        // expanded mode; the window is borderless so no resize border shows.
        .resizable(true)
        .build();
    window.add_css_class("vk-window");
    install_css();
    // Compact, even margins on all four sides and one small gap between
    // blocks: no reserved status strip, no empty suggestion boxes and no
    // bottom bar, so the keyboard sits tight against the bottom edge.
    let margin = crate::window_metrics::WINDOW_MARGIN;
    let root = GtkBox::new(Orientation::Vertical, 3);
    root.set_margin_top(margin);
    root.set_margin_bottom(margin);
    root.set_margin_start(margin);
    root.set_margin_end(margin);
    root.set_vexpand(true);

    // Gboard toolbar: exactly six evenly spaced line icons — grid, clipboard,
    // text cursor, translate, emoji, settings. Empty toolbar space drags the
    // window; the extra tool buttons stay built for utility pages but are not
    // shown here, so the bar stays compact and uniform.
    let toolbar = GtkBox::new(Orientation::Horizontal, 0);
    toolbar.add_css_class("vk-toolbar");
    toolbar.set_halign(Align::Fill);
    toolbar.set_hexpand(true);
    toolbar.set_tooltip_text(Some(strings.drag_tooltip));
    let toolbar_items = GtkBox::new(Orientation::Horizontal, 0);
    toolbar_items.set_halign(Align::Fill);
    toolbar_items.set_hexpand(true);
    toolbar_items.set_homogeneous(true);
    toolbar.append(&toolbar_items);

    let mode_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Keypad,
        strings.symbols_tooltip,
    );
    toolbar_items.append(&mode_button);

    // Expand/collapse toggle right beside the grid/X button: one tap turns the
    // keyboard into a full-width large layout (at most 40% of screen height).
    let expand_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Expand,
        strings.window_expand,
    );
    expand_button.update_property(&[gtk::accessible::Property::Label(strings.window_expand)]);
    toolbar_items.append(&expand_button);

    let clip_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Clipboard,
        strings.clipboard_tooltip,
    );
    toolbar_items.append(&clip_button);

    let edit_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Edit,
        strings.edit_tooltip,
    );
    toolbar_items.append(&edit_button);

    let translate_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Translate,
        strings.translate_tooltip,
    );
    toolbar_items.append(&translate_button);

    // Writing-style button: visible when the `arabic_style_button` setting is
    // on (Arabic-script and Latin layouts); positioned before close (X).
    let style_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Style,
        strings.arabic_style_tooltip,
    );
    style_button.update_property(&[gtk::accessible::Property::Label(
        strings.arabic_style_tooltip,
    )]);
    style_button.set_visible(false);
    toolbar_items.append(&style_button);

    let voice_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Mic,
        strings.voice_tooltip,
    );
    voice_button.update_property(&[gtk::accessible::Property::Label(strings.voice_tooltip)]);
    toolbar_items.append(&voice_button);

    let emoji_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Emoji,
        strings.emoji_tooltip,
    );
    emoji_button.set_visible(keyboard.emoji_button);
    toolbar_items.append(&emoji_button);

    let settings_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Settings,
        strings.settings_tooltip,
    );
    toolbar_items.append(&settings_button);

    // Secondary tools remain constructed for wiring and utility pages but are
    // intentionally not part of the six-icon toolbar.
    let private_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Private,
        strings.private_mode_tooltip,
    );
    private_button.update_property(&[gtk::accessible::Property::Label(strings.private_mode)]);
    private_button.set_visible(false);
    // Listed in the toolbar box but hidden until `keyboard.toolbar_items`
    // includes `private`, so the toggle is opt-in through the toolbar editor.
    toolbar_items.append(&private_button);
    let fn_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Function,
        strings.fn_tooltip,
    );
    fn_button.set_visible(false);
    toolbar_items.append(&fn_button);
    let phone_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Phone,
        strings.phone_tooltip,
    );
    phone_button.set_visible(false);
    toolbar_items.append(&phone_button);
    let lang_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Language,
        strings.switch_layout,
    );
    lang_button.set_visible(false);
    // Close (X) button at the end of the toolbar: hides the keyboard. It
    // stays visible after the configured toolbar buttons on every page.
    let hide_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::Close,
        strings.hide_tooltip,
    );
    hide_button.update_property(&[gtk::accessible::Property::Label(strings.hide_tooltip)]);
    toolbar_items.append(&hide_button);

    // Quick-paste chip for a fresh copy: hidden unless a new copy arrives.
    let quick_button = Button::new();
    quick_button.set_focus_on_click(false);
    quick_button.set_can_focus(false);
    quick_button.add_css_class("vk-chip");
    quick_button.add_css_class("vk-quick");
    quick_button.add_css_class("vk-quick-chip");
    quick_button.set_tooltip_text(Some(strings.quick_paste_tooltip));
    quick_button.set_visible(false);
    let quick_box = GtkBox::new(Orientation::Horizontal, 3);
    quick_box.set_valign(Align::Center);
    quick_box.append(&crate::toolbar_icons::icon(
        crate::toolbar_icons::ToolbarIcon::QuickPaste,
    ));
    let quick_label = Label::new(None);
    quick_label.add_css_class("vk-quick-label");
    quick_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    quick_label.set_max_width_chars(8);
    quick_box.append(&quick_label);
    quick_button.set_child(Some(&quick_box));
    let quick_clear_button = crate::toolbar_icons::icon_button(
        crate::toolbar_icons::ToolbarIcon::QuickClear,
        strings.quick_dismiss_tooltip,
    );
    quick_clear_button.set_visible(false);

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
    rows_box.set_vexpand(true);
    rows_box.set_valign(Align::Fill);
    rows_box.set_homogeneous(true);
    // A scrolled window with hidden (external) scrollbars lets the rows keep
    // their natural minimum when the font grows but never enlarge the window:
    // the configured window frame stays authoritative and extra content is
    // clipped inside it instead of pushing the window larger.
    let rows_scroll = gtk::ScrolledWindow::new();
    rows_scroll.set_policy(gtk::PolicyType::External, gtk::PolicyType::External);
    rows_scroll.set_overlay_scrolling(true);
    rows_scroll.set_kinetic_scrolling(false);
    rows_scroll.set_propagate_natural_width(false);
    rows_scroll.set_propagate_natural_height(false);
    rows_scroll.set_hexpand(true);
    rows_scroll.set_vexpand(true);
    rows_scroll.set_halign(Align::Fill);
    rows_scroll.set_valign(Align::Fill);
    rows_scroll.add_css_class("vk-rows-scroll");
    rows_scroll.set_child(Some(&rows_box));
    root.append(&rows_scroll);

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
    let bar = build_translate_bar(application, strings, keyboard.window_width);
    let clip_edit_panel =
        crate::clip_edit_panel::build(application, strings, keyboard.window_width);
    // The shared helper applies the configured content size to the root, the
    // translation bar and the outer window with one margin on every side.
    crate::window_metrics::apply_keyboard_size(
        &window,
        &root,
        &bar.root,
        keyboard.window_width,
        keyboard.window_height,
    );
    Shell {
        window,
        root,
        rows_scroll,
        rows_box,
        mode_button,
        expand_button,
        style_button,
        emoji_button,
        clip_button,
        private_button,
        quick_button,
        quick_label,
        quick_clear_button,
        fn_button,
        edit_button,
        phone_button,
        translate_button,
        voice_button,
        clip_edit_panel,
        bubble_box,
        swipe_trail,
        translate_window: bar.window,
        translate_root: bar.root,
        translate_target: bar.target,
        translate_source: bar.source,
        translate_swap: bar.swap,
        translate_consent: bar.consent,
        translate_input: bar.input,
        translate_focus: bar.focus,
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
        overlay,
    }
}

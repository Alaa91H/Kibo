use super::*;

pub(super) fn appearance_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> PageBuilder {
    let grid_state = Rc::clone(state);
    let mut appearance = PageBuilder::new(SettingsPage::Appearance, Rc::clone(&rows));
    appearance.section(strings.settings_section_window);
    // Interface language: System (locale) plus every language in `Lang::ALL`
    // shown with its own name. Adding a language adds its row automatically.
    let mut language_labels: Vec<&'static str> = vec![strings.settings_language_system];
    language_labels.extend(Lang::ALL.iter().map(|lang| lang.native_name()));
    let language_box = DropDown::from_strings(&language_labels);
    let language_selected = if config.keyboard.language == domain::config::LANGUAGE_SYSTEM {
        0
    } else {
        Lang::ALL
            .iter()
            .position(|lang| lang.code() == config.keyboard.language)
            .map(|index| index + 1)
            .unwrap_or(0)
    };
    language_box.set_selected(language_selected as u32);
    language_box.set_halign(Align::End);
    {
        let st = Rc::clone(state);
        language_box.connect_selected_notify(move |combo| {
            let code = match combo.selected() {
                0 => domain::config::LANGUAGE_SYSTEM,
                index => Lang::ALL
                    .get(index.saturating_sub(1) as usize)
                    .map(|lang| lang.code())
                    .unwrap_or(domain::config::LANGUAGE_SYSTEM),
            };
            let _ = apply_setting(&st, "language", code);
        });
    }
    appearance.add(strings.settings_language, &language_box, "language");
    appearance.spin(
        &grid_state,
        strings.settings_side_margin,
        "side_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.side_margin),
    );
    appearance.spin(
        &grid_state,
        strings.settings_bottom_margin,
        "bottom_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.bottom_margin),
    );
    appearance.spin(
        &grid_state,
        strings.settings_keyboard_width,
        "window_width",
        f64::from(WINDOW_WIDTH_MIN),
        f64::from(WINDOW_WIDTH_MAX),
        f64::from(config.keyboard.window_width),
    );
    appearance.spin(
        &grid_state,
        strings.settings_keyboard_height,
        "window_height",
        f64::from(WINDOW_HEIGHT_MIN),
        f64::from(WINDOW_HEIGHT_MAX),
        f64::from(config.keyboard.window_height),
    );
    appearance.switch(
        &grid_state,
        strings.settings_always_on_top,
        "always_on_top",
        config.keyboard.always_on_top,
    );
    appearance.spin(
        &grid_state,
        strings.settings_opacity,
        "opacity",
        f64::from(OPACITY_MIN),
        100.0,
        f64::from(config.keyboard.opacity),
    );
    appearance.section(strings.settings_section_keys);
    let theme_box = DropDown::from_strings(&[
        strings.settings_theme_system,
        strings.settings_theme_dark,
        strings.settings_theme_light,
    ]);
    theme_box.set_selected(match config.keyboard.theme.as_str() {
        "light" => 2,
        "dark" => 1,
        _ => 0,
    });
    theme_box.set_halign(Align::End);
    {
        let st = Rc::clone(state);
        theme_box.connect_selected_notify(move |combo| {
            let theme = match combo.selected() {
                1 => "dark",
                2 => "light",
                _ => "system",
            };
            let _ = apply_setting(&st, "theme", theme);
        });
    }
    appearance.add(strings.settings_theme, &theme_box, "theme");
    appearance.spin(
        &grid_state,
        strings.settings_font_size,
        "font_size",
        f64::from(FONT_SIZE_MIN),
        f64::from(FONT_SIZE_MAX),
        f64::from(config.keyboard.font_size),
    );
    appearance.spin(
        &grid_state,
        strings.settings_key_width,
        "key_width",
        f64::from(KEY_WIDTH_MIN),
        f64::from(KEY_WIDTH_MAX),
        f64::from(config.keyboard.key_width),
    );
    appearance.spin(
        &grid_state,
        strings.settings_key_height,
        "key_height",
        f64::from(KEY_HEIGHT_MIN),
        f64::from(KEY_HEIGHT_MAX),
        f64::from(config.keyboard.key_height),
    );
    appearance.spin(
        &grid_state,
        strings.settings_key_spacing,
        "key_spacing",
        f64::from(KEY_SPACING_MIN),
        f64::from(KEY_SPACING_MAX),
        f64::from(config.keyboard.key_spacing),
    );
    appearance.spin(
        &grid_state,
        strings.settings_corner_radius,
        "corner_radius",
        0.0,
        f64::from(CORNER_RADIUS_MAX),
        f64::from(config.keyboard.corner_radius),
    );
    // Shortcut hint customization: size in pixels and color (color picker).
    appearance.spin(
        &grid_state,
        strings.settings_hint_size,
        "hint_size",
        f64::from(HINT_SIZE_MIN),
        f64::from(HINT_SIZE_MAX),
        f64::from(config.keyboard.hint_size),
    );
    let hint_color = ColorDialogButton::new(None);
    if let Ok(rgba) = gtk::gdk::RGBA::parse(config.keyboard.hint_color.as_str()) {
        hint_color.set_rgba(&rgba);
    }
    hint_color.set_halign(Align::End);
    hint_color.set_tooltip_text(Some(strings.settings_hint_color));
    {
        let st = Rc::clone(state);
        hint_color.connect_rgba_notify(move |button| {
            let color = button.rgba();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (color.red().clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.green().clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.blue().clamp(0.0, 1.0) * 255.0).round() as u8
            );
            // Apply only a real change, so opening the picker adds no undo step.
            if st.borrow().config.keyboard.hint_color != hex {
                let _ = apply_setting(&st, "hint_color", &hex);
            }
        });
    }
    appearance.add(strings.settings_hint_color, &hint_color, "hint_color");
    // Key letter and digit accent color. With no override the button shows
    // the theme text color; reset clears the override.
    let key_color_box = GtkBox::new(Orientation::Horizontal, 6);
    let key_color = ColorDialogButton::new(None);
    let default_key_color = if ui::theme_is_light(&config.keyboard) {
        "#0e232b"
    } else {
        "#ffffff"
    };
    let initial_key_color = config
        .keyboard
        .key_text_color
        .as_deref()
        .unwrap_or(default_key_color);
    if let Ok(rgba) = gtk::gdk::RGBA::parse(initial_key_color) {
        key_color.set_rgba(&rgba);
    }
    key_color.set_halign(Align::End);
    key_color.set_tooltip_text(Some(strings.settings_key_text_color));
    {
        let st = Rc::clone(state);
        key_color.connect_rgba_notify(move |button| {
            let color = button.rgba();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (color.red().clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.green().clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.blue().clamp(0.0, 1.0) * 255.0).round() as u8
            );
            if st.borrow().config.keyboard.key_text_color.as_deref() != Some(hex.as_str()) {
                let _ = apply_setting(&st, "key_text_color", &hex);
            }
        });
    }
    let key_color_reset = Button::with_label(strings.settings_default_value);
    key_color_reset.set_tooltip_text(Some(strings.settings_default_value));
    {
        let st = Rc::clone(state);
        key_color_reset.connect_clicked(move |_| {
            if apply_setting(&st, "key_text_color", "default").is_ok() {
                // Rebuild the page so the color swatch shows the theme color
                // again instead of the old custom color.
                reopen_on_page(&st, SettingsPage::Appearance.name());
            }
        });
    }
    key_color_box.append(&key_color);
    key_color_box.append(&key_color_reset);
    key_color_box.set_halign(Align::End);
    appearance.add(
        strings.settings_key_text_color,
        &key_color_box,
        "key_text_color",
    );

    appearance
}

pub(super) fn typing_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> PageBuilder {
    let grid_state = Rc::clone(state);
    let mut typing = PageBuilder::new(SettingsPage::Typing, Rc::clone(&rows));
    typing.section(strings.settings_section_aids);
    for (title, key, active) in [
        (
            strings.settings_suggestions,
            "suggestions",
            config.keyboard.suggestions,
        ),
        (
            strings.settings_learning,
            "learning",
            config.keyboard.learning,
        ),
        (
            strings.settings_autocorrect,
            "autocorrect",
            config.keyboard.autocorrect,
        ),
        (
            strings.settings_middle_correction,
            "middle_correction",
            config.typing.middle_correction,
        ),
        (
            strings.settings_nearby_correction,
            "nearby_correction",
            config.typing.nearby_correction,
        ),
        (
            strings.settings_next_word,
            "next_word",
            config.typing.next_word,
        ),
        (
            strings.settings_grammar_hints,
            "grammar_hints",
            config.typing.grammar_hints,
        ),
    ] {
        typing.switch(&grid_state, title, key, active);
    }
    typing.section(strings.settings_section_typing);
    for (title, key, active) in [
        (
            strings.settings_double_space,
            "double_space",
            config.typing.double_space_period,
        ),
        (
            strings.settings_punctuation_spacing,
            "punctuation_spacing",
            config.typing.punctuation_spacing,
        ),
        (
            strings.settings_shortcuts,
            "shortcuts",
            config.typing.shortcuts,
        ),
        (
            strings.settings_capitalize,
            "capitalize",
            config.typing.capitalize_sentences,
        ),
    ] {
        typing.switch(&grid_state, title, key, active);
    }

    typing
}

pub(super) fn keyboard_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> PageBuilder {
    let grid_state = Rc::clone(state);
    let mut keyboard = PageBuilder::new(SettingsPage::Keyboard, Rc::clone(&rows));
    keyboard.section(strings.settings_section_layout);
    for (title, key, active) in [
        (
            strings.settings_emoji_button,
            "emoji_button",
            config.keyboard.emoji_button,
        ),
        (
            strings.settings_number_row,
            "number_row",
            config.keyboard.number_row,
        ),
        (
            strings.settings_extra_keys,
            "extra_keys",
            config.keyboard.extra_keys,
        ),
        (
            strings.settings_language_beside_space,
            "language_beside_space",
            config.keyboard.language_beside_space,
        ),
        (
            strings.settings_split_keyboard,
            "split_keyboard",
            config.keyboard.split_keyboard,
        ),
        (
            strings.settings_gestures,
            "gestures",
            config.keyboard.gestures,
        ),
        (
            strings.settings_key_sounds,
            "key_sounds",
            config.keyboard.key_sounds,
        ),
        (
            strings.settings_swipe_typing,
            "swipe_typing",
            config.keyboard.swipe_typing,
        ),
        (strings.settings_haptics, "haptics", config.keyboard.haptics),
        (strings.settings_gamepad, "gamepad", config.keyboard.gamepad),
        (strings.settings_rtl_ui, "rtl_ui", config.keyboard.rtl_ui),
    ] {
        keyboard.switch(&grid_state, title, key, active);
    }
    keyboard.section(strings.settings_section_long_press);
    keyboard.switch(
        &grid_state,
        strings.settings_long_press,
        "long_press",
        config.long_press.enabled,
    );
    keyboard.spin(
        &grid_state,
        strings.settings_long_press_delay,
        "long_press_delay",
        f64::from(LONG_PRESS_DELAY_MIN_MS),
        f64::from(LONG_PRESS_DELAY_MAX_MS),
        f64::from(config.long_press.delay_ms),
    );
    // Long-press alternate editor: key label + space-separated symbols.
    // The title sits above the controls so long translations and placeholder
    // examples never push the settings grid wider than the window.
    let alt_section = GtkBox::new(Orientation::Vertical, 6);
    let alt_title = Label::new(Some(strings.settings_alternates));
    alt_title.set_halign(Align::Start);
    alt_title.set_xalign(0.0);
    alt_title.set_hexpand(true);
    alt_title.set_wrap(true);
    let alt_fields = GtkBox::new(Orientation::Horizontal, 6);
    let alt_actions = GtkBox::new(Orientation::Horizontal, 6);
    let alt_key = Entry::new();
    alt_key.set_placeholder_text(Some(strings.alternates_key));
    alt_key.set_width_chars(3);
    alt_key.set_max_width_chars(4);
    let alt_values = Entry::new();
    alt_values.set_placeholder_text(Some(strings.alternates_values));
    alt_values.set_width_chars(8);
    alt_values.set_max_width_chars(18);
    alt_values.set_hexpand(true);
    let alt_apply = Button::with_label(strings.alternates_apply);
    let alt_reset = Button::with_label(strings.alternates_reset);
    alt_fields.append(&alt_key);
    alt_fields.append(&alt_values);
    alt_actions.append(&alt_apply);
    alt_actions.append(&alt_reset);
    alt_section.append(&alt_title);
    alt_section.append(&alt_fields);
    alt_section.append(&alt_actions);
    {
        let st = Rc::clone(state);
        let key_entry = alt_key.clone();
        let value_entry = alt_values.clone();
        alt_apply.connect_clicked(move |_| {
            let key = key_entry.text().to_string();
            let values = value_entry.text().to_string();
            apply_alternates(&st, &key, Some(&values));
        });
    }
    {
        let st = Rc::clone(state);
        let key_entry = alt_key.clone();
        alt_reset.connect_clicked(move |_| {
            let key = key_entry.text().to_string();
            apply_alternates(&st, &key, None);
        });
    }
    keyboard.widget_row(
        &alt_section,
        &format!("{} alternates", strings.settings_alternates),
        false,
    );

    keyboard
}

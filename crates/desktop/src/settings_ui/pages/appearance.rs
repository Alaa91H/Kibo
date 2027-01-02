//! Appearance settings page.

use super::*;

pub(crate) fn appearance_page(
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
    appearance.switch(
        &grid_state,
        strings.settings_above_taskbar,
        "above_taskbar",
        config.keyboard.above_taskbar,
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
    let hint_color = color_picker(
        state,
        &config.keyboard.hint_color,
        "hint_color",
        SettingsPage::Appearance.name(),
    );
    appearance.add(strings.settings_hint_color, &hint_color, "hint_color");
    // Key letter and digit accent color. With no override the button shows
    // the theme text color; the reset icon on the row clears the override.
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
    let key_color_box = color_picker(
        state,
        initial_key_color,
        "key_text_color",
        SettingsPage::Appearance.name(),
    );
    key_color_box.set_halign(Align::End);
    appearance.add(
        strings.settings_key_text_color,
        &key_color_box,
        "key_text_color",
    );

    appearance
}

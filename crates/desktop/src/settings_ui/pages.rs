use super::*;

/// Message strings shown while one voice model or engine download runs.
struct VoiceDownloadText {
    downloading: &'static str,
    downloaded: &'static str,
    failed: &'static str,
}

/// Run one voice model or engine download on a worker thread, show its
/// progress in the shared status label and log the result. A shared `busy`
/// flag ignores extra clicks while a download runs. On success the installed
/// message stays visible briefly before the page reopens to refresh labels.
fn wire_voice_download<F>(
    state: &Rc<RefCell<KeyboardApp>>,
    status: &Label,
    label: &str,
    log_event: &'static str,
    text: VoiceDownloadText,
    busy: Rc<std::cell::Cell<bool>>,
    task: F,
) where
    F: FnOnce() -> Result<u64, String> + Send + 'static,
{
    if busy.replace(true) {
        return;
    }
    let label = label.to_string();
    status.set_text(&format!("{} ({label})", text.downloading));
    let (tx, rx) = std::sync::mpsc::channel::<Result<u64, String>>();
    let worker_state = Rc::clone(state);
    let done_status = status.clone();
    let done_label = label.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        match rx.try_recv() {
            Ok(result) => {
                let message = match &result {
                    Ok(bytes) => {
                        let st = worker_state.borrow();
                        st.emit(&format!(
                            "VKBD voice {log_event}=true label={done_label} bytes={bytes}"
                        ));
                        text.downloaded.to_string()
                    }
                    Err(err) => {
                        let st = worker_state.borrow();
                        st.emit(&format!(
                            "VKBD voice {log_event}_failed label={done_label} error=\"{}\"",
                            escape(err)
                        ));
                        format!("{}: {err}", text.failed)
                    }
                };
                done_status.set_text(&message);
                if result.is_ok() {
                    let reopen_state = Rc::clone(&worker_state);
                    let reopen_busy = Rc::clone(&busy);
                    glib::timeout_add_local_once(
                        std::time::Duration::from_millis(1200),
                        move || {
                            reopen_busy.set(false);
                            reopen_on_page(&reopen_state, SettingsPage::Keyboard.name());
                        },
                    );
                } else {
                    busy.set(false);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                busy.set(false);
                glib::ControlFlow::Break
            }
        }
    });
    std::thread::spawn(move || {
        let _ = tx.send(task());
    });
}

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
    typing.section(strings.settings_snippets);
    let panel = snippet_panel(state, strings, config);
    let mut haystack = format!(
        "{} snippets snippet text expansion اختصار اختصارات عبارة عبارات نصية {} {} {} {} {} {}",
        strings.settings_snippets,
        strings.settings_snippet_trigger,
        strings.settings_snippet_text,
        strings.settings_snippet_add,
        strings.settings_snippet_remove,
        strings.settings_snippets_empty,
        strings.settings_snippets_hint
    );
    for snippet in &config.typing.snippets {
        haystack.push(' ');
        haystack.push_str(&snippet.trigger);
        haystack.push(' ');
        haystack.push_str(&snippet.text);
    }
    typing.widget_row(&panel, &haystack, false);
    typing.searchable_note(
        strings.settings_snippets_hint,
        "snippets snippet text expansion اختصار اختصارات عبارة عبارات نصية",
    );
    typing.section(strings.settings_section_apps);
    let rules = app_rule_panel(state, strings, config);
    typing.widget_row(&rules, &app_rule_panel_haystack(strings, config), false);
    typing.searchable_note(
        strings.settings_apps_hint,
        &format!(
            "apps app rules per-app application layout suggestions autocorrect learning clipboard تطبيقات تطبيق قواعد {}",
            strings.settings_apps_hint
        ),
    );

    typing
}

pub(super) fn keyboard_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> PageBuilder {
    let grid_state = Rc::clone(state);
    let direction = {
        let st = state.borrow();
        crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui)
    };
    let mut keyboard = PageBuilder::new(SettingsPage::Keyboard, Rc::clone(&rows));
    keyboard.section(strings.settings_section_layout);
    // Letter layout: well-known regional key orders for Latin and Arabic.
    let layout_labels = [
        strings.settings_letter_layout_auto,
        strings.settings_letter_layout_qwerty,
        strings.settings_letter_layout_qwertz,
        strings.settings_letter_layout_azerty,
        strings.settings_letter_layout_dvorak,
        strings.settings_letter_layout_colemak,
        strings.settings_letter_layout_arabic,
        strings.settings_letter_layout_arabic_alpha,
    ];
    let layout_values = domain::config::LETTER_LAYOUTS;
    let layout_box = DropDown::from_strings(&layout_labels);
    layout_box.set_halign(Align::End);
    layout_box.set_selected(
        layout_values
            .iter()
            .position(|value| *value == config.keyboard.letter_layout)
            .unwrap_or(0) as u32,
    );
    {
        let st = Rc::clone(state);
        layout_box.connect_selected_notify(move |combo| {
            let value = layout_values
                .get(combo.selected() as usize)
                .copied()
                .unwrap_or(domain::config::LETTER_LAYOUT_AUTO);
            let _ = apply_setting(&st, "letter_layout", value);
        });
    }
    keyboard.add(strings.settings_letter_layout, &layout_box, "letter_layout");
    // When the keyboard opens automatically: always, on a text-field click,
    // or on touch screens.
    let show_labels = [
        strings.settings_show_on_input_always,
        strings.settings_show_on_input_text,
        strings.settings_show_on_input_touch,
    ];
    let show_values = domain::config::SHOW_ON_INPUT_MODES;
    let show_box = DropDown::from_strings(&show_labels);
    show_box.set_halign(Align::End);
    show_box.set_selected(
        show_values
            .iter()
            .position(|value| *value == config.keyboard.show_on_input)
            .unwrap_or(0) as u32,
    );
    {
        let st = Rc::clone(state);
        show_box.connect_selected_notify(move |combo| {
            let value = show_values
                .get(combo.selected() as usize)
                .copied()
                .unwrap_or(domain::config::SHOW_ON_INPUT_ALWAYS);
            let _ = apply_setting(&st, "show_on_input", value);
        });
    }
    let show_hint = strings.settings_show_on_input_hint;
    keyboard.add_with_search(
        strings.settings_show_on_input,
        &show_box,
        "show_on_input",
        &format!(
            "{} {} {} {show_hint}",
            show_labels[0], show_labels[1], show_labels[2]
        ),
    );
    keyboard.note(show_hint);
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
            strings.settings_space_swipe_language,
            "space_swipe_language",
            config.keyboard.space_swipe_language,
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
    // Writing style and physical-keyboard options. Every label comes from the
    // interface catalog, so it follows the selected interface language.
    let style_title = strings.arabic_style_tooltip;
    let style_labels: Vec<&'static str> = domain::arabic_styles::STYLES
        .iter()
        .map(|style| crate::i18n::style_name(strings, style))
        .collect();
    let style_box = DropDown::from_strings(&style_labels);
    style_box.set_halign(Align::End);
    style_box.set_selected(
        domain::arabic_styles::STYLES
            .iter()
            .position(|style| *style == config.keyboard.arabic_style)
            .unwrap_or(0) as u32,
    );
    {
        let st = Rc::clone(state);
        style_box.connect_selected_notify(move |combo| {
            let value = domain::arabic_styles::STYLES
                .get(combo.selected() as usize)
                .copied()
                .unwrap_or(domain::arabic_styles::STYLE_OFF);
            let _ = apply_setting(&st, "arabic_style", value);
        });
    }
    let style_search = format!(
        "{} arabic style writing tashkeel arabizi ornate dialect arabized english",
        style_labels.join(" ")
    );
    keyboard.add_with_search(style_title, &style_box, "arabic_style", &style_search);
    keyboard.switch(
        &grid_state,
        strings.settings_arabic_style_button,
        "arabic_style_button",
        config.keyboard.arabic_style_button,
    );
    keyboard.switch(
        &grid_state,
        strings.settings_long_press_symbols,
        "long_press_symbols",
        config.long_press.symbols,
    );
    keyboard.switch(
        &grid_state,
        strings.settings_hide_on_physical_key,
        "hide_on_physical_key",
        config.keyboard.hide_on_physical_key,
    );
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
    keyboard.section(strings.settings_section_gifs);
    keyboard.switch(
        &grid_state,
        strings.settings_gif_enabled,
        "gif_enabled",
        config.gifs.enabled,
    );
    let provider_values = domain::gif::GIF_PROVIDERS;
    let provider_labels: Vec<&str> = provider_values
        .iter()
        .map(|provider| domain::gif::provider_label(provider))
        .collect();
    let provider_box = DropDown::from_strings(&provider_labels);
    provider_box.set_halign(Align::End);
    provider_box.set_selected(
        provider_values
            .iter()
            .position(|value| *value == config.gifs.provider)
            .unwrap_or(0) as u32,
    );
    {
        let st = Rc::clone(state);
        provider_box.connect_selected_notify(move |combo| {
            let value = provider_values
                .get(combo.selected() as usize)
                .copied()
                .unwrap_or(domain::gif::GIFSSO_PROVIDER);
            if apply_setting(&st, "gif_provider", value).is_ok() {
                reopen_on_page(&st, SettingsPage::Keyboard.name());
            }
        });
    }
    keyboard.add(strings.settings_gif_provider, &provider_box, "gif_provider");
    let gif_endpoint = Entry::new();
    gif_endpoint.set_placeholder_text(Some("https://example.com"));
    gif_endpoint.set_text(config.gifs.endpoint.as_deref().unwrap_or(""));
    gif_endpoint.set_width_chars(18);
    gif_endpoint.set_max_width_chars(32);
    gif_endpoint.set_halign(Align::End);
    crate::text_dir::force_ltr(&gif_endpoint);
    {
        let st = Rc::clone(state);
        let entry = gif_endpoint.clone();
        gif_endpoint.connect_activate(move |_| {
            let _ = apply_setting(&st, "gif_endpoint", entry.text().trim());
        });
    }
    keyboard.add(strings.settings_gif_endpoint, &gif_endpoint, "gif_endpoint");
    let gif_key = Entry::new();
    gif_key.set_placeholder_text(Some(strings.settings_gif_hint));
    gif_key.set_text(config.gifs.api_key.as_deref().unwrap_or(""));
    gif_key.set_width_chars(18);
    gif_key.set_max_width_chars(32);
    gif_key.set_halign(Align::End);
    crate::text_dir::force_ltr(&gif_key);
    {
        let st = Rc::clone(state);
        let entry = gif_key.clone();
        gif_key.connect_activate(move |_| {
            let _ = apply_setting(&st, "gif_key", entry.text().trim());
        });
    }
    keyboard.add(strings.settings_gif_key, &gif_key, "gif_key");
    keyboard.searchable_note(
        strings.settings_gif_free_hint,
        "gif gifs.so gifsnap klipy giphy api key مجاني مجانية مفتاح مزود ستيكر ستيكرات",
    );

    // Voice input: pick the primary offline provider model and download any
    // of the offered models (tiny, base, small) with one click.
    keyboard.section(strings.settings_section_voice);
    let voice_models = domain::voice::MODELS;
    let voice_box = DropDown::from_strings(&["tiny", "base", "small"]);
    voice_box.set_halign(Align::End);
    voice_box.set_selected(
        voice_models
            .iter()
            .position(|entry| entry.id == config.voice.model)
            .unwrap_or(1) as u32,
    );
    {
        let st = Rc::clone(state);
        voice_box.connect_selected_notify(move |combo| {
            let id = voice_models
                .get(combo.selected() as usize)
                .map(|entry| entry.id)
                .unwrap_or(domain::voice::DEFAULT_MODEL);
            let _ = apply_setting(&st, "voice_model", id);
        });
    }
    keyboard.add(strings.settings_voice_model, &voice_box, "voice_model");
    let voice_panel = GtkBox::new(Orientation::Vertical, 6);
    let voice_status = Label::new(Some(""));
    voice_status.add_css_class("vk-settings-note");
    voice_status.set_halign(Align::Start);
    voice_status.set_xalign(0.0);
    voice_status.set_wrap(true);
    let voice_busy = Rc::new(std::cell::Cell::new(false));
    for entry in voice_models {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let installed = domain::voice::is_model_installed(entry);
        let state_text = if installed {
            strings.settings_voice_installed
        } else {
            strings.settings_voice_missing
        };
        let name = Label::new(Some(&format!(
            "{} ({}) · {} — {state_text}",
            entry.id,
            entry.file,
            format_bytes(entry.approx_bytes)
        )));
        name.set_halign(Align::Start);
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let button =
            Button::with_label(&format!("{} {}", strings.settings_voice_download, entry.id));
        button.set_focus_on_click(false);
        button.set_visible(!installed);
        {
            let st = Rc::clone(state);
            let status = voice_status.clone();
            let busy = Rc::clone(&voice_busy);
            let text = VoiceDownloadText {
                downloading: strings.voice_downloading,
                downloaded: strings.voice_downloaded,
                failed: strings.voice_download_failed,
            };
            button.connect_clicked(move |_| {
                wire_voice_download(
                    &st,
                    &status,
                    entry.id,
                    "model_downloaded",
                    VoiceDownloadText {
                        downloading: text.downloading,
                        downloaded: text.downloaded,
                        failed: text.failed,
                    },
                    Rc::clone(&busy),
                    move || crate::voice_ui::download_voice_model(entry),
                );
            });
        }
        row.append(&name);
        row.append(&button);
        voice_panel.append(&row);
    }
    // whisper.cpp engine: one click downloads the official Windows build,
    // verifies its checksum and installs whisper-cli.exe with its DLLs next
    // to the models. Other systems install whisper-cli with their package
    // manager, so the row is Windows-only.
    #[cfg(target_os = "windows")]
    {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let installed = platform::voice::whisper_cli_path().is_some();
        let state_text = if installed {
            strings.settings_voice_installed
        } else {
            strings.settings_voice_missing
        };
        let name = Label::new(Some(&format!(
            "whisper-cli (whisper.cpp {}) · {} — {state_text}",
            platform::voice::ENGINE_VERSION,
            format_bytes(platform::voice::ENGINE_APPROX_BYTES)
        )));
        name.set_halign(Align::Start);
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let button =
            Button::with_label(&format!("{} whisper-cli", strings.settings_voice_download));
        button.set_focus_on_click(false);
        button.set_visible(!installed);
        {
            let st = Rc::clone(state);
            let status = voice_status.clone();
            let busy = Rc::clone(&voice_busy);
            let text = VoiceDownloadText {
                downloading: strings.voice_engine_downloading,
                downloaded: strings.voice_engine_downloaded,
                failed: strings.voice_engine_download_failed,
            };
            button.connect_clicked(move |_| {
                wire_voice_download(
                    &st,
                    &status,
                    "whisper-cli",
                    "engine_downloaded",
                    VoiceDownloadText {
                        downloading: text.downloading,
                        downloaded: text.downloaded,
                        failed: text.failed,
                    },
                    Rc::clone(&busy),
                    crate::voice_ui::download_voice_engine,
                );
            });
        }
        row.append(&name);
        row.append(&button);
        voice_panel.append(&row);
    }
    voice_panel.append(&voice_status);
    keyboard.widget_row(
        &voice_panel,
        &format!(
            "{} voice model tiny base small {}",
            strings.settings_section_voice, strings.settings_voice_download
        ),
        false,
    );
    keyboard.note(strings.voice_unavailable);

    // Toolbar editor: visibility checkbox and up/down order buttons for every
    // toolbar button. Changes save through `toolbar_items` and refresh the
    // live toolbar at once.
    keyboard.section(strings.settings_section_toolbar);
    let toolbar_panel = GtkBox::new(Orientation::Vertical, 4);
    let mut order: Vec<&'static str> = config
        .keyboard
        .toolbar_items
        .split(',')
        .filter_map(|id| {
            domain::config::TOOLBAR_IDS
                .iter()
                .copied()
                .find(|known| *known == id.trim())
        })
        .collect();
    if order.is_empty() {
        order.extend(domain::config::DEFAULT_TOOLBAR_ITEMS.split(','));
    }
    let label_for = |id: &str| -> String {
        let label = toolbar_label(strings, id);
        if label.is_empty() {
            id.to_string()
        } else {
            label.to_string()
        }
    };
    let mut all_order = order.clone();
    for id in domain::config::TOOLBAR_IDS {
        if !all_order.contains(&id) {
            all_order.push(id);
        }
    }
    for id in all_order {
        let row = GtkBox::new(Orientation::Horizontal, 6);
        let check = gtk::CheckButton::new();
        check.set_active(order.contains(&id));
        {
            let st = Rc::clone(state);
            let id = id.to_string();
            let current_order = order.clone();
            check.connect_toggled(move |button| {
                let mut next = current_order.clone();
                if button.is_active() {
                    if !next.contains(&id.as_str()) {
                        next.push(&id);
                    }
                } else {
                    next.retain(|entry| *entry != id);
                }
                if next.is_empty() {
                    button.set_active(true);
                    return;
                }
                let value = next.join(",");
                if apply_setting(&st, "toolbar_items", &value).is_ok() {
                    reopen_on_page(&st, SettingsPage::Keyboard.name());
                }
            });
        }
        row.append(&check);
        let name = Label::new(Some(&label_for(id)));
        name.set_halign(Align::Start);
        name.set_xalign(0.0);
        name.set_hexpand(true);
        row.append(&name);
        let position = order.iter().position(|entry| *entry == id);
        let up = Button::with_label("↑");
        let down = Button::with_label("↓");
        up.set_sensitive(position.is_some_and(|index| index > 0));
        down.set_sensitive(position.is_some_and(|index| index + 1 < order.len()));
        {
            let st = Rc::clone(state);
            let current = order.clone();
            let id = id.to_string();
            up.connect_clicked(move |_| {
                let mut next = current.clone();
                if let Some(index) = next.iter().position(|entry| *entry == id)
                    && index > 0
                {
                    next.swap(index - 1, index);
                    let value = next.join(",");
                    if apply_setting(&st, "toolbar_items", &value).is_ok() {
                        reopen_on_page(&st, SettingsPage::Keyboard.name());
                    }
                }
            });
        }
        {
            let st = Rc::clone(state);
            let current = order.clone();
            let id = id.to_string();
            down.connect_clicked(move |_| {
                let mut next = current.clone();
                if let Some(index) = next.iter().position(|entry| *entry == id)
                    && index + 1 < next.len()
                {
                    next.swap(index, index + 1);
                    let value = next.join(",");
                    if apply_setting(&st, "toolbar_items", &value).is_ok() {
                        reopen_on_page(&st, SettingsPage::Keyboard.name());
                    }
                }
            });
        }
        row.append(&up);
        row.append(&down);
        toolbar_panel.append(&row);
    }
    let mut toolbar_haystack = format!(
        "toolbar buttons order visibility ترتيب إظهار أزرار الشريط العلوي {}",
        strings.settings_section_toolbar
    );
    for id in domain::config::TOOLBAR_IDS {
        toolbar_haystack.push(' ');
        toolbar_haystack.push_str(toolbar_label(strings, id));
    }
    keyboard.widget_row(&toolbar_panel, &toolbar_haystack, false);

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
    crate::text_dir::follow_direction(&alt_key, direction);
    let alt_values = Entry::new();
    alt_values.set_placeholder_text(Some(strings.alternates_values));
    alt_values.set_width_chars(8);
    alt_values.set_max_width_chars(18);
    alt_values.set_hexpand(true);
    crate::text_dir::follow_direction(&alt_values, direction);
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

/// Localized label of a configurable toolbar button (`keyboard.toolbar_items`).
fn toolbar_label(strings: &Strings, id: &str) -> &'static str {
    match id {
        "keypad" => strings.toolbar_item_keypad,
        "expand" => strings.toolbar_item_expand,
        "clip" => strings.toolbar_item_clip,
        "edit" => strings.toolbar_item_edit,
        "translate" => strings.toolbar_item_translate,
        "voice" => strings.toolbar_item_voice,
        "emoji" => strings.toolbar_item_emoji,
        "private" => strings.private_mode,
        "fn" => strings.toolbar_item_fn,
        "phone" => strings.toolbar_item_phone,
        "settings" => strings.toolbar_item_settings,
        _ => "",
    }
}

/// Human-readable byte size for model and engine rows (for example `148 MB`).
fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

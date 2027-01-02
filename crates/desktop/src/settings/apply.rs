use super::*;

/// Apply one setting by name and value, save it and update the live window.
///
/// This is the single path used by the settings window controls and by the
/// `--test-io` `set <key> <value>` command.
pub(crate) fn apply_setting(
    state: &Rc<RefCell<KeyboardApp>>,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let parsed = match parse_setting(key, value) {
        Ok(value) => value,
        Err(message) => {
            fail(state, key, message);
            return Err(message.to_string());
        }
    };
    let public = parsed.log_is_public();
    let affects_position = parsed.affects_position();
    let always_on_top = parsed.is_always_on_top();
    // KBoard port Phase K0: re-read config.json before saving so manual edits
    // made while Kibo runs are merged instead of overwritten by stale state.
    let config_path = domain::config::config_path();
    let fresh = match config_path.as_deref() {
        Some(path) => (|| -> Result<(domain::config::Config, domain::config::Config), String> {
            let before =
                domain::config::Config::read_from(path).map_err(|err| format!("{err:#}"))?;
            let mut after = before.clone();
            apply_to_config(&mut after, parsed);
            after.save_to(path).map_err(|err| format!("{err:#}"))?;
            Ok((before, after))
        })(),
        None => Err("no config directory (HOME is not set)".to_string()),
    };
    let (before, fresh) = match fresh {
        Ok(pair) => pair,
        Err(err) => {
            let err = match config_path.as_deref() {
                Some(path) => redact_config_error(&err, path),
                None => err,
            };
            eprintln!("vkbd: cannot save settings: {err}");
            let mut st = state.borrow_mut();
            let message = format!("{}: {err}", st.strings.settings_save_failed);
            st.set_status(&message);
            st.emit(&format!(
                "VKBD settings save_failed error=\"{}\"",
                escape(&err)
            ));
            return Err(err);
        }
    };
    let (relayout, learning_changed, gamepad_enabled, language_changed) = {
        let mut st = state.borrow_mut();
        st.engine.clear_undo();
        let old = st.config.clone();
        let language_changed = old.keyboard.language != fresh.keyboard.language;
        let relayout = old.keyboard.number_row != fresh.keyboard.number_row
            || language_changed
            || old.keyboard.window_width != fresh.keyboard.window_width
            || old.keyboard.window_height != fresh.keyboard.window_height
            || old.keyboard.key_width != fresh.keyboard.key_width
            || old.keyboard.key_height != fresh.keyboard.key_height
            || old.keyboard.key_spacing != fresh.keyboard.key_spacing
            || old.keyboard.alternates != fresh.keyboard.alternates
            || old.keyboard.suggestions != fresh.keyboard.suggestions
            || old.keyboard.split_keyboard != fresh.keyboard.split_keyboard
            || old.keyboard.layout_file != fresh.keyboard.layout_file
            || old.keyboard.rtl_ui != fresh.keyboard.rtl_ui
            || old.keyboard.extra_keys != fresh.keyboard.extra_keys
            || old.keyboard.gestures != fresh.keyboard.gestures
            || old.keyboard.key_sounds != fresh.keyboard.key_sounds
            || old.keyboard.swipe_typing != fresh.keyboard.swipe_typing
            || old.keyboard.digit_style != fresh.keyboard.digit_style
            || old.keyboard.newline_key != fresh.keyboard.newline_key
            || old.keyboard.emoji_button != fresh.keyboard.emoji_button
            || old.keyboard.language_beside_space != fresh.keyboard.language_beside_space
            || old.keyboard.input_languages != fresh.keyboard.input_languages
            || old.keyboard.letter_layout != fresh.keyboard.letter_layout
            || old.keyboard.hint_color != fresh.keyboard.hint_color
            || old.keyboard.key_text_color != fresh.keyboard.key_text_color
            || old.keyboard.arabic_style != fresh.keyboard.arabic_style
            || old.keyboard.arabic_style_button != fresh.keyboard.arabic_style_button
            || old.keyboard.toolbar_items != fresh.keyboard.toolbar_items
            || old.keyboard.hide_on_physical_key != fresh.keyboard.hide_on_physical_key
            || old.keyboard.space_swipe_language != fresh.keyboard.space_swipe_language
            || old.long_press != fresh.long_press;
        let gif_changed = old.gifs.provider != fresh.gifs.provider
            || old.gifs.api_key != fresh.gifs.api_key
            || old.gifs.endpoint != fresh.gifs.endpoint
            || old.gifs.enabled != fresh.gifs.enabled;
        let learning_changed = old.keyboard.learning != fresh.keyboard.learning;
        let gamepad_enabled = !old.keyboard.gamepad && fresh.keyboard.gamepad;
        // Record the merged pre-write config so Undo keeps manual file edits
        // and a no-op change adds no dead undo step.
        if before != fresh {
            st.settings_undo.push(before);
        }
        let translation_urls_changed = old.translation.mozhi_url != st.config.translation.mozhi_url
            || old.translation.lingva_url != st.config.translation.lingva_url
            || old.translation.libretranslate_url != st.config.translation.libretranslate_url;
        let translation_source_changed =
            old.translation.provider != st.config.translation.provider || translation_urls_changed;
        st.config = fresh;
        if gif_changed {
            st.cancel_gif_previews();
            st.cancel_sticker_previews();
            st.gif_results.clear();
            st.gif_previews.clear();
            st.gif_status = None;
            st.gif_pending = false;
            st.gif_seq += 1;
            st.sticker_results.clear();
            st.sticker_previews.clear();
            st.sticker_status = None;
            st.sticker_pending = false;
            st.sticker_loaded = false;
            st.sticker_pick_pending = false;
            st.sticker_seq += 1;
        }
        if translation_urls_changed {
            // Server URL changes invalidate all cached checks and any probe in
            // flight; selecting another provider keeps each provider's ✓/✕.
            crate::translator::reset_provider_checks(&mut st);
        }
        if translation_source_changed {
            crate::translator::refresh_provider_ui(&mut st);
        }
        if language_changed {
            apply_language(&mut st);
        }
        crate::app::refresh_runtime(&mut st);
        (
            relayout,
            learning_changed,
            gamepad_enabled,
            language_changed,
        )
    };
    let wayland_free = {
        let mut st = state.borrow_mut();
        apply_visual(&st);
        #[cfg(target_os = "linux")]
        let free = {
            let backend = st.backend;
            let margins = (
                st.config.keyboard.side_margin,
                st.config.keyboard.bottom_margin,
            );
            let free = st.config.keyboard.position_mode == POSITION_FREE;
            if backend == BackendKind::WaylandVkbd && free {
                st.window
                    .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
                st.window
                    .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
                st.wayland_side = margins.0;
                st.wayland_bottom = margins.1;
            }
            if backend == BackendKind::X11Xtest
                && let Some(xid) = st.xid
                && always_on_top
            {
                let after = st.config.keyboard.always_on_top;
                if let Err(err) = x11::apply_x11_hints(xid, after, false) {
                    eprintln!("vkbd: X11 hints update failed: {err:#}");
                }
            }
            free
        };
        #[cfg(not(target_os = "linux"))]
        let free = {
            let _ = &st.backend;
            if always_on_top {
                crate::desktop::set_always_on_top(&st.window, st.config.keyboard.always_on_top);
            }
            true
        };
        crate::translator::sync_bar(&mut st);
        st.emit(&settings_changed_log(key, value, public));
        free
    };
    #[cfg(target_os = "linux")]
    let reposition = affects_position || !wayland_free;
    #[cfg(not(target_os = "linux"))]
    let reposition = affects_position || !wayland_free || always_on_top;
    let resizes_window = matches!(
        key,
        "window_width"
            | "window_height"
            | "font_size"
            | "hint_size"
            | "key_width"
            | "key_height"
            | "key_spacing"
    );
    if reposition && !resizes_window {
        crate::window::apply_position(state, affects_position);
    }
    if relayout {
        rows::rebuild_rows(state);
    }
    if relayout || resizes_window {
        // Re-apply the exact target size and placement after layout: rows are
        // clipped inside the frame, but Windows/GTK can still keep a stale
        // larger frame after shrinking until it is placed and verified again.
        crate::window::schedule_fit_to_target(state);
    }
    if gamepad_enabled {
        crate::gamepad_ui::start(state);
    }
    if learning_changed {
        assist::refresh(&mut state.borrow_mut());
    }
    if language_changed {
        // The settings and clipboard windows build their labels once, so
        // rebuild whichever ones are open in the new language (never open a
        // window from a background setting).
        let (reopen_settings, reopen_clipboard) = {
            let st = state.borrow();
            (
                st.settings_window
                    .as_ref()
                    .is_some_and(|window| window.is_visible()),
                st.clipboard_window
                    .as_ref()
                    .is_some_and(|window| window.is_visible()),
            )
        };
        if reopen_settings {
            let st = Rc::clone(state);
            gtk4::glib::idle_add_local_once(move || crate::settings_ui::open(&st));
        }
        if reopen_clipboard {
            let st = Rc::clone(state);
            gtk4::glib::idle_add_local_once(move || crate::clipboard_window::open(&st));
        }
    }
    crate::settings_ui::refresh_status(state);
    Ok(())
}

/// Text form of the default value for one setting key, or `None` when the key
/// has no single-value reset (for example the alternates editor).
pub(crate) fn default_value(key: &str) -> Option<String> {
    let d = domain::config::Config::default();
    let k = &d.keyboard;
    let b = |v: bool| {
        if v {
            "on".to_string()
        } else {
            "off".to_string()
        }
    };
    Some(match key {
        "side_margin" => k.side_margin.to_string(),
        "bottom_margin" => k.bottom_margin.to_string(),
        "always_on_top" => b(k.always_on_top),
        "above_taskbar" => b(k.above_taskbar),
        "number_row" => b(k.number_row),
        "suggestions" => b(k.suggestions),
        "learning" => b(k.learning),
        "autocorrect" => b(k.autocorrect),
        "double_space" => b(d.typing.double_space_period),
        "punctuation_spacing" => b(d.typing.punctuation_spacing),
        "shortcuts" => b(d.typing.shortcuts),
        "next_word" => b(d.typing.next_word),
        "capitalize" => b(d.typing.capitalize_sentences),
        "middle_correction" => b(d.typing.middle_correction),
        "nearby_correction" => b(d.typing.nearby_correction),
        "grammar_hints" => b(d.typing.grammar_hints),
        "key_sounds" => b(k.key_sounds),
        "split_keyboard" => b(k.split_keyboard),
        "rtl_ui" => b(k.rtl_ui),
        "gestures" => b(k.gestures),
        "swipe_typing" => b(k.swipe_typing),
        "haptics" => b(k.haptics),
        "gamepad" => b(k.gamepad),
        "extra_keys" => b(k.extra_keys),
        "hint_size" => k.hint_size.to_string(),
        "hint_color" => k.hint_color.clone(),
        "key_text_color" => "default".to_string(),
        "key_spacing" => k.key_spacing.to_string(),
        "corner_radius" => k.corner_radius.to_string(),
        "theme" => k.theme.clone(),
        "language" => k.language.clone(),
        "font_size" => k.font_size.to_string(),
        "window_width" => k.window_width.to_string(),
        "window_height" => k.window_height.to_string(),
        "key_width" => k.key_width.to_string(),
        "key_height" => k.key_height.to_string(),
        "opacity" => k.opacity.to_string(),
        "long_press" => b(d.long_press.enabled),
        "long_press_delay" => d.long_press.delay_ms.to_string(),
        "digit_style" => k.digit_style.clone(),
        "newline_key" => b(k.newline_key),
        "emoji_button" => b(k.emoji_button),
        "language_beside_space" => b(k.language_beside_space),
        "arabic_style" => k.arabic_style.clone(),
        "arabic_style_button" => b(k.arabic_style_button),
        "toolbar_items" => k.toolbar_items.clone(),
        "hide_on_physical_key" => b(k.hide_on_physical_key),
        "space_swipe_language" => b(k.space_swipe_language),
        "long_press_symbols" => b(d.long_press.symbols),
        "input_languages" => k.input_languages.join(","),
        "position_mode" => k.position_mode.clone(),
        "position_x" => k.position_x.to_string(),
        "position_y" => k.position_y.to_string(),
        "letter_layout" => k.letter_layout.clone(),
        "show_on_input" => k.show_on_input.clone(),
        "gif_enabled" => b(d.gifs.enabled),
        "voice_model" => d.voice.model.clone(),
        "gif_provider" => d.gifs.provider.clone(),
        "gif_key" => d.gifs.api_key.clone().unwrap_or_default(),
        "gif_endpoint" => d.gifs.endpoint.clone().unwrap_or_default(),
        "provider" => d.translation.provider.clone().unwrap_or_default(),
        _ => return None,
    })
}

/// Reset one setting to its default value, save it and rebuild the live UI.
pub(crate) fn reset_key(state: &Rc<RefCell<KeyboardApp>>, key: &str) -> bool {
    let Some(value) = default_value(key) else {
        return false;
    };
    apply_setting(state, key, &value).is_ok()
}

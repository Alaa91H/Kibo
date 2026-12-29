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
            || old.long_press != fresh.long_press;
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
    if reposition {
        crate::window::apply_position(state, affects_position);
    }
    if relayout {
        rows::rebuild_rows(state);
        if matches!(
            key,
            "window_width" | "window_height" | "key_width" | "key_height"
        ) {
            let delayed = Rc::clone(state);
            gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
                crate::window::apply_position(&delayed, false);
            });
        }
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

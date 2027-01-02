use super::*;

/// Apply the visual part of the keyboard config (theme, font size, opacity).
/// The theme applies to the keyboard and to every app window: secondary
/// windows (settings, clipboard manager, translation bar) use the system GTK
/// theme with the matching dark/light preference set here.
pub(crate) fn apply_visual(st: &KeyboardApp) {
    let light = ui::theme_is_light(&st.config.keyboard);
    st.style_provider
        .load_from_string(&ui::dynamic_css(&st.config.keyboard));
    // Use the current expanded or compact target size: a theme or font
    // refresh in expanded mode must not reset the root to compact width.
    // The rows scroll area clips oversized labels inside this fixed frame.
    let (width, height) = crate::window::target_content_size(st);
    crate::window_metrics::apply_keyboard_size(
        &st.window,
        &st.root,
        &st.translate_root,
        width,
        height,
    );
    st.window
        .set_opacity(f64::from(st.config.keyboard.opacity) / 100.0);
    if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(!light);
    }
}

/// Rebuild the interface strings for `keyboard.language` and refresh the texts
/// of widgets that live outside the rebuilt key rows. Callers that show the
/// settings window reopen it so every label uses the new language.
pub(crate) fn apply_language(st: &mut KeyboardApp) {
    let lang = Lang::resolve(&st.config.keyboard.language);
    st.lang = lang;
    st.strings = strings(lang);
    let s = st.strings;
    st.window.set_title(Some(s.app_title));
    st.hide_button.set_tooltip_text(Some(s.hide_tooltip));
    st.hide_button
        .update_property(&[gtk4::accessible::Property::Label(s.hide_tooltip)]);
    st.private_button
        .update_property(&[gtk4::accessible::Property::Label(s.private_mode)]);
    st.mode_button.set_tooltip_text(Some(s.symbols_tooltip));
    st.emoji_button.set_tooltip_text(Some(s.emoji_tooltip));
    st.clip_button.set_tooltip_text(Some(s.clipboard_tooltip));
    st.fn_button.set_tooltip_text(Some(s.fn_tooltip));
    st.edit_button.set_tooltip_text(Some(s.edit_tooltip));
    st.phone_button.set_tooltip_text(Some(s.phone_tooltip));
    st.translate_button
        .set_tooltip_text(Some(s.translate_tooltip));
    st.settings_button
        .set_tooltip_text(Some(s.settings_tooltip));
    st.quick_button
        .set_tooltip_text(Some(s.quick_paste_tooltip));
    st.private_button
        .set_tooltip_text(Some(s.private_mode_tooltip));
    st.quick_clear_button
        .set_tooltip_text(Some(s.quick_dismiss_tooltip));
    st.toolbar.set_tooltip_text(Some(s.drag_tooltip));
    crate::translator::refresh_strings(st);
    let tray = crate::i18n::strings(lang);
    platform::tray::set_labels(platform::tray::TrayLabels {
        description: tray.tray_description,
        toggle: tray.tray_toggle,
        quit: tray.tray_quit,
    });
    st.set_status("");
}

/// Apply window-level config changes (visual CSS/opacity, margins, X11 hints
/// and position) for reset and undo.
pub(crate) fn apply_live_window(st: &mut KeyboardApp) {
    apply_visual(st);
    let margins = (
        st.config.keyboard.side_margin,
        st.config.keyboard.bottom_margin,
    );
    #[cfg(target_os = "linux")]
    {
        if st.backend == BackendKind::WaylandVkbd
            && st.config.keyboard.position_mode == POSITION_FREE
        {
            st.window
                .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
            st.window
                .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
            st.wayland_side = margins.0;
            st.wayland_bottom = margins.1;
        }
        if st.backend == BackendKind::X11Xtest
            && let Some(xid) = st.xid
            && let Err(err) = x11::apply_x11_hints(xid, st.config.keyboard.always_on_top, false)
        {
            eprintln!("vkbd: X11 hints update failed: {err:#}");
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = margins;
        crate::desktop::set_always_on_top(&st.window, st.config.keyboard.always_on_top);
    }
    crate::window::apply_position_live(st, true);
    crate::translator::sync_bar(st);
}

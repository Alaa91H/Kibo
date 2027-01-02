//! Toolbar button state refresh helpers.

use super::*;

/// Store the new key widgets and refresh toolbar visibility and active chips.
pub(crate) fn sync_toolbar_state(
    state: &Rc<RefCell<KeyboardApp>>,
    widgets: Vec<KeyWidget>,
    lang_label: &str,
    lang_tooltip: &str,
    show_toolbar_lang: bool,
) {
    let mut st = state.borrow_mut();
    st.key_widgets = widgets;
    let lang_tip = if lang_label.trim().is_empty() {
        lang_tooltip.to_string()
    } else {
        format!("{lang_tooltip} ({lang_label})")
    };
    st.lang_button.set_tooltip_text(Some(&lang_tip));
    st.lang_button.set_visible(show_toolbar_lang);
    // The first toolbar slot is the grid on the letter keys and become a close
    // (X) button on every other page, matching the Gboard menu pages.
    let close_page = st.page() != Page::Letters;
    let mode_icon = crate::toolbar_icons::icon(if close_page {
        crate::toolbar_icons::ToolbarIcon::Close
    } else {
        crate::toolbar_icons::ToolbarIcon::Keypad
    });
    mode_icon.set_size_request(22, 22);
    st.mode_button.set_child(Some(&mode_icon));
    let mode_tooltip = if close_page {
        st.strings.settings_close
    } else {
        st.strings.symbols_tooltip
    };
    st.mode_button.set_tooltip_text(Some(mode_tooltip));
    // Toolbar direction follows the interface language (RTL for Arabic,
    // Hebrew, Persian, Urdu and other RTL locales), not the keyboard script,
    // so every page and every window keeps one consistent direction.
    if let Some(toolbar) = st.mode_button.parent() {
        let direction = crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui);
        toolbar.set_direction(direction);
    }
    // Apply the configured toolbar order and visibility. Buttons not listed
    // in `keyboard.toolbar_items` are hidden; listed buttons are reordered in
    // one pass. The emoji button additionally obeys `keyboard.emoji_button`.
    let order: Vec<String> = st
        .config
        .keyboard
        .toolbar_items
        .split(',')
        .map(|part| part.trim().to_ascii_lowercase())
        .filter(|part| !part.is_empty())
        .collect();
    let entries: [(&str, Button); 11] = [
        ("keypad", st.mode_button.clone()),
        ("expand", st.expand_button.clone()),
        ("clip", st.clip_button.clone()),
        ("edit", st.edit_button.clone()),
        ("translate", st.translate_button.clone()),
        ("voice", st.voice_button.clone()),
        ("emoji", st.emoji_button.clone()),
        ("private", st.private_button.clone()),
        ("fn", st.fn_button.clone()),
        ("phone", st.phone_button.clone()),
        ("settings", st.settings_button.clone()),
    ];
    if let Some(toolbar) = st
        .mode_button
        .parent()
        .and_then(|parent| parent.downcast::<gtk::Box>().ok())
    {
        let mut last: Option<gtk::Widget> = None;
        for id in &order {
            let Some((_, button)) = entries.iter().find(|(name, _)| name == id) else {
                continue;
            };
            let visible = *id != "emoji" || st.config.keyboard.emoji_button;
            button.set_visible(visible);
            if visible {
                toolbar.reorder_child_after(button, last.as_ref());
                last = Some(button.clone().upcast());
            }
        }
        for (id, button) in &entries {
            if !order.iter().any(|listed| listed == id) {
                button.set_visible(false);
            }
        }
        // The writing-style button sits after the configured buttons, before
        // close (X). It stays available on Latin layouts too so the Arabized
        // English style can be picked while typing English words.
        let style_visible = st.config.keyboard.arabic_style_button;
        st.style_button.set_visible(style_visible);
        if style_visible {
            toolbar.reorder_child_after(&st.style_button, last.as_ref());
            last = Some(st.style_button.clone().upcast());
        }
        // The close (X) button always stays at the end of the toolbar so the
        // keyboard can be hidden even when toolbar buttons are reconfigured.
        st.hide_button.set_visible(true);
        toolbar.reorder_child_after(&st.hide_button, last.as_ref());
    }
    let style_name = crate::i18n::style_name(&st.strings, &st.config.keyboard.arabic_style);
    let style_tooltip = format!("{}: {style_name}", st.strings.arabic_style_tooltip);
    st.style_button.set_tooltip_text(Some(&style_tooltip));
    st.emoji_button
        .set_visible(st.config.keyboard.emoji_button && order.iter().any(|id| id == "emoji"));
    for (button, active) in [
        (&st.mode_button, st.page() == Page::Symbols),
        (
            &st.style_button,
            st.config.keyboard.arabic_style != domain::arabic_styles::STYLE_OFF,
        ),
        (&st.emoji_button, st.page() == Page::Emoji),
        (&st.clip_button, st.page() == Page::Clipboard),
        (&st.fn_button, st.page() == Page::Function),
        (&st.edit_button, st.page() == Page::Edit),
        (&st.phone_button, st.page() == Page::Phone),
        (
            &st.voice_button,
            st.transient.voice_recording_active() || st.transient.voice_busy(),
        ),
    ] {
        if active {
            button.add_css_class("vk-chip-active");
        } else {
            button.remove_css_class("vk-chip-active");
        }
    }
    crate::app::refresh_private_button(&mut st);
    let hide_tooltip = st.strings.hide_tooltip;
    st.hide_button.set_tooltip_text(Some(hide_tooltip));
    crate::assist::refresh(&mut st);
}

/// Keep a key label inside its button: long text ends with an ellipsis
/// instead of widening the keyboard window.
pub(crate) fn ellipsize_button_label(button: &Button, max_width_chars: i32) {
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    {
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_max_width_chars(max_width_chars);
    }
}

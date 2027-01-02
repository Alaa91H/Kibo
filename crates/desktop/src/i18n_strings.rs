//! The `Strings` record for one interface language, built at runtime from
//! the JSON catalogs in `data/i18n/` (see `i18n_catalog.rs`).

use serde_json::{Map, Value};

macro_rules! define_strings {
    ($($field:ident),* $(,)?) => {
        /// Localized interface strings; all entries are static for the life of
        /// the process because catalogs are loaded once and cached.
        #[derive(Debug, Clone, Copy)]
        #[allow(dead_code)]
        pub struct Strings {
            $(pub $field: &'static str,)*
        }

        /// Every catalog key, in the order of [`Strings::entries`].
        #[cfg(test)]
        pub const STRING_KEYS: &[&str] = &[$(stringify!($field)),*];

        fn catalog_str(map: &Map<String, Value>, key: &str) -> Result<&'static str, String> {
            let value = map
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("missing string '{key}'"))?;
            if value.trim().is_empty() {
                return Err(format!("empty string '{key}'"));
            }
            let leaked: &'static mut str = Box::leak(value.to_owned().into_boxed_str());
            Ok(&*leaked)
        }

        impl Strings {
            /// Parse one JSON catalog, rejecting missing or blank values.
            pub fn from_catalog_json(text: &str) -> Result<Self, String> {
                let value: Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
                let map = value
                    .as_object()
                    .ok_or_else(|| "catalog is not a JSON object".to_string())?;
                Ok(Self { $($field: catalog_str(map, stringify!($field))?,)* })
            }

            /// An all-empty record used only if even the English catalog fails.
            pub const fn empty() -> Self {
                Self { $($field: "",)* }
            }

            /// Look up a string by its catalog key.
            #[cfg(test)]
            pub fn get(&self, key: &str) -> Option<&'static str> {
                match key {
                    $(stringify!($field) => Some(self.$field),)*
                    _ => None,
                }
            }

            /// All `(key, value)` pairs in catalog order.
            #[cfg(test)]
            pub fn entries(&self) -> Vec<(&'static str, &'static str)> {
                vec![$( (stringify!($field), self.$field) ),*]
            }
        }
    };
}

define_strings! {
    app_title, space, shift, backspace, enter, hide, hide_tooltip, switch_layout,
    injection_failed, layout_switch_failed, layout_load_failed, no_input_source, unsupported_layout, single_layout, symbols_tooltip, emoji_tooltip,
    emoji_skin, emoji_fav_mode, emoji_recent, emoji_search, emoji_favorites, emoji_search_prompt, clipboard_tooltip, clipboard_empty,
    clipboard_watch_failed, clip_pause, clip_resume, clip_clear, clip_clear_confirm, clip_pin, clip_unpin, clip_delete,
    clip_store_failed, clip_search_placeholder, clip_save, clip_add, clip_toggle_pin, clip_manage, clip_filter, clip_chars_unit,
    clip_paused_banner, quick_paste_tooltip, quick_dismiss_tooltip, translate_tooltip, translate_placeholder, translate_run, translate_working, translate_failed,
    translate_no_provider, translate_consent, translate_consent_hint, translate_consent_allowed, translate_close, translate_language_tooltip, translate_swap_tooltip, translate_undo_tooltip,
    translate_undo_done, translate_undo_none, translate_rate_limited, translate_window_changed, translate_provider, translate_provider_check, translate_provider_checking, translate_provider_available, translate_provider_unavailable, hint_label, clip_privacy_hint, clip_delete_selected, clip_prev,
    clip_next, translate_swap_unavailable, translate_source_tooltip, language_auto, suggestion_tooltip, suggest_forgotten, suggest_not_learned, config_invalid_values,
    settings_title, settings_tooltip, settings_search, settings_no_results, settings_preview, settings_modified, settings_defaults, settings_page_appearance,
    settings_page_typing, settings_page_keyboard, settings_modified_tooltip, settings_side_margin, settings_bottom_margin, settings_always_on_top, settings_number_row, settings_suggestions,
    settings_learning, settings_autocorrect, settings_double_space, settings_punctuation_spacing, settings_shortcuts, settings_snippets, settings_snippets_empty, settings_snippet_trigger, settings_snippet_text, settings_snippet_add, settings_snippet_remove, settings_snippets_hint, settings_next_word, settings_capitalize, settings_middle_correction,
    settings_nearby_correction, settings_reset, settings_undo, settings_theme, settings_theme_dark, settings_theme_light, settings_theme_system, settings_language,
    settings_language_system, settings_font_size, settings_key_height, settings_key_spacing, settings_corner_radius, settings_opacity, settings_long_press, settings_long_press_delay,
    settings_close, settings_save_failed, fn_tooltip, voice_listening, voice_transcribing, voice_unavailable, voice_failed, phone_tooltip,
    settings_alternates, alternates_key, alternates_values, alternates_apply, alternates_reset, alternates_bad_key, edit_tooltip, edit_select,
    edit_all, edit_copy, edit_cut, edit_paste, edit_undo, edit_redo, edit_terminal, edit_clipboard_empty,
    edit_digits_converted, settings_hint_size, settings_hint_color, settings_extra_keys, settings_grammar_hints, settings_split_keyboard, settings_gestures, settings_key_sounds,
    settings_rtl_ui, settings_swipe_typing, settings_space_swipe_language, settings_haptics, settings_gamepad, settings_section_window, settings_section_keys, settings_section_aids, settings_section_typing,
    settings_section_layout, settings_section_long_press, settings_page_layout, settings_section_languages, settings_input_languages, settings_input_languages_hint, settings_digit_style, settings_digit_style_hint,
    settings_digits_latin, settings_digits_arabic, settings_newline_key, settings_language_beside_space, newline_key, newline_tooltip, settings_key_text_color, settings_default_value, settings_section_position,
    settings_position_mode, settings_position_free, settings_position_center, settings_position_custom, settings_position_preview_hint, settings_position_x, settings_position_y, settings_pin_position,
    settings_position_pinned, settings_position_failed, settings_position_locked, settings_section_custom_layout, settings_layout_current, settings_layout_source_system, settings_layout_source_custom, settings_open_layout_editor,
    settings_clear_custom_layout, settings_custom_layout_hint, custom_layout_badge, custom_layout_switch_blocked, layout_editor_title, layout_editor_name, layout_editor_hint, layout_editor_selected,
    layout_editor_label, layout_editor_text, layout_editor_shift, layout_editor_apply, layout_editor_add_key, layout_editor_add_row, layout_editor_remove_key, layout_editor_reset,
    layout_editor_save, layout_editor_close, layout_editor_select_hint, layout_editor_applied, layout_editor_invalid, layout_editor_save_failed, layout_editor_need_key, layout_editor_min_key,
    layout_editor_max_key, layout_editor_max_row, layout_editor_default_name, layout_editor_swapped, clip_filter_all, clip_filter_text, clip_filter_links, clip_filter_otp,
    drag_tooltip, tray_description, tray_toggle, tray_quit, emoji_group_smileys, emoji_group_people, emoji_group_animals, emoji_group_food,
    emoji_group_travel, emoji_group_activities, emoji_group_objects, emoji_group_symbols, emoji_group_flags,
    private_mode, private_mode_tooltip, private_mode_blocked,
    settings_keyboard_width, settings_keyboard_height, settings_key_width, settings_emoji_button,
    translate_input_translation, translate_input_app, translate_input_tooltip,
    window_expand, window_collapse, settings_letter_layout, settings_letter_layout_auto, settings_letter_layout_qwerty, settings_letter_layout_qwertz, settings_letter_layout_azerty, settings_letter_layout_dvorak, settings_letter_layout_colemak, settings_letter_layout_arabic, settings_letter_layout_arabic_alpha, settings_show_on_input, settings_show_on_input_always, settings_show_on_input_text, settings_show_on_input_touch, settings_section_gifs, settings_gif_enabled, settings_gif_provider, settings_gif_key, settings_gif_endpoint, settings_gif_hint, emoji_gif_tab, emoji_gif_hint, emoji_gif_empty, emoji_gif_loading, emoji_gif_failed, emoji_gif_tap, emoji_gif_copy_failed,
    settings_above_taskbar, emoji_sticker_tab, emoji_sticker_add, emoji_sticker_empty, emoji_sticker_failed, emoji_sticker_search, emoji_sticker_loading, emoji_sticker_load_failed, emoji_sticker_no_results, settings_gif_free_hint,
    voice_tooltip, settings_section_voice, settings_voice_model, settings_voice_download, settings_voice_installed, settings_voice_missing,
    voice_downloading, voice_downloaded, voice_download_failed, voice_engine_downloading, voice_engine_downloaded, voice_engine_download_failed, clip_edit_cancel,
    arabic_style_tooltip, settings_arabic_style_button, settings_show_on_input_hint,
    settings_long_press_symbols, settings_hide_on_physical_key, settings_section_toolbar,
    toolbar_item_keypad, toolbar_item_expand, toolbar_item_clip, toolbar_item_edit, toolbar_item_translate, toolbar_item_voice, toolbar_item_emoji, toolbar_item_fn, toolbar_item_phone, toolbar_item_settings,
    style_off, style_tashkeel_dense, style_tashkeel_quranic, style_tashkeel_light, style_arabizi_digits, style_arabizi_letters, style_elongated, style_ornate_roses, style_ornate_stars, style_ornate_quran, style_dialect_egyptian, style_dialect_gulf, style_dialect_levantine, style_arabized_english,
    settings_section_apps, settings_apps_empty, settings_app_rule_app, settings_app_rule_layout, settings_app_rule_clipboard, settings_app_rule_save, settings_app_rule_edit, settings_app_rule_remove, settings_app_rule_default, settings_app_rule_on, settings_app_rule_off, settings_apps_hint,
}

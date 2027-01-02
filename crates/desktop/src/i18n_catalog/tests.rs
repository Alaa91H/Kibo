use super::*;
use crate::i18n::strings;
use crate::i18n_strings::STRING_KEYS;
use serde_json::Value;

fn english_catalog() -> std::collections::HashMap<String, String> {
    catalog_json("en")
        .and_then(|json| {
            serde_json::from_str::<std::collections::HashMap<String, String>>(json).ok()
        })
        .unwrap_or_default()
}

#[test]
fn every_catalog_has_every_key_and_parses_into_strings() {
    assert_eq!(catalogs().len(), 75);
    assert_eq!(STRING_KEYS.len(), 346);
    for (code, json) in catalogs() {
        let value: Value = serde_json::from_str(json).unwrap_or_else(|err| {
            panic!("catalog {code} is invalid JSON: {err}");
        });
        let map = value
            .as_object()
            .unwrap_or_else(|| panic!("catalog {code} is not an object"));
        assert_eq!(
            map.len(),
            STRING_KEYS.len(),
            "catalog {code} has {} keys",
            map.len()
        );
        for key in STRING_KEYS {
            let text = map
                .get(*key)
                .and_then(Value::as_str)
                .unwrap_or_else(|| panic!("catalog {code} is missing {key}"));
            assert!(!text.trim().is_empty(), "catalog {code} has a blank {key}");
        }
        let parsed = Strings::from_catalog_json(json)
            .unwrap_or_else(|err| panic!("catalog {code} failed to parse: {err}"));
        assert_eq!(parsed.entries().len(), STRING_KEYS.len());
        assert_eq!(parsed.get("settings_title"), Some(parsed.settings_title));
        assert_eq!(parsed.get("not_a_key"), None);
    }
}

#[test]
fn every_catalog_is_well_formed() {
    for (code, json) in catalogs() {
        let map: serde_json::Map<String, Value> =
            serde_json::from_str(json).unwrap_or_else(|err| panic!("catalog {code}: {err}"));
        for (key, value) in &map {
            let text = value
                .as_str()
                .unwrap_or_else(|| panic!("{code}.{key} is not text"));
            assert!(!text.contains('\n') && !text.contains('\t'));
            assert!(
                !text.contains("  "),
                "{code}.{key} has double spaces: {text:?}"
            );
            assert!(!text.contains("[[") && !text.contains("]]"));
            assert!(!text.contains("KIBOTOK"));
            assert!(
                !text.chars().any(|ch| matches!(
                    ch as u32,
                    0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF
                )),
                "{code}.{key} has a hidden control character"
            );
            for (open, close) in [('(', ')'), ('[', ']'), ('{', '}'), ('（', '）'), ('«', '»')]
            {
                assert_eq!(
                    text.matches(open).count(),
                    text.matches(close).count(),
                    "{code}.{key} has unbalanced {open}{close}: {text:?}"
                );
            }
            assert!(
                !text.ends_with('-'),
                "{code}.{key} ends with a stray hyphen: {text:?}"
            );
            if key == "emoji_search_prompt" {
                assert!(text.ends_with(' '), "{code}.{key} loses its trailing space");
            } else {
                assert_eq!(text.trim(), text, "{code}.{key} has outer spaces");
            }
        }
    }
}

#[test]
fn every_ui_string_uses_latin_digits_except_the_digit_style_sample() {
    for lang in Lang::ALL {
        let s = strings(lang);
        for (key, text) in s.entries() {
            if key == "settings_digits_arabic" {
                assert!(
                    domain::digits::has_forbidden_digit(text),
                    "{} must keep its Arabic-Indic digit sample",
                    lang.code()
                );
                continue;
            }
            if key == "settings_digits_latin" {
                assert!(!domain::digits::has_forbidden_digit(text));
                continue;
            }
            assert!(
                !domain::digits::has_forbidden_digit(text),
                "{}.{key} has a non-Latin digit: {text}",
                lang.code()
            );
        }
    }
}

#[test]
fn localized_catalogs_keep_shortcut_tokens_and_placeholders() {
    const TOKENS: &[&str] = &[
        "Alt+Left/Right",
        "Shift+Enter",
        "Aa Kibo 123",
        "whisper-cli",
        "Kibo",
        "Shift",
        "Enter",
        "Ctrl",
        "Alt",
        "Super",
        "OTP",
        "0600",
        "20",
        "123",
        "⇧",
        "⌫",
        "⏎",
        "⏸",
    ];
    let english = english_catalog();
    for (lang, s) in Lang::ALL.iter().copied().map(|l| (l, strings(l))) {
        if matches!(lang, Lang::Ar | Lang::En) {
            continue;
        }
        for (key, text) in s.entries() {
            let Some(source) = english.get(key) else {
                continue;
            };
            for token in TOKENS {
                if key == "layout_editor_shift" && *token == "Shift" {
                    // The Shift key is localized as Maj / Umschalttaste / etc.
                    continue;
                }
                if key == "alternates_bad_key" && *token == "Enter" {
                    // In the English source "Enter one key label" the word
                    // is a verb, not the Enter key name.
                    continue;
                }
                if source.contains(token) {
                    assert!(
                        text.contains(token),
                        "{}.{key} lost placeholder {token:?}: {text}",
                        lang.code()
                    );
                }
            }
        }
    }
}

#[test]
fn alternate_key_hint_is_localized_in_every_catalog() {
    let english = english_catalog();
    let source = english
        .get("alternates_bad_key")
        .map(String::as_str)
        .unwrap_or_default();
    assert!(!source.is_empty());
    for lang in Lang::ALL {
        if matches!(lang, Lang::En) {
            continue;
        }
        let text = strings(lang).alternates_bad_key;
        assert_ne!(text, source, "{} left the English hint", lang.code());
        assert!(
            !text
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w == "Enter"),
            "{}.alternates_bad_key still uses the English verb Enter: {text}",
            lang.code()
        );
        assert!(!text.trim().is_empty());
    }
}

#[test]
fn non_latin_catalogs_do_not_leak_latin_words() {
    const NON_LATIN: &[&str] = &[
        "ar", "fa", "ur", "ps", "sd", "ckb", "he", "am", "bn", "hi", "ta", "te", "mr", "gu", "kn",
        "ml", "pa", "ne", "si", "km", "lo", "my", "ka", "hy", "kk", "ky", "mn", "tg", "ru", "uk",
        "bg", "sr", "mk", "el", "th", "ja", "ko", "zh", "zh-tw",
    ];
    const ALLOWED: &[&str] = &[
        "kibo",
        "otp",
        "xkb",
        "ctrl",
        "alt",
        "tab",
        "shift",
        "enter",
        "esc",
        "fn",
        "super",
        "backspace",
        "left",
        "right",
        "whisper",
        "cli",
        "aa",
        "ms",
        "term",
        "x11",
        "wayland",
        "gtk",
        "sway",
        "linux",
        "api",
        "gif",
        "https",
        "url",
        "json",
    ];
    for code in NON_LATIN {
        let lang = Lang::from_code(code).unwrap_or_else(|| panic!("missing locale {code}"));
        // Newly added keys ship with English text in every catalog until the
        // other locales are translated; they are checked structurally by the
        // key/format tests above.
        const PENDING_TRANSLATION: &[&str] = &[
            "window_expand",
            "window_collapse",
            "settings_letter_layout",
            "settings_letter_layout_auto",
            "settings_letter_layout_qwerty",
            "settings_letter_layout_qwertz",
            "settings_letter_layout_azerty",
            "settings_letter_layout_dvorak",
            "settings_letter_layout_colemak",
            "settings_letter_layout_arabic",
            "settings_letter_layout_arabic_alpha",
            "settings_show_on_input",
            "settings_show_on_input_always",
            "settings_show_on_input_text",
            "settings_show_on_input_touch",
            "settings_section_gifs",
            "settings_gif_enabled",
            "settings_gif_provider",
            "settings_gif_key",
            "settings_gif_endpoint",
            "settings_gif_hint",
            "settings_gif_free_hint",
            "emoji_sticker_search",
            "emoji_sticker_loading",
            "emoji_sticker_load_failed",
            "emoji_sticker_no_results",
            "emoji_gif_tab",
            "emoji_gif_hint",
            "emoji_gif_empty",
            "emoji_gif_loading",
            "emoji_gif_failed",
            "emoji_gif_tap",
            "emoji_gif_copy_failed",
            "settings_above_taskbar",
            "emoji_sticker_tab",
            "emoji_sticker_add",
            "emoji_sticker_empty",
            "emoji_sticker_failed",
            "voice_tooltip",
            "settings_section_voice",
            "settings_voice_model",
            "settings_voice_download",
            "settings_voice_installed",
            "settings_voice_missing",
            "voice_downloading",
            "voice_downloaded",
            "voice_download_failed",
            "voice_engine_downloading",
            "voice_engine_downloaded",
            "voice_engine_download_failed",
            "clip_edit_cancel",
            "arabic_style_tooltip",
            "settings_arabic_style_button",
            "settings_show_on_input_hint",
            "settings_snippets_hint",
            "settings_snippets",
            "settings_snippets_empty",
            "settings_snippet_trigger",
            "settings_snippet_text",
            "settings_snippet_add",
            "settings_snippet_remove",
            "settings_section_apps",
            "settings_apps_empty",
            "settings_app_rule_app",
            "settings_app_rule_layout",
            "settings_app_rule_clipboard",
            "settings_app_rule_save",
            "settings_app_rule_edit",
            "settings_app_rule_remove",
            "settings_app_rule_default",
            "settings_app_rule_on",
            "settings_app_rule_off",
            "settings_apps_hint",
            "settings_long_press_symbols",
            "settings_hide_on_physical_key",
            "settings_space_swipe_language",
            "settings_section_toolbar",
            "toolbar_item_keypad",
            "toolbar_item_expand",
            "toolbar_item_clip",
            "toolbar_item_edit",
            "toolbar_item_translate",
            "toolbar_item_voice",
            "toolbar_item_emoji",
            "toolbar_item_fn",
            "toolbar_item_phone",
            "toolbar_item_settings",
            "style_off",
            "style_tashkeel_dense",
            "style_tashkeel_quranic",
            "style_tashkeel_light",
            "style_arabizi_digits",
            "style_arabizi_letters",
            "style_elongated",
            "style_ornate_roses",
            "style_ornate_stars",
            "style_ornate_quran",
            "style_dialect_egyptian",
            "style_dialect_gulf",
            "style_dialect_levantine",
            "style_arabized_english",
        ];
        for (key, text) in strings(lang).entries() {
            if PENDING_TRANSLATION.contains(&key) {
                continue;
            }
            for word in text.split(|ch: char| !ch.is_alphabetic()) {
                if word.is_empty() || !word.is_ascii() {
                    continue;
                }
                let lower = word.to_ascii_lowercase();
                assert!(
                    ALLOWED.contains(&lower.as_str()),
                    "{code}.{key} leaks Latin word {word:?}: {text}"
                );
            }
        }
    }
}

#[test]
fn catalog_cache_returns_the_same_strings() {
    let first = strings(Lang::Fr);
    let second = strings(Lang::Fr);
    assert!(std::ptr::eq(first.space.as_ptr(), second.space.as_ptr()));
    assert_eq!(first.space, second.space);
    assert_eq!(strings(Lang::Ar).space, "مسافة");
    assert_eq!(strings(Lang::En).space, "Space");
    assert_eq!(strings(Lang::Ja).space, "スペース");
    assert_eq!(strings(Lang::Fr).space, "Espace");
    assert!(Strings::from_catalog_json("not json").is_err());
    assert!(Strings::from_catalog_json("{}").is_err());
    let empty = Strings::empty();
    assert_eq!(empty.space, "");
}

#[test]
fn private_mode_strings_are_localized_in_every_catalog() {
    let english = strings(Lang::En);
    for lang in Lang::ALL {
        if lang == Lang::En {
            continue;
        }
        let localized = strings(lang);
        assert_ne!(
            localized.private_mode,
            english.private_mode,
            "{} left the English private mode label",
            lang.code()
        );
        assert_ne!(
            localized.private_mode_tooltip,
            english.private_mode_tooltip,
            "{} left the English private mode tooltip",
            lang.code()
        );
        assert_ne!(
            localized.private_mode_blocked,
            english.private_mode_blocked,
            "{} left the English private mode blocked message",
            lang.code()
        );
    }
}

use super::*;

/// Languages per page of the translation picker (six rows of four keys).
pub(crate) const LANGUAGE_PAGE_SIZE: usize = 24;

/// All translation-picker entries in display order: `Auto` first in source
/// mode (TL-09), then favorite languages, then the remaining languages.
pub(crate) fn language_picker_items(st: &KeyboardApp) -> Vec<(KeyKind, String)> {
    let mut items = Vec::new();
    if st.language_pick_source {
        items.push((KeyKind::LanguageAuto, st.strings.language_auto.to_string()));
    }
    // Language favorites come first (KBoard K9): `kibo translate --favorite`
    // toggles them in languages.json; the rest keep the fixed order.
    let favorites = domain::translate_ext::LanguageFavorites::load();
    for lang in favorites.ordered() {
        items.push((
            KeyKind::Language(lang.code),
            crate::i18n::language_name(st.lang, lang).to_string(),
        ));
    }
    items
}

/// Number of picker pages for `items` entries (at least one).
pub(crate) fn picker_page_count(items: usize) -> usize {
    items.div_ceil(LANGUAGE_PAGE_SIZE).max(1)
}

/// Half-open range `[start, end)` shown on `page` for `items` entries; an
/// out-of-range page clamps to the last page.
pub(crate) fn picker_page_range(items: usize, page: usize) -> (usize, usize) {
    let page = page.min(picker_page_count(items) - 1);
    let start = page * LANGUAGE_PAGE_SIZE;
    (start, (start + LANGUAGE_PAGE_SIZE).min(items))
}

/// Number of pages in the translation language picker (at least one).
pub(crate) fn language_page_count(st: &KeyboardApp) -> usize {
    picker_page_count(language_picker_items(st).len())
}

/// One page of the translation language picker: up to 24 languages in rows of
/// four, plus a previous/indicator/next navigation row when there are several
/// pages (75 languages -> four pages).
pub(crate) fn language_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let items = language_picker_items(st);
    let pages = picker_page_count(items.len());
    let page = st.language_page.min(pages - 1);
    let (start, end) = picker_page_range(items.len(), page);
    let mut rows: Vec<Vec<KeySpec>> = items
        .get(start..end)
        .unwrap_or(&[])
        .chunks(4)
        .map(|chunk| {
            chunk
                .iter()
                .map(|(kind, label)| KeySpec {
                    kind: kind.clone(),
                    label: label.clone(),
                })
                .collect()
        })
        .collect();
    if pages > 1 {
        let nav = vec![
            KeySpec {
                kind: KeyKind::LanguagePagePrev,
                label: if page > 0 { "‹".into() } else { "·".into() },
            },
            KeySpec {
                kind: KeyKind::LanguagePageIndicator,
                label: format!("{}/{}", page + 1, pages),
            },
            KeySpec {
                kind: KeyKind::LanguagePageNext,
                label: if page + 1 < pages {
                    "›".into()
                } else {
                    "·".into()
                },
            },
        ];
        rows.push(nav);
    }
    rows
}

/// Key rows for the page currently selected in `st`. When the new-line key
/// option is on, a new-line key is inserted directly to the left of Enter in
/// every row that has an Enter key.
pub(crate) fn key_specs_for(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows = match st.page() {
        Page::Letters => letters_rows(st),
        Page::Symbols => symbols_rows(st),
        Page::Emoji => emoji_rows(st),
        Page::Clipboard => clipboard_rows(st),
        Page::Languages => language_rows(st),
        Page::Function => function_rows(st),
        Page::Edit => edit_rows(st),
        Page::Phone => phone_rows(st),
    };
    normalize_key_positions(&mut rows);
    if st.config.keyboard.newline_key {
        insert_newline_key(&mut rows, st.strings.newline_key);
    }
    rows
}

/// Effective long-press alternates for the active layout and config.
pub(crate) fn alternate_map(st: &KeyboardApp) -> domain::alternates::AlternateMap {
    // The Gboard number row is always visible, so top-row letters never need
    // digit alternates.
    let mut map = domain::alternates::effective(
        st.layout.id().name.as_str(),
        true,
        &st.config.keyboard.alternates,
    );
    // Gboard punctuation popup: two rows of eight symbols on the comma keys.
    const PUNCT_GRID: [&str; 16] = [
        "&", "%", "+", "\"", "-", ":", "'", "@", ";", "/", "(", ")", "#", "!", "؟", "?",
    ];
    for key in [",", "،"] {
        map.entry(key.to_string())
            .or_insert_with(|| PUNCT_GRID.iter().map(|s| (*s).to_string()).collect());
    }
    // German QWERTZ keeps the umlauts and eszett on long-press.
    let is_de = st.layout.id().input_code() == "de"
        || (st.layout.id().name == "de" && st.layout.id().variant.is_empty());
    if is_de {
        for (key, extra) in [
            ("a", "ä"),
            ("o", "ö"),
            ("u", "ü"),
            ("s", "ß"),
            ("A", "Ä"),
            ("O", "Ö"),
            ("U", "Ü"),
        ] {
            map.entry(key.to_string())
                .or_insert_with(|| vec![extra.to_string()]);
        }
    }
    map
}

/// Built-in Gboard rows for the three reference layouts: compact QWERTZ
/// (de), QWERTY (us/gb) and the 11/11/10 Arabic rows. Returns `None` for
/// other layouts and custom layout files, which keep their own rows.
pub(crate) fn gboard_letter_texts(st: &KeyboardApp) -> Option<[Vec<String>; 3]> {
    let id = st.layout.id();
    let code = id.input_code();
    let shifted = st.shift_active();
    let rows = |top: &str, home: &str, bottom: &str| -> [Vec<String>; 3] {
        let cast = |text: &str| -> Vec<String> {
            text.chars()
                .map(|ch| {
                    if shifted {
                        ch.to_uppercase().collect::<String>()
                    } else {
                        ch.to_string()
                    }
                })
                .collect()
        };
        [cast(top), cast(home), cast(bottom)]
    };
    if code == "ara" || (id.name == "ara" && id.variant.is_empty()) {
        let cast = |chars: &[&str]| -> Vec<String> {
            chars.iter().map(|text| (*text).to_string()).collect()
        };
        return Some([
            cast(&["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج"]),
            cast(&["ش", "س", "ي", "ب", "ل", "ا", "ت", "ن", "م", "ك", "ط"]),
            cast(&["ذ", "ء", "ؤ", "ر", "ى", "ة", "و", "ز", "ظ", "د"]),
        ]);
    }
    if code == "de" || (id.name == "de" && id.variant.is_empty()) {
        return Some(rows("qwertzuiop", "asdfghjkl", "yxcvbnm"));
    }
    if matches!(code, "us" | "gb")
        || (matches!(id.name.as_str(), "us" | "gb") && id.variant.is_empty())
    {
        return Some(rows("qwertyuiop", "asdfghjkl", "zxcvbnm"));
    }
    None
}

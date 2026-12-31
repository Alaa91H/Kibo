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
    // The period key on the Arabic keyboard is the tashkeel key: long-press
    // opens the diacritics instead of repeating the left-side period.
    if st.layout.id().is_arabic_script() || st.layout.id().input_code() == "ara" {
        map.insert(
            ".".to_string(),
            [
                "\u{064e}", "\u{064b}", "\u{064f}", "\u{064c}", "\u{0650}", "\u{064d}", "\u{0651}",
                "\u{0652}", "\u{0670}",
            ]
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        );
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
    // Secondary symbols printed on the keys in the reference Gboard layout.
    // They join the long-press popup so holding a letter inserts its symbol.
    if st.config.long_press.symbols {
        const SYMBOLS: [(&str, &str); 66] = [
            ("ض", "%"),
            ("ص", "`"),
            ("ث", "="),
            ("ق", "["),
            ("ف", "]"),
            ("غ", "<"),
            ("ع", ">"),
            ("ه", "{"),
            ("خ", "}"),
            ("ح", "°"),
            ("ج", ""),
            ("ش", "@"),
            ("س", "#"),
            ("ي", "$"),
            ("ب", "-"),
            ("ل", "&"),
            ("ا", "+"),
            ("ت", "("),
            ("ن", ")"),
            ("م", "/"),
            ("ك", "~"),
            ("ط", "~"),
            ("ذ", "'"),
            ("ء", "*"),
            ("ؤ", "\""),
            ("ر", "'"),
            ("ى", ":"),
            ("ة", "،"),
            ("و", ";"),
            ("ز", "!"),
            ("ظ", "؟"),
            ("د", "%"),
            ("q", "%"),
            ("w", "`"),
            ("e", "'"),
            ("r", "="),
            ("t", "["),
            ("z", "]"),
            ("u", "<"),
            ("i", ">"),
            ("o", "{"),
            ("p", "}"),
            ("a", "@"),
            ("s", "#"),
            ("d", "€"),
            ("f", "-"),
            ("g", "&"),
            ("h", "_"),
            ("j", "+"),
            ("k", "("),
            ("l", ")"),
            ("y", "*"),
            ("x", "\""),
            ("c", "'"),
            ("v", ":"),
            ("b", ";"),
            ("n", "!"),
            ("m", "?"),
            ("Q", "%"),
            ("W", "`"),
            ("E", "'"),
            ("R", "="),
            ("T", "["),
            ("Z", "]"),
            ("A", "@"),
            ("S", "#"),
        ];
        for (key, symbol) in SYMBOLS {
            if symbol.is_empty() {
                continue;
            }
            let entry = map.entry(key.to_string()).or_default();
            if !entry.iter().any(|value| value == symbol) {
                entry.insert(0, symbol.to_string());
            }
        }
    }
    map
}

/// Standard rows for a letter-layout id: the Latin orders (QWERTY, QWERTZ,
/// AZERTY, Dvorak, Colemak) or the two Arabic orders, shared by the compact
/// reference layouts and the generic re-ordering of other layouts.
fn standard_rows(layout: &str, latin: bool) -> Option<[&'static str; 3]> {
    use domain::config::{
        LETTER_LAYOUT_ARABIC, LETTER_LAYOUT_ARABIC_ALPHABETICAL, LETTER_LAYOUT_AZERTY,
        LETTER_LAYOUT_COLEMAK, LETTER_LAYOUT_DVORAK, LETTER_LAYOUT_QWERTY, LETTER_LAYOUT_QWERTZ,
    };
    if latin {
        match layout {
            LETTER_LAYOUT_QWERTZ => Some(["qwertzuiop", "asdfghjkl", "yxcvbnm"]),
            LETTER_LAYOUT_AZERTY => Some(["azertyuiop", "qsdfghjklm", "wxcvbn"]),
            LETTER_LAYOUT_DVORAK => Some(["',.pyfgcrl", "aoeuidhtns", ";qjkxbmwvz"]),
            LETTER_LAYOUT_COLEMAK => Some(["qwfpgjluy;", "arstdhneio", "zxcvbkm"]),
            LETTER_LAYOUT_QWERTY => Some(["qwertyuiop", "asdfghjkl", "zxcvbnm"]),
            _ => None,
        }
    } else {
        match layout {
            LETTER_LAYOUT_ARABIC_ALPHABETICAL => Some(["أبجدهوزحطي", "كلمنسعغفص", "قرشتثخذضظ"]),
            LETTER_LAYOUT_ARABIC => Some(["ضصثقفغعهخحج", "شسيبلاتنمكط", "ذءؤرىةوزظد"]),
            _ => None,
        }
    }
}

/// Key rows after a letter-layout choice: compact Gboard QWERTZ (de),
/// QWERTY (us/gb) and the 11/11/10 Arabic rows for the reference layouts,
/// plus the same standard orders re-applied to every other built-in layout
/// that uses Latin or Arabic script (the layout's extra letters are kept).
/// The reference layouts keep compact rows under `auto` (QWERTY, QWERTZ for
/// de, Arabic keyboard). Returns `None` for `auto` on every other layout, for
/// custom layout files and for scripts with no matching standard order;
/// those keep their own regional rows.
pub(crate) fn gboard_letter_texts(st: &KeyboardApp) -> Option<[Vec<String>; 3]> {
    let id = st.layout.id();
    let code = id.input_code();
    let shifted = st.shift_active();
    let layout = st.config.keyboard.letter_layout.as_str();
    let is_arabic = code == "ara" || (id.name == "ara" && id.variant.is_empty());
    let is_latin =
        matches!(code, "us" | "gb" | "de") || matches!(id.name.as_str(), "us" | "gb" | "de");
    // Explicit letter layouts apply to built-in Latin/Arabic keyboards; `auto`
    // keeps each language's regional order (QWERTY, QWERTZ, Arabic 101).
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
    if is_arabic {
        let key = if layout == domain::config::LETTER_LAYOUT_ARABIC_ALPHABETICAL {
            domain::config::LETTER_LAYOUT_ARABIC_ALPHABETICAL
        } else {
            domain::config::LETTER_LAYOUT_ARABIC
        };
        let target = standard_rows(key, false)?;
        let cast = |row: &str| -> Vec<String> { row.chars().map(|ch| ch.to_string()).collect() };
        return Some([cast(target[0]), cast(target[1]), cast(target[2])]);
    }
    if is_latin {
        let default_key = if code == "de" || (id.name == "de" && id.variant.is_empty()) {
            domain::config::LETTER_LAYOUT_QWERTZ
        } else {
            domain::config::LETTER_LAYOUT_QWERTY
        };
        let target = standard_rows(layout, true).or_else(|| standard_rows(default_key, true))?;
        // Dvorak/Colemak rows keep the same 3-row shape.
        return Some(rows(target[0], target[1], target[2]));
    }
    if layout == domain::config::LETTER_LAYOUT_AUTO {
        return None;
    }
    let base = st.layout.row_texts(shifted);
    let has_arabic = base.iter().flatten().any(|text| {
        text.chars().any(|c| {
            ('\u{0600}'..='\u{06FF}').contains(&c)
                || ('\u{0750}'..='\u{077F}').contains(&c)
                || ('\u{FB50}'..='\u{FDFF}').contains(&c)
        })
    });
    // Some Arabic-script picker codes (for example Sorani `ckb`) ship Latin
    // rows; only layouts that really type Arabic letters take the Arabic
    // orders, the others use the Latin standards.
    if id.is_arabic_script() && has_arabic {
        let target = standard_rows(layout, false)?;
        return apply_letter_order(&base, target, false);
    }
    let target = standard_rows(layout, true)?;
    apply_letter_order(&base, target, shifted)
}

fn is_arabic_diacritic(c: char) -> bool {
    matches!(
        c,
        '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' | '\u{200C}' | '\u{200D}'
    )
}

/// Re-order the letters of a built-in layout into the three standard rows.
/// Letters the layout has become target keys; letters it adds (for example
/// `ñ`, `ç`, `ù`, `پ`, `گ`) are kept and appended to the shortest row. Latin
/// standards apply only to Latin layouts (at least 18 QWERTY letters) so
/// Cyrillic, Greek and other scripts are never replaced by an empty keyboard.
pub(super) fn apply_letter_order(
    base: &[Vec<String>; 3],
    target: [&str; 3],
    upper: bool,
) -> Option<[Vec<String>; 3]> {
    let is_letter = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_alphabetic());
    let available: std::collections::HashSet<char> = base
        .iter()
        .flatten()
        .filter(|text| is_letter(text))
        .flat_map(|text| text.chars())
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect();
    let latin_target = target
        .iter()
        .any(|row| row.chars().any(|c| c.is_ascii_alphabetic()));
    if latin_target {
        let present = "qwertyuiopasdfghjklzxcvbnm"
            .chars()
            .filter(|c| available.contains(c))
            .count();
        if present < 18 {
            return None;
        }
    } else if !available.iter().any(|c| {
        ('\u{0600}'..='\u{06FF}').contains(c)
            || ('\u{0750}'..='\u{077F}').contains(c)
            || ('\u{FB50}'..='\u{FDFF}').contains(c)
    }) {
        return None;
    }
    let mut placed: std::collections::HashSet<char> = std::collections::HashSet::new();
    let mut placed_texts: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut any = false;
    for (index, row) in target.iter().enumerate() {
        for c in row.chars() {
            let key = c.to_lowercase().next().unwrap_or(c);
            // Standard orders such as Dvorak put punctuation on letter keys;
            // keep each target letter only when the layout can type it.
            if (latin_target && c.is_ascii_alphabetic() || !latin_target)
                && !available.contains(&key)
            {
                continue;
            }
            if !placed.insert(key) {
                continue;
            }
            let text = if upper && c.is_alphabetic() {
                c.to_uppercase().collect::<String>()
            } else {
                c.to_string()
            };
            placed_texts.insert(text.clone());
            out[index].push(text);
            any = true;
        }
    }
    if !any {
        return None;
    }
    let mut seen_extra: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut extras: Vec<String> = Vec::new();
    for cells in base {
        for text in cells {
            if !is_letter(text) || text.chars().any(is_arabic_diacritic) {
                continue;
            }
            let chars: Vec<char> = text.chars().collect();
            let single = chars.len() == 1;
            // Compare the exact displayed text: shifted Turkish `I` (from
            // dotless ı) must stay distinct from `İ` (from i).
            if single && placed_texts.contains(text) {
                continue;
            }
            if !single && latin_target {
                continue;
            }
            if seen_extra.insert(text.clone()) {
                extras.push(text.clone());
            }
        }
    }
    for extra in extras {
        let shortest = (0..3).min_by_key(|&row| out[row].len()).unwrap_or(2);
        out[shortest].push(extra);
    }
    Some(out)
}

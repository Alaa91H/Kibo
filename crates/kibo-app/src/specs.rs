//! Key rows per page: letters (system layout), numbers/symbols, emoji and
//! clipboard history.

use kibo_core::history::summarize;
use kibo_core::keys::display_label;
use kibo_core::pages::{EMOJI_ROWS, SYMBOL_ROWS};
use kibo_core::translate::LANGUAGES;
use kibo_platform::inject::ControlKey;

use crate::app::{KeyKind, KeySpec, KeyboardApp};
use crate::i18n::Lang;

/// Longest label shown on a clipboard history button.
const CLIPBOARD_LABEL_CHARS: usize = 28;

/// Language-neutral labels for the control row.
const TAB_LABEL: &str = "⇥";
const LEFT_LABEL: &str = "←";
const RIGHT_LABEL: &str = "→";
const DELETE_LABEL: &str = "⌦";
const UP_LABEL: &str = "↑";
const DOWN_LABEL: &str = "↓";
const HOME_LABEL: &str = "Home";
const END_LABEL: &str = "End";
const PAGE_UP_LABEL: &str = "PgUp";
const PAGE_DOWN_LABEL: &str = "PgDn";

/// Page currently shown in the key area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Letters,
    Symbols,
    Emoji,
    Clipboard,
    Languages,
}

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Page::Letters => "letters",
            Page::Symbols => "symbols",
            Page::Emoji => "emoji",
            Page::Clipboard => "clipboard",
            Page::Languages => "languages",
        }
    }
}

fn text_key(text: &str) -> KeySpec {
    // Fixed digits rule (ADR-0015): a key never shows or types an Arabic digit.
    let text = kibo_core::digits::latin_digits(text);
    KeySpec {
        kind: KeyKind::Text(text.clone()),
        label: display_label(&text),
    }
}

fn control_key(kind: ControlKey, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Control(kind),
        label: label.to_string(),
    }
}

/// Control row at the bottom of the letters page.
fn control_row() -> Vec<KeySpec> {
    vec![
        control_key(ControlKey::Tab, TAB_LABEL),
        control_key(ControlKey::Left, LEFT_LABEL),
        control_key(ControlKey::Right, RIGHT_LABEL),
        control_key(ControlKey::Delete, DELETE_LABEL),
        control_key(ControlKey::Up, UP_LABEL),
        control_key(ControlKey::Down, DOWN_LABEL),
        control_key(ControlKey::Home, HOME_LABEL),
        control_key(ControlKey::End, END_LABEL),
        control_key(ControlKey::PageUp, PAGE_UP_LABEL),
        control_key(ControlKey::PageDown, PAGE_DOWN_LABEL),
    ]
}

/// Bottom row shared by every page: punctuation, space, period, Enter.
fn bottom_row(st: &KeyboardApp) -> Vec<KeySpec> {
    let punctuation = if st.layout.id().name == "ara" {
        "،"
    } else {
        ","
    };
    vec![
        text_key(punctuation),
        KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: st.strings.space.to_string(),
        },
        text_key("."),
        control_key(ControlKey::Enter, st.strings.enter),
    ]
}

/// Compact bottom row for the emoji and clipboard pages.
fn compact_bottom_row(st: &KeyboardApp) -> Vec<KeySpec> {
    vec![
        control_key(ControlKey::Backspace, st.strings.backspace),
        KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: st.strings.space.to_string(),
        },
        control_key(ControlKey::Enter, st.strings.enter),
    ]
}

fn letters_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = st
        .layout
        .row_texts(st.shift_latched)
        .into_iter()
        .map(|row| row.into_iter().map(|text| text_key(&text)).collect())
        .collect();

    // Home row gets Shift on the left and Backspace on the right.
    rows[2].insert(
        0,
        KeySpec {
            kind: KeyKind::Shift,
            label: st.strings.shift.to_string(),
        },
    );
    rows[2].push(control_key(ControlKey::Backspace, st.strings.backspace));
    rows.push(bottom_row(st));
    rows.push(control_row());
    rows
}

fn symbols_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = SYMBOL_ROWS
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let mut keys: Vec<KeySpec> = row.iter().map(|text| text_key(text)).collect();
            // Only the third row ends with Backspace, like the home row.
            if index == 2 {
                keys.push(control_key(ControlKey::Backspace, st.strings.backspace));
            }
            keys
        })
        .collect();
    rows.push(bottom_row(st));
    rows
}

fn emoji_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = EMOJI_ROWS
        .iter()
        .map(|row| row.iter().map(|text| text_key(text)).collect())
        .collect();
    rows.push(compact_bottom_row(st));
    rows
}

fn clipboard_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = st
        .clipboard_items
        .iter()
        .map(|text| {
            vec![KeySpec {
                kind: KeyKind::Text(text.clone()),
                label: summarize(text, CLIPBOARD_LABEL_CHARS),
            }]
        })
        .collect();
    rows.push(compact_bottom_row(st));
    rows
}

/// Language choices for the translation panel (16 languages, four per row).
/// In source mode an `Auto` key is prepended so local detection can be chosen
/// again (TL-09); in target mode only real languages are listed.
fn language_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let ui = Lang::detect();
    let mut keys = Vec::new();
    if st.language_pick_source {
        keys.push(KeySpec {
            kind: KeyKind::LanguageAuto,
            label: st.strings.language_auto.to_string(),
        });
    }
    for lang in LANGUAGES {
        keys.push(KeySpec {
            kind: KeyKind::Language(lang.code),
            label: match ui {
                Lang::Ar => lang.name_ar.to_string(),
                Lang::En => lang.name_en.to_string(),
            },
        });
    }
    keys.chunks(4).map(|chunk| chunk.to_vec()).collect()
}

/// Key rows for the page currently selected in `st`.
pub(crate) fn key_specs_for(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    match st.page {
        Page::Letters => letters_rows(st),
        Page::Symbols => symbols_rows(st),
        Page::Emoji => emoji_rows(st),
        Page::Clipboard => clipboard_rows(st),
        Page::Languages => language_rows(st),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_key_converts_arabic_digits_in_label_and_text() {
        let key = text_key("١٢٣");
        assert!(matches!(&key.kind, KeyKind::Text(text) if text == "123"));
        assert_eq!(key.label, "123");
        let extended = text_key("۴۵۶");
        assert!(matches!(&extended.kind, KeyKind::Text(text) if text == "456"));
        assert_eq!(extended.label, "456");
        let plain = text_key("مرحبا");
        assert_eq!(plain.label, "مرحبا");
    }

    #[test]
    fn page_names_are_stable() {
        assert_eq!(Page::Letters.name(), "letters");
        assert_eq!(Page::Symbols.name(), "symbols");
        assert_eq!(Page::Emoji.name(), "emoji");
        assert_eq!(Page::Clipboard.name(), "clipboard");
        assert_eq!(Page::Languages.name(), "languages");
        assert_eq!(LANGUAGES.len(), 16);
    }
}

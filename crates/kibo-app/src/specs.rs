//! Key rows per page: letters (system layout), numbers/symbols, emoji and
//! clipboard history.

use kibo_core::history::summarize;
use kibo_core::keys::display_label;
use kibo_core::pages::SYMBOL_ROWS;
use kibo_core::translate::LANGUAGES;
use kibo_platform::inject::{ControlKey, Modifier};

use crate::app::{KeyKind, KeySpec, KeyboardApp};
use crate::emoji_ui::{self, EmojiAction};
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
const CTRL_LABEL: &str = "Ctrl";
const ALT_LABEL: &str = "Alt";
const SUPER_LABEL: &str = "Super";
const ESC_LABEL: &str = "Esc";

/// Page currently shown in the key area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Letters,
    Symbols,
    Emoji,
    Clipboard,
    Languages,
    Function,
    Edit,
}

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Page::Letters => "letters",
            Page::Symbols => "symbols",
            Page::Emoji => "emoji",
            Page::Clipboard => "clipboard",
            Page::Languages => "languages",
            Page::Function => "function",
            Page::Edit => "edit",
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

fn modifier_key(kind: Modifier, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Modifier(kind),
        label: label.to_string(),
    }
}

fn chord_key(mods: Vec<Modifier>, key: ControlKey, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Chord { mods, key },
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

/// Fixed number row (completion plan Phase 1): `1 2 3 4 5 6 7 8 9 0` in the
/// same order for Arabic and English. It never comes from the XKB layout,
/// because some `ara` variants yield Arabic-Indic digits (ADR-0015).
fn number_row() -> Vec<KeySpec> {
    "1234567890"
        .chars()
        .map(|ch| text_key(&ch.to_string()))
        .collect()
}

fn letters_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = st
        .layout
        .row_texts(st.shift_active())
        .into_iter()
        .map(|row| row.into_iter().map(|text| text_key(&text)).collect())
        .collect();
    if st.config.keyboard.number_row {
        rows.insert(0, number_row());
    }

    // Home row gets Shift on the left and Backspace on the right.
    let home = if st.config.keyboard.number_row { 3 } else { 2 };
    rows[home].insert(
        0,
        KeySpec {
            kind: KeyKind::Shift,
            label: st.strings.shift.to_string(),
        },
    );
    rows[home].push(control_key(ControlKey::Backspace, st.strings.backspace));
    // KBoard port Phase K0: Ctrl, Alt and Super move into the space row, and
    // the old modifier row is merged into the navigation row (Esc + controls),
    // so the letters page is one row shorter.
    let mut space_row = vec![
        modifier_key(Modifier::Ctrl, CTRL_LABEL),
        modifier_key(Modifier::Alt, ALT_LABEL),
        modifier_key(Modifier::Super, SUPER_LABEL),
    ];
    space_row.extend(bottom_row(st));
    rows.push(space_row);
    let mut nav_row = vec![control_key(ControlKey::Escape, ESC_LABEL)];
    nav_row.extend(control_row());
    rows.push(nav_row);
    rows
}

/// Function page: F1–F12 in two rows of six.
fn function_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let row1 = [
        ControlKey::F1,
        ControlKey::F2,
        ControlKey::F3,
        ControlKey::F4,
        ControlKey::F5,
        ControlKey::F6,
    ];
    let row2 = [
        ControlKey::F7,
        ControlKey::F8,
        ControlKey::F9,
        ControlKey::F10,
        ControlKey::F11,
        ControlKey::F12,
    ];
    let labels = [
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    ];
    let keys: Vec<KeySpec> = row1
        .into_iter()
        .chain(row2)
        .zip(labels)
        .map(|(key, label)| control_key(key, label))
        .collect();
    let mut rows: Vec<Vec<KeySpec>> = keys.chunks(6).map(|chunk| chunk.to_vec()).collect();
    rows.push(compact_bottom_row(st));
    rows
}

/// Text-editing panel (completion plan Phase 3): arrows, selection mode,
/// clipboard actions, history, word jumps and terminal mode. Pasting always
/// goes through `KeyKind::EditPaste` so forbidden digits are converted first.
fn edit_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let s = &st.strings;
    let arrow = |key: ControlKey, label: &str| {
        if st.edit_select_mode {
            chord_key(vec![Modifier::Shift], key, label)
        } else {
            control_key(key, label)
        }
    };
    let copy_mods = crate::edit::copy_modifiers(st.edit_terminal_mode);
    let select = KeySpec {
        kind: KeyKind::EditSelect,
        label: s.edit_select.to_string(),
    };
    let terminal = KeySpec {
        kind: KeyKind::EditTerminal,
        label: s.edit_terminal.to_string(),
    };
    vec![
        vec![
            chord_key(vec![Modifier::Ctrl], ControlKey::Left, "⇤"),
            arrow(ControlKey::Left, LEFT_LABEL),
            arrow(ControlKey::Right, RIGHT_LABEL),
            chord_key(vec![Modifier::Ctrl], ControlKey::Right, "⇥"),
            control_key(ControlKey::Home, HOME_LABEL),
            control_key(ControlKey::End, END_LABEL),
        ],
        vec![
            select,
            chord_key(vec![Modifier::Ctrl], ControlKey::KeyA, s.edit_all),
            chord_key(copy_mods.clone(), ControlKey::KeyC, s.edit_copy),
            chord_key(copy_mods, ControlKey::KeyX, s.edit_cut),
            KeySpec {
                kind: KeyKind::EditPaste,
                label: s.edit_paste.to_string(),
            },
            chord_key(vec![Modifier::Ctrl], ControlKey::KeyZ, s.edit_undo),
            chord_key(vec![Modifier::Ctrl], ControlKey::KeyY, s.edit_redo),
        ],
        vec![
            control_key(ControlKey::Backspace, s.backspace),
            control_key(ControlKey::Delete, DELETE_LABEL),
            arrow(ControlKey::Up, UP_LABEL),
            arrow(ControlKey::Down, DOWN_LABEL),
            terminal,
        ],
        vec![
            KeySpec {
                kind: KeyKind::Text(" ".into()),
                label: s.space.to_string(),
            },
            control_key(ControlKey::Enter, s.enter),
        ],
    ]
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

fn emoji_control(action: EmojiAction, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Emoji(action),
        label: label.to_string(),
    }
}

fn emoji_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let skin_label = if st.emoji_skin_tone == 0 {
        st.strings.emoji_skin.to_string()
    } else {
        format!(
            "{} {}",
            st.strings.emoji_skin,
            emoji_ui::skin_badge(st.emoji_skin_tone)
        )
    };
    let fav_label = if st.emoji_favorite_mode {
        format!("{}✓", st.strings.emoji_fav_mode)
    } else {
        st.strings.emoji_fav_mode.to_string()
    };
    let mut rows = vec![vec![
        emoji_control(EmojiAction::Top, st.strings.emoji_top),
        emoji_control(EmojiAction::Category, st.strings.emoji_category),
        emoji_control(EmojiAction::Favorites, "★"),
        emoji_control(EmojiAction::Recent, "🕘"),
        emoji_control(EmojiAction::Kaomoji, "ツ"),
        emoji_control(EmojiAction::Search, "🔍"),
        emoji_control(EmojiAction::Skin, &skin_label),
        emoji_control(EmojiAction::FavoriteMode, &fav_label),
    ]];
    for chunk in emoji_ui::page_items(st).chunks(8) {
        rows.push(
            chunk
                .iter()
                .map(|item| {
                    emoji_control(
                        EmojiAction::Pick {
                            glyph: item.base.clone(),
                            emoji: item.emoji,
                        },
                        &item.glyph,
                    )
                })
                .collect(),
        );
    }
    let mut bottom = vec![
        emoji_control(EmojiAction::Prev, "‹"),
        emoji_control(EmojiAction::Next, "›"),
    ];
    bottom.extend(compact_bottom_row(st));
    rows.push(bottom);
    rows
}

fn clipboard_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let texts = st.clip_store.visible_texts(usize::MAX);
    let filtered = kibo_core::clipboard_detect::filter_texts(&texts, st.clip_filter);
    let mut rows: Vec<Vec<KeySpec>> = Vec::new();
    if st.clip_store.paused {
        rows.push(vec![KeySpec {
            kind: KeyKind::ClipPausedBanner,
            label: st.strings.clip_paused_banner.to_string(),
        }]);
    }
    rows.extend(
        filtered
            .into_iter()
            .take(kibo_core::clipboard_store::DISPLAY_LIMIT)
            .map(|text| {
                let text = text.clone();
                let det = kibo_core::clipboard_detect::detect(&text);
                let mut label = if det.kind == kibo_core::clipboard_detect::ClipKind::Otp {
                    // KBoard-style OTP highlight: lock badge and grouped digits.
                    let code = det.digits.as_deref().unwrap_or(&text);
                    format!("🔑 {}", kibo_core::clipboard_detect::format_otp(code))
                } else {
                    let mut label = summarize(&text, CLIPBOARD_LABEL_CHARS);
                    if let Some(badge) = kibo_core::clipboard_detect::badge(&det) {
                        label = format!("{badge} {label}");
                    }
                    label
                };
                if st.clip_store.is_pinned(&text) {
                    label = format!("📌 {label}");
                }
                vec![KeySpec {
                    kind: KeyKind::Text(text.clone()),
                    label,
                }]
            }),
    );
    let pause_label = if st.clip_store.paused {
        st.strings.clip_resume
    } else {
        st.strings.clip_pause
    };
    rows.push(vec![
        KeySpec {
            kind: KeyKind::ClipPause,
            label: pause_label.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipClear,
            label: st.strings.clip_clear.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipManage,
            label: st.strings.clip_manage.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipFilter,
            label: format!("{}: {}", st.strings.clip_filter, st.clip_filter.name()),
        },
    ]);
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
        Page::Function => function_rows(st),
        Page::Edit => edit_rows(st),
    }
}

/// Effective long-press alternates for the active layout and config.
pub(crate) fn alternate_map(st: &KeyboardApp) -> kibo_core::alternates::AlternateMap {
    kibo_core::alternates::effective(
        st.layout.id().name.as_str(),
        st.config.keyboard.number_row,
        &st.config.keyboard.alternates,
    )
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
    fn number_row_is_the_fixed_latin_row() {
        let labels: Vec<String> = number_row().into_iter().map(|key| key.label).collect();
        assert_eq!(
            labels,
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
        );
        for key in number_row() {
            assert!(matches!(key.kind, KeyKind::Text(ref text) if text == &key.label));
            assert!(!kibo_core::digits::has_forbidden_digit(&key.label));
        }
    }

    #[test]
    fn page_names_are_stable() {
        assert_eq!(Page::Letters.name(), "letters");
        assert_eq!(Page::Symbols.name(), "symbols");
        assert_eq!(Page::Emoji.name(), "emoji");
        assert_eq!(Page::Clipboard.name(), "clipboard");
        assert_eq!(Page::Languages.name(), "languages");
        assert_eq!(Page::Function.name(), "function");
        assert_eq!(Page::Edit.name(), "edit");
        assert_eq!(LANGUAGES.len(), 16);
    }

    #[test]
    fn modifier_and_function_keys_have_expected_kinds() {
        let ctrl = modifier_key(Modifier::Ctrl, CTRL_LABEL);
        assert!(matches!(ctrl.kind, KeyKind::Modifier(Modifier::Ctrl)));
        assert_eq!(ctrl.label, "Ctrl");
        for (key, name) in [
            (ControlKey::Escape, "escape"),
            (ControlKey::F1, "f1"),
            (ControlKey::F12, "f12"),
        ] {
            assert_eq!(key.name(), name);
        }
    }
}

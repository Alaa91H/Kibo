//! Key rows per page: letters (system layout), numbers/symbols, emoji and
//! clipboard history.

use kibo_core::history::summarize;
use kibo_core::keys::display_label;
use kibo_core::pages::{PHONE_ROWS, SYMBOL_ROWS};
use kibo_platform::inject::{ControlKey, Modifier};

use crate::app::{KeyKind, KeySpec, KeyboardApp};
use crate::emoji_ui::{self, EmojiAction};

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
    Phone,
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
            Page::Phone => "phone",
        }
    }
}

/// Pages whose main typing bottom row switches to the compact row when
/// `keyboard.language_beside_space` is on. Utility pages (emoji, clipboard,
/// function, edit, phone) keep their own tailored rows and the toolbar
/// language chip.
pub(crate) fn uses_compact_bottom_row(page: Page, language_beside_space: bool) -> bool {
    language_beside_space && matches!(page, Page::Letters | Page::Symbols)
}

/// Visibility of the toolbar language chip: it is hidden only on pages where
/// the bottom-row language key replaces it.
pub(crate) fn shows_toolbar_language_key(page: Page, language_beside_space: bool) -> bool {
    !uses_compact_bottom_row(page, language_beside_space)
}

/// Style the digits of a key label/text: Arabic-Indic only for pure digit
/// keys while the Arabic digit style is active for an Arabic-script layout;
/// mixed text keeps Latin digits so the label matches what the key types.
fn styled_key(arabic_digits: bool, text: &str) -> KeySpec {
    let arabic = arabic_digits && kibo_core::digits::is_digit_text(text);
    let text = kibo_core::digits::styled_digits(text, arabic);
    KeySpec {
        kind: KeyKind::Text(text.clone()),
        label: display_label(&text),
    }
}

fn text_key(st: &KeyboardApp, text: &str) -> KeySpec {
    styled_key(st.digits_are_arabic(), text)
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

/// Optional row on the letters and symbols pages when `keyboard.extra_keys` is on:
/// Super and the four arrow keys. Off by default, so the main page stays a
/// clean Gboard-style layout; the same keys stay reachable from the Fn page
/// (Super, arrows) and the Edit page (arrows) through the top bar.
fn extra_keys_row() -> Vec<KeySpec> {
    vec![
        modifier_key(Modifier::Super, SUPER_LABEL),
        control_key(ControlKey::Left, LEFT_LABEL),
        control_key(ControlKey::Down, DOWN_LABEL),
        control_key(ControlKey::Up, UP_LABEL),
        control_key(ControlKey::Right, RIGHT_LABEL),
    ]
}

/// Special keys on the Fn page: navigation keys, modifiers and arrows. These
/// are the keys removed from the letters page, reachable from the top bar.
fn fn_special_rows() -> Vec<Vec<KeySpec>> {
    vec![
        vec![
            control_key(ControlKey::Escape, ESC_LABEL),
            control_key(ControlKey::Tab, TAB_LABEL),
            control_key(ControlKey::Delete, DELETE_LABEL),
            control_key(ControlKey::Home, HOME_LABEL),
            control_key(ControlKey::End, END_LABEL),
            control_key(ControlKey::PageUp, PAGE_UP_LABEL),
            control_key(ControlKey::PageDown, PAGE_DOWN_LABEL),
            KeySpec {
                kind: KeyKind::Voice,
                label: "🎤".into(),
            },
        ],
        vec![
            modifier_key(Modifier::Ctrl, CTRL_LABEL),
            modifier_key(Modifier::Alt, ALT_LABEL),
            modifier_key(Modifier::Super, SUPER_LABEL),
            control_key(ControlKey::Left, LEFT_LABEL),
            control_key(ControlKey::Down, DOWN_LABEL),
            control_key(ControlKey::Up, UP_LABEL),
            control_key(ControlKey::Right, RIGHT_LABEL),
        ],
    ]
}

/// Inputs for building the shared letters/symbols bottom row.
struct BottomRowInput<'a> {
    arabic_script: bool,
    digits_arabic: bool,
    space_label: &'a str,
    enter_label: &'a str,
    compact: bool,
    symbols_page: bool,
    language_label: &'a str,
}

/// Bottom row shared by the letters and symbols pages. Off: punctuation,
/// wide space, period, Enter. On (`keyboard.language_beside_space`): a
/// compact equal-width row of eight keys with extra punctuation and the
/// language-switch key directly beside Space (comma, question, language,
/// space, period, two punctuation keys, Enter from left to right).
fn bottom_row(st: &KeyboardApp, language_label: &str) -> Vec<KeySpec> {
    bottom_row_specs(BottomRowInput {
        arabic_script: st.layout.id().is_arabic_script(),
        digits_arabic: st.digits_are_arabic(),
        space_label: st.strings.space,
        enter_label: st.strings.enter,
        compact: uses_compact_bottom_row(st.page, st.config.keyboard.language_beside_space),
        symbols_page: st.page == Page::Symbols,
        language_label,
    })
}

fn bottom_row_specs(input: BottomRowInput<'_>) -> Vec<KeySpec> {
    let BottomRowInput {
        arabic_script,
        digits_arabic,
        space_label,
        enter_label,
        compact,
        symbols_page,
        language_label,
    } = input;
    let (comma, question, semicolon) = if arabic_script {
        ("،", "؟", "؛")
    } else {
        (",", "?", ";")
    };
    // The symbols grid already has `!` and `;`/`؛` but lacks `~` and `|`;
    // the symbols page swaps the two extra punctuation slots so the compact
    // row never repeats a key visible in the grid directly above it.
    let (first_extra, second_extra) = if symbols_page {
        ("~", "|")
    } else {
        ("!", semicolon)
    };
    let space = KeySpec {
        kind: KeyKind::Text(" ".into()),
        label: space_label.to_string(),
    };
    let keys = if compact {
        vec![
            styled_key(digits_arabic, comma),
            styled_key(digits_arabic, question),
            KeySpec {
                kind: KeyKind::SwitchLayout,
                label: language_label.to_string(),
            },
            space,
            styled_key(digits_arabic, "."),
            styled_key(digits_arabic, first_extra),
            styled_key(digits_arabic, second_extra),
            control_key(ControlKey::Enter, enter_label),
        ]
    } else {
        vec![
            styled_key(digits_arabic, comma),
            space,
            styled_key(digits_arabic, "."),
            control_key(ControlKey::Enter, enter_label),
        ]
    };
    if compact {
        debug_assert_eq!(keys.len(), crate::compact_row::KEY_COUNT);
    }
    keys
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

/// Optional key under Enter: sends Shift+Enter to insert a new line.
fn newline_row(st: &KeyboardApp) -> Vec<KeySpec> {
    vec![KeySpec {
        kind: KeyKind::NewLine,
        label: st.strings.newline_key.to_string(),
    }]
}

/// Number row `1 2 3 4 5 6 7 8 9 0`; it never comes from the XKB layout.
/// Latin digits by default, Arabic-Indic digits when that style is active.
fn number_row_for(arabic_digits: bool) -> Vec<KeySpec> {
    "1234567890"
        .chars()
        .map(|ch| styled_key(arabic_digits, &ch.to_string()))
        .collect()
}

fn number_row(st: &KeyboardApp) -> Vec<KeySpec> {
    number_row_for(st.digits_are_arabic())
}

/// One key from a custom JSON layout (`keyboard.layout_file`, KBoard K3).
fn custom_key(st: &KeyboardApp, label: String, text: String) -> KeySpec {
    // Only pure digit keys follow the Arabic digit style; mixed strings such
    // as "F1" stay Latin, matching `key_text_for_injection`.
    let arabic = st.digits_are_arabic() && kibo_core::digits::is_digit_text(&text);
    let text = kibo_core::digits::styled_digits(&text, arabic);
    let label = if label.is_empty() {
        kibo_core::keys::display_label(&text)
    } else {
        let label_arabic = arabic && kibo_core::digits::is_digit_text(&label);
        kibo_core::digits::styled_digits(&label, label_arabic)
    };
    KeySpec {
        kind: KeyKind::Text(text),
        label,
    }
}

fn letters_rows(st: &KeyboardApp, language_label: &str) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = if let Some(custom) = &st.custom_layout {
        kibo_core::layout_json::key_rows(custom, st.shift_active())
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(label, text)| custom_key(st, label, text))
                    .collect()
            })
            .collect()
    } else {
        st.layout
            .row_texts(st.shift_active())
            .into_iter()
            .map(|row| row.into_iter().map(|text| text_key(st, &text)).collect())
            .collect()
    };
    if st.config.keyboard.number_row {
        rows.insert(0, number_row(st));
    }
    if rows.is_empty() {
        rows.push(Vec::new());
    }

    // Gboard-style layout: Shift on the left and Backspace on the right of
    // the last letter row, then one bottom row (punctuation, wide space,
    // period, Enter). No modifier row and no navigation row: Ctrl, Alt, Super,
    // Esc, Tab, Delete, Home/End, PageUp/PageDown and the arrows live on the
    // Fn page (top bar shortcut), the arrows also on the Edit page.
    let home = rows.len() - 1;
    rows[home].insert(
        0,
        KeySpec {
            kind: KeyKind::Shift,
            label: st.strings.shift.to_string(),
        },
    );
    rows[home].push(control_key(ControlKey::Backspace, st.strings.backspace));
    // Optional: keep Super and the arrows on the main page (customization).
    if st.config.keyboard.extra_keys {
        rows.push(extra_keys_row());
    }
    rows.push(bottom_row(st, language_label));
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
    rows.extend(fn_special_rows());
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

fn symbols_rows(st: &KeyboardApp, language_label: &str) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = SYMBOL_ROWS
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let mut keys: Vec<KeySpec> = row.iter().map(|text| text_key(st, text)).collect();
            // Only the last symbol row ends with Backspace, like the letter rows.
            if index + 1 == SYMBOL_ROWS.len() {
                keys.push(control_key(ControlKey::Backspace, st.strings.backspace));
            }
            keys
        })
        .collect();
    // Optional: the same permanent Super/arrow row as on the letters page.
    if st.config.keyboard.extra_keys {
        rows.push(extra_keys_row());
    }
    rows.push(bottom_row(st, language_label));
    rows
}

/// Phone dial pad page (KBoard port K3): digits, `*`, `#`, plus, erase and a
/// compact bottom row. Every key is a normal text/control key, so the fixed
/// Latin digits rule applies through `text_key`.
fn phone_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let mut rows: Vec<Vec<KeySpec>> = PHONE_ROWS
        .iter()
        .map(|row| row.iter().map(|text| text_key(st, text)).collect())
        .collect();
    let s = &st.strings;
    rows.push(vec![
        text_key(st, "+"),
        control_key(ControlKey::Backspace, s.backspace),
        KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: s.space.to_string(),
        },
        control_key(ControlKey::Enter, s.enter),
    ]);
    rows
}

fn emoji_control(action: EmojiAction, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Emoji(action),
        label: label.to_string(),
    }
}

fn emoji_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    // Gboard-style icon tabs: Recent, the nine Unicode categories in order
    // (their emoji icon comes from the data file), then Search, Favorites,
    // global skin tone and favorite mode. Every tab is an emoji glyph; the
    // grid below holds emoji only (no kaomoji or text symbols).
    let mut tabs = vec![emoji_control(EmojiAction::Recent, "🕘")];
    for group in kibo_core::emoji::groups() {
        tabs.push(emoji_control(EmojiAction::Group(group.0.clone()), &group.2));
    }
    tabs.push(emoji_control(EmojiAction::Search, "🔎"));
    tabs.push(emoji_control(EmojiAction::Favorites, "❤️"));
    let skin_icon = if st.emoji_skin_tone == 0 {
        "✋".to_string()
    } else {
        format!("✋{}", emoji_ui::skin_badge(st.emoji_skin_tone))
    };
    tabs.push(emoji_control(EmojiAction::Skin, &skin_icon));
    tabs.push(emoji_control(EmojiAction::FavoriteMode, "⭐"));
    let mut rows = vec![tabs];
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

/// Localized name of the active clipboard filter (the log keeps `name()`).
fn clip_filter_label(st: &KeyboardApp) -> &'static str {
    match st.clip_filter {
        kibo_core::clipboard_detect::ClipFilter::All => st.strings.clip_filter_all,
        kibo_core::clipboard_detect::ClipFilter::Text => st.strings.clip_filter_text,
        kibo_core::clipboard_detect::ClipFilter::Links => st.strings.clip_filter_links,
        kibo_core::clipboard_detect::ClipFilter::Otp => st.strings.clip_filter_otp,
    }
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
                    // Link entries show a readable host/path card when the
                    // URL has one (`clipboard_detect::link_card`); other text
                    // keeps the plain summary.
                    let summary = if det.kind == kibo_core::clipboard_detect::ClipKind::Link {
                        match kibo_core::clipboard_detect::link_card(&text) {
                            Some((host, path)) => {
                                summarize(&format!("{host}{path}"), CLIPBOARD_LABEL_CHARS)
                            }
                            None => summarize(&text, CLIPBOARD_LABEL_CHARS),
                        }
                    } else {
                        summarize(&text, CLIPBOARD_LABEL_CHARS)
                    };
                    let mut label = summary;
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
            label: format!("{}: {}", st.strings.clip_filter, clip_filter_label(st)),
        },
    ]);
    rows.push(compact_bottom_row(st));
    rows
}

/// Languages per page of the translation picker (six rows of four keys).
pub(crate) const LANGUAGE_PAGE_SIZE: usize = 24;

/// All translation-picker entries in display order: `Auto` first in source
/// mode (TL-09), then favorite languages, then the remaining languages.
fn language_picker_items(st: &KeyboardApp) -> Vec<(KeyKind, String)> {
    let mut items = Vec::new();
    if st.language_pick_source {
        items.push((KeyKind::LanguageAuto, st.strings.language_auto.to_string()));
    }
    // Language favorites come first (KBoard K9): `kibo translate --favorite`
    // toggles them in languages.json; the rest keep the fixed order.
    let favorites = kibo_core::translate_ext::LanguageFavorites::load();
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
fn picker_page_range(items: usize, page: usize) -> (usize, usize) {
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
fn language_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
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

/// Key rows for the page currently selected in `st`, using a language badge
/// already computed by the caller (the rebuild path formats the badge once
/// and reuses it for the toolbar chip). When the new-line key option is on, a
/// dedicated row under Enter is added to every page that has an Enter key.
pub(crate) fn key_specs_for_with_label(
    st: &KeyboardApp,
    language_label: &str,
) -> Vec<Vec<KeySpec>> {
    let mut rows = match st.page {
        Page::Letters => letters_rows(st, language_label),
        Page::Symbols => symbols_rows(st, language_label),
        Page::Emoji => emoji_rows(st),
        Page::Clipboard => clipboard_rows(st),
        Page::Languages => language_rows(st),
        Page::Function => function_rows(st),
        Page::Edit => edit_rows(st),
        Page::Phone => phone_rows(st),
    };
    if should_add_newline_row(&rows, st.config.keyboard.newline_key) {
        rows.push(newline_row(st));
    }
    rows
}

/// True when the new-line option is on and the last row holds an Enter key
/// (letters, symbols and the compact bottom row all end in Enter).
fn should_add_newline_row(rows: &[Vec<KeySpec>], newline_key: bool) -> bool {
    newline_key
        && rows.last().is_some_and(|row| {
            row.iter()
                .any(|key| matches!(key.kind, KeyKind::Control(ControlKey::Enter)))
        })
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
    fn styled_key_uses_latin_digits_by_default_and_arabic_when_selected() {
        let key = styled_key(false, "١٢٣");
        assert!(matches!(&key.kind, KeyKind::Text(text) if text == "123"));
        assert_eq!(key.label, "123");
        let extended = styled_key(false, "۴۵۶");
        assert!(matches!(&extended.kind, KeyKind::Text(text) if text == "456"));
        assert_eq!(extended.label, "456");
        let arabic = styled_key(true, "123");
        assert!(matches!(&arabic.kind, KeyKind::Text(text) if text == "١٢٣"));
        assert_eq!(arabic.label, "١٢٣");
        let plain = styled_key(true, "مرحبا");
        assert_eq!(plain.label, "مرحبا");
    }

    #[test]
    fn number_row_is_latin_by_default_and_arabic_when_selected() {
        let labels: Vec<String> = number_row_for(false)
            .into_iter()
            .map(|key| key.label)
            .collect();
        assert_eq!(
            labels,
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
        );
        for key in number_row_for(false) {
            assert!(matches!(key.kind, KeyKind::Text(ref text) if text == &key.label));
            assert!(!kibo_core::digits::has_forbidden_digit(&key.label));
        }
        let arabic: Vec<String> = number_row_for(true)
            .into_iter()
            .map(|key| key.label)
            .collect();
        assert_eq!(arabic.join(""), "١٢٣٤٥٦٧٨٩٠");
        assert!(
            arabic
                .iter()
                .all(|label| kibo_core::digits::is_digit_text(label))
        );
    }

    #[test]
    fn compact_row_policy_covers_only_letters_and_symbols() {
        for page in [Page::Letters, Page::Symbols] {
            assert!(uses_compact_bottom_row(page, true), "{page:?}");
            assert!(!shows_toolbar_language_key(page, true), "{page:?}");
            assert!(!uses_compact_bottom_row(page, false), "{page:?}");
            assert!(shows_toolbar_language_key(page, false), "{page:?}");
        }
        for page in [
            Page::Emoji,
            Page::Clipboard,
            Page::Languages,
            Page::Function,
            Page::Edit,
            Page::Phone,
        ] {
            assert!(!uses_compact_bottom_row(page, true), "{page:?}");
            assert!(shows_toolbar_language_key(page, true), "{page:?}");
            assert!(!uses_compact_bottom_row(page, false), "{page:?}");
            assert!(shows_toolbar_language_key(page, false), "{page:?}");
        }
    }

    #[test]
    fn compact_bottom_row_puts_language_beside_space_with_extra_punctuation() {
        let off = bottom_row_specs(BottomRowInput {
            arabic_script: false,
            digits_arabic: false,
            space_label: "Space",
            enter_label: "Enter",
            compact: false,
            symbols_page: false,
            language_label: "EN ⇄",
        });
        let labels: Vec<&str> = off.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, [",", "Space", ".", "Enter"]);
        let on_arabic = bottom_row_specs(BottomRowInput {
            arabic_script: true,
            digits_arabic: false,
            space_label: "مسافة",
            enter_label: "إنتر",
            compact: true,
            symbols_page: false,
            language_label: "AR ⇄",
        });
        assert_eq!(on_arabic.len(), crate::compact_row::KEY_COUNT);
        let labels: Vec<&str> = on_arabic.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, ["،", "؟", "AR ⇄", "مسافة", ".", "!", "؛", "إنتر"]);
        assert!(matches!(on_arabic[2].kind, KeyKind::SwitchLayout));
        assert!(matches!(&on_arabic[3].kind, KeyKind::Text(text) if text == " "));
        assert!(matches!(&on_arabic[1].kind, KeyKind::Text(text) if text == "؟"));
        assert!(matches!(&on_arabic[5].kind, KeyKind::Text(text) if text == "!"));
        assert!(matches!(&on_arabic[6].kind, KeyKind::Text(text) if text == "؛"));
        assert!(matches!(
            on_arabic[7].kind,
            KeyKind::Control(ControlKey::Enter)
        ));
        let on_latin = bottom_row_specs(BottomRowInput {
            arabic_script: false,
            digits_arabic: true,
            space_label: "Space",
            enter_label: "Enter",
            compact: true,
            symbols_page: false,
            language_label: "EN ⇄",
        });
        let labels: Vec<&str> = on_latin.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, [",", "?", "EN ⇄", "Space", ".", "!", ";", "Enter"]);
        let custom = bottom_row_specs(BottomRowInput {
            arabic_script: false,
            digits_arabic: false,
            space_label: "Space",
            enter_label: "Enter",
            compact: true,
            symbols_page: false,
            language_label: "Custom",
        });
        assert!(matches!(custom[2].kind, KeyKind::SwitchLayout));
        assert_eq!(custom[2].label, "Custom");
    }

    #[test]
    fn compact_symbols_row_adds_only_punctuation_missing_from_the_grid() {
        let grid: Vec<&str> = kibo_core::pages::SYMBOL_ROWS
            .iter()
            .flat_map(|row| row.iter().copied())
            .collect();
        let arabic = bottom_row_specs(BottomRowInput {
            arabic_script: true,
            digits_arabic: false,
            space_label: "مسافة",
            enter_label: "إنتر",
            compact: true,
            symbols_page: true,
            language_label: "AR ⇄",
        });
        let labels: Vec<&str> = arabic.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, ["،", "؟", "AR ⇄", "مسافة", ".", "~", "|", "إنتر"]);
        let latin = bottom_row_specs(BottomRowInput {
            arabic_script: false,
            digits_arabic: false,
            space_label: "Space",
            enter_label: "Enter",
            compact: true,
            symbols_page: true,
            language_label: "EN ⇄",
        });
        let labels: Vec<&str> = latin.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, [",", "?", "EN ⇄", "Space", ".", "~", "|", "Enter"]);
        for label in ["،", "؟", ".", "~", "|", ",", "?"] {
            assert!(!grid.contains(&label), "symbols grid already has {label:?}");
        }
        assert!(grid.contains(&"!") && grid.contains(&";"));
    }

    #[test]
    fn newline_row_follows_compact_enter_row_when_enabled() {
        let compact = bottom_row_specs(BottomRowInput {
            arabic_script: true,
            digits_arabic: false,
            space_label: "مسافة",
            enter_label: "إنتر",
            compact: true,
            symbols_page: false,
            language_label: "AR ⇄",
        });
        let rows = vec![compact];
        assert!(should_add_newline_row(&rows, true));
        assert!(!should_add_newline_row(&rows, false));
        let no_enter = vec![vec![KeySpec {
            kind: KeyKind::Text("a".into()),
            label: "a".into(),
        }]];
        assert!(!should_add_newline_row(&no_enter, true));
        let empty: Vec<Vec<KeySpec>> = Vec::new();
        assert!(!should_add_newline_row(&empty, true));
    }

    #[test]
    fn newline_row_holds_one_new_line_key() {
        let row = [KeySpec {
            kind: KeyKind::NewLine,
            label: "New line".into(),
        }];
        assert!(matches!(row[0].kind, KeyKind::NewLine));
        assert_eq!(row[0].label, "New line");
    }

    #[test]
    fn picker_pagination_covers_75_and_76_languages() {
        assert_eq!(LANGUAGE_PAGE_SIZE, 24);
        assert_eq!(picker_page_count(0), 1);
        assert_eq!(picker_page_count(24), 1);
        assert_eq!(picker_page_count(75), 4);
        assert_eq!(picker_page_count(76), 4);
        assert_eq!(picker_page_range(75, 0), (0, 24));
        assert_eq!(picker_page_range(75, 1), (24, 48));
        assert_eq!(picker_page_range(75, 2), (48, 72));
        assert_eq!(picker_page_range(75, 3), (72, 75));
        assert_eq!(picker_page_range(75, 99), (72, 75));
        assert_eq!(picker_page_range(76, 3), (72, 76));
        assert_eq!(picker_page_range(0, 0), (0, 0));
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
        assert_eq!(Page::Phone.name(), "phone");
        assert_eq!(kibo_core::translate::LANGUAGES.len(), 75);
    }

    #[test]
    fn extra_keys_row_holds_super_and_the_arrows_only() {
        let row = extra_keys_row();
        let labels: Vec<&str> = row.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels, vec!["Super", "←", "↓", "↑", "→"]);
        assert!(matches!(row[0].kind, KeyKind::Modifier(Modifier::Super)));
        assert!(matches!(row[1].kind, KeyKind::Control(ControlKey::Left)));
        assert!(matches!(row[4].kind, KeyKind::Control(ControlKey::Right)));
    }

    #[test]
    fn fn_page_keeps_the_removed_letters_page_keys_reachable() {
        let labels: Vec<String> = fn_special_rows()
            .iter()
            .flatten()
            .map(|key| key.label.clone())
            .collect();
        for expected in [
            "Esc", "⇥", "⌦", "Home", "End", "PgUp", "PgDn", "Ctrl", "Alt", "Super", "←", "↓", "↑",
            "→",
        ] {
            assert!(labels.iter().any(|label| label == expected), "{expected}");
        }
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

use super::*;

/// Style the digits of a key label/text: Arabic-Indic only for pure digit
/// keys while the Arabic digit style is active for an Arabic-script layout;
/// mixed text keeps Latin digits so the label matches what the key types.
pub(crate) fn styled_key(arabic_digits: bool, text: &str) -> KeySpec {
    let arabic = arabic_digits && domain::digits::is_digit_text(text);
    let text = domain::digits::styled_digits(text, arabic);
    KeySpec {
        kind: KeyKind::Text(text.clone()),
        label: display_label(&text),
    }
}

pub(crate) fn text_key(st: &KeyboardApp, text: &str) -> KeySpec {
    styled_key(st.digits_are_arabic(), text)
}

pub(crate) fn control_key(kind: ControlKey, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Control(kind),
        label: label.to_string(),
    }
}

pub(crate) fn modifier_key(kind: Modifier, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Modifier(kind),
        label: label.to_string(),
    }
}

pub(crate) fn chord_key(mods: Vec<Modifier>, key: ControlKey, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Chord { mods, key },
        label: label.to_string(),
    }
}

/// Optional row on the letters and symbols pages when `keyboard.extra_keys` is on:
/// Super and the four arrow keys. Off by default, so the main page stays a
/// clean Gboard-style layout; the same keys stay reachable from the Fn page
/// (Super, arrows) and the Edit page (arrows) through the top bar.
pub(crate) fn extra_keys_row() -> Vec<KeySpec> {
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
pub(crate) fn fn_special_rows() -> Vec<Vec<KeySpec>> {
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
pub(crate) struct BottomRowInput<'a> {
    pub(crate) arabic_script: bool,
    pub(crate) digits_arabic: bool,
    pub(crate) space_label: &'a str,
    pub(crate) enter_label: &'a str,
}

/// Native language name shown inside the Space bar, like Gboard's
/// "Deutsch" / "العربية" space label.
pub(crate) fn space_language_label(st: &KeyboardApp) -> String {
    match st.layout.id().input_code() {
        "ara" => "العربية".to_string(),
        "de" => "Deutsch".to_string(),
        "us" | "gb" => "English".to_string(),
        other => {
            let name = st.layout_name.trim();
            if name.is_empty() {
                other.to_string()
            } else {
                name.to_string()
            }
        }
    }
}

/// Letters label on the symbols pages: Arabic "أ ب ج" or Latin "abc".
pub(crate) fn letters_toggle_label(arabic_script: bool) -> &'static str {
    if arabic_script { "أ ب ج" } else { "abc" }
}

fn emoji_comma_key(arabic_script: bool, digits_arabic: bool) -> KeySpec {
    let comma = if arabic_script { "،" } else { "," };
    let mut key = styled_key(digits_arabic, comma);
    key.label = format!("☺\n{comma}");
    key
}

/// Gboard-style letters bottom row: ?123, emoji/comma, globe, wide Space,
/// period, Enter. Every key stays on one compact row.
pub(crate) fn bottom_row(st: &KeyboardApp) -> Vec<KeySpec> {
    let space_label = space_language_label(st);
    let arabic_script = st.layout.id().is_arabic_script();
    let mut keys = bottom_row_specs(BottomRowInput {
        arabic_script,
        digits_arabic: st.digits_are_arabic(),
        space_label: &space_label,
        enter_label: st.strings.enter,
    });
    // Arabic-script keyboards get a dedicated writing-style key beside Enter:
    // it opens the floating list of every writing style. Other layouts keep
    // the exact six-key bottom row and reach the list from the toolbar.
    if arabic_script {
        let style = st.config.keyboard.arabic_style.as_str();
        let key = KeySpec {
            kind: KeyKind::ArabicStyle,
            label: domain::arabic_styles::style_badge(style).to_string(),
        };
        let enter = keys.pop();
        keys.push(key);
        if let Some(enter) = enter {
            keys.push(enter);
        }
    }
    keys
}

pub(crate) fn bottom_row_specs(input: BottomRowInput<'_>) -> Vec<KeySpec> {
    let BottomRowInput {
        arabic_script,
        digits_arabic,
        space_label,
        enter_label,
    } = input;
    vec![
        KeySpec {
            kind: KeyKind::SymbolsPage(0),
            label: "?123".into(),
        },
        emoji_comma_key(arabic_script, digits_arabic),
        KeySpec {
            kind: KeyKind::SwitchLayout,
            label: "🌐".into(),
        },
        KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: space_label.to_string(),
        },
        tashkeel_dot_key(arabic_script, digits_arabic),
        control_key(ControlKey::Enter, enter_label),
    ]
}

/// The period key: on Arabic keyboards the right-hand dot key opens the
/// diacritics (tashkeel) list on long-press and shows the shadda mark above
/// the dot, like the reference keyboard; other layouts keep a plain dot.
fn tashkeel_dot_key(arabic_script: bool, digits_arabic: bool) -> KeySpec {
    let mut key = styled_key(digits_arabic, ".");
    if arabic_script {
        let dot = if digits_arabic { "\u{0660}" } else { "." };
        key.label = format!("\u{0651}\n{dot}");
    }
    key
}

/// Bottom row for the two Gboard-style symbols pages. Page 1 keeps the
/// emoji/comma and period keys; page 2 swaps them for « and ».
pub(crate) fn symbols_bottom_row(st: &KeyboardApp, page: usize) -> Vec<KeySpec> {
    let arabic_script = st.layout.id().is_arabic_script();
    let digits_arabic = st.digits_are_arabic();
    let space_label = space_language_label(st);
    let mut keys = vec![KeySpec {
        kind: KeyKind::LettersPage,
        label: letters_toggle_label(arabic_script).into(),
    }];
    let page_key = KeySpec {
        kind: KeyKind::SymbolsPage(1),
        label: "12\n34".into(),
    };
    if page == 0 {
        keys.push(emoji_comma_key(arabic_script, digits_arabic));
        keys.push(page_key);
        keys.push(KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: space_label,
        });
        keys.push(tashkeel_dot_key(arabic_script, digits_arabic));
    } else {
        keys.push(styled_key(digits_arabic, "«"));
        keys.push(page_key);
        keys.push(KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: space_label,
        });
        keys.push(styled_key(digits_arabic, "»"));
    }
    keys.push(control_key(ControlKey::Enter, st.strings.enter));
    keys
}

/// Space, Backspace and Enter bottom row for the emoji, clipboard, function,
/// edit and other utility pages.
pub(crate) fn utility_bottom_row(st: &KeyboardApp) -> Vec<KeySpec> {
    vec![
        KeySpec {
            kind: KeyKind::Text(" ".into()),
            label: st.strings.space.to_string(),
        },
        control_key(ControlKey::Backspace, st.strings.backspace),
        control_key(ControlKey::Enter, st.strings.enter),
    ]
}

/// Keep Shift on the left and Backspace/Enter on the right in every row,
/// whatever the layout or reading direction. Rows are rendered left-to-right
/// even in the RTL interface, so this fixes their physical side.
pub(crate) fn normalize_key_positions(rows: &mut [Vec<KeySpec>]) {
    for row in rows.iter_mut() {
        if let Some(index) = row
            .iter()
            .position(|key| matches!(key.kind, KeyKind::Shift))
        {
            let shift = row.remove(index);
            row.insert(0, shift);
        }
        for control in [ControlKey::Backspace, ControlKey::Enter] {
            if let Some(index) = row
                .iter()
                .position(|key| matches!(key.kind, KeyKind::Control(kind) if kind == control))
            {
                let key = row.remove(index);
                row.push(key);
            }
        }
    }
}

/// Insert the optional new-line key directly to the left of Enter in the same
/// row. Enter stays the rightmost key.
pub(crate) fn insert_newline_key(rows: &mut [Vec<KeySpec>], _label: &str) {
    // A compact return symbol replaces the wide localized wording so the key
    // stays one key wide; the tooltip keeps the localized explanation.
    let spec = KeySpec {
        kind: KeyKind::NewLine,
        label: "↵".to_string(),
    };
    for row in rows.iter_mut() {
        if let Some(index) = row
            .iter()
            .position(|key| matches!(key.kind, KeyKind::Control(ControlKey::Enter)))
        {
            row.insert(index, spec);
            return;
        }
    }
}

/// Number row `1 2 3 4 5 6 7 8 9 0`; it never comes from the XKB layout.
/// Latin digits by default, Arabic-Indic digits when that style is active.
pub(crate) fn number_row_for(arabic_digits: bool) -> Vec<KeySpec> {
    "1234567890"
        .chars()
        .map(|ch| styled_key(arabic_digits, &ch.to_string()))
        .collect()
}

pub(crate) fn number_row(st: &KeyboardApp) -> Vec<KeySpec> {
    number_row_for(st.digits_are_arabic())
}

/// One key from a custom JSON layout (`keyboard.layout_file`, KBoard K3).
pub(crate) fn custom_key(st: &KeyboardApp, label: String, text: String) -> KeySpec {
    // Only pure digit keys follow the Arabic digit style; mixed strings such
    // as "F1" stay Latin, matching `key_text_for_injection`.
    let arabic = st.digits_are_arabic() && domain::digits::is_digit_text(&text);
    let text = domain::digits::styled_digits(&text, arabic);
    let label = if label.is_empty() {
        domain::keys::display_label(&text)
    } else {
        let label_arabic = arabic && domain::digits::is_digit_text(&label);
        domain::digits::styled_digits(&label, label_arabic)
    };
    KeySpec {
        kind: KeyKind::Text(text),
        label,
    }
}

pub(crate) fn letters_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let custom = st.custom_layout.is_some();
    let gboard = if custom {
        None
    } else {
        gboard_letter_texts(st)
    };
    let mut rows: Vec<Vec<KeySpec>> = if let Some(custom) = &st.custom_layout {
        domain::layout_json::key_rows(custom, st.shift_active())
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(label, text)| custom_key(st, label, text))
                    .collect()
            })
            .collect()
    } else if let Some(texts) = gboard {
        texts
            .into_iter()
            .map(|row| row.into_iter().map(|text| text_key(st, &text)).collect())
            .collect()
    } else {
        let mut texts = st.layout.row_texts(st.shift_active());
        if !st.shift_active() {
            let alternates = alternate_map(st);
            domain::alternates::merge_similar_rows(&mut texts, &alternates);
        }
        texts
            .into_iter()
            .map(|row| row.into_iter().map(|text| text_key(st, &text)).collect())
            .collect()
    };
    // Gboard always shows the 1-0 number row above the letters.
    if !custom || st.config.keyboard.number_row {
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
    // Shift is only shown when the base letters have letter case or a custom
    // layout defines genuinely different shifted keys. Arabic, Hebrew, CJK,
    // Indic, Thai and other unicameral scripts keep the row without an
    // inactive Shift key even when their XKB shift table holds symbols or
    // diacritics.
    let has_shift = letters_have_case(st);
    if has_shift {
        rows[home].insert(
            0,
            KeySpec {
                kind: KeyKind::Shift,
                label: st.strings.shift.to_string(),
            },
        );
    }
    rows[home].push(control_key(ControlKey::Backspace, st.strings.backspace));
    // Optional: keep Super and the arrows on the main page (customization).
    if st.config.keyboard.extra_keys {
        rows.push(extra_keys_row());
    }
    rows.push(bottom_row(st));
    rows
}

/// True when the letter keys of the active layout include cased letters
/// (Latin, Greek, Cyrillic, Armenian, ...), or a custom layout defines a
/// shifted key that differs from its base key.
fn letters_have_case(st: &KeyboardApp) -> bool {
    if let Some(custom) = &st.custom_layout {
        let base = domain::layout_json::key_rows(custom, false);
        let shifted = domain::layout_json::key_rows(custom, true);
        let base_cased = base
            .iter()
            .flatten()
            .any(|(_, text)| texts_have_case_one(text));
        let shifted_differs = base
            .iter()
            .zip(shifted.iter())
            .any(|(base_row, shift_row)| {
                base_row
                    .iter()
                    .zip(shift_row.iter())
                    .any(|((_, base), (_, shift))| base != shift)
            });
        return base_cased || shifted_differs;
    }
    // The Gboard overrides replace the rows shown for the built-in layouts,
    // so inspect those rows when present.
    if let Some(texts) = gboard_letter_texts(st) {
        return texts_have_case(&texts);
    }
    texts_have_case(&st.layout.row_texts(false))
}

fn texts_have_case_one(text: &str) -> bool {
    text.chars()
        .any(|ch| ch.is_lowercase() || ch.is_uppercase())
}

pub(crate) fn texts_have_case(rows: &[Vec<String>]) -> bool {
    rows.iter().flatten().any(|text| texts_have_case_one(text))
}

/// Function page: F1–F12 in two rows of six.
pub(crate) fn function_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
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
    rows.push(utility_bottom_row(st));
    rows
}

/// Text-editing page in the Gboard layout: one tall Left arrow, the Up /
/// Select / Down column, one tall Right arrow and the All / Copy / Paste
/// column, then a bottom row Home / End / Backspace. The desktop keyboard
/// mounts these eleven keys in a spanning grid (see `rows::build`).
pub(crate) fn edit_grid_keys(st: &KeyboardApp) -> Vec<KeySpec> {
    let s = &st.strings;
    let arrow = |key: ControlKey, label: &str| {
        if st.edit_select_mode {
            chord_key(vec![Modifier::Shift], key, label)
        } else {
            control_key(key, label)
        }
    };
    let copy_mods = crate::edit::copy_modifiers(st.edit_terminal_mode);
    vec![
        arrow(ControlKey::Left, LEFT_LABEL),
        arrow(ControlKey::Up, UP_LABEL),
        KeySpec {
            kind: KeyKind::EditSelect,
            label: s.edit_select.to_string(),
        },
        arrow(ControlKey::Down, DOWN_LABEL),
        arrow(ControlKey::Right, RIGHT_LABEL),
        chord_key(vec![Modifier::Ctrl], ControlKey::KeyA, s.edit_all),
        chord_key(copy_mods.clone(), ControlKey::KeyC, s.edit_copy),
        KeySpec {
            kind: KeyKind::EditPaste,
            label: s.edit_paste.to_string(),
        },
        control_key(ControlKey::Home, HOME_LABEL),
        control_key(ControlKey::End, END_LABEL),
        control_key(ControlKey::Backspace, s.backspace),
    ]
}

/// Secondary compact row of the text-editing page: word jumps, Delete, Cut,
/// Undo, Redo and terminal mode. Pasting always goes through
/// `KeyKind::EditPaste` so forbidden digits are converted first.
pub(crate) fn edit_utility_keys(st: &KeyboardApp) -> Vec<KeySpec> {
    let s = &st.strings;
    let copy_mods = crate::edit::copy_modifiers(st.edit_terminal_mode);
    vec![
        chord_key(vec![Modifier::Ctrl], ControlKey::Left, "⇤"),
        chord_key(vec![Modifier::Ctrl], ControlKey::Right, "⇥"),
        control_key(ControlKey::Delete, DELETE_LABEL),
        chord_key(copy_mods, ControlKey::KeyX, s.edit_cut),
        chord_key(vec![Modifier::Ctrl], ControlKey::KeyZ, s.edit_undo),
        chord_key(vec![Modifier::Ctrl], ControlKey::KeyY, s.edit_redo),
        KeySpec {
            kind: KeyKind::EditTerminal,
            label: s.edit_terminal.to_string(),
        },
    ]
}

/// Text-editing page rows: the key grid (mounted as a spanning grid) and the
/// compact secondary row.
pub(crate) fn edit_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    vec![edit_grid_keys(st), edit_utility_keys(st)]
}

pub(crate) fn symbols_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let page = st.symbol_page.min(1);
    let page_rows = if page == 0 {
        &GBOARD_SYMBOLS_PAGE1
    } else {
        &GBOARD_SYMBOLS_PAGE2
    };
    let mut rows: Vec<Vec<KeySpec>> = Vec::with_capacity(5);
    rows.push(number_row(st));
    rows.push(page_rows[1].iter().map(|text| text_key(st, text)).collect());
    let mut third: Vec<KeySpec> = vec![KeySpec {
        kind: KeyKind::SymbolsPage(if page == 0 { 1 } else { 0 }),
        label: if page == 0 { "=\\<" } else { "?123" }.into(),
    }];
    third.extend(page_rows[2].iter().map(|text| text_key(st, text)));
    third.push(control_key(ControlKey::Backspace, st.strings.backspace));
    rows.push(third);
    if st.config.keyboard.extra_keys {
        rows.push(extra_keys_row());
    }
    rows.push(symbols_bottom_row(st, page));
    rows
}

/// Phone dial pad page (KBoard port K3): digits, `*`, `#`, plus, erase and a
/// compact bottom row. Every key is a normal text/control key, so the fixed
/// Latin digits rule applies through `text_key`.
pub(crate) fn phone_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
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

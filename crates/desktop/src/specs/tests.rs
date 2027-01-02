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
        assert!(!domain::digits::has_forbidden_digit(&key.label));
    }
    let arabic: Vec<String> = number_row_for(true)
        .into_iter()
        .map(|key| key.label)
        .collect();
    assert_eq!(arabic.join(""), "١٢٣٤٥٦٧٨٩٠");
    assert!(
        arabic
            .iter()
            .all(|label| domain::digits::is_digit_text(label))
    );
}

#[test]
fn bottom_language_key_policy_covers_only_letters_and_symbols() {
    for page in [Page::Letters, Page::Symbols] {
        assert!(uses_bottom_language_key(page, true), "{page:?}");
        assert!(uses_bottom_language_key(page, false), "{page:?}");
        assert!(!shows_toolbar_language_key(page, true), "{page:?}");
        assert!(!shows_toolbar_language_key(page, false), "{page:?}");
    }
    for page in [
        Page::Emoji,
        Page::Clipboard,
        Page::Languages,
        Page::Function,
        Page::Edit,
        Page::Phone,
    ] {
        assert!(!uses_bottom_language_key(page, true), "{page:?}");
        assert!(!uses_bottom_language_key(page, false), "{page:?}");
        assert!(shows_toolbar_language_key(page, true), "{page:?}");
        assert!(shows_toolbar_language_key(page, false), "{page:?}");
    }
}

fn bottom_row_for(
    arabic_script: bool,
    digits_arabic: bool,
    space_label: &str,
    enter_label: &str,
) -> Vec<KeySpec> {
    bottom_row_specs(BottomRowInput {
        arabic_script,
        digits_arabic,
        space_label,
        enter_label,
    })
}

#[test]
fn gboard_bottom_row_has_six_compact_keys() {
    let english = bottom_row_for(false, false, "Space", "Enter");
    let labels: Vec<&str> = english.iter().map(|key| key.label.as_str()).collect();
    assert_eq!(labels, ["?123", "☺\n,", "🌐", "Space", ".", "Enter"]);
    assert!(matches!(english[0].kind, KeyKind::SymbolsPage(0)));
    assert!(matches!(&english[1].kind, KeyKind::Text(text) if text == ","));
    assert!(matches!(english[2].kind, KeyKind::SwitchLayout));
    assert!(matches!(&english[3].kind, KeyKind::Text(text) if text == " "));
    assert!(matches!(&english[4].kind, KeyKind::Text(text) if text == "."));
    assert!(matches!(
        english[5].kind,
        KeyKind::Control(ControlKey::Enter)
    ));
    for variant in [
        bottom_row_for(true, false, "مسافة", "إنتر"),
        bottom_row_for(false, true, "Space", "Enter"),
    ] {
        let labels: Vec<&str> = variant.iter().map(|key| key.label.as_str()).collect();
        assert_eq!(labels.len(), 6, "{labels:?}");
        assert!(matches!(variant[2].kind, KeyKind::SwitchLayout));
        assert!(matches!(
            variant[5].kind,
            KeyKind::Control(ControlKey::Enter)
        ));
    }
    let arabic = bottom_row_for(true, false, "مسافة", "إنتر");
    let labels: Vec<&str> = arabic.iter().map(|key| key.label.as_str()).collect();
    assert_eq!(
        labels,
        ["?123", "☺\n،", "🌐", "مسافة", "\u{651}\n.", "إنتر"]
    );
}

#[test]
fn normalize_key_positions_keeps_shift_left_and_backspace_enter_right() {
    let mut rows = vec![
        vec![
            text_key_for_test("a"),
            KeySpec {
                kind: KeyKind::Shift,
                label: "Shift".into(),
            },
            control_key(ControlKey::Backspace, "Backspace"),
            text_key_for_test("b"),
            control_key(ControlKey::Enter, "Enter"),
        ],
        vec![
            text_key_for_test("c"),
            control_key(ControlKey::Backspace, "Backspace"),
        ],
    ];
    normalize_key_positions(&mut rows);
    let first: Vec<&str> = rows[0].iter().map(|key| key.label.as_str()).collect();
    assert_eq!(first, ["Shift", "a", "b", "Backspace", "Enter"]);
    let second: Vec<&str> = rows[1].iter().map(|key| key.label.as_str()).collect();
    assert_eq!(second, ["c", "Backspace"]);
}

#[test]
fn newline_key_sits_beside_enter_in_the_same_row() {
    let mut rows = vec![bottom_row_for(true, false, "مسافة", "إنتر")];
    insert_newline_key(&mut rows, "سطر جديد");
    assert_eq!(rows.len(), 1);
    let labels: Vec<&str> = rows[0].iter().map(|key| key.label.as_str()).collect();
    assert_eq!(
        labels,
        ["?123", "☺\n،", "🌐", "مسافة", "\u{651}\n.", "↵", "إنتر"]
    );
    assert!(matches!(rows[0][5].kind, KeyKind::NewLine));
    assert!(matches!(
        rows[0][6].kind,
        KeyKind::Control(ControlKey::Enter)
    ));
    let mut no_enter = vec![vec![text_key_for_test("a")]];
    insert_newline_key(&mut no_enter, "New line");
    assert_eq!(no_enter[0].len(), 1);
}

#[test]
fn clipboard_pages_are_twelve_entries_each() {
    assert_eq!(CLIPBOARD_PAGE_SIZE, 12);
    assert_eq!(clipboard_page_count_for(0), 1);
    assert_eq!(clipboard_page_count_for(12), 1);
    assert_eq!(clipboard_page_count_for(13), 2);
    assert_eq!(clipboard_page_count_for(24), 2);
    assert_eq!(clipboard_page_count_for(25), 3);
    assert_eq!(flipped_clipboard_page(0, 3, true), 1);
    assert_eq!(flipped_clipboard_page(2, 3, true), 0);
    assert_eq!(flipped_clipboard_page(0, 3, false), 2);
    assert_eq!(flipped_clipboard_page(5, 3, true), 0);
    assert_eq!(flipped_clipboard_page(0, 0, true), 0);
}

fn text_key_for_test(text: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Text(text.into()),
        label: text.into(),
    }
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
    assert_eq!(domain::translate::LANGUAGES.len(), 75);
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
        "Esc", "⇥", "⌦", "Home", "End", "PgUp", "PgDn", "Ctrl", "Alt", "Super", "←", "↓", "↑", "→",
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

#[test]
fn letter_order_reorders_french_and_keeps_extra_letters() {
    let row =
        |cells: &[&str]| -> Vec<String> { cells.iter().map(|cell| (*cell).to_string()).collect() };
    let base: [Vec<String>; 3] = [
        row(&["a", "z", "e", "r", "t", "y", "u", "i", "o", "p", "?", "$"]),
        row(&["q", "s", "d", "f", "g", "h", "j", "k", "l", "m", "ù"]),
        row(&["²", "w", "x", "c", "v", "b", "n", ",", ";", ":", "!"]),
    ];
    let ordered = crate::specs::languages::apply_letter_order(
        &base,
        ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
        false,
    )
    .expect("latin order");
    assert_eq!(ordered[0].join(""), "qwertyuiop");
    assert_eq!(ordered[1].join(""), "asdfghjkl");
    assert_eq!(ordered[2][0..7].join(""), "zxcvbnm");
    assert!(ordered.iter().flatten().any(|key| key == "ù"));
    assert_eq!(
        ordered.iter().map(Vec::len).sum::<usize>(),
        27,
        "26 letters plus the extra ù key"
    );
}

#[test]
fn letter_order_reorders_persian_and_keeps_its_letters() {
    let row =
        |cells: &[&str]| -> Vec<String> { cells.iter().map(|cell| (*cell).to_string()).collect() };
    let base: [Vec<String>; 3] = [
        row(&["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج", "چ"]),
        row(&["ش", "س", "ی", "ب", "ل", "ا", "ت", "ن", "م", "ک", "گ"]),
        row(&["\u{200d}", "ظ", "ط", "ز", "ر", "ذ", "د", "پ", "و"]),
    ];
    let ordered = crate::specs::languages::apply_letter_order(
        &base,
        ["ضصثقفغعهخحج", "شسيبلاتنمكط", "ذءؤرىةوزظد"],
        false,
    )
    .expect("arabic order");
    let keys: Vec<&str> = ordered.iter().flatten().map(String::as_str).collect();
    assert_eq!(ordered[0].join(""), "ضصثقفغعهخحج");
    assert!(keys.contains(&"پ"));
    assert!(keys.contains(&"چ"));
    assert!(keys.contains(&"گ"));
    assert!(keys.contains(&"ی"));
    assert!(keys.contains(&"ک"));
    assert!(
        !keys.contains(&"ي"),
        "letters missing from Persian are not shown"
    );
    assert!(!keys.contains(&"\u{200d}"));
}

#[test]
fn letter_order_leaves_cyrillic_rows_alone() {
    let row =
        |cells: &[&str]| -> Vec<String> { cells.iter().map(|cell| (*cell).to_string()).collect() };
    let base: [Vec<String>; 3] = [
        row(&["й", "ц", "у", "к", "е", "н", "г", "ш", "щ", "з", "х", "ъ"]),
        row(&["ф", "ы", "в", "а", "п", "р", "о", "л", "д", "ж", "э"]),
        row(&["ё", "я", "ч", "с", "м", "и", "т", "ь", "б", "ю"]),
    ];
    assert!(
        crate::specs::languages::apply_letter_order(
            &base,
            ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            false
        )
        .is_none()
    );
}

#[test]
fn shift_is_only_for_cased_letter_rows() {
    let rows = |cells: &[&str]| -> Vec<Vec<String>> {
        vec![cells.iter().map(|cell| (*cell).to_string()).collect()]
    };
    assert!(texts_have_case(&rows(&["q", "w", "e"])));
    assert!(texts_have_case(&rows(&["Q", "W", "E"])));
    assert!(texts_have_case(&rows(&["α", "β", "γ"])));
    assert!(texts_have_case(&rows(&["й", "ц", "у"])));
    assert!(!texts_have_case(&rows(&["ض", "ص", "ث"])));
    assert!(!texts_have_case(&rows(&["א", "ב", "ג"])));
    assert!(!texts_have_case(&rows(&["日", "本", "語"])));
    assert!(!texts_have_case(&rows(&["ก", "ข", "ค"])));
    assert!(!texts_have_case(&rows(&["क", "ख", "ग"])));
}

#[test]
fn letter_order_keeps_shifted_turkish_dotted_and_dotless_i() {
    let row =
        |cells: &[&str]| -> Vec<String> { cells.iter().map(|cell| (*cell).to_string()).collect() };
    let base: [Vec<String>; 3] = [
        row(&["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "Ğ", "Ü"]),
        row(&["A", "S", "D", "F", "G", "H", "J", "K", "L", "Ş", "İ"]),
        row(&["\"", "Z", "X", "C", "V", "B", "N", "M", "Ö", "Ç", "."]),
    ];
    let ordered = crate::specs::languages::apply_letter_order(
        &base,
        ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"],
        true,
    )
    .expect("turkish order");
    let keys: Vec<&str> = ordered.iter().flatten().map(String::as_str).collect();
    assert!(keys.contains(&"I"));
    assert!(keys.contains(&"İ"), "dotted capital I must stay separate");
    assert!(keys.contains(&"Ğ") && keys.contains(&"Ş") && keys.contains(&"Ç"));
}

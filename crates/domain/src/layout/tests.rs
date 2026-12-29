use super::*;

#[cfg(target_os = "linux")]
#[test]
fn arabic_rows_match_the_compact_layout() {
    let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
    let rows = ara.row_texts(false);
    assert_eq!(
        rows[0],
        ["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج", "د"]
    );
    assert_eq!(
        rows[1],
        ["ش", "س", "ي", "ب", "ل", "ا", "ت", "ن", "م", "ك", "ط"]
    );
    assert_eq!(
        rows[2],
        ["ذ", "ئ", "ء", "ؤ", "ر", "لا", "ى", "ة", "و", "ز", "ظ"]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn lam_alef_key_is_two_code_points_and_shift_is_lam_alef_madda() {
    let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
    let lam_alef = ara.key_text(48, false).expect("lam-alef key has text");
    assert_eq!(
        lam_alef.chars().map(|c| c as u32).collect::<Vec<_>>(),
        vec![0x0644, 0x0627]
    );
    let shifted = ara.key_text(48, true).expect("shift level has text");
    assert_eq!(
        shifted.chars().map(|c| c as u32).collect::<Vec<_>>(),
        vec![0x0644, 0x0622]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn arabic_shift_level_carries_diacritics() {
    let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
    let fatha = ara.key_text(16, true).expect("shift level of AD01");
    assert_eq!(fatha, "\u{064E}");
    // Across the rows there are several harakat (U+064B..U+0652).
    let rows = ara.row_texts(true);
    let marks = rows
        .iter()
        .flatten()
        .flat_map(|text| text.chars())
        .filter(|ch| (0x064B..=0x0652).contains(&(*ch as u32)))
        .count();
    assert!(marks >= 5, "expected harakat on shift level, found {marks}");
}

#[cfg(target_os = "linux")]
#[test]
fn us_layout_letters_and_shift() {
    let us = KeyboardLayout::load(LayoutId::us()).expect("us layout compiles");
    assert_eq!(us.key_text(16, false).as_deref(), Some("q"));
    assert_eq!(us.key_text(16, true).as_deref(), Some("Q"));
    assert_eq!(us.key_text(30, false).as_deref(), Some("a"));
    assert_eq!(us.key_text(31, false).as_deref(), Some("s"));
}

#[test]
fn system_layout_names_map_to_xkb_layouts() {
    assert_eq!(
        LayoutId::from_system_name("English (US)")
            .as_ref()
            .map(|l| l.name.as_str()),
        Some("us")
    );
    assert_eq!(
        LayoutId::from_system_name("Arabic")
            .as_ref()
            .map(|l| l.name.as_str()),
        Some("ara")
    );
    assert_eq!(
        LayoutId::from_system_name("ara")
            .as_ref()
            .map(|l| l.name.as_str()),
        Some("ara")
    );
    assert_eq!(LayoutId::from_system_name(""), None);
    assert_eq!(
        LayoutId::from_system_name("USA")
            .as_ref()
            .map(|l| l.name.as_str()),
        Some("us")
    );
}

#[test]
fn short_labels() {
    assert_eq!(LayoutId::new("ara").short_label(), "AR");
    assert_eq!(LayoutId::new("us").short_label(), "EN");
    assert_eq!(LayoutId::new("de").short_label(), "DE");
}
#[cfg(target_os = "linux")]
#[test]
fn input_codes_map_to_compilable_xkb_layouts() {
    for layout in crate::input_layouts::INPUT_LAYOUT_SPECS {
        let id = LayoutId::from_input_code(layout.code)
            .unwrap_or_else(|| panic!("no spec for {}", layout.code));
        let loaded = KeyboardLayout::load(id);
        assert!(
            loaded.is_ok(),
            "layout {} should compile: {:?}",
            layout.code,
            loaded.err()
        );
        assert_eq!(
            loaded.map(|l| l.id().input_code().to_string()).ok(),
            Some(layout.code.to_string())
        );
    }
    assert_eq!(
        LayoutId::from_input_code("fa").map(|id| id.name),
        Some("ir".to_string())
    );
    assert_eq!(
        LayoutId::from_input_code("ur").map(|id| id.name),
        Some("pk".to_string())
    );
    assert_eq!(
        LayoutId::from_input_code("ml").map(|id| (id.name, id.variant)),
        Some(("in".to_string(), "mal".to_string()))
    );
    assert!(!LayoutId::new("in+mal").is_arabic_script());
    assert!(LayoutId::from_input_code("fa").is_some_and(|id| id.is_arabic_script()));
    assert!(LayoutId::from_input_code("ara").is_some_and(|id| id.is_arabic_script()));
    assert!(LayoutId::from_input_code("ckb").is_some_and(|id| id.is_arabic_script()));
    assert!(LayoutId::from_input_code("sd").is_some_and(|id| id.is_arabic_script()));
    assert!(LayoutId::new("iq").is_arabic_script());
    assert!(!LayoutId::new("us").is_arabic_script());
    assert_eq!(
        LayoutId::from_input_code("fa").map(|id| id.short_label()),
        Some("FA".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("French").map(|id| id.input_code().to_string()),
        Some("fr".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("Persian").map(|id| id.input_code().to_string()),
        Some("fa".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("Chinese (Traditional)").map(|id| id.input_code().to_string()),
        Some("zh-tw".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("Chinese").map(|id| id.input_code().to_string()),
        Some("zh".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("Chinese (Hong Kong)").map(|id| id.input_code().to_string()),
        Some("zh-tw".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("Kurdish (Sorani)").map(|id| id.input_code().to_string()),
        Some("ckb".to_string())
    );
    assert_eq!(
        LayoutId::from_system_name("in+mal").map(|id| (id.name, id.variant, id.input_code)),
        Some(("in".to_string(), "mal".to_string(), None))
    );
    assert_eq!(
        LayoutId::from_system_name("zh-tw").and_then(|id| id.input_code),
        Some("zh-tw".to_string())
    );
}
#[cfg(not(target_os = "linux"))]
#[test]
fn embedded_table_covers_every_input_layout() {
    for spec in crate::input_layouts::INPUT_LAYOUT_SPECS {
        let id = LayoutId::from_input_code(spec.code).expect("spec");
        let loaded = KeyboardLayout::load(id.clone())
            .unwrap_or_else(|err| panic!("layout {} missing: {err}", spec.code));
        let rows = loaded.row_texts(false);
        assert_eq!(rows[0].len(), 12, "{}", spec.code);
        assert_eq!(rows[1].len(), 11, "{}", spec.code);
        assert_eq!(rows[2].len(), 11, "{}", spec.code);
        assert_eq!(loaded.id().input_code(), spec.code);
    }
    let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout");
    assert_eq!(ara.row_texts(false)[0][0], "ض");
    let us = KeyboardLayout::load(LayoutId::us()).expect("us layout");
    assert_eq!(us.key_text(16, false).as_deref(), Some("q"));
    assert_eq!(us.key_text(16, true).as_deref(), Some("Q"));
}

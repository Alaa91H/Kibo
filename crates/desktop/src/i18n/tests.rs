use super::*;

#[test]
fn language_codes_match_the_config_registry() {
    let app_codes: Vec<&str> = Lang::ALL.iter().map(|lang| lang.code()).collect();
    let core_codes: Vec<&str> = domain::config::UI_LANGUAGES.to_vec();
    assert_eq!(app_codes, core_codes);
    let catalog_codes: Vec<&str> = crate::i18n_catalog::catalogs()
        .iter()
        .map(|(code, _)| *code)
        .collect();
    assert_eq!(app_codes, catalog_codes);
    assert_eq!(Lang::ALL.len(), 75);
    let mut unique = app_codes.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), app_codes.len());
}

#[test]
fn languages_resolve_codes_and_fall_back_to_the_locale() {
    assert_eq!(Lang::from_code("ar"), Some(Lang::Ar));
    assert_eq!(Lang::from_code("EN"), Some(Lang::En));
    assert_eq!(Lang::from_code("fr"), Some(Lang::Fr));
    assert_eq!(Lang::from_code("zh-tw"), Some(Lang::ZhTw));
    assert_eq!(Lang::from_code("zh_TW"), None);
    assert_eq!(Lang::from_code("xx"), None);
    assert_eq!(Lang::from_code(LANGUAGE_SYSTEM), None);
    assert!(Lang::valid_setting("ar") && Lang::valid_setting("ja"));
    assert!(Lang::valid_setting(LANGUAGE_SYSTEM));
    assert!(!Lang::valid_setting("xx"));
    assert_eq!(Lang::resolve("ar"), Lang::Ar);
    assert_eq!(Lang::resolve("ja"), Lang::Ja);
    assert_eq!(Lang::resolve("system"), Lang::detect());
    for lang in Lang::ALL {
        assert!(!lang.code().is_empty());
        assert!(!lang.native_name().is_empty());
        assert_eq!(Lang::from_code(lang.code()), Some(lang));
        assert_eq!(
            lang.index(),
            Lang::ALL.iter().position(|l| *l == lang).unwrap_or(99)
        );
    }
    assert!(strings(Lang::Ar).space != strings(Lang::En).space);
    assert!(!strings(Lang::Fr).space.is_empty());
    assert!(!strings(Lang::Ja).settings_title.is_empty());
}

#[test]
fn detect_maps_locale_tags_to_interface_languages() {
    assert_eq!(Lang::detect_from_locale("ar_SA.UTF-8"), Some(Lang::Ar));
    assert_eq!(Lang::detect_from_locale("fr_FR.UTF-8"), Some(Lang::Fr));
    assert_eq!(Lang::detect_from_locale("de_DE@euro"), Some(Lang::De));
    assert_eq!(Lang::detect_from_locale("ja_JP.UTF-8"), Some(Lang::Ja));
    assert_eq!(Lang::detect_from_locale("zh_CN.UTF-8"), Some(Lang::Zh));
    assert_eq!(Lang::detect_from_locale("zh_TW.UTF-8"), Some(Lang::ZhTw));
    assert_eq!(Lang::detect_from_locale("zh_Hant"), Some(Lang::ZhTw));
    assert_eq!(Lang::detect_from_locale("pt_BR.UTF-8"), Some(Lang::Pt));
    assert_eq!(Lang::detect_from_locale("ckb_IQ"), Some(Lang::Ckb));
    assert_eq!(Lang::detect_from_locale("nb_NO.UTF-8"), Some(Lang::No));
    assert_eq!(Lang::detect_from_locale("iw_IL"), Some(Lang::He));
    assert_eq!(Lang::detect_from_locale("C.UTF-8"), None);
    assert_eq!(Lang::detect_from_locale("xx_YY"), None);
}

#[test]
fn writing_style_names_follow_the_interface_language() {
    let en = strings(Lang::En);
    let ar = strings(Lang::Ar);
    for style in domain::arabic_styles::STYLES {
        let en_name = style_name(&en, style);
        let ar_name = style_name(&ar, style);
        assert!(!en_name.is_empty(), "{style} has no English name");
        assert!(!ar_name.is_empty(), "{style} has no Arabic name");
        assert_ne!(en_name, ar_name, "{style} should be translated in Arabic");
        assert!(
            en_name.is_ascii(),
            "English style name for {style} must not contain Arabic: {en_name}"
        );
    }
    assert_eq!(
        style_name(&en, domain::arabic_styles::STYLE_OFF),
        en.style_off
    );
    assert_eq!(style_name(&ar, "unknown"), ar.style_off);
    for lang in Lang::ALL {
        let catalog = strings(lang);
        for style in domain::arabic_styles::STYLES {
            assert!(
                !style_name(&catalog, style).is_empty(),
                "{} has an empty name for {style}",
                lang.code()
            );
        }
    }
}

#[test]
fn style_preview_names_render_each_style_writing() {
    let ar = strings(Lang::Ar);
    let en = strings(Lang::En);
    for style in domain::arabic_styles::STYLES {
        assert!(
            !style_preview_name(&ar, style).is_empty(),
            "{style} has an empty preview"
        );
    }
    // Every style except off shows its writing in every locale: its preview
    // differs from the plain localized name.
    for lang in Lang::ALL {
        let catalog = strings(lang);
        for style in domain::arabic_styles::STYLES {
            if style == domain::arabic_styles::STYLE_OFF {
                continue;
            }
            let plain = style_name(&catalog, style);
            let preview = style_preview_name(&catalog, style);
            assert!(
                !preview.is_empty() && preview != plain,
                "{} shows plain text for {style}: {preview}",
                lang.code()
            );
        }
    }
    let roses = style_preview_name(&ar, domain::arabic_styles::STYLE_ORNATE_ROSES);
    assert!(roses.starts_with('✿') && roses.ends_with('✿'), "{roses}");
    let dense = style_preview_name(&ar, domain::arabic_styles::STYLE_TASHKEEL_DENSE);
    assert!(dense.chars().any(domain::arabic_styles::is_combining_mark));
    let arabized = style_preview_name(&ar, domain::arabic_styles::STYLE_ARABIZED_ENGLISH);
    assert_eq!(arabized, "أرابايزد إنجلش");
    assert_eq!(
        style_preview_name(&en, domain::arabic_styles::STYLE_ARABIZED_ENGLISH),
        "أرابايزد إنجلش"
    );
    assert_eq!(
        style_name(&ar, domain::arabic_styles::STYLE_ARABIZED_ENGLISH),
        "الإنجليزي المعرب"
    );
    assert_eq!(
        style_preview_name(&ar, domain::arabic_styles::STYLE_OFF),
        ar.style_off
    );
    let egyptian = style_preview_name(&ar, domain::arabic_styles::STYLE_DIALECT_EGYPTIAN);
    assert!(
        egyptian.contains("إيه") && egyptian.contains("دلوقتي"),
        "{egyptian}"
    );
    let gulf_en = style_preview_name(&en, domain::arabic_styles::STYLE_DIALECT_GULF);
    assert!(gulf_en.contains("الحين"), "{gulf_en}");
}

#[test]
fn right_to_left_languages_are_marked() {
    for lang in [
        Lang::Ar,
        Lang::Fa,
        Lang::Ur,
        Lang::He,
        Lang::Ps,
        Lang::Ckb,
        Lang::Sd,
    ] {
        assert!(lang.is_rtl(), "{lang:?} must be RTL");
    }
    for lang in [Lang::En, Lang::Fr, Lang::Ru, Lang::Hi, Lang::Ja, Lang::Zh] {
        assert!(!lang.is_rtl(), "{lang:?} must be LTR");
    }
}

#[test]
fn input_layout_names_exist_for_every_supported_layout() {
    for lang in Lang::ALL {
        for layout in domain::input_layouts::INPUT_LAYOUT_SPECS {
            let name = input_layout_name(lang, layout.code);
            assert_ne!(name, "?", "{} for {} has no name", layout.code, lang.code());
            assert!(!name.is_empty());
        }
    }
    assert_eq!(input_layout_name(Lang::Ar, "ara"), "العربية");
    assert_eq!(input_layout_name(Lang::En, "ara"), "Arabic");
    assert_eq!(input_layout_name(Lang::En, "ml"), "Malayalam");
    assert_eq!(input_layout_name(Lang::Ar, "fr"), "الفرنسية");
    assert_ne!(input_layout_name(Lang::Fr, "fr"), "?");
}

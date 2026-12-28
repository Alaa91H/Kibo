//! Interface languages and localized UI strings (75 locales).
//!
//! `Lang` is the compile-time list of locales; the 230 strings of each
//! locale live in `data/i18n/<code>.json` and are loaded once by
//! `i18n_catalog` (English fallback, no panics on bad data).

pub use crate::i18n_strings::Strings;

/// BCP-47-ish code stored in `keyboard.language` for "use the system locale".
pub const LANGUAGE_SYSTEM: &str = "system";

/// An interface language; the order matches `kibo_core::config::UI_LANGUAGES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Lang {
    Ar,
    En,
    Fr,
    Es,
    De,
    It,
    Pt,
    Ru,
    Tr,
    Fa,
    Ur,
    Zh,
    ZhTw,
    Ja,
    Ko,
    Hi,
    Bn,
    Id,
    Ms,
    Vi,
    Th,
    Nl,
    Pl,
    Uk,
    Ro,
    El,
    He,
    Sv,
    Da,
    No,
    Fi,
    Cs,
    Sk,
    Hu,
    Bg,
    Sr,
    Hr,
    Sl,
    Sq,
    Mk,
    Bs,
    Is,
    Et,
    Lv,
    Lt,
    Af,
    Sw,
    Am,
    Ha,
    So,
    Fil,
    Ta,
    Te,
    Mr,
    Gu,
    Kn,
    Ml,
    Pa,
    Ne,
    Si,
    Km,
    Lo,
    My,
    Ka,
    Hy,
    Az,
    Kk,
    Uz,
    Mn,
    Ps,
    Ky,
    Tg,
    Ca,
    Ckb,
    Sd,
}

pub const ALL_LANGS: [Lang; 75] = [
    Lang::Ar,
    Lang::En,
    Lang::Fr,
    Lang::Es,
    Lang::De,
    Lang::It,
    Lang::Pt,
    Lang::Ru,
    Lang::Tr,
    Lang::Fa,
    Lang::Ur,
    Lang::Zh,
    Lang::ZhTw,
    Lang::Ja,
    Lang::Ko,
    Lang::Hi,
    Lang::Bn,
    Lang::Id,
    Lang::Ms,
    Lang::Vi,
    Lang::Th,
    Lang::Nl,
    Lang::Pl,
    Lang::Uk,
    Lang::Ro,
    Lang::El,
    Lang::He,
    Lang::Sv,
    Lang::Da,
    Lang::No,
    Lang::Fi,
    Lang::Cs,
    Lang::Sk,
    Lang::Hu,
    Lang::Bg,
    Lang::Sr,
    Lang::Hr,
    Lang::Sl,
    Lang::Sq,
    Lang::Mk,
    Lang::Bs,
    Lang::Is,
    Lang::Et,
    Lang::Lv,
    Lang::Lt,
    Lang::Af,
    Lang::Sw,
    Lang::Am,
    Lang::Ha,
    Lang::So,
    Lang::Fil,
    Lang::Ta,
    Lang::Te,
    Lang::Mr,
    Lang::Gu,
    Lang::Kn,
    Lang::Ml,
    Lang::Pa,
    Lang::Ne,
    Lang::Si,
    Lang::Km,
    Lang::Lo,
    Lang::My,
    Lang::Ka,
    Lang::Hy,
    Lang::Az,
    Lang::Kk,
    Lang::Uz,
    Lang::Mn,
    Lang::Ps,
    Lang::Ky,
    Lang::Tg,
    Lang::Ca,
    Lang::Ckb,
    Lang::Sd,
];

impl Lang {
    /// Every interface language, in the order shown in the settings list.
    pub const ALL: [Lang; 75] = ALL_LANGS;

    /// Stable code stored in the config (`ar`, `en`, `fr`, `zh-tw`, ...).
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::It => "it",
            Lang::Pt => "pt",
            Lang::Ru => "ru",
            Lang::Tr => "tr",
            Lang::Fa => "fa",
            Lang::Ur => "ur",
            Lang::Zh => "zh",
            Lang::ZhTw => "zh-tw",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Hi => "hi",
            Lang::Bn => "bn",
            Lang::Id => "id",
            Lang::Ms => "ms",
            Lang::Vi => "vi",
            Lang::Th => "th",
            Lang::Nl => "nl",
            Lang::Pl => "pl",
            Lang::Uk => "uk",
            Lang::Ro => "ro",
            Lang::El => "el",
            Lang::He => "he",
            Lang::Sv => "sv",
            Lang::Da => "da",
            Lang::No => "no",
            Lang::Fi => "fi",
            Lang::Cs => "cs",
            Lang::Sk => "sk",
            Lang::Hu => "hu",
            Lang::Bg => "bg",
            Lang::Sr => "sr",
            Lang::Hr => "hr",
            Lang::Sl => "sl",
            Lang::Sq => "sq",
            Lang::Mk => "mk",
            Lang::Bs => "bs",
            Lang::Is => "is",
            Lang::Et => "et",
            Lang::Lv => "lv",
            Lang::Lt => "lt",
            Lang::Af => "af",
            Lang::Sw => "sw",
            Lang::Am => "am",
            Lang::Ha => "ha",
            Lang::So => "so",
            Lang::Fil => "fil",
            Lang::Ta => "ta",
            Lang::Te => "te",
            Lang::Mr => "mr",
            Lang::Gu => "gu",
            Lang::Kn => "kn",
            Lang::Ml => "ml",
            Lang::Pa => "pa",
            Lang::Ne => "ne",
            Lang::Si => "si",
            Lang::Km => "km",
            Lang::Lo => "lo",
            Lang::My => "my",
            Lang::Ka => "ka",
            Lang::Hy => "hy",
            Lang::Az => "az",
            Lang::Kk => "kk",
            Lang::Uz => "uz",
            Lang::Mn => "mn",
            Lang::Ps => "ps",
            Lang::Ky => "ky",
            Lang::Tg => "tg",
            Lang::Ca => "ca",
            Lang::Ckb => "ckb",
            Lang::Sd => "sd",
        }
    }

    /// Name written in the language itself, readable in any interface.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Ar => "العربية",
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::It => "Italiano",
            Lang::Pt => "Português",
            Lang::Ru => "Русский",
            Lang::Tr => "Türkçe",
            Lang::Fa => "فارسی",
            Lang::Ur => "اردو",
            Lang::Zh => "简体中文",
            Lang::ZhTw => "繁體中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Hi => "हिन्दी",
            Lang::Bn => "বাংলা",
            Lang::Id => "Bahasa Indonesia",
            Lang::Ms => "Bahasa Melayu",
            Lang::Vi => "Tiếng Việt",
            Lang::Th => "ไทย",
            Lang::Nl => "Nederlands",
            Lang::Pl => "Polski",
            Lang::Uk => "Українська",
            Lang::Ro => "Română",
            Lang::El => "Ελληνικά",
            Lang::He => "עברית",
            Lang::Sv => "Svenska",
            Lang::Da => "Dansk",
            Lang::No => "Norsk bokmål",
            Lang::Fi => "Suomi",
            Lang::Cs => "Čeština",
            Lang::Sk => "Slovenčina",
            Lang::Hu => "Magyar",
            Lang::Bg => "Български",
            Lang::Sr => "Српски",
            Lang::Hr => "Hrvatski",
            Lang::Sl => "Slovenščina",
            Lang::Sq => "Shqip",
            Lang::Mk => "Македонски",
            Lang::Bs => "Bosanski",
            Lang::Is => "Íslenska",
            Lang::Et => "Eesti",
            Lang::Lv => "Latviešu",
            Lang::Lt => "Lietuvių",
            Lang::Af => "Afrikaans",
            Lang::Sw => "Kiswahili",
            Lang::Am => "አማርኛ",
            Lang::Ha => "Hausa",
            Lang::So => "Soomaali",
            Lang::Fil => "Filipino",
            Lang::Ta => "தமிழ்",
            Lang::Te => "తెలుగు",
            Lang::Mr => "मराठी",
            Lang::Gu => "ગુજરાતી",
            Lang::Kn => "ಕನ್ನಡ",
            Lang::Ml => "മലയാളം",
            Lang::Pa => "ਪੰਜਾਬੀ",
            Lang::Ne => "नेपाली",
            Lang::Si => "සිංහල",
            Lang::Km => "ខ្មែរ",
            Lang::Lo => "ລາວ",
            Lang::My => "မြန်မာ",
            Lang::Ka => "ქართული",
            Lang::Hy => "Հայերեն",
            Lang::Az => "Azərbaycan dili",
            Lang::Kk => "Қазақша",
            Lang::Uz => "Oʻzbekcha",
            Lang::Mn => "Монгол хэл",
            Lang::Ps => "پښتو",
            Lang::Ky => "Кыргызча",
            Lang::Tg => "Тоҷикӣ",
            Lang::Ca => "Català",
            Lang::Ckb => "کوردی",
            Lang::Sd => "سنڌي",
        }
    }

    /// True for right-to-left scripts (Arabic, Persian, Urdu, Hebrew,
    /// Pashto, Sorani Kurdish and Sindhi).
    pub fn is_rtl(self) -> bool {
        matches!(
            self,
            Lang::Ar | Lang::Fa | Lang::Ur | Lang::He | Lang::Ps | Lang::Ckb | Lang::Sd
        )
    }

    /// Index in `Lang::ALL`, used by the catalog cache.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Parse a language code (`ar`, `en`, `zh-tw`); `system` and unknown
    /// codes give `None` so callers can fall back to the system locale.
    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|lang| lang.code() == code)
    }

    /// Resolve a `keyboard.language` setting: `system` (or an unknown value)
    /// follows the locale environment, an explicit code selects that language.
    pub fn resolve(setting: &str) -> Self {
        Self::from_code(setting).unwrap_or_else(Self::detect)
    }

    /// True when `code` is a valid `keyboard.language` value.
    pub fn valid_setting(setting: &str) -> bool {
        setting == LANGUAGE_SYSTEM || Self::from_code(setting).is_some()
    }

    /// Interface language from LC_ALL / LC_MESSAGES / LANG, else English.
    pub fn detect() -> Self {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(key)
                && !value.is_empty()
            {
                return Self::detect_from_locale(&value).unwrap_or(Lang::En);
            }
        }
        Lang::En
    }

    /// Map a POSIX locale (`fr_FR.UTF-8`, `zh_TW`, `ckb_IQ`) to a language.
    pub fn detect_from_locale(locale: &str) -> Option<Self> {
        let trimmed = locale.trim().split(['.', '@']).next().unwrap_or("");
        let tag = trimmed.replace('_', "-").to_ascii_lowercase();
        if tag.is_empty() || tag == "c" || tag == "posix" {
            return None;
        }
        let mut parts = tag.split('-');
        let first = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        if first == "zh" {
            let traditional = rest
                .iter()
                .any(|part| matches!(*part, "tw" | "hk" | "mo" | "hant"));
            return Some(if traditional { Lang::ZhTw } else { Lang::Zh });
        }
        let canonical = match first {
            "nb" | "nn" => "no",
            "iw" => "he",
            "in" => "id",
            "tl" => "fil",
            other => other,
        };
        Self::from_code(canonical)
    }
}

/// Localized UI strings for `lang` (embedded catalog, English fallback).
pub fn strings(lang: Lang) -> Strings {
    crate::i18n_catalog::load(lang)
}

/// Display name of a translation language in the active interface language:
/// Arabic names for Arabic, English names for English, native names otherwise.
pub fn language_name(ui: Lang, lang: &kibo_core::translate::Language) -> &'static str {
    match ui {
        Lang::Ar => lang.name_ar,
        Lang::En => lang.name_en,
        _ => lang.name_native,
    }
}

/// Localized display name of an input layout code from
/// `kibo_core::input_layouts` (`ara`, `us`, `gb`, `fr`, `in+mal`, ...).
/// `us` and `gb` keep their English regional suffix.
pub fn input_layout_name(lang: Lang, code: &str) -> &'static str {
    match (lang, code) {
        (Lang::Ar, "us") => "الإنجليزية (أمريكي)",
        (Lang::Ar, "gb") => "الإنجليزية (بريطاني)",
        (_, "us") => "English (US)",
        (_, "gb") => "English (UK)",
        _ => {
            let Some(language_code) = kibo_core::input_layouts::language_for(code) else {
                return "?";
            };
            let Some(language) = kibo_core::translate::language(language_code) else {
                return "?";
            };
            language_name(lang, language)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_match_the_config_registry() {
        let app_codes: Vec<&str> = Lang::ALL.iter().map(|lang| lang.code()).collect();
        let core_codes: Vec<&str> = kibo_core::config::UI_LANGUAGES.to_vec();
        assert_eq!(app_codes, core_codes);
        let catalog_codes: Vec<&str> = crate::i18n_catalog::CATALOGS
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
            for layout in kibo_core::input_layouts::INPUT_LAYOUT_SPECS {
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
}

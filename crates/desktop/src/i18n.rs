//! Interface languages and localized UI strings (75 locales).
//!
//! `Lang` is the compile-time list of locales; the 340 strings of each
//! locale live in `data/i18n/<code>.json` and are loaded once by
//! `i18n_catalog` (English fallback, no panics on bad data).

pub use crate::i18n_strings::Strings;

/// BCP-47-ish code stored in `keyboard.language` for "use the system locale".
pub const LANGUAGE_SYSTEM: &str = "system";

/// An interface language; the order matches `domain::config::UI_LANGUAGES`.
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

    /// Interface language from the system UI language (Windows/macOS) or the
    /// LC_ALL / LC_MESSAGES / LANG locale variables, else English.
    pub fn detect() -> Self {
        #[cfg(target_os = "windows")]
        if let Some(lang) = Self::detect_windows() {
            return lang;
        }
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(key)
                && !value.is_empty()
            {
                return Self::detect_from_locale(&value).unwrap_or(Lang::En);
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(lang) = Self::detect_macos() {
            return lang;
        }
        Lang::En
    }

    /// Windows system UI language (`GetUserDefaultUILanguage`): the low 10
    /// bits are the primary language id and the full value picks the Chinese
    /// script (Traditional for TW/HK/MO).
    #[cfg(target_os = "windows")]
    fn detect_windows() -> Option<Self> {
        let langid = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        let code = match langid {
            0x0404 | 0x0c04 | 0x1404 => "zh-tw",
            _ => match langid & 0x03ff {
                0x01 => "ar",
                0x02 => "bg",
                0x03 => "ca",
                0x04 => "zh",
                0x05 => "cs",
                0x06 => "da",
                0x07 => "de",
                0x08 => "el",
                0x09 => "en",
                0x0a => "es",
                0x0b => "fi",
                0x0c => "fr",
                0x0d => "he",
                0x0e => "hu",
                0x0f => "is",
                0x10 => "it",
                0x11 => "ja",
                0x12 => "ko",
                0x13 => "nl",
                0x14 => "no",
                0x15 => "pl",
                0x16 => "pt",
                0x18 => "ro",
                0x19 => "ru",
                0x1a => "hr",
                0x1b => "sk",
                0x1c => "sq",
                0x1d => "sv",
                0x1e => "th",
                0x1f => "tr",
                0x20 => "ur",
                0x21 => "id",
                0x22 => "uk",
                0x24 => "sl",
                0x25 => "et",
                0x26 => "lv",
                0x27 => "lt",
                0x28 => "tg",
                0x29 => "fa",
                0x2a => "vi",
                0x2b => "hy",
                0x2c => "az",
                0x37 => "ka",
                0x39 => "hi",
                0x3e => "ms",
                0x3f => "kk",
                0x40 => "ky",
                0x41 => "sw",
                0x43 => "uz",
                0x45 => "bn",
                0x46 => "pa",
                0x47 => "gu",
                0x49 => "ta",
                0x4a => "te",
                0x4b => "kn",
                0x4c => "ml",
                0x4e => "mr",
                0x50 => "mn",
                0x53 => "km",
                0x54 => "lo",
                0x55 => "my",
                0x59 => "sd",
                0x5b => "si",
                0x5e => "am",
                0x63 => "ps",
                0x64 => "fil",
                0x68 => "ha",
                0x77 => "so",
                0x92 => "ckb",
                _ => return None,
            },
        };
        Self::from_code(code)
    }

    /// macOS preferred UI language (`AppleLanguages`).
    #[cfg(target_os = "macos")]
    fn detect_macos() -> Option<Self> {
        let output = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let trimmed = line
                .trim()
                .trim_matches(|c| c == '(' || c == ')' || c == ',' || c == '"');
            if trimmed.is_empty() {
                continue;
            }
            if let Some(lang) = Self::detect_from_locale(trimmed) {
                return Some(lang);
            }
        }
        None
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
pub fn language_name(ui: Lang, lang: &domain::translate::Language) -> &'static str {
    match ui {
        Lang::Ar => lang.name_ar,
        Lang::En => lang.name_en,
        _ => lang.name_native,
    }
}

/// Localized display name of an Arabic writing style from
/// `domain::arabic_styles::STYLES`; an unknown style shows the off name.
pub fn style_name(strings: &Strings, style: &str) -> &'static str {
    use domain::arabic_styles as styles;
    match style {
        styles::STYLE_TASHKEEL_DENSE => strings.style_tashkeel_dense,
        styles::STYLE_TASHKEEL_QURANIC => strings.style_tashkeel_quranic,
        styles::STYLE_TASHKEEL_LIGHT => strings.style_tashkeel_light,
        styles::STYLE_ARABIZI_DIGITS => strings.style_arabizi_digits,
        styles::STYLE_ARABIZI_LETTERS => strings.style_arabizi_letters,
        styles::STYLE_ELONGATED => strings.style_elongated,
        styles::STYLE_ORNATE_ROSES => strings.style_ornate_roses,
        styles::STYLE_ORNATE_STARS => strings.style_ornate_stars,
        styles::STYLE_ORNATE_QURAN => strings.style_ornate_quran,
        styles::STYLE_ARABIZED_ENGLISH => strings.style_arabized_english,
        styles::STYLE_DIALECT_EGYPTIAN => strings.style_dialect_egyptian,
        styles::STYLE_DIALECT_GULF => strings.style_dialect_gulf,
        styles::STYLE_DIALECT_LEVANTINE => strings.style_dialect_levantine,
        _ => strings.style_off,
    }
}

/// Localized style name written in the style's own writing, for the floating
/// style picker. Tashkeel adds its marks, Arabizi converts to Latin/digits,
/// ornate rows carry their frames and Arabized English shows the English name
/// in Arabic script.
pub fn style_preview_name(strings: &Strings, style: &str) -> String {
    let name = style_name(strings, style);
    domain::arabic_styles::preview_name(style, name)
}

/// Localized display name of an input layout code from
/// `domain::input_layouts` (`ara`, `us`, `gb`, `fr`, `in+mal`, ...).
/// `us` and `gb` keep their English regional suffix.
pub fn input_layout_name(lang: Lang, code: &str) -> &'static str {
    match (lang, code) {
        (Lang::Ar, "us") => "الإنجليزية (أمريكي)",
        (Lang::Ar, "gb") => "الإنجليزية (بريطاني)",
        (_, "us") => "English (US)",
        (_, "gb") => "English (UK)",
        _ => {
            let Some(language_code) = domain::input_layouts::language_for(code) else {
                return "?";
            };
            let Some(language) = domain::translate::language(language_code) else {
                return "?";
            };
            language_name(lang, language)
        }
    }
}

#[cfg(test)]
mod tests;

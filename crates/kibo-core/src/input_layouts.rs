//! Input-language registry: every keyboard layout offered in settings,
//! with its xkeyboard-config layout/variant and translation-language code.

/// One selectable input layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputLayout {
    /// Code stored in `keyboard.input_languages` (legacy codes kept).
    pub code: &'static str,
    /// xkeyboard-config layout name (for example `ara`, `in`, `ir`).
    pub xkb_layout: &'static str,
    /// xkeyboard-config variant (for example `mal`, `swa`), empty for the default.
    pub xkb_variant: &'static str,
    /// Translation/UI language code used to label and detect this layout.
    pub language: &'static str,
}

/// Every input layout in settings order; `ara`, `us`, `gb` and `il` are the
/// long-standing XKB codes, the rest are locale codes mapped to XKB below.
pub const INPUT_LAYOUT_SPECS: &[InputLayout] = &[
    InputLayout {
        code: "ara",
        xkb_layout: "ara",
        xkb_variant: "",
        language: "ar",
    },
    InputLayout {
        code: "us",
        xkb_layout: "us",
        xkb_variant: "",
        language: "en",
    },
    InputLayout {
        code: "fr",
        xkb_layout: "fr",
        xkb_variant: "",
        language: "fr",
    },
    InputLayout {
        code: "es",
        xkb_layout: "es",
        xkb_variant: "",
        language: "es",
    },
    InputLayout {
        code: "de",
        xkb_layout: "de",
        xkb_variant: "",
        language: "de",
    },
    InputLayout {
        code: "it",
        xkb_layout: "it",
        xkb_variant: "",
        language: "it",
    },
    InputLayout {
        code: "pt",
        xkb_layout: "pt",
        xkb_variant: "",
        language: "pt",
    },
    InputLayout {
        code: "ru",
        xkb_layout: "ru",
        xkb_variant: "",
        language: "ru",
    },
    InputLayout {
        code: "tr",
        xkb_layout: "tr",
        xkb_variant: "",
        language: "tr",
    },
    InputLayout {
        code: "fa",
        xkb_layout: "ir",
        xkb_variant: "",
        language: "fa",
    },
    InputLayout {
        code: "ur",
        xkb_layout: "pk",
        xkb_variant: "",
        language: "ur",
    },
    InputLayout {
        code: "zh",
        xkb_layout: "cn",
        xkb_variant: "",
        language: "zh",
    },
    InputLayout {
        code: "zh-tw",
        xkb_layout: "tw",
        xkb_variant: "",
        language: "zh-tw",
    },
    InputLayout {
        code: "ja",
        xkb_layout: "jp",
        xkb_variant: "",
        language: "ja",
    },
    InputLayout {
        code: "ko",
        xkb_layout: "kr",
        xkb_variant: "",
        language: "ko",
    },
    InputLayout {
        code: "hi",
        xkb_layout: "in",
        xkb_variant: "",
        language: "hi",
    },
    InputLayout {
        code: "bn",
        xkb_layout: "bd",
        xkb_variant: "",
        language: "bn",
    },
    InputLayout {
        code: "id",
        xkb_layout: "id",
        xkb_variant: "",
        language: "id",
    },
    InputLayout {
        code: "ms",
        xkb_layout: "my",
        xkb_variant: "",
        language: "ms",
    },
    InputLayout {
        code: "vi",
        xkb_layout: "vn",
        xkb_variant: "",
        language: "vi",
    },
    InputLayout {
        code: "th",
        xkb_layout: "th",
        xkb_variant: "",
        language: "th",
    },
    InputLayout {
        code: "nl",
        xkb_layout: "nl",
        xkb_variant: "",
        language: "nl",
    },
    InputLayout {
        code: "pl",
        xkb_layout: "pl",
        xkb_variant: "",
        language: "pl",
    },
    InputLayout {
        code: "uk",
        xkb_layout: "ua",
        xkb_variant: "",
        language: "uk",
    },
    InputLayout {
        code: "ro",
        xkb_layout: "ro",
        xkb_variant: "",
        language: "ro",
    },
    InputLayout {
        code: "el",
        xkb_layout: "gr",
        xkb_variant: "",
        language: "el",
    },
    InputLayout {
        code: "il",
        xkb_layout: "il",
        xkb_variant: "",
        language: "he",
    },
    InputLayout {
        code: "sv",
        xkb_layout: "se",
        xkb_variant: "",
        language: "sv",
    },
    InputLayout {
        code: "da",
        xkb_layout: "dk",
        xkb_variant: "",
        language: "da",
    },
    InputLayout {
        code: "no",
        xkb_layout: "no",
        xkb_variant: "",
        language: "no",
    },
    InputLayout {
        code: "fi",
        xkb_layout: "fi",
        xkb_variant: "",
        language: "fi",
    },
    InputLayout {
        code: "cs",
        xkb_layout: "cz",
        xkb_variant: "",
        language: "cs",
    },
    InputLayout {
        code: "sk",
        xkb_layout: "sk",
        xkb_variant: "",
        language: "sk",
    },
    InputLayout {
        code: "hu",
        xkb_layout: "hu",
        xkb_variant: "",
        language: "hu",
    },
    InputLayout {
        code: "bg",
        xkb_layout: "bg",
        xkb_variant: "",
        language: "bg",
    },
    InputLayout {
        code: "sr",
        xkb_layout: "rs",
        xkb_variant: "",
        language: "sr",
    },
    InputLayout {
        code: "hr",
        xkb_layout: "hr",
        xkb_variant: "",
        language: "hr",
    },
    InputLayout {
        code: "sl",
        xkb_layout: "si",
        xkb_variant: "",
        language: "sl",
    },
    InputLayout {
        code: "sq",
        xkb_layout: "al",
        xkb_variant: "",
        language: "sq",
    },
    InputLayout {
        code: "mk",
        xkb_layout: "mk",
        xkb_variant: "",
        language: "mk",
    },
    InputLayout {
        code: "bs",
        xkb_layout: "ba",
        xkb_variant: "",
        language: "bs",
    },
    InputLayout {
        code: "is",
        xkb_layout: "is",
        xkb_variant: "",
        language: "is",
    },
    InputLayout {
        code: "et",
        xkb_layout: "ee",
        xkb_variant: "",
        language: "et",
    },
    InputLayout {
        code: "lv",
        xkb_layout: "lv",
        xkb_variant: "",
        language: "lv",
    },
    InputLayout {
        code: "lt",
        xkb_layout: "lt",
        xkb_variant: "",
        language: "lt",
    },
    InputLayout {
        code: "af",
        xkb_layout: "za",
        xkb_variant: "",
        language: "af",
    },
    InputLayout {
        code: "sw",
        xkb_layout: "ke",
        xkb_variant: "swa",
        language: "sw",
    },
    InputLayout {
        code: "am",
        xkb_layout: "et",
        xkb_variant: "",
        language: "am",
    },
    InputLayout {
        code: "ha",
        xkb_layout: "ng",
        xkb_variant: "hausa",
        language: "ha",
    },
    InputLayout {
        code: "so",
        xkb_layout: "us",
        xkb_variant: "",
        language: "so",
    },
    InputLayout {
        code: "fil",
        xkb_layout: "ph",
        xkb_variant: "",
        language: "fil",
    },
    InputLayout {
        code: "ta",
        xkb_layout: "in",
        xkb_variant: "tam",
        language: "ta",
    },
    InputLayout {
        code: "te",
        xkb_layout: "in",
        xkb_variant: "tel",
        language: "te",
    },
    InputLayout {
        code: "mr",
        xkb_layout: "in",
        xkb_variant: "deva",
        language: "mr",
    },
    InputLayout {
        code: "gu",
        xkb_layout: "in",
        xkb_variant: "guj",
        language: "gu",
    },
    InputLayout {
        code: "kn",
        xkb_layout: "in",
        xkb_variant: "kan",
        language: "kn",
    },
    InputLayout {
        code: "ml",
        xkb_layout: "in",
        xkb_variant: "mal",
        language: "ml",
    },
    InputLayout {
        code: "pa",
        xkb_layout: "in",
        xkb_variant: "guru",
        language: "pa",
    },
    InputLayout {
        code: "ne",
        xkb_layout: "np",
        xkb_variant: "",
        language: "ne",
    },
    InputLayout {
        code: "si",
        xkb_layout: "lk",
        xkb_variant: "",
        language: "si",
    },
    InputLayout {
        code: "km",
        xkb_layout: "kh",
        xkb_variant: "",
        language: "km",
    },
    InputLayout {
        code: "lo",
        xkb_layout: "la",
        xkb_variant: "",
        language: "lo",
    },
    InputLayout {
        code: "my",
        xkb_layout: "mm",
        xkb_variant: "",
        language: "my",
    },
    InputLayout {
        code: "ka",
        xkb_layout: "ge",
        xkb_variant: "",
        language: "ka",
    },
    InputLayout {
        code: "hy",
        xkb_layout: "am",
        xkb_variant: "",
        language: "hy",
    },
    InputLayout {
        code: "az",
        xkb_layout: "az",
        xkb_variant: "",
        language: "az",
    },
    InputLayout {
        code: "kk",
        xkb_layout: "kz",
        xkb_variant: "",
        language: "kk",
    },
    InputLayout {
        code: "uz",
        xkb_layout: "uz",
        xkb_variant: "",
        language: "uz",
    },
    InputLayout {
        code: "mn",
        xkb_layout: "mn",
        xkb_variant: "",
        language: "mn",
    },
    InputLayout {
        code: "ps",
        xkb_layout: "af",
        xkb_variant: "",
        language: "ps",
    },
    InputLayout {
        code: "ky",
        xkb_layout: "kg",
        xkb_variant: "",
        language: "ky",
    },
    InputLayout {
        code: "tg",
        xkb_layout: "tj",
        xkb_variant: "",
        language: "tg",
    },
    InputLayout {
        code: "ca",
        xkb_layout: "es",
        xkb_variant: "cat",
        language: "ca",
    },
    InputLayout {
        code: "ckb",
        xkb_layout: "iq",
        xkb_variant: "ku",
        language: "ckb",
    },
    InputLayout {
        code: "sd",
        xkb_layout: "pk",
        xkb_variant: "snd",
        language: "sd",
    },
    InputLayout {
        code: "gb",
        xkb_layout: "gb",
        xkb_variant: "",
        language: "en",
    },
];

/// Look up an input code (`ara`, `us`, `fr`, `in+mal` is split by `LayoutId`).
pub fn spec(code: &str) -> Option<&'static InputLayout> {
    let code = code.trim();
    INPUT_LAYOUT_SPECS.iter().find(|layout| layout.code == code)
}

/// Translation/UI language code for an input layout code.
pub fn language_for(code: &str) -> Option<&'static str> {
    spec(code).map(|layout| layout.language)
}

/// Input layout codes in settings order.
pub fn codes() -> impl Iterator<Item = &'static str> {
    INPUT_LAYOUT_SPECS.iter().map(|layout| layout.code)
}

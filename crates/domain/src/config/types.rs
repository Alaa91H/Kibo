//! Configuration value types and constants.

use serde::{Deserialize, Serialize};

/// Root of the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub keyboard: KeyboardConfig,
    pub translation: TranslationConfig,
    pub long_press: LongPressConfig,
    pub typing: TypingConfig,
    /// Optional GIF and sticker search: on by default, keyless providers need
    /// no API key.
    pub gifs: GifConfig,
    /// Offline voice input settings (completion plan Phase 9).
    pub voice: VoiceConfig,
    /// Per-application rules (completion plan Phase 8/K9).
    pub apps: Vec<crate::app_rules::AppRule>,
}

// GIF provider ids, metadata and the settings-order list live in the single
// registry in `domain::gif`; the config module re-exports the list so
// validation and settings parsing keep using `config::GIF_PROVIDERS`.
pub use crate::gif::GIF_PROVIDERS;

/// GIF and sticker search settings. The in-keyboard GIF and sticker tabs are
/// enabled by default, treat use as implicit consent, and use keyless
/// providers out of the box; keyed providers need an API key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GifConfig {
    /// Master switch; `false` keeps GIF and online sticker search completely off.
    pub enabled: bool,
    /// Kept for config compatibility; the GIF tab works without a prompt.
    pub network_consent: bool,
    /// Provider id from [`GIF_PROVIDERS`] (`gifsso`, `gifsnap`, `klipy`,
    /// `giphy`, `custom`); see `domain::gif::PROVIDERS` for their labels and
    /// capabilities.
    pub provider: String,
    /// Provider API key for keyed providers (never logged).
    pub api_key: Option<String>,
    /// Optional custom service endpoint (https; http only for localhost).
    pub endpoint: Option<String>,
}

impl Default for GifConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            network_consent: true,
            provider: crate::gif::GIFSSO_PROVIDER.into(),
            api_key: None,
            endpoint: None,
        }
    }
}

/// Offline voice input settings (completion plan Phase 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    /// Whisper model id: `tiny`, `base` or `small`.
    pub model: String,
    /// Explicit consent to download a Whisper model (`kibo voice fetch-model`).
    pub network_consent: bool,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            model: crate::voice::DEFAULT_MODEL.to_string(),
            network_consent: false,
        }
    }
}

/// Typing aids (KBoard port Phase K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TypingConfig {
    /// A second space after a word becomes a period and a space.
    pub double_space_period: bool,
    /// Remove a stray space before punctuation and keep one after it.
    pub punctuation_spacing: bool,
    /// Uppercase the first Latin letter at the start of a sentence.
    pub capitalize_sentences: bool,
    /// Expand text shortcuts (`omw`, `ty`, `انشاءالله`) on a separator.
    pub shortcuts: bool,
    /// Custom text snippets expanded when their trigger is followed by a
    /// separator; supports `%date%`, `%time%` and `%datetime%`.
    pub snippets: Vec<crate::snippets::Snippet>,
    /// Show next-word predictions when no word is being typed.
    pub next_word: bool,
    /// Show the proposed correction in the middle suggestion slot.
    pub middle_correction: bool,
    /// When autocorrect is on, also fix nearby-key typos and transpositions.
    pub nearby_correction: bool,
    /// Show non-blocking grammar and tashkeel hints for curated common mistakes.
    pub grammar_hints: bool,
}

impl Default for TypingConfig {
    fn default() -> Self {
        Self {
            double_space_period: true,
            punctuation_spacing: true,
            capitalize_sentences: false,
            shortcuts: true,
            snippets: Vec::new(),
            next_word: false,
            middle_correction: true,
            nearby_correction: true,
            grammar_hints: true,
        }
    }
}

/// Long-press alternate-symbol bubble settings (completion plan Phase 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LongPressConfig {
    /// When false, a key press has no delay and no alternate-symbol bubble.
    pub enabled: bool,
    /// Hold time in milliseconds before the bubble opens (150 to 1500).
    pub delay_ms: u32,
    /// Offer the secondary symbols printed on the key (percent, at sign,
    /// brackets, ...) in the long-press popup.
    pub symbols: bool,
}

impl Default for LongPressConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_ms: 400,
            symbols: true,
        }
    }
}

/// Lowest and highest accepted `long_press.delay_ms`.
pub const LONG_PRESS_DELAY_MIN_MS: u32 = 150;
pub const LONG_PRESS_DELAY_MAX_MS: u32 = 1500;
/// Default toolbar order: the eight main buttons matching the reference
/// keyboard (menu grid, expand, clipboard, edit, translate, microphone,
/// emoji, settings).
/// Every toolbar button id accepted in `keyboard.toolbar_items`. `private` is
/// the opt-in one-touch private-mode toggle; `fn` and `phone` open the
/// utility pages. The default order keeps the eight main buttons.
pub const TOOLBAR_IDS: [&str; 11] = [
    "keypad",
    "expand",
    "clip",
    "edit",
    "translate",
    "voice",
    "emoji",
    "private",
    "fn",
    "phone",
    "settings",
];
pub const DEFAULT_TOOLBAR_ITEMS: &str = "keypad,expand,clip,edit,translate,voice,emoji,settings";
/// Lowest and highest accepted keyboard window font size.
pub const FONT_SIZE_MIN: u32 = 6;
pub const FONT_SIZE_MAX: u32 = 96;
/// Default key label font size: 30% larger than the old 17 px default.
pub const FONT_SIZE_DEFAULT: u32 = 22;
/// Lowest and highest accepted window opacity in percent.
pub const OPACITY_MIN: u8 = 40;
/// Lowest and highest accepted overall keyboard window width in pixels.
pub const WINDOW_WIDTH_MIN: u32 = 320;
pub const WINDOW_WIDTH_MAX: u32 = 8192;
/// Default keyboard width is 60% of the old 768 px layout (40% smaller).
pub const WINDOW_WIDTH_DEFAULT: u32 = 461;
/// Lowest and highest accepted overall keyboard window height in pixels.
// Unified desktop keyboard height: every page shares one size tall enough
// for the scrolling emoji/clipboard areas.
pub const WINDOW_HEIGHT_MIN: u32 = 350;
pub const WINDOW_HEIGHT_MAX: u32 = 4096;
/// Default keyboard height, about 40% smaller than the old layout.
pub const WINDOW_HEIGHT_DEFAULT: u32 = 350;
/// Lowest and highest accepted key box width as a percent of the keyboard.
pub const KEY_WIDTH_MIN: u32 = 20;
pub const KEY_WIDTH_MAX: u32 = 500;
/// Default key box width scale (100% fills the keyboard width).
pub const KEY_WIDTH_DEFAULT: u32 = 100;
/// Lowest and highest accepted key box height in pixels.
pub const KEY_HEIGHT_MIN: u32 = 12;
pub const KEY_HEIGHT_MAX: u32 = 512;
/// Default key box height is 60% of the old 44 px default.
pub const KEY_HEIGHT_DEFAULT: u32 = 34;
/// Highest accepted key corner radius in pixels (KBoard port Phase K3).
pub const CORNER_RADIUS_MAX: u32 = 24;
/// Default key corner radius in pixels.
pub const CORNER_RADIUS_DEFAULT: u32 = 8;
/// Lowest and highest accepted spacing between keys in pixels.
pub const KEY_SPACING_MIN: u32 = 0;
pub const KEY_SPACING_MAX: u32 = 16;
/// Default spacing between keys in pixels.
pub const KEY_SPACING_DEFAULT: u32 = 4;
/// Lowest and highest accepted font size of the shortcut hint shown on keys.
pub const HINT_SIZE_MIN: u32 = 5;
pub const HINT_SIZE_MAX: u32 = 64;
/// Default shortcut hint size: 30% larger than the old 10 px default.
pub const HINT_SIZE_DEFAULT: u32 = 13;
/// Default color of the shortcut hint on keys (`#rrggbb`).
pub const HINT_COLOR_DEFAULT: &str = "#e0a030";
/// Latin (Western) digits `1234567890`; the default for `keyboard.digit_style`.
pub const DIGIT_STYLE_LATIN: &str = "latin";
/// Arabic-Indic digits `٠١٢٣٤٥٦٧٨٩` for Arabic-script layouts.
pub const DIGIT_STYLE_ARABIC: &str = "arabic";
/// Letter arrangement options: `auto` keeps each layout's built-in rows;
/// the Latin layouts rearrange Latin-script rows and the Arabic options
/// switch Arabic-script rows to the standard 101 or alphabetic (hijai) order.
pub const LETTER_LAYOUT_AUTO: &str = "auto";
pub const LETTER_LAYOUT_QWERTY: &str = "qwerty";
pub const LETTER_LAYOUT_QWERTZ: &str = "qwertz";
pub const LETTER_LAYOUT_AZERTY: &str = "azerty";
pub const LETTER_LAYOUT_DVORAK: &str = "dvorak";
pub const LETTER_LAYOUT_COLEMAK: &str = "colemak";
pub const LETTER_LAYOUT_ARABIC: &str = "arabic";
pub const LETTER_LAYOUT_ARABIC_ALPHABETICAL: &str = "arabic_alphabetical";
/// Every letter arrangement id, in settings order.
pub const LETTER_LAYOUTS: [&str; 8] = [
    LETTER_LAYOUT_AUTO,
    LETTER_LAYOUT_QWERTY,
    LETTER_LAYOUT_QWERTZ,
    LETTER_LAYOUT_AZERTY,
    LETTER_LAYOUT_DVORAK,
    LETTER_LAYOUT_COLEMAK,
    LETTER_LAYOUT_ARABIC,
    LETTER_LAYOUT_ARABIC_ALPHABETICAL,
];
/// When the keyboard window is shown automatically: always, when a text
/// input gets focus, or when a text input gets focus on a touch device.
pub const SHOW_ON_INPUT_ALWAYS: &str = "always";
pub const SHOW_ON_INPUT_TEXT: &str = "text";
pub const SHOW_ON_INPUT_TOUCH: &str = "touch";
/// Every auto-show mode id, in settings order.
pub const SHOW_ON_INPUT_MODES: [&str; 3] = [
    SHOW_ON_INPUT_ALWAYS,
    SHOW_ON_INPUT_TEXT,
    SHOW_ON_INPUT_TOUCH,
];
/// Keyboard position modes: free drag, fixed bottom-center, custom pinned.
pub const POSITION_FREE: &str = "free";
pub const POSITION_CENTER: &str = "center";
pub const POSITION_CUSTOM: &str = "custom";
/// Input layouts offered in the input-language picker. Codes are stored in
/// `keyboard.input_languages`; `ara`, `us`, `gb`, `fa`, `ur` and `il` keep the
/// long-standing codes, the rest are locale codes mapped to xkeyboard-config
/// layouts/variants in [`crate::input_layouts`].
pub const INPUT_LAYOUTS: [&str; 76] = [
    "ara", "us", "fr", "es", "de", "it", "pt", "ru", "tr", "fa", "ur", "zh", "zh-tw", "ja", "ko",
    "hi", "bn", "id", "ms", "vi", "th", "nl", "pl", "uk", "ro", "el", "il", "sv", "da", "no", "fi",
    "cs", "sk", "hu", "bg", "sr", "hr", "sl", "sq", "mk", "bs", "is", "et", "lv", "lt", "af", "sw",
    "am", "ha", "so", "fil", "ta", "te", "mr", "gu", "kn", "ml", "pa", "ne", "si", "km", "lo",
    "my", "ka", "hy", "az", "kk", "uz", "mn", "ps", "ky", "tg", "ca", "ckb", "sd", "gb",
];

/// Keyboard window settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    /// Distance from the left screen edge (Wayland layer-shell margin).
    pub side_margin: i32,
    /// Distance from the bottom screen edge (Wayland margin / X11 placement).
    pub bottom_margin: i32,
    /// Keep the keyboard above other windows (X11 `_NET_WM_STATE_ABOVE`; on
    /// Wayland the layer-shell `top` layer is always used).
    pub always_on_top: bool,
    /// Keep the keyboard directly above the taskbar (Windows work area)
    /// instead of overlapping it; default `true`.
    pub above_taskbar: bool,
    /// Force an XKB layout name (for example `ara`) instead of the system layout.
    pub layout_override: Option<String>,
    /// Show local word-completion suggestions above the keys (WA-01).
    pub suggestions: bool,
    /// Learn counts of accepted suggestions to rank them (ADR-0018); no
    /// typed text or keystrokes are stored, and turning this off stops both
    /// reading and writing the usage file.
    pub learning: bool,
    /// Correct single-candidate typos when a separator is typed, with one
    /// immediate Backspace undo (ADR-0018); default `false`.
    pub autocorrect: bool,
    /// Show the fixed number row `1 2 3 4 5 6 7 8 9 0` above the letter rows.
    pub number_row: bool,
    /// Theme for the keyboard and the app windows: `system` (default, follows
    /// the desktop preference), `dark` or `light`.
    pub theme: String,
    /// Overall keyboard window width in pixels.
    pub window_width: u32,
    /// Overall keyboard window height in pixels. Key boxes keep their own
    /// `key_height`; the rows distribute the remaining height evenly.
    pub window_height: u32,
    /// Key label font size in pixels.
    pub font_size: u32,
    /// Key box width as a percent of the keyboard width (100 = fill).
    pub key_width: u32,
    /// Key box height in pixels.
    pub key_height: u32,
    /// Spacing between keys in pixels (0 to 16).
    pub key_spacing: u32,
    /// Key corner radius in pixels (0 to 24).
    pub corner_radius: u32,
    /// Window opacity in percent (40 to 100).
    pub opacity: u8,
    /// User overrides of long-press alternate symbols per key label
    /// (`keyboard.alternates`); an empty list disables that key's alternates.
    pub alternates: crate::alternates::AlternateMap,
    /// Play a short click sound for typed keys (KBoard K8; off by default).
    pub key_sounds: bool,
    /// Letter arrangement id from [`LETTER_LAYOUTS`]; `auto` keeps the
    /// built-in rows of the active layout.
    pub letter_layout: String,
    /// When the keyboard window shows automatically, from [`SHOW_ON_INPUT_MODES`].
    pub show_on_input: String,
    /// Insert a wide gap between the left and right key halves (KBoard K3).
    pub split_keyboard: bool,
    /// Right-to-left layout for the Arabic interface (key rows stay LTR).
    pub rtl_ui: bool,
    /// Interface language: `system` (default, follows the locale) or one of
    /// [`UI_LANGUAGES`] (75 locales: `ar`, `en`, `fr`, `zh-tw`, ...).
    pub language: String,
    /// Optional JSON layout file re-read on change (KBoard K3); `None` uses XKB.
    pub layout_file: Option<String>,
    /// Enable pointer gestures (KBoard K4: cursor drag, backspace swipe, swipe down to hide).
    pub gestures: bool,
    /// A horizontal drag on the Space bar switches the input language instead
    /// of moving the cursor; default `false` keeps cursor drag.
    pub space_swipe_language: bool,
    /// Show Super and arrow keys on the letters page. Off by default: they
    /// stay reachable from the toolbar shortcut pages (Fn and Edit).
    pub extra_keys: bool,
    /// Font size in pixels of the shortcut hint shown on keys (7 to 28).
    pub hint_size: u32,
    /// Color of the shortcut hint shown on keys (`#rrggbb`).
    pub hint_color: String,
    /// Accent color for letters and digits inside keys (`#rrggbb`); `None`
    /// keeps the theme text color.
    pub key_text_color: Option<String>,
    /// Digit style on keyboard keys for Arabic-script layouts: `latin`
    /// (default, Western digits `123`) or `arabic` (`٠١٢٣`).
    pub digit_style: String,
    /// Show a dedicated new-line key under Enter (sends Shift+Enter); default `false`.
    pub newline_key: bool,
    /// Show the emoji button in the toolbar (enabled by default).
    pub emoji_button: bool,
    /// Show the language-switch key beside Space in a compact bottom row
    /// with extra punctuation keys instead of a wide space bar; default `false`.
    pub language_beside_space: bool,
    /// Selected keyboard input languages (XKB layout codes from
    /// [`INPUT_LAYOUTS`], in cycle order); empty follows the system layout.
    pub input_languages: Vec<String>,
    /// Keyboard position: `free` (drag; default), `center` (fixed bottom
    /// center) or `custom` (pinned at [`Self::position_x`]/[`Self::position_y`]).
    pub position_mode: String,
    /// Horizontal position for `custom` mode, percent (0–100) of free travel.
    pub position_x: u32,
    /// Vertical position for `custom` mode, percent (0–100) of free travel.
    pub position_y: u32,
    /// Decode words swiped across the letter keys (KBoard K4); default `true`.
    pub swipe_typing: bool,
    /// Short vibration feedback on keys where the session supports it
    /// (feedbackd `fbcli`); default `false`.
    pub haptics: bool,
    /// Read a connected gamepad for navigation and typing (KBoard K8);
    /// default `false`.
    pub gamepad: bool,
    /// Arabic writing style (`off`, `tashkeel_dense`, `tashkeel_quranic`,
    /// `arabizi_digits`, `arabizi_letters`, `elongated`).
    pub arabic_style: String,
    /// Show the writing-style button in the top toolbar on Arabic layouts
    /// (enabled by default).
    pub arabic_style_button: bool,
    /// Close the virtual keyboard when a physical key is pressed so the
    /// system shelf returns; injected Kibo keystrokes are ignored. Off by
    /// default.
    pub hide_on_physical_key: bool,
    /// Comma-separated toolbar buttons in display order. Known ids:
    /// `keypad`, `expand`, `clip`, `edit`, `translate`, `voice`, `emoji`,
    /// `private`, `fn`, `phone`, `settings`. A button not listed is hidden.
    pub toolbar_items: String,
}

/// Translation CLI settings (`kibo translate`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslationConfig {
    /// Provider id from `translate::PROVIDER_IDS` (for example `mymemory`,
    /// `google`, `duckduckgo`, `libretranslate`; default: the free online
    /// service MyMemory); `None` means no provider is selected.
    pub provider: Option<String>,
    /// Base URL of a self-hosted LibreTranslate server.
    pub libretranslate_url: Option<String>,
    /// Base URL of a custom Lingva instance (default: the public lingva.ml).
    pub lingva_url: Option<String>,
    /// Base URL of a custom Mozhi instance shared by all Mozhi engines
    /// (default: the public `https://mozhi.adminforge.de`).
    pub mozhi_url: Option<String>,
    /// Source language code, or `auto` for local detection.
    pub source: String,
    /// Default target language code.
    pub target: String,
    /// Network consent flag kept for config compatibility; translation is
    /// available automatically without a consent prompt (default `true`).
    pub network_consent: bool,
}

impl Default for TranslationConfig {
    fn default() -> Self {
        Self {
            // Free online service by default; available without a prompt.
            provider: Some("mymemory".into()),
            libretranslate_url: None,
            lingva_url: None,
            mozhi_url: None,
            source: "auto".into(),
            target: "en".into(),
            network_consent: true,
        }
    }
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            side_margin: 24,
            bottom_margin: 24,
            always_on_top: true,
            above_taskbar: true,
            layout_override: None,
            suggestions: true,
            learning: true,
            autocorrect: false,
            number_row: true,
            theme: "system".into(),
            window_width: WINDOW_WIDTH_DEFAULT,
            window_height: WINDOW_HEIGHT_DEFAULT,
            font_size: FONT_SIZE_DEFAULT,
            key_width: KEY_WIDTH_DEFAULT,
            key_height: KEY_HEIGHT_DEFAULT,
            key_spacing: KEY_SPACING_DEFAULT,
            corner_radius: CORNER_RADIUS_DEFAULT,
            opacity: 100,
            alternates: crate::alternates::AlternateMap::new(),
            key_sounds: false,
            letter_layout: LETTER_LAYOUT_AUTO.into(),
            show_on_input: SHOW_ON_INPUT_ALWAYS.into(),
            split_keyboard: false,
            rtl_ui: true,
            language: "system".into(),
            layout_file: None,
            gestures: true,
            space_swipe_language: false,
            extra_keys: false,
            hint_size: HINT_SIZE_DEFAULT,
            hint_color: HINT_COLOR_DEFAULT.into(),
            key_text_color: None,
            digit_style: DIGIT_STYLE_LATIN.into(),
            newline_key: false,
            emoji_button: true,
            language_beside_space: false,
            input_languages: Vec::new(),
            position_mode: POSITION_FREE.into(),
            position_x: 50,
            position_y: 80,
            swipe_typing: true,
            haptics: false,
            gamepad: false,
            arabic_style: crate::arabic_styles::STYLE_OFF.into(),
            arabic_style_button: true,
            hide_on_physical_key: false,
            toolbar_items: crate::config::DEFAULT_TOOLBAR_ITEMS.into(),
        }
    }
}

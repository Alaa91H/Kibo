//! Translation domain helpers: languages, local script detection, text limits,
//! untrusted-output cleaning and the provider trait (TL-09, TL-12, TL-19).

use std::fmt;

/// A language Kibo can name in its UI and send to a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Provider/UI code (ISO 639-1 where possible, `zh-tw` for Traditional Chinese).
    pub code: &'static str,
    /// English display name.
    pub name_en: &'static str,
    /// Arabic display name.
    pub name_ar: &'static str,
    /// Name written in the language itself.
    pub name_native: &'static str,
}

/// Languages listed in the UI and accepted by `kibo translate` (75 locales).
pub use crate::translate_languages::LANGUAGES;

/// Maximum characters kept from a provider reply.
pub const MAX_OUTPUT_CHARS: usize = 5000;

/// One keyless/free translation provider shown in the app and CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderInfo {
    /// Stable identifier used in config, CLI and logs.
    pub id: &'static str,
    /// Product name shown in the provider picker.
    pub name: &'static str,
    /// True when the provider only works after the user sets a server URL
    /// (`translation.libretranslate_url` or `--url`).
    pub needs_url: bool,
}

/// Defines the built-in provider table and the accepted id list from one
/// list so the two can never drift apart.
macro_rules! define_providers {
    ($($id:literal => $name:literal, $needs_url:literal;)+) => {
        /// All built-in translation providers, in display order. Every provider
        /// works without an account, subscription or API key; network use still
        /// needs the user's explicit consent before user text leaves the machine.
        pub const PROVIDERS: &[ProviderInfo] = &[
            $(ProviderInfo {
                id: $id,
                name: $name,
                needs_url: $needs_url,
            },)+
        ];

        /// Provider identifiers accepted in `--provider` and `translation.provider`.
        pub const PROVIDER_IDS: &[&str] = &[$($id),+];
    };
}

define_providers! {
    "mymemory" => "MyMemory", false;
    "google" => "Google", false;
    "microsoft" => "Microsoft", false;
    "deepl" => "DeepL", false;
    "yandex" => "Yandex", false;
    "apertium" => "Apertium", false;
    "lingva" => "Lingva", false;
    "mozhi" => "Mozhi", false;
    "duckduckgo" => "DuckDuckGo", false;
    "reverso" => "Reverso", false;
    "libre" => "Libre", false;
    "libretranslate" => "LibreTranslate", true;
}

/// Look up the display metadata for a provider id.
pub fn provider_info(id: &str) -> Option<&'static ProviderInfo> {
    PROVIDERS.iter().find(|info| info.id == id)
}

/// Look up a language by code (case-insensitive).
pub fn language(code: &str) -> Option<&'static Language> {
    let wanted = code.trim();
    LANGUAGES
        .iter()
        .find(|lang| lang.code.eq_ignore_ascii_case(wanted))
}

pub(crate) fn is_arabic_letter(ch: char) -> bool {
    ch.is_alphabetic()
        && matches!(
            ch as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
}

pub(crate) fn is_latin_letter(ch: char) -> bool {
    ch.is_alphabetic() && matches!(ch as u32, 0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F)
}

/// Scripts counted by the local detector (TL-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Latin,
    Arabic,
    Cyrillic,
    Greek,
    Hebrew,
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
    Sinhala,
    Thai,
    Lao,
    Myanmar,
    Khmer,
    Georgian,
    Armenian,
    Ethiopic,
    Han,
    Kana,
    Hangul,
}

fn script_of(ch: char) -> Option<Script> {
    if is_latin_letter(ch) {
        return Some(Script::Latin);
    }
    if is_arabic_letter(ch) {
        return Some(Script::Arabic);
    }
    let code = ch as u32;
    let script = match code {
        0x0370..=0x03FF | 0x1F00..=0x1FFF => Script::Greek,
        0x0400..=0x052F => Script::Cyrillic,
        0x0590..=0x05FF => Script::Hebrew,
        0x0900..=0x097F => Script::Devanagari,
        0x0980..=0x09FF => Script::Bengali,
        0x0A00..=0x0A7F => Script::Gurmukhi,
        0x0A80..=0x0AFF => Script::Gujarati,
        0x0B80..=0x0BFF => Script::Tamil,
        0x0C00..=0x0C7F => Script::Telugu,
        0x0C80..=0x0CFF => Script::Kannada,
        0x0D00..=0x0D7F => Script::Malayalam,
        0x0D80..=0x0DFF => Script::Sinhala,
        0x0E00..=0x0E7F => Script::Thai,
        0x0E80..=0x0EFF => Script::Lao,
        0x1000..=0x109F => Script::Myanmar,
        0x1780..=0x17FF => Script::Khmer,
        0x10A0..=0x10FF => Script::Georgian,
        0x0530..=0x058F => Script::Armenian,
        0x1200..=0x137F => Script::Ethiopic,
        0x3040..=0x30FF | 0x31F0..=0x31FF => Script::Kana,
        0xAC00..=0xD7AF | 0x1100..=0x11FF => Script::Hangul,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF => Script::Han,
        _ => return None,
    };
    Some(script)
}

fn arabic_script_language(text: &str) -> &'static str {
    let mut persian = 0usize;
    let mut urdu = 0usize;
    let mut pashto = 0usize;
    let mut sindhi = 0usize;
    for ch in text.chars() {
        match ch {
            'ٺ' | 'ٿ' | 'ڀ' | 'ٻ' | 'ڄ' | 'ڃ' | 'ڇ' | 'ڌ' | 'ڙ' | 'ڦ' => sindhi += 2,
            'ټ' | 'ډ' | 'ړ' | 'ږ' | 'ښ' | 'ګ' | 'ڼ' | 'ۍ' => pashto += 2,
            'ٹ' | 'ڈ' | 'ڑ' | 'ں' | 'ھ' | 'ہ' | 'ے' | 'ۓ' | 'ۃ' | 'ۂ' => urdu += 2,
            'پ' | 'چ' | 'ژ' | 'گ' | 'ک' | 'ی' => persian += 1,
            _ => {}
        }
    }
    if sindhi >= 2 && sindhi >= pashto && sindhi >= urdu && sindhi >= persian {
        "sd"
    } else if pashto >= 2 && pashto >= urdu && pashto >= persian {
        "ps"
    } else if urdu >= 2 && urdu >= persian {
        "ur"
    } else if persian >= 1 {
        "fa"
    } else {
        "ar"
    }
}

fn cyrillic_language(text: &str) -> &'static str {
    let has = |chars: &[char]| text.chars().any(|ch| chars.contains(&ch));
    if has(&['ә', 'ғ', 'қ', 'ң', 'ұ', 'һ', 'Ә', 'Ғ', 'Қ', 'Ң', 'Ұ', 'Һ']) {
        "kk"
    } else if has(&['ө', 'ү', 'Ө', 'Ү']) && has(&['ң', 'Ң']) {
        "ky"
    } else if has(&['ө', 'ү', 'Ө', 'Ү']) {
        "mn"
    } else if has(&['ғ', 'қ', 'ҳ', 'ҷ', 'Ғ', 'Қ', 'Ҳ', 'Ҷ']) {
        "tg"
    } else if has(&['і', 'ї', 'є', 'ґ', 'І', 'Ї', 'Є', 'Ґ']) {
        "uk"
    } else if has(&['ђ', 'ј', 'љ', 'њ', 'ћ', 'џ', 'Ђ', 'Ј', 'Љ', 'Њ', 'Ћ', 'Џ']) {
        "sr"
    } else if has(&['ѓ', 'ќ', 'ѕ', 'Ѓ', 'Ќ', 'Ѕ']) {
        "mk"
    } else {
        "ru"
    }
}

/// Local script detection used for the "auto" source (TL-09).
///
/// The dominant script picks the language: Latin goes to English, Arabic
/// script uses Persian/Urdu/Pashto/Sindhi letter hints and otherwise Arabic,
/// Cyrillic uses Ukrainian/Serbian/Macedonian/Kazakh/Kyrgyz/Mongolian/Tajik
/// hints and otherwise Russian, and each other supported script maps to its
/// language. Text without letters yields `None`, so the caller can ask for
/// `--from`.
pub fn detect(text: &str) -> Option<&'static Language> {
    use std::collections::HashMap;
    let mut counts: HashMap<u8, usize> = HashMap::new();
    for ch in text.chars() {
        if let Some(script) = script_of(ch) {
            *counts.entry(script as u8).or_insert(0) += 1;
        }
    }
    // Majority script; on a tie Arabic wins over Latin so mixed Arabic/Latin
    // input keeps working as before, and kana wins over Han for Japanese.
    let priority = |script: u8| match script {
        1 => 100, // Arabic
        0 => 90,  // Latin
        22 => 20, // Kana
        21 => 10, // Han
        _ => 5,
    };
    let (best, _) = counts
        .iter()
        .max_by_key(|(script, count)| (**count, priority(**script)))?;
    let script = match *best {
        0 => Script::Latin,
        1 => Script::Arabic,
        2 => Script::Cyrillic,
        3 => Script::Greek,
        4 => Script::Hebrew,
        5 => Script::Devanagari,
        6 => Script::Bengali,
        7 => Script::Gurmukhi,
        8 => Script::Gujarati,
        9 => Script::Tamil,
        10 => Script::Telugu,
        11 => Script::Kannada,
        12 => Script::Malayalam,
        13 => Script::Sinhala,
        14 => Script::Thai,
        15 => Script::Lao,
        16 => Script::Myanmar,
        17 => Script::Khmer,
        18 => Script::Georgian,
        19 => Script::Armenian,
        20 => Script::Ethiopic,
        21 => Script::Han,
        22 => Script::Kana,
        23 => Script::Hangul,
        _ => return None,
    };
    let code = match script {
        Script::Latin => crate::translate_detect::detect_latin(text),
        Script::Arabic => arabic_script_language(text),
        Script::Cyrillic => cyrillic_language(text),
        Script::Greek => "el",
        Script::Hebrew => "he",
        Script::Devanagari => "hi",
        Script::Bengali => "bn",
        Script::Gurmukhi => "pa",
        Script::Gujarati => "gu",
        Script::Tamil => "ta",
        Script::Telugu => "te",
        Script::Kannada => "kn",
        Script::Malayalam => "ml",
        Script::Sinhala => "si",
        Script::Thai => "th",
        Script::Lao => "lo",
        Script::Myanmar => "my",
        Script::Khmer => "km",
        Script::Georgian => "ka",
        Script::Armenian => "hy",
        Script::Ethiopic => "am",
        Script::Kana => "ja",
        Script::Han => {
            // Japanese text usually mixes kanji with kana; pure Han is Chinese.
            if text.chars().any(|ch| script_of(ch) == Some(Script::Kana)) {
                "ja"
            } else {
                crate::translate_detect::detect_han(text)
            }
        }
        Script::Hangul => "ko",
    };
    language(code)
}

/// New direction chosen by a swap (⇄) of the translation panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapPlan {
    pub source: String,
    pub target: String,
}

/// Why a swap (⇄) is not possible right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapError {
    /// The configured target is not a supported language.
    UnsupportedTarget,
    /// Source is `auto` and the panel text has no detectable language, or the
    /// configured source is unknown.
    SourceUnknown,
    /// Source and target are the same language.
    SameLanguage,
}

impl SwapError {
    /// Stable reason used in logs (`swap_failed error="..."`).
    pub fn reason(self) -> &'static str {
        match self {
            SwapError::UnsupportedTarget => "unsupported target",
            SwapError::SourceUnknown => "source unknown",
            SwapError::SameLanguage => "same language",
        }
    }
}

/// Plan a direction swap for the translation panel (TL-10). The old source is
/// the configured source, or the language detected in `text` when the source
/// is `auto`; the old target becomes the new explicit source.
pub fn swap_direction(source: &str, target: &str, text: &str) -> Result<SwapPlan, SwapError> {
    let old_target = language(target).ok_or(SwapError::UnsupportedTarget)?;
    let old_source = if source.eq_ignore_ascii_case("auto") {
        detect(text)
    } else {
        language(source)
    }
    .ok_or(SwapError::SourceUnknown)?;
    if old_source.code == old_target.code {
        return Err(SwapError::SameLanguage);
    }
    Ok(SwapPlan {
        source: old_target.code.to_string(),
        target: old_source.code.to_string(),
    })
}

/// Normalize user input before it leaves the process: line endings become
/// `\n`, tabs become spaces, other control characters are dropped and Arabic
/// digits become Latin digits (ADR-0015).
pub fn clean_input(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            '\n' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    crate::digits::latin_digits(out.trim())
}

/// Clean a provider reply, which is untrusted data (TL-19): whitespace
/// (including newlines) becomes one space, non-whitespace control characters
/// are removed, runs of spaces collapse, Arabic digits become Latin digits
/// (ADR-0015), the result is trimmed and cut at `max_chars` characters.
pub fn clean_output(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    let mut last_space = true;
    for ch in raw.chars() {
        if count >= max_chars {
            break;
        }
        if ch.is_control() && !ch.is_whitespace() {
            continue;
        }
        let ch = if ch.is_whitespace() { ' ' } else { ch };
        if ch == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(ch);
        count += 1;
    }
    crate::digits::latin_digits(out.trim_end())
}

/// Split `text` into chunks of at most `max_bytes` bytes without cutting a
/// character (useful for providers with a request size limit, TL-15).
/// Splits prefer whitespace; a single long word is cut at a character boundary.
pub fn split_chunks(text: &str, max_bytes: usize) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut rest = text.trim();
    if max_bytes == 0 {
        return chunks;
    }
    while !rest.is_empty() {
        if rest.len() <= max_bytes {
            chunks.push(rest);
            break;
        }
        let mut end = max_bytes;
        while end > 0 && !rest.is_char_boundary(end) {
            end -= 1;
        }
        if end == 0 {
            // The limit is smaller than the first character; keep it whole.
            end = rest.chars().next().map_or(0, char::len_utf8);
        }
        let split = match rest[..end].rfind(char::is_whitespace) {
            Some(pos) if pos > 0 => pos,
            _ => end,
        };
        let chunk = rest[..split].trim();
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        rest = rest[split..].trim_start();
    }
    chunks
}

/// Errors returned by translation providers and the CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// Nothing to translate after cleaning the input.
    EmptyInput,
    /// The language code is not in [`LANGUAGES`].
    UnknownLanguage(String),
    /// Source and target are the same language.
    SameLanguage(String),
    /// Local detection could not decide; the caller must give `--from`.
    UndetectedSource,
    /// A network provider was selected without the user's consent (TL-17).
    Consent { provider: String },
    /// Configuration or endpoint is invalid.
    Config(String),
    /// Connection, timeout or response-read failure.
    Network(String),
    /// The provider answered with an error status.
    Http { status: u16, message: String },
    /// The provider reply is malformed or refused.
    Protocol(String),
    /// The caller cancelled the request; no result is wanted.
    Cancelled,
}

impl fmt::Display for TranslateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranslateError::EmptyInput => write!(f, "no text to translate"),
            TranslateError::UnknownLanguage(code) => {
                write!(
                    f,
                    "unsupported language '{code}' (see kibo translate --help)"
                )
            }
            TranslateError::SameLanguage(code) => {
                write!(f, "source and target are both '{code}'")
            }
            TranslateError::UndetectedSource => write!(
                f,
                "could not detect the source language; pass --from <code>"
            ),
            TranslateError::Consent { provider } => write!(
                f,
                "network source '{provider}' needs your consent: pass --allow-network \
                 (for this call) or set translation.network_consent=true in config.json"
            ),
            TranslateError::Config(message) => write!(f, "configuration: {message}"),
            TranslateError::Network(message) => write!(f, "network error: {message}"),
            TranslateError::Http { status, message } => {
                write!(f, "provider error (HTTP {status}): {message}")
            }
            TranslateError::Protocol(message) => write!(f, "provider reply: {message}"),
            TranslateError::Cancelled => write!(f, "translation cancelled"),
        }
    }
}

impl std::error::Error for TranslateError {}

/// One translation source (TL-12). Adding a source does not change the UI/CLI.
/// Providers run on a worker thread in the app, so they must be `Send + Sync`.
pub trait TranslationProvider: Send + Sync {
    /// Stable identifier used in config, CLI and logs.
    fn id(&self) -> &'static str;
    /// True when text leaves the machine to a server (needs consent, TL-17).
    fn requires_network(&self) -> bool;
    /// Translate `text` (already cleaned) from `source` to `target`.
    fn translate(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
    ) -> Result<String, TranslateError>;

    /// Like [`TranslationProvider::translate`], but checks `cancelled` before
    /// work starts and between chunks when the provider supports it. The
    /// default checks once before delegating.
    fn translate_cancellable(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<String, TranslateError> {
        if cancelled() {
            return Err(TranslateError::Cancelled);
        }
        self.translate(text, source, target)
    }

    /// Availability check: translate one fixed harmless word (English to
    /// Spanish) and discard the result. This proves the endpoint, protocol and
    /// language mapping work right now without sending any user text.
    fn probe(&self) -> Result<(), TranslateError> {
        let source = language("en")
            .ok_or_else(|| TranslateError::Config("probe source 'en' is missing".into()))?;
        let target = language("es")
            .ok_or_else(|| TranslateError::Config("probe target 'es' is missing".into()))?;
        self.translate("hello", source, target)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_separates_arabic_and_latin() {
        assert_eq!(detect("مرحبا بالعالم").map(|l| l.code), Some("ar"));
        assert_eq!(detect("Hello world").map(|l| l.code), Some("en"));
        assert_eq!(detect("مرحبا hello").map(|l| l.code), Some("ar"));
        assert_eq!(detect("hello مرحبا مرحبا").map(|l| l.code), Some("ar"));
        assert_eq!(detect("hello world مرحبا").map(|l| l.code), Some("en"));
        assert_eq!(detect("hi مرحبا").map(|l| l.code), Some("ar"));
        assert_eq!(detect("café naïve").map(|l| l.code), Some("en"));
        assert_eq!(detect("Bonjour le monde").map(|l| l.code), Some("fr"));
        assert_eq!(detect("Hola mundo, gracias").map(|l| l.code), Some("es"));
        assert_eq!(
            detect("Guten Morgen, wie geht es Ihnen?").map(|l| l.code),
            Some("de")
        );
        assert_eq!(detect("Olá, tudo bem?").map(|l| l.code), Some("pt"));
        assert_eq!(detect("Merhaba dünya").map(|l| l.code), Some("tr"));
        assert_eq!(detect("Xin chào thế giới").map(|l| l.code), Some("vi"));
        assert_eq!(detect("繁體中文").map(|l| l.code), Some("zh-tw"));
        assert_eq!(detect("这是键盘设置").map(|l| l.code), Some("zh"));
    }

    #[test]
    fn detect_recognizes_world_scripts_and_ignores_non_letters() {
        assert_eq!(detect("Привет мир").map(|l| l.code), Some("ru"));
        assert_eq!(detect("Привіт світ").map(|l| l.code), Some("uk"));
        assert_eq!(detect("Γεια σου").map(|l| l.code), Some("el"));
        assert_eq!(detect("שלום עולם").map(|l| l.code), Some("he"));
        assert_eq!(detect("नमस्ते दुनिया").map(|l| l.code), Some("hi"));
        assert_eq!(detect("こんにちは世界").map(|l| l.code), Some("ja"));
        assert_eq!(detect("你好世界").map(|l| l.code), Some("zh"));
        assert_eq!(detect("안녕하세요").map(|l| l.code), Some("ko"));
        assert_eq!(detect("สวัสดีชาวโลก").map(|l| l.code), Some("th"));
        assert_eq!(detect("سلام دنیا").map(|l| l.code), Some("fa"));
        assert_eq!(detect("ہیلو دنیا").map(|l| l.code), Some("ur"));
        assert_eq!(detect("ښه ورځ").map(|l| l.code), Some("ps"));
        assert_eq!(detect("12345 !!!"), None);
        assert_eq!(detect("😀😀"), None);
        assert_eq!(detect(""), None);
    }

    #[test]
    fn language_lookup_is_case_insensitive_and_rejects_unknown() {
        assert_eq!(language("ar").map(|l| l.name_en), Some("Arabic"));
        assert_eq!(language("EN").map(|l| l.name_ar), Some("الإنجليزية"));
        assert_eq!(language("  Fr ").map(|l| l.code), Some("fr"));
        assert_eq!(language("xx"), None);
        assert_eq!(language(""), None);
    }

    #[test]
    fn clean_input_and_output_use_latin_digits_only() {
        assert_eq!(clean_input("  الساعة ١٢:٣٠ و ۴۵ "), "الساعة 12:30 و 45");
        assert_eq!(
            clean_output("العدد ٠١٢٣٤٥٦٧٨٩ و ۰۱۲", 100),
            "العدد 0123456789 و 012"
        );
        assert!(!crate::digits::has_forbidden_digit(&clean_input("٠٩")));
    }

    #[test]
    fn clean_input_normalizes_controls() {
        assert_eq!(clean_input("  a\r\nb\tc\u{0007}  "), "a\nb c");
        assert_eq!(clean_input("\t\n"), "");
        assert_eq!(clean_input("مرحبا"), "مرحبا");
    }

    #[test]
    fn clean_output_turns_newlines_into_spaces_and_truncates() {
        assert_eq!(
            clean_output("  line1\nline2\r\nline3  ", 100),
            "line1 line2 line3"
        );
        assert_eq!(clean_output("a\u{0007}b\tc", 100), "ab c");
        assert_eq!(clean_output("abcdef", 4), "abcd");
        assert_eq!(clean_output("abc   ", 10), "abc");
        assert_eq!(clean_output("\n\n", 10), "");
    }

    #[test]
    fn split_chunks_respects_byte_limits_and_char_boundaries() {
        let text = "مرحبا بالعالم هذا نص طويل للاختبار ".repeat(4);
        let chunks = split_chunks(&text, 40);
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(chunk.len() <= 40, "chunk too large: {} bytes", chunk.len());
            assert_eq!(
                chunk.len(),
                chunk.chars().map(char::len_utf8).sum::<usize>()
            );
            assert_eq!(chunk.trim(), *chunk);
        }
        let strip = |value: &str| {
            value
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
        };
        assert_eq!(strip(&chunks.concat()), strip(&text));
    }

    #[test]
    fn split_chunks_prefers_whole_words() {
        let chunks = split_chunks("hello world foo", 11);
        assert_eq!(chunks, vec!["hello", "world foo"]);
        let chunks = split_chunks("one two three four", 12);
        for chunk in &chunks {
            assert!(chunk.len() <= 12);
        }
        assert_eq!(chunks.join(" "), "one two three four");
    }

    #[test]
    fn split_chunks_cuts_long_words_and_handles_tiny_limits() {
        assert_eq!(split_chunks("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        let chunks = split_chunks("مرحبا", 1);
        assert_eq!(chunks, vec!["م", "ر", "ح", "ب", "ا"]);
        assert!(split_chunks("   ", 10).is_empty());
        assert!(split_chunks("abc", 0).is_empty());
    }

    #[test]
    fn swap_direction_uses_detected_text_for_auto_source() {
        let plan = swap_direction("auto", "fr", "hello").expect("swap");
        assert_eq!(plan.source, "fr");
        assert_eq!(plan.target, "en");
        let plan = swap_direction("auto", "en", "مرحبا").expect("swap");
        assert_eq!(plan.source, "en");
        assert_eq!(plan.target, "ar");
    }

    #[test]
    fn swap_direction_prefers_explicit_source_and_reports_failures() {
        let plan = swap_direction("en", "fr", "مرحبا").expect("swap");
        assert_eq!(plan.source, "fr");
        assert_eq!(plan.target, "en");
        assert_eq!(
            swap_direction("auto", "fr", "").unwrap_err().reason(),
            "source unknown"
        );
        assert_eq!(
            swap_direction("auto", "fr", "123").unwrap_err().reason(),
            "source unknown"
        );
        assert_eq!(
            swap_direction("auto", "en", "hello").unwrap_err(),
            SwapError::SameLanguage
        );
        assert_eq!(
            swap_direction("fr", "fr", "hello").unwrap_err().reason(),
            "same language"
        );
        assert_eq!(
            swap_direction("en", "xx", "hello").unwrap_err(),
            SwapError::UnsupportedTarget
        );
    }

    #[test]
    fn error_messages_name_the_cause() {
        let consent = TranslateError::Consent {
            provider: "mymemory".into(),
        };
        assert!(consent.to_string().contains("mymemory"));
        assert!(consent.to_string().contains("--allow-network"));
        let http = TranslateError::Http {
            status: 429,
            message: "quota".into(),
        };
        assert!(http.to_string().contains("429"));
        assert!(http.to_string().contains("quota"));
        assert!(
            TranslateError::UnknownLanguage("xx".into())
                .to_string()
                .contains("xx")
        );
    }
}

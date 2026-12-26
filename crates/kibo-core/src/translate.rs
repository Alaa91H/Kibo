//! Translation domain helpers: languages, local script detection, text limits,
//! untrusted-output cleaning and the provider trait (TL-09, TL-12, TL-19).

use std::fmt;

/// A language Kibo can name in its UI and send to a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Provider code (ISO 639-1 where possible).
    pub code: &'static str,
    /// English display name.
    pub name_en: &'static str,
    /// Arabic display name.
    pub name_ar: &'static str,
}

/// Languages listed in the UI and accepted by `kibo translate`.
pub const LANGUAGES: &[Language] = &[
    Language {
        code: "ar",
        name_en: "Arabic",
        name_ar: "العربية",
    },
    Language {
        code: "en",
        name_en: "English",
        name_ar: "الإنجليزية",
    },
    Language {
        code: "fr",
        name_en: "French",
        name_ar: "الفرنسية",
    },
    Language {
        code: "es",
        name_en: "Spanish",
        name_ar: "الإسبانية",
    },
    Language {
        code: "de",
        name_en: "German",
        name_ar: "الألمانية",
    },
    Language {
        code: "it",
        name_en: "Italian",
        name_ar: "الإيطالية",
    },
    Language {
        code: "pt",
        name_en: "Portuguese",
        name_ar: "البرتغالية",
    },
    Language {
        code: "ru",
        name_en: "Russian",
        name_ar: "الروسية",
    },
    Language {
        code: "tr",
        name_en: "Turkish",
        name_ar: "التركية",
    },
    Language {
        code: "ur",
        name_en: "Urdu",
        name_ar: "الأردية",
    },
    Language {
        code: "fa",
        name_en: "Persian",
        name_ar: "الفارسية",
    },
    Language {
        code: "zh",
        name_en: "Chinese",
        name_ar: "الصينية",
    },
    Language {
        code: "ja",
        name_en: "Japanese",
        name_ar: "اليابانية",
    },
    Language {
        code: "hi",
        name_en: "Hindi",
        name_ar: "الهندية",
    },
    Language {
        code: "id",
        name_en: "Indonesian",
        name_ar: "الإندونيسية",
    },
    Language {
        code: "ko",
        name_en: "Korean",
        name_ar: "الكورية",
    },
];

/// Maximum characters kept from a provider reply.
pub const MAX_OUTPUT_CHARS: usize = 5000;

/// Provider identifiers accepted in `--provider` and `translation.provider`.
pub const PROVIDER_IDS: &[&str] = &["libretranslate", "mymemory"];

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

/// Local script detection used for the "auto" source (TL-09).
///
/// It separates Arabic script from Latin script only; text in other scripts
/// or without letters yields `None`, so the caller can ask for `--from`.
pub fn detect(text: &str) -> Option<&'static Language> {
    let mut arabic = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        if is_arabic_letter(ch) {
            arabic += 1;
        } else if is_latin_letter(ch) {
            latin += 1;
        }
    }
    if arabic == 0 && latin == 0 {
        return None;
    }
    if arabic >= latin {
        language("ar")
    } else {
        language("en")
    }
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
    }

    #[test]
    fn detect_rejects_other_scripts_and_empty_text() {
        assert_eq!(detect("Привет"), None);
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

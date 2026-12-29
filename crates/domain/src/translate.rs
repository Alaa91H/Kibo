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

mod detect;
mod error;
mod swap;

pub use detect::detect;
#[allow(unused_imports)]
pub(crate) use detect::{
    Script, arabic_script_language, cyrillic_language, is_arabic_letter, is_latin_letter, script_of,
};
pub use error::{TranslateError, TranslationProvider};
pub use swap::{SwapError, SwapPlan, clean_input, clean_output, split_chunks, swap_direction};

#[cfg(test)]
mod tests;

//! DeepL provider: the free keyless web endpoint used by browser extensions.
//! No account, API key or token is needed.
//!
//! Request: `POST {ENDPOINT}` with JSON
//! `{"text":["..."],"source_lang":"en","target_lang":"es"}`. Reply:
//! `{"translations":[{"text":"..."}]}`.
//!
//! The endpoint silently returns the source text for unsupported language
//! codes, so this module checks a fixed supported-language table before it
//! sends anything. It is also rate-limited per IP (HTTP 429), which the
//! availability check reports.

use std::sync::Arc;

use domain::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "deepl";
pub const ENDPOINT: &str = "https://oneshot-free.www.deepl.com/v1/translate";

/// Client for the free DeepL web translation endpoint.
pub struct DeepL {
    transport: SharedTransport,
}

impl DeepL {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for DeepL {
    fn default() -> Self {
        Self::new()
    }
}

/// Map Kibo language codes to DeepL codes; `None` means DeepL does not
/// support the language. DeepL writes Chinese, Portuguese, Norwegian and
/// Filipino as `zh-Hans`/`zh-Hant`/`pt-BR`/`nb`/`tl`.
fn language_code(code: &str) -> Option<&'static str> {
    let mapped = match code {
        "ar" => "ar",
        "bg" => "bg",
        "cs" => "cs",
        "da" => "da",
        "de" => "de",
        "el" => "el",
        "en" => "en",
        "es" => "es",
        "et" => "et",
        "fi" => "fi",
        "fil" => "tl",
        "fr" => "fr",
        "he" => "he",
        "hu" => "hu",
        "id" => "id",
        "it" => "it",
        "ja" => "ja",
        "ko" => "ko",
        "lt" => "lt",
        "lv" => "lv",
        "nb" | "no" => "nb",
        "nl" => "nl",
        "pl" => "pl",
        "pt" => "pt-BR",
        "ro" => "ro",
        "ru" => "ru",
        "sk" => "sk",
        "sl" => "sl",
        "sv" => "sv",
        "th" => "th",
        "tr" => "tr",
        "uk" => "uk",
        "vi" => "vi",
        "zh" => "zh-Hans",
        "zh-tw" => "zh-Hant",
        _ => return None,
    };
    Some(mapped)
}

fn short(text: &str) -> String {
    let one_line: String = text
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect();
    one_line.trim().chars().take(160).collect()
}

fn parse_reply(reply: &HttpResponse) -> Result<String, TranslateError> {
    let parsed: Result<Value, _> = serde_json::from_str(&reply.body);
    if !(200..300).contains(&reply.status) {
        let message = match &parsed {
            Ok(value) => value
                .get("message")
                .or_else(|| value.get("error"))
                .and_then(|error| {
                    error
                        .as_str()
                        .or_else(|| error.get("message").and_then(Value::as_str))
                })
                .map(short)
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| error_excerpt(&reply.body)),
            Err(_) => error_excerpt(&reply.body),
        };
        return Err(TranslateError::Http {
            status: reply.status,
            message,
        });
    }
    let value = parsed.map_err(|_| {
        TranslateError::Protocol(format!("DeepL returned non-JSON (HTTP {})", reply.status))
    })?;
    value
        .pointer("/translations/0/text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| TranslateError::Protocol("DeepL response has no translation".into()))
}

impl TranslationProvider for DeepL {
    fn id(&self) -> &'static str {
        ID
    }

    fn requires_network(&self) -> bool {
        true
    }

    fn translate(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
    ) -> Result<String, TranslateError> {
        let source_code = language_code(source.code).ok_or_else(|| {
            TranslateError::Protocol(format!("DeepL does not support language '{}'", source.code))
        })?;
        let target_code = language_code(target.code).ok_or_else(|| {
            TranslateError::Protocol(format!("DeepL does not support language '{}'", target.code))
        })?;
        let body = serde_json::json!({
            "text": [text],
            "source_lang": source_code,
            "target_lang": target_code,
        })
        .to_string();
        let reply = self.transport.post_json(ENDPOINT, &body)?;
        parse_reply(&reply)
    }
}

#[cfg(test)]
mod tests;

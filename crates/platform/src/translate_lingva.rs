//! Lingva provider (free online Google Translate front-end instance, no API
//! key, completion plan Phase 7). Request: `GET {base}/api/v1/{src}/{tgt}/{text}`.

use std::sync::Arc;

use domain::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::{url_encode, validate_endpoint};
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "lingva";

/// Public Lingva instance used when no `translation.libretranslate_url`-style
/// override is configured for this provider.
pub const DEFAULT_BASE_URL: &str = "https://lingva.ml";

/// Client for a Lingva instance.
pub struct Lingva {
    base_url: String,
    transport: SharedTransport,
}

impl Lingva {
    pub fn new() -> Self {
        Self::with_transport(DEFAULT_BASE_URL, Arc::new(UreqTransport::new()))
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self::with_transport(base_url, Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(base_url: impl Into<String>, transport: SharedTransport) -> Self {
        Self {
            base_url: base_url.into(),
            transport,
        }
    }
}

impl Default for Lingva {
    fn default() -> Self {
        Self::new()
    }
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
    let value: Value = match serde_json::from_str(&reply.body) {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&reply.status) => {
            return Err(TranslateError::Http {
                status: reply.status,
                message: error_excerpt(&reply.body),
            });
        }
        Err(_) => {
            return Err(TranslateError::Protocol(format!(
                "Lingva returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    if !(200..300).contains(&reply.status) {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .map(short)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "request failed".to_string());
        return Err(TranslateError::Http {
            status: reply.status,
            message,
        });
    }
    value
        .get("translation")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| TranslateError::Protocol("Lingva response has no translation".into()))
}

/// Lingva uses `zh` for Simplified Chinese, `zh_HANT` for Traditional
/// Chinese, `tl` for Filipino and `iw` for Hebrew.
fn language_code(code: &str) -> &str {
    match code {
        "zh" => "zh",
        "zh-tw" => "zh_HANT",
        "fil" => "tl",
        "he" => "iw",
        _ => code,
    }
}

impl TranslationProvider for Lingva {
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
        validate_endpoint(&self.base_url)?;
        let base = self.base_url.trim().trim_end_matches('/');
        let url = format!(
            "{base}/api/v1/{}/{}/{}",
            url_encode(language_code(source.code)),
            url_encode(language_code(target.code)),
            url_encode(text)
        );
        let reply = self.transport.get(&url)?;
        parse_reply(&reply)
    }
}

#[cfg(test)]
mod tests;

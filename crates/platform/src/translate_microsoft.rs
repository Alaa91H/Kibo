//! Microsoft Edge Translate provider: the free keyless `translatetext`
//! endpoint used by Edge and current translation extensions. No account,
//! token or cookie is needed.
//!
//! Request: `POST {ENDPOINT}?from={src}&to={tgt}&isEnterpriseClient=false`
//! with the JSON body `["text"]`. Reply:
//! `[{"translations":[{"text":"...","to":"es"}]}]`.

use std::sync::Arc;

use domain::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "microsoft";
pub const ENDPOINT: &str = "https://edge.microsoft.com/translate/translatetext";

/// Client for the free Microsoft Edge translation endpoint.
pub struct Microsoft {
    transport: SharedTransport,
}

impl Microsoft {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for Microsoft {
    fn default() -> Self {
        Self::new()
    }
}

/// Microsoft uses `zh-Hans`/`zh-Hant` for Chinese, `nb` for Norwegian and
/// keeps `fil` and `he` as-is.
fn language_code(code: &str) -> &str {
    match code {
        "zh" => "zh-Hans",
        "zh-tw" => "zh-Hant",
        "no" => "nb",
        _ => code,
    }
}

/// Build the request URL for one source/target pair.
pub fn build_url(source: &str, target: &str) -> String {
    format!(
        "{ENDPOINT}?from={}&to={}&isEnterpriseClient=false",
        url_encode(language_code(source)),
        url_encode(language_code(target))
    )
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
                .get("error")
                .and_then(|error| {
                    error
                        .as_str()
                        .or_else(|| error.get("message").and_then(Value::as_str))
                })
                .or_else(|| value.get("message").and_then(Value::as_str))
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
        TranslateError::Protocol(format!(
            "Microsoft returned non-JSON (HTTP {})",
            reply.status
        ))
    })?;
    value
        .get(0)
        .and_then(|item| item.pointer("/translations/0/text"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| TranslateError::Protocol("Microsoft response has no translation".into()))
}

impl TranslationProvider for Microsoft {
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
        let url = build_url(source.code, target.code);
        let body = serde_json::json!([text]).to_string();
        let reply = self.transport.post_json(&url, &body)?;
        parse_reply(&reply)
    }
}

#[cfg(test)]
mod tests;

//! LibreTranslate provider (self-hosted server, no API key required, TL-13).

use std::sync::Arc;

use domain::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::validate_endpoint;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport};

pub const ID: &str = "libretranslate";

/// Client for `POST {base_url}/translate`.
pub struct LibreTranslate {
    base_url: String,
    transport: SharedTransport,
}

impl LibreTranslate {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self::with_transport(base_url, Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(base_url: impl Into<String>, transport: SharedTransport) -> Self {
        Self {
            base_url: base_url.into(),
            transport,
        }
    }
}

fn parse_reply(reply: &HttpResponse) -> Result<String, TranslateError> {
    let value: Value = match serde_json::from_str(&reply.body) {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&reply.status) => {
            return Err(TranslateError::Http {
                status: reply.status,
                message: "request failed".into(),
            });
        }
        Err(_) => {
            return Err(TranslateError::Protocol(format!(
                "LibreTranslate returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    if !(200..300).contains(&reply.status) {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("request failed");
        return Err(TranslateError::Http {
            status: reply.status,
            message: message.to_string(),
        });
    }
    value
        .get("translatedText")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            TranslateError::Protocol("LibreTranslate response has no translatedText".into())
        })
}

impl TranslationProvider for LibreTranslate {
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
        let body = serde_json::json!({
            "q": text,
            "source": source.code,
            "target": target.code,
            "format": "text",
        })
        .to_string();
        let reply = self
            .transport
            .post_json(&format!("{base}/translate"), &body)?;
        parse_reply(&reply)
    }
}

#[cfg(test)]
mod tests;

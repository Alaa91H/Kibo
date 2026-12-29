//! MyMemory provider (network, no API key, 500-byte request limit, TL-11/TL-15).

use std::sync::Arc;

use domain::translate::{
    Language, TranslateError, TranslationProvider, clean_output, split_chunks,
};
use serde_json::Value;

use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport};

pub const ID: &str = "mymemory";

/// MyMemory accepts at most 500 bytes per `q`; keep a safety margin.
pub const MAX_CHUNK_BYTES: usize = 450;

pub const ENDPOINT: &str = "https://api.mymemory.translated.net/get";

/// Network translation source without an API key.
pub struct MyMemory {
    transport: SharedTransport,
}

impl MyMemory {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for MyMemory {
    fn default() -> Self {
        Self::new()
    }
}

fn response_status(value: &Value) -> Option<u64> {
    let status = value.get("responseStatus")?;
    status
        .as_u64()
        .or_else(|| status.as_str().and_then(|text| text.trim().parse().ok()))
}

fn short(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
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
                "MyMemory returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    let code = response_status(&value).ok_or_else(|| {
        TranslateError::Protocol("MyMemory response has no responseStatus".into())
    })?;
    if !(200..300).contains(&reply.status) || code != 200 {
        let detail = value
            .get("responseDetails")
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .unwrap_or("request failed");
        let status = if (200..300).contains(&reply.status) {
            u16::try_from(code).unwrap_or(500)
        } else {
            reply.status
        };
        return Err(TranslateError::Http {
            status,
            message: short(detail, 160),
        });
    }
    let text = value
        .pointer("/responseData/translatedText")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            TranslateError::Protocol("MyMemory response has no translatedText".into())
        })?;
    // MyMemory reports quota/limit problems as HTTP 200 with a warning text.
    if text.contains("MYMEMORY WARNING") || text.contains("QUERY LENGTH LIMIT EXCEEDED") {
        return Err(TranslateError::Protocol(format!(
            "MyMemory refused the request: {}",
            short(text, 160)
        )));
    }
    Ok(text.to_string())
}

/// MyMemory expects `zh-CN`/`zh-TW` for Chinese and `tl` for Filipino.
fn language_code(code: &str) -> &str {
    match code {
        "zh" => "zh-CN",
        "zh-tw" => "zh-TW",
        "fil" => "tl",
        _ => code,
    }
}

impl TranslationProvider for MyMemory {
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
        let chunks = split_chunks(text, MAX_CHUNK_BYTES);
        if chunks.is_empty() {
            return Err(TranslateError::EmptyInput);
        }
        let mut parts = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            let url = format!(
                "{ENDPOINT}?q={}&langpair={}|{}",
                url_encode(chunk),
                language_code(source.code),
                language_code(target.code)
            );
            let reply = self.transport.get(&url)?;
            parts.push(parse_reply(&reply)?);
        }
        Ok(clean_output(&parts.join(" "), usize::MAX))
    }

    fn translate_cancellable(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<String, TranslateError> {
        let chunks = split_chunks(text, MAX_CHUNK_BYTES);
        if chunks.is_empty() {
            return Err(TranslateError::EmptyInput);
        }
        let mut parts = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            // Real cancellation: a long text split into several requests stops
            // before the next chunk is sent.
            if cancelled() {
                return Err(TranslateError::Cancelled);
            }
            let url = format!(
                "{ENDPOINT}?q={}&langpair={}|{}",
                url_encode(chunk),
                language_code(source.code),
                language_code(target.code)
            );
            let reply = self.transport.get(&url)?;
            parts.push(parse_reply(&reply)?);
        }
        if cancelled() {
            return Err(TranslateError::Cancelled);
        }
        Ok(clean_output(&parts.join(" "), usize::MAX))
    }
}

#[cfg(test)]
mod tests;

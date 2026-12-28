//! Google Translate provider: the free keyless web endpoint used by browser
//! extensions and dictionaries. No account, API key or cookie is needed.
//!
//! Request: `POST {ENDPOINT}?client=dict-chrome-ex&sl={src}&tl={tgt}` with the
//! form body `q={text}`. Reply for an explicit source is a JSON array of
//! translated strings (`["hola"]`); the automatic-source form nests
//! `[text, detected]` pairs and is accepted too.
//!
//! This is an unofficial endpoint with per-IP rate limits; the availability
//! check reports HTTP 429/403 honestly instead of hiding it.

use std::sync::Arc;

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "google";
pub const ENDPOINT: &str = "https://translate.googleapis.com/translate_a/t";

/// Client for the free Google web translation endpoint.
pub struct Google {
    transport: SharedTransport,
}

impl Google {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for Google {
    fn default() -> Self {
        Self::new()
    }
}

/// Google uses `zh-CN`/`zh-TW` for Chinese; `fil` and `he` are accepted as-is.
fn language_code(code: &str) -> &str {
    match code {
        "zh" => "zh-CN",
        "zh-tw" => "zh-TW",
        _ => code,
    }
}

/// Build the fixed request URL for one source/target pair.
pub fn build_url(source: &str, target: &str) -> String {
    format!(
        "{ENDPOINT}?client=dict-chrome-ex&sl={}&tl={}",
        url_encode(language_code(source)),
        url_encode(language_code(target))
    )
}

/// Build the form body for one text.
pub fn build_form(text: &str) -> String {
    format!("q={}", url_encode(text))
}

fn short(text: &str) -> String {
    let one_line: String = text
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect();
    one_line.trim().chars().take(160).collect()
}

fn parse_text(value: &Value) -> Option<String> {
    let items = value.as_array()?;
    let mut out = String::new();
    for item in items {
        match item {
            Value::String(text) => out.push_str(text),
            Value::Array(parts) => {
                if let Some(text) = parts.first().and_then(Value::as_str) {
                    out.push_str(text);
                }
            }
            _ => {}
        }
    }
    Some(out)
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
        TranslateError::Protocol(format!("Google returned non-JSON (HTTP {})", reply.status))
    })?;
    let text = parse_text(&value).ok_or_else(|| {
        TranslateError::Protocol("Google returned an unexpected JSON shape".into())
    })?;
    if text.trim().is_empty() {
        return Err(TranslateError::Protocol(
            "Google response has no translation".into(),
        ));
    }
    Ok(text)
}

impl TranslationProvider for Google {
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
        let body = build_form(text);
        let reply = self.transport.post_form(&url, &body)?;
        parse_reply(&reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translate_http::HttpTransport;
    use std::sync::Mutex;

    struct FakeTransport {
        reply: HttpResponse,
        calls: Mutex<Vec<(String, String)>>,
    }

    impl FakeTransport {
        fn new(status: u16, body: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: HttpResponse {
                    status,
                    body: body.into(),
                },
                calls: Mutex::new(Vec::new()),
            })
        }
    }

    impl HttpTransport for FakeTransport {
        fn post_json(&self, _url: &str, _body: &str) -> Result<HttpResponse, TranslateError> {
            Err(TranslateError::Protocol("JSON POST not expected".into()))
        }
        fn post_form(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError> {
            self.calls
                .lock()
                .expect("lock")
                .push((url.into(), body.into()));
            Ok(self.reply.clone())
        }
        fn get(&self, _url: &str) -> Result<HttpResponse, TranslateError> {
            Err(TranslateError::Protocol("GET not expected".into()))
        }
    }

    fn lang(code: &str) -> &'static Language {
        kibo_core::translate::language(code).expect("language")
    }

    #[test]
    fn posts_form_to_fixed_endpoint_and_reads_translation() {
        let fake = FakeTransport::new(200, r#"["مرحبًا"]"#);
        let provider = Google::with_transport(fake.clone());
        assert_eq!(provider.id(), "google");
        assert!(provider.requires_network());
        let text = provider
            .translate("hello world", lang("en"), lang("ar"))
            .expect("translation");
        assert_eq!(text, "مرحبًا");
        let calls = fake.calls.lock().expect("lock");
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0].0,
            "https://translate.googleapis.com/translate_a/t?client=dict-chrome-ex&sl=en&tl=ar"
        );
        assert_eq!(calls[0].1, "q=hello%20world");
    }

    #[test]
    fn maps_chinese_and_accepts_nested_auto_pairs() {
        assert!(build_url("en", "zh").contains("tl=zh-CN"));
        assert!(build_url("en", "zh-tw").contains("tl=zh-TW"));
        assert!(build_url("en", "fil").contains("tl=fil"));
        assert!(build_url("en", "he").contains("tl=he"));
        let fake = FakeTransport::new(200, r#"[["Hola", "en"]]"#);
        let provider = Google::with_transport(fake);
        assert_eq!(
            provider
                .translate("hello", lang("en"), lang("es"))
                .expect("translation"),
            "Hola"
        );
    }

    #[test]
    fn reports_http_and_protocol_errors() {
        let fake = FakeTransport::new(429, "<html>Too Many Requests</html>");
        let provider = Google::with_transport(fake);
        let err = provider
            .translate("hello", lang("en"), lang("es"))
            .expect_err("must fail");
        assert!(matches!(err, TranslateError::Http { status: 429, .. }));
        let fake = FakeTransport::new(200, r#"{"unexpected":true}"#);
        let provider = Google::with_transport(fake);
        let err = provider
            .translate("hello", lang("en"), lang("es"))
            .expect_err("must fail");
        assert!(matches!(err, TranslateError::Protocol(_)));
        let fake = FakeTransport::new(200, "[]");
        let provider = Google::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
        let fake = FakeTransport::new(200, "not json");
        let provider = Google::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
    }
}

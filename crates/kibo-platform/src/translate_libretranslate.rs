//! LibreTranslate provider (self-hosted server, no API key required, TL-13).

use std::sync::Arc;

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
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
        fn post_json(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError> {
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

    fn ar() -> &'static Language {
        kibo_core::translate::language("ar").expect("ar")
    }
    fn en() -> &'static Language {
        kibo_core::translate::language("en").expect("en")
    }

    #[test]
    fn posts_json_to_translate_endpoint_and_reads_text() {
        let fake = FakeTransport::new(200, r#"{"translatedText":"Hello world"}"#);
        let provider = LibreTranslate::with_transport("http://127.0.0.1:5555/", fake.clone());
        let text = provider
            .translate("مرحبا بالعالم", ar(), en())
            .expect("translation");
        assert_eq!(text, "Hello world");
        let calls = fake.calls.lock().expect("lock");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "http://127.0.0.1:5555/translate");
        let body: Value = serde_json::from_str(&calls[0].1).expect("request JSON");
        assert_eq!(body["q"], "مرحبا بالعالم");
        assert_eq!(body["source"], "ar");
        assert_eq!(body["target"], "en");
        assert_eq!(body["format"], "text");
    }

    #[test]
    fn server_error_status_is_reported_with_its_message() {
        let fake = FakeTransport::new(400, r#"{"error":"bad input"}"#);
        let provider = LibreTranslate::with_transport("https://translate.example", fake);
        let err = provider.translate("x", ar(), en()).expect_err("must fail");
        assert_eq!(
            err,
            TranslateError::Http {
                status: 400,
                message: "bad input".into()
            }
        );
    }

    #[test]
    fn malformed_replies_are_protocol_errors() {
        let fake = FakeTransport::new(200, "<html>not json</html>");
        let provider = LibreTranslate::with_transport("https://translate.example", fake);
        assert!(matches!(
            provider.translate("x", ar(), en()),
            Err(TranslateError::Protocol(_))
        ));
        let fake = FakeTransport::new(200, r#"{"result":[]}"#);
        let provider = LibreTranslate::with_transport("https://translate.example", fake);
        let err = provider.translate("x", ar(), en()).expect_err("must fail");
        assert!(err.to_string().contains("translatedText"));
        let fake = FakeTransport::new(502, "Bad Gateway");
        let provider = LibreTranslate::with_transport("https://translate.example", fake);
        assert!(matches!(
            provider.translate("x", ar(), en()),
            Err(TranslateError::Http { status: 502, .. })
        ));
    }

    #[test]
    fn remote_plain_http_is_refused_before_any_request() {
        let fake = FakeTransport::new(200, r#"{"translatedText":"nope"}"#);
        let provider = LibreTranslate::with_transport("http://example.com", fake.clone());
        let err = provider.translate("x", ar(), en()).expect_err("must fail");
        assert!(matches!(err, TranslateError::Config(_)));
        assert!(fake.calls.lock().expect("lock").is_empty());
    }
}

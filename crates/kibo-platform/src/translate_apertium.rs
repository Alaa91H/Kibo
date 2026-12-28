//! Apertium provider: the official free keyless rule-based translation API
//! (`https://apertium.org/apy`). No account or key is needed.
//!
//! Request: `GET {ENDPOINT}?q={text}&langpair={src}|{tgt}`. Reply:
//! `{"responseData":{"translatedText":"..."},"responseStatus":200}`.
//!
//! Coverage is limited to the language pairs installed on the server (for
//! example English–Spanish); an unsupported pair returns the server's clear
//! "pair is not installed" error instead of a wrong translation.

use std::sync::Arc;

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "apertium";
pub const ENDPOINT: &str = "https://apertium.org/apy/translate";

/// Client for the public Apertium APY service.
pub struct Apertium {
    transport: SharedTransport,
}

impl Apertium {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for Apertium {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the GET request URL for one text and language pair.
pub fn build_url(source: &str, target: &str, text: &str) -> String {
    let pair = url_encode(&format!("{source}|{target}"));
    format!("{ENDPOINT}?q={}&langpair={pair}", url_encode(text))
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
    let value = match parsed {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&reply.status) => {
            return Err(TranslateError::Http {
                status: reply.status,
                message: error_excerpt(&reply.body),
            });
        }
        Err(_) => {
            return Err(TranslateError::Protocol(format!(
                "Apertium returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    let code = value
        .get("responseStatus")
        .and_then(|status| {
            status
                .as_u64()
                .or_else(|| status.as_str().and_then(|text| text.trim().parse().ok()))
        })
        .unwrap_or(if (200..300).contains(&reply.status) {
            200
        } else {
            u64::from(reply.status)
        });
    if !(200..300).contains(&reply.status) || !(200..300).contains(&code) {
        let detail = value
            .get("explanation")
            .or_else(|| value.get("message"))
            .or_else(|| value.get("responseDetails"))
            .and_then(Value::as_str)
            .map(short)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "request failed".to_string());
        return Err(TranslateError::Http {
            status: if (200..300).contains(&reply.status) {
                u16::try_from(code).unwrap_or(500)
            } else {
                reply.status
            },
            message: detail,
        });
    }
    value
        .pointer("/responseData/translatedText")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| TranslateError::Protocol("Apertium response has no translation".into()))
}

impl TranslationProvider for Apertium {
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
        let url = build_url(source.code, target.code, text);
        let reply = self.transport.get(&url)?;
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
        urls: Mutex<Vec<String>>,
    }

    impl FakeTransport {
        fn new(status: u16, body: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: HttpResponse {
                    status,
                    body: body.into(),
                },
                urls: Mutex::new(Vec::new()),
            })
        }
    }

    impl HttpTransport for FakeTransport {
        fn post_json(&self, _url: &str, _body: &str) -> Result<HttpResponse, TranslateError> {
            Err(TranslateError::Protocol("POST not expected".into()))
        }
        fn get(&self, url: &str) -> Result<HttpResponse, TranslateError> {
            self.urls.lock().expect("lock").push(url.into());
            Ok(self.reply.clone())
        }
    }

    fn lang(code: &str) -> &'static Language {
        kibo_core::translate::language(code).expect("language")
    }

    #[test]
    fn builds_encoded_request_and_reads_translation() {
        let fake = FakeTransport::new(
            200,
            r#"{"responseData":{"translatedText":"hola"},"responseDetails":null,"responseStatus":200}"#,
        );
        let provider = Apertium::with_transport(fake.clone());
        assert_eq!(provider.id(), "apertium");
        assert!(provider.requires_network());
        let text = provider
            .translate("hello world", lang("en"), lang("es"))
            .expect("translation");
        assert_eq!(text, "hola");
        let urls = fake.urls.lock().expect("lock");
        assert_eq!(urls.len(), 1);
        assert_eq!(
            urls[0],
            "https://apertium.org/apy/translate?q=hello%20world&langpair=en%7Ces"
        );
    }

    #[test]
    fn reports_missing_pairs_and_http_errors() {
        let fake = FakeTransport::new(
            400,
            r#"{"status":"error","code":400,"message":"Bad Request","explanation":"That pair is not installed"}"#,
        );
        let provider = Apertium::with_transport(fake);
        let err = provider
            .translate("hello", lang("en"), lang("ar"))
            .expect_err("must fail");
        assert_eq!(
            err,
            TranslateError::Http {
                status: 400,
                message: "That pair is not installed".into()
            }
        );
        let fake = FakeTransport::new(503, "Service Unavailable");
        let provider = Apertium::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Http { status: 503, .. })
        ));
        let fake = FakeTransport::new(200, r#"{"responseStatus":200,"responseData":{}}"#);
        let provider = Apertium::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
        let fake = FakeTransport::new(200, "not json");
        let provider = Apertium::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
    }
}

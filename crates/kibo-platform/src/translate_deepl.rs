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

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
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

    fn lang(code: &str) -> &'static Language {
        kibo_core::translate::language(code).expect("language")
    }

    #[test]
    fn posts_json_with_lowercase_codes_and_reads_translation() {
        let fake = FakeTransport::new(
            200,
            r#"{"translations":[{"detected_source_language":"en","text":"مرحبًا"}]}"#,
        );
        let provider = DeepL::with_transport(fake.clone());
        assert_eq!(provider.id(), "deepl");
        assert!(provider.requires_network());
        let text = provider
            .translate("hello", lang("en"), lang("ar"))
            .expect("translation");
        assert_eq!(text, "مرحبًا");
        let calls = fake.calls.lock().expect("lock");
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0].0,
            "https://oneshot-free.www.deepl.com/v1/translate"
        );
        let body: Value = serde_json::from_str(&calls[0].1).expect("request JSON");
        assert_eq!(body["text"][0], "hello");
        assert_eq!(body["source_lang"], "en");
        assert_eq!(body["target_lang"], "ar");
    }

    #[test]
    fn maps_regional_codes_and_rejects_unsupported_languages() {
        assert_eq!(language_code("zh"), Some("zh-Hans"));
        assert_eq!(language_code("zh-tw"), Some("zh-Hant"));
        assert_eq!(language_code("pt"), Some("pt-BR"));
        assert_eq!(language_code("no"), Some("nb"));
        assert_eq!(language_code("fil"), Some("tl"));
        assert_eq!(language_code("ur"), None);
        let fake = FakeTransport::new(200, r#"{"translations":[{"text":"x"}]}"#);
        let provider = DeepL::with_transport(fake.clone());
        let err = provider
            .translate("hello", lang("en"), lang("ur"))
            .expect_err("unsupported target");
        assert!(matches!(err, TranslateError::Protocol(_)));
        assert!(fake.calls.lock().expect("lock").is_empty());
    }

    #[test]
    fn reports_http_and_protocol_errors() {
        let fake = FakeTransport::new(429, r#"{"message":"Too many requests"}"#);
        let provider = DeepL::with_transport(fake);
        let err = provider
            .translate("hello", lang("en"), lang("es"))
            .expect_err("must fail");
        assert_eq!(
            err,
            TranslateError::Http {
                status: 429,
                message: "Too many requests".into()
            }
        );
        let fake = FakeTransport::new(200, r#"{"translations":[]}"#);
        let provider = DeepL::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
        let fake = FakeTransport::new(200, "not json");
        let provider = DeepL::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
    }
}

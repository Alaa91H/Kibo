//! Microsoft Edge Translate provider: the free keyless `translatetext`
//! endpoint used by Edge and current translation extensions. No account,
//! token or cookie is needed.
//!
//! Request: `POST {ENDPOINT}?from={src}&to={tgt}&isEnterpriseClient=false`
//! with the JSON body `["text"]`. Reply:
//! `[{"translations":[{"text":"...","to":"es"}]}]`.

use std::sync::Arc;

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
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
    fn posts_json_array_and_reads_translation() {
        let fake = FakeTransport::new(200, r#"[{"translations":[{"text":"مرحبا","to":"ar"}]}]"#);
        let provider = Microsoft::with_transport(fake.clone());
        assert_eq!(provider.id(), "microsoft");
        assert!(provider.requires_network());
        let text = provider
            .translate("hello", lang("en"), lang("ar"))
            .expect("translation");
        assert_eq!(text, "مرحبا");
        let calls = fake.calls.lock().expect("lock");
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0].0,
            "https://edge.microsoft.com/translate/translatetext?from=en&to=ar&isEnterpriseClient=false"
        );
        assert_eq!(calls[0].1, r#"["hello"]"#);
    }

    #[test]
    fn maps_chinese_and_norwegian_codes() {
        assert!(build_url("en", "zh").contains("to=zh-Hans"));
        assert!(build_url("en", "zh-tw").contains("to=zh-Hant"));
        assert!(build_url("en", "no").contains("to=nb"));
        assert!(build_url("en", "fil").contains("to=fil"));
        assert!(build_url("en", "he").contains("to=he"));
    }

    #[test]
    fn reports_http_and_protocol_errors() {
        let fake = FakeTransport::new(400, r#"{"error":{"message":"bad code"}}"#);
        let provider = Microsoft::with_transport(fake);
        let err = provider
            .translate("hello", lang("en"), lang("es"))
            .expect_err("must fail");
        assert_eq!(
            err,
            TranslateError::Http {
                status: 400,
                message: "bad code".into()
            }
        );
        let fake = FakeTransport::new(200, r#"[{"translations":[]}]"#);
        let provider = Microsoft::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
        let fake = FakeTransport::new(200, "not json");
        let provider = Microsoft::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", lang("en"), lang("es")),
            Err(TranslateError::Protocol(_))
        ));
    }
}

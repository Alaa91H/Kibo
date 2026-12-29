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
    domain::translate::language(code).expect("language")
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

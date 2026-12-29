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
    domain::translate::language(code).expect("language")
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

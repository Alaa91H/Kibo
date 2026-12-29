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
    domain::translate::language("ar").expect("ar")
}
fn en() -> &'static Language {
    domain::translate::language("en").expect("en")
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

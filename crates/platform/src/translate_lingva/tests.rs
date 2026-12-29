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

fn ar() -> &'static Language {
    domain::translate::language("ar").expect("ar")
}
fn en() -> &'static Language {
    domain::translate::language("en").expect("en")
}

#[test]
fn builds_encoded_get_request_and_reads_translation() {
    let fake = FakeTransport::new(200, r#"{"translation":"Hello world"}"#);
    let provider = Lingva::with_transport("http://127.0.0.1:5555/", fake.clone());
    assert_eq!(provider.id(), "lingva");
    assert!(provider.requires_network());
    let text = provider
        .translate("مرحبا بالعالم", ar(), en())
        .expect("translation");
    assert_eq!(text, "Hello world");
    let urls = fake.urls.lock().expect("lock");
    assert_eq!(urls.len(), 1);
    assert_eq!(
        urls[0],
        "http://127.0.0.1:5555/api/v1/ar/en/%D9%85%D8%B1%D8%AD%D8%A8%D8%A7%20%D8%A8%D8%A7%D9%84%D8%B9%D8%A7%D9%84%D9%85"
    );
}

#[test]
fn rate_limit_and_server_errors_are_http_errors() {
    let fake = FakeTransport::new(429, r#"{"error":"too many requests"}"#);
    let provider = Lingva::with_transport("https://lingva.example", fake);
    let err = provider.translate("x", ar(), en()).expect_err("must fail");
    assert_eq!(
        err,
        TranslateError::Http {
            status: 429,
            message: "too many requests".into()
        }
    );
    let fake = FakeTransport::new(500, "oops\nplain text");
    let provider = Lingva::with_transport("https://lingva.example", fake);
    assert_eq!(
        provider.translate("x", ar(), en()).expect_err("must fail"),
        TranslateError::Http {
            status: 500,
            message: "oops plain text".into()
        }
    );
}

#[test]
fn maps_lingva_chinese_filipino_and_hebrew_codes() {
    let fake = FakeTransport::new(200, r#"{"translation":"ok"}"#);
    let provider = Lingva::with_transport("http://127.0.0.1:5555", fake.clone());
    let lang = |code| domain::translate::language(code).expect("language");
    for target in ["zh", "zh-tw", "fil", "he"] {
        provider
            .translate("hello", en(), lang(target))
            .expect("translation");
    }
    let urls = fake.urls.lock().expect("lock");
    assert_eq!(urls[0], "http://127.0.0.1:5555/api/v1/en/zh/hello");
    assert_eq!(urls[1], "http://127.0.0.1:5555/api/v1/en/zh_HANT/hello");
    assert_eq!(urls[2], "http://127.0.0.1:5555/api/v1/en/tl/hello");
    assert_eq!(urls[3], "http://127.0.0.1:5555/api/v1/en/iw/hello");
}

#[test]
fn malformed_replies_are_protocol_errors() {
    let fake = FakeTransport::new(200, "<html>not json</html>");
    let provider = Lingva::with_transport("https://lingva.example", fake);
    let err = provider.translate("x", ar(), en()).expect_err("must fail");
    assert!(matches!(err, TranslateError::Protocol(_)));
    let fake = FakeTransport::new(200, r#"{"data":"missing"}"#);
    let provider = Lingva::with_transport("https://lingva.example", fake);
    let err = provider.translate("x", ar(), en()).expect_err("must fail");
    assert!(err.to_string().contains("no translation"));
}

#[test]
fn remote_plain_http_is_refused_before_any_request() {
    let fake = FakeTransport::new(200, r#"{"translation":"nope"}"#);
    let provider = Lingva::with_transport("http://example.com", fake.clone());
    let err = provider.translate("x", ar(), en()).expect_err("must fail");
    assert!(matches!(err, TranslateError::Config(_)));
    assert!(fake.urls.lock().expect("lock").is_empty());
}

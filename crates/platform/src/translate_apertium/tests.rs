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
    domain::translate::language(code).expect("language")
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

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

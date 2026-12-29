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
        self.urls.lock().expect("lock").push(url.to_string());
        Ok(self.reply.clone())
    }
}

fn lang(code: &str) -> &'static Language {
    domain::translate::language(code).expect("language")
}

#[test]
fn request_url_uses_the_documented_api_shape() {
    let url = build_url("https://mozhi.example/", "en", "ar", "hello world");
    assert_eq!(
        url,
        "https://mozhi.example/api/translate?engine=google&from=en&to=ar&text=hello%20world"
    );
    assert_eq!(ID, "mozhi");
    let provider = Mozhi::new();
    assert_eq!(provider.id(), "mozhi");
    assert!(provider.requires_network());
    assert_eq!(DEFAULT_BASE_URL, "https://mozhi.adminforge.de");
    let yandex = Mozhi::yandex_with_base_url(DEFAULT_BASE_URL);
    assert_eq!(yandex.id(), "yandex");
    assert!(yandex.requires_network());
}

#[test]
fn url_maps_chinese_and_filipino_codes_per_engine() {
    let zh = build_url("https://mozhi.example", "en", "zh", "hello");
    let tw = build_url("https://mozhi.example", "en", "zh-tw", "hello");
    let fil = build_url("https://mozhi.example", "en", "fil", "hello");
    assert!(zh.contains("to=zh-CN"), "{zh}");
    assert!(tw.contains("to=zh-TW"), "{tw}");
    assert!(fil.contains("to=tl"), "{fil}");
    let yandex = build_url_for(
        YANDEX_ENGINE,
        "https://mozhi.example",
        "en",
        "zh-tw",
        "hello",
    );
    assert!(yandex.contains("engine=yandex"), "{yandex}");
    assert!(yandex.contains("to=zh&"), "{yandex}");
    let yandex_fil = build_url_for(YANDEX_ENGINE, "https://mozhi.example", "en", "fil", "hi");
    assert!(yandex_fil.contains("to=tl"), "{yandex_fil}");
}

#[test]
fn extra_mozhi_engines_build_urls_and_report_their_own_ids() {
    for (engine, id) in [
        (DUCKDUCKGO_ENGINE, DUCKDUCKGO_ID),
        (REVERSO_ENGINE, REVERSO_ID),
        (LIBRE_ENGINE, LIBRE_ID),
    ] {
        let url = build_url_for(engine, "https://mozhi.example", "en", "es", "hello");
        assert!(
            url.starts_with(&format!(
                "https://mozhi.example/api/translate?engine={engine}&from=en&to=es&text=hello"
            )),
            "{url}"
        );
        let transport = FakeTransport::new(
            200,
            &format!(r#"{{"engine":"{engine}","translated-text":"hola"}}"#),
        );
        let provider = Mozhi::with_engine(id, engine, "https://mozhi.example", transport);
        assert_eq!(provider.id(), id);
        assert_eq!(
            provider
                .translate("hello", lang("en"), lang("es"))
                .expect("translation"),
            "hola"
        );
    }
    assert_eq!(
        Mozhi::duckduckgo_with_base_url("https://mozhi.example").id(),
        DUCKDUCKGO_ID
    );
    assert_eq!(
        Mozhi::reverso_with_base_url("https://mozhi.example").id(),
        REVERSO_ID
    );
    assert_eq!(
        Mozhi::libre_with_base_url("https://mozhi.example").id(),
        LIBRE_ID
    );
}

#[test]
fn yandex_provider_uses_yandex_engine_and_reads_reply() {
    let transport = FakeTransport::new(200, r#"{"engine":"yandex","translated-text":"hola"}"#);
    // Build through the same engine path with the fake transport.
    let provider = Mozhi::with_engine(
        YANDEX_ID,
        YANDEX_ENGINE,
        "https://mozhi.example",
        transport.clone(),
    );
    assert_eq!(provider.id(), "yandex");
    assert_eq!(
        provider
            .translate("hello", lang("en"), lang("es"))
            .expect("translation"),
        "hola"
    );
    let urls = transport.urls.lock().expect("lock");
    assert!(urls[0].starts_with("https://mozhi.example/api/translate?engine=yandex&"));
}

#[test]
fn translate_reads_translated_text_and_handles_errors() {
    let transport = FakeTransport::new(
        200,
        r#"{"translated-text":"مرحبا","detected":{"lang":"en"},"source_language":"en"}"#,
    );
    let provider = Mozhi::with_transport("https://mozhi.example", transport.clone());
    let out = provider
        .translate("hello", lang("en"), lang("ar"))
        .expect("translation");
    assert_eq!(out, "مرحبا");
    {
        let urls = transport.urls.lock().expect("lock");
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://mozhi.example/api/translate?"));
        assert!(urls[0].contains("from=en"));
        assert!(urls[0].contains("to=ar"));
        assert!(urls[0].contains("text=hello"));
    }
    // List form is accepted too.
    let list = FakeTransport::new(200, r#"[{"translated-text":"bonjour"}]"#);
    let provider = Mozhi::with_transport("https://mozhi.example", list);
    assert_eq!(
        provider
            .translate("hello", lang("en"), lang("fr"))
            .expect("list"),
        "bonjour"
    );
    // HTTP error with JSON message.
    let failed = FakeTransport::new(429, r#"{"error":"rate limit"}"#);
    let provider = Mozhi::with_transport("https://mozhi.example", failed);
    let err = provider
        .translate("hello", lang("en"), lang("ar"))
        .expect_err("error");
    assert!(err.to_string().contains("rate limit"), "{err}");
    // Missing field.
    let empty = FakeTransport::new(200, r#"{"unexpected":true}"#);
    let provider = Mozhi::with_transport("https://mozhi.example", empty);
    assert!(provider.translate("hello", lang("en"), lang("ar")).is_err());
}

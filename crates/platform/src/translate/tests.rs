use super::*;

struct EchoProvider {
    network: bool,
    reply: Result<String, TranslateError>,
}

impl EchoProvider {
    fn new(reply: &str) -> Self {
        Self {
            network: true,
            reply: Ok(reply.into()),
        }
    }
}

impl TranslationProvider for EchoProvider {
    fn id(&self) -> &'static str {
        "echo"
    }
    fn requires_network(&self) -> bool {
        self.network
    }
    fn translate(
        &self,
        _text: &str,
        source: &Language,
        target: &Language,
    ) -> Result<String, TranslateError> {
        let _ = (source, target);
        self.reply.clone()
    }
}

fn run_echo(
    text: &str,
    source: Option<&str>,
    target: &str,
    reply: &str,
) -> Result<Outcome, TranslateError> {
    let provider = EchoProvider::new(reply);
    run(Request {
        text,
        source,
        target,
        provider: &provider,
        consent: true,
    })
}

#[test]
fn validate_endpoint_allows_https_and_local_http_only() {
    for ok in [
        "https://translate.example",
        "https://translate.example:8443/api",
        "http://localhost:5000",
        "http://127.0.0.1:5000/",
        "http://[::1]:5000",
    ] {
        assert!(validate_endpoint(ok).is_ok(), "should accept {ok}");
    }
    for bad in [
        "http://example.com",
        "http://localhost.evil.com",
        "http://192.168.1.5:5000",
        "ftp://example.com",
        "https://user:pass@example.com",
        "https://example.com/a b",
        "",
        "https://",
        "http://",
        "http://[::1",
        "http://[::1].evil.com",
        "http://[::1]x:5000",
        "http://localhost:port",
    ] {
        assert!(validate_endpoint(bad).is_err(), "should reject {bad}");
    }
}

#[test]
fn url_encode_encodes_utf8_and_reserved_characters() {
    assert_eq!(url_encode("a b&c=~-_.Z"), "a%20b%26c%3D~-_.Z");
    assert_eq!(url_encode("مرحبا"), "%D9%85%D8%B1%D8%AD%D8%A8%D8%A7");
    assert_eq!(url_encode("line1\nline2"), "line1%0Aline2");
}

#[test]
fn run_detects_source_and_cleans_output() {
    let outcome = run_echo("  مرحبا بالعالم\t", None, "en", "Hello\nworld\u{0007}").expect("run");
    assert_eq!(outcome.text, "Hello world");
    assert_eq!(outcome.source.code, "ar");
    assert_eq!(outcome.target.code, "en");
    assert_eq!(outcome.provider, "echo");
    let outcome = run_echo("Hello", Some("auto"), "ar", "مرحبا").expect("run");
    assert_eq!(outcome.source.code, "en");
    assert_eq!(outcome.target.code, "ar");
    let outcome = run_echo("Hello", Some("en"), "fr", "Bonjour").expect("run");
    assert_eq!(outcome.source.code, "en");
    assert_eq!(outcome.target.code, "fr");
}

#[test]
fn run_rejects_bad_input_and_unknown_languages() {
    assert_eq!(
        run_echo(" \t\n", None, "en", "x"),
        Err(TranslateError::EmptyInput)
    );
    assert_eq!(
        run_echo("123 !!!", None, "en", "x"),
        Err(TranslateError::UndetectedSource)
    );
    assert!(matches!(
        run_echo("hello", None, "xx", "x"),
        Err(TranslateError::UnknownLanguage(_))
    ));
    assert!(matches!(
        run_echo("hello", Some("xx"), "en", "x"),
        Err(TranslateError::UnknownLanguage(_))
    ));
    assert_eq!(
        run_echo("hello", Some("en"), "en", "x"),
        Err(TranslateError::SameLanguage("en".into()))
    );
}

#[test]
fn run_requires_consent_for_network_providers() {
    let provider = EchoProvider::new("Hello");
    let err = run(Request {
        text: "مرحبا",
        source: None,
        target: "en",
        provider: &provider,
        consent: false,
    })
    .expect_err("consent required");
    assert_eq!(
        err,
        TranslateError::Consent {
            provider: "echo".into()
        }
    );
    let mut local = EchoProvider::new("Hello");
    local.network = false;
    let outcome = run(Request {
        text: "مرحبا",
        source: None,
        target: "en",
        provider: &local,
        consent: false,
    })
    .expect("local provider needs no consent");
    assert_eq!(outcome.text, "Hello");
}

#[test]
fn run_reports_empty_or_failed_provider_replies() {
    let err = run_echo("hello", None, "ar", " \n\u{0007}").expect_err("empty reply");
    assert!(matches!(err, TranslateError::Protocol(_)));

    let provider = EchoProvider {
        network: true,
        reply: Err(TranslateError::Http {
            status: 429,
            message: "slow down".into(),
        }),
    };
    let err = run(Request {
        text: "hello",
        source: None,
        target: "ar",
        provider: &provider,
        consent: true,
    })
    .expect_err("provider failure");
    assert!(matches!(err, TranslateError::Http { status: 429, .. }));
}

#[test]
fn provider_from_config_validates_ids_and_urls() {
    for id in domain::translate::PROVIDER_IDS {
        let url = (*id == "libretranslate").then_some("http://127.0.0.1:5000");
        let provider = provider_from_config(id, url)
            .unwrap_or_else(|err| panic!("provider {id} must build: {err}"));
        assert_eq!(provider.id(), *id);
        assert!(provider.requires_network());
    }
    let provider = provider_from_config("mymemory", None).expect("mymemory");
    assert_eq!(provider.id(), "mymemory");
    assert!(provider.requires_network());
    for id in ["google", "microsoft", "deepl", "apertium"] {
        let provider = provider_from_config(id, Some("http://example.com")).expect(id);
        assert_eq!(provider.id(), id);
    }
    let mozhi = provider_from_config("mozhi", None).expect("mozhi");
    assert_eq!(mozhi.id(), "mozhi");
    assert!(mozhi.requires_network());
    let yandex = provider_from_config("yandex", None).expect("yandex");
    assert_eq!(yandex.id(), "yandex");
    assert!(yandex.requires_network());
    let custom_yandex =
        provider_from_config("yandex", Some("http://127.0.0.1:8080")).expect("custom yandex");
    assert_eq!(custom_yandex.id(), "yandex");
    assert!(matches!(
        provider_from_config("yandex", Some("http://example.com")),
        Err(TranslateError::Config(_))
    ));
    let custom_mozhi =
        provider_from_config("mozhi", Some("http://127.0.0.1:8080")).expect("custom mozhi");
    assert_eq!(custom_mozhi.id(), "mozhi");
    assert!(matches!(
        provider_from_config("mozhi", Some("http://example.com")),
        Err(TranslateError::Config(_))
    ));
    let lingva = provider_from_config("lingva", None).expect("lingva");
    assert_eq!(lingva.id(), "lingva");
    assert!(lingva.requires_network());
    let custom =
        provider_from_config("lingva", Some("http://127.0.0.1:7000")).expect("custom lingva");
    assert_eq!(custom.id(), "lingva");
    assert!(matches!(
        provider_from_config("lingva", Some("http://example.com")),
        Err(TranslateError::Config(_))
    ));
    let provider = provider_from_config("libretranslate", Some("http://127.0.0.1:5000"))
        .expect("libretranslate");
    assert_eq!(provider.id(), "libretranslate");
    assert!(matches!(
        provider_from_config("libretranslate", None),
        Err(TranslateError::Config(_))
    ));
    assert!(matches!(
        provider_from_config("libretranslate", Some("http://example.com")),
        Err(TranslateError::Config(_))
    ));
}

#[test]
fn translation_config_url_slots_select_custom_servers() {
    let tr = TranslationConfig {
        lingva_url: Some("http://127.0.0.1:7000".into()),
        mozhi_url: Some("http://127.0.0.1:8080".into()),
        libretranslate_url: Some("http://127.0.0.1:5000".into()),
        ..TranslationConfig::default()
    };
    assert_eq!(configured_url("lingva", &tr), Some("http://127.0.0.1:7000"));
    assert_eq!(configured_url("mozhi", &tr), Some("http://127.0.0.1:8080"));
    assert_eq!(configured_url("yandex", &tr), Some("http://127.0.0.1:8080"));
    assert_eq!(
        configured_url("duckduckgo", &tr),
        Some("http://127.0.0.1:8080")
    );
    assert_eq!(
        configured_url("reverso", &tr),
        Some("http://127.0.0.1:8080")
    );
    assert_eq!(configured_url("libre", &tr), Some("http://127.0.0.1:8080"));
    assert_eq!(
        configured_url("libretranslate", &tr),
        Some("http://127.0.0.1:5000")
    );
    assert_eq!(configured_url("google", &tr), None);
    assert_eq!(
        provider_from_translation_config("google", &tr, None)
            .expect("google")
            .id(),
        "google"
    );
    assert_eq!(
        provider_from_translation_config("libretranslate", &tr, None)
            .expect("libretranslate")
            .id(),
        "libretranslate"
    );
    assert!(matches!(
        provider_from_translation_config("libretranslate", &TranslationConfig::default(), None),
        Err(TranslateError::Config(_))
    ));
}

#[test]
fn default_probe_translates_fixed_word_without_user_text() {
    use std::sync::Mutex;
    struct RecordingProvider {
        seen: Mutex<Vec<(String, String, String)>>,
    }
    impl TranslationProvider for RecordingProvider {
        fn id(&self) -> &'static str {
            "recording"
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
            self.seen.lock().expect("lock").push((
                text.to_string(),
                source.code.to_string(),
                target.code.to_string(),
            ));
            Ok("hola".into())
        }
    }
    let provider = RecordingProvider {
        seen: Mutex::new(Vec::new()),
    };
    provider.probe().expect("probe");
    let seen = provider.seen.lock().expect("lock");
    assert_eq!(
        seen.as_slice(),
        &[("hello".to_string(), "en".to_string(), "es".to_string())]
    );
}

#[test]
fn validate_endpoint_rejects_control_characters_and_length_boundaries() {
    let base = "https://translate.example/";
    let exact = format!("{base}{}", "a".repeat(300 - base.len()));
    assert_eq!(exact.len(), 300);
    assert!(validate_endpoint(&exact).is_ok());
    let too_long = format!("{exact}a");
    assert!(validate_endpoint(&too_long).is_err());
    for bad in [
        "https://translate.example/\0",
        "https://translate.example/a\nb",
        "https://translate.example/a\x7fb",
        "http://localhost:5000/a\u{000b}b",
        // Malformed HTTPS authorities must be rejected before any request.
        "https://[::1",
        "https:///path",
        "https://example.com:bad",
        "https://example.com:",
        "https://example.com:99999",
        "https://:443",
        "https://[::1]x",
        "https://[::1]:bad",
        "https://[abc]",
        "https://.",
        "https://.example.com",
        "https://exa$mple.com",
        "http://[::1",
    ] {
        assert!(validate_endpoint(bad).is_err(), "should reject {bad:?}");
    }
    for ok in [
        "https://[2001:db8::1]:443/v1",
        "https://translate.example:8443/api",
        "https://example.com/path?q=1#frag",
    ] {
        assert!(validate_endpoint(ok).is_ok(), "should accept {ok}");
    }
}

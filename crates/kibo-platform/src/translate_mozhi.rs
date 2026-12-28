//! Mozhi provider (completion plan Phase 7): a free alternative-frontend that
//! proxies several translation engines, no API key.
//!
//! Request: `GET {base}/api/translate?engine={engine}&from={src}&to={dst}&text=...`
//! Reply JSON: `{"translated-text": "...", "detected": {...}}`. The public
//! instance `https://mozhi.adminforge.de` is the default; self-hosted
//! instances set `translation.mozhi_url`.
//!
//! Five engines are exposed as separate providers: `mozhi` (engine `google`),
//! `yandex`, `duckduckgo`, `reverso` and `libre`. All use the same instance
//! setting (`translation.mozhi_url` or `--url`).

use std::sync::Arc;

use kibo_core::translate::{Language, TranslateError, TranslationProvider};
use serde_json::Value;

use crate::translate::{url_encode, validate_endpoint};
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport, error_excerpt};

pub const ID: &str = "mozhi";
pub const YANDEX_ID: &str = "yandex";
pub const DUCKDUCKGO_ID: &str = "duckduckgo";
pub const REVERSO_ID: &str = "reverso";
pub const LIBRE_ID: &str = "libre";

/// Public Mozhi instance used when no `translation.mozhi_url` is configured.
pub const DEFAULT_BASE_URL: &str = "https://mozhi.adminforge.de";

/// Upstream engine asked by the `mozhi` provider (Google supports
/// auto-detection, so `from` can be any resolved source language).
pub const ENGINE: &str = "google";
/// Upstream engine asked by the `yandex` provider.
pub const YANDEX_ENGINE: &str = "yandex";
/// Upstream engine asked by the `duckduckgo` provider.
pub const DUCKDUCKGO_ENGINE: &str = "duckduckgo";
/// Upstream engine asked by the `reverso` provider.
pub const REVERSO_ENGINE: &str = "reverso";
/// Upstream engine asked by the `libre` provider.
pub const LIBRE_ENGINE: &str = "libre";

/// Client for a Mozhi instance and one upstream engine.
pub struct Mozhi {
    id: &'static str,
    engine: &'static str,
    base_url: String,
    transport: SharedTransport,
}

impl Mozhi {
    /// Public keyless client for one engine on `base_url`.
    fn keyless(id: &'static str, engine: &'static str, base_url: impl Into<String>) -> Self {
        Self::with_engine(id, engine, base_url, Arc::new(UreqTransport::new()))
    }

    pub fn new() -> Self {
        Self::keyless(ID, ENGINE, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self::keyless(ID, ENGINE, base_url)
    }

    pub fn yandex_with_base_url(base_url: impl Into<String>) -> Self {
        Self::keyless(YANDEX_ID, YANDEX_ENGINE, base_url)
    }

    pub fn duckduckgo_with_base_url(base_url: impl Into<String>) -> Self {
        Self::keyless(DUCKDUCKGO_ID, DUCKDUCKGO_ENGINE, base_url)
    }

    pub fn reverso_with_base_url(base_url: impl Into<String>) -> Self {
        Self::keyless(REVERSO_ID, REVERSO_ENGINE, base_url)
    }

    pub fn libre_with_base_url(base_url: impl Into<String>) -> Self {
        Self::keyless(LIBRE_ID, LIBRE_ENGINE, base_url)
    }

    #[cfg(test)]
    pub fn with_transport(base_url: impl Into<String>, transport: SharedTransport) -> Self {
        Self::with_engine(ID, ENGINE, base_url, transport)
    }

    fn with_engine(
        id: &'static str,
        engine: &'static str,
        base_url: impl Into<String>,
        transport: SharedTransport,
    ) -> Self {
        Self {
            id,
            engine,
            base_url: base_url.into(),
            transport,
        }
    }
}

impl Default for Mozhi {
    fn default() -> Self {
        Self::new()
    }
}

/// URL-safe encoding for a query value. Mozhi reads standard query
/// parameters, so spaces use `%20` rather than `+`.
fn query_encode(input: &str) -> String {
    url_encode(input)
}

fn short(text: &str) -> String {
    let one_line: String = text
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect();
    one_line.trim().chars().take(160).collect()
}

/// Engine language codes: Google expects `zh-CN`/`zh-TW` and `tl` for
/// Filipino; Yandex has only `zh` for Chinese and `tl` for Filipino.
fn language_code<'a>(engine: &str, code: &'a str) -> &'a str {
    match (engine, code) {
        (ENGINE, "zh") => "zh-CN",
        (ENGINE, "zh-tw") => "zh-TW",
        (ENGINE, "fil") => "tl",
        (YANDEX_ENGINE, "zh" | "zh-tw") => "zh",
        (YANDEX_ENGINE, "fil") => "tl",
        _ => code,
    }
}

/// Build the translate URL for one Mozhi instance and engine.
pub fn build_url_for(engine: &str, base: &str, source: &str, target: &str, text: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    format!(
        "{base}/api/translate?engine={}&from={}&to={}&text={}",
        query_encode(engine),
        query_encode(language_code(engine, source)),
        query_encode(language_code(engine, target)),
        query_encode(text)
    )
}

/// Build the translate URL for the default Google-backed provider.
#[cfg(test)]
pub fn build_url(base: &str, source: &str, target: &str, text: &str) -> String {
    build_url_for(ENGINE, base, source, target, text)
}

fn parse_reply(reply: &HttpResponse) -> Result<String, TranslateError> {
    let value: Value = match serde_json::from_str(&reply.body) {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&reply.status) => {
            return Err(TranslateError::Http {
                status: reply.status,
                message: error_excerpt(&reply.body),
            });
        }
        Err(_) => {
            return Err(TranslateError::Protocol(format!(
                "Mozhi returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    if !(200..300).contains(&reply.status) {
        let message = value
            .get("error")
            .or_else(|| value.get("message"))
            .and_then(Value::as_str)
            .map(short)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "request failed".to_string());
        return Err(TranslateError::Http {
            status: reply.status,
            message,
        });
    }
    // Some Mozhi engines answer with a list of engine results; accept a
    // single object and the list form.
    let first = match &value {
        Value::Array(items) => items.first().unwrap_or(&Value::Null),
        other => other,
    };
    first
        .get("translated-text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| TranslateError::Protocol("Mozhi response has no translated-text".into()))
}

impl TranslationProvider for Mozhi {
    fn id(&self) -> &'static str {
        self.id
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
        validate_endpoint(&self.base_url)?;
        let url = build_url_for(self.engine, &self.base_url, source.code, target.code, text);
        let reply = self.transport.get(&url)?;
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
        kibo_core::translate::language(code).expect("language")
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
}

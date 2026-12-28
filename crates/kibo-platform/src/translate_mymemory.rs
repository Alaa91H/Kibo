//! MyMemory provider (network, no API key, 500-byte request limit, TL-11/TL-15).

use std::sync::Arc;

use kibo_core::translate::{
    Language, TranslateError, TranslationProvider, clean_output, split_chunks,
};
use serde_json::Value;

use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, SharedTransport, UreqTransport};

pub const ID: &str = "mymemory";

/// MyMemory accepts at most 500 bytes per `q`; keep a safety margin.
pub const MAX_CHUNK_BYTES: usize = 450;

pub const ENDPOINT: &str = "https://api.mymemory.translated.net/get";

/// Network translation source without an API key.
pub struct MyMemory {
    transport: SharedTransport,
}

impl MyMemory {
    pub fn new() -> Self {
        Self::with_transport(Arc::new(UreqTransport::new()))
    }

    pub fn with_transport(transport: SharedTransport) -> Self {
        Self { transport }
    }
}

impl Default for MyMemory {
    fn default() -> Self {
        Self::new()
    }
}

fn response_status(value: &Value) -> Option<u64> {
    let status = value.get("responseStatus")?;
    status
        .as_u64()
        .or_else(|| status.as_str().and_then(|text| text.trim().parse().ok()))
}

fn short(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}

fn parse_reply(reply: &HttpResponse) -> Result<String, TranslateError> {
    let value: Value = match serde_json::from_str(&reply.body) {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&reply.status) => {
            return Err(TranslateError::Http {
                status: reply.status,
                message: "request failed".into(),
            });
        }
        Err(_) => {
            return Err(TranslateError::Protocol(format!(
                "MyMemory returned non-JSON (HTTP {})",
                reply.status
            )));
        }
    };
    let code = response_status(&value).ok_or_else(|| {
        TranslateError::Protocol("MyMemory response has no responseStatus".into())
    })?;
    if !(200..300).contains(&reply.status) || code != 200 {
        let detail = value
            .get("responseDetails")
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .unwrap_or("request failed");
        let status = if (200..300).contains(&reply.status) {
            u16::try_from(code).unwrap_or(500)
        } else {
            reply.status
        };
        return Err(TranslateError::Http {
            status,
            message: short(detail, 160),
        });
    }
    let text = value
        .pointer("/responseData/translatedText")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            TranslateError::Protocol("MyMemory response has no translatedText".into())
        })?;
    // MyMemory reports quota/limit problems as HTTP 200 with a warning text.
    if text.contains("MYMEMORY WARNING") || text.contains("QUERY LENGTH LIMIT EXCEEDED") {
        return Err(TranslateError::Protocol(format!(
            "MyMemory refused the request: {}",
            short(text, 160)
        )));
    }
    Ok(text.to_string())
}

/// MyMemory expects `zh-CN`/`zh-TW` for Chinese and `tl` for Filipino.
fn language_code(code: &str) -> &str {
    match code {
        "zh" => "zh-CN",
        "zh-tw" => "zh-TW",
        "fil" => "tl",
        _ => code,
    }
}

impl TranslationProvider for MyMemory {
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
        let chunks = split_chunks(text, MAX_CHUNK_BYTES);
        if chunks.is_empty() {
            return Err(TranslateError::EmptyInput);
        }
        let mut parts = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            let url = format!(
                "{ENDPOINT}?q={}&langpair={}|{}",
                url_encode(chunk),
                language_code(source.code),
                language_code(target.code)
            );
            let reply = self.transport.get(&url)?;
            parts.push(parse_reply(&reply)?);
        }
        Ok(clean_output(&parts.join(" "), usize::MAX))
    }

    fn translate_cancellable(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<String, TranslateError> {
        let chunks = split_chunks(text, MAX_CHUNK_BYTES);
        if chunks.is_empty() {
            return Err(TranslateError::EmptyInput);
        }
        let mut parts = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            // Real cancellation: a long text split into several requests stops
            // before the next chunk is sent.
            if cancelled() {
                return Err(TranslateError::Cancelled);
            }
            let url = format!(
                "{ENDPOINT}?q={}&langpair={}|{}",
                url_encode(chunk),
                language_code(source.code),
                language_code(target.code)
            );
            let reply = self.transport.get(&url)?;
            parts.push(parse_reply(&reply)?);
        }
        if cancelled() {
            return Err(TranslateError::Cancelled);
        }
        Ok(clean_output(&parts.join(" "), usize::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translate_http::HttpTransport;
    use std::sync::Mutex;

    struct FakeTransport {
        reply: Box<dyn Fn(&str) -> HttpResponse + Send + Sync>,
        urls: Mutex<Vec<String>>,
    }

    impl FakeTransport {
        fn fixed(status: u16, body: &str) -> Arc<Self> {
            let body = body.to_string();
            Arc::new(Self {
                reply: Box::new(move |_| HttpResponse {
                    status,
                    body: body.clone(),
                }),
                urls: Mutex::new(Vec::new()),
            })
        }

        fn dynamic(f: impl Fn(&str) -> HttpResponse + Send + Sync + 'static) -> Arc<Self> {
            Arc::new(Self {
                reply: Box::new(f),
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
            Ok((self.reply)(url))
        }
    }

    fn ar() -> &'static Language {
        kibo_core::translate::language("ar").expect("ar")
    }
    fn en() -> &'static Language {
        kibo_core::translate::language("en").expect("en")
    }

    #[test]
    fn builds_encoded_get_request_and_reads_translated_text() {
        let fake = FakeTransport::fixed(
            200,
            r#"{"responseStatus":200,"responseData":{"translatedText":"Hello world"}}"#,
        );
        let provider = MyMemory::with_transport(fake.clone());
        let text = provider
            .translate("مرحبا بالعالم", ar(), en())
            .expect("translation");
        assert_eq!(text, "Hello world");
        let urls = fake.urls.lock().expect("lock");
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://api.mymemory.translated.net/get?q="));
        assert!(urls[0].contains("langpair=ar|en"));
        assert!(urls[0].contains(
            "%D9%85%D8%B1%D8%AD%D8%A8%D8%A7%20%D8%A8%D8%A7%D9%84%D8%B9%D8%A7%D9%84%D9%85"
        ));
        assert!(!urls[0].contains(' '));
    }

    #[test]
    fn maps_chinese_and_filipino_language_codes() {
        let fake = FakeTransport::fixed(
            200,
            r#"{"responseStatus":200,"responseData":{"translatedText":"ok"}}"#,
        );
        let provider = MyMemory::with_transport(fake.clone());
        let lang = |code| kibo_core::translate::language(code).expect("language");
        for target in ["zh", "zh-tw", "fil"] {
            provider
                .translate("hello", en(), lang(target))
                .expect("translation");
        }
        let urls = fake.urls.lock().expect("lock");
        assert!(urls[0].contains("langpair=en|zh-CN"), "{}", urls[0]);
        assert!(urls[1].contains("langpair=en|zh-TW"), "{}", urls[1]);
        assert!(urls[2].contains("langpair=en|tl"), "{}", urls[2]);
    }

    fn decode_query(url: &str) -> String {
        let raw = url
            .split("q=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .expect("q parameter");
        let bytes = raw.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).expect("hex");
                out.push(u8::from_str_radix(hex, 16).expect("hex value"));
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).expect("utf8")
    }

    #[test]
    fn long_text_is_split_into_chunks_under_the_byte_limit() {
        let fake = FakeTransport::dynamic(|url| {
            let q = decode_query(url);
            HttpResponse {
                status: 200,
                body: format!(
                    r#"{{"responseStatus":"200","responseData":{{"translatedText":"<{q}>"}}}}"#
                ),
            }
        });
        let provider = MyMemory::with_transport(fake.clone());
        let long = "كلمة ".repeat(120);
        let text = provider
            .translate(long.trim(), ar(), en())
            .expect("translation");
        let urls = fake.urls.lock().expect("lock");
        assert!(urls.len() > 1, "expected several chunks");
        let decoded: Vec<String> = urls.iter().map(|url| decode_query(url)).collect();
        for chunk in &decoded {
            assert!(!chunk.is_empty());
            assert!(
                chunk.len() <= MAX_CHUNK_BYTES,
                "chunk is {} bytes: {chunk}",
                chunk.len()
            );
        }
        let strip = |value: &str| {
            value
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
        };
        let joined: String = decoded
            .iter()
            .map(|chunk| chunk.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(strip(&joined), strip(long.trim()));
        assert_eq!(text.matches('<').count(), decoded.len());
        assert!(!text.contains('\n'));
    }

    #[test]
    fn cancellation_stops_between_chunks() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let made_calls = Arc::clone(&calls);
        let fake = FakeTransport::dynamic(move |_| {
            made_calls.fetch_add(1, Ordering::SeqCst);
            HttpResponse {
                status: 200,
                body: r#"{"responseStatus":200,"responseData":{"translatedText":"part"}}"#.into(),
            }
        });
        let provider = MyMemory::with_transport(fake.clone());
        let long = "كلمة ".repeat(300);
        let seen = AtomicUsize::new(0);
        let err = provider
            .translate_cancellable(long.trim(), ar(), en(), &|| {
                // Cancel after the first chunk request was made.
                seen.fetch_add(1, Ordering::SeqCst) > 2
            })
            .expect_err("must be cancelled");
        assert_eq!(err, TranslateError::Cancelled);
        let made = calls.load(Ordering::SeqCst);
        assert!(made >= 1, "first chunk runs");
        let total = split_chunks(long.trim(), MAX_CHUNK_BYTES).len();
        assert!(made < total, "cancellation stops before all {total} chunks");
        // Cancelled before the first request: no request is sent.
        let fake2 = FakeTransport::fixed(
            200,
            r#"{"responseStatus":200,"responseData":{"translatedText":"x"}}"#,
        );
        let provider2 = MyMemory::with_transport(fake2.clone());
        assert_eq!(
            provider2
                .translate_cancellable("hello", ar(), en(), &|| true)
                .expect_err("cancelled"),
            TranslateError::Cancelled
        );
        assert!(fake2.urls.lock().expect("lock").is_empty());
    }

    #[test]
    fn response_status_errors_are_reported() {
        let fake = FakeTransport::fixed(
            200,
            r#"{"responseStatus":403,"responseDetails":"INVALID LANGUAGE PAIR"}"#,
        );
        let provider = MyMemory::with_transport(fake);
        let err = provider
            .translate("hello", ar(), en())
            .expect_err("must fail");
        assert_eq!(
            err,
            TranslateError::Http {
                status: 403,
                message: "INVALID LANGUAGE PAIR".into()
            }
        );
        let fake = FakeTransport::fixed(500, "oops");
        let provider = MyMemory::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", ar(), en()),
            Err(TranslateError::Http { status: 500, .. })
        ));
        let fake = FakeTransport::fixed(200, r#"{"responseData":{}}"#);
        let provider = MyMemory::with_transport(fake);
        assert!(matches!(
            provider.translate("hello", ar(), en()),
            Err(TranslateError::Protocol(_))
        ));
    }

    #[test]
    fn quota_warning_text_is_treated_as_refusal() {
        let fake = FakeTransport::fixed(
            200,
            r#"{"responseStatus":200,"responseData":{"translatedText":"MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS FOR TODAY. NEXT AVAILABLE IN 10 HOURS"}}"#,
        );
        let provider = MyMemory::with_transport(fake);
        let err = provider
            .translate("hello", ar(), en())
            .expect_err("must fail");
        assert!(matches!(err, TranslateError::Protocol(_)));
        assert!(err.to_string().contains("MyMemory refused"));
    }
}

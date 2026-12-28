//! GIF search over HTTP (KBoard port K8). Off by default; the caller checks
//! the policy (enabled, consent, API key) before calling [`search`].

use std::sync::Arc;

use kibo_core::gif::{self as core_gif, GifResult};

use crate::translate_http::{HttpTransport, UreqTransport};

/// Shorten and sanitize provider error text; the API key is always redacted.
fn sanitize(text: &str, key: &str) -> String {
    let mut cleaned: String = text
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let key = key.trim();
    if !key.is_empty() {
        cleaned = cleaned.replace(key, "[redacted]");
        let encoded = core_gif::url_encode(key);
        if encoded != key {
            cleaned = cleaned.replace(&encoded, "[redacted]");
        }
    }
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(160).collect()
}

/// Search GIFs through the given transport (used by tests).
///
/// The policy (enabled, consent, API key) is checked by the caller; this
/// function validates the endpoint, key and query through the core URL
/// builder, performs one GET and parses the reply. Non-2xx statuses and bad
/// replies return an error whose text never contains the API key.
pub fn search_with_transport(
    transport: Arc<dyn HttpTransport>,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    let url = core_gif::build_search_url(endpoint, api_key, query, limit)?;
    let reply = transport
        .get(&url)
        .map_err(|err| sanitize(&format!("GIF request failed: {err}"), api_key))?;
    if !(200..300).contains(&reply.status) {
        let detail = sanitize(&reply.body, api_key);
        return Err(if detail.is_empty() {
            format!("GIF provider error (HTTP {})", reply.status)
        } else {
            format!("GIF provider error (HTTP {}): {detail}", reply.status)
        });
    }
    core_gif::parse_results(&reply.body, limit).map_err(|err| sanitize(&err, api_key))
}

/// Search GIFs with the real HTTP transport.
pub fn search(
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    search_with_transport(
        Arc::new(UreqTransport::new()),
        endpoint,
        api_key,
        query,
        limit,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translate::url_encode;
    use crate::translate_http::{HttpResponse, HttpTransport};
    use kibo_core::translate::TranslateError;
    use std::sync::Mutex;

    struct FakeTransport {
        reply: HttpResponse,
        get_error: Option<String>,
        urls: Mutex<Vec<String>>,
    }

    impl FakeTransport {
        fn new(status: u16, body: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: HttpResponse {
                    status,
                    body: body.into(),
                },
                get_error: None,
                urls: Mutex::new(Vec::new()),
            })
        }

        fn failing(message: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: HttpResponse {
                    status: 0,
                    body: String::new(),
                },
                get_error: Some(message.into()),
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
            match &self.get_error {
                Some(message) => Err(TranslateError::Network(message.clone())),
                None => Ok(self.reply.clone()),
            }
        }
    }

    const SAMPLE: &str = r#"{
        "result": true,
        "data": { "data": [
            { "id": 7, "slug": "cat-7", "title": "Cat",
              "file": { "sm": { "gif": { "url": "https://media.klipy.com/cat.gif" } } } }
        ] }
    }"#;

    #[test]
    fn search_builds_klipy_url_and_parses_results() {
        let fake = FakeTransport::new(200, SAMPLE);
        let results = search_with_transport(
            fake.clone(),
            core_gif::DEFAULT_ENDPOINT,
            "secret-key",
            "happy cat",
            12,
        )
        .expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "7");
        assert_eq!(results[0].url, "https://media.klipy.com/cat.gif");
        let urls = fake.urls.lock().expect("lock");
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://api.klipy.com/api/v1/secret-key/gifs/search?"));
        assert!(urls[0].contains("q=happy%20cat"));
        assert!(urls[0].contains("per_page=12"));
    }

    #[test]
    fn custom_endpoint_puts_key_and_query_in_query_string() {
        let fake = FakeTransport::new(200, r#"{"results":[{"id":"1","url":"https://x/1.gif"}]}"#);
        let results =
            search_with_transport(fake.clone(), "http://127.0.0.1:8080", "k-1", "مرحبا", 2)
                .expect("search");
        assert_eq!(results.len(), 1);
        let urls = fake.urls.lock().expect("lock");
        let expected_q = url_encode("مرحبا");
        assert_eq!(
            urls[0],
            format!("http://127.0.0.1:8080/search?q={expected_q}&per_page=2&key=k-1")
        );
    }

    #[test]
    fn invalid_endpoint_fails_before_any_request() {
        let fake = FakeTransport::new(200, SAMPLE);
        let err = search_with_transport(fake.clone(), "http://example.com", "k", "cat", 5)
            .expect_err("http endpoint");
        assert!(err.contains("https://"), "{err}");
        assert!(fake.urls.lock().expect("lock").is_empty());
    }

    #[test]
    fn provider_errors_report_status_and_redact_the_key() {
        let fake = FakeTransport::new(500, "upstream error with key super-secret-key&x=1");
        let err = search_with_transport(
            fake,
            core_gif::DEFAULT_ENDPOINT,
            "super-secret-key",
            "cat",
            5,
        )
        .expect_err("status 500");
        assert!(err.contains("HTTP 500"), "{err}");
        assert!(err.contains("[redacted]"), "{err}");
        assert!(!err.contains("super-secret-key"), "{err}");
        assert!(!err.contains(&url_encode("super-secret-key")), "{err}");

        let fake = FakeTransport::new(200, "not json");
        let err = search_with_transport(fake, core_gif::DEFAULT_ENDPOINT, "k", "cat", 5)
            .expect_err("bad json");
        assert!(err.contains("non-JSON"), "{err}");

        let fake = FakeTransport::failing("timeout with k-secret");
        let err = search_with_transport(fake, core_gif::DEFAULT_ENDPOINT, "k-secret", "cat", 5)
            .expect_err("network");
        assert!(err.contains("GIF request failed"), "{err}");
        assert!(!err.contains("k-secret"), "{err}");
    }
}

use super::*;
use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, HttpTransport};
use domain::translate::TranslateError;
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
    let results = search_with_transport(fake.clone(), "http://127.0.0.1:8080", "k-1", "مرحبا", 2)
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

#[cfg(target_os = "windows")]
#[test]
fn copy_gif_file_and_link_puts_file_and_link_on_clipboard() {
    let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
    let url = "https://example.com/kibo-gif-test.gif";
    let previous = crate::clipboard::read_text();
    let path = copy_gif_file_and_link(gif, url).expect("clipboard copy");
    assert!(path.exists());
    assert_eq!(std::fs::read(&path).expect("saved gif"), gif);
    assert_eq!(crate::clipboard::read_text().as_deref(), Some(url));
    unsafe {
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        };
        use windows_sys::Win32::UI::Shell::DragQueryFileW;
        assert_ne!(
            IsClipboardFormatAvailable(15),
            0,
            "CF_HDROP must be on the clipboard"
        );
        assert_ne!(OpenClipboard(std::ptr::null_mut()), 0);
        let hdrop = GetClipboardData(15);
        assert!(!hdrop.is_null(), "CF_HDROP handle");
        let mut buffer = [0u16; 1024];
        let len = DragQueryFileW(hdrop, 0, buffer.as_mut_ptr(), buffer.len() as u32);
        CloseClipboard();
        assert!(len > 0, "dropped file name length");
        let dropped = String::from_utf16_lossy(&buffer[..len as usize]);
        assert_eq!(std::path::Path::new(&dropped), path.as_path());
    }
    let _ = std::fs::remove_file(&path);
    if let Some(prev) = previous {
        let _ = crate::clipboard::write_text(
            crate::clipboard::ClipboardBackend::WindowsClipboard,
            &prev,
        );
    }
}

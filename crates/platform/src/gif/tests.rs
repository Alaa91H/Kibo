use super::*;
use crate::translate::url_encode;
use crate::translate_http::{HttpResponse, HttpTransport};
use domain::translate::TranslateError;
use std::sync::Mutex;

/// Clipboard tests share one system clipboard; run them one at a time.
#[cfg(target_os = "windows")]
static CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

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

/// Transport that answers different URLs with different replies, so fallback
/// plans can be tested without the network.
struct Route {
    needle: &'static str,
    status: u16,
    body: &'static str,
}

struct RoutingTransport {
    routes: Vec<Route>,
    urls: Mutex<Vec<String>>,
}

impl RoutingTransport {
    fn new(routes: Vec<Route>) -> Arc<Self> {
        Arc::new(Self {
            routes,
            urls: Mutex::new(Vec::new()),
        })
    }
}

impl HttpTransport for RoutingTransport {
    fn post_json(&self, _url: &str, _body: &str) -> Result<HttpResponse, TranslateError> {
        Err(TranslateError::Protocol("POST not expected".into()))
    }
    fn get(&self, url: &str) -> Result<HttpResponse, TranslateError> {
        self.urls.lock().expect("lock").push(url.into());
        for route in &self.routes {
            if url.contains(route.needle) {
                return Ok(HttpResponse {
                    status: route.status,
                    body: route.body.into(),
                });
            }
        }
        Err(TranslateError::Network("unexpected URL".into()))
    }
}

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
    let _clipboard = CLIPBOARD_LOCK.lock().expect("clipboard lock");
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

#[test]
fn keyless_trending_feed_uses_gifs_so_and_parses_items() {
    let sample = r#"{"items":[{"id":"1014893256114834950","title":"Angry Mad GIF","gifUrl":"https://media.gifs.so/gifs/1014.gif","thumbnailUrl":"https://media.gifs.so/thumbs/1014.png"}]}"#;
    let fake = FakeTransport::new(200, sample);
    let results = search_trending_with_transport(
        fake.clone(),
        core_gif::GIFSSO_PROVIDER,
        core_gif::GIFSSO_ENDPOINT,
        12,
    )
    .expect("trending");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].url, "https://media.gifs.so/gifs/1014.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.gifs.so/thumbs/1014.png")
    );
    let urls = fake.urls.lock().expect("lock");
    assert_eq!(urls[0], "https://gifs.so/api/rest/gifs?limit=12");
    // A keyed provider has no keyless trending feed and makes no request.
    let fake = FakeTransport::new(200, sample);
    assert!(
        search_trending_with_transport(fake.clone(), "klipy", core_gif::DEFAULT_ENDPOINT, 12)
            .is_err()
    );
    assert!(fake.urls.lock().expect("lock").is_empty());
}

#[test]
fn keyless_sticker_search_uses_gifsnap_and_stickersapi() {
    let gifsnap = r#"{"data":[{"id":"giphy_1","title":"Love Sticker","url":"https://media2.giphy.com/stickers/love.gif","preview_url":"https://media2.giphy.com/stickers/love.webp"}]}"#;
    let fake = FakeTransport::new(200, gifsnap);
    let results =
        search_stickers_with_transport(fake.clone(), core_gif::GIFSNAP_PROVIDER, Some("حب"), 24)
            .expect("gifsnap stickers");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].url, "https://media2.giphy.com/stickers/love.gif");
    assert_eq!(results[0].preview_url, None);
    let urls = fake.urls.lock().expect("lock");
    assert_eq!(
        urls[0],
        format!(
            "https://gifsnap.com/api/v1/stickers/search?q={}&limit=24&page=1",
            url_encode("حب")
        )
    );

    let stickers_api = r#"{"items":[{"slug":"4238-cat-pee","name":"Cat","image":"https://cdn.stickers.gg/stickers/4238-cat-pee.gif","type":"gif"},{"slug":"w1","name":"Web","image":"https://cdn.stickers.gg/stickers/w1.webp","type":"webp"}]}"#;
    let fake = FakeTransport::new(200, stickers_api);
    let results =
        search_stickers_with_transport(fake.clone(), core_gif::STICKERSAPI_PROVIDER, None, 24)
            .expect("stickersapi");
    assert_eq!(results.len(), 1);
    assert_eq!(
        results[0].url,
        "https://cdn.stickers.gg/stickers/4238-cat-pee.gif"
    );
    let urls = fake.urls.lock().expect("lock");
    assert_eq!(
        urls[0],
        "https://stickerapi.sbs/api/stickers?sort=downloads&page=1"
    );
}

#[cfg(target_os = "windows")]
#[test]
fn copy_sticker_file_saves_image_and_puts_a_file_drop_on_clipboard() {
    let _clipboard = CLIPBOARD_LOCK.lock().expect("clipboard lock");
    let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    let url = "https://example.com/kibo-sticker-test.png";
    let path = copy_sticker_file(png, url).expect("copy sticker");
    assert!(path.exists());
    assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("png"));
    assert_eq!(std::fs::read(&path).expect("saved sticker"), png);
    // Windows clipboard history or another owner can hold the clipboard
    // briefly right after a write; retry the read for a short moment.
    let mut dropped = Vec::new();
    for _ in 0..20 {
        dropped = crate::clipboard::read_file_list();
        if dropped.iter().any(|item| item == &path) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(
        dropped.iter().any(|item| item == &path),
        "CF_HDROP must hold the sticker file: {dropped:?}"
    );
    let _ = std::fs::remove_file(&path);
    assert!(copy_sticker_file(b"not an image", url).is_err());
    let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
    let path =
        copy_sticker_file(gif, "https://example.com/kibo-sticker-test.gif").expect("gif sticker");
    assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("gif"));
    let _ = std::fs::remove_file(&path);
    assert!(fetch_sticker("javascript:alert(1)").is_err());
}

#[test]
fn gif_fallback_plan_uses_gifs_so_then_gifsnap_and_reports_the_winner() {
    let gifsso = r#"{"items":[{"id":"1","title":"A","gifUrl":"https://media.gifs.so/a.gif","thumbnailUrl":"https://media.gifs.so/a.png"}]}"#;
    let gifsnap = r#"{"data":[{"id":"w","title":"Webp","url":"https://media.giphy.com/w.webp"},{"id":"g","title":"Cat","url":"https://media.giphy.com/g.gif","preview_url":"https://media.giphy.com/g.webp"}]}"#;
    // gifs.so errors; GifSnap answers and its WebP row is dropped.
    let transport = RoutingTransport::new(vec![
        Route {
            needle: "gifs.so",
            status: 500,
            body: "down",
        },
        Route {
            needle: "gifsnap.com",
            status: 200,
            body: gifsnap,
        },
    ]);
    let outcome = search_gifs_with_transport(
        transport.clone(),
        core_gif::GIFSSO_PROVIDER,
        None,
        "",
        "cat",
        "ar",
        12,
    );
    assert_eq!(outcome.provider, core_gif::GIFSNAP_PROVIDER);
    let list = outcome.result.expect("gifsnap results");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].url, "https://media.giphy.com/g.gif");
    assert_eq!(list[0].preview_url, None);
    let urls = transport.urls.lock().expect("lock").clone();
    assert_eq!(urls[0], "https://gifs.so/api/rest/gifs?query=cat&limit=12");
    assert_eq!(
        urls[1],
        "https://gifsnap.com/api/v1/gifs/search?q=cat&limit=12&page=1"
    );

    // When gifs.so works, GifSnap is not called.
    let transport = RoutingTransport::new(vec![
        Route {
            needle: "gifs.so",
            status: 200,
            body: gifsso,
        },
        Route {
            needle: "gifsnap.com",
            status: 200,
            body: gifsnap,
        },
    ]);
    let outcome = search_gifs_with_transport(
        transport.clone(),
        core_gif::GIFSSO_PROVIDER,
        None,
        "",
        "cat",
        "ar",
        12,
    );
    assert_eq!(outcome.provider, core_gif::GIFSSO_PROVIDER);
    assert_eq!(outcome.result.expect("gifsso results").len(), 1);
    assert_eq!(transport.urls.lock().expect("lock").len(), 1);
}

#[test]
fn gif_fallback_plan_handles_featured_keyed_and_failed_searches() {
    let featured = r#"{"items":[{"id":"1","title":"Featured","gifUrl":"https://media.gifs.so/f.gif","thumbnailUrl":"https://media.gifs.so/f.png"}]}"#;
    let transport = RoutingTransport::new(vec![Route {
        needle: "gifs.so",
        status: 200,
        body: featured,
    }]);
    // A blank query loads the featured feed, not a search.
    let outcome = search_gifs_with_transport(
        transport.clone(),
        core_gif::GIFSSO_PROVIDER,
        None,
        "",
        "   ",
        "en",
        8,
    );
    assert_eq!(outcome.provider, core_gif::GIFSSO_PROVIDER);
    assert_eq!(outcome.result.expect("featured").len(), 1);
    assert_eq!(
        transport.urls.lock().expect("lock")[0],
        "https://gifs.so/api/rest/gifs?limit=8"
    );

    // A keyed provider runs first only when an API key is present; its URL is
    // localized with the interface language.
    let transport = RoutingTransport::new(vec![Route {
        needle: "klipy.com",
        status: 200,
        body: SAMPLE,
    }]);
    let outcome = search_gifs_with_transport(
        transport.clone(),
        core_gif::KLIPY_PROVIDER,
        None,
        "secret",
        "cat",
        "ar",
        8,
    );
    assert_eq!(outcome.provider, core_gif::KLIPY_PROVIDER);
    let urls = transport.urls.lock().expect("lock").clone();
    assert_eq!(urls.len(), 1);
    assert!(urls[0].contains("/api/v1/secret/gifs/search?"));
    assert!(urls[0].ends_with("&lang=ar"));

    // Without a key the keyed provider is skipped and the keyless ones run.
    let transport = RoutingTransport::new(vec![Route {
        needle: "gif",
        status: 500,
        body: "down",
    }]);
    let outcome = search_gifs_with_transport(
        transport.clone(),
        core_gif::KLIPY_PROVIDER,
        None,
        "",
        "cat",
        "ar",
        8,
    );
    assert!(outcome.result.is_err());
    let urls = transport.urls.lock().expect("lock").clone();
    assert_eq!(urls.len(), 2);
    assert!(urls.iter().all(|url| !url.contains("klipy")));
    assert_eq!(outcome.provider, "");

    // When every provider fails, the last provider's error decides.
    let transport = RoutingTransport::new(vec![
        Route {
            needle: "gifs.so",
            status: 503,
            body: "gifsso down",
        },
        Route {
            needle: "gifsnap.com",
            status: 502,
            body: "gifsnap down",
        },
    ]);
    let outcome = search_gifs_with_transport(
        transport,
        core_gif::GIFSSO_PROVIDER,
        None,
        "",
        "cat",
        "en",
        8,
    );
    assert_eq!(outcome.provider, "");
    assert!(outcome.result.unwrap_err().contains("502"));
}

#[test]
fn sticker_fallback_plan_uses_stickersapi_when_gifsnap_fails() {
    let stickers_api = r#"{"items":[{"slug":"4238-cat-pee","name":"Cat","image":"https://cdn.stickers.gg/stickers/4238-cat-pee.gif","type":"gif"}]}"#;
    let transport = RoutingTransport::new(vec![
        Route {
            needle: "gifsnap.com",
            status: 500,
            body: "down",
        },
        Route {
            needle: "stickerapi.sbs",
            status: 200,
            body: stickers_api,
        },
    ]);
    let outcome = search_sticker_feed_with_transport(transport.clone(), Some("cat"), 24);
    assert_eq!(outcome.provider, core_gif::STICKERSAPI_PROVIDER);
    let list = outcome.result.expect("stickersapi results");
    assert_eq!(list.len(), 1);
    assert_eq!(
        list[0].url,
        "https://cdn.stickers.gg/stickers/4238-cat-pee.gif"
    );
    let urls = transport.urls.lock().expect("lock").clone();
    assert_eq!(urls.len(), 2);
    assert!(urls[0].starts_with("https://gifsnap.com/api/v1/stickers/search?"));
    assert_eq!(urls[1], "https://stickerapi.sbs/api/search?q=cat&limit=24");
}

#[test]
fn gifsnap_gif_search_drops_webp_media_and_previews() {
    let sample = r#"{"data":[
        {"id":"a","title":"Webp","url":"https://media.giphy.com/a.webp","preview_url":"https://media.giphy.com/a-preview.webp"},
        {"id":"b","title":"Gif","url":"https://media.giphy.com/b.gif","preview_url":"https://media.giphy.com/b-preview.webp"},
        {"id":"c","title":"Gif2","url":"https://media.giphy.com/c.gif","preview_url":"https://media.giphy.com/c-preview.gif"}
    ]}"#;
    let parsed = core_gif::parse_results(sample, 10).expect("parse");
    let list = without_webp_gifs(core_gif::GIFSNAP_PROVIDER, parsed);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].url, "https://media.giphy.com/b.gif");
    assert_eq!(list[0].preview_url, None);
    assert_eq!(
        list[1].preview_url.as_deref(),
        Some("https://media.giphy.com/c-preview.gif")
    );
    let parsed = core_gif::parse_results(sample, 10).expect("parse");
    assert_eq!(
        without_webp_gifs(core_gif::GIFSSO_PROVIDER, parsed).len(),
        3
    );
}

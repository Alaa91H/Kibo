//! Tests for `gif`.

use super::*;

#[test]
fn search_is_off_by_default_and_needs_consent_and_key() {
    let default = GifPolicy::default();
    assert!(!default.enabled && !default.network_consent);
    assert!(
        check_search(&default)
            .unwrap_err()
            .contains("off by default")
    );
    let mut p = GifPolicy {
        enabled: true,
        ..GifPolicy::default()
    };
    assert!(check_search(&p).unwrap_err().contains("consent"));
    p.network_consent = true;
    assert!(check_search(&p).unwrap_err().contains("API key"));
    p.api_key = Some("   ".into());
    assert!(check_search(&p).unwrap_err().contains("API key"));
    p.api_key = Some("bad key".into());
    assert!(check_search(&p).unwrap_err().contains("invalid"));
    p.api_key = Some("good-key".into());
    assert!(check_search(&p).is_ok());
}

#[test]
fn endpoint_validation_allows_https_and_localhost_http_only() {
    for ok in [
        "https://api.klipy.com",
        "https://gifs.example/api",
        "http://localhost:8080",
        "http://127.0.0.1:9000/",
        "http://[::1]:5000",
    ] {
        assert!(validate_endpoint(ok).is_ok(), "should accept {ok}");
    }
    for bad in [
        "http://example.com",
        "http://localhost.evil.com",
        "http://[::1",
        "http://localhost:port",
        "ftp://example.com",
        "https://user:pass@example.com",
        "https://example.com/?a=1",
        "https://example.com/#x",
        "",
        "https://",
        "https:///path",
    ] {
        assert!(validate_endpoint(bad).is_err(), "should reject {bad}");
    }
}

#[test]
fn search_url_uses_klipy_path_or_custom_query_and_encodes_values() {
    let klipy = build_search_url(DEFAULT_ENDPOINT, "app-key", "  مرحبا ١٢ ", 24).expect("url");
    assert_eq!(
        klipy,
        "https://api.klipy.com/api/v1/app-key/gifs/search?q=%D9%85%D8%B1%D8%AD%D8%A8%D8%A7%2012&per_page=24"
    );
    let small = build_search_url(DEFAULT_ENDPOINT, "k", "cat", 3).expect("url");
    assert!(small.ends_with("per_page=8"), "{small}");
    let big = build_search_url("https://api.klipy.com/", "k", "cat", 500).expect("url");
    assert!(big.ends_with("per_page=50"), "{big}");
    let custom = build_search_url("http://127.0.0.1:8080/", "k+y", "a&b=c", 5).expect("url");
    assert_eq!(
        custom,
        "http://127.0.0.1:8080/search?q=a%26b%3Dc&per_page=5&key=k%2By"
    );
}

#[test]
fn search_url_rejects_bad_input() {
    assert!(build_search_url("http://example.com", "k", "cat", 5).is_err());
    assert!(build_search_url(DEFAULT_ENDPOINT, "", "cat", 5).is_err());
    assert!(build_search_url(DEFAULT_ENDPOINT, "k", "   ", 5).is_err());
    assert!(build_search_url(DEFAULT_ENDPOINT, "k", &"a".repeat(101), 5).is_err());
    assert!(build_search_url(DEFAULT_ENDPOINT, "k", "cat\nline", 5).is_err());
}

#[test]
fn parses_klipy_nested_response() {
    let json = r#"{
        "result": true,
        "data": {
            "current_page": 1,
            "data": [
                {
                    "id": 12345,
                    "slug": "happy-cat-12345",
                    "title": "Happy cat",
                    "file": {
                        "sm": { "gif": { "url": "https://media.klipy.com/sm.gif" } },
                        "hd": { "gif": { "url": "https://media.klipy.com/hd.gif" } }
                    }
                },
                { "id": 2, "title": "no media" }
            ]
        }
    }"#;
    let results = parse_results(json, 10).expect("parse");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "12345");
    assert_eq!(results[0].title, "Happy cat");
    assert_eq!(results[0].url, "https://media.klipy.com/sm.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.klipy.com/hd.gif")
    );
}

#[test]
fn parses_flat_results_and_giphy_shapes_and_skips_bad_urls() {
    let tenor = r#"{
        "results": [
            {
                "id": "t1",
                "title": "Party ١٢",
                "media_formats": {
                    "tinygif": { "url": "https://media.example/tiny.gif" },
                    "gif": { "url": "https://media.example/full.gif" }
                }
            },
            { "id": "bad", "title": "bad", "url": "javascript:alert(1)" },
            { "title": "missing id", "url": "https://media.example/x.gif" }
        ]
    }"#;
    let results = parse_results(tenor, 5).expect("parse");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "t1");
    assert_eq!(results[0].title, "Party 12");
    assert_eq!(results[0].url, "https://media.example/full.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.example/tiny.gif")
    );

    let giphy = r#"{
        "data": [
            {
                "id": "g1",
                "title": "",
                "url": "https://giphy.com/gifs/g1",
                "images": {
                    "original": { "url": "https://media.giphy.com/original.gif" },
                    "fixed_height": { "url": "https://media.giphy.com/height.gif" }
                }
            }
        ]
    }"#;
    let results = parse_results(giphy, 5).expect("parse");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].title, "GIF");
    assert_eq!(results[0].url, "https://media.giphy.com/original.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.giphy.com/height.gif")
    );
}

#[test]
fn parse_results_limits_and_rejects_bad_payloads() {
    let many = r#"{"results":[{"id":"1","url":"https://x/1.gif"},{"id":"2","url":"https://x/2.gif"},{"id":"3","url":"https://x/3.gif"}]}"#;
    assert_eq!(parse_results(many, 2).expect("parse").len(), 2);
    assert_eq!(parse_results(many, 0).expect("parse").len(), 0);
    assert!(parse_results("not json", 5).is_err());
    assert!(parse_results("{\"result\":false,\"data\":{\"data\":[]}}", 5).is_err());
    assert!(parse_results("{\"unexpected\":true}", 5).is_err());
    assert_eq!(
        parse_results("{\"results\":[]}", 5).expect("parse").len(),
        0
    );
    assert_eq!(
        parse_results(r#"[{"id":"a","url":"https://x/a.gif"}]"#, 5)
            .expect("parse")
            .len(),
        1
    );
}

#[test]
fn truncated_and_mutated_gif_json_never_panics_and_keeps_invariants() {
    let valid = r#"{"result":true,"data":{"data":[{"id":12345,"title":"Happy cat","file":{"sm":{"gif":{"url":"https://media.klipy.com/sm.gif"}},"hd":{"gif":{"url":"https://media.klipy.com/hd.gif"}}}}]}}"#;
    assert_eq!(parse_results(valid, 10).expect("parse").len(), 1);
    for end in 0..valid.len() {
        let _ = parse_results(&valid[..end], 5);
    }
    let alphabet = b"{}[],:\"0123456789-tfnul /.";
    let mut state = 0x61f0_1234u64;
    for _ in 0..512 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut bytes = valid.as_bytes().to_vec();
        for _ in 0..2 {
            let pos = (state as usize) % bytes.len();
            bytes[pos] = alphabet[((state >> 32) as usize) % alphabet.len()];
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
        }
        let text = String::from_utf8_lossy(&bytes);
        if let Ok(results) = parse_results(&text, 3) {
            assert!(results.len() <= 3);
            for result in results {
                assert!(!result.id.is_empty() && result.id.chars().count() <= 120);
                assert!(!result.title.is_empty() && result.title.chars().count() <= 200);
                assert!(!result.title.chars().any(char::is_control));
                assert!(result.url.starts_with("https://") || result.url.starts_with("http://"));
                assert!(!result.url.chars().any(char::is_control));
                if let Some(preview) = result.preview_url {
                    assert!(preview.starts_with("https://") || preview.starts_with("http://"));
                    assert!(!preview.chars().any(char::is_control));
                }
            }
        }
    }
}

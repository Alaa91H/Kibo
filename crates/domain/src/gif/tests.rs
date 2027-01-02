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
    // Keyless providers pass without any API key.
    for provider in keyless_providers(false) {
        let keyless = GifPolicy {
            enabled: true,
            network_consent: true,
            provider: provider.into(),
            api_key: None,
        };
        assert!(check_search(&keyless).is_ok(), "{provider}");
    }
}

#[test]
fn search_plan_prefers_keyless_fallbacks() {
    assert_eq!(
        search_plan("gifsso", false),
        vec!["gifsso".to_string(), "gifsnap".to_string()]
    );
    assert_eq!(
        search_plan("gifsnap", false),
        vec!["gifsnap".to_string(), "gifsso".to_string()]
    );
    // A keyed provider without a key is skipped and the keyless ones run.
    assert_eq!(
        search_plan("klipy", false),
        vec!["gifsso".to_string(), "gifsnap".to_string()]
    );
    assert_eq!(
        search_plan("klipy", true),
        vec![
            "klipy".to_string(),
            "gifsso".to_string(),
            "gifsnap".to_string()
        ]
    );
    assert_eq!(
        search_plan("", false),
        vec!["gifsso".to_string(), "gifsnap".to_string()]
    );
    // A sticker-only or unknown id never receives GIF requests.
    assert_eq!(
        search_plan(STICKERSAPI_PROVIDER, true),
        vec!["gifsso".to_string(), "gifsnap".to_string()]
    );
    assert_eq!(
        search_plan("unknown", true),
        vec!["gifsso".to_string(), "gifsnap".to_string()]
    );
}

#[test]
fn keyless_providers_build_urls_without_api_key() {
    let gifsso = build_search_url_for(GIFSSO_PROVIDER, GIFSSO_ENDPOINT, "", "  مرحبا ١٢ ", 24)
        .expect("gifs.so url");
    assert_eq!(
        gifsso,
        "https://gifs.so/api/rest/gifs?query=%D9%85%D8%B1%D8%AD%D8%A8%D8%A7%2012&limit=24"
    );
    let gifsnap = build_search_url_for(GIFSNAP_PROVIDER, GIFSNAP_ENDPOINT, "", "happy cat", 12)
        .expect("gifsnap url");
    assert_eq!(
        gifsnap,
        "https://gifsnap.com/api/v1/gifs/search?q=happy%20cat&limit=12&page=1"
    );
    assert_eq!(localize_search_url(GIFSSO_PROVIDER, &gifsso, "ar"), gifsso);
    assert_eq!(
        build_trending_url_for(GIFSSO_PROVIDER, GIFSSO_ENDPOINT, 24).expect("featured"),
        "https://gifs.so/api/rest/gifs?limit=24"
    );
    assert_eq!(
        build_trending_url_for(GIFSNAP_PROVIDER, GIFSNAP_ENDPOINT, 24).expect("trending"),
        "https://gifsnap.com/api/v1/gifs/trending?limit=24&page=1"
    );
    assert!(build_trending_url_for("klipy", DEFAULT_ENDPOINT, 24).is_err());
    assert_eq!(provider_endpoint(GIFSSO_PROVIDER, None), "https://gifs.so");
    assert_eq!(
        provider_endpoint(GIFSNAP_PROVIDER, Some("https://ignored.example")),
        "https://gifsnap.com/api/v1"
    );
    // Custom without an endpoint never falls back to the KLIPY host.
    assert_eq!(provider_endpoint("custom", None), "");
    assert!(build_search_url_for("custom", "", "key", "cat", 5).is_err());
}

#[test]
fn sticker_providers_build_urls_and_parse_filters_webp() {
    assert_eq!(
        build_sticker_url(GIFSNAP_PROVIDER, None, 24).expect("trending"),
        "https://gifsnap.com/api/v1/stickers/trending?limit=24&page=1"
    );
    assert_eq!(
        build_sticker_url(GIFSNAP_PROVIDER, Some("حب"), 24).expect("search"),
        "https://gifsnap.com/api/v1/stickers/search?q=%D8%AD%D8%A8&limit=24&page=1"
    );
    assert_eq!(
        build_sticker_url(STICKERSAPI_PROVIDER, None, 24).expect("downloads"),
        "https://stickerapi.sbs/api/stickers?sort=downloads&page=1"
    );
    assert_eq!(
        build_sticker_url(STICKERSAPI_PROVIDER, Some("cat"), 10).expect("search"),
        "https://stickerapi.sbs/api/search?q=cat&limit=10"
    );
    assert!(build_sticker_url("other", None, 24).is_err());
    let gifsnap = r#"{"data":[{"id":"giphy_1","title":"Love Sticker","url":"https://media2.giphy.com/stickers/love.gif","preview_url":"https://media2.giphy.com/stickers/love.webp","width":200,"height":200,"type":"stickers","source":"giphy"}]}"#;
    let list = parse_sticker_results(GIFSNAP_PROVIDER, gifsnap, 24).expect("gifsnap stickers");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].url, "https://media2.giphy.com/stickers/love.gif");
    // WebP previews are dropped so the GIF original is used for the preview.
    assert_eq!(list[0].preview_url, None);
    let stickers_api = r#"{
        "items": [
            { "slug": "4238-cat-pee", "name": "Cat Pe", "image": "https://cdn.stickers.gg/stickers/4238-cat-pee.gif", "type": "gif" },
            { "slug": "webp-one", "name": "Web", "image": "https://cdn.stickers.gg/stickers/webp-one.webp", "type": "webp" },
            { "slug": "png-one", "name": "", "image": "https://cdn.stickers.gg/stickers/png-one.png", "type": "png" },
            { "slug": "bad", "name": "Bad", "image": "ftp://x/y.gif" }
        ]
    }"#;
    let list = parse_sticker_results(STICKERSAPI_PROVIDER, stickers_api, 24).expect("stickersapi");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, "4238-cat-pee");
    assert_eq!(
        list[0].url,
        "https://cdn.stickers.gg/stickers/4238-cat-pee.gif"
    );
    assert_eq!(list[0].preview_url, None);
    assert_eq!(list[1].title, "Sticker");
    assert!(parse_sticker_results("other", stickers_api, 24).is_err());
}

#[test]
fn parses_gifs_so_items_shape() {
    let json = r#"{
        "items": [
            {
                "id": "1014893256114834950",
                "title": "Angry Mad GIF",
                "description": "A child points angrily",
                "gifUrl": "https://media.gifs.so/gifs/1014.gif",
                "thumbnailUrl": "https://media.gifs.so/thumbs/1014.png",
                "mp4Url": "https://media.gifs.so/videos/1014.mp4",
                "width": 480,
                "height": 270
            },
            { "id": "2", "title": "no media" }
        ]
    }"#;
    let results = parse_results(json, 10).expect("parse");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "1014893256114834950");
    assert_eq!(results[0].title, "Angry Mad GIF");
    assert_eq!(results[0].url, "https://media.gifs.so/gifs/1014.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.gifs.so/thumbs/1014.png")
    );
    // GifSnap sticker rows reuse the flat data[] shape (GIF media, not preview).
    let sticker = r#"{"data":[{"id":"s1","title":"Wave","url":"https://media.giphy.com/stickers/wave.gif","preview_url":"https://media.giphy.com/stickers/wave.webp"}]}"#;
    let results = parse_results(sticker, 5).expect("parse");
    assert_eq!(results[0].url, "https://media.giphy.com/stickers/wave.gif");
    assert_eq!(
        results[0].preview_url.as_deref(),
        Some("https://media.giphy.com/stickers/wave.webp")
    );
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
fn provider_registry_is_the_single_source_of_provider_metadata() {
    let gif_ids: Vec<&str> = PROVIDERS.iter().filter(|p| p.gif).map(|p| p.id).collect();
    assert_eq!(gif_ids, GIF_PROVIDERS.to_vec());
    assert_eq!(
        keyless_providers(false),
        vec![GIFSSO_PROVIDER, GIFSNAP_PROVIDER]
    );
    assert_eq!(
        keyless_providers(true),
        vec![GIFSNAP_PROVIDER, STICKERSAPI_PROVIDER]
    );
    for spec in &PROVIDERS {
        assert_eq!(
            spec.trending,
            matches!(spec.id, GIFSSO_PROVIDER | GIFSNAP_PROVIDER),
            "{}",
            spec.id
        );
        assert!(
            !spec.gif || spec.localizes == spec.requires_key,
            "{}",
            spec.id
        );
    }
    for id in GIF_PROVIDERS {
        let spec = provider_spec(id).unwrap_or_else(|| panic!("missing provider {id}"));
        assert_eq!(spec.id, id);
        assert!(!spec.label.is_empty());
        assert_eq!(provider_label(id), spec.label);
        assert_eq!(provider_endpoint(id, None), spec.endpoint);
        assert_eq!(provider_requires_key(id), spec.requires_key);
        assert_eq!(uses_custom_endpoint(id), spec.custom_endpoint);
        let policy = GifPolicy {
            enabled: true,
            network_consent: true,
            provider: id.into(),
            api_key: None,
        };
        assert_eq!(check_search(&policy).is_ok(), !spec.requires_key, "{id}");
    }
    let mut labels: Vec<&str> = PROVIDERS.iter().map(|p| p.label).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), PROVIDERS.len(), "provider labels are unique");
    let mut ids: Vec<&str> = PROVIDERS.iter().map(|p| p.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), PROVIDERS.len(), "provider ids are unique");
    // The sticker-only provider is not selectable as a GIF provider.
    assert!(!GIF_PROVIDERS.contains(&STICKERSAPI_PROVIDER));
    assert!(!provider_supports_gif(STICKERSAPI_PROVIDER));
    assert!(!provider_supports_gif("unknown"));
    assert!(provider_supports_stickers(STICKERSAPI_PROVIDER));
    assert!(provider_supports_stickers(GIFSNAP_PROVIDER));
    assert!(!provider_supports_stickers(GIFSSO_PROVIDER));
    // Unknown ids keep the legacy KLIPY-compatible fallback behavior.
    assert_eq!(provider_label("unknown"), "");
    assert_eq!(
        provider_spec(" gifsso ").map(|s| s.id),
        Some(GIFSSO_PROVIDER)
    );
    assert_eq!(provider_endpoint("unknown", None), DEFAULT_ENDPOINT);
    assert!(provider_requires_key("unknown"));
    // Only the custom provider reads the configured endpoint.
    assert_eq!(
        provider_endpoint(CUSTOM_PROVIDER, Some("https://my.example")),
        "https://my.example"
    );
    assert_eq!(provider_endpoint(CUSTOM_PROVIDER, None), "");
    assert_eq!(
        provider_endpoint(KLIPY_PROVIDER, Some("https://ignored.example")),
        DEFAULT_ENDPOINT
    );
    assert_eq!(
        provider_endpoint(GIPHY_PROVIDER, Some("https://ignored.example")),
        GIPHY_ENDPOINT
    );
}

#[test]
fn run_fallback_stops_at_the_first_non_empty_result() {
    let result = |id: &str| GifResult {
        id: id.into(),
        title: id.into(),
        url: format!("https://example.com/{id}.gif"),
        preview_url: None,
    };
    let plan = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let mut tried = Vec::new();
    let outcome = run_fallback(plan, "none", |provider| {
        tried.push(provider.to_string());
        match provider {
            "a" => Err("a down".into()),
            "b" => Ok(Vec::new()),
            _ => Ok(vec![result("c")]),
        }
    });
    assert_eq!(tried, ["a", "b", "c"]);
    assert_eq!(outcome.provider, "c");
    assert_eq!(outcome.result.expect("results")[0].id, "c");

    // A provider that answered with an empty list decides when none has results.
    let outcome = run_fallback(["a".to_string(), "b".to_string()], "none", |provider| {
        if provider == "a" {
            Err("a down".into())
        } else {
            Ok(Vec::new())
        }
    });
    assert_eq!(outcome.provider, "b");
    assert!(outcome.result.expect("empty").is_empty());

    // When every provider fails, the last error is returned.
    let outcome = run_fallback(["a".to_string(), "b".to_string()], "none", |provider| {
        Err(format!("{provider} failed"))
    });
    assert_eq!(outcome.provider, "");
    assert_eq!(outcome.result.unwrap_err(), "b failed");

    // An empty plan uses the caller's message and never calls the closure.
    let outcome = run_fallback(Vec::new(), "no provider", |_| panic!("no attempt"));
    assert_eq!(outcome.result.unwrap_err(), "no provider");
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

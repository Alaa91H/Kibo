//! URL builders and language localization for GIF and sticker requests.

use super::*;
use crate::digits::latin_digits;

/// Percent-encode a query value (RFC 3986 unreserved characters stay as-is).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Build the search request URL. `limit` is clamped to `1..=50`; the query is
/// trimmed, digit-converted (ADR-0015) and URL-encoded.
pub fn build_search_url(
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<String, String> {
    build_search_url_for(KLIPY_PROVIDER, endpoint, api_key, query, limit)
}

/// Trim, fold Arabic diacritics/tatweel and collapse whitespace so searches
/// in Arabic and every other Unicode language reach the provider cleanly.
pub fn normalize_query(query: &str) -> String {
    let cleaned: String = query
        .chars()
        .filter(|ch| {
            !matches!(
                *ch as u32,
                0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640
            )
        })
        .map(|ch| match ch {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            _ => ch,
        })
        .collect();
    latin_digits(&cleaned)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Append the interface language to a search URL for providers that accept
/// localization (`giphy` uses `lang`, custom and KLIPY use `lang`). The
/// keyless providers return language-neutral feeds and stay unchanged, as do
/// unknown or malformed language codes.
pub fn localize_search_url(provider: &str, url: &str, lang: &str) -> String {
    let code = lang
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if code.len() != 2 || !code.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return url.to_string();
    }
    if provider_spec(provider).is_some_and(|spec| spec.localizes) {
        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}lang={code}")
    } else {
        url.to_string()
    }
}

/// Build a localized search URL for one provider id.
pub fn build_search_url_for_lang(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
    lang: &str,
) -> Result<String, String> {
    let url = build_search_url_for(provider, endpoint, api_key, query, limit)?;
    let localized = localize_search_url(provider, &url, lang);
    if localized.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(localized)
}

/// Build the search request URL for one provider id (`gifsso`, `gifsnap`,
/// `klipy`, `giphy` or `custom`). Every provider validates the endpoint and
/// query the same way; keyed providers also validate the API key. gifs.so
/// takes `query` and `limit`, GifSnap takes `q`, `limit` and `page`.
pub fn build_search_url_for(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<String, String> {
    let base = endpoint.trim().trim_end_matches('/');
    validate_endpoint(base)?;
    let key = api_key.trim();
    if provider_requires_key(provider) && !valid_api_key(key) {
        return Err("invalid GIF API key".into());
    }
    if query.chars().any(char::is_control) {
        return Err("GIF search query has control characters".into());
    }
    if query.trim().chars().count() > MAX_QUERY_CHARS {
        return Err(format!(
            "GIF search query is longer than {MAX_QUERY_CHARS} characters"
        ));
    }
    let normalized = normalize_query(query);
    let query = normalized.as_str();
    if query.is_empty() {
        return Err("GIF search query is empty".into());
    }
    let limit = limit.clamp(1, MAX_LIMIT);
    let encoded = url_encode(query);
    let url = match provider {
        GIFSSO_PROVIDER => format!("{base}/api/rest/gifs?query={encoded}&limit={limit}"),
        GIFSNAP_PROVIDER => {
            format!("{base}/gifs/search?q={encoded}&limit={limit}&page=1")
        }
        GIPHY_PROVIDER => format!(
            "{base}/v1/gifs/search?api_key={}&q={encoded}&limit={limit}",
            url_encode(key)
        ),
        CUSTOM_PROVIDER => format!(
            "{base}/search?q={encoded}&per_page={limit}&key={}",
            url_encode(key)
        ),
        _ => {
            if is_klipy_endpoint(base) {
                let per_page = limit.max(KLIPY_MIN_PER_PAGE);
                format!(
                    "{base}/api/v1/{}/gifs/search?q={encoded}&per_page={per_page}",
                    url_encode(key)
                )
            } else {
                format!(
                    "{base}/search?q={encoded}&per_page={limit}&key={}",
                    url_encode(key)
                )
            }
        }
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

/// Build the featured / trending feed URL for a keyless GIF provider (gifs.so
/// or GifSnap). Keyed providers have no keyless trending feed and return an
/// error, so the caller moves on to the next provider in the search plan.
pub fn build_trending_url_for(
    provider: &str,
    endpoint: &str,
    limit: usize,
) -> Result<String, String> {
    if !provider_spec(provider).is_some_and(|spec| spec.trending) {
        return Err(format!("GIF provider '{provider}' has no trending feed"));
    }
    let base = endpoint.trim().trim_end_matches('/');
    validate_endpoint(base)?;
    let limit = limit.clamp(1, MAX_LIMIT);
    let url = match provider {
        GIFSSO_PROVIDER => format!("{base}/api/rest/gifs?limit={limit}"),
        GIFSNAP_PROVIDER => format!("{base}/gifs/trending?limit={limit}&page=1"),
        _ => return Err(format!("GIF provider '{provider}' has no trending feed")),
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

/// Build the sticker feed URL for a keyless sticker provider: GifSnap
/// (`/stickers/trending`, `/stickers/search`) or StickersAPI (`/stickers`,
/// `/search`). `query` empty or `None` loads the trending stickers.
pub fn build_sticker_url(
    provider: &str,
    query: Option<&str>,
    limit: usize,
) -> Result<String, String> {
    let limit = limit.clamp(1, MAX_LIMIT);
    let encoded = match query {
        Some(raw) => {
            if raw.chars().any(char::is_control) {
                return Err("sticker search query has control characters".into());
            }
            if raw.trim().chars().count() > MAX_QUERY_CHARS {
                return Err(format!(
                    "sticker search query is longer than {MAX_QUERY_CHARS} characters"
                ));
            }
            let normalized = normalize_query(raw);
            if normalized.is_empty() {
                None
            } else {
                Some(url_encode(&normalized))
            }
        }
        None => None,
    };
    let url = match (provider, encoded) {
        (GIFSNAP_PROVIDER, Some(q)) => {
            format!("{GIFSNAP_ENDPOINT}/stickers/search?q={q}&limit={limit}&page=1")
        }
        (GIFSNAP_PROVIDER, None) => {
            format!("{GIFSNAP_ENDPOINT}/stickers/trending?limit={limit}&page=1")
        }
        (STICKERSAPI_PROVIDER, Some(q)) => {
            format!("{STICKERSAPI_ENDPOINT}/search?q={q}&limit={limit}")
        }
        (STICKERSAPI_PROVIDER, None) => {
            format!("{STICKERSAPI_ENDPOINT}/stickers?sort=downloads&page=1")
        }
        _ => return Err(format!("unknown sticker provider '{provider}'")),
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

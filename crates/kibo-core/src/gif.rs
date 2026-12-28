//! GIF search policy (KBoard port K8): off by default, and a search needs
//! explicit network consent plus a KLIPY API key.
//!
//! The default endpoint is KLIPY (`https://api.klipy.com`). Its current
//! search API takes the app key in the path (`/api/v1/{app_key}/gifs/search`)
//! with `q` and `per_page` query parameters. A custom endpoint (for example a
//! local mock in tests) uses `{endpoint}/search?q=..&per_page=..&key=..`.
//! Response parsing accepts both the nested KLIPY shape
//! (`{"result":true,"data":{"data":[...]}}`) and flat `results` / `data`
//! lists. Nothing in this module touches the network.

use serde_json::Value;

use crate::digits::latin_digits;

/// Default GIF provider base URL (KLIPY).
pub const DEFAULT_ENDPOINT: &str = "https://api.klipy.com";
const KLIPY_HOST: &str = "api.klipy.com";
/// Longest search query accepted (characters).
pub const MAX_QUERY_CHARS: usize = 100;
/// Highest number of results requested or returned.
pub const MAX_LIMIT: usize = 50;
/// Lowest `per_page` the KLIPY API accepts; smaller limits request this many
/// and cut the list locally.
const KLIPY_MIN_PER_PAGE: usize = 8;
/// Longest request URL accepted (bytes).
pub const MAX_URL_BYTES: usize = 600;

/// User settings that control GIF search. Every field is off by default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GifPolicy {
    /// GIF search is disabled unless the user turns it on (`gifs.enabled`).
    pub enabled: bool,
    /// Network use needs explicit consent (`gifs.network_consent`).
    pub network_consent: bool,
    /// KLIPY API key (`gifs.api_key` or `KIBO_KLIPY_KEY`).
    pub api_key: Option<String>,
}

/// One GIF returned by a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GifResult {
    /// Provider id or slug.
    pub id: String,
    /// Short human-readable title.
    pub title: String,
    /// Direct media URL (https/http only).
    pub url: String,
    /// Smaller preview URL when the provider offers a different one.
    pub preview_url: Option<String>,
}

fn valid_api_key(key: &str) -> bool {
    let key = key.trim();
    !key.is_empty()
        && key.len() <= 200
        && !key.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

/// Check whether a GIF search may run. Returns the reason when it may not:
/// disabled (the default), missing consent, missing or invalid API key.
pub fn check_search(policy: &GifPolicy) -> Result<(), String> {
    if !policy.enabled {
        return Err("GIF search is off by default; set gifs.enabled=true in config.json".into());
    }
    if !policy.network_consent {
        return Err(
            "GIF search needs explicit network consent (set gifs.network_consent=true or pass --consent)"
                .into(),
        );
    }
    match policy.api_key.as_deref() {
        Some(key) if valid_api_key(key) => Ok(()),
        Some(_) => Err("invalid KLIPY API key".into()),
        None => Err("GIF search needs a KLIPY API key (set gifs.api_key or KIBO_KLIPY_KEY)".into()),
    }
}

/// Check a GIF provider base URL: HTTPS everywhere, plain HTTP only for
/// localhost / 127.0.0.1 / [::1], no credentials, whitespace, query or fragment.
pub fn validate_endpoint(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 300
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || trimmed.contains('@')
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err("invalid GIF endpoint URL".into());
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        return if rest.is_empty() || rest.starts_with('/') {
            Err("invalid GIF endpoint URL".into())
        } else {
            Ok(())
        };
    }
    let Some(rest) = trimmed.strip_prefix("http://") else {
        return Err("GIF endpoint must start with https:// (http:// only for localhost)".into());
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err("invalid GIF endpoint URL".into());
    }
    let host_ok = if let Some(stripped) = authority.strip_prefix('[') {
        match stripped.split_once(']') {
            Some((inside, after)) => {
                let port_ok = after.is_empty()
                    || after.strip_prefix(':').is_some_and(|port| {
                        !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit())
                    });
                port_ok && inside == "::1"
            }
            None => false,
        }
    } else {
        match authority.split_once(':') {
            Some((_, port)) if port.is_empty() || !port.chars().all(|ch| ch.is_ascii_digit()) => {
                false
            }
            Some((name, _)) => matches!(name, "localhost" | "127.0.0.1"),
            None => matches!(authority, "localhost" | "127.0.0.1"),
        }
    };
    if host_ok {
        Ok(())
    } else {
        Err("plain http:// is allowed only for localhost; use https:// for remote servers".into())
    }
}

fn is_klipy_endpoint(endpoint: &str) -> bool {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))
        .unwrap_or("");
    rest.split('/')
        .next()
        .is_some_and(|authority| authority.eq_ignore_ascii_case(KLIPY_HOST))
}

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
    let base = endpoint.trim().trim_end_matches('/');
    validate_endpoint(base)?;
    let key = api_key.trim();
    if !valid_api_key(key) {
        return Err("invalid KLIPY API key".into());
    }
    let query = latin_digits(query.trim());
    if query.is_empty() {
        return Err("GIF search query is empty".into());
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(format!(
            "GIF search query is longer than {MAX_QUERY_CHARS} characters"
        ));
    }
    if query.chars().any(char::is_control) {
        return Err("GIF search query has control characters".into());
    }
    let limit = limit.clamp(1, MAX_LIMIT);
    let encoded = url_encode(&query);
    let url = if is_klipy_endpoint(base) {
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
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

fn http_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let scheme_ok = trimmed.starts_with("https://") || trimmed.starts_with("http://");
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or("");
    if !scheme_ok || rest.is_empty() || trimmed.len() > 2000 {
        return None;
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return None;
    }
    Some(trimmed.to_string())
}

fn url_field(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => http_url(text),
        Value::Object(_) => {
            let url = value.get("url").and_then(Value::as_str)?;
            http_url(url)
        }
        _ => None,
    }
}

fn first_url(object: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| object.get(*key).and_then(url_field))
}

fn media_from_klipy_file(file: &Value) -> Option<(String, Option<String>)> {
    let selected = ["sm", "md", "hd", "xs"].iter().find_map(|size| {
        let size_obj = file.get(*size)?;
        first_url(size_obj, &["gif", "webp", "mp4", "jpg"])
    })?;
    let preview = ["hd", "md", "sm", "xs"].iter().find_map(|size| {
        let size_obj = file.get(*size)?;
        size_obj.get("gif").and_then(url_field)
    });
    let preview_url = preview.filter(|other| other != &selected);
    Some((selected, preview_url))
}

fn media_from_item(item: &Value) -> Option<(String, Option<String>)> {
    if let Some(file) = item.get("file")
        && let Some(found) = media_from_klipy_file(file)
    {
        return Some(found);
    }
    if let Some(formats) = item.get("media_formats") {
        let url = first_url(formats, &["gif", "tinygif", "mp4", "webp", "tinywebp"]);
        let preview = first_url(formats, &["tinygif", "gif", "tinywebp", "webp"]);
        if let Some(url) = url {
            let preview = preview.filter(|other| other != &url);
            return Some((url, preview));
        }
    }
    if let Some(images) = item.get("images") {
        let url = first_url(images, &["original", "downsized", "fixed_height"]);
        let preview = first_url(images, &["fixed_height", "fixed_height_small", "downsized"]);
        if let Some(url) = url {
            let preview = preview.filter(|other| other != &url);
            return Some((url, preview));
        }
    }
    let url = first_url(
        item,
        &[
            "gif_url",
            "media_url",
            "src",
            "url",
            "preview_url",
            "preview",
        ],
    )?;
    let preview =
        first_url(item, &["preview_url", "preview", "thumbnail"]).filter(|other| other != &url);
    Some((url, preview))
}

fn result_items(root: &Value) -> Option<&Vec<Value>> {
    if let Some(array) = root.as_array() {
        return Some(array);
    }
    if let Some(array) = root.get("results").and_then(Value::as_array) {
        return Some(array);
    }
    let data = root.get("data")?;
    if let Some(array) = data.as_array() {
        return Some(array);
    }
    ["data", "results", "gifs"]
        .iter()
        .find_map(|key| data.get(*key).and_then(Value::as_array))
}

fn parse_item(item: &Value) -> Option<GifResult> {
    let object = item.as_object()?;
    let raw_id = object
        .get("id")
        .and_then(|value| match value {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .or_else(|| {
            object
                .get("slug")
                .and_then(Value::as_str)
                .map(str::to_string)
        })?;
    let id = latin_digits(raw_id.trim());
    if id.is_empty() || id.chars().count() > 120 {
        return None;
    }
    let title_raw = object
        .get("title")
        .and_then(Value::as_str)
        .map(latin_digits)
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "GIF".into());
    let title: String = title_raw.chars().take(200).collect();
    let (url, preview_url) = media_from_item(item)?;
    Some(GifResult {
        id,
        title,
        url,
        preview_url,
    })
}

/// Parse a GIF provider JSON reply. Only http/https media URLs are accepted;
/// malformed items are skipped. Returns an error when the reply has no
/// results list at all.
pub fn parse_results(json: &str, limit: usize) -> Result<Vec<GifResult>, String> {
    let root: Value =
        serde_json::from_str(json).map_err(|_| "GIF provider returned non-JSON".to_string())?;
    if root.get("result").and_then(Value::as_bool) == Some(false) {
        return Err("GIF provider reported result=false".into());
    }
    let items =
        result_items(&root).ok_or_else(|| "GIF response has no results list".to_string())?;
    let limit = limit.min(MAX_LIMIT);
    Ok(items.iter().filter_map(parse_item).take(limit).collect())
}
#[cfg(test)]
#[path = "gif_tests.rs"]
mod tests;

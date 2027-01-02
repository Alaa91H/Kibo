//! Search policy, endpoint validation and result types.

use super::*;

/// Longest search query accepted (characters).
pub const MAX_QUERY_CHARS: usize = 100;
/// Highest number of results requested or returned.
pub const MAX_LIMIT: usize = 50;
/// Lowest `per_page` the KLIPY API accepts; smaller limits request this many
/// and cut the list locally.
pub(super) const KLIPY_MIN_PER_PAGE: usize = 8;
/// Longest request URL accepted (bytes).
pub const MAX_URL_BYTES: usize = 600;

/// User settings that control GIF search. Every field is off by default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GifPolicy {
    /// GIF search is disabled unless the user turns it on (`gifs.enabled`).
    pub enabled: bool,
    /// Network use needs explicit consent (`gifs.network_consent`).
    pub network_consent: bool,
    /// Provider id (`gifsso`, `gifsnap`, `klipy`, `giphy` or `custom`);
    /// empty means a keyed provider.
    pub provider: String,
    /// API key for keyed providers (`gifs.api_key` or `KIBO_KLIPY_KEY`).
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

pub(super) fn valid_api_key(key: &str) -> bool {
    let key = key.trim();
    !key.is_empty()
        && key.len() <= 200
        && !key.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

/// Check whether a GIF search may run. Returns the reason when it may not:
/// disabled (the default), missing consent, or - for keyed providers only -
/// a missing or invalid API key. Keyless providers (gifs.so, GifSnap) need
/// no key.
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
    if !provider_requires_key(&policy.provider) {
        return Ok(());
    }
    match policy.api_key.as_deref() {
        Some(key) if valid_api_key(key) => Ok(()),
        Some(_) => Err("invalid GIF provider API key".into()),
        None => Err(
            "GIF provider needs an API key (KLIPY or GIPHY; set gifs.api_key or KIBO_KLIPY_KEY)"
                .into(),
        ),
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

pub(super) fn is_klipy_endpoint(endpoint: &str) -> bool {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))
        .unwrap_or("");
    rest.split('/')
        .next()
        .is_some_and(|authority| authority.eq_ignore_ascii_case(KLIPY_HOST))
}

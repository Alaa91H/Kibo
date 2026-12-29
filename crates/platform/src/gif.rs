//! GIF search over HTTP (KBoard port K8). Off by default; the caller checks
//! the policy (enabled, consent, API key) before calling [`search`].

use std::sync::Arc;

use domain::gif::{self as core_gif, GifResult};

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
mod tests;

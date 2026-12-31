//! GIF search over HTTP (KBoard port K8). Off by default; the caller checks
//! the policy (enabled, consent, API key) before calling [`search`].

use std::io::Read;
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

/// Upper bound for one GIF preview image (untrusted remote data).
pub const MAX_PREVIEW_BYTES: usize = 2 * 1024 * 1024;

/// Download one HTTP(S) body with a global timeout and a byte cap. `label`
/// prefixes every error (`GIF preview` or `GIF download`).
fn download(url: &str, seconds: u64, max_bytes: usize, label: &str) -> Result<Vec<u8>, String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(format!("unsupported {label} URL"));
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(seconds)))
        .http_status_as_error(false)
        .build()
        .into();
    let response = agent
        .get(trimmed)
        .call()
        .map_err(|err| format!("{label} failed: {err}"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("{label} HTTP {status}"));
    }
    let mut reader = response
        .into_body()
        .into_reader()
        .take((max_bytes + 1) as u64);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|err| format!("{label} failed: {err}"))?;
    if bytes.len() > max_bytes {
        return Err(format!("{label} is too large"));
    }
    Ok(bytes)
}

/// Download one GIF preview image (thumbnail or loop) over HTTP(S). The body
/// is capped and the request times out so a slow or huge response cannot block
/// the UI worker forever.
pub fn fetch_preview(url: &str) -> Result<Vec<u8>, String> {
    download(url, 8, MAX_PREVIEW_BYTES, "GIF preview")
}

/// Upper bound for one original GIF file copied to the clipboard.
pub const MAX_GIF_BYTES: usize = 10 * 1024 * 1024;

/// Download one original GIF over HTTP(S). The body is capped, must start
/// with a GIF87a/GIF89a signature and the request times out.
pub fn fetch_gif(url: &str) -> Result<Vec<u8>, String> {
    let bytes = download(url, 15, MAX_GIF_BYTES, "GIF download")?;
    if !bytes.starts_with(b"GIF87a") && !bytes.starts_with(b"GIF89a") {
        return Err("downloaded file is not a GIF image".into());
    }
    Ok(bytes)
}

/// Save a GIF in the temp folder and put it on the system clipboard with its
/// link. On Windows the file is offered as CF_HDROP so chat apps paste the
/// animated GIF itself, and the link is offered as Unicode text so text
/// fields paste the link. Returns the saved file path.
#[cfg(target_os = "windows")]
pub fn copy_gif_file_and_link(bytes: &[u8], url: &str) -> Result<std::path::PathBuf, String> {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    url.hash(&mut hasher);
    let folder = std::env::temp_dir().join("kibo-gif");
    std::fs::create_dir_all(&folder).map_err(|err| format!("GIF temp folder: {err}"))?;
    let path = folder.join(format!("kibo-{:016x}.gif", hasher.finish()));
    std::fs::write(&path, bytes).map_err(|err| format!("GIF temp file: {err}"))?;
    // Drop files from earlier days so repeated picks cannot fill the temp
    // folder; files from the last day stay so a delayed paste still works.
    if let Ok(entries) = std::fs::read_dir(&folder) {
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_some_and(|age| age > std::time::Duration::from_secs(24 * 60 * 60));
            if old {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    crate::clipboard::write_file_and_text(&path, url)?;
    Ok(path)
}

/// File clipboard is Windows-only; other systems fall back to the link text.
#[cfg(not(target_os = "windows"))]
pub fn copy_gif_file_and_link(_bytes: &[u8], _url: &str) -> Result<std::path::PathBuf, String> {
    Err("GIF file clipboard is only supported on Windows".into())
}

/// Put one local image file on the clipboard as a file drop (Windows).
#[cfg(target_os = "windows")]
pub fn copy_file_to_clipboard(path: &std::path::Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("sticker file not found".into());
    }
    crate::clipboard::write_file_and_text(path, "")
}

/// File clipboard is Windows-only.
#[cfg(not(target_os = "windows"))]
pub fn copy_file_to_clipboard(_path: &std::path::Path) -> Result<(), String> {
    Err("file clipboard is only supported on Windows".into())
}

/// Search GIFs with one provider and interface language, adding the
/// provider's localization parameter when supported.
pub fn search_provider_lang(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
    lang: &str,
) -> Result<Vec<GifResult>, String> {
    let url = core_gif::build_search_url_for_lang(provider, endpoint, api_key, query, limit, lang)?;
    let transport = UreqTransport::new();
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

/// Search GIFs with the real HTTP transport through one provider id
/// (`klipy`, `giphy`, `tenor` or `custom`).
pub fn search_provider(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    search_provider_lang(provider, endpoint, api_key, query, limit, "")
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

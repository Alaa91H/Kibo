//! GIF and online sticker search over HTTP. The caller checks the policy
//! (enabled, consent, and an API key only for keyed providers) before
//! calling [`search_provider`], [`search_trending`] or [`search_stickers`].
//! The default providers (gifs.so, GifSnap, StickersAPI) need no API key.

use std::io::Read;
use std::sync::{Arc, OnceLock};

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
    let body = fetch_json(transport.as_ref(), &url, api_key)?;
    core_gif::parse_results(&body, limit).map_err(|err| sanitize(&err, api_key))
}

/// One JSON GET: network errors, non-2xx statuses and sanitized provider
/// details keep the `GIF ...` error text used by every provider.
fn fetch_json(transport: &dyn HttpTransport, url: &str, api_key: &str) -> Result<String, String> {
    let reply = transport
        .get(url)
        .map_err(|err| sanitize(&format!("GIF request failed: {err}"), api_key))?;
    if !(200..300).contains(&reply.status) {
        let detail = sanitize(&reply.body, api_key);
        return Err(if detail.is_empty() {
            format!("GIF provider error (HTTP {})", reply.status)
        } else {
            format!("GIF provider error (HTTP {}): {detail}", reply.status)
        });
    }
    Ok(reply.body)
}

/// Search the featured / trending feed of a keyless GIF provider through the
/// given transport (used by tests).
pub fn search_trending_with_transport(
    transport: Arc<dyn HttpTransport>,
    provider: &str,
    endpoint: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    let url = core_gif::build_trending_url_for(provider, endpoint, limit)?;
    let body = fetch_json(transport.as_ref(), &url, "")?;
    Ok(without_webp_gifs(
        provider,
        core_gif::parse_results(&body, limit)?,
    ))
}

/// GifSnap GIF rows sometimes point at WebP files or WebP previews that the
/// Windows image loader cannot decode. Drop WebP media and WebP previews so
/// the GIF grid uses real GIF files (or the title card when none exist).
fn without_webp_gifs(provider: &str, list: Vec<GifResult>) -> Vec<GifResult> {
    if provider != core_gif::GIFSNAP_PROVIDER {
        return list;
    }
    list.into_iter()
        .filter(|item| !core_gif::is_webp_url(&item.url))
        .map(|mut item| {
            if item
                .preview_url
                .as_deref()
                .is_some_and(core_gif::is_webp_url)
            {
                item.preview_url = None;
            }
            item
        })
        .collect()
}

/// Search the featured / trending feed of a keyless GIF provider with the
/// real HTTP transport (gifs.so featured feed or GifSnap trending).
pub fn search_trending(
    provider: &str,
    endpoint: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    search_trending_with_transport(Arc::new(UreqTransport::new()), provider, endpoint, limit)
}

/// Search online stickers through the given transport (used by tests).
pub fn search_stickers_with_transport(
    transport: Arc<dyn HttpTransport>,
    provider: &str,
    query: Option<&str>,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    let url = core_gif::build_sticker_url(provider, query, limit)?;
    let body = fetch_json(transport.as_ref(), &url, "")?;
    core_gif::parse_sticker_results(provider, &body, limit)
}

/// Search online stickers with the real HTTP transport. `query` `None` loads
/// the trending stickers; supported providers are GifSnap and StickersAPI.
pub fn search_stickers(
    provider: &str,
    query: Option<&str>,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    search_stickers_with_transport(Arc::new(UreqTransport::new()), provider, query, limit)
}

/// Search online stickers through the keyless fallback plan (GifSnap, then
/// StickersAPI) with a caller-supplied transport (used by tests). `query`
/// `None` loads the trending stickers.
pub fn search_sticker_feed_with_transport(
    transport: Arc<dyn HttpTransport>,
    query: Option<&str>,
    limit: usize,
) -> core_gif::FallbackOutcome {
    core_gif::run_fallback(
        core_gif::keyless_providers(true)
            .into_iter()
            .map(str::to_string),
        "no sticker provider available",
        |provider| search_stickers_with_transport(Arc::clone(&transport), provider, query, limit),
    )
}

/// Search online stickers with the real HTTP transport through the keyless
/// fallback plan (GifSnap, then StickersAPI).
pub fn search_sticker_feed(query: Option<&str>, limit: usize) -> core_gif::FallbackOutcome {
    search_sticker_feed_with_transport(Arc::new(UreqTransport::new()), query, limit)
}

/// Upper bound for one GIF or sticker preview image (untrusted remote data).
pub const MAX_PREVIEW_BYTES: usize = 4 * 1024 * 1024;

/// Build one HTTP agent with a global timeout; non-2xx replies stay readable.
fn http_agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(seconds)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Download one HTTP(S) body with a byte cap through a caller-owned agent.
/// `label` prefixes every error (`GIF preview` or `GIF download`).
fn download_with(
    agent: &ureq::Agent,
    url: &str,
    max_bytes: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(format!("unsupported {label} URL"));
    }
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

/// Download one HTTP(S) body with a global timeout and a byte cap.
fn download(url: &str, seconds: u64, max_bytes: usize, label: &str) -> Result<Vec<u8>, String> {
    download_with(&http_agent(seconds), url, max_bytes, label)
}

/// Shared preview agent: thumbnails reuse one connection pool and timeout
/// instead of building a new HTTP agent for every image.
fn preview_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| http_agent(8))
}

/// Download one GIF preview image (thumbnail or loop) over HTTP(S). The body
/// is capped and the request times out so a slow or huge response cannot block
/// the UI worker forever.
pub fn fetch_preview(url: &str) -> Result<Vec<u8>, String> {
    download_with(preview_agent(), url, MAX_PREVIEW_BYTES, "GIF preview")
}

/// Upper bound for one original GIF file copied to the clipboard (gifs.so
/// originals can reach about 15 MB).
pub const MAX_GIF_BYTES: usize = 20 * 1024 * 1024;
/// Upper bound for one online sticker file copied to the clipboard.
pub const MAX_STICKER_BYTES: usize = 8 * 1024 * 1024;

/// Download one original GIF over HTTP(S). The body is capped, must start
/// with a GIF87a/GIF89a signature and the request times out.
pub fn fetch_gif(url: &str) -> Result<Vec<u8>, String> {
    let bytes = download(url, 20, MAX_GIF_BYTES, "GIF download")?;
    if !bytes.starts_with(b"GIF87a") && !bytes.starts_with(b"GIF89a") {
        return Err("downloaded file is not a GIF image".into());
    }
    Ok(bytes)
}

/// Image file extension detected from the file signature (GIF, PNG, JPEG or
/// WebP); `None` for anything else.
fn sticker_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Download one online sticker image over HTTP(S); the body is capped, must
/// be a GIF, PNG or JPEG file (WebP included) and the request times out.
pub fn fetch_sticker(url: &str) -> Result<Vec<u8>, String> {
    let bytes = download(url, 15, MAX_STICKER_BYTES, "Sticker download")?;
    if sticker_extension(&bytes).is_none() {
        return Err("downloaded file is not a supported image".into());
    }
    Ok(bytes)
}

/// Save an online sticker in the temp folder and put it on the clipboard as a
/// file drop, so chat apps paste the sticker image itself. Returns the saved
/// file path.
#[cfg(target_os = "windows")]
pub fn copy_sticker_file(bytes: &[u8], url: &str) -> Result<std::path::PathBuf, String> {
    use std::hash::{Hash, Hasher};

    let ext = sticker_extension(bytes)
        .ok_or_else(|| "downloaded file is not a supported image".to_string())?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    url.hash(&mut hasher);
    let folder = std::env::temp_dir().join("kibo-stickers");
    std::fs::create_dir_all(&folder).map_err(|err| format!("sticker temp folder: {err}"))?;
    let path = folder.join(format!("kibo-{:016x}.{ext}", hasher.finish()));
    std::fs::write(&path, bytes).map_err(|err| format!("sticker temp file: {err}"))?;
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
    crate::clipboard::write_file_and_text(&path, "")?;
    Ok(path)
}

/// Sticker file clipboard is Windows-only.
#[cfg(not(target_os = "windows"))]
pub fn copy_sticker_file(_bytes: &[u8], _url: &str) -> Result<std::path::PathBuf, String> {
    Err("sticker file clipboard is only supported on Windows".into())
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

/// Search GIFs with one provider and interface language through a
/// caller-supplied transport (used by tests and by the fallback plan).
pub fn search_provider_lang_with_transport(
    transport: Arc<dyn HttpTransport>,
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
    lang: &str,
) -> Result<Vec<GifResult>, String> {
    let url = core_gif::build_search_url_for_lang(provider, endpoint, api_key, query, limit, lang)?;
    let body = fetch_json(transport.as_ref(), &url, api_key)?;
    let list = core_gif::parse_results(&body, limit).map_err(|err| sanitize(&err, api_key))?;
    Ok(without_webp_gifs(provider, list))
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
    search_provider_lang_with_transport(
        Arc::new(UreqTransport::new()),
        provider,
        endpoint,
        api_key,
        query,
        limit,
        lang,
    )
}

/// Search GIFs with the real HTTP transport through one provider id
/// (`gifsso`, `gifsnap`, `klipy`, `giphy` or `custom`).
pub fn search_provider(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    search_provider_lang(provider, endpoint, api_key, query, limit, "")
}

/// Search GIFs through the provider fallback plan for `provider` with a
/// caller-supplied transport (used by tests). A blank `query` loads the
/// featured / trending feed; otherwise the search uses `api_key` (which also
/// decides whether a keyed provider can run) and the interface `lang`.
pub fn search_gifs_with_transport(
    transport: Arc<dyn HttpTransport>,
    provider: &str,
    endpoint: Option<&str>,
    api_key: &str,
    query: &str,
    lang: &str,
    limit: usize,
) -> core_gif::FallbackOutcome {
    let plan = core_gif::search_plan(provider, !api_key.trim().is_empty());
    let trending = query.trim().is_empty();
    core_gif::run_fallback(plan, "no GIF provider available", |id| {
        let base = core_gif::provider_endpoint(id, endpoint);
        if trending {
            search_trending_with_transport(Arc::clone(&transport), id, &base, limit)
        } else {
            search_provider_lang_with_transport(
                Arc::clone(&transport),
                id,
                &base,
                api_key,
                query,
                limit,
                lang,
            )
        }
    })
}

/// Search GIFs with the real HTTP transport through the provider fallback
/// plan. The GIF tab (featured feed and search) and the `kibo gif` command
/// both use this entry point.
pub fn search_gifs(
    provider: &str,
    endpoint: Option<&str>,
    api_key: &str,
    query: &str,
    lang: &str,
    limit: usize,
) -> core_gif::FallbackOutcome {
    search_gifs_with_transport(
        Arc::new(UreqTransport::new()),
        provider,
        endpoint,
        api_key,
        query,
        lang,
        limit,
    )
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

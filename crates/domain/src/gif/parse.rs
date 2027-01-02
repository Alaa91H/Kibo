//! Response parsing for GIF and sticker providers.

use serde_json::Value;

use super::*;
use crate::digits::latin_digits;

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
            "gifUrl",
            "gif_url",
            "mediaUrl",
            "media_url",
            "src",
            "url",
            "previewUrl",
            "preview_url",
            "preview",
        ],
    )?;
    let preview = first_url(
        item,
        &[
            "thumbnailUrl",
            "thumbnail_url",
            "previewUrl",
            "preview_url",
            "preview",
            "thumbnail",
        ],
    )
    .filter(|other| other != &url);
    Some((url, preview))
}

fn result_items(root: &Value) -> Option<&Vec<Value>> {
    if let Some(array) = root.as_array() {
        return Some(array);
    }
    for key in ["results", "items", "data"] {
        if let Some(array) = root.get(key).and_then(Value::as_array) {
            return Some(array);
        }
    }
    let data = root.get("data")?;
    ["data", "results", "gifs", "items"]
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

/// True when the URL path ends with `.webp` (the Windows image loader has no
/// WebP decoder, so these are skipped or used without a preview).
pub fn is_webp_url(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.to_ascii_lowercase().ends_with(".webp")
}

/// StickersAPI reply: `{ "items": [{ "slug", "name", "image", "type" }] }`.
/// Only PNG, GIF and JPEG stickers are kept; WebP items are skipped because
/// the Windows image loader cannot decode WebP.
fn parse_stickers_api(json: &str, limit: usize) -> Result<Vec<GifResult>, String> {
    let root: Value =
        serde_json::from_str(json).map_err(|_| "sticker provider returned non-JSON".to_string())?;
    let items = root
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "sticker response has no results list".to_string())?;
    let limit = limit.min(MAX_LIMIT);
    let mut out = Vec::new();
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        if object
            .get("type")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind.eq_ignore_ascii_case("webp"))
        {
            continue;
        }
        let raw_id =
            object
                .get("slug")
                .or_else(|| object.get("id"))
                .and_then(|value| match value {
                    Value::String(text) => Some(text.clone()),
                    Value::Number(number) => Some(number.to_string()),
                    _ => None,
                });
        let Some(raw_id) = raw_id else {
            continue;
        };
        let id = latin_digits(raw_id.trim());
        if id.is_empty() || id.chars().count() > 120 {
            continue;
        }
        let Some(url) = object
            .get("image")
            .and_then(Value::as_str)
            .and_then(http_url)
        else {
            continue;
        };
        if is_webp_url(&url) {
            continue;
        }
        let title = object
            .get("name")
            .or_else(|| object.get("title"))
            .and_then(Value::as_str)
            .map(latin_digits)
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "Sticker".into());
        let title: String = title.chars().take(200).collect();
        out.push(GifResult {
            id,
            title,
            url,
            preview_url: None,
        });
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

/// Parse a sticker provider JSON reply (GifSnap or StickersAPI).
pub fn parse_sticker_results(
    provider: &str,
    json: &str,
    limit: usize,
) -> Result<Vec<GifResult>, String> {
    match provider {
        // GifSnap sticker previews are WebP and cannot be decoded on Windows;
        // drop them so the preview uses the GIF original instead.
        GIFSNAP_PROVIDER => Ok(parse_results(json, limit)?
            .into_iter()
            .map(|mut item| {
                if item.preview_url.as_deref().is_some_and(is_webp_url) {
                    item.preview_url = None;
                }
                item
            })
            .collect()),
        STICKERSAPI_PROVIDER => parse_stickers_api(json, limit),
        _ => Err(format!("unknown sticker provider '{provider}'")),
    }
}

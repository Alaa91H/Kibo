//! Translation orchestration: endpoint rules, providers by id and one `run` entry.

use domain::config::TranslationConfig;
use domain::translate::{
    Language, MAX_OUTPUT_CHARS, TranslateError, TranslationProvider, clean_input, clean_output,
    detect, language,
};

use crate::translate_apertium::{self as apertium, Apertium};
use crate::translate_deepl::{self as deepl, DeepL};
use crate::translate_google::{self as google, Google};
use crate::translate_libretranslate::{self as libretranslate, LibreTranslate};
use crate::translate_lingva::{self as lingva, Lingva};
use crate::translate_microsoft::{self as microsoft, Microsoft};
use crate::translate_mozhi::{self as mozhi, Mozhi};
use crate::translate_mymemory::{self as mymemory, MyMemory};

/// Check a provider endpoint URL (TL-18): HTTPS everywhere, plain HTTP only
/// for localhost / 127.0.0.1 / [::1], no credentials in the URL, no spaces or
/// control characters, and a well-formed authority (host and optional port).
pub fn validate_endpoint(url: &str) -> Result<(), TranslateError> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 300
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.chars().any(char::is_control)
        || trimmed.contains('@')
    {
        return Err(invalid_url());
    }
    let (secure, rest) = if let Some(rest) = trimmed.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err(TranslateError::Config(
            "server URL must start with https:// (http:// only for localhost)".into(),
        ));
    };
    let host = parse_authority(rest)?;
    if secure || matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        Ok(())
    } else {
        Err(TranslateError::Config(
            "plain http:// is allowed only for localhost; use https:// for remote servers".into(),
        ))
    }
}

fn invalid_url() -> TranslateError {
    TranslateError::Config("invalid server URL".into())
}

fn valid_port(port: &str) -> bool {
    !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) && port.parse::<u16>().is_ok()
}

/// Parse and validate the authority part of an HTTP(S) URL. Returns the host
/// (bracketed for IPv6 literals) for the scheme rule in [`validate_endpoint`].
fn parse_authority(rest: &str) -> Result<String, TranslateError> {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err(invalid_url());
    }
    if let Some(stripped) = authority.strip_prefix('[') {
        let Some((inside, after)) = stripped.split_once(']') else {
            return Err(invalid_url());
        };
        let valid_inside = !inside.is_empty()
            && inside.contains(':')
            && inside
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.'));
        if !valid_inside {
            return Err(invalid_url());
        }
        if let Some(port) = after.strip_prefix(':') {
            if !valid_port(port) {
                return Err(invalid_url());
            }
        } else if !after.is_empty() {
            return Err(invalid_url());
        }
        return Ok(format!("[{inside}]"));
    }
    let host = match authority.split_once(':') {
        Some((host, port)) => {
            if !valid_port(port) {
                return Err(invalid_url());
            }
            host
        }
        None => authority,
    };
    let valid_host = !host.is_empty()
        && !host.starts_with('.')
        && !host.chars().all(|c| c == '.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'));
    if !valid_host {
        return Err(invalid_url());
    }
    Ok(host.to_string())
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

/// Pick the configured URL slot for a provider (`None` for fixed-endpoint
/// providers). Lingva uses `lingva_url`; the Mozhi engines (`mozhi`, `yandex`,
/// `duckduckgo`, `reverso`, `libre`) share `mozhi_url` (same instance,
/// different engine); LibreTranslate uses `libretranslate_url`.
pub fn configured_url<'a>(id: &str, tr: &'a TranslationConfig) -> Option<&'a str> {
    match id {
        lingva::ID => tr.lingva_url.as_deref(),
        mozhi::ID
        | mozhi::YANDEX_ID
        | mozhi::DUCKDUCKGO_ID
        | mozhi::REVERSO_ID
        | mozhi::LIBRE_ID => tr.mozhi_url.as_deref(),
        libretranslate::ID => tr.libretranslate_url.as_deref(),
        _ => None,
    }
}

/// Build a provider from its id and an optional base URL override. Fixed
/// endpoint providers ignore the URL argument.
pub fn provider_from_config(
    id: &str,
    url_override: Option<&str>,
) -> Result<Box<dyn TranslationProvider>, TranslateError> {
    let base_override = url_override.filter(|url| !url.trim().is_empty());
    match id {
        libretranslate::ID => {
            let url = base_override.ok_or_else(|| {
                TranslateError::Config(
                    "provider 'libretranslate' needs translation.libretranslate_url or --url"
                        .into(),
                )
            })?;
            validate_endpoint(url)?;
            Ok(Box::new(LibreTranslate::new(url)))
        }
        lingva::ID => {
            let base = base_override.unwrap_or(lingva::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Lingva::with_base_url(base)))
        }
        mozhi::ID => {
            let base = base_override.unwrap_or(mozhi::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Mozhi::with_base_url(base)))
        }
        mozhi::YANDEX_ID => {
            let base = base_override.unwrap_or(mozhi::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Mozhi::yandex_with_base_url(base)))
        }
        mozhi::DUCKDUCKGO_ID => {
            let base = base_override.unwrap_or(mozhi::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Mozhi::duckduckgo_with_base_url(base)))
        }
        mozhi::REVERSO_ID => {
            let base = base_override.unwrap_or(mozhi::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Mozhi::reverso_with_base_url(base)))
        }
        mozhi::LIBRE_ID => {
            let base = base_override.unwrap_or(mozhi::DEFAULT_BASE_URL);
            validate_endpoint(base)?;
            Ok(Box::new(Mozhi::libre_with_base_url(base)))
        }
        google::ID => Ok(Box::new(Google::new())),
        microsoft::ID => Ok(Box::new(Microsoft::new())),
        deepl::ID => Ok(Box::new(DeepL::new())),
        apertium::ID => Ok(Box::new(Apertium::new())),
        mymemory::ID => Ok(Box::new(MyMemory::new())),
        other => Err(TranslateError::Config(format!(
            "unknown translation provider '{other}' (available: {})",
            domain::translate::PROVIDER_IDS.join(", ")
        ))),
    }
}

/// Build a provider from its id and the parsed translation config, applying an
/// optional CLI `--url` override for providers that accept a custom server.
pub fn provider_from_translation_config(
    id: &str,
    tr: &TranslationConfig,
    url_override: Option<&str>,
) -> Result<Box<dyn TranslationProvider>, TranslateError> {
    provider_from_config(id, url_override.or_else(|| configured_url(id, tr)))
}

/// Availability check for one provider: builds it (including URL validation)
/// and translates one fixed harmless word. No user text is sent.
pub fn check_provider(id: &str, url: Option<&str>) -> Result<(), TranslateError> {
    provider_from_config(id, url)?.probe()
}

/// Availability check using the parsed translation config.
pub fn check_provider_from_translation_config(
    id: &str,
    tr: &TranslationConfig,
) -> Result<(), TranslateError> {
    provider_from_translation_config(id, tr, None)?.probe()
}

/// One translation request.
pub struct Request<'a> {
    pub text: &'a str,
    /// Explicit source code, or `None`/`Some("auto")` for local detection.
    pub source: Option<&'a str>,
    pub target: &'a str,
    pub provider: &'a dyn TranslationProvider,
    /// True when the user agreed to send text to a network provider.
    pub consent: bool,
}

/// What was translated, with the resolved languages and provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    pub provider: &'static str,
    pub source: &'static Language,
    pub target: &'static Language,
}

/// Validate input, resolve languages, enforce consent and run the provider.
pub fn run(request: Request<'_>) -> Result<Outcome, TranslateError> {
    run_cancellable(request, &|| false)
}

/// Like [`run`], but checks `cancelled` before sending anything, before the
/// provider starts, between provider chunks where supported, and after the
/// reply arrives. A cancelled request returns [`TranslateError::Cancelled`].
pub fn run_cancellable(
    request: Request<'_>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Outcome, TranslateError> {
    if cancelled() {
        return Err(TranslateError::Cancelled);
    }
    let cleaned = clean_input(request.text);
    if cleaned.is_empty() {
        return Err(TranslateError::EmptyInput);
    }
    let target = language(request.target)
        .ok_or_else(|| TranslateError::UnknownLanguage(request.target.trim().into()))?;
    let explicit = request
        .source
        .map(str::trim)
        .filter(|code| !code.is_empty() && !code.eq_ignore_ascii_case("auto"));
    let source = match explicit {
        Some(code) => language(code).ok_or_else(|| TranslateError::UnknownLanguage(code.into()))?,
        None => detect(&cleaned).ok_or(TranslateError::UndetectedSource)?,
    };
    if source.code == target.code {
        return Err(TranslateError::SameLanguage(source.code.into()));
    }
    if request.provider.requires_network() && !request.consent {
        return Err(TranslateError::Consent {
            provider: request.provider.id().into(),
        });
    }
    let raw = request
        .provider
        .translate_cancellable(&cleaned, source, target, cancelled)?;
    if cancelled() {
        return Err(TranslateError::Cancelled);
    }
    let text = clean_output(&raw, MAX_OUTPUT_CHARS);
    if text.is_empty() {
        return Err(TranslateError::Protocol(
            "provider returned empty text".into(),
        ));
    }
    Ok(Outcome {
        text,
        provider: request.provider.id(),
        source,
        target,
    })
}

#[cfg(test)]
mod tests;

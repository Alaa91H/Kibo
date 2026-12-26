//! Translation orchestration: endpoint rules, providers by id and one `run` entry.

use kibo_core::translate::{
    Language, MAX_OUTPUT_CHARS, TranslateError, TranslationProvider, clean_input, clean_output,
    detect, language,
};

use crate::translate_libretranslate::{self as libretranslate, LibreTranslate};
use crate::translate_mymemory::{self as mymemory, MyMemory};

/// Check a provider endpoint URL (TL-18): HTTPS everywhere, plain HTTP only
/// for localhost / 127.0.0.1 / [::1], no credentials in the URL, no spaces.
pub fn validate_endpoint(url: &str) -> Result<(), TranslateError> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 300
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.contains('@')
    {
        return Err(TranslateError::Config("invalid server URL".into()));
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        if rest.is_empty() {
            return Err(TranslateError::Config("invalid server URL".into()));
        }
        return Ok(());
    }
    let Some(rest) = trimmed.strip_prefix("http://") else {
        return Err(TranslateError::Config(
            "server URL must start with https:// (http:// only for localhost)".into(),
        ));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err(TranslateError::Config("invalid server URL".into()));
    }
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        match stripped.split_once(']') {
            Some((inside, after)) => {
                let port_ok = after.is_empty()
                    || after.strip_prefix(':').is_some_and(|port| {
                        !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
                    });
                if !port_ok {
                    return Err(TranslateError::Config("invalid server URL".into()));
                }
                format!("[{inside}]")
            }
            None => return Err(TranslateError::Config("invalid server URL".into())),
        }
    } else {
        match authority.split_once(':') {
            Some((_, port)) if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) => {
                return Err(TranslateError::Config("invalid server URL".into()));
            }
            Some((name, _)) => name.to_string(),
            None => authority.to_string(),
        }
    };
    if matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        Ok(())
    } else {
        Err(TranslateError::Config(
            "plain http:// is allowed only for localhost; use https:// for remote servers".into(),
        ))
    }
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

/// Build a provider from its id and the configured LibreTranslate URL.
pub fn provider_from_config(
    id: &str,
    libretranslate_url: Option<&str>,
) -> Result<Box<dyn TranslationProvider>, TranslateError> {
    match id {
        libretranslate::ID => {
            let url = libretranslate_url
                .filter(|url| !url.trim().is_empty())
                .ok_or_else(|| {
                    TranslateError::Config(
                        "provider 'libretranslate' needs translation.libretranslate_url or --url"
                            .into(),
                    )
                })?;
            validate_endpoint(url)?;
            Ok(Box::new(LibreTranslate::new(url)))
        }
        mymemory::ID => Ok(Box::new(MyMemory::new())),
        other => Err(TranslateError::Config(format!(
            "unknown translation provider '{other}' (available: {})",
            kibo_core::translate::PROVIDER_IDS.join(", ")
        ))),
    }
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
    let raw = request.provider.translate(&cleaned, source, target)?;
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
mod tests {
    use super::*;

    struct EchoProvider {
        network: bool,
        reply: Result<String, TranslateError>,
    }

    impl EchoProvider {
        fn new(reply: &str) -> Self {
            Self {
                network: true,
                reply: Ok(reply.into()),
            }
        }
    }

    impl TranslationProvider for EchoProvider {
        fn id(&self) -> &'static str {
            "echo"
        }
        fn requires_network(&self) -> bool {
            self.network
        }
        fn translate(
            &self,
            _text: &str,
            source: &Language,
            target: &Language,
        ) -> Result<String, TranslateError> {
            let _ = (source, target);
            self.reply.clone()
        }
    }

    fn run_echo(
        text: &str,
        source: Option<&str>,
        target: &str,
        reply: &str,
    ) -> Result<Outcome, TranslateError> {
        let provider = EchoProvider::new(reply);
        run(Request {
            text,
            source,
            target,
            provider: &provider,
            consent: true,
        })
    }

    #[test]
    fn validate_endpoint_allows_https_and_local_http_only() {
        for ok in [
            "https://translate.example",
            "https://translate.example:8443/api",
            "http://localhost:5000",
            "http://127.0.0.1:5000/",
            "http://[::1]:5000",
        ] {
            assert!(validate_endpoint(ok).is_ok(), "should accept {ok}");
        }
        for bad in [
            "http://example.com",
            "http://localhost.evil.com",
            "http://192.168.1.5:5000",
            "ftp://example.com",
            "https://user:pass@example.com",
            "https://example.com/a b",
            "",
            "https://",
            "http://",
            "http://[::1",
            "http://[::1].evil.com",
            "http://[::1]x:5000",
            "http://localhost:port",
        ] {
            assert!(validate_endpoint(bad).is_err(), "should reject {bad}");
        }
    }

    #[test]
    fn url_encode_encodes_utf8_and_reserved_characters() {
        assert_eq!(url_encode("a b&c=~-_.Z"), "a%20b%26c%3D~-_.Z");
        assert_eq!(url_encode("مرحبا"), "%D9%85%D8%B1%D8%AD%D8%A8%D8%A7");
        assert_eq!(url_encode("line1\nline2"), "line1%0Aline2");
    }

    #[test]
    fn run_detects_source_and_cleans_output() {
        let outcome =
            run_echo("  مرحبا بالعالم\t", None, "en", "Hello\nworld\u{0007}").expect("run");
        assert_eq!(outcome.text, "Hello world");
        assert_eq!(outcome.source.code, "ar");
        assert_eq!(outcome.target.code, "en");
        assert_eq!(outcome.provider, "echo");
        let outcome = run_echo("Hello", Some("auto"), "ar", "مرحبا").expect("run");
        assert_eq!(outcome.source.code, "en");
        assert_eq!(outcome.target.code, "ar");
        let outcome = run_echo("Hello", Some("en"), "fr", "Bonjour").expect("run");
        assert_eq!(outcome.source.code, "en");
        assert_eq!(outcome.target.code, "fr");
    }

    #[test]
    fn run_rejects_bad_input_and_unknown_languages() {
        assert_eq!(
            run_echo(" \t\n", None, "en", "x"),
            Err(TranslateError::EmptyInput)
        );
        assert_eq!(
            run_echo("123 !!!", None, "en", "x"),
            Err(TranslateError::UndetectedSource)
        );
        assert!(matches!(
            run_echo("hello", None, "xx", "x"),
            Err(TranslateError::UnknownLanguage(_))
        ));
        assert!(matches!(
            run_echo("hello", Some("xx"), "en", "x"),
            Err(TranslateError::UnknownLanguage(_))
        ));
        assert_eq!(
            run_echo("hello", Some("en"), "en", "x"),
            Err(TranslateError::SameLanguage("en".into()))
        );
    }

    #[test]
    fn run_requires_consent_for_network_providers() {
        let provider = EchoProvider::new("Hello");
        let err = run(Request {
            text: "مرحبا",
            source: None,
            target: "en",
            provider: &provider,
            consent: false,
        })
        .expect_err("consent required");
        assert_eq!(
            err,
            TranslateError::Consent {
                provider: "echo".into()
            }
        );
        let mut local = EchoProvider::new("Hello");
        local.network = false;
        let outcome = run(Request {
            text: "مرحبا",
            source: None,
            target: "en",
            provider: &local,
            consent: false,
        })
        .expect("local provider needs no consent");
        assert_eq!(outcome.text, "Hello");
    }

    #[test]
    fn run_reports_empty_or_failed_provider_replies() {
        let err = run_echo("hello", None, "ar", " \n\u{0007}").expect_err("empty reply");
        assert!(matches!(err, TranslateError::Protocol(_)));

        let provider = EchoProvider {
            network: true,
            reply: Err(TranslateError::Http {
                status: 429,
                message: "slow down".into(),
            }),
        };
        let err = run(Request {
            text: "hello",
            source: None,
            target: "ar",
            provider: &provider,
            consent: true,
        })
        .expect_err("provider failure");
        assert!(matches!(err, TranslateError::Http { status: 429, .. }));
    }

    #[test]
    fn provider_from_config_validates_ids_and_urls() {
        let provider = provider_from_config("mymemory", None).expect("mymemory");
        assert_eq!(provider.id(), "mymemory");
        assert!(provider.requires_network());
        let provider = provider_from_config("libretranslate", Some("http://127.0.0.1:5000"))
            .expect("libretranslate");
        assert_eq!(provider.id(), "libretranslate");
        assert!(matches!(
            provider_from_config("libretranslate", None),
            Err(TranslateError::Config(_))
        ));
        assert!(matches!(
            provider_from_config("libretranslate", Some("http://example.com")),
            Err(TranslateError::Config(_))
        ));
        assert!(matches!(
            provider_from_config("google", None),
            Err(TranslateError::Config(_))
        ));
    }
}

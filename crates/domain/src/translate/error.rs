use super::*;

/// Errors returned by translation providers and the CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// Nothing to translate after cleaning the input.
    EmptyInput,
    /// The language code is not in [`LANGUAGES`].
    UnknownLanguage(String),
    /// Source and target are the same language.
    SameLanguage(String),
    /// Local detection could not decide; the caller must give `--from`.
    UndetectedSource,
    /// A network provider was selected without the user's consent (TL-17).
    Consent { provider: String },
    /// Configuration or endpoint is invalid.
    Config(String),
    /// Connection, timeout or response-read failure.
    Network(String),
    /// The provider answered with an error status.
    Http { status: u16, message: String },
    /// The provider reply is malformed or refused.
    Protocol(String),
    /// The caller cancelled the request; no result is wanted.
    Cancelled,
}

impl fmt::Display for TranslateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranslateError::EmptyInput => write!(f, "no text to translate"),
            TranslateError::UnknownLanguage(code) => {
                write!(
                    f,
                    "unsupported language '{code}' (see kibo translate --help)"
                )
            }
            TranslateError::SameLanguage(code) => {
                write!(f, "source and target are both '{code}'")
            }
            TranslateError::UndetectedSource => write!(
                f,
                "could not detect the source language; pass --from <code>"
            ),
            TranslateError::Consent { provider } => write!(
                f,
                "network source '{provider}' needs your consent: pass --allow-network \
                 (for this call) or set translation.network_consent=true in config.json"
            ),
            TranslateError::Config(message) => write!(f, "configuration: {message}"),
            TranslateError::Network(message) => write!(f, "network error: {message}"),
            TranslateError::Http { status, message } => {
                write!(f, "provider error (HTTP {status}): {message}")
            }
            TranslateError::Protocol(message) => write!(f, "provider reply: {message}"),
            TranslateError::Cancelled => write!(f, "translation cancelled"),
        }
    }
}

impl std::error::Error for TranslateError {}

/// One translation source (TL-12). Adding a source does not change the UI/CLI.
/// Providers run on a worker thread in the app, so they must be `Send + Sync`.
pub trait TranslationProvider: Send + Sync {
    /// Stable identifier used in config, CLI and logs.
    fn id(&self) -> &'static str;
    /// True when text leaves the machine to a server (needs consent, TL-17).
    fn requires_network(&self) -> bool;
    /// Translate `text` (already cleaned) from `source` to `target`.
    fn translate(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
    ) -> Result<String, TranslateError>;

    /// Like [`TranslationProvider::translate`], but checks `cancelled` before
    /// work starts and between chunks when the provider supports it. The
    /// default checks once before delegating.
    fn translate_cancellable(
        &self,
        text: &str,
        source: &Language,
        target: &Language,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<String, TranslateError> {
        if cancelled() {
            return Err(TranslateError::Cancelled);
        }
        self.translate(text, source, target)
    }

    /// Availability check: translate one fixed harmless word (English to
    /// Spanish) and discard the result. This proves the endpoint, protocol and
    /// language mapping work right now without sending any user text.
    fn probe(&self) -> Result<(), TranslateError> {
        let source = language("en")
            .ok_or_else(|| TranslateError::Config("probe source 'en' is missing".into()))?;
        let target = language("es")
            .ok_or_else(|| TranslateError::Config("probe target 'es' is missing".into()))?;
        self.translate("hello", source, target)?;
        Ok(())
    }
}

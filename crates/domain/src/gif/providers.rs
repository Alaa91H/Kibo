//! Provider registry, search plan and shared fallback loop.

use super::*;

/// Legacy keyed provider base URL (KLIPY).
pub const DEFAULT_ENDPOINT: &str = "https://api.klipy.com";
/// Default Giphy base URL.
pub const GIPHY_ENDPOINT: &str = "https://api.giphy.com";
/// gifs.so public REST base URL (no API key).
pub const GIFSSO_ENDPOINT: &str = "https://gifs.so";
/// GifSnap public REST base URL (GIFs and stickers, no API key).
pub const GIFSNAP_ENDPOINT: &str = "https://gifsnap.com/api/v1";
/// StickersAPI public REST base URL (stickers, no API key).
pub const STICKERSAPI_ENDPOINT: &str = "https://stickerapi.sbs/api";
/// Provider id of gifs.so (keyless GIF provider and default).
pub const GIFSSO_PROVIDER: &str = "gifsso";
/// Provider id of GifSnap (keyless GIF and sticker provider).
pub const GIFSNAP_PROVIDER: &str = "gifsnap";
/// Provider id of KLIPY (keyed GIF provider).
pub const KLIPY_PROVIDER: &str = "klipy";
/// Provider id of GIPHY (keyed GIF provider).
pub const GIPHY_PROVIDER: &str = "giphy";
/// Provider id of a user-configured compatible endpoint (keyed).
pub const CUSTOM_PROVIDER: &str = "custom";
/// Provider id of StickersAPI (keyless sticker provider).
pub const STICKERSAPI_PROVIDER: &str = "stickersapi";
/// One GIF or sticker provider and its capabilities. Settings labels, URL
/// building, API-key requirements, trending support and fallback lists all
/// read from [`PROVIDERS`], so adding a provider is a single table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderSpec {
    /// Stable provider id stored in `gifs.provider`.
    pub id: &'static str,
    /// Brand name shown in the settings dropdown.
    pub label: &'static str,
    /// Fixed public base URL (empty for providers that need a custom endpoint).
    pub endpoint: &'static str,
    /// True when the provider needs an API key.
    pub requires_key: bool,
    /// True when the provider accepts the configured custom endpoint.
    pub custom_endpoint: bool,
    /// True when the provider serves GIF search.
    pub gif: bool,
    /// True when the provider serves online stickers.
    pub sticker: bool,
    /// True when the provider has a keyless featured or trending GIF feed.
    pub trending: bool,
    /// True when search URLs accept the interface-language parameter.
    pub localizes: bool,
}

/// Every supported provider in one table. GIF-capable rows appear in settings
/// order first; the sticker-only provider follows them.
pub const PROVIDERS: [ProviderSpec; 6] = [
    ProviderSpec {
        id: GIFSSO_PROVIDER,
        label: "gifs.so",
        endpoint: GIFSSO_ENDPOINT,
        requires_key: false,
        custom_endpoint: false,
        gif: true,
        sticker: false,
        trending: true,
        localizes: false,
    },
    ProviderSpec {
        id: GIFSNAP_PROVIDER,
        label: "GifSnap",
        endpoint: GIFSNAP_ENDPOINT,
        requires_key: false,
        custom_endpoint: false,
        gif: true,
        sticker: true,
        trending: true,
        localizes: false,
    },
    ProviderSpec {
        id: KLIPY_PROVIDER,
        label: "KLIPY",
        endpoint: DEFAULT_ENDPOINT,
        requires_key: true,
        custom_endpoint: true,
        gif: true,
        sticker: false,
        trending: false,
        localizes: true,
    },
    ProviderSpec {
        id: GIPHY_PROVIDER,
        label: "GIPHY",
        endpoint: GIPHY_ENDPOINT,
        requires_key: true,
        custom_endpoint: false,
        gif: true,
        sticker: false,
        trending: false,
        localizes: true,
    },
    ProviderSpec {
        id: CUSTOM_PROVIDER,
        label: "Custom",
        endpoint: "",
        requires_key: true,
        custom_endpoint: true,
        gif: true,
        sticker: false,
        trending: false,
        localizes: true,
    },
    ProviderSpec {
        id: STICKERSAPI_PROVIDER,
        label: "StickersAPI",
        endpoint: STICKERSAPI_ENDPOINT,
        requires_key: false,
        custom_endpoint: false,
        gif: false,
        sticker: true,
        trending: false,
        localizes: false,
    },
];

/// GIF providers in settings order (every table row with GIF search).
pub const GIF_PROVIDERS: [&str; 5] = [
    GIFSSO_PROVIDER,
    GIFSNAP_PROVIDER,
    KLIPY_PROVIDER,
    GIPHY_PROVIDER,
    CUSTOM_PROVIDER,
];
pub(super) const KLIPY_HOST: &str = "api.klipy.com";

/// Registry row for a provider id, ignoring surrounding whitespace.
pub fn provider_spec(provider: &str) -> Option<&'static ProviderSpec> {
    let provider = provider.trim();
    PROVIDERS.iter().find(|spec| spec.id == provider)
}

/// Brand label shown in settings for a provider id; empty for unknown ids.
pub fn provider_label(provider: &str) -> &'static str {
    provider_spec(provider).map_or("", |spec| spec.label)
}

/// True when the provider can search GIFs.
pub fn provider_supports_gif(provider: &str) -> bool {
    provider_spec(provider).is_some_and(|spec| spec.gif)
}

/// True when the provider can search online stickers.
pub fn provider_supports_stickers(provider: &str) -> bool {
    provider_spec(provider).is_some_and(|spec| spec.sticker)
}

/// Keyless providers for one feed kind, in registry order: GIF providers for
/// search fallbacks or sticker providers for the sticker feed. Derived from
/// [`PROVIDERS`], never listed by hand.
pub fn keyless_providers(stickers: bool) -> Vec<&'static str> {
    PROVIDERS
        .iter()
        .filter(|spec| !spec.requires_key && if stickers { spec.sticker } else { spec.gif })
        .map(|spec| spec.id)
        .collect()
}

/// Base URL for one provider id. Only `custom` reads the configured endpoint;
/// a custom provider without an endpoint stays empty so URL building fails
/// over to the keyless fallbacks instead of calling the KLIPY host.
pub fn provider_endpoint(provider: &str, custom: Option<&str>) -> String {
    match provider_spec(provider) {
        Some(spec) if spec.id == CUSTOM_PROVIDER => custom.unwrap_or("").to_string(),
        Some(spec) => spec.endpoint.to_string(),
        _ => DEFAULT_ENDPOINT.to_string(),
    }
}

/// True when the provider needs an API key. gifs.so and GifSnap are free and
/// keyless; every other provider id is treated as keyed.
pub fn provider_requires_key(provider: &str) -> bool {
    provider_spec(provider).is_none_or(|spec| spec.requires_key)
}

/// Providers tried for one GIF search, in order: the configured provider when
/// it is a GIF provider that can run (a keyless provider, or a keyed provider
/// with a key), then the keyless GIF providers as automatic fallbacks.
/// Sticker-only and unknown ids are skipped instead of receiving GIF requests.
pub fn search_plan(provider: &str, has_key: bool) -> Vec<String> {
    let configured = provider.trim();
    let mut plan: Vec<String> = Vec::new();
    if provider_supports_gif(configured) && (!provider_requires_key(configured) || has_key) {
        plan.push(configured.to_string());
    }
    for fallback in keyless_providers(false) {
        if !plan.iter().any(|item| item == fallback) {
            plan.push(fallback.to_string());
        }
    }
    plan
}

/// True when the provider can search with the config's endpoint instead of a
/// fixed public base URL (KLIPY or a custom endpoint).
pub fn uses_custom_endpoint(provider: &str) -> bool {
    provider_spec(provider).is_some_and(|spec| spec.custom_endpoint)
}

/// Outcome of a fallback search. `provider` names the provider that decided
/// the result: the one with a non-empty list, the first one that answered
/// with an empty list, or empty when every provider failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackOutcome {
    pub provider: String,
    pub result: Result<Vec<GifResult>, String>,
}

/// Run one search attempt per provider in order until one returns a non-empty
/// list. A provider that succeeds with an empty list is remembered so the
/// caller can show an empty state when no provider has results; when every
/// provider fails the last error is returned, or `fallback_error` when the
/// plan is empty. This is the single fallback loop shared by the GIF tab, the
/// sticker tab and the `kibo gif` command.
pub fn run_fallback<I, F>(providers: I, fallback_error: &str, mut attempt: F) -> FallbackOutcome
where
    I: IntoIterator<Item = String>,
    F: FnMut(&str) -> Result<Vec<GifResult>, String>,
{
    let mut empty_provider: Option<String> = None;
    let mut last_error: Option<String> = None;
    for provider in providers {
        match attempt(&provider) {
            Ok(list) if !list.is_empty() => {
                return FallbackOutcome {
                    provider,
                    result: Ok(list),
                };
            }
            Ok(_) => {
                empty_provider.get_or_insert(provider);
            }
            Err(err) => last_error = Some(err),
        }
    }
    if let Some(provider) = empty_provider {
        FallbackOutcome {
            provider,
            result: Ok(Vec::new()),
        }
    } else {
        FallbackOutcome {
            provider: String::new(),
            result: Err(last_error.unwrap_or_else(|| fallback_error.to_string())),
        }
    }
}

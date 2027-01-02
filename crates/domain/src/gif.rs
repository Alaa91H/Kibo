//! GIF and sticker search policy: off by default, and a search needs explicit
//! network consent. KLIPY, GIPHY and custom endpoints also need an API key.
//!
//! The keyless providers are gifs.so (GIFs, featured feed and search, no key),
//! GifSnap (`https://gifsnap.com/api/v1`, GIF search and animated stickers) and
//! StickersAPI (`https://stickerapi.sbs/api`, stickers). They work from any
//! network without registration, so the GIF and sticker tabs fill themselves.
//! Keyed providers stay available: KLIPY (`https://api.klipy.com`, app key in
//! the path) and GIPHY (`api_key` query). A custom endpoint (for example a
//! local mock in tests) uses `{endpoint}/search?q=..&per_page=..&key=..`.
//! Response parsing accepts the nested KLIPY shape, flat `results` / `data` /
//! `items` lists, `{ "data": { "data": [...] } }` and camelCase `gifUrl` /
//! `thumbnailUrl` items. Nothing in this module touches the network.

use serde_json::Value;

use crate::digits::latin_digits;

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
const KLIPY_HOST: &str = "api.klipy.com";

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

fn valid_api_key(key: &str) -> bool {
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
    build_search_url_for(KLIPY_PROVIDER, endpoint, api_key, query, limit)
}

/// Trim, fold Arabic diacritics/tatweel and collapse whitespace so searches
/// in Arabic and every other Unicode language reach the provider cleanly.
pub fn normalize_query(query: &str) -> String {
    let cleaned: String = query
        .chars()
        .filter(|ch| {
            !matches!(
                *ch as u32,
                0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640
            )
        })
        .map(|ch| match ch {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            _ => ch,
        })
        .collect();
    latin_digits(&cleaned)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Curated GIF search suggestions for the keyboard interface language.
/// Every list is in the language of the interface so a tap searches in that
/// language; providers accept UTF-8 queries for all supported languages.
pub fn suggestions(lang: &str) -> Vec<String> {
    let full = lang.trim().to_ascii_lowercase();
    let code = full.split(['-', '_']).next().unwrap_or("en");
    if full == "zh-tw" || full == "zh_hant" {
        return [
            "你好",
            "謝謝",
            "搞笑",
            "愛",
            "太棒了",
            "晚安",
            "生日快樂",
            "鼓掌",
        ]
        .iter()
        .map(|value| (*value).to_string())
        .collect();
    }
    if let Some(list) = extended_suggestions(code) {
        return list.iter().map(|value| (*value).to_string()).collect();
    }
    let list: &[&str] = match code {
        "ar" => &[
            "صباح الخير",
            "شكرا",
            "حبيبي",
            "ههههه",
            "ممتاز",
            "يا سلام",
            "عيد ميلاد سعيد",
            "تصفيق",
            "حب",
            "نوم",
            "قهوة",
            "مضحك",
        ],
        "fr" => &[
            "bonjour",
            "merci",
            "rires",
            "amour",
            "bravo",
            "bonne nuit",
            "anniversaire",
            "applaudissements",
        ],
        "es" => &[
            "hola",
            "gracias",
            "risas",
            "amor",
            "bravo",
            "buenas noches",
            "cumpleaños",
            "aplausos",
        ],
        "de" => &[
            "hallo",
            "danke",
            "lachen",
            "liebe",
            "bravo",
            "gute nacht",
            "geburtstag",
            "applaus",
        ],
        "tr" => &[
            "merhaba",
            "teşekkürler",
            "gülmek",
            "aşk",
            "bravo",
            "iyi geceler",
            "doğum günü",
            "alkış",
        ],
        "ru" => &[
            "привет",
            "спасибо",
            "смех",
            "любовь",
            "браво",
            "спокойной ночи",
            "день рождения",
            "аплодисменты",
        ],
        "fa" => &[
            "سلام",
            "ممنون",
            "خنده",
            "عشق",
            "عالی",
            "شب بخیر",
            "تولدت مبارک",
            "تشویق",
        ],
        "ur" => &[
            "ہیلو",
            "شکریہ",
            "ہنسی",
            "محبت",
            "زبردست",
            "شب بخیر",
            "سالگرہ مبارک",
            "تالیاں",
        ],
        "hi" => &[
            "नमस्ते",
            "धन्यवाद",
            "हंसी",
            "प्यार",
            "शाबाश",
            "शुभ रात्रि",
            "जन्मदिन",
            "तालियां",
        ],
        "id" | "ms" => &[
            "halo",
            "terima kasih",
            "lucu",
            "cinta",
            "hebat",
            "selamat malam",
            "ulang tahun",
            "tepuk tangan",
        ],
        "pt" => &[
            "olá",
            "obrigado",
            "risada",
            "amor",
            "bravo",
            "boa noite",
            "aniversário",
            "aplausos",
        ],
        "it" => &[
            "ciao",
            "grazie",
            "risata",
            "amore",
            "bravo",
            "buonanotte",
            "compleanno",
            "applausi",
        ],
        "ja" => &[
            "こんにちは",
            "ありがとう",
            "笑い",
            "愛",
            "ブラボー",
            "おやすみ",
            "誕生日",
            "拍手",
        ],
        "ko" => &[
            "안녕하세요",
            "감사합니다",
            "웃음",
            "사랑",
            "브라보",
            "잘 자요",
            "생일",
            "박수",
        ],
        "zh" => &[
            "你好",
            "谢谢",
            "搞笑",
            "爱",
            "太棒了",
            "晚安",
            "生日快乐",
            "鼓掌",
        ],
        _ => &[
            "hello",
            "thank you",
            "laugh",
            "love",
            "bravo",
            "good night",
            "birthday",
            "applause",
            "happy",
            "wow",
            "party",
            "coffee",
        ],
    };
    list.iter().map(|value| (*value).to_string()).collect()
}

/// Curated four-word suggestions for the remaining interface languages.
fn extended_suggestions(code: &str) -> Option<&'static [&'static str]> {
    Some(match code {
        "bn" => &["হ্যালো", "ধন্যবাদ", "হাসি", "ভালোবাসা"],
        "vi" => &["xin chào", "cảm ơn", "cười", "yêu"],
        "th" => &["สวัสดี", "ขอบคุณ", "หัวเราะ", "รัก"],
        "nl" => &["hallo", "dank je", "lachen", "liefde"],
        "pl" => &["cześć", "dziękuję", "śmiech", "miłość"],
        "uk" => &["привіт", "дякую", "сміх", "кохання"],
        "ro" => &["salut", "mulțumesc", "râs", "iubire"],
        "el" => &["γεια", "ευχαριστώ", "γέλιο", "αγάπη"],
        "he" => &["שלום", "תודה", "צחוק", "אהבה"],
        "sv" => &["hej", "tack", "skratt", "kärlek"],
        "da" => &["hej", "tak", "latter", "kærlighed"],
        "no" => &["hei", "takk", "latter", "kjærlighet"],
        "fi" => &["hei", "kiitos", "nauru", "rakkaus"],
        "cs" => &["ahoj", "děkuji", "smích", "láska"],
        "sk" => &["ahoj", "ďakujem", "smiech", "láska"],
        "hu" => &["szia", "köszönöm", "nevetés", "szerelem"],
        "bg" => &["здравей", "благодаря", "смях", "любов"],
        "sr" => &["здраво", "хвала", "смех", "љубав"],
        "hr" => &["bok", "hvala", "smijeh", "ljubav"],
        "sl" => &["živjo", "hvala", "smeh", "ljubezen"],
        "sq" => &["përshëndetje", "faleminderit", "qeshje", "dashuri"],
        "mk" => &["здраво", "благодарам", "смеа", "љубав"],
        "bs" => &["zdravo", "hvala", "smijeh", "ljubav"],
        "is" => &["halló", "takk", "hlátur", "ást"],
        "et" => &["tere", "aitäh", "naer", "armastus"],
        "lv" => &["sveiki", "paldies", "smiekli", "mīlestība"],
        "lt" => &["labas", "ačiū", "juokas", "meilė"],
        "af" => &["hallo", "dankie", "lag", "liefde"],
        "sw" => &["habari", "asante", "kicheko", "upendo"],
        "am" => &["ሰላም", "አመሰግናለሁ", "ሳቅ", "ፍቅር"],
        "ha" => &["sannu", "na gode", "dariya", "so"],
        "so" => &["salaan", "mahadsanid", "qosol", "jacayl"],
        "fil" => &["kumusta", "salamat", "tawa", "pag-ibig"],
        "ta" => &["வணக்கம்", "நன்றி", "சிரிப்பு", "காதல்"],
        "te" => &["నమస్కారం", "ధన్యవాదాలు", "నవ్వు", "ప్రేమ"],
        "mr" => &["नमस्कार", "धन्यवाद", "हसणे", "प्रेम"],
        "gu" => &["નમસ્તે", "આભાર", "હાસ્ય", "પ્રેમ"],
        "kn" => &["ನಮಸ್ಕಾರ", "ಧನ್ಯವಾದ", "ನಗು", "ಪ್ರೀತಿ"],
        "ml" => &["നമസ്കാരം", "നന്ദി", "ചിരി", "സ്നേഹം"],
        "pa" => &["ਸਤ ਸ੍ਰੀ ਅਕਾਲ", "ਧੰਨਵਾਦ", "ਹਾਸੀ", "ਪਿਆਰ"],
        "ne" => &["नमस्ते", "धन्यवाद", "हाँसो", "माया"],
        "si" => &["ආයුබෝවන්", "ස්තූතියි", "සිනහව", "ආදරය"],
        "km" => &["ជំរាបសួរ", "អរគុណ", "សើច", "ស្រលាញ់"],
        "lo" => &["ສະບາຍດີ", "ຂອບໃຈ", "ຫົວຂວັນ", "ຮັກ"],
        "my" => &["မင်္ဂလာပါ", "ကျေးဇူးတင်ပါတယ်", "ရယ်မောခြင်း", "အချစ်"],
        "ka" => &["გამარჯობა", "მადლობა", "სიცილი", "სიყვარული"],
        "hy" => &["բարև", "շնորհակալություն", "ծիծաղ", "սեր"],
        "az" => &["salam", "təşəkkür", "gülüş", "sevgi"],
        "kk" => &["сәлем", "рақмет", "күлкі", "махаббат"],
        "uz" => &["salom", "rahmat", "kulgi", "sevgi"],
        "mn" => &["сайн байна уу", "баярлалаа", "инээд", "хайр"],
        "ps" => &["سلام", "مننه", "خنده", "مینه"],
        "ky" => &["салам", "рахмат", "күлкү", "сүйүү"],
        "tg" => &["салом", "ташаккур", "ханда", "муҳаббат"],
        "ca" => &["hola", "gràcies", "riure", "amor"],
        "ckb" => &["سڵاو", "سوپاس", "پێکەنین", "خۆشەویستی"],
        "sd" => &["اسلام عليڪم", "مهرباني", "کل", "محبت"],
        _ => return None,
    })
}

/// Append the interface language to a search URL for providers that accept
/// localization (`giphy` uses `lang`, custom and KLIPY use `lang`). The
/// keyless providers return language-neutral feeds and stay unchanged, as do
/// unknown or malformed language codes.
pub fn localize_search_url(provider: &str, url: &str, lang: &str) -> String {
    let code = lang
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if code.len() != 2 || !code.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return url.to_string();
    }
    if provider_spec(provider).is_some_and(|spec| spec.localizes) {
        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}lang={code}")
    } else {
        url.to_string()
    }
}

/// Build a localized search URL for one provider id.
pub fn build_search_url_for_lang(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
    lang: &str,
) -> Result<String, String> {
    let url = build_search_url_for(provider, endpoint, api_key, query, limit)?;
    let localized = localize_search_url(provider, &url, lang);
    if localized.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(localized)
}

/// Build the search request URL for one provider id (`gifsso`, `gifsnap`,
/// `klipy`, `giphy` or `custom`). Every provider validates the endpoint and
/// query the same way; keyed providers also validate the API key. gifs.so
/// takes `query` and `limit`, GifSnap takes `q`, `limit` and `page`.
pub fn build_search_url_for(
    provider: &str,
    endpoint: &str,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<String, String> {
    let base = endpoint.trim().trim_end_matches('/');
    validate_endpoint(base)?;
    let key = api_key.trim();
    if provider_requires_key(provider) && !valid_api_key(key) {
        return Err("invalid GIF API key".into());
    }
    if query.chars().any(char::is_control) {
        return Err("GIF search query has control characters".into());
    }
    if query.trim().chars().count() > MAX_QUERY_CHARS {
        return Err(format!(
            "GIF search query is longer than {MAX_QUERY_CHARS} characters"
        ));
    }
    let normalized = normalize_query(query);
    let query = normalized.as_str();
    if query.is_empty() {
        return Err("GIF search query is empty".into());
    }
    let limit = limit.clamp(1, MAX_LIMIT);
    let encoded = url_encode(query);
    let url = match provider {
        GIFSSO_PROVIDER => format!("{base}/api/rest/gifs?query={encoded}&limit={limit}"),
        GIFSNAP_PROVIDER => {
            format!("{base}/gifs/search?q={encoded}&limit={limit}&page=1")
        }
        GIPHY_PROVIDER => format!(
            "{base}/v1/gifs/search?api_key={}&q={encoded}&limit={limit}",
            url_encode(key)
        ),
        CUSTOM_PROVIDER => format!(
            "{base}/search?q={encoded}&per_page={limit}&key={}",
            url_encode(key)
        ),
        _ => {
            if is_klipy_endpoint(base) {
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
            }
        }
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

/// Build the featured / trending feed URL for a keyless GIF provider (gifs.so
/// or GifSnap). Keyed providers have no keyless trending feed and return an
/// error, so the caller moves on to the next provider in the search plan.
pub fn build_trending_url_for(
    provider: &str,
    endpoint: &str,
    limit: usize,
) -> Result<String, String> {
    if !provider_spec(provider).is_some_and(|spec| spec.trending) {
        return Err(format!("GIF provider '{provider}' has no trending feed"));
    }
    let base = endpoint.trim().trim_end_matches('/');
    validate_endpoint(base)?;
    let limit = limit.clamp(1, MAX_LIMIT);
    let url = match provider {
        GIFSSO_PROVIDER => format!("{base}/api/rest/gifs?limit={limit}"),
        GIFSNAP_PROVIDER => format!("{base}/gifs/trending?limit={limit}&page=1"),
        _ => return Err(format!("GIF provider '{provider}' has no trending feed")),
    };
    if url.len() > MAX_URL_BYTES {
        return Err(format!(
            "GIF request URL is longer than {MAX_URL_BYTES} bytes"
        ));
    }
    Ok(url)
}

/// Build the sticker feed URL for a keyless sticker provider: GifSnap
/// (`/stickers/trending`, `/stickers/search`) or StickersAPI (`/stickers`,
/// `/search`). `query` empty or `None` loads the trending stickers.
pub fn build_sticker_url(
    provider: &str,
    query: Option<&str>,
    limit: usize,
) -> Result<String, String> {
    let limit = limit.clamp(1, MAX_LIMIT);
    let encoded = match query {
        Some(raw) => {
            if raw.chars().any(char::is_control) {
                return Err("sticker search query has control characters".into());
            }
            if raw.trim().chars().count() > MAX_QUERY_CHARS {
                return Err(format!(
                    "sticker search query is longer than {MAX_QUERY_CHARS} characters"
                ));
            }
            let normalized = normalize_query(raw);
            if normalized.is_empty() {
                None
            } else {
                Some(url_encode(&normalized))
            }
        }
        None => None,
    };
    let url = match (provider, encoded) {
        (GIFSNAP_PROVIDER, Some(q)) => {
            format!("{GIFSNAP_ENDPOINT}/stickers/search?q={q}&limit={limit}&page=1")
        }
        (GIFSNAP_PROVIDER, None) => {
            format!("{GIFSNAP_ENDPOINT}/stickers/trending?limit={limit}&page=1")
        }
        (STICKERSAPI_PROVIDER, Some(q)) => {
            format!("{STICKERSAPI_ENDPOINT}/search?q={q}&limit={limit}")
        }
        (STICKERSAPI_PROVIDER, None) => {
            format!("{STICKERSAPI_ENDPOINT}/stickers?sort=downloads&page=1")
        }
        _ => return Err(format!("unknown sticker provider '{provider}'")),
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
#[cfg(test)]
mod tests;

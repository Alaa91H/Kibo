// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard src/clipboard/clipboarddetect.* behavior, commit
// 5988781c8ad207cbcb4b1868e92897cb771ff18c (GPL-3.0-only). Rust implementation
// written for Kibo; no KBoard code copied.
//! Clipboard content detection for cards, OTP highlighting and filters
//! (KBoard port Phase K6). Pure text inspection, no network.

/// Detected content kind of a clipboard entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    Text,
    Link,
    Otp,
    Email,
    Phone,
}

/// Result of inspecting one clipboard text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub kind: ClipKind,
    /// Host of a link (without `www.`), else `None`.
    pub host: Option<String>,
    /// The digits of an OTP or phone number, else `None`.
    pub digits: Option<String>,
}

/// Clipboard list filters (KBoard: filters for the clipboard panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipFilter {
    All,
    Text,
    Links,
    Otp,
}

impl ClipFilter {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "all" => Some(Self::All),
            "text" => Some(Self::Text),
            "links" | "link" => Some(Self::Links),
            "otp" | "codes" => Some(Self::Otp),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Text => "text",
            Self::Links => "links",
            Self::Otp => "otp",
        }
    }
}

fn host_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = host.split(':').next().unwrap_or(host);
    let host = host.trim_start_matches("www.");
    if host.is_empty() || !host.contains('.') || host.chars().any(char::is_whitespace) {
        return None;
    }
    Some(host.to_lowercase())
}

/// Inspect `text` and classify it as link, OTP, email, phone or plain text.
pub fn detect(text: &str) -> Detection {
    let trimmed = text.trim();
    let plain = Detection {
        kind: ClipKind::Text,
        host: None,
        digits: None,
    };
    if trimmed.is_empty() {
        return plain;
    }
    if trimmed.chars().all(|c| !c.is_whitespace())
        && let Some(host) = host_of(trimmed)
    {
        return Detection {
            kind: ClipKind::Link,
            host: Some(host),
            digits: None,
        };
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    let only_otp_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '\u{200f}' | '\u{200e}'));
    if only_otp_chars && (4..=8).contains(&digits.len()) {
        return Detection {
            kind: ClipKind::Otp,
            host: None,
            digits: Some(digits),
        };
    }
    if trimmed.matches('@').count() == 1
        && !trimmed.chars().any(char::is_whitespace)
        && trimmed
            .split('@')
            .all(|part| !part.is_empty() && part.len() <= 64)
        && trimmed.split('@').nth(1).is_some_and(|d| d.contains('.'))
    {
        return Detection {
            kind: ClipKind::Email,
            host: trimmed.split('@').nth(1).map(str::to_lowercase),
            digits: None,
        };
    }
    let phone_ok = trimmed.starts_with('+')
        && (7..=15).contains(&digits.len())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'));
    if phone_ok {
        return Detection {
            kind: ClipKind::Phone,
            host: None,
            digits: Some(digits),
        };
    }
    plain
}

/// Short badge shown before a clipboard entry (links show the host, OTP has
/// a key, email an envelope, phone a handset). Plain text has no badge.
pub fn badge(det: &Detection) -> Option<String> {
    match det.kind {
        ClipKind::Text => None,
        ClipKind::Link => Some(format!("🔗 {}", det.host.as_deref().unwrap_or("link"))),
        ClipKind::Otp => Some("🔑 OTP".to_string()),
        ClipKind::Email => Some("✉ email".to_string()),
        ClipKind::Phone => Some("📞 phone".to_string()),
    }
}

/// Format an OTP code for highlighting: a 6-digit code splits into two groups
/// (`654321` → `654 321`), other lengths stay as digits. Non-ASCII digits are
/// converted to Latin digits first (ADR-0015).
pub fn format_otp(code: &str) -> String {
    let digits = crate::digits::latin_digits(code)
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    if digits.len() == 6 {
        format!("{} {}", &digits[..3], &digits[3..])
    } else {
        digits
    }
}

/// Link card text: `(host, path summary)` for a link entry, `None` for other
/// kinds. The path is the part after the host (query included), shortened to
/// 32 characters with an ellipsis.
pub fn link_card(text: &str) -> Option<(String, String)> {
    let trimmed = text.trim();
    if detect(trimmed).kind != ClipKind::Link {
        return None;
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let (authority, tail) = match rest.find(['/', '?', '#']) {
        Some(pos) => (&rest[..pos], &rest[pos..]),
        None => (rest, ""),
    };
    let host = host_of(trimmed).unwrap_or_else(|| authority.to_lowercase());
    let mut path: String = tail.chars().take(32).collect();
    if tail.chars().count() > 32 {
        path.push('…');
    }
    Some((host, path))
}

/// True when `det` belongs to the selected filter.
pub fn matches_filter(det: &Detection, filter: ClipFilter) -> bool {
    match filter {
        ClipFilter::All => true,
        ClipFilter::Text => matches!(det.kind, ClipKind::Text | ClipKind::Email | ClipKind::Phone),
        ClipFilter::Links => det.kind == ClipKind::Link,
        ClipFilter::Otp => det.kind == ClipKind::Otp,
    }
}

/// Filter `texts` by `filter`, keeping their order.
pub fn filter_texts(texts: &[String], filter: ClipFilter) -> Vec<&String> {
    texts
        .iter()
        .filter(|text| matches_filter(&detect(text), filter))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_detect_host_and_ignore_plain_sentences() {
        let d = detect("https://www.example.com/path?q=1");
        assert_eq!(d.kind, ClipKind::Link);
        assert_eq!(d.host.as_deref(), Some("example.com"));
        assert_eq!(badge(&d).as_deref(), Some("🔗 example.com"));
        assert_eq!(
            detect("http://sub.example.org:8080/x").host.as_deref(),
            Some("sub.example.org")
        );
        assert_eq!(detect("see https://example.com").kind, ClipKind::Text);
        assert_eq!(detect("example.com").kind, ClipKind::Text);
        assert_eq!(detect("https://localhost").kind, ClipKind::Text);
    }

    #[test]
    fn otp_detection_accepts_four_to_eight_digits() {
        let d = detect("123456");
        assert_eq!(d.kind, ClipKind::Otp);
        assert_eq!(d.digits.as_deref(), Some("123456"));
        assert_eq!(detect(" 4821 ").kind, ClipKind::Otp);
        assert_eq!(detect("12-34-56").digits.as_deref(), Some("123456"));
        assert_eq!(detect("123").kind, ClipKind::Text);
        assert_eq!(detect("123456789").kind, ClipKind::Text);
        assert_eq!(detect("order 123456").kind, ClipKind::Text);
        assert_eq!(badge(&d).as_deref(), Some("🔑 OTP"));
    }

    #[test]
    fn email_and_phone_are_classified() {
        let mail = detect("user@example.com");
        assert_eq!(mail.kind, ClipKind::Email);
        assert_eq!(mail.host.as_deref(), Some("example.com"));
        let phone = detect("+1 555 010 9999");
        assert_eq!(phone.kind, ClipKind::Phone);
        assert_eq!(phone.digits.as_deref(), Some("15550109999"));
        assert_eq!(detect("hello world").kind, ClipKind::Text);
        assert_eq!(detect("").kind, ClipKind::Text);
        assert_eq!(badge(&detect("hello world")), None);
    }

    #[test]
    fn filters_select_matching_entries() {
        let texts: Vec<String> = [
            "hello",
            "https://example.com/a",
            "654321",
            "user@example.com",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(filter_texts(&texts, ClipFilter::All).len(), 4);
        assert_eq!(filter_texts(&texts, ClipFilter::Links).len(), 1);
        assert_eq!(filter_texts(&texts, ClipFilter::Otp).len(), 1);
        assert_eq!(filter_texts(&texts, ClipFilter::Text).len(), 2);
        assert_eq!(ClipFilter::from_name("Links"), Some(ClipFilter::Links));
        assert_eq!(ClipFilter::from_name("bad"), None);
        assert_eq!(ClipFilter::Otp.name(), "otp");
    }

    #[test]
    fn link_cards_show_host_and_short_path() {
        let (host, path) = link_card("https://www.example.com/docs/page?x=1").expect("link card");
        assert_eq!(host, "example.com");
        assert_eq!(path, "/docs/page?x=1");
        assert_eq!(
            link_card("https://example.com"),
            Some(("example.com".into(), String::new()))
        );
        let long = format!("https://example.com/{}", "a".repeat(40));
        let (_, path) = link_card(&long).expect("long link");
        assert_eq!(path.chars().count(), 33);
        assert!(path.ends_with('…'));
        assert_eq!(link_card("plain text"), None);
        assert_eq!(link_card("654321"), None);
    }

    #[test]
    fn otp_display_groups_six_digits_and_keeps_other_lengths() {
        assert_eq!(format_otp("654321"), "654 321");
        assert_eq!(format_otp(" 12-34-56 "), "123 456");
        assert_eq!(format_otp("4821"), "4821");
        assert_eq!(format_otp("12345678"), "12345678");
        assert_eq!(format_otp("٦٥٤٣٢١"), "654 321");
        assert_eq!(format_otp("no digits"), "");
    }
}

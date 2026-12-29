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
mod tests;

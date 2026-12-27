// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard src/clipboard/clipboardlatest.cpp and
// src/ui/qml/ClipboardChip.qml behavior, commit
// 5988781c8ad207cbcb4b1868e92897cb771ff18c (GPL-3.0-only). Rust implementation
// written for Kibo; no KBoard code copied.
//! Fresh-copy quick-paste chip state (KBoard port Phase K6): a copied text or
//! OTP code stays available for 20 seconds, can be refreshed by another copy
//! (including a repeat of the newest item), taken for pasting or dismissed.
//! Pure state with a caller-supplied `Instant`, so no GTK is needed.

use std::time::{Duration, Instant};

use crate::clipboard_detect::{ClipKind, detect, format_otp};
use crate::digits::latin_digits;
use crate::history::summarize;

/// Default lifetime of a fresh copy in the quick-paste chip.
pub const QUICK_CHIP_SECS: u64 = 20;

/// Maximum characters in the plain-text chip label.
const CHIP_LABEL_CHARS: usize = 16;

/// One fresh clipboard copy offered by the quick-paste chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshCopy {
    /// Normalized text; for an OTP this holds only the digits.
    pub text: String,
    /// True when the copied text was detected as an OTP code.
    pub otp: bool,
}

impl FreshCopy {
    /// Build a fresh copy from clipboard text; empty or whitespace text gives
    /// `None`. Digits are converted to Latin digits; an OTP keeps only digits.
    pub fn from_text(text: &str) -> Option<Self> {
        let normalized = latin_digits(text);
        if normalized.trim().is_empty() {
            return None;
        }
        let det = detect(&normalized);
        if det.kind == ClipKind::Otp {
            Some(Self {
                text: det.digits.unwrap_or(normalized),
                otp: true,
            })
        } else {
            Some(Self {
                text: normalized,
                otp: false,
            })
        }
    }

    /// Short toolbar label: `🔑 654 321` for an OTP, `⇩ summary` otherwise.
    pub fn label(&self) -> String {
        if self.otp {
            format!("🔑 {}", format_otp(&self.text))
        } else {
            format!("⇩ {}", summarize(&self.text, CHIP_LABEL_CHARS))
        }
    }

    /// Number of characters in the text offered for pasting.
    pub fn chars(&self) -> usize {
        self.text.chars().count()
    }
}

#[derive(Debug, Clone)]
struct Entry {
    copy: FreshCopy,
    deadline: Instant,
}

/// Lifetime and current fresh copy for the quick-paste chip.
#[derive(Debug, Clone)]
pub struct QuickChip {
    lifetime: Duration,
    entry: Option<Entry>,
}

impl Default for QuickChip {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickChip {
    /// A chip that keeps a fresh copy for [`QUICK_CHIP_SECS`] seconds.
    pub fn new() -> Self {
        Self::with_lifetime(Duration::from_secs(QUICK_CHIP_SECS))
    }

    /// A chip with a custom lifetime (used by tests).
    pub fn with_lifetime(lifetime: Duration) -> Self {
        Self {
            lifetime,
            entry: None,
        }
    }

    /// Offer `text` as the new fresh copy at `now`. Empty text is ignored and
    /// leaves the current chip unchanged. Any other copy replaces the current
    /// one and resets its deadline, even when it repeats the newest item.
    pub fn refresh(&mut self, text: &str, now: Instant) -> Option<FreshCopy> {
        let copy = FreshCopy::from_text(text)?;
        self.entry = Some(Entry {
            copy: copy.clone(),
            deadline: now + self.lifetime,
        });
        Some(copy)
    }

    /// Drop and return the fresh copy when its deadline has passed at `now`.
    pub fn expire(&mut self, now: Instant) -> Option<FreshCopy> {
        if self
            .entry
            .as_ref()
            .is_some_and(|entry| now >= entry.deadline)
        {
            self.entry.take().map(|entry| entry.copy)
        } else {
            None
        }
    }

    /// The current fresh copy at `now`, or `None` when absent or expired.
    pub fn current(&mut self, now: Instant) -> Option<&FreshCopy> {
        self.expire(now);
        self.entry.as_ref().map(|entry| &entry.copy)
    }

    /// Take the fresh copy for pasting at `now` (expired copies give `None`).
    pub fn take(&mut self, now: Instant) -> Option<FreshCopy> {
        self.expire(now);
        self.entry.take().map(|entry| entry.copy)
    }

    /// Dismiss the chip at `now`; returns the removed copy when one was visible.
    pub fn dismiss(&mut self, now: Instant) -> Option<FreshCopy> {
        self.expire(now);
        self.entry.take().map(|entry| entry.copy)
    }

    /// True when no live fresh copy is stored (expired entries are not counted).
    pub fn is_empty(&self, now: Instant) -> bool {
        match &self.entry {
            Some(entry) => now >= entry.deadline,
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_copy_detects_otp_and_builds_labels() {
        let plain = FreshCopy::from_text("  fresh\n 99 ").expect("plain copy");
        assert!(!plain.otp);
        assert_eq!(plain.text, "  fresh\n 99 ");
        assert_eq!(plain.label(), "⇩ fresh 99");
        assert_eq!(plain.chars(), 12);
        let otp = FreshCopy::from_text("654321").expect("otp");
        assert!(otp.otp);
        assert_eq!(otp.text, "654321");
        assert_eq!(otp.label(), "🔑 654 321");
        let arabic = FreshCopy::from_text("٦٥٤٣٢١").expect("arabic otp");
        assert!(arabic.otp);
        assert_eq!(arabic.text, "654321");
        assert!(FreshCopy::from_text("   ").is_none());
    }

    #[test]
    fn refresh_replaces_and_resets_deadline_including_duplicates() {
        let start = Instant::now();
        let mut chip = QuickChip::with_lifetime(Duration::from_secs(20));
        assert!(chip.is_empty(start));
        assert!(chip.current(start).is_none());
        assert!(chip.refresh("hello", start).is_some());
        assert_eq!(chip.current(start).map(|c| c.text.as_str()), Some("hello"));
        let later = start + Duration::from_secs(15);
        // A duplicate copy before expiry refreshes the deadline.
        assert!(chip.refresh("hello", later).is_some());
        let after_original = start + Duration::from_secs(25);
        assert!(chip.current(after_original).is_some());
        // Empty copies do not clear the current chip.
        assert!(chip.refresh("  ", after_original).is_none());
        assert!(chip.current(after_original).is_some());
        let expired = later + Duration::from_secs(21);
        assert!(chip.expire(expired).is_some());
        assert!(chip.current(expired).is_none());
    }

    #[test]
    fn take_and_dismiss_clear_the_chip_and_expired_take_fails() {
        let start = Instant::now();
        let mut chip = QuickChip::with_lifetime(Duration::from_secs(20));
        chip.refresh("first", start);
        assert_eq!(chip.take(start).map(|c| c.text), Some("first".to_string()));
        assert!(chip.take(start).is_none());
        chip.refresh("second", start);
        assert_eq!(
            chip.dismiss(start).map(|c| c.text),
            Some("second".to_string())
        );
        assert!(chip.dismiss(start).is_none());
        chip.refresh("third", start);
        let expired = start + Duration::from_secs(21);
        assert!(chip.is_empty(expired));
        assert!(chip.take(expired).is_none());
        assert!(chip.is_empty(expired));
    }
}

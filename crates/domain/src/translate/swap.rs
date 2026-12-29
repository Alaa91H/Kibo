use super::*;

/// New direction chosen by a swap (⇄) of the translation panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapPlan {
    pub source: String,
    pub target: String,
}

/// Why a swap (⇄) is not possible right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapError {
    /// The configured target is not a supported language.
    UnsupportedTarget,
    /// Source is `auto` and the panel text has no detectable language, or the
    /// configured source is unknown.
    SourceUnknown,
    /// Source and target are the same language.
    SameLanguage,
}

impl SwapError {
    /// Stable reason used in logs (`swap_failed error="..."`).
    pub fn reason(self) -> &'static str {
        match self {
            SwapError::UnsupportedTarget => "unsupported target",
            SwapError::SourceUnknown => "source unknown",
            SwapError::SameLanguage => "same language",
        }
    }
}

/// Plan a direction swap for the translation panel (TL-10). The old source is
/// the configured source, or the language detected in `text` when the source
/// is `auto`; the old target becomes the new explicit source.
pub fn swap_direction(source: &str, target: &str, text: &str) -> Result<SwapPlan, SwapError> {
    let old_target = language(target).ok_or(SwapError::UnsupportedTarget)?;
    let old_source = if source.eq_ignore_ascii_case("auto") {
        detect(text)
    } else {
        language(source)
    }
    .ok_or(SwapError::SourceUnknown)?;
    if old_source.code == old_target.code {
        return Err(SwapError::SameLanguage);
    }
    Ok(SwapPlan {
        source: old_target.code.to_string(),
        target: old_source.code.to_string(),
    })
}

/// Normalize user input before it leaves the process: line endings become
/// `\n`, tabs become spaces, other control characters are dropped and Arabic
/// digits become Latin digits (ADR-0015).
pub fn clean_input(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            '\n' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    crate::digits::latin_digits(out.trim())
}

/// Clean a provider reply, which is untrusted data (TL-19): whitespace
/// (including newlines) becomes one space, non-whitespace control characters
/// are removed, runs of spaces collapse, Arabic digits become Latin digits
/// (ADR-0015), the result is trimmed and cut at `max_chars` characters.
pub fn clean_output(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    let mut last_space = true;
    for ch in raw.chars() {
        if count >= max_chars {
            break;
        }
        if ch.is_control() && !ch.is_whitespace() {
            continue;
        }
        let ch = if ch.is_whitespace() { ' ' } else { ch };
        if ch == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(ch);
        count += 1;
    }
    crate::digits::latin_digits(out.trim_end())
}

/// Split `text` into chunks of at most `max_bytes` bytes without cutting a
/// character (useful for providers with a request size limit, TL-15).
/// Splits prefer whitespace; a single long word is cut at a character boundary.
pub fn split_chunks(text: &str, max_bytes: usize) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut rest = text.trim();
    if max_bytes == 0 {
        return chunks;
    }
    while !rest.is_empty() {
        if rest.len() <= max_bytes {
            chunks.push(rest);
            break;
        }
        let mut end = max_bytes;
        while end > 0 && !rest.is_char_boundary(end) {
            end -= 1;
        }
        if end == 0 {
            // The limit is smaller than the first character; keep it whole.
            end = rest.chars().next().map_or(0, char::len_utf8);
        }
        let split = match rest[..end].rfind(char::is_whitespace) {
            Some(pos) if pos > 0 => pos,
            _ => end,
        };
        let chunk = rest[..split].trim();
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        rest = rest[split..].trim_start();
    }
    chunks
}

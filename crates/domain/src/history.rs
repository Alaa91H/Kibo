//! Clipboard history helpers: bounded, deduplicated, most recent first.

/// Add `text` to the front of `history`, removing an older copy first.
///
/// Returns true when the history changed. Empty and whitespace-only text is
/// ignored, and a repeat of the newest entry does not add a duplicate. Arabic
/// digits are converted to Latin digits on save (ADR-0015).
pub fn push_history(history: &mut Vec<String>, text: &str, limit: usize) -> bool {
    if limit == 0 || text.is_empty() || text.trim().is_empty() {
        return false;
    }
    let text = crate::digits::latin_digits(text);
    if let Some(index) = history.iter().position(|entry| entry == &text) {
        if index == 0 {
            return false;
        }
        history.remove(index);
    }
    history.insert(0, text);
    history.truncate(limit);
    true
}

/// Single-line button label for a history entry: whitespace collapsed and the
/// text truncated with `…` after `max_chars` characters.
pub fn summarize(text: &str, max_chars: usize) -> String {
    // Stop as soon as one character past the limit is seen, so a very long
    // clipboard text is never copied or scanned in full for a label.
    let mut out = String::new();
    let mut count = 0usize;
    let mut truncated = false;
    'words: for word in text.split_whitespace() {
        if count > 0 {
            if count >= max_chars {
                truncated = true;
                break;
            }
            out.push(' ');
            count += 1;
        }
        for ch in word.chars() {
            if count >= max_chars {
                truncated = true;
                break 'words;
            }
            out.push(ch);
            count += 1;
        }
    }
    if !truncated {
        return out;
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let mut cut: String = out.chars().take(max_chars - 1).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests;

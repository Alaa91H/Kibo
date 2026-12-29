use super::*;

/// All emoji entries in Unicode order.
pub fn all() -> &'static [EmojiEntry] {
    &load_all().entries
}

/// Number of emoji in the data file.
pub fn len() -> usize {
    load_all().entries.len()
}

/// Categories: `(id, English name, icon, Arabic name)`.
pub fn groups() -> &'static [(String, String, String, &'static str)] {
    &load_all().groups
}

/// Emoji ranked as popular in the data file, then the rest.
pub fn popular(limit: usize) -> Vec<&'static EmojiEntry> {
    let data = load_all();
    let mut out: Vec<&EmojiEntry> = Vec::new();
    for glyph in &data.popular {
        if let Some(entry) = data.entries.iter().find(|e| &e.glyph == glyph)
            && !out.iter().any(|e| e.glyph == entry.glyph)
        {
            out.push(entry);
            if out.len() >= limit {
                return out;
            }
        }
    }
    for entry in &data.entries {
        if out.len() >= limit {
            break;
        }
        if !is_skin_variant(&entry.glyph) && !out.iter().any(|e| e.glyph == entry.glyph) {
            out.push(entry);
        }
    }
    out
}

/// True for an emoji entry that is a skin-tone form of another emoji.
pub fn is_skin_variant(glyph: &str) -> bool {
    glyph
        .chars()
        .any(|ch| matches!(ch, '\u{1F3FB}'..='\u{1F3FF}'))
}

pub(crate) fn without_variation_selector(glyph: &str) -> &str {
    glyph.trim_end_matches('\u{fe0f}')
}

/// The base emoji entry for `glyph`: the entry itself for a base glyph, or
/// the entry whose skin list contains a skin-tone form of `glyph`.
pub fn base_entry(glyph: &str) -> Option<&'static EmojiEntry> {
    let needle = without_variation_selector(glyph);
    load_all().entries.iter().find(|entry| {
        without_variation_selector(&entry.glyph) == needle
            || entry
                .skins
                .iter()
                .any(|skin| without_variation_selector(skin) == needle)
    })
}

/// Canonical base glyph for grouping: skin forms collapse to one emoji.
pub fn base_glyph(glyph: &str) -> String {
    base_entry(glyph)
        .map(|entry| entry.glyph.clone())
        .unwrap_or_else(|| glyph.to_string())
}

/// Emoji in one category (by id such as `smileys`). Skin-tone forms are
/// grouped under their base emoji and only reachable from its long-press
/// skin picker, so they never appear as extra buttons in the grid.
pub fn by_group(group: &str) -> Vec<&'static EmojiEntry> {
    load_all()
        .entries
        .iter()
        .filter(|e| e.group == group && !is_skin_variant(&e.glyph))
        .collect()
}

/// Skin-tone variants of `glyph` in tone order (🏻..🏿); empty when the
/// emoji has no skin tones or is not in the data set.
pub fn skins(glyph: &str) -> &'static [String] {
    base_entry(glyph)
        .map(|entry| entry.skins.as_slice())
        .unwrap_or(&[])
}

/// Arabic search words stored for `glyph` (empty when none).
pub fn arabic_keywords(glyph: &str) -> &'static [&'static str] {
    ARABIC_KEYWORDS
        .iter()
        .find(|(g, _)| *g == glyph)
        .map(|(_, words)| *words)
        .unwrap_or(&[])
}

/// Search emoji in English and Arabic. An empty query returns popular emoji.
pub fn search(query: &str, limit: usize) -> Vec<&'static EmojiEntry> {
    let data = load_all();
    let query = query.trim();
    if limit == 0 {
        return Vec::new();
    }
    if query.is_empty() {
        return popular(limit);
    }
    let arabic = query.chars().any(is_arabic_letter);
    let needle = if arabic {
        normalize_arabic(query)
    } else {
        query.to_lowercase()
    };
    let mut scored: Vec<(u8, usize, &EmojiEntry)> = Vec::new();
    for (idx, entry) in data.entries.iter().enumerate() {
        if is_skin_variant(&entry.glyph) {
            continue;
        }
        let mut score: Option<u8> = None;
        let mut bump = |value: u8| {
            score = Some(score.map_or(value, |cur| cur.min(value)));
        };
        if arabic {
            let group_ar = data
                .groups
                .iter()
                .find(|g| g.0 == entry.group)
                .map(|g| g.3)
                .unwrap_or("");
            if !group_ar.is_empty() && normalize_arabic(group_ar).contains(&needle) {
                bump(3);
            }
            for word in arabic_keywords(&entry.glyph) {
                let word = normalize_arabic(word);
                if word == needle {
                    bump(0);
                } else if word.starts_with(&needle) {
                    bump(1);
                } else if word.contains(&needle) {
                    bump(3);
                }
            }
        } else {
            let name = entry.name.to_lowercase();
            if name == needle {
                bump(0);
            } else if name.starts_with(&needle) {
                bump(1);
            } else if name.contains(&needle) {
                bump(3);
            }
            for key in &entry.keywords {
                let key = key.to_lowercase();
                if key == needle {
                    bump(1);
                } else if key.starts_with(&needle) {
                    bump(2);
                } else if key.contains(&needle) {
                    bump(4);
                }
            }
            if let Some(g) = data.groups.iter().find(|g| g.0 == entry.group)
                && g.1.to_lowercase().contains(&needle)
            {
                bump(5);
            }
        }
        if let Some(score) = score {
            scored.push((score, idx, entry));
        }
    }
    scored.sort_by_key(|(score, idx, _)| (*score, *idx));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, entry)| entry)
        .collect()
}

/// Kaomoji categories from the data file.
pub fn kaomoji_categories() -> &'static [KaomojiCategory] {
    &load_all().kaomoji
}

/// Search kaomoji by text or English keywords.
pub fn search_kaomoji(query: &str, limit: usize) -> Vec<&'static (String, String)> {
    if limit == 0 {
        return Vec::new();
    }
    let query = query.trim().to_lowercase();
    let mut out = Vec::new();
    for cat in kaomoji_categories() {
        for item in &cat.items {
            if query.is_empty() || item.0.contains(&query) || item.1.contains(&query) {
                out.push(item);
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    out
}

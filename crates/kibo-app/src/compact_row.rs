//! Pure contract for the compact bottom row (the optional eight-key row with
//! the language key beside Space). Specs, row layout and CSS share these
//! constants and helpers instead of duplicating them.

use kibo_platform::inject::ControlKey;

use crate::app::{KeyKind, KeySpec};

/// Number of keys in the compact bottom row: comma, question, language,
/// Space, period, two extra punctuation keys, Enter.
pub(crate) const KEY_COUNT: usize = 8;
/// CSS class applied to compact-row buttons with word or language labels.
pub(crate) const CSS_CLASS: &str = "kibo-compact-key";
/// Character cap for word labels (Space, Enter) before Pango ellipsizes them.
pub(crate) const LABEL_MAX_CHARS: i32 = 6;
/// Character cap for the language badge before Pango ellipsizes it.
pub(crate) const LANGUAGE_MAX_CHARS: i32 = 6;
/// Compact-row font scale relative to the configured keyboard font.
const FONT_SCALE: f32 = 0.8;
const FONT_MIN_PX: i32 = 11;
/// At 18 px with the six-character cap every compact cell stays inside the
/// 90.5 px budget even when the configured keyboard font is 32 px.
const FONT_MAX_PX: i32 = 18;

/// Compact-row font size for the configured keyboard font.
pub(crate) fn font_px(font: i32) -> i32 {
    let scaled = ((font as f32) * FONT_SCALE).round() as i32;
    scaled.clamp(FONT_MIN_PX, FONT_MAX_PX)
}

/// Maximum label width, in characters, for a compact bottom-row key before
/// Pango ellipsizes it. The row has eight equal cells; capping natural label
/// width keeps the window at its normal width for every catalog and font
/// size. Single-glyph punctuation keeps its full natural width.
pub(crate) fn label_max_chars(kind: &KeyKind, label: &str) -> Option<i32> {
    match kind {
        KeyKind::SwitchLayout => Some(LANGUAGE_MAX_CHARS),
        KeyKind::Text(_) | KeyKind::Control(ControlKey::Enter) if label.chars().count() > 1 => {
            Some(LABEL_MAX_CHARS)
        }
        _ => None,
    }
}

/// Tooltip for a compact-row key. Word labels (Space, Enter) always show the
/// full label; a language badge longer than its cap adds the full badge text
/// before the switch action so a truncated custom-layout badge stays readable.
/// `None` keeps whatever tooltip the key already has.
pub(crate) fn key_tooltip(kind: &KeyKind, label: &str, language_tooltip: &str) -> Option<String> {
    match kind {
        KeyKind::SwitchLayout if label.chars().count() > LANGUAGE_MAX_CHARS as usize => {
            Some(format!("{label} — {language_tooltip}"))
        }
        KeyKind::Text(_) | KeyKind::Control(ControlKey::Enter) if label.chars().count() > 1 => {
            Some(label.to_string())
        }
        _ => None,
    }
}

/// Width of one compact cell inside `row_width` with `key_spacing` gaps; used
/// by the optional new-line key so it matches the compact Enter cell.
pub(crate) fn cell_width(row_width: f32, key_spacing: i32) -> i32 {
    let gaps = KEY_COUNT.saturating_sub(1) as f32;
    ((row_width - gaps * key_spacing as f32) / KEY_COUNT as f32).round() as i32
}

/// Split point for the compact bottom row: after Space, so the language key
/// stays physically beside Space in split-keyboard mode instead of being
/// separated from it by the center gap. The compact row has eight keys, so
/// the usual split is two equal four-key clusters.
pub(crate) fn split_index(row: &[KeySpec]) -> usize {
    let space = row
        .iter()
        .position(|key| matches!(&key.kind, KeyKind::Text(text) if text == " "));
    space
        .map(|index| index + 1)
        .unwrap_or(row.len() / 2)
        .clamp(1, row.len().saturating_sub(1).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind: KeyKind, label: &str) -> KeySpec {
        KeySpec {
            kind,
            label: label.to_string(),
        }
    }

    #[test]
    fn label_caps_keep_only_words_and_language_key_bounded() {
        let space = KeyKind::Text(" ".into());
        let enter = KeyKind::Control(ControlKey::Enter);
        assert_eq!(label_max_chars(&space, "Leertaste"), Some(6));
        assert_eq!(label_max_chars(&space, "مسافة"), Some(6));
        assert_eq!(label_max_chars(&enter, "Eingabe"), Some(6));
        assert_eq!(label_max_chars(&KeyKind::SwitchLayout, "AR ⇄"), Some(6));
        assert_eq!(label_max_chars(&space, "⏎"), None);
        for punctuation in [".", "!", "?", ",", "؛", "،"] {
            let kind = KeyKind::Text(punctuation.into());
            assert_eq!(label_max_chars(&kind, punctuation), None);
        }
    }

    #[test]
    fn compact_tooltips_keep_full_words_and_truncated_badges_readable() {
        let space = KeyKind::Text(" ".into());
        assert_eq!(
            key_tooltip(&space, "Leertaste", "switch"),
            Some("Leertaste".into())
        );
        assert_eq!(key_tooltip(&space, " ", "switch"), None);
        assert_eq!(key_tooltip(&KeyKind::Text(".".into()), ".", "x"), None);
        let long_badge = key_tooltip(&KeyKind::SwitchLayout, "Пользовательский", "Переключить");
        assert_eq!(
            long_badge.as_deref(),
            Some("Пользовательский — Переключить")
        );
        assert_eq!(key_tooltip(&KeyKind::SwitchLayout, "AR ⇄", "switch"), None);
    }

    #[test]
    fn compact_font_scales_and_clamps() {
        assert_eq!(font_px(17), 14);
        assert_eq!(font_px(24), 18);
        assert_eq!(font_px(32), 18);
        assert_eq!(font_px(10), 11);
    }

    #[test]
    fn compact_cell_width_matches_new_line_metric() {
        assert_eq!(cell_width(752.0, 4), 91);
        assert_eq!(cell_width(752.0, 0), 94);
    }

    #[test]
    fn compact_split_stays_after_space() {
        let row = vec![
            key(KeyKind::Text(",".into()), ","),
            key(KeyKind::Text("?".into()), "?"),
            key(KeyKind::SwitchLayout, "EN ⇄"),
            key(KeyKind::Text(" ".into()), "Space"),
            key(KeyKind::Text(".".into()), "."),
            key(KeyKind::Text("!".into()), "!"),
            key(KeyKind::Text(";".into()), ";"),
            key(KeyKind::Control(ControlKey::Enter), "⏎"),
        ];
        assert_eq!(split_index(&row), 4);
        assert_eq!(split_index(&row[..1]), 1);
        assert_eq!(split_index(&[]), 1);
    }

    #[test]
    fn css_class_contract_is_stable() {
        assert_eq!(CSS_CLASS, "kibo-compact-key");
        assert_eq!(KEY_COUNT, 8);
    }
}

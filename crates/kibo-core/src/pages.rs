//! Static key pages: numbers/symbols page and the built-in emoji picker.

/// Rows of the numbers/symbols page. The app adds the bottom row
/// (punctuation, space, period, Enter) next to these rows.
pub const SYMBOL_ROWS: [&[&str]; 3] = [
    &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    &["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"],
    &["-", "_", "=", "+", "/", "\\", ":", ";", "\"", "'"],
];

/// Rows of the phone dial pad page: digits, `*` and `#` in four rows of
/// three, laid out like a telephone keypad. The app adds the call/erase and
/// bottom rows (see `kibo-app` `phone_rows`).
pub const PHONE_ROWS: [&[&str]; 4] = [
    &["1", "2", "3"],
    &["4", "5", "6"],
    &["7", "8", "9"],
    &["*", "0", "#"],
];

/// Rows of the emoji page: 32 common emoji in four rows of eight.
pub const EMOJI_ROWS: [&[&str]; 4] = [
    &["😀", "😂", "😍", "😘", "😎", "🤔", "😢", "😡"],
    &["👍", "👎", "👏", "🙏", "💪", "🤝", "👋", "❤"],
    &["🔥", "⭐", "🎉", "✅", "❌", "⚠", "🔔", "💡"],
    &["🍕", "☕", "🚀", "🐱", "🌙", "☀", "🌹", "🎁"],
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_keys() -> Vec<&'static str> {
        SYMBOL_ROWS
            .iter()
            .chain(EMOJI_ROWS.iter())
            .flat_map(|row| row.iter().copied())
            .collect()
    }

    #[test]
    fn symbol_page_has_ascii_single_character_keys() {
        assert_eq!(SYMBOL_ROWS.len(), 3);
        for row in SYMBOL_ROWS {
            assert_eq!(row.len(), 10);
            for key in row {
                assert_eq!(key.chars().count(), 1, "key {key:?} must be one character");
                assert!(
                    key.chars().all(|ch| ch.is_ascii_graphic()),
                    "key {key:?} must be printable ASCII"
                );
            }
        }
        let digits: String = SYMBOL_ROWS[0].concat();
        assert_eq!(digits, "1234567890");
    }

    #[test]
    fn emoji_page_has_four_rows_of_eight() {
        assert_eq!(EMOJI_ROWS.len(), 4);
        for row in EMOJI_ROWS {
            assert_eq!(row.len(), 8);
        }
        let flat = all_keys();
        assert!(flat.contains(&"😀"));
        assert!(flat.contains(&"❤"));
        for key in EMOJI_ROWS.iter().flat_map(|row| row.iter()) {
            assert_eq!(
                key.chars().count(),
                1,
                "emoji {key:?} must be one code point"
            );
            assert!(!key.chars().next().unwrap().is_control());
        }
    }

    #[test]
    fn phone_page_has_digits_star_and_hash() {
        assert_eq!(PHONE_ROWS.len(), 4);
        for row in PHONE_ROWS {
            assert_eq!(row.len(), 3);
            for key in row {
                assert_eq!(key.chars().count(), 1);
                assert!(!crate::digits::has_forbidden_digit(key));
            }
        }
        let flat: Vec<&str> = PHONE_ROWS
            .iter()
            .flat_map(|row| row.iter().copied())
            .collect();
        for expected in ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "#"] {
            assert!(flat.contains(&expected), "{expected}");
        }
        let unique: HashSet<&str> = flat.iter().copied().collect();
        assert_eq!(unique.len(), flat.len());
    }

    #[test]
    fn every_key_on_both_pages_is_unique() {
        let flat = all_keys();
        let unique: HashSet<&str> = flat.iter().copied().collect();
        assert_eq!(unique.len(), flat.len());
        assert_eq!(flat.len(), 30 + 32);
    }
}

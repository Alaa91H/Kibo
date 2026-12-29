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
/// bottom rows (see `desktop` `phone_rows`).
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
mod tests;

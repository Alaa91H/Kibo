use super::*;

impl Dictionary {
    /// Language of this dictionary.
    pub fn lang(&self) -> SpellLang {
        self.lang
    }

    /// Number of dictionary stems (after `AF` alias resolution).
    pub fn stem_count(&self) -> usize {
        self.words.len()
    }

    /// Number of parsed prefix and suffix rules.
    pub fn rule_count(&self) -> usize {
        self.suffix_rules.len() + self.prefix_rules.len()
    }

    fn flags_of(&self, word: &str) -> Option<&[u32]> {
        self.words.get(word).map(Vec::as_slice)
    }

    fn has_flag(&self, word: &str, flag: u32) -> bool {
        self.flags_of(word)
            .is_some_and(|flags| flags.binary_search(&flag).is_ok())
    }

    /// True when `stem` carries `wanted` directly, or can get it by applying
    /// a suffix rule whose continuation flags grant `wanted` (the Arabic
    /// dictionary uses empty suffixes with continuation flags to enable the
    /// definite-article prefixes).
    fn accepts(&self, stem: &[char], wanted: u32) -> bool {
        let key = chars_to_string(stem);
        if self.has_flag(&key, wanted) {
            return true;
        }
        let Some(indices) = self.granted_by.get(&wanted) else {
            return false;
        };
        for index in indices {
            let rule = &self.suffix_rules[*index];
            let Some(base) = reverse_rule(stem, rule) else {
                continue;
            };
            if !condition_matches(&rule.cond, &base, AffixKind::Suffix) {
                continue;
            }
            let base_key = chars_to_string(&base);
            if self.has_flag(&base_key, rule.flag) {
                return true;
            }
        }
        false
    }

    /// True when `word` is accepted by this dictionary: a stem, or a stem
    /// with one prefix, one suffix, or a crossing prefix+suffix pair.
    /// English input is matched case-insensitively; Arabic input ignores
    /// harakat and tatweel.
    pub fn check(&self, word: &str) -> bool {
        let word = word.trim();
        if word.is_empty() || word.chars().count() > 64 {
            return false;
        }
        let normalized = match self.lang {
            SpellLang::English => {
                if !word
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '\'' || c == '-')
                {
                    return false;
                }
                word.to_lowercase()
            }
            SpellLang::Arabic => strip_arabic_marks(word),
        };
        let chars: Vec<char> = normalized.chars().collect();
        if chars.is_empty() {
            return false;
        }
        let key = normalized.clone();
        if self.words.contains_key(&key) {
            return true;
        }
        // One suffix on a stem.
        for rule in &self.suffix_rules {
            let Some(stem) = reverse_rule(&chars, rule) else {
                continue;
            };
            if !condition_matches(&rule.cond, &stem, AffixKind::Suffix) {
                continue;
            }
            if self.has_flag(&chars_to_string(&stem), rule.flag) {
                return true;
            }
        }
        // One prefix on a stem, or a crossing prefix+suffix pair.
        for pfx in &self.prefix_rules {
            let Some(mid) = reverse_rule(&chars, pfx) else {
                continue;
            };
            if !condition_matches(&pfx.cond, &mid, AffixKind::Prefix) {
                continue;
            }
            if self.accepts(&mid, pfx.flag) {
                return true;
            }
            if pfx.cross {
                for sfx in &self.suffix_rules {
                    if !sfx.cross {
                        continue;
                    }
                    let Some(base) = reverse_rule(&mid, sfx) else {
                        continue;
                    };
                    if !condition_matches(&sfx.cond, &base, AffixKind::Suffix) {
                        continue;
                    }
                    let base_key = chars_to_string(&base);
                    if self.has_flag(&base_key, sfx.flag) && self.has_flag(&base_key, pfx.flag) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

pub(crate) fn english_dict() -> &'static Dictionary {
    static CELL: OnceLock<Dictionary> = OnceLock::new();
    CELL.get_or_init(|| parse_dictionary(EN_AFF, EN_DIC, SpellLang::English))
}

pub(crate) fn arabic_dict() -> &'static Dictionary {
    static CELL: OnceLock<Dictionary> = OnceLock::new();
    CELL.get_or_init(|| parse_dictionary(AR_AFF, AR_DIC, SpellLang::Arabic))
}

/// The bundled English dictionary.
pub fn english() -> &'static Dictionary {
    english_dict()
}

/// The bundled Arabic dictionary.
pub fn arabic() -> &'static Dictionary {
    arabic_dict()
}

/// Check `word` against the dictionary for `lang`.
pub fn is_known(lang: SpellLang, word: &str) -> bool {
    match lang {
        SpellLang::English => english_dict().check(word),
        SpellLang::Arabic => arabic_dict().check(word),
    }
}

/// Check `word` against the bundled dictionary chosen by its script
/// (Arabic letters → Arabic dictionary, ASCII letters → English dictionary).
pub fn is_known_word(word: &str) -> bool {
    if word.chars().any(crate::translate::is_arabic_letter) {
        arabic_dict().check(word)
    } else if word.chars().any(|c| c.is_ascii_alphabetic()) {
        english_dict().check(word)
    } else {
        false
    }
}

/// Spell knowledge used by corrections: the Hunspell dictionaries plus the
/// frequency lists. A word known to either is never "corrected".
pub fn is_known_or_frequency(word: &str) -> bool {
    if is_known_word(word) {
        return true;
    }
    if word.chars().any(crate::translate::is_arabic_letter) {
        crate::freq::is_known_arabic(word)
    } else {
        crate::freq::is_known_english(word)
    }
}

/// Words of `text` checked against both dictionaries and the frequency
/// lists; returns `(known, total)`. Tokens are split on whitespace and
/// surrounding punctuation is removed; tokens with digits or mixed scripts
/// are ignored.
pub fn coverage(text: &str) -> (usize, usize) {
    let mut known = 0usize;
    let mut total = 0usize;
    for raw in text.split_whitespace() {
        let word: String = raw
            .trim_matches(|c: char| !c.is_alphabetic() && !matches!(c, '\u{064B}'..='\u{0652}'))
            .to_string();
        let has_ar = word.chars().any(crate::translate::is_arabic_letter);
        let has_lat = word.chars().any(|c| c.is_ascii_alphabetic());
        if word.is_empty() || (has_ar && has_lat) {
            continue;
        }
        if word.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        total += 1;
        if is_known_or_frequency(&word) {
            known += 1;
        }
    }
    (known, total)
}

/// Coverage as a percentage (0–100), or 0 for an empty text.
pub fn coverage_percent(text: &str) -> f64 {
    let (known, total) = coverage(text);
    if total == 0 {
        0.0
    } else {
        100.0 * known as f64 / total as f64
    }
}

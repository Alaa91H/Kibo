//! Local word-completion suggestions for the keyboard (WA-01, WA-03 partial).
//!
//! The word list is built into the binary: no network, no telemetry, no
//! keystroke log. It is deliberately small and only completes the word that
//! the user is typing with Kibo. It is not a spell checker and not a grammar
//! checker.

use std::time::{Duration, Instant};

use crate::translate::{is_arabic_letter, is_latin_letter};

/// English completion words (lowercase ASCII; sorted, unique).
#[rustfmt::skip]
pub const EN_WORDS: &[&str] = &[
    "about", "after", "again", "against", "all", "already", "also", "always",
    "and", "another", "answer", "any", "apple", "apply", "are", "around",
    "ask", "available", "back", "be", "because", "been", "before", "begin",
    "behind", "being", "believe", "best", "better", "between", "book", "both",
    "build", "busy", "but", "by", "can", "change", "check", "close",
    "come", "computer", "copy", "correct", "could", "create", "current", "cut",
    "day", "delete", "different", "do", "does", "done", "down", "during",
    "each", "early", "easy", "edit", "email", "end", "english", "enjoy",
    "enough", "enter", "even", "ever", "every", "example", "face", "family",
    "fast", "few", "file", "find", "fine", "finish", "first", "follow",
    "font", "food", "for", "friend", "from", "full", "future", "get",
    "give", "go", "good", "great", "group", "grow", "had", "hand",
    "handle", "happen", "happy", "has", "have", "he", "hello", "help",
    "helpful", "her", "here", "hero", "hers", "him", "his", "home",
    "hope", "hour", "house", "how", "idea", "if", "important", "in",
    "into", "is", "it", "its", "just", "keep", "key", "keyboard",
    "kind", "know", "language", "large", "last", "late", "learn", "left",
    "less", "let", "letter", "life", "light", "like", "line", "link",
    "list", "little", "live", "local", "long", "look", "made", "make",
    "man", "many", "may", "me", "mean", "message", "might", "more",
    "most", "move", "much", "must", "my", "name", "need", "never",
    "new", "next", "night", "no", "not", "now", "number", "of",
    "off", "often", "on", "one", "only", "open", "or", "other",
    "our", "out", "over", "own", "page", "part", "people", "place",
    "plan", "please", "point", "possible", "press", "problem", "project", "public",
    "put", "question", "quick", "quickly", "quit", "read", "ready", "real",
    "really", "reason", "right", "room", "run", "same", "save", "say",
    "school", "see", "seem", "send", "set", "she", "should", "show",
    "simple", "since", "small", "so", "some", "something", "soon", "sound",
    "start", "state", "still", "stop", "such", "sure", "system", "take",
    "talk", "tell", "text", "thank", "thanks", "that", "the", "their",
    "them", "then", "there", "these", "they", "thing", "think", "this",
    "those", "three", "through", "throw", "time", "today", "together", "too",
    "try", "turn", "type", "under", "until", "up", "use", "used",
    "user", "using", "very", "view", "want", "was", "way", "we",
    "well", "went", "were", "what", "when", "where", "which", "while",
    "who", "why", "will", "with", "without", "word", "work", "world",
    "would", "write", "wrong", "year", "yes", "yet", "you", "young",
    "your",
];

/// Arabic completion words (sorted, unique).
#[rustfmt::skip]
pub const AR_WORDS: &[&str] = &[
    "آخر", "آخرين", "أبيض", "أجوبة", "أحمر", "أخبار", "أخرى", "أزرار",
    "أزرق", "أسئلة", "أسابيع", "أسبوع", "أصفر", "أصوات", "أفضل", "أقل",
    "أكثر", "أليس", "أنا", "أنت", "أنتم", "أهلا", "أو", "أول",
    "أيام", "أيضا", "أين", "إذا", "إلى", "إليه", "إليها", "إن",
    "إنجليزي", "إنجليزية", "اجتماع", "احمر", "باب", "بالطبع", "ببطء", "بدون",
    "بريد", "بسيطة", "بشكل", "بطيء", "بطيئة", "بعد", "بعض", "بك",
    "به", "بها", "بين", "تحت", "ترجم", "ترجمة", "تريد", "تعال",
    "تقرير", "تكون", "تلك", "تمام", "ثانية", "ثلاثة", "ثم", "ثوان",
    "جامعة", "جدا", "جديد", "جديدة", "جميع", "جميل", "جميلة", "جواب",
    "جيد", "حاسوب", "حالك", "حتى", "حزين", "حزينة", "حسنا", "حقا",
    "حول", "خارج", "خبر", "خبز", "خطأ", "خطة", "خلف", "دائما",
    "داخل", "درس", "دروس", "دقائق", "دقيقة", "دواء", "دولة", "ذلك",
    "رائع", "ربما", "رحلة", "رسائل", "رسالة", "رسم", "رواية", "زر",
    "ساعات", "ساعة", "سريع", "سريعا", "سريعة", "سعيد", "سعيدة", "سنة",
    "سنوات", "سهل", "سهلة", "سوف", "سيء", "سيارة", "شارع", "شاشة",
    "شاي", "شبكة", "شخص", "شركة", "شعر", "شمس", "شهر", "شهور",
    "شيء", "صباح", "صح", "صحيح", "صعب", "صعبة", "صغير", "صغيرة",
    "صفحة", "صوت", "صور", "صورة", "ضعيف", "ضعيفة", "طالب", "طالبة",
    "طبعا", "طبيب", "طريق", "طعام", "طويل", "طويلة", "طيب", "ظاهرة",
    "عالم", "عربي", "عربية", "عشاء", "عفوا", "على", "عليكم", "عليه",
    "عليها", "عمل", "عن", "عند", "عندما", "عنه", "عنها", "غدا",
    "غرفة", "غير", "فقط", "فوق", "في", "فيديو", "فيه", "فيها",
    "قبل", "قد", "قديم", "قديمة", "قريب", "قصة", "قصص", "قصير",
    "قصيرة", "قطار", "قهوة", "قوي", "قوية", "كان", "كانت", "كانوا",
    "كبير", "كبيرة", "كتاب", "كتابة", "كثيرا", "كل", "كلمات", "كلمة",
    "كمبيوتر", "كنا", "كنت", "كيف", "لغات", "لغة", "لك", "لكن",
    "لله", "لنا", "لها", "لهم", "لو", "لوحة", "ليس", "ماء",
    "ماذا", "متجر", "مترجم", "متى", "مثل", "مجلد", "محطة", "مدرسة",
    "مدير", "مدينة", "مرحبا", "مساء", "مستحيل", "مستشفى", "مشروع", "مطعم",
    "مع", "معا", "معلم", "معلمة", "معلومات", "معلومة", "معه", "معها",
    "مفاتيح", "مقال", "مكتب", "مكتبة", "ممتاز", "ممكن", "من", "منزل",
    "منه", "منها", "مهم", "مهمة", "موافق", "موسيقى", "موظف", "موقع",
    "نافذة", "نتائج", "نتيجة", "نجوم", "نحن", "نعم", "نفس", "هاتف",
    "هادئ", "هذا", "هذه", "هل", "هم", "هن", "هنا", "هناك",
    "هو", "هي", "وأيضا", "واحد", "وظيفة", "وقت", "يا", "يوم",
];

/// Longest word kept in the current-word buffer.
pub const MAX_WORD_CHARS: usize = 40;
/// Shortest prefix that can produce suggestions.
pub const MIN_PREFIX_CHARS: usize = 2;
/// A tracked word is cancelled when no key changes it for this long.
pub const WORD_TIMEOUT: Duration = Duration::from_secs(5);

/// Arabic diacritics (harakat), Quranic marks and tatweel are part of the
/// word visually but are not letters for matching: they are ignored.
pub(crate) fn is_arabic_mark(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0640 | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED
    )
}

fn is_word_char(ch: char) -> bool {
    is_arabic_letter(ch) || is_latin_letter(ch) || ch.is_ascii_digit() || ch == '\'' || ch == '-'
}

/// Normalize Arabic letters for matching: drop harakat and tatweel, fold
/// hamza forms so `ان` matches `أنا`, `إلى` matches `الى`, fold alef maqsura
/// into yeh (`علي` matches `على`) and teh marbuta into heh (`مدرسه` matches
/// `مدرسة`). The original spelling is still used for display and insertion.
fn normalize_arabic(text: &str) -> String {
    text.chars()
        .filter(|ch| !is_arabic_mark(*ch))
        .map(|ch| match ch {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ؤ' => 'و',
            'ئ' | 'ى' => 'ي',
            'ة' => 'ه',
            _ => ch,
        })
        .collect()
}

fn short_then_alpha(a: &String, b: &String) -> std::cmp::Ordering {
    a.chars()
        .count()
        .cmp(&b.chars().count())
        .then_with(|| a.cmp(b))
}

/// Completions for `prefix`, best first: personal dictionary words that are
/// not built in come first, then the built-in words; each group is ordered
/// shortest completion first, then alphabetical.
///
/// Latin prefixes are matched case-insensitively and suggestions are returned
/// in lowercase; Arabic prefixes are matched while ignoring harakat, tatweel,
/// hamza forms, alef maqsura and teh marbuta. A full-length Arabic word with
/// another spelling that folds to the typed letters is offered as a correction
/// (`علي` → `على`, `مدرسه` → `مدرسة`). Same-length corrections cover words of
/// three or more letters, including hamza spellings (`انا` → `أنا`,
/// `اخر` → `آخر`), while two-letter variants (`ان` → `إن`) are left out so
/// `ان` still suggests `أنا` first. Words made of other scripts, a prefix
/// shorter than [`MIN_PREFIX_CHARS`], or a prefix equal to a word with the
/// same spelling yield no suggestions.
pub fn suggestions_for(prefix: &str, max: usize) -> Vec<String> {
    suggestions_with(prefix, max, &[])
}

/// Like [`suggestions_for`], but also considers personal dictionary words
/// (`extra`, normalized by `kibo_core::dictionary`) under the same matching
/// and ordering rules. Duplicates between the built-in lists and the personal
/// dictionary are returned once.
pub fn suggestions_with(prefix: &str, max: usize, extra: &[String]) -> Vec<String> {
    let prefix = prefix.trim();
    if max == 0 {
        return Vec::new();
    }
    let (words, wanted, arabic): (&[&str], String, bool) = if prefix.chars().any(is_arabic_letter) {
        (AR_WORDS, normalize_arabic(prefix), true)
    } else if !prefix.is_empty() && prefix.chars().all(|ch| ch.is_ascii_alphabetic()) {
        (EN_WORDS, prefix.to_ascii_lowercase(), false)
    } else {
        return Vec::new();
    };
    let count = wanted.chars().count();
    if count < MIN_PREFIX_CHARS {
        return Vec::new();
    }
    let matches = |word: &str| {
        if arabic {
            normalize_arabic(word).starts_with(&wanted)
        } else {
            word.starts_with(&wanted)
        }
    };
    let eligible = |word: &str| {
        let len = word.chars().count();
        if len > count {
            return matches(word);
        }
        // Same length: an Arabic word of three or more letters with another
        // spelling that folds to the typed letters is a useful correction.
        // Two-letter hamza variants (ان -> إن) are left out so `ان` still
        // suggests `أنا` first.
        arabic && len == count && len >= 3 && normalize_arabic(word) == wanted && word != prefix
    };
    let mut builtin: Vec<String> = words
        .iter()
        .filter(|word| eligible(word))
        .map(|word| (*word).to_string())
        .collect();
    builtin.sort_by(short_then_alpha);
    // Personal words that are not built in come before built-in words.
    let mut personal: Vec<String> = extra
        .iter()
        .filter(|word| eligible(word) && !builtin.contains(word))
        .cloned()
        .collect();
    personal.sort_by(short_then_alpha);
    personal.dedup();
    let mut out = personal;
    out.extend(builtin);
    out.truncate(max);
    out
}

/// True when `typed` matches `suggestion` only after normalizing Arabic
/// letters (hamza forms, alef maqsura, teh marbuta), so accepting must erase
/// the typed prefix and type the whole word (`ان` + `أنا` → `أنا`, `علي` +
/// `على` → `على`). Plain case differences stay append-only.
pub fn requires_replacement(typed: &str, suggestion: &str) -> bool {
    let typed_len = typed.chars().count();
    if typed_len == 0 || suggestion.chars().count() < typed_len {
        return false;
    }
    if !typed.chars().any(is_arabic_letter) {
        return false;
    }
    let prefix: String = suggestion.chars().take(typed_len).collect();
    normalize_arabic(typed) == normalize_arabic(&prefix) && typed != prefix
}

/// Letters to type when accepting `suggestion` after `typed` was entered.
///
/// The suggestion list is lowercase, so the suffix follows the typed case:
/// `hel` + `hello` → `lo`, `Hel` + `hello` → `lo` (gives `Hello`) and
/// `HEL` + `hello` → `LO` (gives `HELLO`). Only a prefix whose letters are all
/// uppercase uppercases the suffix; mixed case (`hEL`) keeps the lowercase
/// suffix (`hELlo`). An empty or equal-length result means there is nothing
/// to add, and a prefix without letters leaves the suffix lowercase.
pub fn completion_suffix(typed: &str, suggestion: &str) -> String {
    let typed_len = typed.chars().count();
    if typed_len == 0 || suggestion.chars().count() <= typed_len {
        return String::new();
    }
    let rest: String = suggestion.chars().skip(typed_len).collect();
    let letters: Vec<char> = typed.chars().filter(|ch| ch.is_alphabetic()).collect();
    if !letters.is_empty() && letters.iter().all(|ch| ch.is_ascii_uppercase()) {
        rest.to_ascii_uppercase()
    } else {
        rest
    }
}

/// Tracks the word currently being typed through Kibo clicks.
///
/// Kibo cannot read the focused field, so the word is rebuilt from the keys
/// the user clicked: letters append, Backspace removes, and any other text
/// (space, punctuation, emoji) or control key (Enter, Tab, arrows) ends it.
/// Arabic diacritics are kept in `raw` only, so a Backspace over a diacritic
/// removes just the mark and the tracked word stays in sync with the field.
#[derive(Debug, Default, Clone)]
pub struct WordTracker {
    /// Base letters of the current word (diacritics stripped).
    word: String,
    /// What was actually typed for the current word, including diacritics.
    raw: String,
    /// When the word last changed; used to cancel stale words after a pause.
    last_input: Option<Instant>,
}

impl WordTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The word typed so far (empty when no word is in progress).
    pub fn word(&self) -> &str {
        &self.word
    }

    /// Number of characters actually typed for the current word, including
    /// Arabic diacritics: what a replacement must erase from the field.
    pub fn raw_len(&self) -> usize {
        self.raw.chars().count()
    }

    /// Feed text that was typed into the app. Non-word characters end the
    /// current word; very long runs are dropped instead of growing forever.
    pub fn on_text(&mut self, text: &str) {
        for ch in text.chars() {
            if is_arabic_mark(ch) {
                if !self.raw.is_empty() {
                    self.raw.push(ch);
                }
                continue;
            }
            if !is_word_char(ch) {
                self.on_break();
                continue;
            }
            if self.word.chars().count() >= MAX_WORD_CHARS {
                self.on_break();
            }
            self.raw.push(ch);
            self.word.push(ch);
        }
        self.touch();
    }

    fn touch(&mut self) {
        self.last_input = if self.word.is_empty() {
            None
        } else {
            Some(Instant::now())
        };
    }

    /// Cancel the tracked word when it has not changed for [`WORD_TIMEOUT`].
    /// Returns true when a word was dropped.
    pub fn expire(&mut self, now: Instant) -> bool {
        if self.word.is_empty() {
            return false;
        }
        let Some(last) = self.last_input else {
            return false;
        };
        if now.saturating_duration_since(last) >= WORD_TIMEOUT {
            self.on_break();
            true
        } else {
            false
        }
    }

    /// Remove the last character (a full Unicode scalar) after Backspace.
    /// Removing a diacritic leaves the base word unchanged.
    pub fn on_backspace(&mut self) {
        match self.raw.pop() {
            Some(ch) if is_arabic_mark(ch) => {}
            Some(_) => {
                self.word.pop();
            }
            None => {}
        }
        self.touch();
    }

    /// End the current word (Enter, Tab, arrows, Delete, page switch...).
    pub fn on_break(&mut self) {
        self.word.clear();
        self.raw.clear();
        self.last_input = None;
    }

    /// Accept the completion `suggestion` for the current word.
    ///
    /// The missing letters are appended to both the base word and the raw text
    /// (so diacritics already typed stay in the raw text and remain in sync
    /// with the field: `مَر` + `مرحبا` → raw `مَرحبا`, word `مرحبا`). Returns
    /// the letters to type; empty when there is nothing to add.
    pub fn accept_suggestion(&mut self, suggestion: &str) -> String {
        // `suggestion` comes from the embedded lists (all shorter than the
        // cap) and is longer than the tracked word, so the word cannot pass
        // the cap and the raw text stays in sync with what is injected.
        let rest = completion_suffix(&self.word, suggestion);
        self.word.push_str(&rest);
        self.raw.push_str(&rest);
        self.touch();
        rest
    }

    /// Replace the tracked word with `suggestion` when accepting by
    /// replacement (the typed prefix differs in Arabic hamza forms).
    pub fn replace_with(&mut self, suggestion: &str) {
        self.word = suggestion.to_string();
        self.raw = suggestion.to_string();
        self.touch();
    }

    /// Up to `max` suggestions for the current word.
    pub fn suggestions(&self, max: usize) -> Vec<String> {
        suggestions_for(&self.word, max)
    }

    /// Up to `max` suggestions for the current word, including personal
    /// dictionary words.
    pub fn suggestions_with(&self, max: usize, extra: &[String]) -> Vec<String> {
        suggestions_with(&self.word, max, extra)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_lists_are_sorted_and_unique() {
        for (name, words) in [("en", EN_WORDS), ("ar", AR_WORDS)] {
            assert!(words.len() > 120, "{name}: only {} words", words.len());
            for pair in words.windows(2) {
                assert!(pair[0] < pair[1], "{name}: not sorted/unique at {pair:?}");
            }
        }
    }

    #[test]
    fn english_completions_prefer_shortest_then_alphabetical() {
        let got = suggestions_for("hel", 3);
        assert_eq!(got, vec!["help", "hello", "helpful"]);
        let got = suggestions_for("he", 3);
        assert_eq!(got, vec!["her", "help", "here"]);
        assert!(got.iter().all(|word| word.starts_with("he")));
        let got = suggestions_for("th", 3);
        assert_eq!(got, vec!["the", "that", "them"]);
        assert!(got.iter().all(|word| word.starts_with("th")));
    }

    #[test]
    fn personal_words_are_merged_with_builtin_words() {
        let extra = vec![
            "kibology".to_string(),
            "hello".to_string(),
            "مرحبا".to_string(),
        ];
        assert_eq!(suggestions_with("kib", 3, &extra), vec!["kibology"]);
        // A duplicate personal word appears once, in sorted position.
        assert_eq!(
            suggestions_with("hel", 3, &extra),
            vec!["help", "hello", "helpful"]
        );
        assert_eq!(suggestions_with("مرح", 3, &extra), vec!["مرحبا"]);
        // Exact prefix words are not suggested, and other scripts are ignored.
        assert!(suggestions_with("kibology", 3, &extra).is_empty());
        assert!(suggestions_with("пр", 3, &["привет".to_string()]).is_empty());
    }

    #[test]
    fn arabic_matching_ignores_hamza_forms_and_keeps_the_word_spelling() {
        let got = suggestions_for("ان", 3);
        assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
        assert!(got.iter().all(|word| word != "ان"));
        assert!(suggestions_for("أنا", 3).is_empty());
        assert!(suggestions_for("ان", 3).contains(&"أنا".to_string()));
        // Personal words are matched the same way.
        let extra = vec!["إسلام".to_string()];
        assert_eq!(suggestions_with("اسل", 3, &extra), vec!["إسلام"]);
        assert!(requires_replacement("ان", "أنا"));
        assert!(requires_replacement("اسل", "إسلام"));
        assert!(!requires_replacement("مرح", "مرحبا"));
        assert!(!requires_replacement("Hel", "hello"));
    }

    #[test]
    fn latin_prefix_is_case_insensitive_and_lowercase() {
        let got = suggestions_for("Hel", 2);
        assert_eq!(got, vec!["help", "hello"]);
        assert_eq!(suggestions_for("HELL", 2), vec!["hello"]);
    }

    #[test]
    fn arabic_completions_match_exact_prefix() {
        assert_eq!(suggestions_for("مرح", 3), vec!["مرحبا"]);
        let got = suggestions_for("كت", 3);
        assert!(got.contains(&"كتابة".to_string()), "{got:?}");
        assert!(got.iter().all(|word| word.starts_with("كت")));
        assert!(got.iter().all(|word| word.chars().count() > 2));
    }

    #[test]
    fn short_unknown_and_other_script_prefixes_yield_nothing() {
        assert!(suggestions_for("h", 3).is_empty());
        assert!(suggestions_for("مر", 0).is_empty());
        assert!(suggestions_for("", 3).is_empty());
        assert!(suggestions_for("xyz", 3).is_empty());
        assert!(suggestions_for("Привет", 3).is_empty());
        assert!(suggestions_for("😀", 3).is_empty());
        // The limit is respected.
        assert_eq!(suggestions_for("he", 1).len(), 1);
        assert_eq!(suggestions_for("co", 2).len(), 2);
    }

    #[test]
    fn completion_suffix_follows_the_typed_case() {
        assert_eq!(completion_suffix("hel", "hello"), "lo");
        assert_eq!(completion_suffix("Hel", "hello"), "lo");
        assert_eq!(completion_suffix("HEL", "hello"), "LO");
        assert_eq!(completion_suffix("hEL", "hello"), "lo");
        assert_eq!(completion_suffix("مرح", "مرحبا"), "با");
        assert_eq!(completion_suffix("help", "help"), "");
        assert_eq!(completion_suffix("", "hello"), "");
        assert_eq!(completion_suffix("he", "helpful"), "lpful");
        // Digits are not letters: they never uppercase the suffix.
        assert_eq!(completion_suffix("12", "12ab"), "ab");
    }

    #[test]
    fn tracker_follows_typed_word_and_breaks() {
        let mut tracker = WordTracker::new();
        tracker.on_text("h");
        tracker.on_text("e");
        tracker.on_text("l");
        assert_eq!(tracker.word(), "hel");
        assert_eq!(tracker.suggestions(1), vec!["help"]);
        tracker.on_text(" ");
        assert_eq!(tracker.word(), "");
        assert!(tracker.suggestions(3).is_empty());

        tracker.on_text("مرحبا");
        assert_eq!(tracker.word(), "مرحبا");
        tracker.on_backspace();
        assert_eq!(tracker.word(), "مرحب");
        tracker.on_break();
        assert_eq!(tracker.word(), "");

        tracker.on_text("hello!");
        assert_eq!(tracker.word(), "");

        // Arabic diacritics are ignored: the word stays the same.
        tracker.on_text("مَر");
        assert_eq!(tracker.word(), "مر");
        assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
        tracker.on_text("ْحَبًا");
        assert_eq!(tracker.word(), "مرحبا");
        tracker.on_break();

        // Backspace over a diacritic removes only the mark: the base word
        // stays in sync with the field ('مَ' -> 'م', then 'ر' -> 'مر').
        tracker.on_text("مَ");
        assert_eq!(tracker.word(), "م");
        tracker.on_backspace();
        assert_eq!(tracker.word(), "م");
        tracker.on_text("ر");
        assert_eq!(tracker.word(), "مر");
        assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
        tracker.on_backspace();
        tracker.on_backspace();
        assert_eq!(tracker.word(), "");
        // An accepted word can still be extended by a longer completion.
        tracker.on_text("help");
        assert_eq!(tracker.accept_suggestion("help"), "");
        assert_eq!(tracker.word(), "help");
        assert_eq!(tracker.suggestions(1), vec!["helpful"]);
        assert_eq!(tracker.accept_suggestion("helpful"), "ful");
        assert_eq!(tracker.word(), "helpful");
        tracker.on_break();

        // Replacing a hamza-variant prefix updates both tracked views, and
        // the raw length includes typed diacritics so replacement erases the
        // full field prefix: 'انَ' + 'أنا' needs 3 Backspaces, not 2.
        tracker.on_text("ان");
        assert_eq!(tracker.raw_len(), 2);
        assert!(requires_replacement(tracker.word(), "أنا"));
        tracker.replace_with("أنا");
        assert_eq!(tracker.word(), "أنا");
        tracker.on_break();
        tracker.on_text("انَ");
        assert_eq!(tracker.word(), "ان");
        assert_eq!(tracker.raw_len(), 3);
        assert!(requires_replacement(tracker.word(), "أنا"));
        tracker.replace_with("أنا");
        assert_eq!(tracker.raw_len(), 3);
        tracker.on_break();

        // Accepting a completion keeps typed diacritics in the raw text, so
        // the tracker stays in sync with the field: 'مَر' + 'مرحبا' writes
        // 'حبا' (field 'مَرحبا', 6 chars); five Backspaces leave 'م'.
        tracker.on_text("مَر");
        assert_eq!(tracker.word(), "مر");
        assert_eq!(tracker.accept_suggestion("مرحبا"), "حبا");
        assert_eq!(tracker.word(), "مرحبا");
        for _ in 0..5 {
            tracker.on_backspace();
        }
        assert_eq!(tracker.word(), "م");
        tracker.on_text("ر");
        assert_eq!(tracker.word(), "مر");
        assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
        tracker.on_break();
        tracker.on_text("help");
        assert_eq!(tracker.accept_suggestion("helpful"), "ful");
        assert_eq!(tracker.word(), "helpful");
    }

    #[test]
    fn tracker_caps_word_length() {
        let mut tracker = WordTracker::new();
        tracker.on_text(&"a".repeat(MAX_WORD_CHARS + 5));
        assert_eq!(tracker.word().chars().count(), 5);
        tracker.on_break();
        tracker.on_text(&"a".repeat(MAX_WORD_CHARS));
        assert_eq!(tracker.word().chars().count(), MAX_WORD_CHARS);
        tracker.on_text("b");
        assert_eq!(tracker.word(), "b");
    }

    #[test]
    fn arabic_matching_folds_alef_maqsura_and_teh_marbuta() {
        let got = suggestions_for("علي", 3);
        assert_eq!(got.first().map(String::as_str), Some("على"), "{got:?}");
        assert!(requires_replacement("علي", "على"));
        let got = suggestions_for("مدرسه", 3);
        assert_eq!(got.first().map(String::as_str), Some("مدرسة"), "{got:?}");
        assert!(requires_replacement("مدرسه", "مدرسة"));
        // Same-length hamza spelling is corrected as well.
        let got = suggestions_for("انا", 3);
        assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
        assert!(requires_replacement("انا", "أنا"));
        let got = suggestions_for("اخر", 3);
        assert_eq!(got.first().map(String::as_str), Some("آخر"), "{got:?}");
        assert!(requires_replacement("اخر", "آخر"));
        // A two-letter hamza variant is not a correction: `ان` keeps `أنا` first.
        let got = suggestions_for("ان", 3);
        assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
        // The exact spelling of a word is not offered again.
        assert!(suggestions_for("على", 3).iter().all(|w| w != "على"));
        assert!(suggestions_for("مدرسة", 3).iter().all(|w| w != "مدرسة"));
        // The tracker replacement path erases the typed letters and writes
        // the correct spelling.
        let mut tracker = WordTracker::new();
        tracker.on_text("علي");
        assert!(requires_replacement(tracker.word(), "على"));
        tracker.replace_with("على");
        assert_eq!(tracker.word(), "على");
        assert_eq!(tracker.raw_len(), 3);
        tracker.on_break();
    }

    #[test]
    fn personal_words_rank_before_builtin_words() {
        let extra = vec!["helicopter".to_string(), "help".to_string()];
        assert_eq!(
            suggestions_with("hel", 3, &extra),
            vec!["helicopter", "help", "hello"]
        );
        // A duplicate personal word stays once in its built-in position.
        assert_eq!(
            suggestions_with("hel", 3, &["hello".to_string()]),
            vec!["help", "hello", "helpful"]
        );
    }

    #[test]
    fn tracker_expires_stale_word_after_timeout() {
        let mut tracker = WordTracker::new();
        tracker.on_text("hel");
        let now = Instant::now();
        assert!(!tracker.expire(now + Duration::from_secs(1)));
        assert_eq!(tracker.word(), "hel");
        assert!(tracker.expire(now + WORD_TIMEOUT + Duration::from_secs(1)));
        assert_eq!(tracker.word(), "");
        assert!(!tracker.expire(now + WORD_TIMEOUT + Duration::from_secs(2)));
        // New input restarts the timeout.
        tracker.on_text("مر");
        let start = Instant::now();
        tracker.on_text("ح");
        assert!(!tracker.expire(start + Duration::from_secs(1)));
        assert_eq!(tracker.word(), "مرح");
        assert!(tracker.expire(Instant::now() + WORD_TIMEOUT + Duration::from_secs(1)));
        assert_eq!(tracker.word(), "");
    }
}

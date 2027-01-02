//! English-to-Arabic-script transliteration (Arabized English).

use super::tables::ARABIZED_ENGLISH_WORDS;

pub(super) fn lookup_arabized_word(word: &str) -> Option<&'static str> {
    ARABIZED_ENGLISH_WORDS
        .iter()
        .find(|(english, _)| *english == word)
        .map(|(_, arabic)| *arabic)
}

/// Write English text in Arabic letters: dictionary words use their
/// established spelling and other words follow English pronunciation rules.
/// Text without Latin letters (Arabic words, digits, punctuation) is returned
/// unchanged.
pub fn arabize_english(text: &str) -> String {
    let mut out = String::new();
    let mut token = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() || matches!(ch, '\'' | '’' | '-') {
            token.push(ch);
        } else {
            if !token.is_empty() {
                out.push_str(&arabize_token(&token));
                token.clear();
            }
            out.push(ch);
        }
    }
    if !token.is_empty() {
        out.push_str(&arabize_token(&token));
    }
    out
}

pub(super) fn arabize_token(token: &str) -> String {
    let letters: String = token
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic() || *ch == '-')
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    let core = letters.trim_matches('-');
    if core.is_empty() {
        return token.to_string();
    }
    let leading = "-".repeat(letters.len() - letters.trim_start_matches('-').len());
    let trailing = "-".repeat(letters.len() - letters.trim_end_matches('-').len());
    let body = if core.contains('-') {
        match lookup_arabized_word(core) {
            Some(hit) => hit.to_string(),
            None => core
                .split('-')
                .filter(|part| !part.is_empty())
                .map(arabize_word)
                .collect::<Vec<_>>()
                .join("-"),
        }
    } else {
        arabize_word(core)
    };
    format!("{leading}{body}{trailing}")
}

pub(super) fn arabize_word(word: &str) -> String {
    if let Some(hit) = lookup_arabized_word(word) {
        return hit.to_string();
    }
    // Regular English endings reuse a dictionary base: phones, watched,
    // meetings, quickly, cities, using, updated.
    if word.len() > 4 && word.ends_with("ies") {
        let stem = &word[..word.len() - 3];
        let singular = format!("{stem}y");
        if let Some(hit) = lookup_arabized_word(&singular) {
            return format!("{hit}ز");
        }
        if let Some(hit) = lookup_arabized_word(stem) {
            return format!("{hit}يز");
        }
        return format!("{}يز", transliterate_english_word(stem));
    }
    // -es: uses and cakes end in a silent e (word minus s), phones and boxes
    // lose the whole -es.
    if word.len() > 3 && word.ends_with("es") && !word.ends_with("ees") {
        let base_s = &word[..word.len() - 1];
        if let Some(hit) = lookup_arabized_word(base_s) {
            return format!("{hit}{}", plural_suffix(base_s));
        }
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}{}", plural_suffix(base));
        }
    }
    if word.len() > 3
        && word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
    {
        let base = &word[..word.len() - 1];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}{}", plural_suffix(base));
        }
    }
    // -ed: used and updated keep the silent e (base + e), watched drops -ed.
    if word.len() > 3 && word.ends_with("ed") && !word.ends_with("eed") {
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(&format!("{base}e")) {
            return format!("{hit}د");
        }
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}د");
        }
    }
    // -ing: using, making and having keep the silent e.
    if word.len() > 4 && word.ends_with("ing") {
        let base = &word[..word.len() - 3];
        if let Some(hit) = lookup_arabized_word(&format!("{base}e")) {
            return format!("{hit}ينج");
        }
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}ينج");
        }
    }
    if word.len() > 4 && word.ends_with("ly") {
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}لي");
        }
    }
    transliterate_english_word(word)
}

/// English plural suffix: ز after a vowel or voiced sound (and after the
/// sibilants س، ش، تش، ز، كس), س after a voiceless sound (p, t, k, f, th).
pub(super) fn plural_suffix(base: &str) -> &'static str {
    let stem = base.strip_suffix('e').unwrap_or(base);
    if stem.ends_with("th")
        || stem.ends_with('s')
        || stem.ends_with('x')
        || stem.ends_with('z')
        || stem.ends_with("ch")
        || stem.ends_with("sh")
    {
        return "ز";
    }
    match stem.as_bytes().last() {
        Some(b'p' | b't' | b'k' | b'f') => "س",
        _ => "ز",
    }
}

pub(super) fn transliterate_english_word(word: &str) -> String {
    // English letter groups in pronunciation order; longer groups first so
    // "igh" wins over "gh" and "tch" wins over "ch".
    const GROUPS: &[(&str, &str)] = &[
        ("eigh", "اي"),
        ("ough", "و"),
        ("augh", "و"),
        ("ture", "تشر"),
        ("tion", "شن"),
        ("sion", "جن"),
        ("tch", "تش"),
        ("dge", "ج"),
        ("igh", "اي"),
        ("sch", "سك"),
        ("air", "ير"),
        ("ear", "ير"),
        ("eer", "ير"),
        ("oor", "ور"),
        ("our", "ور"),
        ("qu", "كو"),
        ("wh", "و"),
        ("ph", "ف"),
        ("sh", "ش"),
        ("ch", "تش"),
        ("th", "ث"),
        ("ck", "ك"),
        ("ng", "نج"),
        ("gh", "غ"),
        ("ee", "ي"),
        ("ea", "ي"),
        ("oa", "و"),
        ("oe", "و"),
        ("oo", "و"),
        ("ou", "او"),
        ("ow", "او"),
        ("oi", "وي"),
        ("oy", "وي"),
        ("au", "و"),
        ("aw", "و"),
        ("ew", "يو"),
        ("ie", "اي"),
        ("ei", "اي"),
        ("ai", "اي"),
        ("ay", "اي"),
        ("ey", "ي"),
        ("ue", "و"),
        ("ui", "و"),
    ];
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        let rest = &word[i..];
        let at_start = i == 0;
        // Silent final "e": name, like, home, apple.
        if rest == "e"
            && i >= 2
            && !matches!(chars[i - 1], 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
            && chars[..i]
                .iter()
                .any(|ch| matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u'))
        {
            break;
        }
        // Final "er" is written with a bare ر: teacher -> تيتشر.
        if rest == "er" && i >= 2 {
            out.push('ر');
            break;
        }
        // Final "ed": watched -> واتشد.
        if rest == "ed" && i >= 2 && !word.ends_with("eed") {
            out.push('د');
            break;
        }
        // Silent final consonants: comb, autumn.
        if rest == "mb" || rest == "mn" {
            out.push('م');
            break;
        }
        if at_start && (rest.starts_with("kn") || rest.starts_with("gn")) {
            out.push('ن');
            i += 2;
            continue;
        }
        if at_start && rest.starts_with("wr") {
            out.push('ر');
            i += 2;
            continue;
        }
        if at_start && rest.starts_with("ps") {
            out.push('س');
            i += 2;
            continue;
        }
        if let Some((group, arabic)) = GROUPS.iter().find(|(group, _)| rest.starts_with(group)) {
            out.push_str(arabic);
            i += group.chars().count();
            continue;
        }
        let ch = chars[i];
        // Double consonants are written once: hello -> هيلو.
        if !matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u') && chars.get(i + 1) == Some(&ch) {
            out.push_str(letter_arabic(ch, at_start, chars.get(i + 2).copied()));
            i += 2;
            continue;
        }
        out.push_str(letter_arabic(ch, at_start, chars.get(i + 1).copied()));
        i += 1;
    }
    out
}

pub(super) fn letter_arabic(ch: char, at_start: bool, next: Option<char>) -> &'static str {
    match ch {
        'a' => {
            if at_start {
                "أ"
            } else {
                "ا"
            }
        }
        'b' => "ب",
        'c' => match next {
            Some('e' | 'i' | 'y') => "س",
            _ => "ك",
        },
        'd' => "د",
        'e' => {
            if at_start {
                "إ"
            } else {
                "ي"
            }
        }
        'f' => "ف",
        'g' => "ج",
        'h' => "ه",
        'i' => {
            if at_start {
                "إ"
            } else {
                "ي"
            }
        }
        'j' => "ج",
        'k' => "ك",
        'l' => "ل",
        'm' => "م",
        'n' => "ن",
        'o' => {
            if at_start {
                "أو"
            } else {
                "و"
            }
        }
        'p' => "ب",
        'q' => "ك",
        'r' => "ر",
        's' => "س",
        't' => "ت",
        'u' => {
            if at_start {
                "أ"
            } else {
                "و"
            }
        }
        'v' => "ف",
        'w' => "و",
        'x' => "كس",
        'y' => "ي",
        'z' => "ز",
        _ => "",
    }
}

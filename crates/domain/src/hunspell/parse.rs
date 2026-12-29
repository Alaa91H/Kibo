use super::*;

/// Which bundled dictionary to check a word against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellLang {
    English,
    Arabic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AffixKind {
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CondPart {
    Any,
    Char(char),
    Class { negated: bool, chars: Vec<char> },
}

impl CondPart {
    fn matches(&self, ch: char) -> bool {
        match self {
            Self::Any => true,
            Self::Char(want) => *want == ch,
            Self::Class { negated, chars } => chars.contains(&ch) != *negated,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Rule {
    pub(crate) kind: AffixKind,
    pub(crate) flag: u32,
    pub(crate) cross: bool,
    pub(crate) strip: Vec<char>,
    pub(crate) add: Vec<char>,
    pub(crate) cond: Vec<CondPart>,
    /// Continuation flags granted to the resulting word (`add/FLAGS`).
    pub(crate) cont: Vec<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct FlagMode {
    pub(crate) long: bool,
    pub(crate) num: bool,
}

/// One parsed Hunspell dictionary (stems + affix rules).
pub struct Dictionary {
    pub(crate) words: HashMap<String, Vec<u32>>,
    pub(crate) suffix_rules: Vec<Rule>,
    pub(crate) prefix_rules: Vec<Rule>,
    /// Suffix rule indices grouped by each continuation flag they grant, so
    /// a prefix check only tests the suffixes that can enable it.
    pub(crate) granted_by: HashMap<u32, Vec<usize>>,
    pub(crate) lang: SpellLang,
}

pub(crate) fn parse_condition(raw: &str) -> Vec<CondPart> {
    let chars: Vec<char> = raw.chars().collect();
    let mut parts = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '.' => {
                parts.push(CondPart::Any);
                index += 1;
            }
            '[' => {
                if let Some(end) = chars[index + 1..].iter().position(|c| *c == ']') {
                    let end = index + 1 + end;
                    let mut inner = &chars[index + 1..end];
                    let negated = inner.first() == Some(&'^');
                    if negated {
                        inner = &inner[1..];
                    }
                    parts.push(CondPart::Class {
                        negated,
                        chars: inner.to_vec(),
                    });
                    index = end + 1;
                } else {
                    parts.push(CondPart::Char('['));
                    index += 1;
                }
            }
            other => {
                parts.push(CondPart::Char(other));
                index += 1;
            }
        }
    }
    parts
}

pub(crate) fn condition_matches(cond: &[CondPart], stem: &[char], kind: AffixKind) -> bool {
    if cond.is_empty() {
        return true;
    }
    if cond.len() > stem.len() {
        return false;
    }
    let slice = match kind {
        AffixKind::Suffix => &stem[stem.len() - cond.len()..],
        AffixKind::Prefix => &stem[..cond.len()],
    };
    cond.iter()
        .zip(slice.iter())
        .all(|(part, ch)| part.matches(*ch))
}

/// Strip a trailing comment (`# ...`) from one affix line.
pub(crate) fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(at) => &line[..at],
        None => line,
    }
}

pub(crate) fn parse_affix_tokens(raw: &str, mode: &FlagMode) -> Vec<String> {
    if mode.num {
        raw.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    } else if mode.long {
        let chars: Vec<char> = raw.chars().collect();
        chars
            .chunks(2)
            .filter(|chunk| chunk.len() == 2)
            .map(|chunk| chunk.iter().collect())
            .collect()
    } else {
        raw.chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| c.to_string())
            .collect()
    }
}

pub(crate) struct AffBuilder {
    aliases: Vec<String>,
    mode: FlagMode,
    flag_ids: HashMap<String, u32>,
}

impl AffBuilder {
    fn new() -> Self {
        Self {
            aliases: Vec::new(),
            mode: FlagMode::default(),
            flag_ids: HashMap::new(),
        }
    }

    fn flag_id(&mut self, token: &str) -> u32 {
        if let Some(id) = self.flag_ids.get(token) {
            return *id;
        }
        let id = self.flag_ids.len() as u32;
        self.flag_ids.insert(token.to_string(), id);
        id
    }

    fn ids_for_tokens(&mut self, tokens: &[String]) -> Vec<u32> {
        let mut ids: Vec<u32> = tokens.iter().map(|t| self.flag_id(t)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Resolve a flag field: with an `AF` table a plain number is an alias
    /// index; otherwise it is a flag string in the current `FLAG` mode.
    fn resolve_flags(&mut self, raw: &str) -> Vec<u32> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Vec::new();
        }
        if !self.aliases.is_empty()
            && raw.chars().all(|c| c.is_ascii_digit())
            && let Ok(index) = raw.parse::<usize>()
            && index >= 1
            && index <= self.aliases.len()
        {
            let alias = self.aliases[index - 1].clone();
            let tokens = parse_affix_tokens(&alias, &self.mode);
            return self.ids_for_tokens(&tokens);
        }
        let tokens = parse_affix_tokens(raw, &self.mode);
        self.ids_for_tokens(&tokens)
    }
}

pub(crate) fn parse_dictionary(aff: &str, dic: &str, lang: SpellLang) -> Dictionary {
    let mut builder = AffBuilder::new();
    let mut suffix_rules: Vec<Rule> = Vec::new();
    let mut prefix_rules: Vec<Rule> = Vec::new();
    let mut lines = aff.lines().peekable();
    while let Some(raw_line) = lines.next() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("FLAG") => {
                builder.mode = match parts.next() {
                    Some("long") => FlagMode {
                        long: true,
                        num: false,
                    },
                    Some("num") => FlagMode {
                        long: false,
                        num: true,
                    },
                    _ => FlagMode::default(),
                };
            }
            Some("AF") => {
                if let Some(rest) = parts.next() {
                    // `AF <count>` is the table header; entries follow.
                    if !(builder.aliases.is_empty() && rest.chars().all(|c| c.is_ascii_digit())) {
                        builder.aliases.push(rest.to_string());
                    }
                }
            }
            Some(kind @ ("PFX" | "SFX")) => {
                let Some(flag_token) = parts.next() else {
                    continue;
                };
                let Some(cross) = parts.next() else {
                    continue;
                };
                let Some(count) = parts.next().and_then(|n| n.parse::<usize>().ok()) else {
                    continue;
                };
                if !matches!(cross, "Y" | "N") {
                    continue;
                }
                let affix_kind = if kind == "PFX" {
                    AffixKind::Prefix
                } else {
                    AffixKind::Suffix
                };
                let flag = builder.flag_id(flag_token);
                let cross = cross == "Y";
                for _ in 0..count {
                    let Some(rule_line) = lines.next() else {
                        break;
                    };
                    let tokens: Vec<&str> = strip_comment(rule_line).split_whitespace().collect();
                    // Malformed rule lines (missing condition) are skipped, as
                    // the Arabic dictionary has one; they never match.
                    if tokens.len() < 5 || tokens[0] != kind {
                        continue;
                    }
                    let strip: Vec<char> = if tokens[2] == "0" {
                        Vec::new()
                    } else {
                        tokens[2].split('/').next().unwrap_or("").chars().collect()
                    };
                    let (add_raw, cont_raw) = match tokens[3].split_once('/') {
                        Some((add, cont)) => (add, Some(cont)),
                        None => (tokens[3], None),
                    };
                    let add: Vec<char> = if add_raw == "0" {
                        Vec::new()
                    } else {
                        add_raw.chars().collect()
                    };
                    let cont = cont_raw
                        .map(|raw| builder.resolve_flags(raw))
                        .unwrap_or_default();
                    let cond = parse_condition(tokens[4]);
                    let rule = Rule {
                        kind: affix_kind,
                        flag,
                        cross,
                        strip,
                        add,
                        cond,
                        cont,
                    };
                    match affix_kind {
                        AffixKind::Suffix => suffix_rules.push(rule),
                        AffixKind::Prefix => prefix_rules.push(rule),
                    }
                }
            }
            _ => {}
        }
    }

    let mut words: HashMap<String, Vec<u32>> = HashMap::new();
    for raw_line in dic.lines().skip(1) {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (word, flags_raw) = match line.split_once('/') {
            Some((word, flags)) => (word, flags),
            None => (line, ""),
        };
        if word.is_empty() || word.chars().any(char::is_whitespace) {
            continue;
        }
        if word.chars().any(char::is_control) {
            continue;
        }
        let key = match lang {
            SpellLang::English => word.to_lowercase(),
            SpellLang::Arabic => word.to_string(),
        };
        let flags = builder.resolve_flags(flags_raw);
        let entry = words.entry(key).or_default();
        entry.extend(flags);
    }
    for flags in words.values_mut() {
        flags.sort_unstable();
        flags.dedup();
    }

    let mut granted_by: HashMap<u32, Vec<usize>> = HashMap::new();
    for (index, rule) in suffix_rules.iter().enumerate() {
        for flag in &rule.cont {
            granted_by.entry(*flag).or_default().push(index);
        }
    }
    Dictionary {
        words,
        suffix_rules,
        prefix_rules,
        granted_by,
        lang,
    }
}

/// Remove Arabic harakat and tatweel for lookup.
pub(crate) fn strip_arabic_marks(text: &str) -> String {
    text.chars()
        .filter(|ch| !matches!(*ch, '\u{0640}' | '\u{064B}'..='\u{0652}' | '\u{0670}'))
        .collect()
}

/// Result of reversing one affix rule on a surface word.
pub(crate) fn reverse_rule(text: &[char], rule: &Rule) -> Option<Vec<char>> {
    if rule.add.len() > text.len() {
        return None;
    }
    match rule.kind {
        AffixKind::Suffix => {
            if !text.ends_with(&rule.add) {
                return None;
            }
            let base_len = text.len() - rule.add.len();
            let mut stem = text[..base_len].to_vec();
            stem.extend_from_slice(&rule.strip);
            Some(stem)
        }
        AffixKind::Prefix => {
            if !text.starts_with(&rule.add) {
                return None;
            }
            let mut stem = rule.strip.clone();
            stem.extend_from_slice(&text[rule.add.len()..]);
            Some(stem)
        }
    }
}

pub(crate) fn chars_to_string(chars: &[char]) -> String {
    chars.iter().collect()
}

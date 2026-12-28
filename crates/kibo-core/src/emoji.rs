// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard data/emoji/emoji.json, data/emoji/kaomoji.json and
// src/emoji/* behavior, commit 5988781c8ad207cbcb4b1868e92897cb771ff18c
// (GPL-3.0-only; Unicode/CLDR and KBoard data licenses in
// THIRD_PARTY_NOTICES.md). Search and prefs written in Rust for Kibo.
//! Emoji and kaomoji data (KBoard port Phase K5).
//!
//! `data/emoji.json` and `data/kaomoji.json` are ported from KBoard commit
//! `5988781c8ad207cbcb4b1868e92897cb771ff18c` (see `THIRD_PARTY_NOTICES.md`
//! and the source notes in `data/`). Emoji groups, names, order and skin
//! tones come from Unicode `emoji-test.txt` and CLDR English annotations
//! (Unicode License v3); the kaomoji list and popularity ranking are from
//! KBoard (GPL-3.0-only).
//!
//! English search uses the Unicode names and keywords; a small built-in
//! Arabic keyword table and the Arabic group names make search work in
//! Arabic too. Recents, favorites and chosen skin tones are stored in
//! `$XDG_DATA_HOME/kibo/emoji-user.json` (owner-only 0600, no network).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::arabic::normalize_arabic;
use crate::translate::is_arabic_letter;

const EMOJI_EMBEDDED: &str = include_str!("../../../data/emoji.json");
const KAOMOJI_EMBEDDED: &str = include_str!("../../../data/kaomoji.json");
/// Most items returned by a search.
pub const SEARCH_LIMIT: usize = 60;
/// Most recent emoji remembered.
pub const RECENT_LIMIT: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiEntry {
    pub glyph: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub group: String,
    pub skins: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaomojiCategory {
    pub id: String,
    pub name: String,
    pub items: Vec<(String, String)>,
}

struct EmojiData {
    entries: Vec<EmojiEntry>,
    groups: Vec<(String, String, String, &'static str)>,
    popular: Vec<String>,
    kaomoji: Vec<KaomojiCategory>,
}

fn group_name_arabic(id: &str) -> &'static str {
    match id {
        "smileys" => "الوجوه والمشاعر",
        "people" => "الأشخاص والجسد",
        "animals" => "الحيوانات والطبيعة",
        "food" => "الطعام والشراب",
        "travel" => "السفر والأماكن",
        "activities" => "الأنشطة",
        "objects" => "الأشياء",
        "symbols" => "الرموز",
        "flags" => "الأعلام",
        _ => "",
    }
}

/// Arabic search words for common emoji (matched against the query).
const ARABIC_KEYWORDS: &[(&str, &[&str])] = &[
    ("😀", &["ابتسامة", "فرح", "سعيد", "وجه"]),
    ("😂", &["ضحك", "دموع", "فرح"]),
    ("😍", &["حب", "جمال", "عيون"]),
    ("😘", &["قبلة", "حب"]),
    ("😎", &["نظارة", "رائع", "بارد"]),
    ("🤔", &["تفكير", "سؤال"]),
    ("😢", &["حزين", "بكاء"]),
    ("😡", &["غضب", "زعلان"]),
    ("👍", &["إعجاب", "ممتاز", "موافق"]),
    ("👎", &["رفض", "لا"]),
    ("👏", &["تصفيق", "شكر"]),
    ("🙏", &["شكرا", "دعاء"]),
    ("💪", &["قوة", "عضلات"]),
    ("🤝", &["مصافحة", "اتفاق"]),
    ("👋", &["مرحبا", "وداعا", "تلويح"]),
    ("❤️", &["قلب", "حب"]),
    ("❤", &["قلب", "حب"]),
    ("🔥", &["نار", "رائع"]),
    ("⭐", &["نجمة", "مميز"]),
    ("🎉", &["احتفال", "تهنئة"]),
    ("✅", &["صح", "تم", "موافق"]),
    ("❌", &["خطأ", "لا"]),
    ("⚠", &["تحذير", "تنبيه"]),
    ("🔔", &["جرس", "تنبيه"]),
    ("💡", &["فكرة", "مصباح"]),
    ("🍕", &["بيتزا", "طعام"]),
    ("☕", &["قهوة", "مشروب"]),
    ("🚀", &["صاروخ", "سريع"]),
    ("🐱", &["قطة", "قط"]),
    ("🌙", &["قمر", "ليل"]),
    ("☀", &["شمس", "نهار"]),
    ("🌹", &["وردة", "حب"]),
    ("🎁", &["هدية", "مفاجأة"]),
    ("😊", &["ابتسامة", "خجل"]),
    ("😭", &["بكاء", "حزن"]),
    ("😅", &["عرق", "ابتسامة"]),
    ("🤣", &["ضحك", "قهقهة"]),
    ("😉", &["غمزة"]),
    ("🥰", &["حب", "قلوب"]),
];

fn load_all() -> &'static EmojiData {
    static CELL: OnceLock<EmojiData> = OnceLock::new();
    CELL.get_or_init(|| parse_data(EMOJI_EMBEDDED, KAOMOJI_EMBEDDED))
}

fn parse_data(emoji_text: &str, kaomoji_text: &str) -> EmojiData {
    let mut groups = Vec::new();
    let mut entries = Vec::new();
    let mut popular = Vec::new();
    if let Ok(root) = serde_json::from_str::<serde_json::Value>(emoji_text) {
        if let Some(list) = root.get("groups").and_then(serde_json::Value::as_array) {
            for g in list {
                let id = g.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let name = g.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let icon = g.get("icon").and_then(|v| v.as_str()).unwrap_or("");
                if !id.is_empty() {
                    groups.push((
                        id.to_string(),
                        name.to_string(),
                        icon.to_string(),
                        group_name_arabic(id),
                    ));
                }
            }
        }
        if let Some(list) = root.get("popular").and_then(serde_json::Value::as_array) {
            popular = list
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        if let Some(list) = root.get("emoji").and_then(serde_json::Value::as_array) {
            for item in list {
                let Some(arr) = item.as_array() else {
                    continue;
                };
                let glyph = arr
                    .first()
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let group_idx = arr.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let name = arr
                    .get(3)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let keywords: Vec<String> = arr
                    .get(4)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .split('|')
                    .filter(|k| !k.is_empty())
                    .map(str::to_string)
                    .collect();
                let skins: Vec<String> = arr
                    .get(6)
                    .and_then(serde_json::Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                if glyph.is_empty() || name.is_empty() {
                    continue;
                }
                let group = groups
                    .get(group_idx)
                    .map(|g| g.0.clone())
                    .unwrap_or_default();
                entries.push(EmojiEntry {
                    glyph,
                    name,
                    keywords,
                    group,
                    skins,
                });
            }
        }
    }
    let kaomoji = parse_kaomoji(kaomoji_text);
    EmojiData {
        entries,
        groups,
        popular,
        kaomoji,
    }
}

fn parse_kaomoji(text: &str) -> Vec<KaomojiCategory> {
    let mut out = Vec::new();
    let Ok(root) = serde_json::from_str::<serde_json::Value>(text) else {
        return out;
    };
    let Some(cats) = root.get("categories").and_then(serde_json::Value::as_array) else {
        return out;
    };
    for cat in cats {
        let id = cat.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let name = cat.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let mut items = Vec::new();
        if let Some(list) = cat.get("items").and_then(serde_json::Value::as_array) {
            for pair in list {
                let Some(arr) = pair.as_array() else {
                    continue;
                };
                let text = arr.first().and_then(|v| v.as_str()).unwrap_or("");
                let keys = arr.get(1).and_then(|v| v.as_str()).unwrap_or("");
                if !text.is_empty() {
                    items.push((text.to_string(), keys.to_string()));
                }
            }
        }
        if !id.is_empty() && !items.is_empty() {
            out.push(KaomojiCategory {
                id: id.to_string(),
                name: name.to_string(),
                items,
            });
        }
    }
    out
}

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
        if !out.iter().any(|e| e.glyph == entry.glyph) {
            out.push(entry);
        }
    }
    out
}

/// Emoji in one category (by id such as `smileys`).
pub fn by_group(group: &str) -> Vec<&'static EmojiEntry> {
    load_all()
        .entries
        .iter()
        .filter(|e| e.group == group)
        .collect()
}

/// Skin-tone variants of `glyph` in tone order (🏻..🏿); empty when the
/// emoji has no skin tones or is not in the data set.
pub fn skins(glyph: &str) -> &'static [String] {
    load_all()
        .entries
        .iter()
        .find(|entry| entry.glyph == glyph)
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

/// Pick the saved skin tone of `glyph` when it exists, else the base glyph.
pub fn resolve_skin(glyph: &str, prefs: &EmojiPrefs) -> String {
    if let Some(saved) = prefs.skins.get(glyph) {
        let skins = load_all()
            .entries
            .iter()
            .find(|e| e.glyph == glyph)
            .map(|e| &e.skins);
        if let Some(skins) = skins
            && skins.contains(saved)
        {
            return saved.clone();
        }
    }
    glyph.to_string()
}

/// Saved emoji state: favorites, recent emoji and skin tones.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EmojiPrefs {
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub skins: BTreeMap<String, String>,
}

/// `$XDG_DATA_HOME/kibo/emoji-user.json`.
pub fn prefs_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("emoji-user.json"))
}

impl EmojiPrefs {
    /// Load from the default path; a missing or invalid file gives defaults.
    pub fn load() -> Self {
        prefs_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Self {
        const MAX_PREFS_BYTES: u64 = 1 << 20;
        let meta = fs::metadata(path).ok();
        if !meta.is_some_and(|m| m.is_file() && m.len() <= MAX_PREFS_BYTES) {
            return Self::default();
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> bool {
        prefs_path().is_some_and(|path| self.save_to(&path).is_ok())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("emoji-user.json");
        let tmp = path.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        let text = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        file.write_all(&text)?;
        file.sync_all()?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    pub fn is_favorite(&self, glyph: &str) -> bool {
        self.favorites.iter().any(|g| g == glyph)
    }

    /// Toggle favorite; returns true when the glyph is now a favorite.
    pub fn toggle_favorite(&mut self, glyph: &str) -> bool {
        if self.is_favorite(glyph) {
            self.favorites.retain(|g| g != glyph);
            false
        } else {
            self.favorites.push(glyph.to_string());
            true
        }
    }

    /// Remember `glyph` as most recent (no duplicates, capped).
    pub fn add_recent(&mut self, glyph: &str) {
        self.recent.retain(|g| g != glyph);
        self.recent.insert(0, glyph.to_string());
        self.recent.truncate(RECENT_LIMIT);
    }

    /// Save a skin variant (`index` 0 clears, 1..=5 picks a variant);
    /// returns false when the emoji has no such variant.
    pub fn set_skin(&mut self, glyph: &str, index: usize) -> bool {
        let skins = load_all()
            .entries
            .iter()
            .find(|e| e.glyph == glyph)
            .map(|e| e.skins.clone())
            .unwrap_or_default();
        if index == 0 {
            self.skins.remove(glyph);
            return true;
        }
        let Some(variant) = skins.get(index - 1) else {
            return false;
        };
        self.skins.insert(glyph.to_string(), variant.clone());
        true
    }

    /// Resolve a stored glyph to its chosen skin variant.
    pub fn resolve(&self, glyph: &str) -> String {
        resolve_skin(glyph, self)
    }
}

/// True when an emoji should be inserted through clipboard paste instead of
/// synthetic key events (KBoard port K5): ZWJ sequences, subdivision flags
/// (tag characters) and keycaps are often split or dropped by key injection
/// on X11 and some toolkits. Simple emoji and variation-selector sequences
/// are typed directly.
pub fn needs_paste_fallback(glyph: &str) -> bool {
    glyph
        .chars()
        .any(|ch| matches!(ch, '\u{200D}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-emoji-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("emoji-user.json")
    }

    #[test]
    fn data_has_full_emoji_set_and_categories() {
        assert!(len() >= 1900, "only {} emoji", len());
        assert!(groups().len() >= 9);
        let smileys = by_group("smileys");
        assert!(smileys.iter().any(|e| e.glyph == "😀"));
        let thumbs = all().iter().find(|e| e.glyph == "👍").expect("thumbs up");
        assert_eq!(thumbs.skins.len(), 5);
        assert!(thumbs.keywords.iter().any(|k| k == "like"));
    }

    #[test]
    fn emoji_data_matches_emoji_test_exactly() {
        // Every fully-qualified entry of Unicode emoji-test.txt must be in
        // the data file, and nothing else.
        let test = include_str!("../../../data/emoji-test.txt");
        let mut expected = std::collections::BTreeSet::new();
        for line in test.lines() {
            if !line.contains("; fully-qualified") {
                continue;
            }
            let codes = line.split(';').next().unwrap_or("").trim();
            let Some(tail) = line.split_once('#').map(|(_, t)| t.trim()) else {
                continue;
            };
            let glyph = tail.split_whitespace().next().unwrap_or("");
            if codes.is_empty() || glyph.is_empty() {
                continue;
            }
            expected.insert(glyph.to_string());
        }
        let actual: std::collections::BTreeSet<String> =
            all().iter().map(|e| e.glyph.clone()).collect();
        assert_eq!(actual.len(), all().len(), "duplicate glyphs in emoji.json");
        let missing: Vec<&String> = expected.difference(&actual).take(8).collect();
        let extra: Vec<&String> = actual.difference(&expected).take(8).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "emoji.json differs from emoji-test.txt: {} expected, {} present, missing={missing:?}, extra={extra:?}",
            expected.len(),
            actual.len()
        );
        assert!(groups().len() >= 9);
        for entry in all() {
            assert!(!entry.name.is_empty(), "emoji {} has no name", entry.glyph);
            assert!(
                !entry.group.is_empty(),
                "emoji {} has no group",
                entry.glyph
            );
        }
    }

    #[test]
    fn skins_lookup_returns_variants_or_empty() {
        let thumbs = skins("👍");
        assert_eq!(thumbs, &["👍🏻", "👍🏼", "👍🏽", "👍🏾", "👍🏿"]);
        assert!(skins("😀").is_empty());
        assert!(skins("not-an-emoji").is_empty());
        // Every saved variant resolves back to the base emoji's skin list.
        let mut prefs = EmojiPrefs::default();
        assert!(prefs.set_skin("👋", 3));
        assert!(skins("👋").contains(&prefs.resolve("👋")));
    }

    #[test]
    fn popular_order_covers_the_full_emoji_set() {
        let all_first = popular(usize::MAX);
        assert_eq!(all_first.len(), len());
        assert_eq!(all_first.first().map(|e| e.glyph.as_str()), Some("😂"));
        let unique: std::collections::BTreeSet<&str> =
            all_first.iter().map(|e| e.glyph.as_str()).collect();
        assert_eq!(unique.len(), len());
    }

    #[test]
    fn paste_fallback_selects_zwj_flags_and_keycaps() {
        assert!(needs_paste_fallback("👨‍👩‍👧"));
        assert!(needs_paste_fallback("👩🏽‍💻"));
        assert!(needs_paste_fallback("🏴󠁧󠁢󠁥󠁮󠁧󠁿"));
        assert!(needs_paste_fallback("1️⃣"));
        assert!(!needs_paste_fallback("😀"));
        assert!(!needs_paste_fallback("👍🏽"));
        assert!(!needs_paste_fallback("❤️"));
        assert!(!needs_paste_fallback("(ツ)"));
    }

    #[test]
    fn search_works_in_english_and_arabic() {
        let en = search("joy", 20);
        assert!(en.iter().any(|e| e.glyph == "😂"));
        let exact = search("red heart", 5);
        assert_eq!(exact.first().map(|e| e.glyph.as_str()), Some("❤️"));
        let ar = search("قلب", 20);
        assert!(ar.iter().any(|e| e.glyph == "❤️"));
        let ar = search("ضحك", 20);
        assert!(ar.iter().any(|e| e.glyph == "😂"));
        let groups_ar = search("الطعام", 60);
        assert!(groups_ar.iter().any(|e| e.group == "food"));
        assert!(search("zzzznotanemoji", 10).is_empty());
        assert!(search("heart", 0).is_empty());
        assert!(!popular(12).is_empty());
    }

    #[test]
    fn kaomoji_search_finds_items() {
        let shrug = search_kaomoji("shrug", 10);
        assert!(shrug.iter().any(|(text, _)| text.contains("ツ")));
        let all_cats = kaomoji_categories();
        assert!(all_cats.len() >= 5);
        let total: usize = all_cats.iter().map(|c| c.items.len()).sum();
        assert!(total >= 200, "only {total} kaomoji");
        assert!(search_kaomoji("zzzznot", 5).is_empty());
        assert!(search_kaomoji("shrug", 0).is_empty());
    }

    #[test]
    fn prefs_roundtrip_favorites_recents_and_skins() {
        let path = temp_path("prefs");
        let mut prefs = EmojiPrefs::default();
        assert!(prefs.toggle_favorite("😀"));
        assert!(prefs.is_favorite("😀"));
        assert!(!prefs.toggle_favorite("😀"));
        prefs.add_recent("😂");
        prefs.add_recent("👍");
        prefs.add_recent("😂");
        assert_eq!(prefs.recent, vec!["😂", "👍"]);
        for i in 0..30 {
            prefs.add_recent(&format!("x{i}"));
        }
        assert_eq!(prefs.recent.len(), RECENT_LIMIT);
        assert!(prefs.set_skin("👍", 2));
        assert_eq!(prefs.resolve("👍"), "👍🏼");
        assert!(!prefs.set_skin("👍", 9));
        assert!(prefs.set_skin("👍", 0));
        assert_eq!(prefs.resolve("👍"), "👍");
        assert!(prefs.set_skin("👍", 5));
        prefs.save_to(&path).expect("save");
        let loaded = EmojiPrefs::load_from(&path);
        assert_eq!(loaded.resolve("👍"), "👍🏿");
        assert_eq!(loaded.recent.len(), RECENT_LIMIT);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = fs::remove_dir_all(path.parent().expect("dir"));
    }
}

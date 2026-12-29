use super::*;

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

pub(crate) struct EmojiData {
    pub(crate) entries: Vec<EmojiEntry>,
    pub(crate) groups: Vec<(String, String, String, &'static str)>,
    pub(crate) popular: Vec<String>,
    pub(crate) kaomoji: Vec<KaomojiCategory>,
}

pub(crate) fn group_name_arabic(id: &str) -> &'static str {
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
pub(crate) const ARABIC_KEYWORDS: &[(&str, &[&str])] = &[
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

pub(crate) fn load_all() -> &'static EmojiData {
    static CELL: OnceLock<EmojiData> = OnceLock::new();
    CELL.get_or_init(|| parse_data(EMOJI_EMBEDDED, KAOMOJI_EMBEDDED))
}

pub(crate) fn parse_data(emoji_text: &str, kaomoji_text: &str) -> EmojiData {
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

pub(crate) fn parse_kaomoji(text: &str) -> Vec<KaomojiCategory> {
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

//! UI strings: Arabic and English, chosen from the locale environment.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    /// Arabic when LC_ALL / LC_MESSAGES / LANG starts with `ar`, else English.
    pub fn detect() -> Self {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(key)
                && !value.is_empty()
            {
                return if value.to_lowercase().starts_with("ar") {
                    Lang::Ar
                } else {
                    Lang::En
                };
            }
        }
        Lang::En
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub app_title: &'static str,
    pub space: &'static str,
    pub shift: &'static str,
    pub backspace: &'static str,
    pub enter: &'static str,
    pub hide: &'static str,
    pub hide_tooltip: &'static str,
    pub switch_layout: &'static str,
    pub drag: &'static str,
    pub injection_failed: &'static str,
    pub layout_switch_failed: &'static str,
    pub layout_load_failed: &'static str,
    pub no_input_source: &'static str,
    pub unsupported_layout: &'static str,
    pub single_layout: &'static str,
    pub symbols_tooltip: &'static str,
    pub emoji_tooltip: &'static str,
    pub clipboard_tooltip: &'static str,
    pub clipboard_empty: &'static str,
    pub clipboard_watch_failed: &'static str,
    pub tab: &'static str,
    pub left: &'static str,
    pub right: &'static str,
    pub delete: &'static str,
}

pub fn strings(lang: Lang) -> Strings {
    match lang {
        Lang::Ar => Strings {
            app_title: "Kibo",
            space: "مسافة",
            shift: "⇧",
            backspace: "⌫",
            enter: "⏎",
            hide: "إخفاء",
            hide_tooltip: "إخفاء لوحة المفاتيح",
            switch_layout: "تبديل لغة الإدخال في النظام",
            drag: "⠿⠿ اسحب للتحريك ⠿⠿",
            injection_failed: "تعذر الإدخال",
            layout_switch_failed: "تعذر تبديل اللغة",
            layout_load_failed: "تعذر تحميل التخطيط",
            no_input_source: "تبديل اللغة غير مدعوم في هذه الجلسة",
            unsupported_layout: "تخطيط غير مدعوم",
            single_layout: "لا يوجد تخطيط إدخال آخر لتبديله",
            symbols_tooltip: "الأرقام والرموز",
            emoji_tooltip: "الرموز التعبيرية",
            clipboard_tooltip: "سجل الحافظة",
            clipboard_empty: "لا يوجد نص في الحافظة بعد — انسخ نصًا ليظهر هنا",
            clipboard_watch_failed: "تعذرت مراقبة الحافظة",
            tab: "⇥",
            left: "←",
            right: "→",
            delete: "⌦",
        },
        Lang::En => Strings {
            app_title: "Kibo",
            space: "Space",
            shift: "⇧",
            backspace: "⌫",
            enter: "⏎",
            hide: "Hide",
            hide_tooltip: "Hide the keyboard",
            switch_layout: "Switch the system input language",
            drag: "⠿⠿ drag to move ⠿⠿",
            injection_failed: "Injection failed",
            layout_switch_failed: "Cannot switch layout",
            layout_load_failed: "Cannot load layout",
            no_input_source: "Layout switching is unsupported in this session",
            unsupported_layout: "Unsupported layout",
            single_layout: "No other input layout is available to switch to",
            symbols_tooltip: "Numbers and symbols",
            emoji_tooltip: "Emoji picker",
            clipboard_tooltip: "Clipboard history",
            clipboard_empty: "No clipboard text yet — copy some text and it appears here",
            clipboard_watch_failed: "Clipboard watching failed",
            tab: "⇥",
            left: "←",
            right: "→",
            delete: "⌦",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_and_english_strings_are_filled() {
        for lang in [Lang::Ar, Lang::En] {
            let s = strings(lang);
            assert!(!s.space.is_empty());
            assert!(!s.switch_layout.is_empty());
            assert!(!s.hide.is_empty());
        }
        assert_eq!(strings(Lang::Ar).space, "مسافة");
        assert_eq!(strings(Lang::En).space, "Space");
        for lang in [Lang::Ar, Lang::En] {
            let s = strings(lang);
            assert!(!s.symbols_tooltip.is_empty());
            assert!(!s.emoji_tooltip.is_empty());
            assert!(!s.clipboard_tooltip.is_empty());
            assert!(!s.clipboard_empty.is_empty());
            assert!(!s.clipboard_watch_failed.is_empty());
            assert_eq!(s.tab, "⇥");
            assert_eq!(s.left, "←");
            assert_eq!(s.right, "→");
            assert_eq!(s.delete, "⌦");
        }
    }
}

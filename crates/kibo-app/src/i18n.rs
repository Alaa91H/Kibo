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
    pub translate_tooltip: &'static str,
    pub translate_placeholder: &'static str,
    pub translate_run: &'static str,
    pub translate_working: &'static str,
    pub translate_failed: &'static str,
    pub translate_no_provider: &'static str,
    pub translate_close: &'static str,
    pub translate_language_tooltip: &'static str,
    pub translate_swap_tooltip: &'static str,
    pub translate_swap_unavailable: &'static str,
    pub translate_source_tooltip: &'static str,
    pub language_auto: &'static str,
    pub suggestion_tooltip: &'static str,
    pub config_invalid_values: &'static str,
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
            translate_tooltip: "الترجمة عبر خدمة إنترنت مجانية",
            translate_placeholder: "اكتب نصًا للترجمة ثم اضغط ⏎",
            translate_run: "ترجم",
            translate_working: "جارٍ الترجمة…",
            translate_failed: "تعذرت الترجمة",
            translate_no_provider: "لم يُضبط مزوّد ترجمة في الإعدادات",
            translate_close: "إغلاق لوحة الترجمة",
            translate_language_tooltip: "اختيار لغة الهدف",
            translate_swap_tooltip: "تبديل اتجاه الترجمة",
            translate_swap_unavailable: "تعذر التبديل: اكتب نصًا أو اضبط المصدر أولًا",
            translate_source_tooltip: "اختيار لغة المصدر",
            language_auto: "تلقائي",
            suggestion_tooltip: "إكمال الكلمة (مساعد الكتابة المحلي)",
            config_invalid_values: "قيم إعدادات غير صالحة تم تجاهلها",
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
            translate_tooltip: "Translate with a free online service",
            translate_placeholder: "Type text to translate, then press ⏎",
            translate_run: "Translate",
            translate_working: "Translating…",
            translate_failed: "Translation failed",
            translate_no_provider: "No translation provider is configured in the settings",
            translate_close: "Close the translation panel",
            translate_language_tooltip: "Choose the target language",
            translate_swap_tooltip: "Swap translation direction",
            translate_swap_unavailable: "Cannot swap: type text or set the source first",
            translate_source_tooltip: "Choose the source language",
            language_auto: "Auto",
            suggestion_tooltip: "Complete the word (local writing aid)",
            config_invalid_values: "Invalid settings ignored",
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
            assert!(!s.translate_tooltip.is_empty());
            assert!(!s.translate_placeholder.is_empty());
            assert!(!s.translate_run.is_empty());
            assert!(!s.translate_working.is_empty());
            assert!(!s.translate_failed.is_empty());
            assert!(!s.translate_no_provider.is_empty());
            assert!(!s.translate_close.is_empty());
            assert!(!s.translate_language_tooltip.is_empty());
            assert!(!s.translate_swap_tooltip.is_empty());
            assert!(!s.translate_swap_unavailable.is_empty());
            assert!(!s.translate_source_tooltip.is_empty());
            assert!(!s.language_auto.is_empty());
            assert!(!s.suggestion_tooltip.is_empty());
            assert!(!s.config_invalid_values.is_empty());
        }
    }

    #[test]
    fn every_ui_string_uses_latin_digits_only() {
        for lang in [Lang::Ar, Lang::En] {
            let s = strings(lang);
            let all = [
                s.app_title,
                s.space,
                s.shift,
                s.backspace,
                s.enter,
                s.hide,
                s.hide_tooltip,
                s.switch_layout,
                s.drag,
                s.injection_failed,
                s.layout_switch_failed,
                s.layout_load_failed,
                s.no_input_source,
                s.unsupported_layout,
                s.single_layout,
                s.symbols_tooltip,
                s.emoji_tooltip,
                s.clipboard_tooltip,
                s.clipboard_empty,
                s.clipboard_watch_failed,
                s.translate_tooltip,
                s.translate_placeholder,
                s.translate_run,
                s.translate_working,
                s.translate_failed,
                s.translate_no_provider,
                s.translate_close,
                s.translate_language_tooltip,
                s.translate_swap_tooltip,
                s.translate_swap_unavailable,
                s.translate_source_tooltip,
                s.language_auto,
                s.suggestion_tooltip,
                s.config_invalid_values,
            ];
            for text in all {
                assert!(
                    !kibo_core::digits::has_forbidden_digit(text),
                    "{lang:?} string has an Arabic digit: {text}"
                );
            }
        }
    }
}

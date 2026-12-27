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
    pub emoji_top: &'static str,
    pub emoji_category: &'static str,
    pub emoji_skin: &'static str,
    pub emoji_fav_mode: &'static str,
    pub emoji_search_prompt: &'static str,
    pub clipboard_tooltip: &'static str,
    pub clipboard_empty: &'static str,
    pub clipboard_watch_failed: &'static str,
    pub clip_pause: &'static str,
    pub clip_resume: &'static str,
    pub clip_clear: &'static str,
    pub clip_clear_confirm: &'static str,
    pub clip_pin: &'static str,
    pub clip_unpin: &'static str,
    pub clip_delete: &'static str,
    pub clip_store_failed: &'static str,
    pub clip_search_placeholder: &'static str,
    pub clip_save: &'static str,
    pub clip_add: &'static str,
    pub clip_toggle_pin: &'static str,
    pub clip_manage: &'static str,
    pub clip_filter: &'static str,
    pub clip_chars_unit: &'static str,
    pub clip_paused_banner: &'static str,
    pub quick_paste_tooltip: &'static str,
    pub quick_dismiss_tooltip: &'static str,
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
    pub suggest_forgotten: &'static str,
    pub suggest_not_learned: &'static str,
    pub config_invalid_values: &'static str,
    pub settings_title: &'static str,
    pub settings_tooltip: &'static str,
    pub settings_search: &'static str,
    pub settings_no_results: &'static str,
    pub settings_preview: &'static str,
    pub settings_modified: &'static str,
    pub settings_defaults: &'static str,
    pub settings_page_appearance: &'static str,
    pub settings_page_typing: &'static str,
    pub settings_page_keyboard: &'static str,
    pub settings_modified_tooltip: &'static str,
    pub settings_side_margin: &'static str,
    pub settings_bottom_margin: &'static str,
    pub settings_always_on_top: &'static str,
    pub settings_number_row: &'static str,
    pub settings_suggestions: &'static str,
    pub settings_learning: &'static str,
    pub settings_autocorrect: &'static str,
    pub settings_double_space: &'static str,
    pub settings_punctuation_spacing: &'static str,
    pub settings_shortcuts: &'static str,
    pub settings_next_word: &'static str,
    pub settings_capitalize: &'static str,
    pub settings_middle_correction: &'static str,
    pub settings_nearby_correction: &'static str,
    pub settings_reset: &'static str,
    pub settings_undo: &'static str,
    pub settings_theme: &'static str,
    pub settings_theme_dark: &'static str,
    pub settings_theme_light: &'static str,
    pub settings_theme_system: &'static str,
    pub settings_font_size: &'static str,
    pub settings_key_height: &'static str,
    pub settings_key_spacing: &'static str,
    pub settings_corner_radius: &'static str,
    pub settings_opacity: &'static str,
    pub settings_long_press: &'static str,
    pub settings_long_press_delay: &'static str,
    pub settings_close: &'static str,
    pub settings_save_failed: &'static str,
    pub fn_tooltip: &'static str,
    pub settings_alternates: &'static str,
    pub alternates_key: &'static str,
    pub alternates_values: &'static str,
    pub alternates_apply: &'static str,
    pub alternates_reset: &'static str,
    pub alternates_bad_key: &'static str,
    pub edit_tooltip: &'static str,
    pub edit_select: &'static str,
    pub edit_all: &'static str,
    pub edit_copy: &'static str,
    pub edit_cut: &'static str,
    pub edit_paste: &'static str,
    pub edit_undo: &'static str,
    pub edit_redo: &'static str,
    pub edit_terminal: &'static str,
    pub edit_clipboard_empty: &'static str,
    pub edit_digits_converted: &'static str,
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
            emoji_top: "الأعلى",
            emoji_category: "أقسام",
            emoji_skin: "البشرة",
            emoji_fav_mode: "تمييز",
            emoji_search_prompt: "ابحث: ",
            clipboard_tooltip: "سجل الحافظة",
            clipboard_empty: "لا يوجد نص في الحافظة بعد — انسخ نصًا ليظهر هنا",
            clipboard_watch_failed: "تعذرت مراقبة الحافظة",
            clip_pause: "إيقاف",
            clip_resume: "متابعة",
            clip_clear: "حذف غير المثبّت",
            clip_clear_confirm: "اضغط «حذف غير المثبّت» مرة أخرى للتأكيد",
            clip_pin: "تثبيت",
            clip_unpin: "إلغاء التثبيت",
            clip_delete: "حذف",
            clip_store_failed: "تعذر حفظ الحافظة",
            clip_search_placeholder: "ابحث في الحافظة",
            clip_save: "حفظ التعديل",
            clip_add: "إضافة نص مثبّت",
            clip_toggle_pin: "تثبيت/إلغاء",
            clip_manage: "إدارة",
            clip_filter: "تصفية",
            clip_chars_unit: "حرف",
            clip_paused_banner: "⏸ لا تُحفظ النسخ الجديدة",
            quick_paste_tooltip: "لصق آخر نسخة (خلال 20 ثانية)",
            quick_dismiss_tooltip: "إخفاء اللصق السريع",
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
            suggest_forgotten: "تم نسيان:",
            suggest_not_learned: "هذه الكلمة ليست متعلَّمة",
            config_invalid_values: "قيم إعدادات غير صالحة تم تجاهلها",
            settings_title: "إعدادات Kibo",
            settings_tooltip: "فتح الإعدادات",
            settings_search: "بحث في الإعدادات",
            settings_no_results: "لا توجد إعدادات مطابقة",
            settings_preview: "معاينة: Aa سلام 123",
            settings_modified: "معدّل",
            settings_defaults: "الافتراضي",
            settings_page_appearance: "المظهر",
            settings_page_typing: "الكتابة",
            settings_page_keyboard: "لوحة المفاتيح",
            settings_modified_tooltip: "الإعدادات المعدّلة عن الافتراضي:",
            settings_side_margin: "الهامش الجانبي",
            settings_bottom_margin: "الهامش السفلي",
            settings_always_on_top: "البقاء في الأعلى",
            settings_number_row: "صف الأرقام",
            settings_suggestions: "اقتراحات الكلمات",
            settings_learning: "تعلّم الكلمات المقبولة",
            settings_autocorrect: "التصحيح التلقائي",
            settings_double_space: "نقطة المسافة المزدوجة",
            settings_punctuation_spacing: "تباعد الترقيم",
            settings_shortcuts: "اختصارات الكتابة",
            settings_next_word: "توقع الكلمة التالية",
            settings_capitalize: "تكبير أول الجملة",
            settings_middle_correction: "تصحيح الكلمة في المنتصف",
            settings_nearby_correction: "تصحيح المفاتيح المتجاورة",
            settings_reset: "استعادة الافتراضي",
            settings_undo: "تراجع",
            settings_theme: "المظهر",
            settings_theme_dark: "داكن",
            settings_theme_light: "فاتح",
            settings_theme_system: "النظام",
            settings_font_size: "حجم الخط",
            settings_key_height: "ارتفاع المفاتيح",
            settings_key_spacing: "تباعد المفاتيح",
            settings_corner_radius: "استدارة الزوايا",
            settings_opacity: "الشفافية",
            settings_long_press: "الضغط المطوّل للرموز البديلة",
            settings_long_press_delay: "مدة الضغط المطوّل (مللي ثانية)",
            settings_close: "إغلاق",
            settings_save_failed: "تعذر حفظ الإعدادات",
            fn_tooltip: "مفاتيح الوظائف F1 إلى F12",
            settings_alternates: "الرموز البديلة (الضغط المطوّل)",
            alternates_key: "المفتاح",
            alternates_values: "الرموز مفصولة بمسافة",
            alternates_apply: "تطبيق",
            alternates_reset: "استعادة الافتراضي",
            alternates_bad_key: "اكتب رمز مفتاح واحد",
            edit_tooltip: "تحرير النص",
            edit_select: "تحديد",
            edit_all: "الكل",
            edit_copy: "نسخ",
            edit_cut: "قص",
            edit_paste: "لصق",
            edit_undo: "تراجع",
            edit_redo: "إعادة",
            edit_terminal: "طرفية",
            edit_clipboard_empty: "لا يوجد نص في الحافظة للصقه",
            edit_digits_converted: "حُوّلت الأرقام إلى أرقام لاتينية قبل اللصق",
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
            emoji_top: "Top",
            emoji_category: "Cat",
            emoji_skin: "Skin",
            emoji_fav_mode: "Fav",
            emoji_search_prompt: "Search: ",
            clipboard_tooltip: "Clipboard history",
            clipboard_empty: "No clipboard text yet — copy some text and it appears here",
            clipboard_watch_failed: "Clipboard watching failed",
            clip_pause: "Pause",
            clip_resume: "Resume",
            clip_clear: "Clear unpinned",
            clip_clear_confirm: "Press Clear unpinned again to confirm",
            clip_pin: "Pin",
            clip_unpin: "Unpin",
            clip_delete: "Delete",
            clip_store_failed: "Could not save the clipboard",
            clip_search_placeholder: "Search clipboard",
            clip_save: "Save edit",
            clip_add: "Add pinned",
            clip_toggle_pin: "Pin/Unpin",
            clip_manage: "Manage",
            clip_filter: "Filter",
            clip_chars_unit: "chars",
            clip_paused_banner: "⏸ New copies are not being saved",
            quick_paste_tooltip: "Paste the latest copy (fresh for 20 s)",
            quick_dismiss_tooltip: "Dismiss quick paste",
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
            suggest_forgotten: "Forgotten:",
            suggest_not_learned: "That word is not learned",
            config_invalid_values: "Invalid settings ignored",
            settings_title: "Kibo settings",
            settings_tooltip: "Open settings",
            settings_search: "Search settings",
            settings_no_results: "No settings match",
            settings_preview: "Preview: Aa Kibo 123",
            settings_modified: "Modified",
            settings_defaults: "Defaults",
            settings_page_appearance: "Appearance",
            settings_page_typing: "Typing",
            settings_page_keyboard: "Keyboard",
            settings_modified_tooltip: "Settings changed from defaults:",
            settings_side_margin: "Side margin",
            settings_bottom_margin: "Bottom margin",
            settings_always_on_top: "Stay on top",
            settings_number_row: "Number row",
            settings_suggestions: "Word suggestions",
            settings_learning: "Learn accepted words",
            settings_autocorrect: "Autocorrect",
            settings_double_space: "Double space period",
            settings_punctuation_spacing: "Punctuation spacing",
            settings_shortcuts: "Text shortcuts",
            settings_next_word: "Next-word prediction",
            settings_capitalize: "Capitalize sentences",
            settings_middle_correction: "Middle-slot correction",
            settings_nearby_correction: "Nearby-key correction",
            settings_reset: "Reset to defaults",
            settings_undo: "Undo",
            settings_theme: "Theme",
            settings_theme_dark: "Dark",
            settings_theme_light: "Light",
            settings_theme_system: "System",
            settings_font_size: "Font size",
            settings_key_height: "Key height",
            settings_key_spacing: "Key spacing",
            settings_corner_radius: "Corner radius",
            settings_opacity: "Opacity",
            settings_long_press: "Long-press alternate symbols",
            settings_long_press_delay: "Long-press delay (ms)",
            settings_close: "Close",
            settings_save_failed: "Cannot save the settings",
            fn_tooltip: "Function keys F1 to F12",
            settings_alternates: "Long-press alternates",
            alternates_key: "Key",
            alternates_values: "Symbols separated by spaces",
            alternates_apply: "Apply",
            alternates_reset: "Reset to default",
            alternates_bad_key: "Enter one key label",
            edit_tooltip: "Text editing",
            edit_select: "Select",
            edit_all: "All",
            edit_copy: "Copy",
            edit_cut: "Cut",
            edit_paste: "Paste",
            edit_undo: "Undo",
            edit_redo: "Redo",
            edit_terminal: "Term",
            edit_clipboard_empty: "No clipboard text to paste",
            edit_digits_converted: "Digits converted to Latin digits before pasting",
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
            assert!(!s.clip_pause.is_empty() && !s.clip_resume.is_empty());
            assert!(!s.clip_clear.is_empty() && !s.clip_clear_confirm.is_empty());
            assert!(!s.clip_pin.is_empty() && !s.clip_unpin.is_empty());
            assert!(!s.clip_delete.is_empty() && !s.clip_store_failed.is_empty());
            assert!(!s.clip_search_placeholder.is_empty() && !s.clip_save.is_empty());
            assert!(!s.clip_add.is_empty() && !s.clip_toggle_pin.is_empty());
            assert!(!s.clip_manage.is_empty() && !s.clip_chars_unit.is_empty());
            assert!(!s.clip_paused_banner.is_empty());
            assert!(!s.quick_paste_tooltip.is_empty() && !s.quick_dismiss_tooltip.is_empty());
            assert!(!s.settings_punctuation_spacing.is_empty());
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
            assert!(!s.settings_title.is_empty());
            assert!(!s.settings_search.is_empty() && !s.settings_no_results.is_empty());
            assert!(!s.settings_preview.is_empty());
            assert!(!s.settings_modified.is_empty() && !s.settings_defaults.is_empty());
            assert!(!s.settings_page_appearance.is_empty());
            assert!(!s.settings_page_typing.is_empty());
            assert!(!s.settings_page_keyboard.is_empty());
            assert!(!s.settings_modified_tooltip.is_empty());
            assert!(!s.settings_tooltip.is_empty());
            assert!(!s.settings_side_margin.is_empty());
            assert!(!s.settings_bottom_margin.is_empty());
            assert!(!s.settings_always_on_top.is_empty());
            assert!(!s.settings_number_row.is_empty());
            assert!(!s.settings_suggestions.is_empty());
            assert!(!s.settings_learning.is_empty());
            assert!(!s.settings_autocorrect.is_empty());
            assert!(!s.settings_theme.is_empty());
            assert!(!s.settings_theme_dark.is_empty());
            assert!(!s.settings_theme_light.is_empty());
            assert!(!s.settings_theme_system.is_empty());
            assert!(!s.settings_font_size.is_empty());
            assert!(!s.settings_key_height.is_empty());
            assert!(!s.settings_corner_radius.is_empty());
            assert!(!s.settings_opacity.is_empty());
            assert!(!s.settings_long_press.is_empty());
            assert!(!s.settings_long_press_delay.is_empty());
            assert!(!s.settings_close.is_empty());
            assert!(!s.settings_save_failed.is_empty());
            assert!(!s.fn_tooltip.is_empty());
            assert!(!s.settings_alternates.is_empty());
            assert!(!s.alternates_key.is_empty());
            assert!(!s.alternates_values.is_empty());
            assert!(!s.alternates_apply.is_empty());
            assert!(!s.alternates_reset.is_empty());
            assert!(!s.alternates_bad_key.is_empty());
            assert!(!s.edit_tooltip.is_empty());
            assert!(!s.edit_select.is_empty());
            assert!(!s.edit_all.is_empty());
            assert!(!s.edit_copy.is_empty());
            assert!(!s.edit_cut.is_empty());
            assert!(!s.edit_paste.is_empty());
            assert!(!s.edit_undo.is_empty());
            assert!(!s.edit_redo.is_empty());
            assert!(!s.edit_terminal.is_empty());
            assert!(!s.edit_clipboard_empty.is_empty());
            assert!(!s.edit_digits_converted.is_empty());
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
                s.settings_title,
                s.settings_tooltip,
                s.settings_search,
                s.settings_no_results,
                s.settings_preview,
                s.settings_modified,
                s.settings_defaults,
                s.settings_page_appearance,
                s.settings_page_typing,
                s.settings_page_keyboard,
                s.settings_modified_tooltip,
                s.settings_side_margin,
                s.settings_bottom_margin,
                s.settings_always_on_top,
                s.settings_number_row,
                s.settings_suggestions,
                s.settings_learning,
                s.settings_autocorrect,
                s.settings_theme,
                s.settings_theme_dark,
                s.settings_theme_light,
                s.settings_theme_system,
                s.settings_font_size,
                s.settings_corner_radius,
                s.settings_opacity,
                s.settings_long_press,
                s.settings_long_press_delay,
                s.settings_close,
                s.settings_save_failed,
                s.fn_tooltip,
                s.settings_alternates,
                s.alternates_key,
                s.alternates_values,
                s.alternates_apply,
                s.alternates_reset,
                s.alternates_bad_key,
                s.edit_tooltip,
                s.edit_select,
                s.edit_all,
                s.edit_copy,
                s.edit_cut,
                s.edit_paste,
                s.edit_undo,
                s.edit_redo,
                s.edit_terminal,
                s.edit_clipboard_empty,
                s.edit_digits_converted,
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

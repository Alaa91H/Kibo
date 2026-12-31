package io.github.alaa91h.kibo;

/** Bilingual labels for the Gboard-style keyboard pages. */
final class KiboStrings {
    private KiboStrings() {
    }

    static boolean containsArabic(CharSequence text) {
        if (text == null) {
            return false;
        }
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if ((c >= 0x0600 && c <= 0x06FF) || (c >= 0x0750 && c <= 0x077F)
                    || (c >= 0x08A0 && c <= 0x08FF) || (c >= 0xFB50 && c <= 0xFDFF)
                    || (c >= 0xFE70 && c <= 0xFEFF)) {
                return true;
            }
        }
        return false;
    }

    static String menuClipboard(boolean ar) {
        return ar ? "الحافظة" : "Clipboard";
    }

    static String menuEdit(boolean ar) {
        return ar ? "تعديل النصوص" : "Text editing";
    }

    static String menuEmoji(boolean ar) {
        return ar ? "الرموز التعبيرية" : "Emoji";
    }

    static String menuTranslate(boolean ar) {
        return ar ? "الترجمة" : "Translate";
    }

    static String menuLanguage(boolean ar) {
        return ar ? "تبديل اللغة" : "Switch language";
    }

    static String menuSettings(boolean ar) {
        return ar ? "الإعدادات" : "Settings";
    }

    static String clipboardTitle(boolean ar) {
        return ar ? "الحافظة" : "Clipboard";
    }

    static String clipboardRecent(boolean ar) {
        return ar ? "الأحدث" : "Recent";
    }

    static String clipboardPinned(boolean ar) {
        return ar ? "العناصر المثبتة" : "Pinned";
    }

    static String clipboardEmpty(boolean ar) {
        return ar ? "لا توجد عناصر في الحافظة" : "Clipboard is empty";
    }

    static String clipboardEmptyHint(boolean ar) {
        return ar ? "انسخ نصاً لإظهاره هنا" : "Copy text to see it here";
    }

    static String clipboardPaused(boolean ar) {
        return ar ? "الحافظة متوقفة" : "Clipboard paused";
    }

    static String clipboardPaste(boolean ar) {
        return ar ? "لصق" : "Paste";
    }

    static String clipboardPin(boolean ar) {
        return ar ? "تثبيت" : "Pin";
    }

    static String clipboardUnpin(boolean ar) {
        return ar ? "إلغاء التثبيت" : "Unpin";
    }

    static String clipboardEdit(boolean ar) {
        return ar ? "تعديل" : "Edit";
    }

    static String clipboardDelete(boolean ar) {
        return ar ? "حذف" : "Delete";
    }

    static String clipboardSave(boolean ar) {
        return ar ? "حفظ" : "Save";
    }

    static String editTitle(boolean ar) {
        return ar ? "تعديل النصوص" : "Text editing";
    }

    static String editSelect(boolean ar) {
        return ar ? "تحديد" : "Select";
    }

    static String editSelectAll(boolean ar) {
        return ar ? "تحديد الكل" : "Select all";
    }

    static String editCopy(boolean ar) {
        return ar ? "نسخ" : "Copy";
    }

    static String editPaste(boolean ar) {
        return ar ? "لصق" : "Paste";
    }

    static String emojiSearchHint(boolean ar) {
        return ar ? "البحث عن رموز إيموجي" : "Search emoji";
    }

    static String emojiSearchEmpty(boolean ar) {
        return ar ? "لا توجد نتائج" : "No results";
    }

    static String emojiSearchType(boolean ar) {
        return ar ? "اكتب للبحث عن الرموز التعبيرية" : "Type to search emoji";
    }

    static String emojiRecent(boolean ar) {
        return ar ? "الإيموجي المستخدم مؤخراً" : "Recently used";
    }

    static String emojiLetters(boolean ar) {
        return ar ? "أبج" : "abc";
    }

    static String emojiSticker(boolean ar) {
        return ar ? "ملصقات" : "Stickers";
    }

    static String emojiGif(boolean ar) {
        return "GIF";
    }

    static String emojiEmpty(boolean ar) {
        return ar ? "لا توجد رموز تعبيرية" : "No emoji";
    }

    static String groupName(boolean ar, String id) {
        if (!ar) {
            return id;
        }
        if ("smileys".equals(id)) {
            return "وجوه مبتسمة ورموز تعبيرية";
        }
        if ("people".equals(id)) {
            return "الأشخاص والجسم";
        }
        if ("animals".equals(id)) {
            return "الحيوانات والطبيعة";
        }
        if ("food".equals(id)) {
            return "الطعام والشراب";
        }
        if ("travel".equals(id)) {
            return "السفر والأماكن";
        }
        if ("activities".equals(id)) {
            return "الأنشطة";
        }
        if ("objects".equals(id)) {
            return "الأشياء";
        }
        if ("symbols".equals(id)) {
            return "الرموز";
        }
        if ("flags".equals(id)) {
            return "الأعلام";
        }
        return id;
    }

    static String englishGroupName(String id) {
        if ("smileys".equals(id)) {
            return "Smileys & Emotion";
        }
        if ("people".equals(id)) {
            return "People & Body";
        }
        if ("animals".equals(id)) {
            return "Animals & Nature";
        }
        if ("food".equals(id)) {
            return "Food & Drink";
        }
        if ("travel".equals(id)) {
            return "Travel & Places";
        }
        if ("activities".equals(id)) {
            return "Activities";
        }
        if ("objects".equals(id)) {
            return "Objects";
        }
        if ("symbols".equals(id)) {
            return "Symbols";
        }
        if ("flags".equals(id)) {
            return "Flags";
        }
        return id;
    }

    static String kaomojiCategory(boolean ar, String id) {
        if (ar) {
            if ("classic".equals(id)) {
                return "كلاسيكي";
            }
            if ("happy".equals(id)) {
                return "ابتسام";
            }
            if ("love".equals(id)) {
                return "حب";
            }
            if ("sad".equals(id)) {
                return "حزين";
            }
            if ("angry".equals(id)) {
                return "غضب";
            }
            if ("surprise".equals(id)) {
                return "مفاجأة";
            }
            if ("animals".equals(id)) {
                return "حيوانات";
            }
            if ("actions".equals(id)) {
                return "أفعال";
            }
            if ("emoticons".equals(id)) {
                return "رموز كتابية";
            }
        } else {
            if ("classic".equals(id)) {
                return "Classic";
            }
            if ("happy".equals(id)) {
                return "Happy";
            }
            if ("love".equals(id)) {
                return "Love";
            }
            if ("sad".equals(id)) {
                return "Sad";
            }
            if ("angry".equals(id)) {
                return "Angry";
            }
            if ("surprise".equals(id)) {
                return "Surprised";
            }
            if ("animals".equals(id)) {
                return "Animals";
            }
            if ("actions".equals(id)) {
                return "Actions";
            }
            if ("emoticons".equals(id)) {
                return "Emoticons";
            }
        }
        return id;
    }
}

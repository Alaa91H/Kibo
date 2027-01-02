package io.github.alaa91h.kibo;

import android.content.Context;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Gboard-style key rows for the Kibo Android keyboard: QWERTY, Arabic 11/11/10
 * and two symbols pages. Rows are in visual left-to-right order; panel pages
 * (menu, clipboard, text editing, emoji, kaomoji) are drawn by KiboKeyboardView
 * from the bundled data assets.
 */
final class KiboLayouts {
    static final int PAGE_LETTERS = 0;
    static final int PAGE_SYMBOLS_1 = 1;
    static final int PAGE_SYMBOLS_2 = 2;

    private static final HashMap<String, KiboKeyboardView.Key[][]> cachedRows = new HashMap<>();

    private KiboLayouts() {
    }

    private static KiboKeyboardView.Key charKey(String text) {
        return new KiboKeyboardView.Key(text, text, KiboKeyboardView.KIND_CHAR, 1f, false);
    }

    private static KiboKeyboardView.Key[] rowChars(String letters) {
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    private static KiboKeyboardView.Key[] withShift(String letters) {
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_SHIFT, 1.5f, true));
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        keys.add(new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_BACKSPACE, 1.5f, true));
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    /** Arabic last row: ten letters and Backspace on the right (no Shift). */
    private static KiboKeyboardView.Key[] withBackspace(String letters) {
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        keys.add(new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_BACKSPACE, 1.45f, true));
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    private static KiboKeyboardView.Key[] withToggle(String label, int kind, String symbols) {
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KiboKeyboardView.Key(label, "", kind, 1.45f, true));
        for (int i = 0; i < symbols.length(); i++) {
            keys.add(charKey(String.valueOf(symbols.charAt(i))));
        }
        keys.add(new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_BACKSPACE, 1.45f, true));
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    private static String lettersLabel(Context context, boolean arabic) {
        return arabic ? context.getString(R.string.key_letters_arabic)
                : context.getString(R.string.key_letters);
    }

    private static String spaceLabel(Context context, boolean arabic) {
        return arabic ? context.getString(R.string.key_space_arabic)
                : context.getString(R.string.key_space);
    }

    private static KiboKeyboardView.Key[] bottomLetters(Context context, boolean arabic,
            int inputMode) {
        String comma = arabic ? "،" : ",";
        String quickLabel = "☺\n" + comma;
        String quickCode = comma;
        if (inputMode == KiboKeyboardView.INPUT_MODE_EMAIL) {
            quickLabel = "@";
            quickCode = "@";
        } else if (inputMode == KiboKeyboardView.INPUT_MODE_URL) {
            quickLabel = "/";
            quickCode = "/";
        }
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KiboKeyboardView.Key(context.getString(R.string.key_symbols),
                "", KiboKeyboardView.KIND_SYMBOLS, 1.35f, true));
        keys.add(new KiboKeyboardView.Key(quickLabel, quickCode,
                KiboKeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_LANGUAGE, 0.95f, false));
        keys.add(new KiboKeyboardView.Key(spaceLabel(context, arabic), " ",
                KiboKeyboardView.KIND_SPACE, 4.4f, false));
        keys.add(new KiboKeyboardView.Key(".", ".", KiboKeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KiboKeyboardView.Key("", "\n", KiboKeyboardView.KIND_ENTER, 1.35f, true));
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    private static KiboKeyboardView.Key[] bottomSymbols(Context context, boolean arabic,
            boolean second) {
        String comma = arabic ? "،" : ",";
        String space = spaceLabel(context, arabic);
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KiboKeyboardView.Key(lettersLabel(context, arabic), "",
                KiboKeyboardView.KIND_LETTERS, 1.35f, true));
        keys.add(second
                ? new KiboKeyboardView.Key("«", "«", KiboKeyboardView.KIND_CHAR, 0.95f, true)
                : new KiboKeyboardView.Key("☺\n" + comma, comma,
                        KiboKeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KiboKeyboardView.Key("12\n34", "",
                KiboKeyboardView.KIND_SYMBOLS_TOGGLE, 0.95f, false));
        keys.add(new KiboKeyboardView.Key(space, " ", KiboKeyboardView.KIND_SPACE, 4.2f, false));
        keys.add(second
                ? new KiboKeyboardView.Key("»", "»", KiboKeyboardView.KIND_CHAR, 0.95f, true)
                : new KiboKeyboardView.Key(".", ".", KiboKeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KiboKeyboardView.Key("", "\n", KiboKeyboardView.KIND_ENTER, 1.35f, true));
        return keys.toArray(new KiboKeyboardView.Key[0]);
    }

    private static KiboKeyboardView.Key[][] rowsLetters(Context context, boolean arabic,
            boolean shifted, int inputMode) {
        KiboKeyboardView.Key[] numbers = rowChars("1234567890");
        if (arabic) {
            return new KiboKeyboardView.Key[][] {
                    numbers,
                    rowChars("ضصثقفغعهخحج"),
                    rowChars("شسيبلاتنمكط"),
                    withBackspace("ذءؤرىةوزظد"),
                    bottomLetters(context, true, inputMode),
            };
        }
        return new KiboKeyboardView.Key[][] {
                numbers,
                rowChars(shifted ? "QWERTYUIOP" : "qwertyuiop"),
                rowChars(shifted ? "ASDFGHJKL" : "asdfghjkl"),
                withShift(shifted ? "ZXCVBNM" : "zxcvbnm"),
                bottomLetters(context, false, inputMode),
        };
    }

    private static KiboKeyboardView.Key[][] rowsSymbols(Context context, boolean arabic,
            int which) {
        if (which == PAGE_SYMBOLS_2) {
            return new KiboKeyboardView.Key[][] {
                    rowChars("1234567890"),
                    rowChars("~`|•√π÷×§Δ"),
                    withToggle(context.getString(R.string.key_symbols),
                            KiboKeyboardView.KIND_SYMBOLS_FIRST, "%©®™✓[]"),
                    bottomSymbols(context, arabic, true),
            };
        }
        return new KiboKeyboardView.Key[][] {
                rowChars("1234567890"),
                rowChars("@#$_&-+()/"),
                withToggle(context.getString(R.string.key_symbols_more),
                        KiboKeyboardView.KIND_SYMBOLS_SECOND, "*\"':;!?"),
                bottomSymbols(context, arabic, false),
        };
    }

    static KiboKeyboardView.Key[][] rows(Context context, int page, boolean arabic,
            boolean shifted, int inputMode) {
        String key = page + "|" + arabic + "|" + shifted + "|" + inputMode + "|"
                + localeTag(context);
        KiboKeyboardView.Key[][] cached = cachedRows.get(key);
        if (cached != null) {
            return cached;
        }
        KiboKeyboardView.Key[][] rows;
        if (page == PAGE_SYMBOLS_1) {
            rows = rowsSymbols(context, arabic, PAGE_SYMBOLS_1);
        } else if (page == PAGE_SYMBOLS_2) {
            rows = rowsSymbols(context, arabic, PAGE_SYMBOLS_2);
        } else {
            rows = rowsLetters(context, arabic, shifted, inputMode);
        }
        if (cachedRows.size() >= 16) {
            cachedRows.clear();
        }
        cachedRows.put(key, rows);
        return rows;
    }

    /** Compact rows used by the emoji search page: letters without the number row. */
    static KiboKeyboardView.Key[][] searchRows(Context context, boolean arabic,
            boolean shifted, int inputMode) {
        KiboKeyboardView.Key[][] all = rows(context, PAGE_LETTERS, arabic, shifted, inputMode);
        KiboKeyboardView.Key[][] result = new KiboKeyboardView.Key[all.length - 1][];
        System.arraycopy(all, 1, result, 0, result.length);
        return result;
    }

    /** Symbol rows without the number row for the emoji search page. */
    static KiboKeyboardView.Key[][] searchSymbolRows(Context context, boolean arabic,
            int inputMode) {
        KiboKeyboardView.Key[][] all = rows(context, PAGE_SYMBOLS_1, arabic, false, inputMode);
        KiboKeyboardView.Key[][] result = new KiboKeyboardView.Key[all.length - 1][];
        System.arraycopy(all, 1, result, 0, result.length);
        // The symbols toggle key toggles back to letters instead of opening page 2.
        for (int c = 0; c < result[0].length; c++) {
            if (result[0][c].kind == KiboKeyboardView.KIND_SYMBOLS_SECOND) {
                result[0][c] = new KiboKeyboardView.Key(
                        context.getString(R.string.key_letters), "",
                        KiboKeyboardView.KIND_LETTERS, result[0][c].weight, true);
            }
        }
        return result;
    }

    private static String localeTag(Context context) {
        return java.util.Locale.getDefault().toLanguageTag();
    }

}

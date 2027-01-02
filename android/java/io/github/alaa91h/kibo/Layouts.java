package io.github.alaa91h.kibo;

import android.content.Context;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Gboard-style key rows for the Kibo Android keyboard: QWERTY, Arabic 11/11/10
 * and two symbols pages. Rows are in visual left-to-right order; panel pages
 * (menu, clipboard, text editing, emoji, kaomoji) are drawn by KeyboardView
 * from the bundled data assets.
 */
final class Layouts {
    static final int PAGE_LETTERS = 0;
    static final int PAGE_SYMBOLS_1 = 1;
    static final int PAGE_SYMBOLS_2 = 2;

    private static final HashMap<String, KeyboardView.Key[][]> cachedRows = new HashMap<>();

    private Layouts() {
    }

    private static KeyboardView.Key charKey(String text) {
        return new KeyboardView.Key(text, text, KeyboardView.KIND_CHAR, 1f, false);
    }

    private static KeyboardView.Key[] rowChars(String letters) {
        List<KeyboardView.Key> keys = new ArrayList<>();
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        return keys.toArray(new KeyboardView.Key[0]);
    }

    private static KeyboardView.Key[] withShift(String letters) {
        List<KeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KeyboardView.Key("", "", KeyboardView.KIND_SHIFT, 1.5f, true));
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        keys.add(new KeyboardView.Key("", "", KeyboardView.KIND_BACKSPACE, 1.5f, true));
        return keys.toArray(new KeyboardView.Key[0]);
    }

    /** Arabic last row: ten letters and Backspace on the right (no Shift). */
    private static KeyboardView.Key[] withBackspace(String letters) {
        List<KeyboardView.Key> keys = new ArrayList<>();
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        keys.add(new KeyboardView.Key("", "", KeyboardView.KIND_BACKSPACE, 1.45f, true));
        return keys.toArray(new KeyboardView.Key[0]);
    }

    private static KeyboardView.Key[] withToggle(String label, int kind, String symbols) {
        List<KeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KeyboardView.Key(label, "", kind, 1.45f, true));
        for (int i = 0; i < symbols.length(); i++) {
            keys.add(charKey(String.valueOf(symbols.charAt(i))));
        }
        keys.add(new KeyboardView.Key("", "", KeyboardView.KIND_BACKSPACE, 1.45f, true));
        return keys.toArray(new KeyboardView.Key[0]);
    }

    private static String lettersLabel(Context context, boolean arabic) {
        return arabic ? context.getString(R.string.key_letters_arabic)
                : context.getString(R.string.key_letters);
    }

    private static String spaceLabel(Context context, boolean arabic) {
        return arabic ? context.getString(R.string.key_space_arabic)
                : context.getString(R.string.key_space);
    }

    private static KeyboardView.Key[] bottomLetters(Context context, boolean arabic,
            int inputMode) {
        String comma = arabic ? "،" : ",";
        String quickLabel = "☺\n" + comma;
        String quickCode = comma;
        if (inputMode == KeyboardView.INPUT_MODE_EMAIL) {
            quickLabel = "@";
            quickCode = "@";
        } else if (inputMode == KeyboardView.INPUT_MODE_URL) {
            quickLabel = "/";
            quickCode = "/";
        }
        List<KeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KeyboardView.Key(context.getString(R.string.key_symbols),
                "", KeyboardView.KIND_SYMBOLS, 1.35f, true));
        keys.add(new KeyboardView.Key(quickLabel, quickCode,
                KeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KeyboardView.Key("", "", KeyboardView.KIND_LANGUAGE, 0.95f, false));
        keys.add(new KeyboardView.Key(spaceLabel(context, arabic), " ",
                KeyboardView.KIND_SPACE, 4.4f, false));
        keys.add(new KeyboardView.Key(".", ".", KeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KeyboardView.Key("", "\n", KeyboardView.KIND_ENTER, 1.35f, true));
        return keys.toArray(new KeyboardView.Key[0]);
    }

    private static KeyboardView.Key[] bottomSymbols(Context context, boolean arabic,
            boolean second) {
        String comma = arabic ? "،" : ",";
        String space = spaceLabel(context, arabic);
        List<KeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KeyboardView.Key(lettersLabel(context, arabic), "",
                KeyboardView.KIND_LETTERS, 1.35f, true));
        keys.add(second
                ? new KeyboardView.Key("«", "«", KeyboardView.KIND_CHAR, 0.95f, true)
                : new KeyboardView.Key("☺\n" + comma, comma,
                        KeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KeyboardView.Key("12\n34", "",
                KeyboardView.KIND_SYMBOLS_TOGGLE, 0.95f, false));
        keys.add(new KeyboardView.Key(space, " ", KeyboardView.KIND_SPACE, 4.2f, false));
        keys.add(second
                ? new KeyboardView.Key("»", "»", KeyboardView.KIND_CHAR, 0.95f, true)
                : new KeyboardView.Key(".", ".", KeyboardView.KIND_CHAR, 0.95f, true));
        keys.add(new KeyboardView.Key("", "\n", KeyboardView.KIND_ENTER, 1.35f, true));
        return keys.toArray(new KeyboardView.Key[0]);
    }

    private static KeyboardView.Key[][] rowsLetters(Context context, boolean arabic,
            boolean shifted, int inputMode) {
        KeyboardView.Key[] numbers = rowChars("1234567890");
        if (arabic) {
            return new KeyboardView.Key[][] {
                    numbers,
                    rowChars("ضصثقفغعهخحج"),
                    rowChars("شسيبلاتنمكط"),
                    withBackspace("ذءؤرىةوزظد"),
                    bottomLetters(context, true, inputMode),
            };
        }
        return new KeyboardView.Key[][] {
                numbers,
                rowChars(shifted ? "QWERTYUIOP" : "qwertyuiop"),
                rowChars(shifted ? "ASDFGHJKL" : "asdfghjkl"),
                withShift(shifted ? "ZXCVBNM" : "zxcvbnm"),
                bottomLetters(context, false, inputMode),
        };
    }

    private static KeyboardView.Key[][] rowsSymbols(Context context, boolean arabic,
            int which) {
        if (which == PAGE_SYMBOLS_2) {
            return new KeyboardView.Key[][] {
                    rowChars("1234567890"),
                    rowChars("~`|•√π÷×§Δ"),
                    withToggle(context.getString(R.string.key_symbols),
                            KeyboardView.KIND_SYMBOLS_FIRST, "%©®™✓[]"),
                    bottomSymbols(context, arabic, true),
            };
        }
        return new KeyboardView.Key[][] {
                rowChars("1234567890"),
                rowChars("@#$_&-+()/"),
                withToggle(context.getString(R.string.key_symbols_more),
                        KeyboardView.KIND_SYMBOLS_SECOND, "*\"':;!?"),
                bottomSymbols(context, arabic, false),
        };
    }

    static KeyboardView.Key[][] rows(Context context, int page, boolean arabic,
            boolean shifted, int inputMode) {
        String key = page + "|" + arabic + "|" + shifted + "|" + inputMode + "|"
                + localeTag(context);
        KeyboardView.Key[][] cached = cachedRows.get(key);
        if (cached != null) {
            return cached;
        }
        KeyboardView.Key[][] rows;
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
    static KeyboardView.Key[][] searchRows(Context context, boolean arabic,
            boolean shifted, int inputMode) {
        KeyboardView.Key[][] all = rows(context, PAGE_LETTERS, arabic, shifted, inputMode);
        KeyboardView.Key[][] result = new KeyboardView.Key[all.length - 1][];
        System.arraycopy(all, 1, result, 0, result.length);
        return result;
    }

    /** Symbol rows without the number row for the emoji search page. */
    static KeyboardView.Key[][] searchSymbolRows(Context context, boolean arabic,
            int inputMode) {
        KeyboardView.Key[][] all = rows(context, PAGE_SYMBOLS_1, arabic, false, inputMode);
        KeyboardView.Key[][] result = new KeyboardView.Key[all.length - 1][];
        System.arraycopy(all, 1, result, 0, result.length);
        // The symbols toggle key toggles back to letters instead of opening page 2.
        for (int c = 0; c < result[0].length; c++) {
            if (result[0][c].kind == KeyboardView.KIND_SYMBOLS_SECOND) {
                result[0][c] = new KeyboardView.Key(
                        context.getString(R.string.key_letters), "",
                        KeyboardView.KIND_LETTERS, result[0][c].weight, true);
            }
        }
        return result;
    }

    private static String localeTag(Context context) {
        return java.util.Locale.getDefault().toLanguageTag();
    }

}

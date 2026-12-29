package io.github.alaa91h.kibo;

import android.content.Context;

import java.util.ArrayList;
import java.util.List;

/**
 * Gboard-style rows for the Kibo Android keyboard: QWERTY, Arabic 11/11/10,
 * two symbols pages and an emoji page. Rows are in visual left-to-right order.
 */
final class KiboLayouts {
    static final int PAGE_LETTERS = 0;
    static final int PAGE_SYMBOLS_1 = 1;
    static final int PAGE_SYMBOLS_2 = 2;
    static final int PAGE_EMOJI = 3;

    private static final String[] EMOJI = {
            "😀", "😂", "😍", "😘", "😎", "🤔", "😢", "😡",
            "👍", "👎", "👏", "🙏", "💪", "🤝", "👋", "❤",
            "🔥", "⭐", "🎉", "✅", "❌", "⚠", "🔔", "💡",
            "🍕", "☕", "🚀", "🐱", "🌙", "☀", "🌹", "🎁"
    };

    private static KiboKeyboardView.Key[][] cachedRows;
    private static int cachedState = -1;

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

    private static KiboKeyboardView.Key[] bottomLetters(Context context, boolean arabic) {
        String comma = arabic ? "،" : ",";
        List<KiboKeyboardView.Key> keys = new ArrayList<>();
        keys.add(new KiboKeyboardView.Key(context.getString(R.string.key_symbols),
                "", KiboKeyboardView.KIND_SYMBOLS, 1.35f, true));
        keys.add(new KiboKeyboardView.Key("☺\n" + comma, comma,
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
            boolean shifted) {
        KiboKeyboardView.Key[] numbers = rowChars("1234567890");
        if (arabic) {
            return new KiboKeyboardView.Key[][] {
                    numbers,
                    rowChars("ضصثقفغعهخحج"),
                    rowChars("شسيبلاتنمكط"),
                    withBackspace("ذءؤرىةوزظد"),
                    bottomLetters(context, true),
            };
        }
        return new KiboKeyboardView.Key[][] {
                numbers,
                rowChars(shifted ? "QWERTYUIOP" : "qwertyuiop"),
                rowChars(shifted ? "ASDFGHJKL" : "asdfghjkl"),
                withShift(shifted ? "ZXCVBNM" : "zxcvbnm"),
                bottomLetters(context, false),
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

    private static KiboKeyboardView.Key[][] rowsEmoji(Context context, boolean arabic) {
        KiboKeyboardView.Key[][] rows = new KiboKeyboardView.Key[5][];
        for (int r = 0; r < 4; r++) {
            rows[r] = new KiboKeyboardView.Key[8];
            for (int c = 0; c < 8; c++) {
                String glyph = EMOJI[r * 8 + c];
                rows[r][c] = new KiboKeyboardView.Key(glyph, glyph,
                        KiboKeyboardView.KIND_CHAR, 1f, false);
            }
        }
        rows[4] = new KiboKeyboardView.Key[] {
                new KiboKeyboardView.Key(lettersLabel(context, arabic), "",
                        KiboKeyboardView.KIND_LETTERS, 1.35f, true),
                new KiboKeyboardView.Key("", "", KiboKeyboardView.KIND_BACKSPACE, 1.35f, true),
                new KiboKeyboardView.Key(" ", " ", KiboKeyboardView.KIND_SPACE, 4.4f, false),
                new KiboKeyboardView.Key("", "\n", KiboKeyboardView.KIND_ENTER, 1.35f, true),
        };
        return rows;
    }

    static KiboKeyboardView.Key[][] rows(Context context, int page, boolean arabic,
            boolean shifted) {
        int state = (page << 2) | (arabic ? 2 : 0) | (shifted ? 1 : 0);
        if (cachedRows != null && cachedState == state) {
            return cachedRows;
        }
        if (page == PAGE_SYMBOLS_1) {
            cachedRows = rowsSymbols(context, arabic, PAGE_SYMBOLS_1);
        } else if (page == PAGE_SYMBOLS_2) {
            cachedRows = rowsSymbols(context, arabic, PAGE_SYMBOLS_2);
        } else if (page == PAGE_EMOJI) {
            cachedRows = rowsEmoji(context, arabic);
        } else {
            cachedRows = rowsLetters(context, arabic, shifted);
        }
        cachedState = state;
        return cachedRows;
    }
}

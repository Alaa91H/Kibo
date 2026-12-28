package io.github.alaa91h.kibo;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.MotionEvent;
import android.view.View;

import java.util.ArrayList;
import java.util.List;

/**
 * Self-contained on-screen keyboard view for the Kibo input method.
 * Draws every key with Canvas so it has no AndroidX or layout dependency.
 */
public final class KiboKeyboardView extends View {

    public interface Listener {
        void onKey(Key key);
    }

    public static final int KIND_CHAR = 0;
    public static final int KIND_SHIFT = 1;
    public static final int KIND_BACKSPACE = 2;
    public static final int KIND_ENTER = 3;
    public static final int KIND_SPACE = 4;
    public static final int KIND_LANGUAGE = 5;
    public static final int KIND_SYMBOLS = 6;

    public static final class Key {
        public final String label;
        public final String code;
        public final int kind;
        public final float weight;
        public final boolean accent;

        Key(String label, String code, int kind, float weight, boolean accent) {
            this.label = label;
            this.code = code;
            this.kind = kind;
            this.weight = weight;
            this.accent = accent;
        }
    }

    private static final Key[][] ROWS_LATIN_LOWER = {
        rowChars("qwertyuiop"),
        rowChars("asdfghjkl"),
        rowWithShift("zxcvbnm"),
        bottomRow(false),
    };
    private static final Key[][] ROWS_LATIN_UPPER = {
        rowChars("QWERTYUIOP"),
        rowChars("ASDFGHJKL"),
        rowWithShift("ZXCVBNM"),
        bottomRow(false),
    };
    private static final Key[][] ROWS_ARABIC_LOWER = {
        rowChars("ضصثقفغعهخحج"),
        rowChars("شسيبلاتنمك"),
        rowWithShift("ئءؤرلاىةوزظ"),
        bottomRow(false),
    };
    private static final Key[][] ROWS_ARABIC_UPPER = {
        rowChars("ضصثقفغعهخحج"),
        rowChars("شسيبلاتنمك"),
        rowWithShift("إأآةىؤئءوزظ"),
        bottomRow(false),
    };
    private static final Key[][] ROWS_NUMBERS = {
        rowChars("1234567890"),
        rowChars("-/:;()$&\"'"),
        rowChars("@.,?!"),
        bottomRow(true),
    };
    private static final Key[][] ROWS_SYMBOLS = {
        rowChars("[]{}#%^*+="),
        rowChars("_\\|~<>€£¥•"),
        rowChars(".,?!'\"`"),
        bottomRow(true),
    };

    private static final int ROWS = 4;
    private static final float GAP = 3f;

    private final Paint bgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint keyPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint accentPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private Listener listener;
    private boolean shifted;
    private boolean arabic;
    private boolean symbols;
    private Key pressed;
    private int pressedRow = -1;
    private int pressedCol = -1;

    public KiboKeyboardView(Context context) {
        super(context);
        bgPaint.setColor(Color.rgb(24, 26, 32));
        keyPaint.setColor(Color.rgb(52, 56, 68));
        accentPaint.setColor(Color.rgb(31, 111, 235));
        textPaint.setColor(Color.WHITE);
        textPaint.setTextAlign(Paint.Align.CENTER);
        setFocusable(false);
    }

    public void setListener(Listener listener) {
        this.listener = listener;
    }

    public void setArabic(boolean arabic) {
        this.arabic = arabic;
        this.symbols = false;
        invalidate();
    }

    public boolean isArabic() {
        return arabic;
    }

    public void setShifted(boolean shifted) {
        this.shifted = shifted;
        invalidate();
    }

    public boolean isShifted() {
        return shifted;
    }

    public void setSymbols(boolean symbols) {
        this.symbols = symbols;
        invalidate();
    }

    public boolean isSymbols() {
        return symbols;
    }

    private static Key charKey(String text) {
        return new Key(text, text, KIND_CHAR, 1f, false);
    }

    private static Key[] rowChars(String letters) {
        List<Key> keys = new ArrayList<>();
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        return keys.toArray(new Key[0]);
    }

    private static Key[] rowWithShift(String letters) {
        List<Key> keys = new ArrayList<>();
        keys.add(new Key("⇧", "", KIND_SHIFT, 1.5f, true));
        for (int i = 0; i < letters.length(); i++) {
            keys.add(charKey(String.valueOf(letters.charAt(i))));
        }
        keys.add(new Key("⌫", "", KIND_BACKSPACE, 1.5f, true));
        return keys.toArray(new Key[0]);
    }

    private static Key[] bottomRow(boolean symbolsMode) {
        List<Key> keys = new ArrayList<>();
        keys.add(new Key(symbolsMode ? "abc" : "?123", "", KIND_SYMBOLS, 1.5f, true));
        keys.add(new Key("ع/EN", "", KIND_LANGUAGE, 1.5f, true));
        keys.add(new Key("space", " ", KIND_SPACE, 4f, false));
        keys.add(new Key("⏎", "\n", KIND_ENTER, 1.5f, true));
        return keys.toArray(new Key[0]);
    }

    private Key[][] activeRows() {
        if (symbols) {
            return ROWS_NUMBERS;
        }
        if (arabic) {
            return shifted ? ROWS_ARABIC_UPPER : ROWS_ARABIC_LOWER;
        }
        return shifted ? ROWS_LATIN_UPPER : ROWS_LATIN_LOWER;
    }

    private float rowWidth(Key[][] layout, int row) {
        float total = 0f;
        for (Key key : layout[row]) {
            total += key.weight;
        }
        return total;
    }

    private float keyLeft(Key[][] layout, int row, int col) {
        float width = getWidth() - GAP * 2;
        float unit = width / rowWidth(layout, row);
        float x = GAP;
        for (int i = 0; i < col; i++) {
            x += layout[row][i].weight * unit;
        }
        return x;
    }

    private RectF keyRect(Key[][] layout, int row, int col, RectF out) {
        float height = (getHeight() - GAP * (ROWS + 1)) / ROWS;
        float top = GAP + row * (height + GAP);
        float unit = (getWidth() - GAP * 2) / rowWidth(layout, row);
        float left = keyLeft(layout, row, col);
        float right = left + layout[row][col].weight * unit - GAP;
        out.set(left, top, Math.max(left + 1f, right), top + height);
        return out;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        canvas.drawRect(0, 0, getWidth(), getHeight(), bgPaint);
        Key[][] layout = activeRows();
        float density = getResources().getDisplayMetrics().density;
        float radius = 7f * density;
        RectF bounds = new RectF();
        for (int r = 0; r < ROWS; r++) {
            for (int c = 0; c < layout[r].length; c++) {
                Key key = layout[r][c];
                keyRect(layout, r, c, bounds);
                boolean active = r == pressedRow && c == pressedCol;
                Paint fill = (key.accent || active) ? accentPaint : keyPaint;
                canvas.drawRoundRect(bounds, radius, radius, fill);
                float textSize = bounds.height() * (key.label.length() > 1 ? 0.25f : 0.38f);
                textPaint.setTextSize(textSize);
                float centerY = bounds.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f;
                canvas.drawText(key.label, bounds.centerX(), centerY, textPaint);
            }
        }
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        int width = MeasureSpec.getSize(widthMeasureSpec);
        int height = (int) (getResources().getDisplayMetrics().density * 232f);
        setMeasuredDimension(width, resolveSize(height, heightMeasureSpec));
    }

    private void hitTest(Key[][] layout, float x, float y, int[] result) {
        RectF bounds = new RectF();
        for (int r = 0; r < ROWS; r++) {
            for (int c = 0; c < layout[r].length; c++) {
                keyRect(layout, r, c, bounds);
                if (bounds.contains(x, y)) {
                    result[0] = r;
                    result[1] = c;
                    return;
                }
            }
        }
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        Key[][] layout = activeRows();
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_CANCEL) {
            pressed = null;
            pressedRow = -1;
            pressedCol = -1;
            invalidate();
            return true;
        }
        if (action != MotionEvent.ACTION_DOWN && action != MotionEvent.ACTION_MOVE
                && action != MotionEvent.ACTION_UP) {
            return super.onTouchEvent(event);
        }
        int[] hit = {-1, -1};
        hitTest(layout, event.getX(), event.getY(), hit);
        if (action == MotionEvent.ACTION_DOWN) {
            pressedRow = hit[0];
            pressedCol = hit[1];
            pressed = hit[0] >= 0 ? layout[hit[0]][hit[1]] : null;
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_UP) {
            Key original = pressed;
            Key release = hit[0] >= 0 ? layout[hit[0]][hit[1]] : null;
            pressed = null;
            pressedRow = -1;
            pressedCol = -1;
            invalidate();
            if (original != null && release == original) {
                if (listener != null) {
                    listener.onKey(original);
                }
                performClick();
            }
            return true;
        }
        return true;
    }

    @Override
    public boolean performClick() {
        return super.performClick();
    }
}

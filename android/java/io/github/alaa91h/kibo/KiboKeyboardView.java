package io.github.alaa91h.kibo;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.os.Build;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;

/**
 * Gboard-style on-screen keyboard for Kibo, drawn entirely with Canvas.
 * Rows are in visual left-to-right order; hit testing uses the same rects.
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
    public static final int KIND_LETTERS = 7;
    public static final int KIND_SYMBOLS_SECOND = 8;
    public static final int KIND_SYMBOLS_FIRST = 9;
    public static final int KIND_SYMBOLS_TOGGLE = 10;
    public static final int KIND_TOOL_GRID = 11;
    public static final int KIND_TOOL_CLIP = 12;
    public static final int KIND_TOOL_CURSOR = 13;
    public static final int KIND_TOOL_TRANSLATE = 14;
    public static final int KIND_TOOL_EMOJI = 15;
    public static final int KIND_TOOL_SETTINGS = 16;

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

    private static final int PAGE_LETTERS = 0;
    private static final int PAGE_SYMBOLS_1 = 1;
    private static final int PAGE_SYMBOLS_2 = 2;
    private static final int PAGE_EMOJI = 3;
    private static final float GAP_DP = 3f;
    private static final float TOOLBAR_DP = 42f;
    private static final float KEY_HEIGHT_DP = 304f;
    static final int[] TOOL_ICONS = {
            KiboIcons.GRID, KiboIcons.CLIPBOARD, KiboIcons.CURSOR,
            KiboIcons.TRANSLATE, KiboIcons.EMOJI, KiboIcons.SETTINGS
    };

    static final int COLOR_BG = Color.rgb(0, 0, 0);
    static final int COLOR_KEY = Color.rgb(30, 30, 34);
    static final int COLOR_KEY_PRESSED = Color.rgb(58, 58, 66);
    static final int COLOR_ACCENT = Color.rgb(61, 90, 99);
    static final int COLOR_ACCENT_PRESSED = Color.rgb(93, 130, 142);
    static final int COLOR_TEXT = Color.rgb(242, 242, 242);
    private static final int COLOR_SELECTED = Color.rgb(154, 217, 247);
    private static final int COLOR_POPUP = Color.rgb(21, 21, 23);

    private final Paint bgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint keyPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint pressedKeyPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint accentPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint pressedAccentPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint highlightPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint popupPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint selectedPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint iconPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private Listener listener;
    private boolean shifted;
    private boolean arabic;
    private int page = PAGE_LETTERS;
    private Key pressed;
    private int pressedRow = -1;
    private int pressedCol = -1;
    private int pressedTool = -1;
    private int insetLeft;
    private int insetTop;
    private int insetRight;
    private int insetBottom;
    private boolean popupActive;
    private int popupSelected = -1;
    private final RectF popupRect = new RectF();
    private float popupCell;
    private Key popupSource;
    private final RectF toolbarRect = new RectF();

    private final Runnable popupRunnable = new Runnable() {
        @Override
        public void run() {
            Key key = pressed;
            if (key == null || !(key.code.equals(",") || key.code.equals("،") || key.code.equals("."))) {
                return;
            }
            popupActive = true;
            popupSelected = -1;
            popupSource = key;
            float density = getResources().getDisplayMetrics().density;
            popupCell = KiboPopup.cell(getWidth(), density);
            KiboPopup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
                    toolbarHeight(), density, popupCell);
            invalidate();
        }
    };

    public KiboKeyboardView(Context context) {
        super(context);
        bgPaint.setColor(COLOR_BG);
        keyPaint.setColor(COLOR_KEY);
        pressedKeyPaint.setColor(COLOR_KEY_PRESSED);
        accentPaint.setColor(COLOR_ACCENT);
        pressedAccentPaint.setColor(COLOR_ACCENT_PRESSED);
        highlightPaint.setColor(COLOR_KEY);
        popupPaint.setColor(COLOR_POPUP);
        selectedPaint.setColor(COLOR_SELECTED);
        textPaint.setColor(COLOR_TEXT);
        textPaint.setTextAlign(Paint.Align.CENTER);
        textPaint.setSubpixelText(true);
        iconPaint.setColor(COLOR_TEXT);
        setFocusable(false);
        setClickable(true);
        setBackgroundColor(COLOR_BG);
        setContentDescription(context.getString(R.string.ime_name));
        setOnApplyWindowInsetsListener(new OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    int[] bars = Api30Insets.bars(insets);
                    insetLeft = bars[0];
                    insetTop = bars[1];
                    insetRight = bars[2];
                    insetBottom = bars[3];
                } else {
                    insetLeft = insets.getSystemWindowInsetLeft();
                    insetTop = insets.getSystemWindowInsetTop();
                    insetRight = insets.getSystemWindowInsetRight();
                    insetBottom = insets.getSystemWindowInsetBottom();
                }
                invalidate();
                return insets;
            }
        });
    }

    @android.annotation.TargetApi(Build.VERSION_CODES.R)
    private static final class Api30Insets {
        static int[] bars(WindowInsets insets) {
            android.graphics.Insets bars = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            return new int[] {bars.left, bars.top, bars.right, bars.bottom};
        }
    }

    public void setListener(Listener listener) {
        this.listener = listener;
    }

    public void setArabic(boolean arabic) {
        this.arabic = arabic;
        this.page = PAGE_LETTERS;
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
        this.page = symbols ? PAGE_SYMBOLS_1 : PAGE_LETTERS;
        invalidate();
    }

    public boolean isSymbols() {
        return page == PAGE_SYMBOLS_1 || page == PAGE_SYMBOLS_2;
    }

    public void cycleSymbols() {
        if (page == PAGE_LETTERS) {
            page = PAGE_SYMBOLS_1;
        } else if (page == PAGE_SYMBOLS_1) {
            page = PAGE_SYMBOLS_2;
        } else {
            page = PAGE_LETTERS;
        }
        invalidate();
    }

    private Key[][] activeRows() {
        return KiboLayouts.rows(getContext(), page, arabic, shifted);
    }

    private float gap() {
        return GAP_DP * getResources().getDisplayMetrics().density;
    }

    private float toolbarHeight() {
        return TOOLBAR_DP * getResources().getDisplayMetrics().density;
    }

    private float rowWidth(Key[][] layout, int row) {
        float total = 0f;
        for (Key key : layout[row]) {
            total += key.weight;
        }
        return Math.max(1f, total);
    }

    private RectF keyRect(Key[][] layout, int row, int col, RectF out) {
        float g = gap();
        int rows = layout.length;
        float width = Math.max(1f, getWidth() - insetLeft - insetRight - g * 2f);
        float unit = width / rowWidth(layout, row);
        float left = insetLeft + g;
        for (int i = 0; i < col; i++) {
            left += layout[row][i].weight * unit;
        }
        float topArea = insetTop + toolbarHeight();
        float available = Math.max(1f, getHeight() - topArea - insetBottom - g * (rows + 1));
        float height = available / rows;
        float top = topArea + g + row * (height + g);
        float right = left + layout[row][col].weight * unit - g;
        out.set(left, top, Math.max(left + 1f, right), top + height);
        return out;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (getWidth() <= 0 || getHeight() <= 0) {
            return;
        }
        canvas.drawRect(0, 0, getWidth(), getHeight(), bgPaint);
        KiboRenderer.drawToolbar(canvas, iconPaint, highlightPaint, toolbarRect, pressedTool,
                insetLeft, insetTop, insetRight, getWidth(),
                getResources().getDisplayMetrics().density, arabic);
        Key[][] layout = activeRows();
        RectF bounds = new RectF();
        for (int r = 0; r < layout.length; r++) {
            boolean bottom = r == layout.length - 1;
            for (int c = 0; c < layout[r].length; c++) {
                Key key = layout[r][c];
                keyRect(layout, r, c, bounds);
                boolean active = r == pressedRow && c == pressedCol;
                boolean pill = bottom && (c == 0 || c == layout[r].length - 1);
                if (key.kind == KIND_TOOL_GRID || key.kind == KIND_TOOL_CLIP
                        || key.kind == KIND_TOOL_CURSOR || key.kind == KIND_TOOL_TRANSLATE
                        || key.kind == KIND_TOOL_EMOJI || key.kind == KIND_TOOL_SETTINGS) {
                    continue;
                }
                KiboRenderer.drawKey(canvas, keyPaint, pressedKeyPaint, accentPaint,
                        pressedAccentPaint, textPaint, iconPaint, key, bounds, active, pill,
                        getResources().getDisplayMetrics().density);
            }
        }
        if (popupActive) {
            float density = getResources().getDisplayMetrics().density;
            popupCell = KiboPopup.cell(getWidth(), density);
            KiboPopup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
                    toolbarHeight(), density, popupCell);
            KiboPopup.draw(canvas, textPaint, selectedPaint, popupPaint, popupRect,
                    popupCell, popupSelected, density);
        }
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        float density = getResources().getDisplayMetrics().density;
        int width = MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED
                ? (int) (density * 360f) : MeasureSpec.getSize(widthMeasureSpec);
        int desiredHeight = (int) (density * KEY_HEIGHT_DP);
        int heightMode = MeasureSpec.getMode(heightMeasureSpec);
        int height = heightMode == MeasureSpec.EXACTLY ? MeasureSpec.getSize(heightMeasureSpec)
                : heightMode == MeasureSpec.AT_MOST
                        ? Math.min(desiredHeight, MeasureSpec.getSize(heightMeasureSpec))
                        : desiredHeight;
        setMeasuredDimension(Math.max(1, width), Math.max(1, height));
    }

    private void hitTest(Key[][] layout, float x, float y, int[] result) {
        RectF bounds = new RectF();
        for (int r = 0; r < layout.length; r++) {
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

    private int toolbarHit(float x, float y) {
        if (!toolbarRect.contains(x, y) || toolbarRect.width() <= 0f) {
            return -1;
        }
        int index = (int) ((x - toolbarRect.left) / (toolbarRect.width() / TOOL_ICONS.length));
        if (index < 0 || index >= TOOL_ICONS.length) {
            return -1;
        }
        return arabic ? TOOL_ICONS.length - 1 - index : index;
    }

    private void activate(Key key) {
        if (key.kind == KIND_LETTERS) {
            page = PAGE_LETTERS;
            invalidate();
            return;
        }
        if (key.kind == KIND_SYMBOLS) {
            page = page == PAGE_LETTERS ? PAGE_SYMBOLS_1 : PAGE_LETTERS;
            invalidate();
            return;
        }
        if (key.kind == KIND_SYMBOLS_SECOND) {
            page = PAGE_SYMBOLS_2;
            invalidate();
            return;
        }
        if (key.kind == KIND_SYMBOLS_FIRST) {
            page = PAGE_SYMBOLS_1;
            invalidate();
            return;
        }
        if (key.kind == KIND_SYMBOLS_TOGGLE) {
            page = page == PAGE_SYMBOLS_1 ? PAGE_SYMBOLS_2 : PAGE_SYMBOLS_1;
            invalidate();
            return;
        }
        if (listener != null) {
            listener.onKey(key);
        }
    }

    private void activateTool(int tool) {
        if (tool == 0) {
            page = page == PAGE_LETTERS ? PAGE_SYMBOLS_1 : PAGE_LETTERS;
            invalidate();
            return;
        }
        if (tool == 4) {
            page = page == PAGE_EMOJI ? PAGE_LETTERS : PAGE_EMOJI;
            invalidate();
            return;
        }
        if (tool == 1 && listener != null) {
            listener.onKey(new Key("", "", KIND_TOOL_CLIP, 1f, false));
        } else if (tool == 2 && listener != null) {
            listener.onKey(new Key("", "", KIND_TOOL_CURSOR, 1f, false));
        } else if (tool == 3 && listener != null) {
            listener.onKey(new Key("", "", KIND_TOOL_TRANSLATE, 1f, false));
        } else if (tool == 5 && listener != null) {
            listener.onKey(new Key("", "", KIND_TOOL_SETTINGS, 1f, false));
        }
    }

    private void clearTouch() {
        removeCallbacks(popupRunnable);
        pressed = null;
        popupSource = null;
        pressedRow = -1;
        pressedCol = -1;
        pressedTool = -1;
        popupActive = false;
        popupSelected = -1;
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        Key[][] layout = activeRows();
        int action = event.getActionMasked();
        float x = event.getX();
        float y = event.getY();
        if (action == MotionEvent.ACTION_CANCEL) {
            clearTouch();
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_DOWN) {
            int tool = toolbarHit(x, y);
            if (tool >= 0) {
                clearTouch();
                pressedTool = tool;
                invalidate();
                return true;
            }
            int[] hit = {-1, -1};
            hitTest(layout, x, y, hit);
            clearTouch();
            if (hit[0] >= 0) {
                pressedRow = hit[0];
                pressedCol = hit[1];
                pressed = layout[hit[0]][hit[1]];
                if (pressed.kind == KIND_CHAR && (pressed.code.equals(",")
                        || pressed.code.equals("،") || pressed.code.equals("."))) {
                    postDelayed(popupRunnable, 420);
                }
            }
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_MOVE) {
            if (popupActive) {
                float density = getResources().getDisplayMetrics().density;
                popupSelected = KiboPopup.hit(x, y, popupRect, popupCell, density);
                invalidate();
            }
            return true;
        }
        if (action == MotionEvent.ACTION_UP) {
            if (pressedTool >= 0) {
                int tool = pressedTool;
                int releaseTool = toolbarHit(x, y);
                clearTouch();
                invalidate();
                if (releaseTool == tool) {
                    activateTool(tool);
                    performClick();
                }
                return true;
            }
            Key original = pressed;
            int downRow = pressedRow;
            int downCol = pressedCol;
            boolean wasPopup = popupActive;
            int selected = popupSelected;
            Key source = popupSource;
            removeCallbacks(popupRunnable);
            pressed = null;
            pressedRow = -1;
            pressedCol = -1;
            popupActive = false;
            popupSelected = -1;
            popupSource = null;
            invalidate();
            if (wasPopup) {
                String symbol = selected >= 0 ? KiboPopup.SYMBOLS[selected]
                        : (source != null ? source.code : ",");
                if (listener != null) {
                    listener.onKey(new Key(symbol, symbol, KIND_CHAR, 1f, false));
                }
                performClick();
                return true;
            }
            if (original != null) {
                int[] hit = {-1, -1};
                hitTest(layout, x, y, hit);
                if (hit[0] == downRow && hit[1] == downCol) {
                    activate(original);
                    performClick();
                }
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

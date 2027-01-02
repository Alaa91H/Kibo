package io.github.alaa91h.kibo;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.media.AudioManager;
import android.os.Build;
import android.provider.Settings;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.WindowInsets;

import java.util.ArrayList;
import java.util.List;

/**
 * Gboard-style on-screen keyboard for Kibo, drawn entirely with Canvas.
 * Rows are in visual left-to-right order; hit testing uses the same rects.
 * Panel pages (menu grid, clipboard, text editing, emoji, kaomoji and search)
 * follow the same dark theme and use a top-left X button to return to the
 * letter keyboard.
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
    public static final int KIND_EMOJI_PICK = 17;
    public static final int KIND_CLIP_PASTE = 18;
    public static final int KIND_EDIT_LEFT = 19;
    public static final int KIND_EDIT_RIGHT = 20;
    public static final int KIND_EDIT_UP = 21;
    public static final int KIND_EDIT_DOWN = 22;
    public static final int KIND_EDIT_SELECT = 23;
    public static final int KIND_EDIT_SELECT_ALL = 24;
    public static final int KIND_EDIT_COPY = 25;
    public static final int KIND_EDIT_PASTE = 26;
    public static final int KIND_EDIT_HOME = 27;
    public static final int KIND_EDIT_END = 28;
    public static final int KIND_CLIP_EDIT = 29;
    public static final int KIND_KAOMOJI_PICK = 30;
    public static final int KIND_SHIFT_CONSUMED = 31;

    public static final int INPUT_MODE_TEXT = KiboInputModes.MODE_TEXT;
    public static final int INPUT_MODE_EMAIL = KiboInputModes.MODE_EMAIL;
    public static final int INPUT_MODE_URL = KiboInputModes.MODE_URL;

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
    private static final int PAGE_MENU = 3;
    private static final int PAGE_CLIPBOARD = 4;
    private static final int PAGE_EDIT = 5;
    private static final int PAGE_EMOJI = 6;
    private static final int PAGE_EMOJI_SEARCH = 7;
    private static final int PAGE_CLIP_EDIT = 8;

    private static final int HIT_CLOSE_PAGE = 1;
    private static final int HIT_MENU_CARD = 2;
    private static final int HIT_CLIP_HEADER_CLOSE = 3;
    private static final int HIT_CLIP_PAUSE = 4;
    private static final int HIT_CLIP_ITEM = 5;
    private static final int HIT_CLIP_MENU_PASTE = 6;
    private static final int HIT_CLIP_MENU_PIN = 7;
    private static final int HIT_CLIP_MENU_EDIT = 8;
    private static final int HIT_CLIP_MENU_DELETE = 9;
    private static final int HIT_CLIP_EDIT_CANCEL = 10;
    private static final int HIT_CLIP_EDIT_SAVE = 11;
    private static final int HIT_EDIT_ACTION = 12;
    private static final int HIT_EMOJI_CLOSE = 13;
    private static final int HIT_EMOJI_SEARCH_OPEN = 14;
    private static final int HIT_EMOJI_TAB = 15;
    private static final int HIT_EMOJI_GROUP = 16;
    private static final int HIT_EMOJI_ITEM = 17;
    private static final int HIT_KAOMOJI_CATEGORY = 18;
    private static final int HIT_KAOMOJI_ITEM = 19;
    private static final int HIT_EMOJI_LETTERS = 20;
    private static final int HIT_EMOJI_BACKSPACE = 21;

    private static final float GAP_DP = 3f;
    private static final float TOOLBAR_DP = 42f;
    private static final float HEADER_DP = 46f;
    private static final float TEXTBAR_DP = 46f;
    private static final float KEY_HEIGHT_DP = 304f;
    private static final float SEARCH_HEIGHT_DP = 356f;
    private static final float PANEL_HEIGHT_DP = 368f;
    private static final float CLIP_EDIT_HEIGHT_DP = 392f;
    private static final float SEARCH_RESULTS_DP = 100f;

    private static final class Hit {
        final int action;
        final String text;
        final long id;
        final int index;
        final RectF rect = new RectF();

        Hit(int action, String text, long id, int index) {
            this.action = action;
            this.text = text;
            this.id = id;
            this.index = index;
        }
    }

    private static final class ClipCard {
        final KiboClipboardStore.Entry entry;
        final List<String> lines;
        final RectF rect = new RectF();

        ClipCard(KiboClipboardStore.Entry entry, List<String> lines) {
            this.entry = entry;
            this.lines = lines;
        }
    }

    private static final class ClipSection {
        final String label;
        final float y;

        ClipSection(String label, float y) {
            this.label = label;
            this.y = y;
        }
    }

    private final KiboRenderer renderer = new KiboRenderer();
    private final Paint popupTextPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint popupSelectedPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint popupCardPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF toolbarRect = new RectF();
    private final RectF popupRect = new RectF();
    private final RectF chipsRegionRect = new RectF();
    private final RectF tmpRect = new RectF();
    private final List<Hit> hits = new ArrayList<>();
    private final List<ClipCard> clipCards = new ArrayList<>();
    private final List<ClipSection> clipSections = new ArrayList<>();
    private final StringBuilder emojiQuery = new StringBuilder();
    private final StringBuilder clipEditBuffer = new StringBuilder();

    private Listener listener;
    private boolean shifted;
    private boolean capsLocked;
    private boolean arabic;
    private int inputMode = INPUT_MODE_TEXT;
    private int page = PAGE_LETTERS;
    private int emojiTab = 3;
    private int emojiGroup;
    private int kaomojiCategory;
    private boolean editSymbols;
    private boolean searchSymbols;
    private boolean editSelectMode;
    private boolean dragging;
    private boolean chipTouching;
    private float scrollY;
    private float maxScroll;
    private float chipScrollX;
    private float maxChipScroll;
    private float downX;
    private float downY;
    private float scrollStart;
    private float chipScrollStart;
    private Key pressed;
    private int pressedRow = -1;
    private int pressedCol = -1;
    private int pressedTool = -1;
    private int pressedPointerId = -1;
    private int pressedToolPointerId = -1;
    private int popupPointerId = -1;
    private boolean backspaceRepeating;
    private int insetLeft;
    private int insetTop;
    private int insetRight;
    private int insetBottom;
    private boolean popupActive;
    private int popupSelected = -1;
    private float popupCell;
    private Key popupSource;
    private long clipEditId = -1L;
    private long clipMenuId = -1L;
    private long clipPressId = -1L;
    private boolean clipLongPressFired;
    private boolean clipEmpty;
    private float clipContentHeight;
    private KiboClipboardStore clipboardStore;
    private KiboEmojiData emojiData;

    private final Runnable popupRunnable = new Runnable() {
        @Override
        public void run() {
            Key key = pressed;
            if (key == null || !(key.code.equals(",") || key.code.equals("،")
                    || key.code.equals("."))) {
                return;
            }
            popupActive = true;
            popupPointerId = pressedPointerId;
            popupSelected = -1;
            popupSource = key;
            float density = density();
            popupCell = KiboPopup.cell(getWidth(), density);
            KiboPopup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
                    toolbarHeight(), density, popupCell);
            invalidate();
        }
    };

    /** Repeats Backspace while it stays pressed (A-3). */
    private final Runnable backspaceRepeatRunnable = new Runnable() {
        @Override
        public void run() {
            Key key = pressed;
            if (key == null || key.kind != KIND_BACKSPACE) {
                return;
            }
            backspaceRepeating = true;
            activate(key);
            postDelayed(this, 70L);
        }
    };

    private final Runnable clipLongPressRunnable = new Runnable() {
        @Override
        public void run() {
            if (page == PAGE_CLIPBOARD && clipPressId >= 0 && pressed == null && !dragging) {
                clipMenuId = clipPressId;
                clipPressId = -1L;
                clipLongPressFired = true;
                invalidate();
            }
        }
    };

    public KiboKeyboardView(Context context) {
        super(context);
        clipboardStore = new KiboClipboardStore(context);
        clipboardStore.setOnChangeListener(new Runnable() {
            @Override
            public void run() {
                if (page == PAGE_CLIPBOARD || page == PAGE_CLIP_EDIT) {
                    invalidate();
                }
            }
        });
        popupTextPaint.setColor(KiboRenderer.COLOR_TEXT);
        popupTextPaint.setTextAlign(Paint.Align.CENTER);
        popupSelectedPaint.setColor(KiboRenderer.COLOR_LIGHT);
        popupCardPaint.setColor(KiboRenderer.COLOR_CARD);
        setFocusable(false);
        setClickable(true);
        setBackgroundColor(KiboRenderer.COLOR_BG);
        setContentDescription(context.getString(R.string.ime_name));
        setOnApplyWindowInsetsListener(new OnApplyWindowInsetsListener() {
            @SuppressWarnings("deprecation")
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

    public void setClipboardStore(KiboClipboardStore store) {
        if (store == null) {
            return;
        }
        clipboardStore = store;
        clipboardStore.setOnChangeListener(new Runnable() {
            @Override
            public void run() {
                if (page == PAGE_CLIPBOARD || page == PAGE_CLIP_EDIT) {
                    invalidate();
                }
            }
        });
    }

    private KiboEmojiData emojiData() {
        if (emojiData == null) {
            emojiData = KiboEmojiData.get(getContext());
        }
        return emojiData;
    }

    public void setArabic(boolean arabic) {
        this.arabic = arabic;
        invalidate();
    }

    public boolean isArabic() {
        return arabic;
    }

    /** Input-field punctuation mode: text, email (@ key) or URL (/ key). */
    public void setInputMode(int mode) {
        if (mode >= INPUT_MODE_TEXT && mode <= INPUT_MODE_URL) {
            inputMode = mode;
            invalidate();
        }
    }

    public void setShifted(boolean shifted) {
        this.shifted = shifted;
        invalidate();
    }

    public boolean isShifted() {
        return shifted;
    }

    public void setCapsLocked(boolean locked) {
        capsLocked = locked;
        invalidate();
    }

    public boolean isCapsLocked() {
        return capsLocked;
    }

    public boolean isEditSelectMode() {
        return editSelectMode;
    }

    public void setSymbols(boolean symbols) {
        page = symbols ? PAGE_SYMBOLS_1 : PAGE_LETTERS;
        scrollY = 0f;
        requestLayout();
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
        scrollY = 0f;
        requestLayout();
        invalidate();
    }

    public void resetForInput() {
        shifted = false;
        capsLocked = false;
        editSelectMode = false;
        editSymbols = false;
        searchSymbols = false;
        emojiTab = 3;
        emojiQuery.setLength(0);
        clipEditBuffer.setLength(0);
        clipEditId = -1L;
        closeToLetters();
    }

    public void closePanels() {
        if (page != PAGE_LETTERS) {
            closeToLetters();
        }
    }

    private float density() {
        return getResources().getDisplayMetrics().density;
    }

    private float gap() {
        return GAP_DP * density();
    }

    private float toolbarHeight() {
        return TOOLBAR_DP * density();
    }

    private float headerHeight() {
        return HEADER_DP * density();
    }

    private float textBarHeight() {
        return TEXTBAR_DP * density();
    }

    private float pageHeightDp() {
        if (page == PAGE_CLIP_EDIT) {
            return CLIP_EDIT_HEIGHT_DP;
        }
        if (page == PAGE_MENU || page == PAGE_CLIPBOARD || page == PAGE_EDIT || page == PAGE_EMOJI) {
            return PANEL_HEIGHT_DP;
        }
        if (page == PAGE_EMOJI_SEARCH) {
            return SEARCH_HEIGHT_DP;
        }
        return KEY_HEIGHT_DP;
    }

    private float keyAreaTop() {
        float d = density();
        if (page == PAGE_CLIP_EDIT) {
            return insetTop + headerHeight() + textBarHeight() + 2f * d;
        }
        if (page == PAGE_EMOJI_SEARCH) {
            return insetTop + toolbarHeight() + SEARCH_RESULTS_DP * d;
        }
        return insetTop + toolbarHeight();
    }

    private Key[][] keyRows() {
        switch (page) {
            case PAGE_LETTERS:
            case PAGE_SYMBOLS_1:
            case PAGE_SYMBOLS_2:
                return KiboLayouts.rows(getContext(), page, arabic, shifted, inputMode);
            case PAGE_EMOJI_SEARCH:
                return searchSymbols
                        ? KiboLayouts.searchSymbolRows(getContext(), arabic, inputMode)
                        : KiboLayouts.searchRows(getContext(), arabic, shifted, inputMode);
            case PAGE_CLIP_EDIT:
                return editSymbols
                        ? KiboLayouts.rows(getContext(), PAGE_SYMBOLS_1, arabic, false, inputMode)
                        : KiboLayouts.rows(getContext(), PAGE_LETTERS, arabic, shifted, inputMode);
            default:
                return null;
        }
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
        float topArea = keyAreaTop();
        float available = Math.max(1f, getHeight() - topArea - insetBottom - g * (rows + 1));
        float height = available / rows;
        float top = topArea + g + row * (height + g);
        float right = left + layout[row][col].weight * unit - g;
        out.set(left, top, Math.max(left + 1f, right), top + height);
        return out;
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        float density = density();
        int width = MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED
                ? (int) (density * 360f) : MeasureSpec.getSize(widthMeasureSpec);
        int desiredHeight = (int) (density * pageHeightDp());
        int heightMode = MeasureSpec.getMode(heightMeasureSpec);
        int height = heightMode == MeasureSpec.EXACTLY ? MeasureSpec.getSize(heightMeasureSpec)
                : heightMode == MeasureSpec.AT_MOST
                        ? Math.min(desiredHeight, MeasureSpec.getSize(heightMeasureSpec))
                        : desiredHeight;
        setMeasuredDimension(Math.max(1, width), Math.max(1, height));
    }

    private Hit addHit(int action, String text, long id, int index, RectF r) {
        Hit hit = new Hit(action, text, id, index);
        hit.rect.set(r);
        hits.add(hit);
        return hit;
    }

    private Hit addHit(int action, String text, long id, int index,
            float left, float top, float right, float bottom) {
        Hit hit = new Hit(action, text, id, index);
        hit.rect.set(left, top, right, bottom);
        hits.add(hit);
        return hit;
    }

    private void emit(int kind, String code) {
        if (listener != null) {
            listener.onKey(new Key(code, code, kind, 1f, false));
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (getWidth() <= 0 || getHeight() <= 0) {
            return;
        }
        hits.clear();
        renderer.drawKeyboardBackground(canvas, getWidth(), getHeight());
        switch (page) {
            case PAGE_MENU:
                drawMenuPage(canvas);
                break;
            case PAGE_CLIPBOARD:
                drawClipboardPage(canvas);
                break;
            case PAGE_EDIT:
                drawEditPage(canvas);
                break;
            case PAGE_EMOJI:
                drawEmojiPage(canvas);
                break;
            case PAGE_EMOJI_SEARCH:
                drawEmojiSearchPage(canvas);
                break;
            case PAGE_CLIP_EDIT:
                drawClipEditPage(canvas);
                break;
            default:
                drawToolbarPages(canvas);
                break;
        }
        if (popupActive) {
            float d = density();
            popupCell = KiboPopup.cell(getWidth(), d);
            KiboPopup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
                    toolbarHeight(), d, popupCell);
            KiboPopup.draw(canvas, popupTextPaint, popupSelectedPaint, popupCardPaint,
                    popupRect, popupCell, popupSelected, d);
        }
    }

    private void drawToolbarPages(Canvas c) {
        toolbarRect.set(insetLeft, insetTop, getWidth() - insetRight, insetTop + toolbarHeight());
        renderer.drawToolbar(c, toolbarRect, false, false);
        drawKeyRows(c);
    }

    private void drawKeyRows(Canvas c) {
        Key[][] layout = keyRows();
        if (layout == null) {
            return;
        }
        float d = density();
        RectF b = new RectF();
        for (int r = 0; r < layout.length; r++) {
            boolean bottom = r == layout.length - 1;
            for (int col = 0; col < layout[r].length; col++) {
                Key key = layout[r][col];
                if (key.kind == KIND_TOOL_GRID || key.kind == KIND_TOOL_CLIP
                        || key.kind == KIND_TOOL_CURSOR || key.kind == KIND_TOOL_TRANSLATE
                        || key.kind == KIND_TOOL_EMOJI || key.kind == KIND_TOOL_SETTINGS) {
                    continue;
                }
                keyRect(layout, r, col, b);
                boolean pill = bottom && (col == 0 || col == layout[r].length - 1);
                float radius = pill ? b.height() * 0.5f : 14f * d;
                boolean shiftOn = key.kind == KIND_SHIFT && (shifted || capsLocked);
                renderer.drawKey(c, b, key.label, key.kind, radius, 22f * d, shiftOn, shiftOn,
                        key.accent);
            }
        }
    }

    private void drawHeader(Canvas c, String title, int closeAction, String actionLabel) {
        float d = density();
        float h = headerHeight();
        float cy = insetTop + h / 2f;
        float radius = 15f * d;
        float closeCx = insetLeft + 10f * d + radius;
        renderer.drawIconButton(c, closeCx, cy, radius, KiboIcons.CLOSE,
                KiboRenderer.COLOR_ACCENT, KiboRenderer.COLOR_TEXT);
        addHit(closeAction, null, 0, -1, closeCx - radius * 1.5f, cy - radius * 1.5f,
                closeCx + radius * 1.5f, cy + radius * 1.5f);
        tmpRect.set(0f, insetTop, getWidth(), insetTop + h);
        float titleSize = 18f * d;
        renderer.drawText(c, title, getWidth() / 2f, renderer.centeredBaseline(tmpRect, titleSize),
                titleSize, KiboRenderer.COLOR_TEXT, Paint.Align.CENTER, true);
        if (actionLabel != null) {
            float size = 14f * d;
            float pillW = renderer.measureText(actionLabel, size, false) + 28f * d;
            float pillH = 30f * d;
            float right = getWidth() - insetRight - 10f * d;
            RectF pill = new RectF(right - pillW, cy - pillH / 2f, right, cy + pillH / 2f);
            renderer.drawRoundRect(c, pill, pillH / 2f, KiboRenderer.COLOR_ACCENT);
            renderer.drawText(c, actionLabel, pill.centerX(),
                    renderer.centeredBaseline(pill, size), size, KiboRenderer.COLOR_TEXT,
                    Paint.Align.CENTER, true);
            addHit(HIT_CLIP_EDIT_SAVE, null, 0, -1, pill);
        }
    }

    private void drawMenuPage(Canvas c) {
        float d = density();
        toolbarRect.set(insetLeft, insetTop, getWidth() - insetRight, insetTop + toolbarHeight());
        renderer.drawToolbar(c, toolbarRect, true, false);
        float left = insetLeft + 12f * d;
        float right = getWidth() - insetRight - 12f * d;
        float top = insetTop + toolbarHeight() + 8f * d;
        float bottom = getHeight() - insetBottom - 10f * d;
        float g = 10f * d;
        float cardW = (right - left - g) / 2f;
        float cardH = Math.min(74f * d, (bottom - top - 2f * g) / 3f);
        String[] labels = {
                KiboStrings.menuClipboard(arabic), KiboStrings.menuEdit(arabic),
                KiboStrings.menuEmoji(arabic), KiboStrings.menuTranslate(arabic),
                KiboStrings.menuLanguage(arabic), KiboStrings.menuSettings(arabic)
        };
        int[] icons = {
                KiboIcons.CLIPBOARD, KiboIcons.EDIT, KiboIcons.EMOJI,
                KiboIcons.TRANSLATE, KiboIcons.GLOBE, KiboIcons.SETTINGS
        };
        for (int i = 0; i < labels.length; i++) {
            int row = i / 2;
            int col = i % 2;
            boolean startCol = col == 0;
            boolean onRight = arabic == startCol;
            float x = onRight ? left + cardW + g : left;
            float y = top + row * (cardH + g);
            RectF card = new RectF(x, y, x + cardW, y + cardH);
            renderer.drawRoundRect(c, card, cardH / 2f, KiboRenderer.COLOR_CARD);
            float iconCx = arabic ? card.right - 30f * d : card.left + 30f * d;
            float iconCy = card.centerY();
            tmpRect.set(iconCx - 13f * d, iconCy - 13f * d, iconCx + 13f * d, iconCy + 13f * d);
            renderer.drawIcon(c, icons[i], tmpRect, KiboRenderer.COLOR_TEXT, KiboRenderer.COLOR_CARD);
            float tx = arabic ? iconCx - 22f * d : iconCx + 22f * d;
            Paint.Align align = arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            float size = renderer.fitText(labels[i], 16f * d, cardW - 100f * d);
            renderer.drawText(c, labels[i], tx, renderer.centeredBaseline(card, size), size,
                    KiboRenderer.COLOR_TEXT, align, false);
            float chevX = arabic ? card.left + 20f * d : card.right - 20f * d;
            tmpRect.set(chevX - 9f * d, iconCy - 9f * d, chevX + 9f * d, iconCy + 9f * d);
            renderer.drawIcon(c, arabic ? KiboIcons.CHEVRON_LEFT : KiboIcons.CHEVRON_RIGHT,
                    tmpRect, KiboRenderer.COLOR_MUTED, KiboRenderer.COLOR_CARD);
            addHit(HIT_MENU_CARD, null, 0, i, card);
        }
    }

    private void drawEditPage(Canvas c) {
        float d = density();
        drawHeader(c, KiboStrings.editTitle(arabic), HIT_CLOSE_PAGE, null);
        float left = insetLeft + 8f * d;
        float right = getWidth() - insetRight - 8f * d;
        float top = insetTop + headerHeight() + 6f * d;
        float bottom = getHeight() - insetBottom - 8f * d;
        float g = 7f * d;
        float colW = (right - left - 3f * g) / 4f;
        float bottomH = 54f * d;
        float topRegionBottom = bottom - bottomH - g;
        float topH = topRegionBottom - top;
        float rowH = (topH - 2f * g) / 3f;
        float radius = 18f * d;
        RectF leftR = new RectF(left, top, left + colW, topRegionBottom);
        float midX = left + colW + g;
        RectF upR = new RectF(midX, top, midX + colW, top + rowH);
        RectF selR = new RectF(midX, top + rowH + g, midX + colW, top + 2f * rowH + g);
        RectF downR = new RectF(midX, top + 2f * (rowH + g), midX + colW, topRegionBottom);
        float rightX = left + 2f * (colW + g);
        RectF rightR = new RectF(rightX, top, rightX + colW, topRegionBottom);
        float actX = left + 3f * (colW + g);
        RectF allR = new RectF(actX, top, actX + colW, top + rowH);
        RectF copyR = new RectF(actX, top + rowH + g, actX + colW, top + 2f * rowH + g);
        RectF pasteR = new RectF(actX, top + 2f * (rowH + g), actX + colW, topRegionBottom);
        float tallBox = Math.min(leftR.width(), leftR.height()) * 1.15f;
        float smallBox = Math.min(upR.width(), upR.height()) * 1.15f;
        renderer.drawSimpleKey(c, leftR, null, KiboIcons.CHEVRON_LEFT, false, editSelectMode,
                radius, 20f * d, tallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_LEFT, leftR);
        renderer.drawSimpleKey(c, upR, null, KiboIcons.CHEVRON_UP, false, editSelectMode,
                radius, 20f * d, smallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_UP, upR);
        renderer.drawSimpleKey(c, selR, KiboStrings.editSelect(arabic), -1, false, editSelectMode,
                radius, 17f * d, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_SELECT, selR);
        renderer.drawSimpleKey(c, downR, null, KiboIcons.CHEVRON_DOWN, false, editSelectMode,
                radius, 20f * d, smallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_DOWN, downR);
        renderer.drawSimpleKey(c, rightR, null, KiboIcons.CHEVRON_RIGHT, false, editSelectMode,
                radius, 20f * d, tallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_RIGHT, rightR);
        float actionText = 16f * d;
        renderer.drawSimpleKey(c, allR, KiboStrings.editSelectAll(arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_SELECT_ALL, allR);
        renderer.drawSimpleKey(c, copyR, KiboStrings.editCopy(arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_COPY, copyR);
        renderer.drawSimpleKey(c, pasteR, KiboStrings.editPaste(arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_PASTE, pasteR);
        float bottomTop = bottom - bottomH;
        float wideW = 2f * colW + g;
        RectF homeR = new RectF(left, bottomTop, left + wideW, bottom);
        RectF endR = new RectF(left + 2f * (colW + g), bottomTop, rightX + wideW, bottom);
        RectF bsR = new RectF(actX, bottomTop, right, bottom);
        float wideBox = Math.min(homeR.width(), homeR.height()) * 1.15f;
        renderer.drawSimpleKey(c, homeR, null, KiboIcons.HOME, false, false, radius, 20f * d,
                wideBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_HOME, homeR);
        renderer.drawSimpleKey(c, endR, null, KiboIcons.END, false, false, radius, 20f * d,
                wideBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_END, endR);
        renderer.drawSimpleKey(c, bsR, null, KiboIcons.BACKSPACE, true, false, radius, 20f * d,
                bsR.height() * 0.62f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_BACKSPACE, bsR);
    }

    private static float clamp(float value, float min, float max) {
        if (value < min) {
            return min;
        }
        if (value > max) {
            return max;
        }
        return value;
    }

    private KiboClipboardStore.Entry findEntry(long id) {
        if (clipboardStore == null) {
            return null;
        }
        for (KiboClipboardStore.Entry entry : clipboardStore.recent()) {
            if (entry.id == id) {
                return entry;
            }
        }
        for (KiboClipboardStore.Entry entry : clipboardStore.pinned()) {
            if (entry.id == id) {
                return entry;
            }
        }
        return null;
    }

    private void drawCenteredMessage(Canvas c, String title, String subtitle, RectF region) {
        float d = density();
        float cy = region.centerY();
        if (subtitle == null) {
            renderer.drawText(c, title, region.centerX(), cy, 15f * d,
                    KiboRenderer.COLOR_MUTED, Paint.Align.CENTER, false);
            return;
        }
        renderer.drawText(c, title, region.centerX(), cy - 6f * d, 16f * d,
                KiboRenderer.COLOR_MUTED, Paint.Align.CENTER, true);
        renderer.drawText(c, subtitle, region.centerX(), cy + 20f * d, 13f * d,
                KiboRenderer.COLOR_DIM, Paint.Align.CENTER, false);
    }

    private List<String> wrapText(String raw, float maxWidth, float sizePx, int maxLines) {
        List<String> lines = new ArrayList<>();
        String text = raw == null ? "" : raw.replace('\n', ' ').trim();
        if (text.isEmpty()) {
            lines.add("");
            return lines;
        }
        float[] measured = new float[1];
        int start = 0;
        while (start < text.length() && lines.size() < maxLines) {
            int count = renderer.breakText(text.substring(start), sizePx, maxWidth, measured);
            if (count <= 0) {
                count = 1;
            }
            String line = text.substring(start, start + count);
            start += count;
            if (lines.size() == maxLines - 1 && start < text.length()) {
                String ellipsis = "…";
                while (line.length() > 0
                        && renderer.measureText(line + ellipsis, sizePx, false) > maxWidth) {
                    line = line.substring(0, line.length() - 1);
                }
                line = line + ellipsis;
                start = text.length();
            }
            lines.add(line);
        }
        if (lines.isEmpty()) {
            lines.add("");
        }
        return lines;
    }

    private float addClipSection(List<KiboClipboardStore.Entry> list, String label, float y,
            float left, float right) {
        float d = density();
        clipSections.add(new ClipSection(label, y));
        y += 28f * d;
        float g = 8f * d;
        float padX = 12f * d;
        float padY = 11f * d;
        float textSize = 15f * d;
        float colW = (right - left - g) / 2f;
        float lineH = renderer.lineHeight(textSize);
        for (int i = 0; i < list.size(); i += 2) {
            KiboClipboardStore.Entry a = list.get(i);
            KiboClipboardStore.Entry b = i + 1 < list.size() ? list.get(i + 1) : null;
            List<String> la = wrapText(a.text, colW - 2f * padX, textSize, 4);
            List<String> lb = b != null ? wrapText(b.text, colW - 2f * padX, textSize, 4) : null;
            int maxLines = Math.max(la.size(), lb != null ? lb.size() : 0);
            float h = Math.max(56f * d, maxLines * lineH + 2f * padY);
            float ax = arabic ? left + colW + g : left;
            ClipCard ca = new ClipCard(a, la);
            ca.rect.set(ax, y, ax + colW, y + h);
            clipCards.add(ca);
            if (b != null) {
                float bx = arabic ? left : left + colW + g;
                ClipCard cb = new ClipCard(b, lb);
                cb.rect.set(bx, y, bx + colW, y + h);
                clipCards.add(cb);
            }
            y += h + g;
        }
        return y + 6f * d;
    }

    private void buildClipLayout(float left, float right) {
        clipCards.clear();
        clipSections.clear();
        clipEmpty = false;
        float d = density();
        float y = 0f;
        if (clipboardStore.isPaused()) {
            clipSections.add(new ClipSection(KiboStrings.clipboardPaused(arabic), y));
            y += 28f * d;
        }
        List<KiboClipboardStore.Entry> recent = clipboardStore.recent();
        List<KiboClipboardStore.Entry> pinned = clipboardStore.pinned();
        if (recent.isEmpty() && pinned.isEmpty()) {
            clipEmpty = true;
            clipContentHeight = 0f;
            return;
        }
        if (!recent.isEmpty()) {
            y = addClipSection(recent, KiboStrings.clipboardRecent(arabic), y, left, right);
        }
        if (!pinned.isEmpty()) {
            y = addClipSection(pinned, KiboStrings.clipboardPinned(arabic), y, left, right);
        }
        clipContentHeight = y;
    }

    private void drawClipboardHeader(Canvas c) {
        float d = density();
        drawHeader(c, KiboStrings.clipboardTitle(arabic), HIT_CLIP_HEADER_CLOSE, null);
        float radius = 15f * d;
        float cy = insetTop + headerHeight() / 2f;
        float cx = getWidth() - insetRight - 10f * d - radius;
        boolean paused = clipboardStore.isPaused();
        renderer.drawIconButton(c, cx, cy, radius,
                paused ? KiboIcons.TOGGLE_OFF : KiboIcons.TOGGLE_ON,
                paused ? KiboRenderer.COLOR_KEY : KiboRenderer.COLOR_ACCENT,
                paused ? KiboRenderer.COLOR_MUTED : KiboRenderer.COLOR_TEXT);
        addHit(HIT_CLIP_PAUSE, null, 0, -1, cx - radius * 1.5f, cy - radius * 1.5f,
                cx + radius * 1.5f, cy + radius * 1.5f);
    }

    private void drawClipboardPage(Canvas c) {
        float d = density();
        drawClipboardHeader(c);
        float regionLeft = insetLeft + 10f * d;
        float regionRight = getWidth() - insetRight - 10f * d;
        float regionTop = insetTop + headerHeight() + 4f * d;
        float regionBottom = getHeight() - insetBottom - 8f * d;
        RectF region = new RectF(regionLeft, regionTop, regionRight, regionBottom);
        buildClipLayout(insetLeft + 6f * d, getWidth() - insetRight - 6f * d);
        boolean menuOpen = clipMenuId >= 0 && findEntry(clipMenuId) != null;
        if (!menuOpen) {
            clipMenuId = -1L;
        }
        maxScroll = Math.max(0f, clipContentHeight - region.height());
        scrollY = clamp(scrollY, 0f, maxScroll);
        c.save();
        c.clipRect(region);
        if (clipEmpty) {
            drawCenteredMessage(c, KiboStrings.clipboardEmpty(arabic),
                    KiboStrings.clipboardEmptyHint(arabic), region);
        } else {
            float contentTop = region.top - scrollY;
            float textSize = 15f * d;
            float lineH = renderer.lineHeight(textSize);
            float padX = 12f * d;
            float padY = 11f * d;
            float headSize = 13f * d;
            Paint.Align headAlign = arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            float headX = arabic ? regionRight - 2f * d : regionLeft + 2f * d;
            for (ClipSection sec : clipSections) {
                float top = contentTop + sec.y;
                if (top + 26f * d > region.top && top < region.bottom) {
                    tmpRect.set(0f, top, getWidth(), top + 26f * d);
                    renderer.drawText(c, sec.label, headX,
                            renderer.centeredBaseline(tmpRect, headSize), headSize,
                            KiboRenderer.COLOR_MUTED, headAlign, false);
                }
            }
            float ascent = renderer.ascent(textSize);
            for (ClipCard card : clipCards) {
                tmpRect.set(card.rect);
                tmpRect.offset(0f, contentTop);
                if (tmpRect.bottom < region.top || tmpRect.top > region.bottom) {
                    continue;
                }
                renderer.drawRoundRect(c, tmpRect, 16f * d, KiboRenderer.COLOR_CARD);
                boolean rtlText = KiboStrings.containsArabic(card.entry.text);
                Paint.Align align = rtlText ? Paint.Align.RIGHT : Paint.Align.LEFT;
                float tx = rtlText ? tmpRect.right - padX : tmpRect.left + padX;
                for (int li = 0; li < card.lines.size(); li++) {
                    float lineTop = tmpRect.top + padY + li * lineH;
                    if (lineTop + lineH < region.top || lineTop > region.bottom) {
                        continue;
                    }
                    renderer.drawText(c, card.lines.get(li), tx, lineTop - ascent, textSize,
                            KiboRenderer.COLOR_TEXT, align, false);
                }
                if (!menuOpen) {
                    addHit(HIT_CLIP_ITEM, card.entry.text, card.entry.id, -1, tmpRect);
                }
            }
        }
        c.restore();
        if (menuOpen) {
            float contentTop = region.top - scrollY;
            RectF anchor = null;
            for (ClipCard card : clipCards) {
                if (card.entry.id == clipMenuId) {
                    anchor = new RectF(card.rect);
                    anchor.offset(0f, contentTop);
                    break;
                }
            }
            drawClipMenu(c, region, anchor);
        }
    }

    private void drawClipMenu(Canvas c, RectF region, RectF anchor) {
        float d = density();
        KiboClipboardStore.Entry entry = findEntry(clipMenuId);
        if (entry == null) {
            clipMenuId = -1L;
            return;
        }
        renderer.drawRoundRect(c, 0f, 0f, getWidth(), getHeight(), 0f, 0xB8000000);
        float menuW = 168f * d;
        float rowH = 46f * d;
        float pad = 6f * d;
        float menuH = 4f * rowH + 2f * pad;
        boolean placeRight = arabic || anchor == null || anchor.centerX() < getWidth() / 2f;
        float menuLeft = placeRight
                ? getWidth() - insetRight - 12f * d - menuW
                : insetLeft + 12f * d;
        float anchorTop = anchor != null ? anchor.top : region.top + 10f * d;
        float minTop = region.top + 6f * d;
        float menuTop = clamp(anchorTop, minTop,
                Math.max(minTop, region.bottom - menuH - 6f * d));
        RectF menu = new RectF(menuLeft, menuTop, menuLeft + menuW, menuTop + menuH);
        renderer.drawFrame(c, menu, 14f * d, KiboRenderer.COLOR_CARD,
                KiboRenderer.COLOR_BORDER, 1f * d);
        String[] labels = {
                KiboStrings.clipboardPaste(arabic),
                entry.pinned ? KiboStrings.clipboardUnpin(arabic) : KiboStrings.clipboardPin(arabic),
                KiboStrings.clipboardEdit(arabic),
                KiboStrings.clipboardDelete(arabic)
        };
        int[] icons = {KiboIcons.CLIPBOARD, KiboIcons.PIN, KiboIcons.EDIT, KiboIcons.TRASH};
        int[] actions = {HIT_CLIP_MENU_PASTE, HIT_CLIP_MENU_PIN, HIT_CLIP_MENU_EDIT,
                HIT_CLIP_MENU_DELETE};
        float textSize = 16f * d;
        for (int i = 0; i < 4; i++) {
            float rowTop = menu.top + pad + i * rowH;
            RectF row = new RectF(menu.left, rowTop, menu.right, rowTop + rowH);
            if (i > 0) {
                renderer.drawRoundRect(c, menu.left + 10f * d, rowTop, menu.right - 10f * d,
                        rowTop + 1f * d, 0f, KiboRenderer.COLOR_BORDER);
            }
            float iconCx = arabic ? row.right - 28f * d : row.left + 28f * d;
            tmpRect.set(iconCx - 11f * d, row.centerY() - 11f * d, iconCx + 11f * d,
                    row.centerY() + 11f * d);
            renderer.drawIcon(c, icons[i], tmpRect, KiboRenderer.COLOR_TEXT,
                    KiboRenderer.COLOR_CARD);
            float tx = arabic ? iconCx - 24f * d : iconCx + 24f * d;
            Paint.Align align = arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            renderer.drawText(c, labels[i], tx, renderer.centeredBaseline(row, textSize),
                    textSize, KiboRenderer.COLOR_TEXT, align, false);
            addHit(actions[i], null, entry.id, -1, row);
        }
    }

    private String tailFit(String text, float sizePx, float maxWidth) {
        String value = text;
        while (value.length() > 1 && renderer.measureText(value, sizePx, false) > maxWidth) {
            int cut = Character.offsetByCodePoints(value, 0, 1);
            value = value.substring(cut);
        }
        return value;
    }

    private void drawClipEditPage(Canvas c) {
        float d = density();
        drawHeader(c, KiboStrings.clipboardEdit(arabic), HIT_CLIP_EDIT_CANCEL,
                KiboStrings.clipboardSave(arabic));
        float barTop = insetTop + headerHeight() + 4f * d;
        float barBottom = barTop + textBarHeight() - 6f * d;
        RectF bar = new RectF(insetLeft + 12f * d, barTop, getWidth() - insetRight - 12f * d,
                barBottom);
        renderer.drawFrame(c, bar, 14f * d, KiboRenderer.COLOR_KEY,
                KiboRenderer.COLOR_BORDER, 1f * d);
        String text = clipEditBuffer.toString();
        float size = 16f * d;
        String shown = tailFit(text + "|", size, bar.width() - 28f * d);
        boolean rtl = KiboStrings.containsArabic(text) || (text.isEmpty() && arabic);
        Paint.Align align = rtl ? Paint.Align.RIGHT : Paint.Align.LEFT;
        float tx = rtl ? bar.right - 14f * d : bar.left + 14f * d;
        c.save();
        c.clipRect(bar);
        renderer.drawText(c, shown, tx, renderer.centeredBaseline(bar, size), size,
                KiboRenderer.COLOR_TEXT, align, false);
        c.restore();
        drawKeyRows(c);
    }

    private void drawEmojiTopBar(Canvas c, boolean searchPage) {
        float d = density();
        float h = toolbarHeight();
        float cy = insetTop + h / 2f;
        float radius = 15f * d;
        float closeCx = insetLeft + 10f * d + radius;
        renderer.drawIconButton(c, closeCx, cy, radius, KiboIcons.CLOSE,
                KiboRenderer.COLOR_ACCENT, KiboRenderer.COLOR_TEXT);
        addHit(HIT_EMOJI_CLOSE, null, 0, -1, closeCx - radius * 1.5f, cy - radius * 1.5f,
                closeCx + radius * 1.5f, cy + radius * 1.5f);
        float pillLeft = closeCx + radius + 8f * d;
        float pillRight = getWidth() - insetRight - 12f * d;
        RectF pill = new RectF(pillLeft, cy - 17f * d, pillRight, cy + 17f * d);
        renderer.drawRoundRect(c, pill, 17f * d, KiboRenderer.COLOR_CARD);
        float iconCx = arabic ? pill.right - 22f * d : pill.left + 22f * d;
        tmpRect.set(iconCx - 10f * d, cy - 10f * d, iconCx + 10f * d, cy + 10f * d);
        renderer.drawIcon(c, KiboIcons.SEARCH, tmpRect, KiboRenderer.COLOR_MUTED,
                KiboRenderer.COLOR_CARD);
        boolean hasQuery = searchPage && emojiQuery.length() > 0;
        String raw = hasQuery ? emojiQuery.toString() + "|"
                : KiboStrings.emojiSearchHint(arabic);
        float size = 15f * d;
        float textX;
        Paint.Align align;
        if (arabic) {
            align = Paint.Align.RIGHT;
            textX = iconCx - 18f * d;
        } else {
            align = Paint.Align.LEFT;
            textX = iconCx + 18f * d;
        }
        float maxText = arabic ? textX - pill.left - 10f * d : pill.right - textX - 10f * d;
        String shown = hasQuery ? tailFit(raw, size, maxText) : raw;
        c.save();
        c.clipRect(pill);
        renderer.drawText(c, shown, textX, renderer.centeredBaseline(pill, size), size,
                hasQuery ? KiboRenderer.COLOR_TEXT : KiboRenderer.COLOR_MUTED, align, false);
        c.restore();
        if (!searchPage) {
            addHit(HIT_EMOJI_SEARCH_OPEN, null, 0, -1, pill);
        }
    }

    private void drawEmojiBottomBar(Canvas c, float top) {
        float d = density();
        float bottom = top + 46f * d;
        float left = insetLeft + 8f * d;
        float right = getWidth() - insetRight - 8f * d;
        float g = 5f * d;
        float[] weights = {1.15f, 1.40f, 1.40f, 1.10f, 0.95f, 0.85f};
        float total = 0f;
        for (float w : weights) {
            total += w;
        }
        float unit = (right - left - g * (weights.length - 1)) / total;
        float x = left;
        for (int i = 0; i < weights.length; i++) {
            float w = weights[i] * unit;
            RectF r = new RectF(x, top + 3f * d, x + w, bottom - 3f * d);
            float radius = r.height() * 0.5f;
            switch (i) {
                case 0:
                    renderer.drawSimpleKey(c, r, KiboStrings.emojiLetters(arabic), -1, false,
                            false, radius, 15f * d, 0f);
                    addHit(HIT_EMOJI_LETTERS, null, 0, -1, r);
                    break;
                case 1:
                    renderer.drawSimpleKey(c, r, ":-)", -1, false, emojiTab == 0,
                            radius, 17f * d, 0f);
                    addHit(HIT_EMOJI_TAB, null, 0, 0, r);
                    break;
                case 2:
                    renderer.drawRoundRect(c, r, radius, KiboRenderer.COLOR_KEY);
                    renderer.drawText(c, KiboStrings.emojiSticker(arabic), r.centerX(),
                            renderer.centeredBaseline(r, 12f * d), 12f * d,
                            KiboRenderer.COLOR_DIM, Paint.Align.CENTER, false);
                    break;
                case 3:
                    renderer.drawRoundRect(c, r, radius, KiboRenderer.COLOR_KEY);
                    renderer.drawText(c, "GIF", r.centerX(),
                            renderer.centeredBaseline(r, 13f * d), 13f * d,
                            KiboRenderer.COLOR_DIM, Paint.Align.CENTER, true);
                    break;
                case 4:
                    renderer.drawSimpleKey(c, r, null, KiboIcons.EMOJI, false, emojiTab == 3,
                            radius, 18f * d, r.height() * 0.62f);
                    addHit(HIT_EMOJI_TAB, null, 0, 3, r);
                    break;
                default:
                    renderer.drawSimpleKey(c, r, null, KiboIcons.BACKSPACE, false, false,
                            radius, 18f * d, r.height() * 0.66f);
                    addHit(HIT_EMOJI_BACKSPACE, null, 0, -1, r);
                    break;
            }
            x += w + g;
        }
    }

    private void drawEmojiPage(Canvas c) {
        float d = density();
        drawEmojiTopBar(c, false);
        float contentTop = insetTop + toolbarHeight() + 4f * d;
        float barTop = getHeight() - insetBottom - 46f * d;
        float contentBottom = barTop - 4f * d;
        float regionLeft = insetLeft + 4f * d;
        float regionRight = getWidth() - insetRight - 4f * d;
        if (emojiTab == 0) {
            drawKaomojiContent(c, contentTop, contentBottom, regionLeft, regionRight);
        } else if (emojiTab == 3) {
            drawEmojiContent(c, contentTop, contentBottom, regionLeft, regionRight);
        } else {
            maxScroll = 0f;
            scrollY = 0f;
            chipsRegionRect.setEmpty();
            RectF region = new RectF(regionLeft, contentTop, regionRight, contentBottom);
            drawCenteredMessage(c, emojiTab == 2 ? "GIF" : KiboStrings.emojiSticker(arabic),
                    null, region);
        }
        drawEmojiBottomBar(c, barTop);
    }

    private void drawEmojiCells(Canvas c, List<KiboEmojiData.Emoji> list, int to,
            RectF grid, float startY, float colW, float cellH, float glyphSize) {
        float d = density();
        int cols = 8;
        for (int i = 0; i < to && i < list.size(); i++) {
            int row = i / cols;
            int col = i % cols;
            float cellLeft = grid.left + col * colW;
            float cellTop = startY + row * cellH;
            if (cellTop + cellH < grid.top || cellTop > grid.bottom) {
                continue;
            }
            KiboEmojiData.Emoji emoji = list.get(i);
            tmpRect.set(cellLeft, cellTop, cellLeft + colW, cellTop + cellH);
            renderer.drawText(c, emoji.glyph, tmpRect.centerX(),
                    renderer.centeredBaseline(tmpRect, glyphSize), glyphSize,
                    KiboRenderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_EMOJI_ITEM, emoji.glyph, 0, -1, cellLeft + 1f * d, cellTop + 1f * d,
                    cellLeft + colW - 1f * d, cellTop + cellH - 1f * d);
        }
    }

    private void drawEmojiContent(Canvas c, float contentTop, float contentBottom,
            float regionLeft, float regionRight) {
        float d = density();
        List<KiboEmojiData.Group> groups = emojiData().groups();
        if (groups.isEmpty()) {
            maxScroll = 0f;
            scrollY = 0f;
            RectF full = new RectF(regionLeft, contentTop, regionRight, contentBottom);
            drawCenteredMessage(c, KiboStrings.emojiEmpty(arabic), null, full);
            return;
        }
        if (emojiGroup < 0 || emojiGroup >= groups.size()) {
            emojiGroup = 0;
        }
        float catH = 36f * d;
        float left = regionLeft + 8f * d;
        float right = regionRight - 8f * d;
        int groupCount = groups.size();
        float slot = (right - left) / groupCount;
        float iconSize = 21f * d;
        for (int i = 0; i < groupCount; i++) {
            float cx = left + slot * (i + 0.5f);
            float cy = contentTop + catH / 2f;
            float radius = 15f * d;
            if (i == emojiGroup) {
                renderer.drawCircle(c, cx, cy, radius, KiboRenderer.COLOR_ACCENT);
            }
            tmpRect.set(cx - 12f * d, cy - 12f * d, cx + 12f * d, cy + 12f * d);
            renderer.drawText(c, groups.get(i).icon, cx,
                    renderer.centeredBaseline(tmpRect, iconSize), iconSize,
                    KiboRenderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_EMOJI_GROUP, null, 0, i, cx - radius * 1.25f, cy - radius * 1.15f,
                    cx + radius * 1.25f, cy + radius * 1.15f);
        }
        float gridTop = contentTop + catH + 2f * d;
        RectF grid = new RectF(regionLeft, gridTop, regionRight, contentBottom);
        int cols = 8;
        float colW = grid.width() / cols;
        float cellH = Math.min(colW, 44f * d);
        float glyphSize = Math.min(colW, cellH) * 0.70f;
        float headH = 26f * d;
        KiboEmojiData.Group group = groups.get(emojiGroup);
        List<KiboEmojiData.Emoji> recents = emojiData().recentEmojis();
        int recentRows = recents.isEmpty() ? 0
                : Math.min(2, (recents.size() + cols - 1) / cols);
        int recentShown = Math.min(recents.size(), recentRows * cols);
        int groupRows = (group.emojis.size() + cols - 1) / cols;
        float total = 0f;
        if (!recents.isEmpty()) {
            total += headH + recentRows * cellH;
        }
        total += headH + groupRows * cellH + 6f * d;
        maxScroll = Math.max(0f, total - grid.height());
        scrollY = clamp(scrollY, 0f, maxScroll);
        c.save();
        c.clipRect(grid);
        float y = grid.top - scrollY;
        float headSize = 13f * d;
        Paint.Align headAlign = arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
        float headX = arabic ? grid.right - 8f * d : grid.left + 8f * d;
        if (!recents.isEmpty()) {
            if (y + headH > grid.top && y < grid.bottom) {
                tmpRect.set(grid.left, y, grid.right, y + headH);
                renderer.drawText(c, KiboStrings.emojiRecent(arabic), headX,
                        renderer.centeredBaseline(tmpRect, headSize), headSize,
                        KiboRenderer.COLOR_MUTED, headAlign, false);
            }
            y += headH;
            drawEmojiCells(c, recents, recentShown, grid, y, colW, cellH, glyphSize);
            y += recentRows * cellH;
        }
        if (y + headH > grid.top && y < grid.bottom) {
            tmpRect.set(grid.left, y, grid.right, y + headH);
            String name = arabic ? KiboStrings.groupName(true, group.id)
                    : KiboStrings.englishGroupName(group.id);
            renderer.drawText(c, name, headX, renderer.centeredBaseline(tmpRect, headSize),
                    headSize, KiboRenderer.COLOR_MUTED, headAlign, false);
        }
        y += headH;
        drawEmojiCells(c, group.emojis, group.emojis.size(), grid, y, colW, cellH, glyphSize);
        c.restore();
    }

    private void drawKaomojiContent(Canvas c, float contentTop, float contentBottom,
            float regionLeft, float regionRight) {
        float d = density();
        List<KiboEmojiData.KaomojiCategory> cats = emojiData().kaomojiCategories();
        if (cats.isEmpty()) {
            maxScroll = 0f;
            scrollY = 0f;
            chipsRegionRect.setEmpty();
            drawCenteredMessage(c, KiboStrings.emojiEmpty(arabic), null,
                    new RectF(regionLeft, contentTop, regionRight, contentBottom));
            return;
        }
        if (kaomojiCategory < 0 || kaomojiCategory >= cats.size()) {
            kaomojiCategory = 0;
        }
        float chipsH = 38f * d;
        chipsRegionRect.set(regionLeft, contentTop, regionRight, contentTop + chipsH);
        float pad = 12f * d;
        float chipText = 14f * d;
        float chipH = 32f * d;
        float cy = contentTop + chipsH / 2f;
        float[] chipW = new float[cats.size()];
        float totalW = 16f * d;
        for (int i = 0; i < cats.size(); i++) {
            String label = KiboStrings.kaomojiCategory(arabic, cats.get(i).id);
            chipW[i] = renderer.measureText(label, chipText, false) + 2f * pad;
            totalW += chipW[i] + 8f * d;
        }
        maxChipScroll = Math.max(0f, totalW - chipsRegionRect.width());
        chipScrollX = clamp(chipScrollX, 0f, maxChipScroll);
        c.save();
        c.clipRect(chipsRegionRect);
        float x = chipsRegionRect.left + 8f * d - chipScrollX;
        for (int i = 0; i < cats.size(); i++) {
            String label = KiboStrings.kaomojiCategory(arabic, cats.get(i).id);
            RectF chip = new RectF(x, cy - chipH / 2f, x + chipW[i], cy + chipH / 2f);
            boolean active = i == kaomojiCategory;
            renderer.drawRoundRect(c, chip, chipH / 2f,
                    active ? KiboRenderer.COLOR_LIGHT : KiboRenderer.COLOR_KEY);
            renderer.drawText(c, label, chip.centerX(),
                    renderer.centeredBaseline(chip, chipText), chipText,
                    active ? KiboRenderer.COLOR_DARK_TEXT : KiboRenderer.COLOR_TEXT,
                    Paint.Align.CENTER, false);
            if (chip.right > chipsRegionRect.left && chip.left < chipsRegionRect.right) {
                addHit(HIT_KAOMOJI_CATEGORY, null, 0, i, chip);
            }
            x += chipW[i] + 8f * d;
        }
        c.restore();
        float gridTop = contentTop + chipsH + 2f * d;
        RectF grid = new RectF(regionLeft, gridTop, regionRight, contentBottom);
        KiboEmojiData.KaomojiCategory cat = cats.get(kaomojiCategory);
        float headH = 24f * d;
        int cols = 4;
        float colW = grid.width() / cols;
        float rowH = 54f * d;
        float itemSize = 17f * d;
        int rows = (cat.items.size() + cols - 1) / cols;
        float total = headH + rows * rowH + 8f * d;
        maxScroll = Math.max(0f, total - grid.height());
        scrollY = clamp(scrollY, 0f, maxScroll);
        c.save();
        c.clipRect(grid);
        float y = grid.top - scrollY;
        float headSize = 13f * d;
        if (y + headH > grid.top && y < grid.bottom) {
            tmpRect.set(grid.left, y, grid.right, y + headH);
            String name = KiboStrings.kaomojiCategory(arabic, cat.id);
            renderer.drawText(c, name,
                    arabic ? grid.right - 8f * d : grid.left + 8f * d,
                    renderer.centeredBaseline(tmpRect, headSize), headSize,
                    KiboRenderer.COLOR_MUTED,
                    arabic ? Paint.Align.RIGHT : Paint.Align.LEFT, false);
        }
        y += headH;
        for (int i = 0; i < cat.items.size(); i++) {
            int row = i / cols;
            int col = i % cols;
            float cellLeft = grid.left + col * colW;
            float cellTop = y + row * rowH;
            if (cellTop + rowH < grid.top || cellTop > grid.bottom) {
                continue;
            }
            KiboEmojiData.Kaomoji item = cat.items.get(i);
            tmpRect.set(cellLeft, cellTop, cellLeft + colW, cellTop + rowH);
            float size = renderer.fitText(item.text, itemSize, colW - 8f * d);
            renderer.drawText(c, item.text, tmpRect.centerX(),
                    renderer.centeredBaseline(tmpRect, size), size,
                    KiboRenderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_KAOMOJI_ITEM, item.text, 0, -1, tmpRect);
        }
        c.restore();
    }

    private void drawEmojiSearchPage(Canvas c) {
        float d = density();
        drawEmojiTopBar(c, true);
        float regionLeft = insetLeft + 10f * d;
        float regionRight = getWidth() - insetRight - 10f * d;
        float regionTop = insetTop + toolbarHeight() + 2f * d;
        float regionBottom = keyAreaTop() - 2f * d;
        RectF region = new RectF(regionLeft, regionTop, regionRight, regionBottom);
        c.save();
        c.clipRect(region);
        String query = emojiQuery.toString();
        if (query.isEmpty()) {
            maxScroll = 0f;
            scrollY = 0f;
            drawCenteredMessage(c, KiboStrings.emojiSearchType(arabic), null, region);
        } else {
            List<KiboEmojiData.Emoji> results = emojiData().search(query, arabic);
            if (results.isEmpty()) {
                maxScroll = 0f;
                scrollY = 0f;
                drawCenteredMessage(c, KiboStrings.emojiSearchEmpty(arabic), null, region);
            } else {
                int cols = 8;
                float colW = region.width() / cols;
                float cellH = Math.min(colW, 44f * d);
                float glyphSize = Math.min(colW, cellH) * 0.70f;
                int rows = (results.size() + cols - 1) / cols;
                float total = rows * cellH + 6f * d;
                maxScroll = Math.max(0f, total - region.height());
                scrollY = clamp(scrollY, 0f, maxScroll);
                drawEmojiCells(c, results, results.size(), region, region.top - scrollY,
                        colW, cellH, glyphSize);
            }
        }
        c.restore();
        drawKeyRows(c);
    }

    private Hit hitAt(float x, float y) {
        for (int i = hits.size() - 1; i >= 0; i--) {
            Hit h = hits.get(i);
            if (h.rect.contains(x, y)) {
                return h;
            }
        }
        return null;
    }

    private int toolbarHit(float x, float y) {
        if (!toolbarRect.contains(x, y) || toolbarRect.width() <= 0f) {
            return -1;
        }
        int index = (int) ((x - toolbarRect.left) / (toolbarRect.width() / 6f));
        if (index < 0 || index >= 6) {
            return -1;
        }
        return index;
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

    private void closeToLetters() {
        page = PAGE_LETTERS;
        scrollY = 0f;
        chipScrollX = 0f;
        editSymbols = false;
        searchSymbols = false;
        editSelectMode = false;
        emojiQuery.setLength(0);
        clipMenuId = -1L;
        clipPressId = -1L;
        removeCallbacks(clipLongPressRunnable);
        clearTouch();
        invalidate();
        requestLayout();
    }

    private void openPage(int target) {
        page = target;
        scrollY = 0f;
        chipScrollX = 0f;
        maxScroll = 0f;
        clipMenuId = -1L;
        clipPressId = -1L;
        editSymbols = false;
        searchSymbols = false;
        if (target == PAGE_EDIT) {
            editSelectMode = false;
        }
        if (target == PAGE_EMOJI) {
            emojiQuery.setLength(0);
        }
        removeCallbacks(clipLongPressRunnable);
        clearTouch();
        invalidate();
        requestLayout();
    }

    private void openEmojiSearch() {
        page = PAGE_EMOJI_SEARCH;
        emojiQuery.setLength(0);
        searchSymbols = false;
        scrollY = 0f;
        maxScroll = 0f;
        clearTouch();
        invalidate();
        requestLayout();
    }

    private void activateTool(int tool) {
        switch (tool) {
            case 0:
                if (page == PAGE_MENU) {
                    closeToLetters();
                } else {
                    openPage(PAGE_MENU);
                }
                break;
            case 1:
                openPage(PAGE_CLIPBOARD);
                break;
            case 2:
                openPage(PAGE_EDIT);
                break;
            case 3:
                emit(KIND_TOOL_TRANSLATE, "");
                break;
            case 4:
                openPage(PAGE_EMOJI);
                break;
            case 5:
                emit(KIND_TOOL_SETTINGS, "");
                break;
            default:
                break;
        }
    }

    private void activate(Key key) {
        if ((page == PAGE_CLIP_EDIT || page == PAGE_EMOJI_SEARCH) && handleLocalKey(key)) {
            return;
        }
        switch (key.kind) {
            case KIND_LETTERS:
                page = PAGE_LETTERS;
                scrollY = 0f;
                requestLayout();
                invalidate();
                return;
            case KIND_SYMBOLS:
                page = page == PAGE_LETTERS ? PAGE_SYMBOLS_1 : PAGE_LETTERS;
                scrollY = 0f;
                requestLayout();
                invalidate();
                return;
            case KIND_SYMBOLS_SECOND:
                page = PAGE_SYMBOLS_2;
                scrollY = 0f;
                requestLayout();
                invalidate();
                return;
            case KIND_SYMBOLS_FIRST:
                page = PAGE_SYMBOLS_1;
                scrollY = 0f;
                requestLayout();
                invalidate();
                return;
            case KIND_SYMBOLS_TOGGLE:
                page = page == PAGE_SYMBOLS_1 ? PAGE_SYMBOLS_2 : PAGE_SYMBOLS_1;
                scrollY = 0f;
                requestLayout();
                invalidate();
                return;
            default:
                break;
        }
        if (listener != null) {
            listener.onKey(key);
        }
    }

    private boolean handleLocalKey(Key key) {
        switch (key.kind) {
            case KIND_CHAR:
                appendLocal(key.code);
                consumeOneShot();
                return true;
            case KIND_SPACE:
                appendLocal(" ");
                consumeOneShot();
                return true;
            case KIND_BACKSPACE:
                deleteLocalLast();
                return true;
            case KIND_ENTER:
                if (page == PAGE_CLIP_EDIT) {
                    saveClipEdit();
                } else {
                    pickSearchFirst();
                }
                return true;
            case KIND_SYMBOLS:
            case KIND_SYMBOLS_TOGGLE:
                setLocalSymbols(!(page == PAGE_CLIP_EDIT ? editSymbols : searchSymbols));
                return true;
            case KIND_LETTERS:
                setLocalSymbols(false);
                return true;
            case KIND_SYMBOLS_SECOND:
            case KIND_SYMBOLS_FIRST:
                setLocalSymbols(true);
                return true;
            default:
                return false;
        }
    }

    private void setLocalSymbols(boolean symbols) {
        if (page == PAGE_CLIP_EDIT) {
            editSymbols = symbols;
        } else {
            searchSymbols = symbols;
        }
        invalidate();
    }

    private void appendLocal(String text) {
        if (text == null || text.isEmpty()) {
            return;
        }
        if (page == PAGE_CLIP_EDIT) {
            if (clipEditBuffer.length() + text.length() <= 4000) {
                clipEditBuffer.append(text);
            }
        } else {
            if (emojiQuery.length() + text.length() <= 80) {
                emojiQuery.append(text);
            }
            scrollY = 0f;
        }
        invalidate();
    }

    private void deleteLocalLast() {
        StringBuilder target = page == PAGE_CLIP_EDIT ? clipEditBuffer : emojiQuery;
        if (target.length() == 0) {
            return;
        }
        int start = Character.offsetByCodePoints(target, target.length(), -1);
        target.delete(start, target.length());
        if (page == PAGE_EMOJI_SEARCH) {
            scrollY = 0f;
        }
        invalidate();
    }

    private void consumeOneShot() {
        if (shifted && !capsLocked) {
            shifted = false;
            emit(KIND_SHIFT_CONSUMED, "");
        }
    }

    private void saveClipEdit() {
        String text = clipEditBuffer.toString().trim();
        if (!text.isEmpty() && clipEditId >= 0) {
            clipboardStore.update(clipEditId, text);
        }
        clipEditBuffer.setLength(0);
        clipEditId = -1L;
        openPage(PAGE_CLIPBOARD);
    }

    private void cancelClipEdit() {
        clipEditBuffer.setLength(0);
        clipEditId = -1L;
        openPage(PAGE_CLIPBOARD);
    }

    private void startClipEdit(long id) {
        KiboClipboardStore.Entry entry = findEntry(id);
        if (entry == null) {
            return;
        }
        clipMenuId = -1L;
        clipEditId = id;
        clipEditBuffer.setLength(0);
        clipEditBuffer.append(entry.text);
        editSymbols = false;
        page = PAGE_CLIP_EDIT;
        scrollY = 0f;
        clearTouch();
        invalidate();
        requestLayout();
    }

    private void pickEmoji(String glyph) {
        if (glyph == null || glyph.isEmpty()) {
            return;
        }
        emojiData().addRecentEmoji(glyph);
        emit(KIND_EMOJI_PICK, glyph);
        if (page == PAGE_EMOJI_SEARCH) {
            emojiQuery.setLength(0);
            searchSymbols = false;
            scrollY = 0f;
            page = PAGE_EMOJI;
            clearTouch();
            invalidate();
            requestLayout();
        } else {
            invalidate();
        }
    }

    private void pickSearchFirst() {
        if (emojiQuery.length() == 0) {
            return;
        }
        List<KiboEmojiData.Emoji> results = emojiData().search(emojiQuery.toString(), arabic);
        if (!results.isEmpty()) {
            pickEmoji(results.get(0).glyph);
        }
    }

    private void handleMenuCard(int index) {
        switch (index) {
            case 0:
                openPage(PAGE_CLIPBOARD);
                break;
            case 1:
                openPage(PAGE_EDIT);
                break;
            case 2:
                openPage(PAGE_EMOJI);
                break;
            case 3:
                emit(KIND_TOOL_TRANSLATE, "");
                break;
            case 4:
                emit(KIND_LANGUAGE, "");
                closeToLetters();
                break;
            case 5:
                emit(KIND_TOOL_SETTINGS, "");
                break;
            default:
                break;
        }
    }

    private void togglePinned(long id) {
        KiboClipboardStore.Entry entry = findEntry(id);
        if (entry != null) {
            clipboardStore.togglePinned(entry);
        }
    }

    private void deleteEntry(long id) {
        KiboClipboardStore.Entry entry = findEntry(id);
        if (entry != null) {
            clipboardStore.delete(entry);
        }
    }

    private void handleHit(Hit h) {
        switch (h.action) {
            case HIT_CLOSE_PAGE:
                closeToLetters();
                break;
            case HIT_MENU_CARD:
                handleMenuCard(h.index);
                break;
            case HIT_CLIP_HEADER_CLOSE:
                closeToLetters();
                break;
            case HIT_CLIP_PAUSE:
                clipboardStore.setPaused(!clipboardStore.isPaused());
                invalidate();
                break;
            case HIT_CLIP_ITEM:
                emit(KIND_CLIP_PASTE, h.text);
                break;
            case HIT_CLIP_MENU_PASTE: {
                KiboClipboardStore.Entry entry = findEntry(h.id);
                clipMenuId = -1L;
                if (entry != null) {
                    emit(KIND_CLIP_PASTE, entry.text);
                }
                invalidate();
                break;
            }
            case HIT_CLIP_MENU_PIN:
                togglePinned(h.id);
                clipMenuId = -1L;
                invalidate();
                break;
            case HIT_CLIP_MENU_EDIT:
                startClipEdit(h.id);
                break;
            case HIT_CLIP_MENU_DELETE:
                deleteEntry(h.id);
                clipMenuId = -1L;
                invalidate();
                break;
            case HIT_CLIP_EDIT_CANCEL:
                cancelClipEdit();
                break;
            case HIT_CLIP_EDIT_SAVE:
                saveClipEdit();
                break;
            case HIT_EDIT_ACTION:
                if (h.index == KIND_EDIT_SELECT) {
                    editSelectMode = !editSelectMode;
                    invalidate();
                } else {
                    emit(h.index, "");
                }
                break;
            case HIT_EMOJI_CLOSE:
                closeToLetters();
                break;
            case HIT_EMOJI_SEARCH_OPEN:
                openEmojiSearch();
                break;
            case HIT_EMOJI_TAB:
                if (emojiTab != h.index) {
                    emojiTab = h.index;
                    scrollY = 0f;
                    chipScrollX = 0f;
                    maxScroll = 0f;
                    invalidate();
                }
                break;
            case HIT_EMOJI_GROUP:
                emojiGroup = h.index;
                scrollY = 0f;
                invalidate();
                break;
            case HIT_EMOJI_ITEM:
                pickEmoji(h.text);
                break;
            case HIT_KAOMOJI_CATEGORY:
                kaomojiCategory = h.index;
                scrollY = 0f;
                invalidate();
                break;
            case HIT_KAOMOJI_ITEM:
                emit(KIND_KAOMOJI_PICK, h.text);
                break;
            case HIT_EMOJI_LETTERS:
                closeToLetters();
                break;
            case HIT_EMOJI_BACKSPACE:
                emit(KIND_BACKSPACE, "");
                break;
            default:
                break;
        }
    }

    private void clearTouch() {
        removeCallbacks(popupRunnable);
        removeCallbacks(backspaceRepeatRunnable);
        backspaceRepeating = false;
        pressed = null;
        popupSource = null;
        pressedRow = -1;
        pressedCol = -1;
        pressedTool = -1;
        pressedPointerId = -1;
        pressedToolPointerId = -1;
        popupPointerId = -1;
        popupActive = false;
        popupSelected = -1;
    }

    private void playKeyFeedback() {
        try {
            if (Settings.System.getInt(getContext().getContentResolver(),
                    Settings.System.SOUND_EFFECTS_ENABLED, 1) != 0) {
                AudioManager audio = (AudioManager) getContext()
                        .getSystemService(Context.AUDIO_SERVICE);
                if (audio != null) {
                    audio.playSoundEffect(AudioManager.FX_KEY_CLICK);
                }
            }
        } catch (Throwable ignored) {
            // Sound feedback is best-effort and must never break typing.
        }
        try {
            performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
        } catch (Throwable ignored) {
            // Haptics follow the system setting and are best-effort too.
        }
    }

    private void startBackspaceRepeatIfNeeded() {
        removeCallbacks(backspaceRepeatRunnable);
        backspaceRepeating = false;
        if (pressed != null && pressed.kind == KIND_BACKSPACE) {
            postDelayed(backspaceRepeatRunnable, 420L);
        }
    }

    private void pressKeyAt(float x, float y) {
        Key[][] layout = keyRows();
        if (layout == null) {
            return;
        }
        int[] hit = {-1, -1};
        hitTest(layout, x, y, hit);
        if (hit[0] >= 0) {
            pressedRow = hit[0];
            pressedCol = hit[1];
            pressed = layout[hit[0]][hit[1]];
            if (pressed.kind == KIND_CHAR && (pressed.code.equals(",")
                    || pressed.code.equals("،") || pressed.code.equals("."))) {
                postDelayed(popupRunnable, 420L);
            }
            if (pressed.kind == KIND_BACKSPACE) {
                startBackspaceRepeatIfNeeded();
            }
        }
    }

    private boolean isKeyInputPage() {
        return page == PAGE_LETTERS || page == PAGE_SYMBOLS_1 || page == PAGE_SYMBOLS_2
                || page == PAGE_EMOJI_SEARCH || page == PAGE_CLIP_EDIT;
    }

    /** Commit the pending key right away (used when another finger lands). */
    private void commitPressedKey() {
        Key original = pressed;
        if (original == null) {
            return;
        }
        clearTouch();
        activate(original);
        invalidate();
    }

    private void finishPressedKey(float x, float y) {
        if (pressed == null) {
            return;
        }
        Key original = pressed;
        int downRow = pressedRow;
        int downCol = pressedCol;
        boolean repeated = backspaceRepeating;
        clearTouch();
        invalidate();
        if (repeated) {
            return;
        }
        Key[][] layout = keyRows();
        if (layout != null) {
            int[] hit = {-1, -1};
            hitTest(layout, x, y, hit);
            if (hit[0] == downRow && hit[1] == downCol) {
                activate(original);
                performClick();
            }
        }
    }

    private void finishPressedTool(float x, float y) {
        if (pressedTool < 0) {
            return;
        }
        int tool = pressedTool;
        int releaseTool = toolbarHit(x, y);
        clearTouch();
        invalidate();
        if (releaseTool == tool) {
            activateTool(tool);
            performClick();
        }
    }

    private void finishPopup(float x, float y) {
        Key original = popupSource;
        int selected = KiboPopup.hit(x, y, popupRect, popupCell, density());
        clearTouch();
        invalidate();
        String symbol = selected >= 0 ? KiboPopup.SYMBOLS[selected]
                : (original != null ? original.code : ",");
        activate(new Key(symbol, symbol, KIND_CHAR, 1f, false));
        performClick();
    }

    private boolean canScrollPage() {
        if (page == PAGE_CLIPBOARD) {
            return true;
        }
        if (page == PAGE_EMOJI) {
            return emojiTab == 3 || emojiTab == 0;
        }
        return page == PAGE_EMOJI_SEARCH;
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        float x = event.getX();
        float y = event.getY();
        if (action == MotionEvent.ACTION_CANCEL) {
            removeCallbacks(clipLongPressRunnable);
            clipPressId = -1L;
            clipLongPressFired = false;
            clearTouch();
            dragging = false;
            chipTouching = false;
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_DOWN) {
            removeCallbacks(clipLongPressRunnable);
            clipPressId = -1L;
            clipLongPressFired = false;
            clearTouch();
            dragging = false;
            chipTouching = false;
            downX = x;
            downY = y;
            scrollStart = scrollY;
            chipScrollStart = chipScrollX;
            int pointerId = event.getPointerId(0);
            if (isKeyInputPage()) {
                boolean rowsPage = page == PAGE_LETTERS || page == PAGE_SYMBOLS_1
                        || page == PAGE_SYMBOLS_2;
                int tool = rowsPage ? toolbarHit(x, y) : -1;
                if (tool >= 0) {
                    pressedTool = tool;
                    pressedToolPointerId = pointerId;
                    invalidate();
                    return true;
                }
                if (rowsPage || y >= keyAreaTop()) {
                    pressKeyAt(x, y);
                    if (pressed != null) {
                        pressedPointerId = pointerId;
                        playKeyFeedback();
                    }
                }
                invalidate();
                return true;
            }
            if (page == PAGE_CLIPBOARD && clipMenuId < 0) {
                Hit h = hitAt(x, y);
                if (h != null && h.action == HIT_CLIP_ITEM) {
                    clipPressId = h.id;
                    postDelayed(clipLongPressRunnable, 420L);
                }
            }
            if (page == PAGE_EMOJI && emojiTab == 0 && chipsRegionRect.contains(x, y)) {
                chipTouching = true;
            }
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_POINTER_DOWN) {
            int index = event.getActionIndex();
            int pointerId = event.getPointerId(index);
            float px = event.getX(index);
            float py = event.getY(index);
            if (!isKeyInputPage() || popupActive) {
                return true;
            }
            // A new finger lands: send the previous key now so overlapping
            // taps type in press order (P0-2).
            if (pressedTool >= 0) {
                int tool = pressedTool;
                clearTouch();
                activateTool(tool);
            } else if (pressed != null) {
                commitPressedKey();
            }
            boolean rowsPage = page == PAGE_LETTERS || page == PAGE_SYMBOLS_1
                    || page == PAGE_SYMBOLS_2;
            int tool = rowsPage ? toolbarHit(px, py) : -1;
            if (tool >= 0) {
                pressedTool = tool;
                pressedToolPointerId = pointerId;
            } else if (rowsPage || py >= keyAreaTop()) {
                pressKeyAt(px, py);
                if (pressed != null) {
                    pressedPointerId = pointerId;
                    playKeyFeedback();
                }
            }
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_POINTER_UP) {
            int index = event.getActionIndex();
            int pointerId = event.getPointerId(index);
            float px = event.getX(index);
            float py = event.getY(index);
            if (!isKeyInputPage()) {
                return true;
            }
            if (popupActive) {
                if (popupPointerId < 0 || pointerId == popupPointerId) {
                    finishPopup(px, py);
                }
                return true;
            }
            if (pressedTool >= 0 && pointerId == pressedToolPointerId) {
                finishPressedTool(px, py);
                return true;
            }
            if (pressed != null && pointerId == pressedPointerId) {
                finishPressedKey(px, py);
                return true;
            }
            return true;
        }
        if (action == MotionEvent.ACTION_MOVE) {
            if (popupActive) {
                int index = popupPointerId >= 0 ? event.findPointerIndex(popupPointerId) : 0;
                if (index < 0) {
                    index = 0;
                }
                popupSelected = KiboPopup.hit(event.getX(index), event.getY(index),
                        popupRect, popupCell, density());
                invalidate();
                return true;
            }
            if (isKeyInputPage()) {
                return true;
            }
            if (pressed != null || pressedTool >= 0) {
                return true;
            }
            float dx = x - downX;
            float dy = y - downY;
            int slop = ViewConfiguration.get(getContext()).getScaledTouchSlop();
            if (!dragging && (Math.abs(dx) > slop || Math.abs(dy) > slop)) {
                dragging = true;
                removeCallbacks(clipLongPressRunnable);
                clipPressId = -1L;
            }
            if (dragging) {
                if (chipTouching) {
                    chipScrollX = clamp(chipScrollStart - dx, 0f, maxChipScroll);
                    invalidate();
                } else if (canScrollPage()) {
                    scrollY = clamp(scrollStart - dy, 0f, maxScroll);
                    invalidate();
                }
            }
            return true;
        }
        if (action == MotionEvent.ACTION_UP) {
            if (popupActive) {
                if (popupPointerId < 0 || event.getPointerId(0) == popupPointerId) {
                    finishPopup(x, y);
                }
                return true;
            }
            if (isKeyInputPage()) {
                int pointerId = event.getPointerId(0);
                if (pressedTool >= 0 && pointerId == pressedToolPointerId) {
                    finishPressedTool(x, y);
                    return true;
                }
                if (pressed != null && pointerId == pressedPointerId) {
                    finishPressedKey(x, y);
                    return true;
                }
                if (pressed != null || pressedTool >= 0) {
                    clearTouch();
                    invalidate();
                }
                return true;
            }
            removeCallbacks(clipLongPressRunnable);
            clipPressId = -1L;
            if (clipLongPressFired) {
                clipLongPressFired = false;
                dragging = false;
                chipTouching = false;
                return true;
            }
            boolean wasDrag = dragging;
            dragging = false;
            chipTouching = false;
            if (!wasDrag) {
                Hit hit = hitAt(x, y);
                if (hit != null) {
                    handleHit(hit);
                    performClick();
                } else if (page == PAGE_CLIPBOARD && clipMenuId >= 0) {
                    clipMenuId = -1L;
                }
            }
            invalidate();
            return true;
        }
        return true;
    }

    @Override
    public boolean performClick() {
        return super.performClick();
    }
}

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
public final class KeyboardView extends View {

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

    public static final int INPUT_MODE_TEXT = InputModes.MODE_TEXT;
    public static final int INPUT_MODE_EMAIL = InputModes.MODE_EMAIL;
    public static final int INPUT_MODE_URL = InputModes.MODE_URL;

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

    static final int PAGE_LETTERS = 0;
    static final int PAGE_SYMBOLS_1 = 1;
    static final int PAGE_SYMBOLS_2 = 2;
    static final int PAGE_MENU = 3;
    static final int PAGE_CLIPBOARD = 4;
    static final int PAGE_EDIT = 5;
    static final int PAGE_EMOJI = 6;
    static final int PAGE_EMOJI_SEARCH = 7;
    static final int PAGE_CLIP_EDIT = 8;

    static final int HIT_CLOSE_PAGE = 1;
    static final int HIT_MENU_CARD = 2;
    static final int HIT_CLIP_HEADER_CLOSE = 3;
    static final int HIT_CLIP_PAUSE = 4;
    static final int HIT_CLIP_ITEM = 5;
    static final int HIT_CLIP_MENU_PASTE = 6;
    static final int HIT_CLIP_MENU_PIN = 7;
    static final int HIT_CLIP_MENU_EDIT = 8;
    static final int HIT_CLIP_MENU_DELETE = 9;
    static final int HIT_CLIP_EDIT_CANCEL = 10;
    static final int HIT_CLIP_EDIT_SAVE = 11;
    static final int HIT_EDIT_ACTION = 12;
    static final int HIT_EMOJI_CLOSE = 13;
    static final int HIT_EMOJI_SEARCH_OPEN = 14;
    static final int HIT_EMOJI_TAB = 15;
    static final int HIT_EMOJI_GROUP = 16;
    static final int HIT_EMOJI_ITEM = 17;
    static final int HIT_KAOMOJI_CATEGORY = 18;
    static final int HIT_KAOMOJI_ITEM = 19;
    static final int HIT_EMOJI_LETTERS = 20;
    static final int HIT_EMOJI_BACKSPACE = 21;

    private static final float GAP_DP = 3f;
    private static final float TOOLBAR_DP = 42f;
    private static final float HEADER_DP = 46f;
    private static final float TEXTBAR_DP = 46f;
    static final float KEY_HEIGHT_DP = 304f;
    static final float SEARCH_HEIGHT_DP = 356f;
    static final float PANEL_HEIGHT_DP = 368f;
    static final float CLIP_EDIT_HEIGHT_DP = 392f;
    static final float SEARCH_RESULTS_DP = 100f;

    private final Renderer renderer = new Renderer();
    private final KeyboardPages pages;
    private final ClipboardPage clipboard;
    private final EmojiPage emoji;
    private final Paint popupTextPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint popupSelectedPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint popupCardPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    final RectF toolbarRect = new RectF();
    private final RectF popupRect = new RectF();
    private final RectF tmpRect = new RectF();
    private final List<Hit> hits = new ArrayList<>();

    private Listener listener;
    boolean shifted;
    boolean capsLocked;
    boolean arabic;
    int inputMode = INPUT_MODE_TEXT;
    int page = PAGE_LETTERS;
    boolean editSymbols;
    boolean searchSymbols;
    boolean editSelectMode;
    boolean dragging;
    private boolean chipTouching;
    float scrollY;
    float maxScroll;
    private float downX;
    private float downY;
    private float scrollStart;
    float chipScrollStart;
    Key pressed;
    private int pressedRow = -1;
    private int pressedCol = -1;
    private int pressedTool = -1;
    private int pressedPointerId = -1;
    private int pressedToolPointerId = -1;
    private int popupPointerId = -1;
    private boolean backspaceRepeating;
    int insetLeft;
    int insetTop;
    int insetRight;
    int insetBottom;
    private boolean popupActive;
    private int popupSelected = -1;
    private float popupCell;
    private Key popupSource;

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
            popupCell = Popup.cell(getWidth(), density);
            Popup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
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

    public KeyboardView(Context context) {
        super(context);
        pages = new KeyboardPages(this, renderer);
        clipboard = new ClipboardPage(this, renderer);
        emoji = new EmojiPage(this, renderer);
        clipboard.setStore(new ClipboardStore(context));
        popupTextPaint.setColor(Renderer.COLOR_TEXT);
        popupTextPaint.setTextAlign(Paint.Align.CENTER);
        popupSelectedPaint.setColor(Renderer.COLOR_LIGHT);
        popupCardPaint.setColor(Renderer.COLOR_CARD);
        setFocusable(false);
        setClickable(true);
        setBackgroundColor(Renderer.COLOR_BG);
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

    public void setClipboardStore(ClipboardStore store) {
        clipboard.setStore(store);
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
        emoji.emojiTab = 3;
        emoji.emojiQuery.setLength(0);
        clipboard.clipEditBuffer.setLength(0);
        clipboard.clipEditId = -1L;
        closeToLetters();
    }

    public void closePanels() {
        if (page != PAGE_LETTERS) {
            closeToLetters();
        }
    }

    float density() {
        return getResources().getDisplayMetrics().density;
    }

    float gap() {
        return GAP_DP * density();
    }

    float toolbarHeight() {
        return TOOLBAR_DP * density();
    }

    float headerHeight() {
        return HEADER_DP * density();
    }

    float textBarHeight() {
        return TEXTBAR_DP * density();
    }

    float keyAreaTop() {
        return pages.keyAreaTop();
    }






    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        float density = density();
        int width = MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED
                ? (int) (density * 360f) : MeasureSpec.getSize(widthMeasureSpec);
        int desiredHeight = (int) (density * pages.pageHeightDp());
        int heightMode = MeasureSpec.getMode(heightMeasureSpec);
        int height = heightMode == MeasureSpec.EXACTLY ? MeasureSpec.getSize(heightMeasureSpec)
                : heightMode == MeasureSpec.AT_MOST
                        ? Math.min(desiredHeight, MeasureSpec.getSize(heightMeasureSpec))
                        : desiredHeight;
        setMeasuredDimension(Math.max(1, width), Math.max(1, height));
    }

    Hit addHit(int action, String text, long id, int index, RectF r) {
        Hit hit = new Hit(action, text, id, index);
        hit.rect.set(r);
        hits.add(hit);
        return hit;
    }

    Hit addHit(int action, String text, long id, int index,
            float left, float top, float right, float bottom) {
        Hit hit = new Hit(action, text, id, index);
        hit.rect.set(left, top, right, bottom);
        hits.add(hit);
        return hit;
    }

    void emit(int kind, String code) {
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
                pages.drawMenuPage(canvas);
                break;
            case PAGE_CLIPBOARD:
                clipboard.drawClipboardPage(canvas);
                break;
            case PAGE_EDIT:
                pages.drawEditPage(canvas);
                break;
            case PAGE_EMOJI:
                emoji.drawEmojiPage(canvas);
                break;
            case PAGE_EMOJI_SEARCH:
                emoji.drawEmojiSearchPage(canvas);
                break;
            case PAGE_CLIP_EDIT:
                clipboard.drawClipEditPage(canvas);
                break;
            default:
                pages.drawToolbarPages(canvas);
                break;
        }
        if (popupActive) {
            float d = density();
            popupCell = Popup.cell(getWidth(), d);
            Popup.rect(popupRect, getWidth(), getHeight(), insetTop, insetBottom,
                    toolbarHeight(), d, popupCell);
            Popup.draw(canvas, popupTextPaint, popupSelectedPaint, popupCardPaint,
                    popupRect, popupCell, popupSelected, d);
        }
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


    void closeToLetters() {
        page = PAGE_LETTERS;
        scrollY = 0f;
        emoji.chipScrollX = 0f;
        editSymbols = false;
        searchSymbols = false;
        editSelectMode = false;
        emoji.emojiQuery.setLength(0);
        clipboard.closeMenus();
        clearTouch();
        invalidate();
        requestLayout();
    }

    void openPage(int target) {
        page = target;
        scrollY = 0f;
        emoji.chipScrollX = 0f;
        maxScroll = 0f;
        clipboard.closeMenus();
        editSymbols = false;
        searchSymbols = false;
        if (target == PAGE_EDIT) {
            editSelectMode = false;
        }
        if (target == PAGE_EMOJI) {
            emoji.emojiQuery.setLength(0);
        }
        clearTouch();
        invalidate();
        requestLayout();
    }

    void openEmojiSearch() {
        page = PAGE_EMOJI_SEARCH;
        emoji.emojiQuery.setLength(0);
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
                    clipboard.saveClipEdit();
                } else {
                    emoji.pickSearchFirst();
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
            if (clipboard.clipEditBuffer.length() + text.length() <= 4000) {
                clipboard.clipEditBuffer.append(text);
            }
        } else {
            if (emoji.emojiQuery.length() + text.length() <= 80) {
                emoji.emojiQuery.append(text);
            }
            scrollY = 0f;
        }
        invalidate();
    }

    private void deleteLocalLast() {
        StringBuilder target = page == PAGE_CLIP_EDIT ? clipboard.clipEditBuffer : emoji.emojiQuery;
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






    void drawKeyRows(Canvas c) {
        pages.drawKeyRows(c);
    }

    void drawHeader(Canvas c, String title, int closeAction, String actionLabel) {
        pages.drawHeader(c, title, closeAction, actionLabel);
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



    private void handleHit(Hit h) {
        if (clipboard.handleHit(h) || emoji.handleHit(h)) {
            return;
        }
        switch (h.action) {
            case HIT_CLOSE_PAGE:
                closeToLetters();
                break;
            case HIT_MENU_CARD:
                handleMenuCard(h.index);
                break;
            case HIT_EDIT_ACTION:
                if (h.index == KIND_EDIT_SELECT) {
                    editSelectMode = !editSelectMode;
                    invalidate();
                } else {
                    emit(h.index, "");
                }
                break;
            default:
                break;
        }
    }

    void clearTouch() {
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
        Key[][] layout = pages.keyRows();
        if (layout == null) {
            return;
        }
        int[] hit = {-1, -1};
        pages.hitTest(layout, x, y, hit);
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
        Key[][] layout = pages.keyRows();
        if (layout != null) {
            int[] hit = {-1, -1};
            pages.hitTest(layout, x, y, hit);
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
        int selected = Popup.hit(x, y, popupRect, popupCell, density());
        clearTouch();
        invalidate();
        String symbol = selected >= 0 ? Popup.SYMBOLS[selected]
                : (original != null ? original.code : ",");
        activate(new Key(symbol, symbol, KIND_CHAR, 1f, false));
        performClick();
    }

    private boolean canScrollPage() {
        if (page == PAGE_CLIPBOARD) {
            return true;
        }
        if (page == PAGE_EMOJI) {
            return emoji.emojiTab == 3 || emoji.emojiTab == 0;
        }
        return page == PAGE_EMOJI_SEARCH;
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        float x = event.getX();
        float y = event.getY();
        if (action == MotionEvent.ACTION_CANCEL) {
            clipboard.cancelPress();
            clearTouch();
            dragging = false;
            chipTouching = false;
            invalidate();
            return true;
        }
        if (action == MotionEvent.ACTION_DOWN) {
            clipboard.cancelPress();
            clearTouch();
            dragging = false;
            chipTouching = false;
            downX = x;
            downY = y;
            scrollStart = scrollY;
            chipScrollStart = emoji.chipScrollX;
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
            if (page == PAGE_CLIPBOARD && clipboard.clipMenuId < 0) {
                Hit h = hitAt(x, y);
                if (h != null && h.action == HIT_CLIP_ITEM) {
                    clipboard.startPress(h.id);
                }
            }
            if (page == PAGE_EMOJI && emoji.emojiTab == 0
                    && emoji.chipsRegionRect.contains(x, y)) {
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
                popupSelected = Popup.hit(event.getX(index), event.getY(index),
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
                clipboard.cancelPress();
            }
            if (dragging) {
                if (chipTouching) {
                    emoji.chipScrollX = clamp(chipScrollStart - dx, 0f, emoji.maxChipScroll);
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
            if (clipboard.finishPress()) {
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
                } else if (page == PAGE_CLIPBOARD && clipboard.clipMenuId >= 0) {
                    clipboard.closeMenu();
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



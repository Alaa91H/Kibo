package io.github.alaa91h.kibo;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.inputmethodservice.InputMethodService;
import android.net.Uri;
import android.os.Build;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.Window;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * Kibo Android input method: Arabic and English Gboard-style keyboard with
 * clipboard history, text editing arrows, emoji/kaomoji picker, double-tap
 * caps lock, shift icon and an X button that returns every page to the keyboard.
 */
public final class KiboImeService extends InputMethodService implements KiboKeyboardView.Listener {

    private KiboKeyboardView keyboard;
    private KiboClipboardStore clipboardStore;
    private ClipboardManager.OnPrimaryClipChangedListener clipListener;
    private boolean shiftOnce;
    private boolean capsLocked;
    private long lastShiftTap;
    private boolean recordClipboard;
    private int inputMode = KiboKeyboardView.INPUT_MODE_TEXT;

    @Override
    public void onCreate() {
        super.onCreate();
        configureWindow();
        clipboardStore = new KiboClipboardStore(this);
        ClipboardManager manager = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (manager != null) {
            clipListener = new ClipboardManager.OnPrimaryClipChangedListener() {
                @Override
                public void onPrimaryClipChanged() {
                    recordPrimaryClip();
                }
            };
            manager.addPrimaryClipChangedListener(clipListener);
        }
    }

    @Override
    public void onDestroy() {
        ClipboardManager manager = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (manager != null && clipListener != null) {
            manager.removePrimaryClipChangedListener(clipListener);
        }
        clipListener = null;
        super.onDestroy();
    }

    @Override
    public View onCreateInputView() {
        configureWindow();
        keyboard = new KiboKeyboardView(this);
        keyboard.setListener(this);
        keyboard.setClipboardStore(clipboardStore);
        keyboard.setInputMode(inputMode);
        keyboard.setBackgroundColor(Color.BLACK);
        return keyboard;
    }

    @Override
    public void onStartInput(EditorInfo info, boolean restarting) {
        super.onStartInput(info, restarting);
        recordClipboard = !isPrivateField(info);
        inputMode = inputModeFor(info);
        if (keyboard != null) {
            keyboard.setInputMode(inputMode);
        }
    }

    @Override
    public void onStartInputView(EditorInfo info, boolean restarting) {
        super.onStartInputView(info, restarting);
        configureWindow();
        resetShiftState();
        inputMode = inputModeFor(info);
        if (keyboard != null) {
            keyboard.resetForInput();
            keyboard.setInputMode(inputMode);
        }
        recordClipboard = !isPrivateField(info);
        recordPrimaryClip();
    }

    /**
     * Email fields get an @ key and URL fields get a / key in place of the
     * comma key on the letter page.
     */
    private static int inputModeFor(EditorInfo info) {
        return info == null
                ? KiboInputModes.MODE_TEXT
                : KiboInputModes.forInputType(info.inputType);
    }

    /**
     * Password fields and fields that reject personalized learning must not
     * feed the clipboard history. Clipboard capture stays off until the next
     * input field is started.
     */
    private static boolean isPrivateField(EditorInfo info) {
        return info != null
                && KiboInputModes.isPrivateField(info.inputType, info.imeOptions);
    }

    @Override
    public void onFinishInputView(boolean finishingInput) {
        super.onFinishInputView(finishingInput);
        resetShiftState();
        recordClipboard = false;
        inputMode = KiboKeyboardView.INPUT_MODE_TEXT;
        if (keyboard != null) {
            keyboard.setInputMode(inputMode);
            keyboard.closePanels();
        }
    }

    @Override
    public void onFinishInput() {
        super.onFinishInput();
        recordClipboard = false;
        inputMode = KiboKeyboardView.INPUT_MODE_TEXT;
        if (keyboard != null) {
            keyboard.setInputMode(inputMode);
        }
    }

    @Override
    public boolean onEvaluateFullscreenMode() {
        // Keep the keyboard inline instead of fullscreen extract mode so the
        // app remains visible and the keyboard geometry stays stable.
        return false;
    }

    @Override
    public void onWindowShown() {
        super.onWindowShown();
        configureWindow();
    }

    /**
     * Draw the IME surface edge-to-edge behind transparent system bars so no
     * empty strip appears below the keys on gesture-navigation devices.
     */
    @SuppressWarnings("deprecation")
    private void configureWindow() {
        if (getWindow() == null || getWindow().getWindow() == null) {
            return;
        }
        Window window = getWindow().getWindow();
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.setNavigationBarDividerColor(Color.TRANSPARENT);
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.setStatusBarContrastEnforced(false);
            window.setNavigationBarContrastEnforced(false);
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false);
        }
        View decor = window.getDecorView();
        decor.setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }

    private void recordPrimaryClip() {
        if (clipboardStore == null || !recordClipboard) {
            return;
        }
        ClipboardManager manager = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (manager == null || !manager.hasPrimaryClip()) {
            return;
        }
        ClipData clip = manager.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) {
            return;
        }
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        if (text != null) {
            clipboardStore.recordCopy(text);
        }
    }

    @Override
    public void onKey(KiboKeyboardView.Key key) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) {
            return;
        }
        switch (key.kind) {
            case KiboKeyboardView.KIND_CHAR:
                ic.commitText(key.code, 1);
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_SHIFT:
                handleShiftTap();
                break;
            case KiboKeyboardView.KIND_SHIFT_CONSUMED:
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_BACKSPACE:
                deleteBeforeCursor(ic);
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_ENTER:
                handleEnter(ic);
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_SPACE:
                ic.commitText(" ", 1);
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_LANGUAGE:
                if (keyboard != null) {
                    keyboard.setArabic(!keyboard.isArabic());
                    resetShiftState();
                }
                break;
            case KiboKeyboardView.KIND_SYMBOLS:
                if (keyboard != null) {
                    keyboard.cycleSymbols();
                    resetShiftState();
                }
                break;
            case KiboKeyboardView.KIND_EMOJI_PICK:
            case KiboKeyboardView.KIND_KAOMOJI_PICK:
            case KiboKeyboardView.KIND_CLIP_PASTE:
                ic.commitText(key.code, 1);
                clearOneShotShift();
                break;
            case KiboKeyboardView.KIND_EDIT_LEFT:
                editMove(ic, KeyEvent.KEYCODE_DPAD_LEFT);
                break;
            case KiboKeyboardView.KIND_EDIT_RIGHT:
                editMove(ic, KeyEvent.KEYCODE_DPAD_RIGHT);
                break;
            case KiboKeyboardView.KIND_EDIT_UP:
                editMove(ic, KeyEvent.KEYCODE_DPAD_UP);
                break;
            case KiboKeyboardView.KIND_EDIT_DOWN:
                editMove(ic, KeyEvent.KEYCODE_DPAD_DOWN);
                break;
            case KiboKeyboardView.KIND_EDIT_HOME:
                if (!editMove(ic, KeyEvent.KEYCODE_MOVE_HOME)) {
                    fallbackEdge(ic, true);
                }
                break;
            case KiboKeyboardView.KIND_EDIT_END:
                if (!editMove(ic, KeyEvent.KEYCODE_MOVE_END)) {
                    fallbackEdge(ic, false);
                }
                break;
            case KiboKeyboardView.KIND_EDIT_SELECT_ALL:
                selectAll(ic);
                break;
            case KiboKeyboardView.KIND_EDIT_COPY:
                copySelection(ic);
                break;
            case KiboKeyboardView.KIND_EDIT_PASTE:
                pasteClipboard(ic);
                break;
            case KiboKeyboardView.KIND_TOOL_CLIP:
                pasteClipboard(ic);
                break;
            case KiboKeyboardView.KIND_TOOL_CURSOR:
                sendKey(ic, KeyEvent.KEYCODE_DPAD_LEFT);
                break;
            case KiboKeyboardView.KIND_TOOL_TRANSLATE:
                openIntent(new Intent(Intent.ACTION_VIEW,
                        Uri.parse("https://translate.google.com")));
                break;
            case KiboKeyboardView.KIND_TOOL_SETTINGS:
                openIntent(new Intent(this, MainActivity.class));
                break;
            default:
                break;
        }
    }

    /**
     * Gboard-style shift logic: one tap toggles one-shot shift, a second tap
     * within the double-tap timeout locks Caps Lock, and a tap while locked
     * turns it off. The locked state keeps the light-blue shift icon active.
     */
    private void handleShiftTap() {
        if (keyboard == null) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        if (capsLocked || keyboard.isCapsLocked()) {
            capsLocked = false;
            shiftOnce = false;
            lastShiftTap = 0L;
            keyboard.setCapsLocked(false);
            keyboard.setShifted(false);
            return;
        }
        boolean doubleTap = lastShiftTap > 0L
                && now - lastShiftTap <= ViewConfiguration.getDoubleTapTimeout();
        if (doubleTap && keyboard.isShifted()) {
            capsLocked = true;
            shiftOnce = false;
            lastShiftTap = 0L;
            keyboard.setCapsLocked(true);
            keyboard.setShifted(true);
        } else if (keyboard.isShifted()) {
            shiftOnce = false;
            keyboard.setShifted(false);
            lastShiftTap = now;
        } else {
            shiftOnce = true;
            keyboard.setShifted(true);
            lastShiftTap = now;
        }
    }

    private void resetShiftState() {
        shiftOnce = false;
        capsLocked = false;
        lastShiftTap = 0L;
        if (keyboard != null) {
            keyboard.setCapsLocked(false);
            keyboard.setShifted(false);
        }
    }

    private boolean editMove(InputConnection ic, int keyCode) {
        int meta = keyboard != null && keyboard.isEditSelectMode() ? KeyEvent.META_SHIFT_ON : 0;
        boolean sent = sendKeyWithMeta(ic, keyCode, meta);
        clearOneShotShift();
        return sent;
    }

    /**
     * Fallback for editors that reject raw Home/End key events: move the
     * selection directly through InputConnection when not extending it.
     */
    private void fallbackEdge(InputConnection ic, boolean home) {
        if (keyboard != null && keyboard.isEditSelectMode()) {
            return;
        }
        try {
            CharSequence before = ic.getTextBeforeCursor(1000000, 0);
            if (before == null) {
                return;
            }
            if (home) {
                ic.setSelection(0, 0);
                return;
            }
            CharSequence after = ic.getTextAfterCursor(1000000, 0);
            int end = before.length() + (after != null ? after.length() : 0);
            ic.setSelection(end, end);
        } catch (RuntimeException ignored) {
            // Editor does not support direct selection changes.
        }
    }

    private void selectAll(InputConnection ic) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            if (ic.performContextMenuAction(android.R.id.selectAll)) {
                return;
            }
        }
        sendKeyWithMeta(ic, KeyEvent.KEYCODE_A, KeyEvent.META_CTRL_ON);
    }

    private void copySelection(InputConnection ic) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            if (ic.performContextMenuAction(android.R.id.copy)) {
                return;
            }
        }
        sendKeyWithMeta(ic, KeyEvent.KEYCODE_C, KeyEvent.META_CTRL_ON);
    }

    private void pasteClipboard(InputConnection ic) {
        ClipboardManager manager = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (manager == null || !manager.hasPrimaryClip()) {
            return;
        }
        ClipData clip = manager.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) {
            return;
        }
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        if (text != null && text.length() > 0) {
            ic.commitText(text, 1);
        }
    }

    private void openIntent(Intent intent) {
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            startActivity(intent);
        } catch (RuntimeException ignored) {
            // No browser or activity available: keep the keyboard stable.
        }
    }

    private void clearOneShotShift() {
        if (shiftOnce && keyboard != null) {
            shiftOnce = false;
            keyboard.setShifted(false);
        }
    }

    private boolean deleteSelection(InputConnection ic) {
        CharSequence selected = ic.getSelectedText(0);
        if (selected != null && selected.length() > 0) {
            ic.commitText("", 1);
            return true;
        }
        return false;
    }

    /**
     * Delete one grapheme cluster before the cursor (P0-3): a whole emoji
     * (including ZWJ sequences and flags) goes in one Backspace, while Arabic
     * tashkeel marks are deleted one mark at a time.
     */
    private void deleteBeforeCursor(InputConnection ic) {
        if (deleteSelection(ic)) {
            return;
        }
        CharSequence before = ic.getTextBeforeCursor(64, 0);
        if (before != null && before.length() > 0) {
            int count = deleteUnitCountBefore(before.toString());
            if (count > 0 && ic.deleteSurroundingText(count, 0)) {
                return;
            }
        }
        if (!sendKey(ic, KeyEvent.KEYCODE_DEL)) {
            ic.deleteSurroundingText(1, 0);
        }
    }

    /** UTF-16 code units to remove for one Backspace from the end of text. */
    static int deleteUnitCountBefore(String text) {
        if (text == null || text.isEmpty()) {
            return 0;
        }
        int last = text.codePointBefore(text.length());
        if (isArabicTashkeel(last)) {
            return Character.charCount(last);
        }
        int count = graphemeCountBefore(text);
        if (count <= 0 || count > text.length()) {
            count = fallbackGraphemeCountBefore(text);
        }
        return count;
    }

    /** Arabic harakat/tashkeel and Quranic marks; each deletes on its own. */
    private static boolean isArabicTashkeel(int cp) {
        return (cp >= 0x0610 && cp <= 0x061A)
                || (cp >= 0x064B && cp <= 0x065F)
                || cp == 0x0670
                || (cp >= 0x06D6 && cp <= 0x06ED)
                || (cp >= 0x08D3 && cp <= 0x08E1)
                || (cp >= 0x08E3 && cp <= 0x08FF);
    }

    private static int graphemeCountBefore(String text) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                android.icu.text.BreakIterator it =
                        android.icu.text.BreakIterator.getCharacterInstance();
                it.setText(text);
                int end = it.last();
                int start = it.previous();
                if (end == text.length() && end > start) {
                    return end - start;
                }
            } else {
                java.text.BreakIterator it = java.text.BreakIterator.getCharacterInstance();
                it.setText(text);
                int end = it.last();
                int start = it.previous();
                if (end == text.length() && end > start) {
                    return end - start;
                }
            }
        } catch (Throwable ignored) {
            // Fall through to the local cluster scan below.
        }
        return fallbackGraphemeCountBefore(text);
    }

    private static boolean isRegionalIndicator(int cp) {
        return cp >= 0x1F1E6 && cp <= 0x1F1FF;
    }

    private static boolean isGraphemeExtend(int cp) {
        if (cp == 0x200D || cp == 0x20E3
                || (cp >= 0xFE00 && cp <= 0xFE0F)
                || (cp >= 0x1F3FB && cp <= 0x1F3FF)
                || (cp >= 0xE0020 && cp <= 0xE007F)) {
            return true;
        }
        int type = Character.getType(cp);
        return type == Character.NON_SPACING_MARK
                || type == Character.COMBINING_SPACING_MARK
                || type == Character.ENCLOSING_MARK;
    }

    /** Local cluster walk used on old APIs or when BreakIterator is unavailable. */
    private static int fallbackGraphemeCountBefore(String text) {
        int end = text.length();
        int i = end;
        while (i > 0) {
            int cp = text.codePointBefore(i);
            i -= Character.charCount(cp);
            if (isGraphemeExtend(cp)) {
                continue;
            }
            if (isRegionalIndicator(cp) && i > 0) {
                int prev = text.codePointBefore(i);
                if (isRegionalIndicator(prev)) {
                    i -= Character.charCount(prev);
                    break;
                }
            }
            if (i > 0 && text.codePointBefore(i) == 0x200D) {
                i -= 1;
                continue;
            }
            break;
        }
        return Math.max(1, end - i);
    }

    private void handleEnter(InputConnection ic) {
        EditorInfo info = getCurrentInputEditorInfo();
        int action = info == null ? EditorInfo.IME_ACTION_NONE
                : info.imeOptions & EditorInfo.IME_MASK_ACTION;
        boolean noEnterAction = info != null
                && (info.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0;
        if (action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED
                && !noEnterAction) {
            ic.performEditorAction(action);
            return;
        }
        if (!sendKey(ic, KeyEvent.KEYCODE_ENTER)) {
            ic.commitText("\n", 1);
        }
    }

    private boolean sendKey(InputConnection ic, int keyCode) {
        return sendKeyWithMeta(ic, keyCode, 0);
    }

    private boolean sendKeyWithMeta(InputConnection ic, int keyCode, int meta) {
        long now = SystemClock.uptimeMillis();
        boolean down = ic.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0, meta));
        boolean up = ic.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0, meta));
        return down || up;
    }
}

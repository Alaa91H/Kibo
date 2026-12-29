package io.github.alaa91h.kibo;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.inputmethodservice.InputMethodService;
import android.net.Uri;
import android.os.Build;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * Kibo Android input method: Arabic and English on-screen keyboard with
 * numbers, symbols, shift, backspace, space and enter.
 */
public final class KiboImeService extends InputMethodService implements KiboKeyboardView.Listener {

    private KiboKeyboardView keyboard;
    private boolean shiftOnce;

    @Override
    public void onCreate() {
        super.onCreate();
        configureWindow();
    }

    @Override
    public View onCreateInputView() {
        configureWindow();
        keyboard = new KiboKeyboardView(this);
        keyboard.setListener(this);
        keyboard.setBackgroundColor(Color.BLACK);
        return keyboard;
    }

    @Override
    public void onStartInputView(EditorInfo info, boolean restarting) {
        super.onStartInputView(info, restarting);
        configureWindow();
        shiftOnce = false;
        if (keyboard != null) {
            keyboard.setShifted(false);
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
                if (keyboard != null) {
                    boolean next = !keyboard.isShifted();
                    shiftOnce = next;
                    keyboard.setShifted(next);
                }
                break;
            case KiboKeyboardView.KIND_BACKSPACE:
                if (!deleteSelection(ic)) {
                    CharSequence before = ic.getTextBeforeCursor(1, 0);
                    if (before != null && before.length() > 0) {
                        ic.deleteSurroundingText(1, 0);
                    } else if (!sendKey(ic, KeyEvent.KEYCODE_DEL)) {
                        ic.deleteSurroundingText(1, 0);
                    }
                }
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
                    keyboard.setShifted(false);
                    shiftOnce = false;
                }
                break;
            case KiboKeyboardView.KIND_SYMBOLS:
                if (keyboard != null) {
                    keyboard.cycleSymbols();
                    keyboard.setShifted(false);
                    shiftOnce = false;
                }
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

    private void handleEnter(InputConnection ic) {
        EditorInfo info = getCurrentInputEditorInfo();
        int action = info == null ? EditorInfo.IME_ACTION_NONE : info.imeOptions & EditorInfo.IME_MASK_ACTION;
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
        long now = System.currentTimeMillis();
        boolean down = ic.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0));
        boolean up = ic.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0));
        return down || up;
    }
}

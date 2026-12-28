package io.github.alaa91h.kibo;

import android.inputmethodservice.InputMethodService;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * Kibo Android input method: Arabic and English on-screen keyboard with
 * numbers and symbols, shift, backspace, space and enter.
 */
public final class KiboImeService extends InputMethodService implements KiboKeyboardView.Listener {

    private KiboKeyboardView keyboard;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private boolean shiftOnce;

    @Override
    public View onCreateInputView() {
        keyboard = new KiboKeyboardView(this);
        keyboard.setListener(this);
        return keyboard;
    }

    @Override
    public void onStartInputView(EditorInfo info, boolean restarting) {
        super.onStartInputView(info, restarting);
        shiftOnce = false;
        if (keyboard != null) {
            keyboard.setShifted(false);
        }
    }

    @Override
    public void onEvaluateInputViewShown() {
        super.onEvaluateInputViewShown();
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
                    keyboard.setSymbols(!keyboard.isSymbols());
                    keyboard.setShifted(false);
                    shiftOnce = false;
                }
                break;
            default:
                break;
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
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.HONEYCOMB) {
            InputConnection connection = ic;
            long now = System.currentTimeMillis();
            boolean down = connection.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0));
            boolean up = connection.sendKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0));
            return down || up;
        }
        return false;
    }
}

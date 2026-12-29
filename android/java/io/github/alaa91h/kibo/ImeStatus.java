package io.github.alaa91h.kibo;

import android.content.Context;
import android.os.Build;
import android.provider.Settings;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;

import java.util.List;

/**
 * Reads whether Kibo is enabled and selected as the system keyboard without
 * touching settings keys that Android 14+ blocks for target SDK 34+ apps.
 */
final class ImeStatus {
    private ImeStatus() {
    }

    static boolean isEnabled(Context context) {
        InputMethodManager imm = (InputMethodManager) context.getSystemService(
                Context.INPUT_METHOD_SERVICE);
        if (imm == null) {
            return false;
        }
        List<InputMethodInfo> methods = imm.getEnabledInputMethodList();
        if (methods == null) {
            return false;
        }
        for (InputMethodInfo info : methods) {
            if (isKiboMethod(context, info)) {
                return true;
            }
        }
        return false;
    }

    static boolean isSelected(Context context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            InputMethodInfo current = Api34.currentInputMethod(context);
            if (current != null) {
                return isKiboMethod(context, current);
            }
        }
        try {
            String current = Settings.Secure.getString(
                    context.getContentResolver(), Settings.Secure.DEFAULT_INPUT_METHOD);
            String packageName = context.getPackageName();
            return current != null
                    && (current.startsWith(packageName + "/")
                    || current.startsWith(KiboImeService.class.getName()));
        } catch (SecurityException error) {
            return false;
        }
    }

    private static boolean isKiboMethod(Context context, InputMethodInfo info) {
        return info != null
                && context.getPackageName().equals(info.getPackageName())
                && KiboImeService.class.getName().equals(info.getServiceName());
    }

    @android.annotation.TargetApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    private static final class Api34 {
        static InputMethodInfo currentInputMethod(Context context) {
            InputMethodManager imm = (InputMethodManager) context.getSystemService(
                    Context.INPUT_METHOD_SERVICE);
            return imm == null ? null : imm.getCurrentInputMethodInfo();
        }
    }
}

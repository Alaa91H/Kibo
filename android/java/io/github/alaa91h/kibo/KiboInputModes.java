package io.github.alaa91h.kibo;

import android.text.InputType;
import android.view.inputmethod.EditorInfo;

/**
 * Pure input-type classification for the IME service. Keeping the bit tests in
 * one small class lets the Android build run a plain JVM unit test for the
 * email/URL punctuation modes and the password/no-personalized-learning guard.
 */
final class KiboInputModes {
    static final int MODE_TEXT = 0;
    static final int MODE_EMAIL = 1;
    static final int MODE_URL = 2;

    private KiboInputModes() {
    }

    /** Letter-page punctuation mode for a raw {@link InputType} value. */
    static int forInputType(int inputType) {
        if ((inputType & InputType.TYPE_MASK_CLASS) != InputType.TYPE_CLASS_TEXT) {
            return MODE_TEXT;
        }
        int variation = inputType & InputType.TYPE_MASK_VARIATION;
        if (variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
                || variation == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS) {
            return MODE_EMAIL;
        }
        if (variation == InputType.TYPE_TEXT_VARIATION_URI) {
            return MODE_URL;
        }
        return MODE_TEXT;
    }

    /**
     * True for password fields and fields that reject personalized learning.
     * Clipboard history capture is skipped for these fields.
     */
    static boolean isPrivateField(int inputType, int imeOptions) {
        if ((imeOptions & EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) != 0) {
            return true;
        }
        int inputClass = inputType & InputType.TYPE_MASK_CLASS;
        int variation = inputType & InputType.TYPE_MASK_VARIATION;
        if (inputClass == InputType.TYPE_CLASS_TEXT) {
            return variation == InputType.TYPE_TEXT_VARIATION_PASSWORD
                    || variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                    || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD;
        }
        return inputClass == InputType.TYPE_CLASS_NUMBER
                && variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD;
    }
}

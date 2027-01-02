package io.github.alaa91h.kibo;

import android.text.InputType;
import android.view.inputmethod.EditorInfo;

/** Plain JVM test for {@link KiboInputModes}; run by scripts/build-android.sh. */
public final class KiboInputModesTest {
    private KiboInputModesTest() {
    }

    private static void expectInt(int expected, int actual, String label) {
        if (expected != actual) {
            throw new AssertionError(label + ": expected " + expected + ", got " + actual);
        }
    }

    private static void expectTrue(boolean value, String label) {
        if (!value) {
            throw new AssertionError(label + ": expected true");
        }
    }

    private static void expectFalse(boolean value, String label) {
        if (value) {
            throw new AssertionError(label + ": expected false");
        }
    }

    public static void main(String[] args) {
        expectInt(KiboInputModes.MODE_TEXT,
                KiboInputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_NORMAL),
                "normal text");
        expectInt(KiboInputModes.MODE_EMAIL,
                KiboInputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS),
                "email");
        expectInt(KiboInputModes.MODE_EMAIL,
                KiboInputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT
                                | InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS),
                "web email");
        expectInt(KiboInputModes.MODE_URL,
                KiboInputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI),
                "url");
        expectInt(KiboInputModes.MODE_TEXT,
                KiboInputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD),
                "password keeps text mode");
        expectInt(KiboInputModes.MODE_TEXT,
                KiboInputModes.forInputType(InputType.TYPE_CLASS_NUMBER), "number");
        expectInt(KiboInputModes.MODE_TEXT, KiboInputModes.forInputType(0), "empty");

        expectTrue(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD, 0),
                "text password");
        expectTrue(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT
                                | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
                        0),
                "visible password");
        expectTrue(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD, 0),
                "web password");
        expectTrue(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD,
                        0),
                "number password");
        expectTrue(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
                        EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING),
                "no personalized learning");
        expectFalse(KiboInputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS, 0),
                "email is not private");
        expectFalse(KiboInputModes.isPrivateField(InputType.TYPE_CLASS_TEXT, 0), "plain text");

        System.out.println("KiboInputModesTest: ok");
    }
}

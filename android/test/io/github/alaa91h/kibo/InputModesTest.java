package io.github.alaa91h.kibo;

import android.text.InputType;
import android.view.inputmethod.EditorInfo;

/** Plain JVM test for {@link InputModes}; run by scripts/build-android.sh. */
public final class InputModesTest {
    private InputModesTest() {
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
        expectInt(InputModes.MODE_TEXT,
                InputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_NORMAL),
                "normal text");
        expectInt(InputModes.MODE_EMAIL,
                InputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS),
                "email");
        expectInt(InputModes.MODE_EMAIL,
                InputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT
                                | InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS),
                "web email");
        expectInt(InputModes.MODE_URL,
                InputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI),
                "url");
        expectInt(InputModes.MODE_TEXT,
                InputModes.forInputType(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD),
                "password keeps text mode");
        expectInt(InputModes.MODE_TEXT,
                InputModes.forInputType(InputType.TYPE_CLASS_NUMBER), "number");
        expectInt(InputModes.MODE_TEXT, InputModes.forInputType(0), "empty");

        expectTrue(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD, 0),
                "text password");
        expectTrue(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT
                                | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
                        0),
                "visible password");
        expectTrue(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD, 0),
                "web password");
        expectTrue(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD,
                        0),
                "number password");
        expectTrue(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
                        EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING),
                "no personalized learning");
        expectFalse(InputModes.isPrivateField(
                        InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS, 0),
                "email is not private");
        expectFalse(InputModes.isPrivateField(InputType.TYPE_CLASS_TEXT, 0), "plain text");

        System.out.println("InputModesTest: ok");
    }
}

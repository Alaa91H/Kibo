package io.github.alaa91h.kibo;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Locale;

/**
 * Launcher screen for Kibo. It lets the user enable and select the Kibo
 * keyboard, shows the live keyboard status and provides a test field that
 * opens the keyboard immediately.
 */
public final class MainActivity extends Activity {

    private static final int COLOR_BG = Color.rgb(0, 0, 0);
    private static final int COLOR_CARD = Color.rgb(21, 21, 23);
    private static final int COLOR_FIELD = Color.rgb(30, 30, 34);
    private static final int COLOR_KEY = Color.rgb(61, 90, 99);
    private static final int COLOR_BORDER = Color.rgb(43, 43, 48);
    private static final int COLOR_TEXT = Color.rgb(242, 242, 242);
    private static final int COLOR_MUTED = Color.rgb(154, 154, 162);
    private static final int COLOR_ACCENT = Color.rgb(154, 217, 247);
    private static final int COLOR_OK = Color.rgb(126, 217, 164);
    private static final int COLOR_WARN = Color.rgb(255, 210, 125);

    private TextView enabledValue;
    private TextView selectedValue;
    private TextView statusHint;
    private EditText testInput;
    private Button enableButton;
    private Button selectButton;
    private Button testButton;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        configureWindow();
        setContentView(buildContent());
        refreshStatus();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshStatus();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            refreshStatus();
        }
    }

    @SuppressWarnings("deprecation")
    private void configureWindow() {
        Window window = getWindow();
        if (window == null) {
            return;
        }
        window.setStatusBarColor(COLOR_BG);
        window.setNavigationBarColor(COLOR_BG);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.setStatusBarContrastEnforced(false);
            window.setNavigationBarContrastEnforced(false);
            window.setNavigationBarDividerColor(COLOR_BG);
        }
        View decor = window.getDecorView();
        decor.setBackgroundColor(COLOR_BG);
    }

    private View buildContent() {
        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(COLOR_BG);
        scroll.setFillViewport(true);
        scroll.setLayoutDirection(View.LAYOUT_DIRECTION_LOCALE);
        scroll.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @SuppressWarnings("deprecation")
            @Override
            public android.view.WindowInsets onApplyWindowInsets(View view, android.view.WindowInsets insets) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    Api30Insets.apply(view, insets);
                } else {
                    view.setPadding(
                            insets.getSystemWindowInsetLeft(),
                            insets.getSystemWindowInsetTop(),
                            insets.getSystemWindowInsetRight(),
                            insets.getSystemWindowInsetBottom());
                }
                return insets;
            }
        });

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(COLOR_BG);
        root.setLayoutDirection(View.LAYOUT_DIRECTION_LOCALE);
        int side = dp(22);
        root.setPadding(side, dp(22), side, dp(28));
        scroll.addView(root, new ScrollView.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT));

        // Brand header.
        TextView title = textView(getString(R.string.app_name), 34f, COLOR_TEXT, true);
        title.setLetterSpacing(0.02f);
        root.addView(title);

        TextView tagline = textView(getString(R.string.main_tagline), 15f, COLOR_MUTED, false);
        tagline.setPadding(0, dp(4), 0, dp(8));
        root.addView(tagline);

        View accent = new View(this);
        accent.setBackground(rounded(COLOR_ACCENT, 0, 0, 3));
        LinearLayout.LayoutParams accentParams = new LinearLayout.LayoutParams(dp(48), dp(4));
        accentParams.setMarginStart(0);
        accentParams.topMargin = dp(6);
        accentParams.bottomMargin = dp(20);
        root.addView(accent, accentParams);

        // Live status card.
        LinearLayout statusCard = card();
        TextView statusTitle = textView(getString(R.string.status_title).toUpperCase(Locale.getDefault()),
                12f, COLOR_ACCENT, true);
        statusTitle.setLetterSpacing(0.08f);
        statusCard.addView(statusTitle);

        enabledValue = textView("", 16f, COLOR_TEXT, true);
        enabledValue.setPadding(0, dp(10), 0, 0);
        statusCard.addView(enabledValue);

        selectedValue = textView("", 16f, COLOR_TEXT, false);
        selectedValue.setPadding(0, dp(4), 0, 0);
        statusCard.addView(selectedValue);

        statusHint = textView("", 13f, COLOR_MUTED, false);
        statusHint.setPadding(0, dp(10), 0, 0);
        statusCard.addView(statusHint);
        root.addView(statusCard);

        // Step 1: enable.
        LinearLayout enableCard = card();
        enableCard.addView(sectionTitle(getString(R.string.step_enable)));
        enableButton = actionButton(getString(R.string.action_enable), true);
        enableButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                openKeyboardSettings();
            }
        });
        enableCard.addView(enableButton);
        root.addView(enableCard);

        // Step 2: select.
        LinearLayout selectCard = card();
        selectCard.addView(sectionTitle(getString(R.string.step_select)));
        TextView pickerHint = textView(getString(R.string.hint_picker), 13f, COLOR_MUTED, false);
        pickerHint.setPadding(0, dp(6), 0, 0);
        selectCard.addView(pickerHint);
        selectButton = actionButton(getString(R.string.action_select), false);
        selectButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                showKeyboardPicker();
            }
        });
        selectCard.addView(selectButton);
        root.addView(selectCard);

        // Step 3: test field.
        LinearLayout testCard = card();
        testCard.addView(sectionTitle(getString(R.string.step_test)));
        testInput = new EditText(this);
        testInput.setHint(R.string.test_hint);
        testInput.setHintTextColor(COLOR_MUTED);
        testInput.setTextColor(COLOR_TEXT);
        testInput.setTextSize(17f);
        testInput.setGravity(Gravity.TOP | Gravity.START);
        testInput.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        testInput.setSingleLine(false);
        testInput.setMinLines(2);
        testInput.setMaxLines(5);
        testInput.setPadding(dp(14), dp(12), dp(14), dp(12));
        testInput.setBackground(rounded(COLOR_FIELD, COLOR_BORDER, 1, 12));
        testInput.setContentDescription(getString(R.string.test_hint));
        LinearLayout.LayoutParams fieldParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        fieldParams.topMargin = dp(12);
        testCard.addView(testInput, fieldParams);
        testButton = actionButton(getString(R.string.action_test), false);
        testButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                focusTestInput();
            }
        });
        testCard.addView(testButton);
        root.addView(testCard);

        TextView privacy = textView(getString(R.string.footer_privacy), 12f, COLOR_MUTED, false);
        privacy.setGravity(Gravity.CENTER_HORIZONTAL);
        privacy.setPadding(0, dp(22), 0, 0);
        root.addView(privacy);

        return scroll;
    }

    private LinearLayout card() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(18), dp(16), dp(18), dp(18));
        card.setBackground(rounded(COLOR_CARD, COLOR_BORDER, 1, 16));
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(14);
        card.setLayoutParams(params);
        return card;
    }

    private TextView sectionTitle(String text) {
        return textView(text, 17f, COLOR_TEXT, true);
    }

    private TextView textView(CharSequence value, float sizeSp, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sizeSp);
        view.setTextColor(color);
        view.setLineSpacing(0f, 1.14f);
        view.setGravity(Gravity.START);
        if (bold) {
            view.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        } else {
            view.setTypeface(Typeface.create("sans-serif", Typeface.NORMAL));
        }
        return view;
    }

    private Button actionButton(String label, boolean primary) {
        Button button = new Button(this);
        button.setText(label);
        button.setTextSize(15f);
        button.setAllCaps(false);
        button.setTextColor(primary ? COLOR_BG : COLOR_TEXT);
        button.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        button.setBackgroundTintList(ColorStateList.valueOf(primary ? COLOR_ACCENT : COLOR_KEY));
        button.setStateListAnimator(null);
        button.setMinHeight(dp(48));
        button.setPadding(dp(18), dp(10), dp(18), dp(10));
        button.setContentDescription(label);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(12);
        button.setLayoutParams(params);
        return button;
    }

    private GradientDrawable rounded(int fill, int strokeColor, int strokeWidthDp, int radiusDp) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setColor(fill);
        drawable.setCornerRadius(dp(radiusDp));
        if (strokeWidthDp > 0) {
            drawable.setStroke(dp(strokeWidthDp), strokeColor);
        }
        return drawable;
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void refreshStatus() {
        if (enabledValue == null || selectedValue == null || statusHint == null) {
            return;
        }
        boolean enabled = ImeStatus.isEnabled(this);
        boolean selected = ImeStatus.isSelected(this);
        enabledValue.setText(enabled ? R.string.status_enabled : R.string.status_disabled);
        enabledValue.setTextColor(enabled ? COLOR_OK : COLOR_WARN);
        selectedValue.setText(selected ? R.string.status_selected : R.string.status_not_selected);
        selectedValue.setTextColor(selected ? COLOR_OK : COLOR_WARN);
        if (enabled && selected) {
            statusHint.setText(R.string.hint_ready);
            statusHint.setTextColor(COLOR_OK);
        } else if (!enabled) {
            statusHint.setText(R.string.hint_settings);
            statusHint.setTextColor(COLOR_MUTED);
        } else {
            statusHint.setText(R.string.hint_picker);
            statusHint.setTextColor(COLOR_MUTED);
        }
        if (enableButton != null) {
            enableButton.setEnabled(!enabled);
            enableButton.setAlpha(enabled ? 0.55f : 1f);
        }
        if (selectButton != null) {
            selectButton.setEnabled(enabled && !selected);
            selectButton.setAlpha((enabled && !selected) ? 1f : 0.55f);
        }
    }

    private void openKeyboardSettings() {
        try {
            startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS));
        } catch (ActivityNotFoundException error) {
            try {
                startActivity(new Intent(Settings.ACTION_SETTINGS));
            } catch (ActivityNotFoundException ignored) {
                // No settings activity is available on this device.
            }
        }
    }

    private void showKeyboardPicker() {
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) {
            try {
                imm.showInputMethodPicker();
                return;
            } catch (RuntimeException ignored) {
                // Some vendor ROMs reject the picker call; open settings instead.
            }
        }
        openKeyboardSettings();
    }

    private void focusTestInput() {
        if (testInput == null) {
            return;
        }
        testInput.requestFocus();
        testInput.setSelection(testInput.getText().length());
        testInput.postDelayed(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null && testInput != null) {
                    imm.showSoftInput(testInput, InputMethodManager.SHOW_IMPLICIT);
                }
            }
        }, 150L);
    }

    @android.annotation.TargetApi(Build.VERSION_CODES.R)
    private static final class Api30Insets {
        static void apply(View view, android.view.WindowInsets insets) {
            android.graphics.Insets bars = insets.getInsets(
                    android.view.WindowInsets.Type.systemBars()
                            | android.view.WindowInsets.Type.displayCutout());
            android.graphics.Insets ime = insets.getInsets(android.view.WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, Math.max(bars.bottom, ime.bottom));
        }
    }
}

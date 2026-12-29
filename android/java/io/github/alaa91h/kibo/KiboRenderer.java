package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;

import static io.github.alaa91h.kibo.KiboKeyboardView.*;

/** Canvas drawing for keys and the six-icon Gboard toolbar. */
final class KiboRenderer {
    private KiboRenderer() {
    }

    static void drawKey(Canvas canvas, Paint keyPaint, Paint pressedKeyPaint,
            Paint accentPaint, Paint pressedAccentPaint, Paint textPaint, Paint iconPaint,
            KiboKeyboardView.Key key, RectF b, boolean active, boolean pill, float density) {
        float radius = pill ? b.height() / 2f : 9f * density;
        Paint fill = key.accent
                ? (active ? pressedAccentPaint : accentPaint)
                : (active ? pressedKeyPaint : keyPaint);
        canvas.drawRoundRect(b, radius, radius, fill);
        int color = KiboKeyboardView.COLOR_TEXT;
        int icon = -1;
        if (key.kind == KIND_SHIFT) {
            icon = KiboIcons.SHIFT;
        } else if (key.kind == KIND_BACKSPACE) {
            icon = KiboIcons.BACKSPACE;
        } else if (key.kind == KIND_ENTER) {
            icon = KiboIcons.ENTER;
        } else if (key.kind == KIND_LANGUAGE) {
            icon = KiboIcons.GLOBE;
        }
        if (icon >= 0) {
            RectF ib = new RectF(b.left + b.width() * 0.22f, b.top + b.height() * 0.20f,
                    b.right - b.width() * 0.22f, b.bottom - b.height() * 0.20f);
            KiboIcons.draw(canvas, iconPaint, icon, ib, color, key.accent ? KiboKeyboardView.COLOR_ACCENT : COLOR_KEY);
            return;
        }
        String label = key.label;
        if (label.startsWith("☺\n")) {
            // Outlined smiley above the comma, matching the reference key
            // instead of the platform's colored emoji glyph.
            float size = b.height() * 0.52f;
            RectF face = new RectF(b.centerX() - size / 2f, b.top + b.height() * 0.10f,
                    b.centerX() + size / 2f, b.top + b.height() * 0.10f + size);
            KiboIcons.draw(canvas, iconPaint, KiboIcons.EMOJI, face, color, fill.getColor());
            textPaint.setColor(color);
            textPaint.setTypeface(Typeface.DEFAULT);
            textPaint.setTextSize(b.height() * 0.25f);
            Paint.FontMetrics commaFm = textPaint.getFontMetrics();
            canvas.drawText(label.substring(2), b.centerX(),
                    b.bottom - b.height() * 0.09f - (commaFm.ascent + commaFm.descent) / 2f,
                    textPaint);
            return;
        }
        textPaint.setColor(color);
        textPaint.setTypeface(Typeface.DEFAULT);
        if (label.indexOf('\n') >= 0) {
            String[] lines = label.split("\n");
            textPaint.setTextSize(b.height() * 0.34f);
            float cx = b.centerX();
            float mid = b.centerY();
            Paint.FontMetrics fm = textPaint.getFontMetrics();
            float line = (fm.descent - fm.ascent) * 0.92f;
            canvas.drawText(lines[0], cx, mid - line * 0.45f - (fm.ascent + fm.descent) / 2f, textPaint);
            if (lines.length > 1) {
                canvas.drawText(lines[1], cx, mid + line * 0.65f - (fm.ascent + fm.descent) / 2f, textPaint);
            }
            return;
        }
        int length = label.length();
        float size = b.height() * (length == 1 ? 0.43f : length <= 2 ? 0.30f : length <= 4 ? 0.25f : 0.20f);
        if (key.kind == KIND_SYMBOLS || key.kind == KIND_SYMBOLS_SECOND
                || key.kind == KIND_SYMBOLS_FIRST) {
            size = b.height() * 0.27f;
        }
        textPaint.setTextSize(Math.max(9f * density, size));
        if (length > 1 && key.kind != KIND_SYMBOLS && key.kind != KIND_SYMBOLS_SECOND
                && key.kind != KIND_SYMBOLS_FIRST) {
            textPaint.setTypeface(Typeface.DEFAULT_BOLD);
        }
        Paint.FontMetrics fm = textPaint.getFontMetrics();
        canvas.drawText(label, b.centerX(),
                b.centerY() - (fm.ascent + fm.descent) / 2f, textPaint);
    }

    static void drawToolbar(Canvas canvas, Paint iconPaint, Paint highlightPaint,
            RectF toolbarRect, int pressedTool, int insetLeft, int insetTop, int insetRight,
            int width, float density, boolean rtl) {
        float toolbarHeight = 42f * density;
        float height = toolbarHeight;
        float top = insetTop + 2f * density;
        toolbarRect.set(insetLeft, top, width - insetRight, top + height);
        float cell = toolbarRect.width() / KiboKeyboardView.TOOL_ICONS.length;
        RectF iconBounds = new RectF();
        int count = KiboKeyboardView.TOOL_ICONS.length;
        for (int i = 0; i < count; i++) {
            int slot = rtl ? count - 1 - i : i;
            float cx = toolbarRect.left + cell * (slot + 0.5f);
            if (pressedTool == i) {
                canvas.drawCircle(cx, toolbarRect.centerY(), height * 0.38f, highlightPaint);
            }
            float half = 15f * density;
            iconBounds.set(cx - half, toolbarRect.centerY() - half,
                    cx + half, toolbarRect.centerY() + half);
            KiboIcons.draw(canvas, iconPaint, KiboKeyboardView.TOOL_ICONS[i], iconBounds, COLOR_TEXT, COLOR_BG);
        }
    }

}

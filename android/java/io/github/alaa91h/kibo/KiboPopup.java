package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/**
 * Gboard-style punctuation popup: a rounded dark card with 8 columns and
 * 2 rows of symbols. The highlighted symbol gets a light-blue circle.
 */
final class KiboPopup {
    static final String[] SYMBOLS = {
            "&", "%", "+", "\"", "-", ":", "'", "@",
            ";", "/", "(", ")", "#", "!", "؟", "?"
    };
    private static final float PAD_DP = 14f;
    private static final float CARD_RADIUS_DP = 22f;
    private static final float SELECTED_RADIUS = 0.42f;

    private KiboPopup() {
    }

    static float cell(int width, float density) {
        return Math.min((width - 48f * density) / 8f, 48f * density);
    }

    static void rect(RectF out, int width, int height, int insetTop, int insetBottom,
            float toolbarHeight, float density, float cell) {
        float pad = PAD_DP * density;
        float w = cell * 8f + pad * 2f;
        float h = cell * 2f + pad * 2f;
        float cx = width / 2f;
        float cy = insetTop + toolbarHeight
                + (height - insetTop - insetBottom - toolbarHeight) * 0.42f;
        out.set(cx - w / 2f, cy - h / 2f, cx + w / 2f, cy + h / 2f);
    }

    static int hit(float x, float y, RectF rect, float cell, float density) {
        float pad = PAD_DP * density;
        float col = (x - rect.left - pad) / cell;
        float row = (y - rect.top - pad) / cell;
        if (!rect.contains(x, y) || col < 0f || row < 0f) {
            return -1;
        }
        int c = (int) col;
        int r = (int) row;
        return r <= 1 && c >= 0 && c < 8 ? r * 8 + c : -1;
    }

    static void draw(Canvas canvas, Paint text, Paint selected, Paint card, RectF rect,
            float cell, int selectedIndex, float density) {
        canvas.drawRoundRect(rect, CARD_RADIUS_DP * density, CARD_RADIUS_DP * density, card);
        float pad = PAD_DP * density;
        text.setTextSize(21f * density);
        text.setTypeface(android.graphics.Typeface.DEFAULT);
        Paint.FontMetrics fm = text.getFontMetrics();
        for (int i = 0; i < SYMBOLS.length; i++) {
            float x = rect.left + pad + cell * (i % 8 + 0.5f);
            float y = rect.top + pad + cell * (i / 8 + 0.5f);
            if (i == selectedIndex) {
                canvas.drawCircle(x, y, cell * SELECTED_RADIUS, selected);
                text.setColor(android.graphics.Color.rgb(0, 0, 0));
            } else {
                text.setColor(android.graphics.Color.rgb(242, 242, 242));
            }
            canvas.drawText(SYMBOLS[i], x, y - (fm.ascent + fm.descent) / 2f, text);
        }
    }
}

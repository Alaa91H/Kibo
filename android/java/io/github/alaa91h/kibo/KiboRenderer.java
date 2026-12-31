package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/**
 * TextView-free Canvas renderer for Kibo's Gboard-style keyboard. All labels
 * are drawn with dedicated Paint objects; hot paths reuse them without
 * allocations where possible.
 */
final class KiboRenderer {
    static final int COLOR_BG = 0xFF000000;
    static final int COLOR_KEY = 0xFF1E1E22;
    static final int COLOR_ACCENT = 0xFF3D5A63;
    static final int COLOR_TEXT = 0xFFF2F2F2;
    static final int COLOR_LIGHT = 0xFF9AD9F7;
    static final int COLOR_MUTED = 0xFF8A8F98;
    static final int COLOR_DIM = 0xFF5C6068;
    static final int COLOR_CARD = 0xFF19191D;
    static final int COLOR_PANEL = 0xFF141418;
    static final int COLOR_BORDER = 0xFF2B2B31;
    static final int COLOR_DARK_TEXT = 0xFF11161A;

    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint label = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint icon = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint accent = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF scratch = new RectF();

    KiboRenderer() {
        stroke.setStyle(Paint.Style.STROKE);
        stroke.setStrokeCap(Paint.Cap.ROUND);
        label.setTextAlign(Paint.Align.CENTER);
        label.setSubpixelText(true);
        accent.setColor(COLOR_ACCENT);
    }

    void drawKeyboardBackground(Canvas c, int w, int h) {
        c.drawColor(COLOR_BG);
    }

    void drawRoundRect(Canvas c, RectF r, float radius, int color) {
        fill.setColor(color);
        c.drawRoundRect(r, radius, radius, fill);
    }

    void drawRoundRect(Canvas c, float left, float top, float right, float bottom,
            float radius, int color) {
        fill.setColor(color);
        c.drawRoundRect(left, top, right, bottom, radius, radius, fill);
    }

    void drawFrame(Canvas c, RectF r, float radius, int fillColor, int strokeColor, float width) {
        drawRoundRect(c, r, radius, fillColor);
        stroke.setColor(strokeColor);
        stroke.setStrokeWidth(width);
        c.drawRoundRect(r, radius, radius, stroke);
    }

    void drawCircle(Canvas c, float cx, float cy, float radius, int color) {
        fill.setColor(color);
        c.drawCircle(cx, cy, radius, fill);
    }

    void drawText(Canvas c, String text, float x, float baseline, float sizePx, int color,
            Paint.Align align, boolean bold) {
        label.setColor(color);
        label.setTextSize(sizePx);
        label.setTextAlign(align);
        label.setFakeBoldText(bold);
        c.drawText(text, x, baseline, label);
        label.setFakeBoldText(false);
        label.setTextAlign(Paint.Align.CENTER);
    }

    float measureText(String text, float sizePx, boolean bold) {
        label.setTextSize(sizePx);
        label.setFakeBoldText(bold);
        float width = label.measureText(text);
        label.setFakeBoldText(false);
        return width;
    }

    float lineHeight(float sizePx) {
        label.setTextSize(sizePx);
        Paint.FontMetrics fm = label.getFontMetrics();
        return fm.descent - fm.ascent;
    }

    float ascent(float sizePx) {
        label.setTextSize(sizePx);
        return label.getFontMetrics().ascent;
    }

    int breakText(String text, float sizePx, float maxWidthPx, float[] measured) {
        label.setTextSize(sizePx);
        label.setFakeBoldText(false);
        return label.breakText(text, true, maxWidthPx, measured);
    }

    /** Y baseline that vertically centers text in the given rect. */
    float centeredBaseline(RectF r, float sizePx) {
        label.setTextSize(sizePx);
        Paint.FontMetrics fm = label.getFontMetrics();
        return r.centerY() - (fm.ascent + fm.descent) / 2f;
    }

    void drawIcon(Canvas c, int iconId, RectF box, int color, int bg) {
        KiboIcons.draw(c, icon, iconId, box, color, bg);
    }

    /**
     * Draws a rounded key. selected=true marks an action that is currently
     * active (caps lock, arrows in select mode, clipboard pause toggle).
     */
    void drawKey(Canvas c, RectF r, String text, int kind, float radiusPx, float textSizePx,
                 boolean selected, boolean shiftActive, boolean accentKey) {
        int bg = accentKey ? COLOR_ACCENT : COLOR_KEY;
        int fg = COLOR_TEXT;
        if (selected || (shiftActive && kind == KiboKeyboardView.KIND_SHIFT)) {
            bg = COLOR_LIGHT;
            fg = COLOR_DARK_TEXT;
        }
        drawRoundRect(c, r, radiusPx, bg);
        float iconBoxSize = r.height() * 0.66f;
        float cx = r.centerX();
        float cy = r.centerY();
        if (kind == KiboKeyboardView.KIND_SHIFT) {
            scratch.set(cx - iconBoxSize * 0.5f, cy - iconBoxSize * 0.5f,
                    cx + iconBoxSize * 0.5f, cy + iconBoxSize * 0.5f);
            KiboIcons.draw(c, icon, KiboIcons.SHIFT, scratch, fg, bg);
        } else if (kind == KiboKeyboardView.KIND_BACKSPACE) {
            scratch.set(cx - iconBoxSize * 0.5f, cy - iconBoxSize * 0.5f,
                    cx + iconBoxSize * 0.5f, cy + iconBoxSize * 0.5f);
            KiboIcons.draw(c, icon, KiboIcons.BACKSPACE, scratch, fg, bg);
        } else if (kind == KiboKeyboardView.KIND_ENTER) {
            scratch.set(r.left + r.width() * 0.24f, r.top + r.height() * 0.10f,
                    r.right - r.width() * 0.24f, r.bottom - r.height() * 0.10f);
            KiboIcons.draw(c, icon, KiboIcons.ENTER, scratch, fg, bg);
            if (text != null && !text.isEmpty()) {
                drawText(c, text, cx, r.bottom - r.height() * 0.14f,
                        textSizePx * 0.38f, fg, Paint.Align.CENTER, false);
            }
        } else if (text != null && !text.isEmpty()) {
            if (text.indexOf('\n') >= 0) {
                String[] parts = text.split("\n", 2);
                float size = textSizePx * 0.62f;
                float lineH = lineHeight(size);
                float base = r.centerY() - lineH * 0.94f;
                drawText(c, parts[0], cx, base, size, fg, Paint.Align.CENTER, false);
                drawText(c, parts[1], cx, base + lineH, size, fg, Paint.Align.CENTER, false);
            } else {
                drawText(c, text, cx, centeredBaseline(r, textSizePx), textSizePx, fg,
                        Paint.Align.CENTER, text.length() == 1);
            }
        }
    }

    /** Small key used by the custom text-editing and panel bottom rows. */
    void drawSimpleKey(Canvas c, RectF r, String text, int iconId, boolean accentKey,
                       boolean selected, float radiusPx, float textSizePx, float iconBoxPx) {
        int bg = accentKey ? COLOR_ACCENT : COLOR_KEY;
        int fg = COLOR_TEXT;
        if (selected) {
            bg = COLOR_LIGHT;
            fg = COLOR_DARK_TEXT;
        }
        drawRoundRect(c, r, radiusPx, bg);
        if (iconId >= 0) {
            float size = iconBoxPx > 0f ? iconBoxPx : Math.min(r.width(), r.height()) * 0.72f;
            float cx = r.centerX();
            float cy = r.centerY();
            scratch.set(cx - size * 0.5f, cy - size * 0.5f, cx + size * 0.5f, cy + size * 0.5f);
            KiboIcons.draw(c, icon, iconId, scratch, fg, bg);
        } else if (text != null && !text.isEmpty()) {
            float size = fitText(text, textSizePx, Math.max(8f, r.width() - 12f));
            drawText(c, text, r.centerX(), centeredBaseline(r, size), size, fg,
                    Paint.Align.CENTER, false);
        }
    }

    float fitText(String text, float preferredPx, float maxWidthPx) {
        label.setTextSize(preferredPx);
        float width = label.measureText(text);
        if (width <= maxWidthPx || width <= 0f) {
            return preferredPx;
        }
        return Math.max(8f, preferredPx * maxWidthPx / width);
    }

    void drawIconButton(Canvas c, float cx, float cy, float radius, int iconId, int bg, int fg) {
        drawCircle(c, cx, cy, radius, bg);
        scratch.set(cx - radius * 1.05f, cy - radius * 0.86f,
                cx + radius * 1.05f, cy + radius * 0.86f);
        KiboIcons.draw(c, icon, iconId, scratch, fg, bg);
    }

    /**
     * Draws the Gboard-style top toolbar. Icons stay in the same left-to-right
     * order for Arabic and English (like Gboard); when closeMode is true the
     * first slot becomes the circular X close button at the top-left corner.
     */
    void drawToolbar(Canvas c, RectF bar, boolean closeMode, boolean clipboardActive) {
        int[] icons = {KiboIcons.GRID, KiboIcons.CLIPBOARD, KiboIcons.CURSOR,
                KiboIcons.TRANSLATE, KiboIcons.EMOJI, KiboIcons.SETTINGS};
        float slot = bar.width() / icons.length;
        float cy = bar.centerY();
        float radius = Math.min(slot, bar.height()) * 0.36f;
        for (int i = 0; i < icons.length; i++) {
            float cx = bar.left + slot * (i + 0.5f);
            if (i == 0 && closeMode) {
                drawIconButton(c, cx, cy, radius, KiboIcons.CLOSE, COLOR_ACCENT, COLOR_TEXT);
            } else if (i == 1 && clipboardActive) {
                drawIconButton(c, cx, cy, radius, icons[i], COLOR_ACCENT, COLOR_TEXT);
            } else {
                scratch.set(cx - radius * 1.20f, cy - radius,
                        cx + radius * 1.20f, cy + radius);
                KiboIcons.draw(c, icon, icons[i], scratch, COLOR_TEXT, COLOR_BG);
            }
        }
    }
}

package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;

/**
 * Vector icons drawn with Canvas for the Gboard-style toolbar, page controls
 * and the shift/backspace/enter keys. No image or AndroidX dependency.
 */
final class KiboIcons {
    static final int GRID = 0;
    static final int CLIPBOARD = 1;
    static final int CURSOR = 2;
    static final int TRANSLATE = 3;
    static final int EMOJI = 4;
    static final int SETTINGS = 5;
    static final int GLOBE = 6;
    static final int SHIFT = 7;
    static final int BACKSPACE = 8;
    static final int ENTER = 9;
    static final int CLOSE = 10;
    static final int CHEVRON_LEFT = 11;
    static final int CHEVRON_RIGHT = 12;
    static final int CHEVRON_UP = 13;
    static final int CHEVRON_DOWN = 14;
    static final int HOME = 15;
    static final int END = 16;
    static final int PIN = 17;
    static final int TRASH = 18;
    static final int EDIT = 19;
    static final int TOGGLE_ON = 20;
    static final int TOGGLE_OFF = 21;
    static final int SEARCH = 22;
    static final int CLOCK = 23;

    private KiboIcons() {
    }

    static void draw(Canvas c, Paint p, int icon, RectF b, int color, int bg) {
        float cx = b.centerX();
        float cy = b.centerY();
        float r = Math.min(b.width(), b.height()) * 0.36f;
        p.setColor(color);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeJoin(Paint.Join.ROUND);
        p.setStrokeWidth(Math.max(1.6f, r * 0.20f));
        switch (icon) {
            case GRID:
                p.setStyle(Paint.Style.FILL);
                float s = r * 0.78f;
                for (int row = 0; row < 2; row++) {
                    for (int col = 0; col < 2; col++) {
                        float left = cx + (col == 0 ? -s - r * 0.16f : r * 0.16f);
                        float top = cy + (row == 0 ? -s - r * 0.16f : r * 0.16f);
                        c.drawRoundRect(new RectF(left, top, left + s, top + s),
                                s * 0.30f, s * 0.30f, p);
                    }
                }
                break;
            case CLIPBOARD:
                c.drawRoundRect(new RectF(cx - r * 0.72f, cy - r * 0.62f,
                        cx + r * 0.72f, cy + r * 0.95f), r * 0.22f, r * 0.22f, p);
                p.setStyle(Paint.Style.FILL);
                c.drawRoundRect(new RectF(cx - r * 0.36f, cy - r * 0.92f,
                        cx + r * 0.36f, cy - r * 0.42f), r * 0.16f, r * 0.16f, p);
                p.setStyle(Paint.Style.STROKE);
                c.drawLine(cx - r * 0.38f, cy + r * 0.05f, cx + r * 0.38f, cy + r * 0.05f, p);
                c.drawLine(cx - r * 0.38f, cy + r * 0.48f, cx + r * 0.20f, cy + r * 0.48f, p);
                break;
            case CURSOR:
                p.setStyle(Paint.Style.FILL);
                Path left = new Path();
                left.moveTo(cx - r * 1.15f, cy);
                left.lineTo(cx - r * 0.58f, cy - r * 0.42f);
                left.lineTo(cx - r * 0.58f, cy + r * 0.42f);
                left.close();
                c.drawPath(left, p);
                Path right = new Path();
                right.moveTo(cx + r * 1.15f, cy);
                right.lineTo(cx + r * 0.58f, cy - r * 0.42f);
                right.lineTo(cx + r * 0.58f, cy + r * 0.42f);
                right.close();
                c.drawPath(right, p);
                p.setStyle(Paint.Style.STROKE);
                c.drawLine(cx, cy - r * 0.95f, cx, cy + r * 0.95f, p);
                c.drawLine(cx - r * 0.22f, cy - r * 0.90f, cx + r * 0.22f, cy - r * 0.90f, p);
                c.drawLine(cx - r * 0.22f, cy + r * 0.90f, cx + r * 0.22f, cy + r * 0.90f, p);
                break;
            case TRANSLATE:
                RectF tileA = new RectF(cx - r * 1.10f, cy - r * 0.95f,
                        cx - r * 0.02f, cy + r * 0.10f);
                RectF tileB = new RectF(cx - r * 0.10f, cy - r * 0.05f,
                        cx + r * 1.10f, cy + r * 1.00f);
                c.drawRoundRect(tileA, r * 0.22f, r * 0.22f, p);
                c.drawRoundRect(tileB, r * 0.22f, r * 0.22f, p);
                p.setStyle(Paint.Style.FILL);
                p.setTextAlign(Paint.Align.CENTER);
                p.setTextSize(r * 0.92f);
                p.setFakeBoldText(true);
                Paint.FontMetrics fm = p.getFontMetrics();
                c.drawText("G", tileA.centerX(), tileA.centerY() - (fm.ascent + fm.descent) / 2f, p);
                p.setStrokeWidth(Math.max(1.3f, r * 0.15f));
                p.setStyle(Paint.Style.STROKE);
                float bx = tileB.centerX();
                float by = tileB.centerY();
                c.drawLine(bx - r * 0.52f, by - r * 0.28f, bx + r * 0.52f, by - r * 0.28f, p);
                c.drawLine(bx, by - r * 0.58f, bx, by + r * 0.52f, p);
                c.drawLine(bx - r * 0.50f, by + r * 0.16f, bx + r * 0.46f, by + r * 0.16f, p);
                c.drawLine(bx - r * 0.38f, by + r * 0.56f, bx + r * 0.32f, by + r * 0.02f, p);
                p.setFakeBoldText(false);
                break;
            case EMOJI:
                c.drawCircle(cx, cy, r * 0.98f, p);
                p.setStyle(Paint.Style.FILL);
                c.drawCircle(cx - r * 0.34f, cy - r * 0.24f, r * 0.14f, p);
                c.drawCircle(cx + r * 0.34f, cy - r * 0.24f, r * 0.14f, p);
                p.setStyle(Paint.Style.STROKE);
                c.drawArc(new RectF(cx - r * 0.50f, cy - r * 0.34f,
                        cx + r * 0.50f, cy + r * 0.64f), 16f, 148f, false, p);
                break;
            case SETTINGS:
                p.setStyle(Paint.Style.FILL);
                c.drawCircle(cx, cy, r * 0.72f, p);
                p.setStrokeWidth(r * 0.50f);
                for (int i = 0; i < 8; i++) {
                    double a = Math.PI * i / 4.0;
                    float cos = (float) Math.cos(a);
                    float sin = (float) Math.sin(a);
                    c.drawLine(cx + cos * r * 0.62f, cy + sin * r * 0.62f,
                            cx + cos * r * 0.98f, cy + sin * r * 0.98f, p);
                }
                p.setColor(bg);
                c.drawCircle(cx, cy, r * 0.32f, p);
                break;
            case GLOBE:
                c.drawCircle(cx, cy, r, p);
                c.drawOval(new RectF(cx - r * 0.46f, cy - r, cx + r * 0.46f, cy + r), p);
                c.drawLine(cx - r, cy, cx + r, cy, p);
                c.drawLine(cx - r * 0.80f, cy - r * 0.48f, cx + r * 0.80f, cy - r * 0.48f, p);
                c.drawLine(cx - r * 0.80f, cy + r * 0.48f, cx + r * 0.80f, cy + r * 0.48f, p);
                break;
            case SHIFT:
                // Gboard shift/caps-lock icon: solid up arrow above a baseline bar.
                p.setStyle(Paint.Style.FILL);
                Path arrow = new Path();
                arrow.moveTo(cx, cy - r * 1.05f);
                arrow.lineTo(cx + r * 0.95f, cy - r * 0.10f);
                arrow.lineTo(cx + r * 0.42f, cy - r * 0.10f);
                arrow.lineTo(cx + r * 0.42f, cy + r * 0.52f);
                arrow.lineTo(cx - r * 0.42f, cy + r * 0.52f);
                arrow.lineTo(cx - r * 0.42f, cy - r * 0.10f);
                arrow.lineTo(cx - r * 0.95f, cy - r * 0.10f);
                arrow.close();
                c.drawPath(arrow, p);
                c.drawRoundRect(new RectF(cx - r * 0.62f, cy + r * 0.74f,
                        cx + r * 0.62f, cy + r * 0.98f), r * 0.12f, r * 0.12f, p);
                break;
            case BACKSPACE:
                Path box = new Path();
                box.moveTo(cx - r * 1.05f, cy);
                box.lineTo(cx - r * 0.42f, cy - r * 0.82f);
                box.lineTo(cx + r * 1.02f, cy - r * 0.82f);
                box.lineTo(cx + r * 1.02f, cy + r * 0.82f);
                box.lineTo(cx - r * 0.42f, cy + r * 0.82f);
                box.close();
                c.drawPath(box, p);
                c.drawLine(cx - r * 0.14f, cy - r * 0.36f, cx + r * 0.42f, cy + r * 0.36f, p);
                c.drawLine(cx + r * 0.42f, cy - r * 0.36f, cx - r * 0.14f, cy + r * 0.36f, p);
                break;
            case ENTER:
                Path hook = new Path();
                hook.moveTo(cx + r * 0.98f, cy - r * 0.76f);
                hook.lineTo(cx + r * 0.98f, cy + r * 0.06f);
                hook.lineTo(cx - r * 0.80f, cy + r * 0.06f);
                c.drawPath(hook, p);
                c.drawLine(cx - r * 0.38f, cy - r * 0.42f, cx - r * 0.84f, cy + r * 0.06f, p);
                c.drawLine(cx - r * 0.38f, cy + r * 0.54f, cx - r * 0.84f, cy + r * 0.06f, p);
                break;
            case CLOSE:
                c.drawLine(cx - r * 0.70f, cy - r * 0.70f, cx + r * 0.70f, cy + r * 0.70f, p);
                c.drawLine(cx + r * 0.70f, cy - r * 0.70f, cx - r * 0.70f, cy + r * 0.70f, p);
                break;
            case CHEVRON_LEFT:
                p.setStrokeWidth(Math.max(1.8f, r * 0.22f));
                c.drawLine(cx + r * 0.35f, cy - r * 0.68f, cx - r * 0.32f, cy, p);
                c.drawLine(cx - r * 0.32f, cy, cx + r * 0.35f, cy + r * 0.68f, p);
                break;
            case CHEVRON_RIGHT:
                p.setStrokeWidth(Math.max(1.8f, r * 0.22f));
                c.drawLine(cx - r * 0.35f, cy - r * 0.68f, cx + r * 0.32f, cy, p);
                c.drawLine(cx + r * 0.32f, cy, cx - r * 0.35f, cy + r * 0.68f, p);
                break;
            case CHEVRON_UP:
                p.setStrokeWidth(Math.max(1.8f, r * 0.22f));
                c.drawLine(cx - r * 0.68f, cy + r * 0.35f, cx, cy - r * 0.32f, p);
                c.drawLine(cx, cy - r * 0.32f, cx + r * 0.68f, cy + r * 0.35f, p);
                break;
            case CHEVRON_DOWN:
                p.setStrokeWidth(Math.max(1.8f, r * 0.22f));
                c.drawLine(cx - r * 0.68f, cy - r * 0.35f, cx, cy + r * 0.32f, p);
                c.drawLine(cx, cy + r * 0.32f, cx + r * 0.68f, cy - r * 0.35f, p);
                break;
            case HOME:
                c.drawLine(cx - r * 0.62f, cy - r * 0.68f, cx - r * 0.62f, cy + r * 0.68f, p);
                c.drawLine(cx + r * 0.62f, cy - r * 0.62f, cx - r * 0.30f, cy, p);
                c.drawLine(cx - r * 0.30f, cy, cx + r * 0.62f, cy + r * 0.62f, p);
                break;
            case END:
                c.drawLine(cx + r * 0.62f, cy - r * 0.68f, cx + r * 0.62f, cy + r * 0.68f, p);
                c.drawLine(cx - r * 0.62f, cy - r * 0.62f, cx + r * 0.30f, cy, p);
                c.drawLine(cx + r * 0.30f, cy, cx - r * 0.62f, cy + r * 0.62f, p);
                break;
            case PIN:
                p.setStyle(Paint.Style.FILL);
                Path pin = new Path();
                pin.moveTo(cx - r * 0.72f, cy - r * 0.82f);
                pin.lineTo(cx + r * 0.72f, cy - r * 0.82f);
                pin.lineTo(cx + r * 0.72f, cy - r * 0.60f);
                pin.lineTo(cx + r * 0.20f, cy - r * 0.25f);
                pin.lineTo(cx + r * 0.20f, cy + r * 0.35f);
                pin.lineTo(cx - r * 0.20f, cy + r * 0.35f);
                pin.lineTo(cx - r * 0.20f, cy - r * 0.25f);
                pin.lineTo(cx - r * 0.72f, cy - r * 0.60f);
                pin.close();
                c.drawPath(pin, p);
                p.setStyle(Paint.Style.STROKE);
                p.setStrokeWidth(Math.max(1.4f, r * 0.16f));
                c.drawLine(cx, cy + r * 0.30f, cx, cy + r * 0.95f, p);
                break;
            case TRASH:
                c.drawLine(cx - r * 0.78f, cy - r * 0.55f, cx + r * 0.78f, cy - r * 0.55f, p);
                c.drawLine(cx - r * 0.28f, cy - r * 0.80f, cx + r * 0.28f, cy - r * 0.80f, p);
                Path bin = new Path();
                bin.moveTo(cx - r * 0.58f, cy - r * 0.42f);
                bin.lineTo(cx - r * 0.44f, cy + r * 0.85f);
                bin.lineTo(cx + r * 0.44f, cy + r * 0.85f);
                bin.lineTo(cx + r * 0.58f, cy - r * 0.42f);
                c.drawPath(bin, p);
                c.drawLine(cx - r * 0.20f, cy - r * 0.18f, cx - r * 0.14f, cy + r * 0.58f, p);
                c.drawLine(cx + r * 0.20f, cy - r * 0.18f, cx + r * 0.14f, cy + r * 0.58f, p);
                break;
            case EDIT:
                Path pencil = new Path();
                pencil.moveTo(cx - r * 0.72f, cy + r * 0.72f);
                pencil.lineTo(cx - r * 0.60f, cy + r * 0.28f);
                pencil.lineTo(cx + r * 0.45f, cy - r * 0.78f);
                pencil.lineTo(cx + r * 0.78f, cy - r * 0.45f);
                pencil.lineTo(cx - r * 0.28f, cy + r * 0.60f);
                pencil.close();
                c.drawPath(pencil, p);
                c.drawLine(cx - r * 0.60f, cy + r * 0.28f, cx - r * 0.28f, cy + r * 0.60f, p);
                break;
            case TOGGLE_ON:
            case TOGGLE_OFF:
                c.drawRoundRect(new RectF(cx - r, cy - r * 0.52f,
                        cx + r, cy + r * 0.52f), r * 0.52f, r * 0.52f, p);
                p.setStyle(Paint.Style.FILL);
                float knobX = icon == TOGGLE_ON ? cx + r * 0.48f : cx - r * 0.48f;
                c.drawCircle(knobX, cy, r * 0.32f, p);
                break;
            case SEARCH:
                c.drawCircle(cx - r * 0.18f, cy - r * 0.18f, r * 0.55f, p);
                c.drawLine(cx + r * 0.22f, cy + r * 0.22f, cx + r * 0.82f, cy + r * 0.82f, p);
                break;
            case CLOCK:
                c.drawCircle(cx, cy, r * 0.85f, p);
                c.drawLine(cx, cy, cx, cy - r * 0.52f, p);
                c.drawLine(cx, cy, cx + r * 0.40f, cy + r * 0.18f, p);
                break;
            default:
                break;
        }
        p.setFakeBoldText(false);
    }
}

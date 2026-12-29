package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;

/**
 * Vector icons drawn with Canvas for the Gboard-style toolbar, bottom-row
 * globe and the shift/backspace/enter keys. No image or AndroidX dependency.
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
                p.setStyle(Paint.Style.FILL);
                Path arrow = new Path();
                arrow.moveTo(cx, cy - r);
                arrow.lineTo(cx + r, cy);
                arrow.lineTo(cx + r * 0.44f, cy);
                arrow.lineTo(cx + r * 0.44f, cy + r * 0.90f);
                arrow.lineTo(cx - r * 0.44f, cy + r * 0.90f);
                arrow.lineTo(cx - r * 0.44f, cy);
                arrow.lineTo(cx - r, cy);
                arrow.close();
                c.drawPath(arrow, p);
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
            default:
                break;
        }
        p.setFakeBoldText(false);
    }
}

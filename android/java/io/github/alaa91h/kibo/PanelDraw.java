package io.github.alaa91h.kibo;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import java.util.ArrayList;
import java.util.List;

/** Shared drawing helpers for the clipboard and emoji panels. */
final class PanelDraw {
    private PanelDraw() {
    }

    static float clamp(float value, float min, float max) {
        if (value < min) {
            return min;
        }
        if (value > max) {
            return max;
        }
        return value;
    }

    static void drawCenteredMessage(Renderer renderer, Canvas c, float density,
            String title, String subtitle, RectF region) {
        float cy = region.centerY();
        if (subtitle == null) {
            renderer.drawText(c, title, region.centerX(), cy, 15f * density,
                    Renderer.COLOR_MUTED, Paint.Align.CENTER, false);
            return;
        }
        renderer.drawText(c, title, region.centerX(), cy - 6f * density, 16f * density,
                Renderer.COLOR_MUTED, Paint.Align.CENTER, true);
        renderer.drawText(c, subtitle, region.centerX(), cy + 20f * density, 13f * density,
                Renderer.COLOR_DIM, Paint.Align.CENTER, false);
    }

    static List<String> wrapText(Renderer renderer, String raw, float maxWidth,
            float sizePx, int maxLines) {
        List<String> lines = new ArrayList<>();
        String text = raw == null ? "" : raw.replace('\n', ' ').trim();
        if (text.isEmpty()) {
            lines.add("");
            return lines;
        }
        float[] measured = new float[1];
        int start = 0;
        while (start < text.length() && lines.size() < maxLines) {
            int count = renderer.breakText(text.substring(start), sizePx, maxWidth, measured);
            if (count <= 0) {
                count = 1;
            }
            String line = text.substring(start, start + count);
            start += count;
            if (lines.size() == maxLines - 1 && start < text.length()) {
                String ellipsis = "…";
                while (line.length() > 0
                        && renderer.measureText(line + ellipsis, sizePx, false) > maxWidth) {
                    line = line.substring(0, line.length() - 1);
                }
                line = line + ellipsis;
                start = text.length();
            }
            lines.add(line);
        }
        if (lines.isEmpty()) {
            lines.add("");
        }
        return lines;
    }

    static String tailFit(Renderer renderer, String text, float sizePx, float maxWidth) {
        String value = text;
        while (value.length() > 1 && renderer.measureText(value, sizePx, false) > maxWidth) {
            int cut = Character.offsetByCodePoints(value, 0, 1);
            value = value.substring(cut);
        }
        return value;
    }
}

package io.github.alaa91h.kibo;

import static io.github.alaa91h.kibo.KeyboardView.*;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/** Key-row geometry and the toolbar, menu and text-editing page drawing. */
final class KeyboardPages {
    private final KeyboardView v;
    private final Renderer renderer;
    private final RectF tmpRect = new RectF();

    KeyboardPages(KeyboardView view, Renderer renderer) {
        this.v = view;
        this.renderer = renderer;
    }

    private int getWidth() { return v.getWidth(); }
    private int getHeight() { return v.getHeight(); }
    private float density() { return v.density(); }
    private float gap() { return v.gap(); }
    private float toolbarHeight() { return v.toolbarHeight(); }
    private float headerHeight() { return v.headerHeight(); }
    private float textBarHeight() { return v.textBarHeight(); }
    private Hit addHit(int action, String text, long id, int index, RectF r) {
        return v.addHit(action, text, id, index, r);
    }
    private Hit addHit(int action, String text, long id, int index,
            float left, float top, float right, float bottom) {
        return v.addHit(action, text, id, index, left, top, right, bottom);
    }

    float pageHeightDp() {
        if (v.page == PAGE_CLIP_EDIT) {
            return CLIP_EDIT_HEIGHT_DP;
        }
        if (v.page == PAGE_MENU || v.page == PAGE_CLIPBOARD || v.page == PAGE_EDIT || v.page == PAGE_EMOJI) {
            return PANEL_HEIGHT_DP;
        }
        if (v.page == PAGE_EMOJI_SEARCH) {
            return SEARCH_HEIGHT_DP;
        }
        return KEY_HEIGHT_DP;
    }

    float keyAreaTop() {
        float d = density();
        if (v.page == PAGE_CLIP_EDIT) {
            return v.insetTop + headerHeight() + textBarHeight() + 2f * d;
        }
        if (v.page == PAGE_EMOJI_SEARCH) {
            return v.insetTop + toolbarHeight() + SEARCH_RESULTS_DP * d;
        }
        return v.insetTop + toolbarHeight();
    }

    Key[][] keyRows() {
        switch (v.page) {
            case PAGE_LETTERS:
            case PAGE_SYMBOLS_1:
            case PAGE_SYMBOLS_2:
                return Layouts.rows(v.getContext(), v.page, v.arabic, v.shifted, v.inputMode);
            case PAGE_EMOJI_SEARCH:
                return v.searchSymbols
                        ? Layouts.searchSymbolRows(v.getContext(), v.arabic, v.inputMode)
                        : Layouts.searchRows(v.getContext(), v.arabic, v.shifted, v.inputMode);
            case PAGE_CLIP_EDIT:
                return v.editSymbols
                        ? Layouts.rows(v.getContext(), PAGE_SYMBOLS_1, v.arabic, false, v.inputMode)
                        : Layouts.rows(v.getContext(), PAGE_LETTERS, v.arabic, v.shifted, v.inputMode);
            default:
                return null;
        }
    }

    private float rowWidth(Key[][] layout, int row) {
        float total = 0f;
        for (Key key : layout[row]) {
            total += key.weight;
        }
        return Math.max(1f, total);
    }

    private RectF keyRect(Key[][] layout, int row, int col, RectF out) {
        float g = gap();
        int rows = layout.length;
        float width = Math.max(1f, getWidth() - v.insetLeft - v.insetRight - g * 2f);
        float unit = width / rowWidth(layout, row);
        float left = v.insetLeft + g;
        for (int i = 0; i < col; i++) {
            left += layout[row][i].weight * unit;
        }
        float topArea = keyAreaTop();
        float available = Math.max(1f, getHeight() - topArea - v.insetBottom - g * (rows + 1));
        float height = available / rows;
        float top = topArea + g + row * (height + g);
        float right = left + layout[row][col].weight * unit - g;
        out.set(left, top, Math.max(left + 1f, right), top + height);
        return out;
    }

    void drawToolbarPages(Canvas c) {
        v.toolbarRect.set(v.insetLeft, v.insetTop, getWidth() - v.insetRight, v.insetTop + toolbarHeight());
        renderer.drawToolbar(c, v.toolbarRect, false, false);
        drawKeyRows(c);
    }

    void drawKeyRows(Canvas c) {
        Key[][] layout = keyRows();
        if (layout == null) {
            return;
        }
        float d = density();
        RectF b = new RectF();
        for (int r = 0; r < layout.length; r++) {
            boolean bottom = r == layout.length - 1;
            for (int col = 0; col < layout[r].length; col++) {
                Key key = layout[r][col];
                if (key.kind == KIND_TOOL_GRID || key.kind == KIND_TOOL_CLIP
                        || key.kind == KIND_TOOL_CURSOR || key.kind == KIND_TOOL_TRANSLATE
                        || key.kind == KIND_TOOL_EMOJI || key.kind == KIND_TOOL_SETTINGS) {
                    continue;
                }
                keyRect(layout, r, col, b);
                boolean pill = bottom && (col == 0 || col == layout[r].length - 1);
                float radius = pill ? b.height() * 0.5f : 14f * d;
                boolean shiftOn = key.kind == KIND_SHIFT && (v.shifted || v.capsLocked);
                renderer.drawKey(c, b, key.label, key.kind, radius, 22f * d, shiftOn, shiftOn,
                        key.accent);
            }
        }
    }

    void drawHeader(Canvas c, String title, int closeAction, String actionLabel) {
        float d = density();
        float h = headerHeight();
        float cy = v.insetTop + h / 2f;
        float radius = 15f * d;
        float closeCx = v.insetLeft + 10f * d + radius;
        renderer.drawIconButton(c, closeCx, cy, radius, Icons.CLOSE,
                Renderer.COLOR_ACCENT, Renderer.COLOR_TEXT);
        addHit(closeAction, null, 0, -1, closeCx - radius * 1.5f, cy - radius * 1.5f,
                closeCx + radius * 1.5f, cy + radius * 1.5f);
        tmpRect.set(0f, v.insetTop, getWidth(), v.insetTop + h);
        float titleSize = 18f * d;
        renderer.drawText(c, title, getWidth() / 2f, renderer.centeredBaseline(tmpRect, titleSize),
                titleSize, Renderer.COLOR_TEXT, Paint.Align.CENTER, true);
        if (actionLabel != null) {
            float size = 14f * d;
            float pillW = renderer.measureText(actionLabel, size, false) + 28f * d;
            float pillH = 30f * d;
            float right = getWidth() - v.insetRight - 10f * d;
            RectF pill = new RectF(right - pillW, cy - pillH / 2f, right, cy + pillH / 2f);
            renderer.drawRoundRect(c, pill, pillH / 2f, Renderer.COLOR_ACCENT);
            renderer.drawText(c, actionLabel, pill.centerX(),
                    renderer.centeredBaseline(pill, size), size, Renderer.COLOR_TEXT,
                    Paint.Align.CENTER, true);
            addHit(HIT_CLIP_EDIT_SAVE, null, 0, -1, pill);
        }
    }

    void drawMenuPage(Canvas c) {
        float d = density();
        v.toolbarRect.set(v.insetLeft, v.insetTop, getWidth() - v.insetRight, v.insetTop + toolbarHeight());
        renderer.drawToolbar(c, v.toolbarRect, true, false);
        float left = v.insetLeft + 12f * d;
        float right = getWidth() - v.insetRight - 12f * d;
        float top = v.insetTop + toolbarHeight() + 8f * d;
        float bottom = getHeight() - v.insetBottom - 10f * d;
        float g = 10f * d;
        float cardW = (right - left - g) / 2f;
        float cardH = Math.min(74f * d, (bottom - top - 2f * g) / 3f);
        String[] labels = {
                Strings.menuClipboard(v.arabic), Strings.menuEdit(v.arabic),
                Strings.menuEmoji(v.arabic), Strings.menuTranslate(v.arabic),
                Strings.menuLanguage(v.arabic), Strings.menuSettings(v.arabic)
        };
        int[] icons = {
                Icons.CLIPBOARD, Icons.EDIT, Icons.EMOJI,
                Icons.TRANSLATE, Icons.GLOBE, Icons.SETTINGS
        };
        for (int i = 0; i < labels.length; i++) {
            int row = i / 2;
            int col = i % 2;
            boolean startCol = col == 0;
            boolean onRight = v.arabic == startCol;
            float x = onRight ? left + cardW + g : left;
            float y = top + row * (cardH + g);
            RectF card = new RectF(x, y, x + cardW, y + cardH);
            renderer.drawRoundRect(c, card, cardH / 2f, Renderer.COLOR_CARD);
            float iconCx = v.arabic ? card.right - 30f * d : card.left + 30f * d;
            float iconCy = card.centerY();
            tmpRect.set(iconCx - 13f * d, iconCy - 13f * d, iconCx + 13f * d, iconCy + 13f * d);
            renderer.drawIcon(c, icons[i], tmpRect, Renderer.COLOR_TEXT, Renderer.COLOR_CARD);
            float tx = v.arabic ? iconCx - 22f * d : iconCx + 22f * d;
            Paint.Align align = v.arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            float size = renderer.fitText(labels[i], 16f * d, cardW - 100f * d);
            renderer.drawText(c, labels[i], tx, renderer.centeredBaseline(card, size), size,
                    Renderer.COLOR_TEXT, align, false);
            float chevX = v.arabic ? card.left + 20f * d : card.right - 20f * d;
            tmpRect.set(chevX - 9f * d, iconCy - 9f * d, chevX + 9f * d, iconCy + 9f * d);
            renderer.drawIcon(c, v.arabic ? Icons.CHEVRON_LEFT : Icons.CHEVRON_RIGHT,
                    tmpRect, Renderer.COLOR_MUTED, Renderer.COLOR_CARD);
            addHit(HIT_MENU_CARD, null, 0, i, card);
        }
    }

    void drawEditPage(Canvas c) {
        float d = density();
        drawHeader(c, Strings.editTitle(v.arabic), HIT_CLOSE_PAGE, null);
        float left = v.insetLeft + 8f * d;
        float right = getWidth() - v.insetRight - 8f * d;
        float top = v.insetTop + headerHeight() + 6f * d;
        float bottom = getHeight() - v.insetBottom - 8f * d;
        float g = 7f * d;
        float colW = (right - left - 3f * g) / 4f;
        float bottomH = 54f * d;
        float topRegionBottom = bottom - bottomH - g;
        float topH = topRegionBottom - top;
        float rowH = (topH - 2f * g) / 3f;
        float radius = 18f * d;
        RectF leftR = new RectF(left, top, left + colW, topRegionBottom);
        float midX = left + colW + g;
        RectF upR = new RectF(midX, top, midX + colW, top + rowH);
        RectF selR = new RectF(midX, top + rowH + g, midX + colW, top + 2f * rowH + g);
        RectF downR = new RectF(midX, top + 2f * (rowH + g), midX + colW, topRegionBottom);
        float rightX = left + 2f * (colW + g);
        RectF rightR = new RectF(rightX, top, rightX + colW, topRegionBottom);
        float actX = left + 3f * (colW + g);
        RectF allR = new RectF(actX, top, actX + colW, top + rowH);
        RectF copyR = new RectF(actX, top + rowH + g, actX + colW, top + 2f * rowH + g);
        RectF pasteR = new RectF(actX, top + 2f * (rowH + g), actX + colW, topRegionBottom);
        float tallBox = Math.min(leftR.width(), leftR.height()) * 1.15f;
        float smallBox = Math.min(upR.width(), upR.height()) * 1.15f;
        renderer.drawSimpleKey(c, leftR, null, Icons.CHEVRON_LEFT, false, v.editSelectMode,
                radius, 20f * d, tallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_LEFT, leftR);
        renderer.drawSimpleKey(c, upR, null, Icons.CHEVRON_UP, false, v.editSelectMode,
                radius, 20f * d, smallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_UP, upR);
        renderer.drawSimpleKey(c, selR, Strings.editSelect(v.arabic), -1, false, v.editSelectMode,
                radius, 17f * d, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_SELECT, selR);
        renderer.drawSimpleKey(c, downR, null, Icons.CHEVRON_DOWN, false, v.editSelectMode,
                radius, 20f * d, smallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_DOWN, downR);
        renderer.drawSimpleKey(c, rightR, null, Icons.CHEVRON_RIGHT, false, v.editSelectMode,
                radius, 20f * d, tallBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_RIGHT, rightR);
        float actionText = 16f * d;
        renderer.drawSimpleKey(c, allR, Strings.editSelectAll(v.arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_SELECT_ALL, allR);
        renderer.drawSimpleKey(c, copyR, Strings.editCopy(v.arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_COPY, copyR);
        renderer.drawSimpleKey(c, pasteR, Strings.editPaste(v.arabic), -1, true, false,
                radius, actionText, 0f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_PASTE, pasteR);
        float bottomTop = bottom - bottomH;
        float wideW = 2f * colW + g;
        RectF homeR = new RectF(left, bottomTop, left + wideW, bottom);
        RectF endR = new RectF(left + 2f * (colW + g), bottomTop, rightX + wideW, bottom);
        RectF bsR = new RectF(actX, bottomTop, right, bottom);
        float wideBox = Math.min(homeR.width(), homeR.height()) * 1.15f;
        renderer.drawSimpleKey(c, homeR, null, Icons.HOME, false, false, radius, 20f * d,
                wideBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_HOME, homeR);
        renderer.drawSimpleKey(c, endR, null, Icons.END, false, false, radius, 20f * d,
                wideBox);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_EDIT_END, endR);
        renderer.drawSimpleKey(c, bsR, null, Icons.BACKSPACE, true, false, radius, 20f * d,
                bsR.height() * 0.62f);
        addHit(HIT_EDIT_ACTION, null, 0, KIND_BACKSPACE, bsR);
    }

    void hitTest(Key[][] layout, float x, float y, int[] result) {
        RectF bounds = new RectF();
        for (int r = 0; r < layout.length; r++) {
            for (int c = 0; c < layout[r].length; c++) {
                keyRect(layout, r, c, bounds);
                if (bounds.contains(x, y)) {
                    result[0] = r;
                    result[1] = c;
                    return;
                }
            }
        }
    }
}

package io.github.alaa91h.kibo;

import static io.github.alaa91h.kibo.KeyboardView.*;
import static io.github.alaa91h.kibo.PanelDraw.clamp;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import java.util.List;

/** Emoji, kaomoji and emoji-search pages with their scroll and selection state. */
final class EmojiPage {
    private final KeyboardView v;
    private final Renderer renderer;
    private final RectF tmpRect = new RectF();
    final RectF chipsRegionRect = new RectF();
    final StringBuilder emojiQuery = new StringBuilder();
    EmojiData emojiData;
    int emojiTab = 3;
    int emojiGroup;
    int kaomojiCategory;
    float chipScrollX;
    float maxChipScroll;

    EmojiPage(KeyboardView view, Renderer renderer) {
        this.v = view;
        this.renderer = renderer;
    }

    boolean handleHit(Hit h) {
        switch (h.action) {
            case HIT_EMOJI_CLOSE:
                closeToLetters();
                return true;
            case HIT_EMOJI_SEARCH_OPEN:
                openEmojiSearch();
                return true;
            case HIT_EMOJI_TAB:
                if (emojiTab != h.index) {
                    emojiTab = h.index;
                    v.scrollY = 0f;
                    chipScrollX = 0f;
                    v.maxScroll = 0f;
                    invalidate();
                }
                return true;
            case HIT_EMOJI_GROUP:
                emojiGroup = h.index;
                v.scrollY = 0f;
                invalidate();
                return true;
            case HIT_EMOJI_ITEM:
                pickEmoji(h.text);
                return true;
            case HIT_KAOMOJI_CATEGORY:
                kaomojiCategory = h.index;
                v.scrollY = 0f;
                invalidate();
                return true;
            case HIT_KAOMOJI_ITEM:
                emit(KIND_KAOMOJI_PICK, h.text);
                return true;
            case HIT_EMOJI_LETTERS:
                closeToLetters();
                return true;
            case HIT_EMOJI_BACKSPACE:
                emit(KIND_BACKSPACE, "");
                return true;
            default:
                return false;
        }
    }

    private int getWidth() { return v.getWidth(); }
    private int getHeight() { return v.getHeight(); }
    private float density() { return v.density(); }
    private float toolbarHeight() { return v.toolbarHeight(); }
    private void invalidate() { v.invalidate(); }
    private void requestLayout() { v.requestLayout(); }
    private void clearTouch() { v.clearTouch(); }
    void closeToLetters() { v.closeToLetters(); }
    void openEmojiSearch() { v.openEmojiSearch(); }
    private void emit(int kind, String code) { v.emit(kind, code); }
    private void drawKeyRows(Canvas c) { v.drawKeyRows(c); }
    private void drawCenteredMessage(Canvas c, String title, String subtitle, RectF region) {
        PanelDraw.drawCenteredMessage(renderer, c, density(), title, subtitle, region);
    }
    private String tailFit(String text, float sizePx, float maxWidth) {
        return PanelDraw.tailFit(renderer, text, sizePx, maxWidth);
    }
    private Hit addHit(int action, String text, long id, int index, RectF r) {
        return v.addHit(action, text, id, index, r);
    }
    private Hit addHit(int action, String text, long id, int index,
            float left, float top, float right, float bottom) {
        return v.addHit(action, text, id, index, left, top, right, bottom);
    }

    private EmojiData emojiData() {
        if (emojiData == null) {
            emojiData = EmojiData.get(v.getContext());
        }
        return emojiData;
    }

    private void drawEmojiTopBar(Canvas c, boolean searchPage) {
        float d = density();
        float h = toolbarHeight();
        float cy = v.insetTop + h / 2f;
        float radius = 15f * d;
        float closeCx = v.insetLeft + 10f * d + radius;
        renderer.drawIconButton(c, closeCx, cy, radius, Icons.CLOSE,
                Renderer.COLOR_ACCENT, Renderer.COLOR_TEXT);
        addHit(HIT_EMOJI_CLOSE, null, 0, -1, closeCx - radius * 1.5f, cy - radius * 1.5f,
                closeCx + radius * 1.5f, cy + radius * 1.5f);
        float pillLeft = closeCx + radius + 8f * d;
        float pillRight = getWidth() - v.insetRight - 12f * d;
        RectF pill = new RectF(pillLeft, cy - 17f * d, pillRight, cy + 17f * d);
        renderer.drawRoundRect(c, pill, 17f * d, Renderer.COLOR_CARD);
        float iconCx = v.arabic ? pill.right - 22f * d : pill.left + 22f * d;
        tmpRect.set(iconCx - 10f * d, cy - 10f * d, iconCx + 10f * d, cy + 10f * d);
        renderer.drawIcon(c, Icons.SEARCH, tmpRect, Renderer.COLOR_MUTED,
                Renderer.COLOR_CARD);
        boolean hasQuery = searchPage && emojiQuery.length() > 0;
        String raw = hasQuery ? emojiQuery.toString() + "|"
                : Strings.emojiSearchHint(v.arabic);
        float size = 15f * d;
        float textX;
        Paint.Align align;
        if (v.arabic) {
            align = Paint.Align.RIGHT;
            textX = iconCx - 18f * d;
        } else {
            align = Paint.Align.LEFT;
            textX = iconCx + 18f * d;
        }
        float maxText = v.arabic ? textX - pill.left - 10f * d : pill.right - textX - 10f * d;
        String shown = hasQuery ? tailFit(raw, size, maxText) : raw;
        c.save();
        c.clipRect(pill);
        renderer.drawText(c, shown, textX, renderer.centeredBaseline(pill, size), size,
                hasQuery ? Renderer.COLOR_TEXT : Renderer.COLOR_MUTED, align, false);
        c.restore();
        if (!searchPage) {
            addHit(HIT_EMOJI_SEARCH_OPEN, null, 0, -1, pill);
        }
    }

    private void drawEmojiBottomBar(Canvas c, float top) {
        float d = density();
        float bottom = top + 46f * d;
        float left = v.insetLeft + 8f * d;
        float right = getWidth() - v.insetRight - 8f * d;
        float g = 5f * d;
        float[] weights = {1.15f, 1.40f, 1.40f, 1.10f, 0.95f, 0.85f};
        float total = 0f;
        for (float w : weights) {
            total += w;
        }
        float unit = (right - left - g * (weights.length - 1)) / total;
        float x = left;
        for (int i = 0; i < weights.length; i++) {
            float w = weights[i] * unit;
            RectF r = new RectF(x, top + 3f * d, x + w, bottom - 3f * d);
            float radius = r.height() * 0.5f;
            switch (i) {
                case 0:
                    renderer.drawSimpleKey(c, r, Strings.emojiLetters(v.arabic), -1, false,
                            false, radius, 15f * d, 0f);
                    addHit(HIT_EMOJI_LETTERS, null, 0, -1, r);
                    break;
                case 1:
                    renderer.drawSimpleKey(c, r, ":-)", -1, false, emojiTab == 0,
                            radius, 17f * d, 0f);
                    addHit(HIT_EMOJI_TAB, null, 0, 0, r);
                    break;
                case 2:
                    renderer.drawRoundRect(c, r, radius, Renderer.COLOR_KEY);
                    renderer.drawText(c, Strings.emojiSticker(v.arabic), r.centerX(),
                            renderer.centeredBaseline(r, 12f * d), 12f * d,
                            Renderer.COLOR_DIM, Paint.Align.CENTER, false);
                    break;
                case 3:
                    renderer.drawRoundRect(c, r, radius, Renderer.COLOR_KEY);
                    renderer.drawText(c, "GIF", r.centerX(),
                            renderer.centeredBaseline(r, 13f * d), 13f * d,
                            Renderer.COLOR_DIM, Paint.Align.CENTER, true);
                    break;
                case 4:
                    renderer.drawSimpleKey(c, r, null, Icons.EMOJI, false, emojiTab == 3,
                            radius, 18f * d, r.height() * 0.62f);
                    addHit(HIT_EMOJI_TAB, null, 0, 3, r);
                    break;
                default:
                    renderer.drawSimpleKey(c, r, null, Icons.BACKSPACE, false, false,
                            radius, 18f * d, r.height() * 0.66f);
                    addHit(HIT_EMOJI_BACKSPACE, null, 0, -1, r);
                    break;
            }
            x += w + g;
        }
    }

    void drawEmojiPage(Canvas c) {
        float d = density();
        drawEmojiTopBar(c, false);
        float contentTop = v.insetTop + toolbarHeight() + 4f * d;
        float barTop = getHeight() - v.insetBottom - 46f * d;
        float contentBottom = barTop - 4f * d;
        float regionLeft = v.insetLeft + 4f * d;
        float regionRight = getWidth() - v.insetRight - 4f * d;
        if (emojiTab == 0) {
            drawKaomojiContent(c, contentTop, contentBottom, regionLeft, regionRight);
        } else if (emojiTab == 3) {
            drawEmojiContent(c, contentTop, contentBottom, regionLeft, regionRight);
        } else {
            v.maxScroll = 0f;
            v.scrollY = 0f;
            chipsRegionRect.setEmpty();
            RectF region = new RectF(regionLeft, contentTop, regionRight, contentBottom);
            drawCenteredMessage(c, emojiTab == 2 ? "GIF" : Strings.emojiSticker(v.arabic),
                    null, region);
        }
        drawEmojiBottomBar(c, barTop);
    }

    private void drawEmojiCells(Canvas c, List<EmojiData.Emoji> list, int to,
            RectF grid, float startY, float colW, float cellH, float glyphSize) {
        float d = density();
        int cols = 8;
        for (int i = 0; i < to && i < list.size(); i++) {
            int row = i / cols;
            int col = i % cols;
            float cellLeft = grid.left + col * colW;
            float cellTop = startY + row * cellH;
            if (cellTop + cellH < grid.top || cellTop > grid.bottom) {
                continue;
            }
            EmojiData.Emoji emoji = list.get(i);
            tmpRect.set(cellLeft, cellTop, cellLeft + colW, cellTop + cellH);
            renderer.drawText(c, emoji.glyph, tmpRect.centerX(),
                    renderer.centeredBaseline(tmpRect, glyphSize), glyphSize,
                    Renderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_EMOJI_ITEM, emoji.glyph, 0, -1, cellLeft + 1f * d, cellTop + 1f * d,
                    cellLeft + colW - 1f * d, cellTop + cellH - 1f * d);
        }
    }

    private void drawEmojiContent(Canvas c, float contentTop, float contentBottom,
            float regionLeft, float regionRight) {
        float d = density();
        List<EmojiData.Group> groups = emojiData().groups();
        if (groups.isEmpty()) {
            v.maxScroll = 0f;
            v.scrollY = 0f;
            RectF full = new RectF(regionLeft, contentTop, regionRight, contentBottom);
            drawCenteredMessage(c, Strings.emojiEmpty(v.arabic), null, full);
            return;
        }
        if (emojiGroup < 0 || emojiGroup >= groups.size()) {
            emojiGroup = 0;
        }
        float catH = 36f * d;
        float left = regionLeft + 8f * d;
        float right = regionRight - 8f * d;
        int groupCount = groups.size();
        float slot = (right - left) / groupCount;
        float iconSize = 21f * d;
        for (int i = 0; i < groupCount; i++) {
            float cx = left + slot * (i + 0.5f);
            float cy = contentTop + catH / 2f;
            float radius = 15f * d;
            if (i == emojiGroup) {
                renderer.drawCircle(c, cx, cy, radius, Renderer.COLOR_ACCENT);
            }
            tmpRect.set(cx - 12f * d, cy - 12f * d, cx + 12f * d, cy + 12f * d);
            renderer.drawText(c, groups.get(i).icon, cx,
                    renderer.centeredBaseline(tmpRect, iconSize), iconSize,
                    Renderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_EMOJI_GROUP, null, 0, i, cx - radius * 1.25f, cy - radius * 1.15f,
                    cx + radius * 1.25f, cy + radius * 1.15f);
        }
        float gridTop = contentTop + catH + 2f * d;
        RectF grid = new RectF(regionLeft, gridTop, regionRight, contentBottom);
        int cols = 8;
        float colW = grid.width() / cols;
        float cellH = Math.min(colW, 44f * d);
        float glyphSize = Math.min(colW, cellH) * 0.70f;
        float headH = 26f * d;
        EmojiData.Group group = groups.get(emojiGroup);
        List<EmojiData.Emoji> recents = emojiData().recentEmojis();
        int recentRows = recents.isEmpty() ? 0
                : Math.min(2, (recents.size() + cols - 1) / cols);
        int recentShown = Math.min(recents.size(), recentRows * cols);
        int groupRows = (group.emojis.size() + cols - 1) / cols;
        float total = 0f;
        if (!recents.isEmpty()) {
            total += headH + recentRows * cellH;
        }
        total += headH + groupRows * cellH + 6f * d;
        v.maxScroll = Math.max(0f, total - grid.height());
        v.scrollY = clamp(v.scrollY, 0f, v.maxScroll);
        c.save();
        c.clipRect(grid);
        float y = grid.top - v.scrollY;
        float headSize = 13f * d;
        Paint.Align headAlign = v.arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
        float headX = v.arabic ? grid.right - 8f * d : grid.left + 8f * d;
        if (!recents.isEmpty()) {
            if (y + headH > grid.top && y < grid.bottom) {
                tmpRect.set(grid.left, y, grid.right, y + headH);
                renderer.drawText(c, Strings.emojiRecent(v.arabic), headX,
                        renderer.centeredBaseline(tmpRect, headSize), headSize,
                        Renderer.COLOR_MUTED, headAlign, false);
            }
            y += headH;
            drawEmojiCells(c, recents, recentShown, grid, y, colW, cellH, glyphSize);
            y += recentRows * cellH;
        }
        if (y + headH > grid.top && y < grid.bottom) {
            tmpRect.set(grid.left, y, grid.right, y + headH);
            String name = v.arabic ? Strings.groupName(true, group.id)
                    : Strings.englishGroupName(group.id);
            renderer.drawText(c, name, headX, renderer.centeredBaseline(tmpRect, headSize),
                    headSize, Renderer.COLOR_MUTED, headAlign, false);
        }
        y += headH;
        drawEmojiCells(c, group.emojis, group.emojis.size(), grid, y, colW, cellH, glyphSize);
        c.restore();
    }

    private void drawKaomojiContent(Canvas c, float contentTop, float contentBottom,
            float regionLeft, float regionRight) {
        float d = density();
        List<EmojiData.KaomojiCategory> cats = emojiData().kaomojiCategories();
        if (cats.isEmpty()) {
            v.maxScroll = 0f;
            v.scrollY = 0f;
            chipsRegionRect.setEmpty();
            drawCenteredMessage(c, Strings.emojiEmpty(v.arabic), null,
                    new RectF(regionLeft, contentTop, regionRight, contentBottom));
            return;
        }
        if (kaomojiCategory < 0 || kaomojiCategory >= cats.size()) {
            kaomojiCategory = 0;
        }
        float chipsH = 38f * d;
        chipsRegionRect.set(regionLeft, contentTop, regionRight, contentTop + chipsH);
        float pad = 12f * d;
        float chipText = 14f * d;
        float chipH = 32f * d;
        float cy = contentTop + chipsH / 2f;
        float[] chipW = new float[cats.size()];
        float totalW = 16f * d;
        for (int i = 0; i < cats.size(); i++) {
            String label = Strings.kaomojiCategory(v.arabic, cats.get(i).id);
            chipW[i] = renderer.measureText(label, chipText, false) + 2f * pad;
            totalW += chipW[i] + 8f * d;
        }
        maxChipScroll = Math.max(0f, totalW - chipsRegionRect.width());
        chipScrollX = clamp(chipScrollX, 0f, maxChipScroll);
        c.save();
        c.clipRect(chipsRegionRect);
        float x = chipsRegionRect.left + 8f * d - chipScrollX;
        for (int i = 0; i < cats.size(); i++) {
            String label = Strings.kaomojiCategory(v.arabic, cats.get(i).id);
            RectF chip = new RectF(x, cy - chipH / 2f, x + chipW[i], cy + chipH / 2f);
            boolean active = i == kaomojiCategory;
            renderer.drawRoundRect(c, chip, chipH / 2f,
                    active ? Renderer.COLOR_LIGHT : Renderer.COLOR_KEY);
            renderer.drawText(c, label, chip.centerX(),
                    renderer.centeredBaseline(chip, chipText), chipText,
                    active ? Renderer.COLOR_DARK_TEXT : Renderer.COLOR_TEXT,
                    Paint.Align.CENTER, false);
            if (chip.right > chipsRegionRect.left && chip.left < chipsRegionRect.right) {
                addHit(HIT_KAOMOJI_CATEGORY, null, 0, i, chip);
            }
            x += chipW[i] + 8f * d;
        }
        c.restore();
        float gridTop = contentTop + chipsH + 2f * d;
        RectF grid = new RectF(regionLeft, gridTop, regionRight, contentBottom);
        EmojiData.KaomojiCategory cat = cats.get(kaomojiCategory);
        float headH = 24f * d;
        int cols = 4;
        float colW = grid.width() / cols;
        float rowH = 54f * d;
        float itemSize = 17f * d;
        int rows = (cat.items.size() + cols - 1) / cols;
        float total = headH + rows * rowH + 8f * d;
        v.maxScroll = Math.max(0f, total - grid.height());
        v.scrollY = clamp(v.scrollY, 0f, v.maxScroll);
        c.save();
        c.clipRect(grid);
        float y = grid.top - v.scrollY;
        float headSize = 13f * d;
        if (y + headH > grid.top && y < grid.bottom) {
            tmpRect.set(grid.left, y, grid.right, y + headH);
            String name = Strings.kaomojiCategory(v.arabic, cat.id);
            renderer.drawText(c, name,
                    v.arabic ? grid.right - 8f * d : grid.left + 8f * d,
                    renderer.centeredBaseline(tmpRect, headSize), headSize,
                    Renderer.COLOR_MUTED,
                    v.arabic ? Paint.Align.RIGHT : Paint.Align.LEFT, false);
        }
        y += headH;
        for (int i = 0; i < cat.items.size(); i++) {
            int row = i / cols;
            int col = i % cols;
            float cellLeft = grid.left + col * colW;
            float cellTop = y + row * rowH;
            if (cellTop + rowH < grid.top || cellTop > grid.bottom) {
                continue;
            }
            EmojiData.Kaomoji item = cat.items.get(i);
            tmpRect.set(cellLeft, cellTop, cellLeft + colW, cellTop + rowH);
            float size = renderer.fitText(item.text, itemSize, colW - 8f * d);
            renderer.drawText(c, item.text, tmpRect.centerX(),
                    renderer.centeredBaseline(tmpRect, size), size,
                    Renderer.COLOR_TEXT, Paint.Align.CENTER, false);
            addHit(HIT_KAOMOJI_ITEM, item.text, 0, -1, tmpRect);
        }
        c.restore();
    }

    void drawEmojiSearchPage(Canvas c) {
        float d = density();
        drawEmojiTopBar(c, true);
        float regionLeft = v.insetLeft + 10f * d;
        float regionRight = getWidth() - v.insetRight - 10f * d;
        float regionTop = v.insetTop + toolbarHeight() + 2f * d;
        float regionBottom = v.keyAreaTop() - 2f * d;
        RectF region = new RectF(regionLeft, regionTop, regionRight, regionBottom);
        c.save();
        c.clipRect(region);
        String query = emojiQuery.toString();
        if (query.isEmpty()) {
            v.maxScroll = 0f;
            v.scrollY = 0f;
            drawCenteredMessage(c, Strings.emojiSearchType(v.arabic), null, region);
        } else {
            List<EmojiData.Emoji> results = emojiData().search(query, v.arabic);
            if (results.isEmpty()) {
                v.maxScroll = 0f;
                v.scrollY = 0f;
                drawCenteredMessage(c, Strings.emojiSearchEmpty(v.arabic), null, region);
            } else {
                int cols = 8;
                float colW = region.width() / cols;
                float cellH = Math.min(colW, 44f * d);
                float glyphSize = Math.min(colW, cellH) * 0.70f;
                int rows = (results.size() + cols - 1) / cols;
                float total = rows * cellH + 6f * d;
                v.maxScroll = Math.max(0f, total - region.height());
                v.scrollY = clamp(v.scrollY, 0f, v.maxScroll);
                drawEmojiCells(c, results, results.size(), region, region.top - v.scrollY,
                        colW, cellH, glyphSize);
            }
        }
        c.restore();
        drawKeyRows(c);
    }

    private void pickEmoji(String glyph) {
        if (glyph == null || glyph.isEmpty()) {
            return;
        }
        emojiData().addRecentEmoji(glyph);
        emit(KIND_EMOJI_PICK, glyph);
        if (v.page == PAGE_EMOJI_SEARCH) {
            emojiQuery.setLength(0);
            v.searchSymbols = false;
            v.scrollY = 0f;
            v.page = PAGE_EMOJI;
            clearTouch();
            invalidate();
            requestLayout();
        } else {
            invalidate();
        }
    }

    void pickSearchFirst() {
        if (emojiQuery.length() == 0) {
            return;
        }
        List<EmojiData.Emoji> results = emojiData().search(emojiQuery.toString(), v.arabic);
        if (!results.isEmpty()) {
            pickEmoji(results.get(0).glyph);
        }
    }
}

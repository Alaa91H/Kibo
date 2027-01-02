package io.github.alaa91h.kibo;

import static io.github.alaa91h.kibo.KeyboardView.*;
import static io.github.alaa91h.kibo.PanelDraw.clamp;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import java.util.ArrayList;
import java.util.List;

/** Clipboard history page, item menu and the clipboard edit card. */
final class ClipboardPage {
    private static final class ClipCard {
        final ClipboardStore.Entry entry;
        final List<String> lines;
        final RectF rect = new RectF();

        ClipCard(ClipboardStore.Entry entry, List<String> lines) {
            this.entry = entry;
            this.lines = lines;
        }
    }

    private static final class ClipSection {
        final String label;
        final float y;

        ClipSection(String label, float y) {
            this.label = label;
            this.y = y;
        }
    }

    private final KeyboardView v;
    private final Renderer renderer;
    private final RectF tmpRect = new RectF();
    private final List<ClipCard> clipCards = new ArrayList<>();
    private final List<ClipSection> clipSections = new ArrayList<>();
    final StringBuilder clipEditBuffer = new StringBuilder();
    private boolean clipEmpty;
    private float clipContentHeight;
    private ClipboardStore clipboardStore;
    long clipEditId = -1L;
    long clipMenuId = -1L;
    long clipPressId = -1L;
    boolean clipLongPressFired;

    final Runnable clipLongPressRunnable = new Runnable() {
        @Override
        public void run() {
            if (v.page == PAGE_CLIPBOARD && clipPressId >= 0
                    && v.pressed == null && !v.dragging) {
                clipMenuId = clipPressId;
                clipPressId = -1L;
                clipLongPressFired = true;
                v.invalidate();
            }
        }
    };

    ClipboardPage(KeyboardView view, Renderer renderer) {
        this.v = view;
        this.renderer = renderer;
    }

    void setStore(ClipboardStore store) {
        if (store == null) {
            return;
        }
        clipboardStore = store;
        clipboardStore.setOnChangeListener(new Runnable() {
            @Override
            public void run() {
                if (v.page == PAGE_CLIPBOARD || v.page == PAGE_CLIP_EDIT) {
                    v.invalidate();
                }
            }
        });
    }

    void closeMenus() {
        clipMenuId = -1L;
        clipPressId = -1L;
        v.removeCallbacks(clipLongPressRunnable);
    }

    void cancelPress() {
        v.removeCallbacks(clipLongPressRunnable);
        clipPressId = -1L;
        clipLongPressFired = false;
    }

    void startPress(long id) {
        clipPressId = id;
        v.postDelayed(clipLongPressRunnable, 420L);
    }

    boolean finishPress() {
        v.removeCallbacks(clipLongPressRunnable);
        clipPressId = -1L;
        boolean fired = clipLongPressFired;
        clipLongPressFired = false;
        return fired;
    }

    void closeMenu() {
        clipMenuId = -1L;
    }

    boolean handleHit(Hit h) {
        switch (h.action) {
            case HIT_CLIP_HEADER_CLOSE:
                closeToLetters();
                return true;
            case HIT_CLIP_PAUSE:
                clipboardStore.setPaused(!clipboardStore.isPaused());
                invalidate();
                return true;
            case HIT_CLIP_ITEM:
                emit(KIND_CLIP_PASTE, h.text);
                return true;
            case HIT_CLIP_MENU_PASTE: {
                ClipboardStore.Entry entry = findEntry(h.id);
                clipMenuId = -1L;
                if (entry != null) {
                    emit(KIND_CLIP_PASTE, entry.text);
                }
                invalidate();
                return true;
            }
            case HIT_CLIP_MENU_PIN:
                togglePinned(h.id);
                clipMenuId = -1L;
                invalidate();
                return true;
            case HIT_CLIP_MENU_EDIT:
                startClipEdit(h.id);
                return true;
            case HIT_CLIP_MENU_DELETE:
                deleteEntry(h.id);
                clipMenuId = -1L;
                invalidate();
                return true;
            case HIT_CLIP_EDIT_CANCEL:
                cancelClipEdit();
                return true;
            case HIT_CLIP_EDIT_SAVE:
                saveClipEdit();
                return true;
            default:
                return false;
        }
    }

    private int getWidth() { return v.getWidth(); }
    private int getHeight() { return v.getHeight(); }
    private float density() { return v.density(); }
    private float headerHeight() { return v.headerHeight(); }
    private float textBarHeight() { return v.textBarHeight(); }
    private void invalidate() { v.invalidate(); }
    private void requestLayout() { v.requestLayout(); }
    private void clearTouch() { v.clearTouch(); }
    void closeToLetters() { v.closeToLetters(); }
    void openPage(int target) { v.openPage(target); }
    private void emit(int kind, String code) { v.emit(kind, code); }
    private void drawKeyRows(Canvas c) { v.drawKeyRows(c); }
    private void drawHeader(Canvas c, String title, int closeAction, String actionLabel) {
        v.drawHeader(c, title, closeAction, actionLabel);
    }
    private void drawCenteredMessage(Canvas c, String title, String subtitle, RectF region) {
        PanelDraw.drawCenteredMessage(renderer, c, density(), title, subtitle, region);
    }
    private Hit addHit(int action, String text, long id, int index, RectF r) {
        return v.addHit(action, text, id, index, r);
    }
    private Hit addHit(int action, String text, long id, int index,
            float left, float top, float right, float bottom) {
        return v.addHit(action, text, id, index, left, top, right, bottom);
    }

    private ClipboardStore.Entry findEntry(long id) {
        if (clipboardStore == null) {
            return null;
        }
        for (ClipboardStore.Entry entry : clipboardStore.recent()) {
            if (entry.id == id) {
                return entry;
            }
        }
        for (ClipboardStore.Entry entry : clipboardStore.pinned()) {
            if (entry.id == id) {
                return entry;
            }
        }
        return null;
    }

    private List<String> wrapText(String raw, float maxWidth, float sizePx, int maxLines) {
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

    private float addClipSection(List<ClipboardStore.Entry> list, String label, float y,
            float left, float right) {
        float d = density();
        clipSections.add(new ClipSection(label, y));
        y += 28f * d;
        float g = 8f * d;
        float padX = 12f * d;
        float padY = 11f * d;
        float textSize = 15f * d;
        float colW = (right - left - g) / 2f;
        float lineH = renderer.lineHeight(textSize);
        for (int i = 0; i < list.size(); i += 2) {
            ClipboardStore.Entry a = list.get(i);
            ClipboardStore.Entry b = i + 1 < list.size() ? list.get(i + 1) : null;
            List<String> la = wrapText(a.text, colW - 2f * padX, textSize, 4);
            List<String> lb = b != null ? wrapText(b.text, colW - 2f * padX, textSize, 4) : null;
            int maxLines = Math.max(la.size(), lb != null ? lb.size() : 0);
            float h = Math.max(56f * d, maxLines * lineH + 2f * padY);
            float ax = v.arabic ? left + colW + g : left;
            ClipCard ca = new ClipCard(a, la);
            ca.rect.set(ax, y, ax + colW, y + h);
            clipCards.add(ca);
            if (b != null) {
                float bx = v.arabic ? left : left + colW + g;
                ClipCard cb = new ClipCard(b, lb);
                cb.rect.set(bx, y, bx + colW, y + h);
                clipCards.add(cb);
            }
            y += h + g;
        }
        return y + 6f * d;
    }

    private void buildClipLayout(float left, float right) {
        clipCards.clear();
        clipSections.clear();
        clipEmpty = false;
        float d = density();
        float y = 0f;
        if (clipboardStore.isPaused()) {
            clipSections.add(new ClipSection(Strings.clipboardPaused(v.arabic), y));
            y += 28f * d;
        }
        List<ClipboardStore.Entry> recent = clipboardStore.recent();
        List<ClipboardStore.Entry> pinned = clipboardStore.pinned();
        if (recent.isEmpty() && pinned.isEmpty()) {
            clipEmpty = true;
            clipContentHeight = 0f;
            return;
        }
        if (!recent.isEmpty()) {
            y = addClipSection(recent, Strings.clipboardRecent(v.arabic), y, left, right);
        }
        if (!pinned.isEmpty()) {
            y = addClipSection(pinned, Strings.clipboardPinned(v.arabic), y, left, right);
        }
        clipContentHeight = y;
    }

    private void drawClipboardHeader(Canvas c) {
        float d = density();
        drawHeader(c, Strings.clipboardTitle(v.arabic), HIT_CLIP_HEADER_CLOSE, null);
        float radius = 15f * d;
        float cy = v.insetTop + headerHeight() / 2f;
        float cx = getWidth() - v.insetRight - 10f * d - radius;
        boolean paused = clipboardStore.isPaused();
        renderer.drawIconButton(c, cx, cy, radius,
                paused ? Icons.TOGGLE_OFF : Icons.TOGGLE_ON,
                paused ? Renderer.COLOR_KEY : Renderer.COLOR_ACCENT,
                paused ? Renderer.COLOR_MUTED : Renderer.COLOR_TEXT);
        addHit(HIT_CLIP_PAUSE, null, 0, -1, cx - radius * 1.5f, cy - radius * 1.5f,
                cx + radius * 1.5f, cy + radius * 1.5f);
    }

    void drawClipboardPage(Canvas c) {
        float d = density();
        drawClipboardHeader(c);
        float regionLeft = v.insetLeft + 10f * d;
        float regionRight = getWidth() - v.insetRight - 10f * d;
        float regionTop = v.insetTop + headerHeight() + 4f * d;
        float regionBottom = getHeight() - v.insetBottom - 8f * d;
        RectF region = new RectF(regionLeft, regionTop, regionRight, regionBottom);
        buildClipLayout(v.insetLeft + 6f * d, getWidth() - v.insetRight - 6f * d);
        boolean menuOpen = clipMenuId >= 0 && findEntry(clipMenuId) != null;
        if (!menuOpen) {
            clipMenuId = -1L;
        }
        v.maxScroll = Math.max(0f, clipContentHeight - region.height());
        v.scrollY = clamp(v.scrollY, 0f, v.maxScroll);
        c.save();
        c.clipRect(region);
        if (clipEmpty) {
            drawCenteredMessage(c, Strings.clipboardEmpty(v.arabic),
                    Strings.clipboardEmptyHint(v.arabic), region);
        } else {
            float contentTop = region.top - v.scrollY;
            float textSize = 15f * d;
            float lineH = renderer.lineHeight(textSize);
            float padX = 12f * d;
            float padY = 11f * d;
            float headSize = 13f * d;
            Paint.Align headAlign = v.arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            float headX = v.arabic ? regionRight - 2f * d : regionLeft + 2f * d;
            for (ClipSection sec : clipSections) {
                float top = contentTop + sec.y;
                if (top + 26f * d > region.top && top < region.bottom) {
                    tmpRect.set(0f, top, getWidth(), top + 26f * d);
                    renderer.drawText(c, sec.label, headX,
                            renderer.centeredBaseline(tmpRect, headSize), headSize,
                            Renderer.COLOR_MUTED, headAlign, false);
                }
            }
            float ascent = renderer.ascent(textSize);
            for (ClipCard card : clipCards) {
                tmpRect.set(card.rect);
                tmpRect.offset(0f, contentTop);
                if (tmpRect.bottom < region.top || tmpRect.top > region.bottom) {
                    continue;
                }
                renderer.drawRoundRect(c, tmpRect, 16f * d, Renderer.COLOR_CARD);
                boolean rtlText = Strings.containsArabic(card.entry.text);
                Paint.Align align = rtlText ? Paint.Align.RIGHT : Paint.Align.LEFT;
                float tx = rtlText ? tmpRect.right - padX : tmpRect.left + padX;
                for (int li = 0; li < card.lines.size(); li++) {
                    float lineTop = tmpRect.top + padY + li * lineH;
                    if (lineTop + lineH < region.top || lineTop > region.bottom) {
                        continue;
                    }
                    renderer.drawText(c, card.lines.get(li), tx, lineTop - ascent, textSize,
                            Renderer.COLOR_TEXT, align, false);
                }
                if (!menuOpen) {
                    addHit(HIT_CLIP_ITEM, card.entry.text, card.entry.id, -1, tmpRect);
                }
            }
        }
        c.restore();
        if (menuOpen) {
            float contentTop = region.top - v.scrollY;
            RectF anchor = null;
            for (ClipCard card : clipCards) {
                if (card.entry.id == clipMenuId) {
                    anchor = new RectF(card.rect);
                    anchor.offset(0f, contentTop);
                    break;
                }
            }
            drawClipMenu(c, region, anchor);
        }
    }

    private void drawClipMenu(Canvas c, RectF region, RectF anchor) {
        float d = density();
        ClipboardStore.Entry entry = findEntry(clipMenuId);
        if (entry == null) {
            clipMenuId = -1L;
            return;
        }
        renderer.drawRoundRect(c, 0f, 0f, getWidth(), getHeight(), 0f, 0xB8000000);
        float menuW = 168f * d;
        float rowH = 46f * d;
        float pad = 6f * d;
        float menuH = 4f * rowH + 2f * pad;
        boolean placeRight = v.arabic || anchor == null || anchor.centerX() < getWidth() / 2f;
        float menuLeft = placeRight
                ? getWidth() - v.insetRight - 12f * d - menuW
                : v.insetLeft + 12f * d;
        float anchorTop = anchor != null ? anchor.top : region.top + 10f * d;
        float minTop = region.top + 6f * d;
        float menuTop = clamp(anchorTop, minTop,
                Math.max(minTop, region.bottom - menuH - 6f * d));
        RectF menu = new RectF(menuLeft, menuTop, menuLeft + menuW, menuTop + menuH);
        renderer.drawFrame(c, menu, 14f * d, Renderer.COLOR_CARD,
                Renderer.COLOR_BORDER, 1f * d);
        String[] labels = {
                Strings.clipboardPaste(v.arabic),
                entry.pinned ? Strings.clipboardUnpin(v.arabic) : Strings.clipboardPin(v.arabic),
                Strings.clipboardEdit(v.arabic),
                Strings.clipboardDelete(v.arabic)
        };
        int[] icons = {Icons.CLIPBOARD, Icons.PIN, Icons.EDIT, Icons.TRASH};
        int[] actions = {HIT_CLIP_MENU_PASTE, HIT_CLIP_MENU_PIN, HIT_CLIP_MENU_EDIT,
                HIT_CLIP_MENU_DELETE};
        float textSize = 16f * d;
        for (int i = 0; i < 4; i++) {
            float rowTop = menu.top + pad + i * rowH;
            RectF row = new RectF(menu.left, rowTop, menu.right, rowTop + rowH);
            if (i > 0) {
                renderer.drawRoundRect(c, menu.left + 10f * d, rowTop, menu.right - 10f * d,
                        rowTop + 1f * d, 0f, Renderer.COLOR_BORDER);
            }
            float iconCx = v.arabic ? row.right - 28f * d : row.left + 28f * d;
            tmpRect.set(iconCx - 11f * d, row.centerY() - 11f * d, iconCx + 11f * d,
                    row.centerY() + 11f * d);
            renderer.drawIcon(c, icons[i], tmpRect, Renderer.COLOR_TEXT,
                    Renderer.COLOR_CARD);
            float tx = v.arabic ? iconCx - 24f * d : iconCx + 24f * d;
            Paint.Align align = v.arabic ? Paint.Align.RIGHT : Paint.Align.LEFT;
            renderer.drawText(c, labels[i], tx, renderer.centeredBaseline(row, textSize),
                    textSize, Renderer.COLOR_TEXT, align, false);
            addHit(actions[i], null, entry.id, -1, row);
        }
    }

    private String tailFit(String text, float sizePx, float maxWidth) {
        String value = text;
        while (value.length() > 1 && renderer.measureText(value, sizePx, false) > maxWidth) {
            int cut = Character.offsetByCodePoints(value, 0, 1);
            value = value.substring(cut);
        }
        return value;
    }

    void drawClipEditPage(Canvas c) {
        float d = density();
        drawHeader(c, Strings.clipboardEdit(v.arabic), HIT_CLIP_EDIT_CANCEL,
                Strings.clipboardSave(v.arabic));
        float barTop = v.insetTop + headerHeight() + 4f * d;
        float barBottom = barTop + textBarHeight() - 6f * d;
        RectF bar = new RectF(v.insetLeft + 12f * d, barTop, getWidth() - v.insetRight - 12f * d,
                barBottom);
        renderer.drawFrame(c, bar, 14f * d, Renderer.COLOR_KEY,
                Renderer.COLOR_BORDER, 1f * d);
        String text = clipEditBuffer.toString();
        float size = 16f * d;
        String shown = tailFit(text + "|", size, bar.width() - 28f * d);
        boolean rtl = Strings.containsArabic(text) || (text.isEmpty() && v.arabic);
        Paint.Align align = rtl ? Paint.Align.RIGHT : Paint.Align.LEFT;
        float tx = rtl ? bar.right - 14f * d : bar.left + 14f * d;
        c.save();
        c.clipRect(bar);
        renderer.drawText(c, shown, tx, renderer.centeredBaseline(bar, size), size,
                Renderer.COLOR_TEXT, align, false);
        c.restore();
        drawKeyRows(c);
    }

    void saveClipEdit() {
        String text = clipEditBuffer.toString().trim();
        if (!text.isEmpty() && clipEditId >= 0) {
            clipboardStore.update(clipEditId, text);
        }
        clipEditBuffer.setLength(0);
        clipEditId = -1L;
        openPage(PAGE_CLIPBOARD);
    }

    private void cancelClipEdit() {
        clipEditBuffer.setLength(0);
        clipEditId = -1L;
        openPage(PAGE_CLIPBOARD);
    }

    private void startClipEdit(long id) {
        ClipboardStore.Entry entry = findEntry(id);
        if (entry == null) {
            return;
        }
        clipMenuId = -1L;
        clipEditId = id;
        clipEditBuffer.setLength(0);
        clipEditBuffer.append(entry.text);
        v.editSymbols = false;
        v.page = PAGE_CLIP_EDIT;
        v.scrollY = 0f;
        clearTouch();
        invalidate();
        requestLayout();
    }

    private void togglePinned(long id) {
        ClipboardStore.Entry entry = findEntry(id);
        if (entry != null) {
            clipboardStore.togglePinned(entry);
        }
    }

    private void deleteEntry(long id) {
        ClipboardStore.Entry entry = findEntry(id);
        if (entry != null) {
            clipboardStore.delete(entry);
        }
    }
}

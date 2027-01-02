package io.github.alaa91h.kibo;

import android.graphics.RectF;

/** One tappable region recorded while a panel draws. */
final class Hit {
    final int action;
    final String text;
    final long id;
    final int index;
    final RectF rect = new RectF();

    Hit(int action, String text, long id, int index) {
        this.action = action;
        this.text = text;
        this.id = id;
        this.index = index;
    }
}

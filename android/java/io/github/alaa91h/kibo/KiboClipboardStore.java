package io.github.alaa91h.kibo;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Local, persistent clipboard history used by the clipboard page. */
final class KiboClipboardStore {
    static final class Entry {
        final long id;
        String text;
        boolean pinned;
        final long time;

        Entry(long id, String text, boolean pinned, long time) {
            this.id = id;
            this.text = text;
            this.pinned = pinned;
            this.time = time;
        }
    }

    private static final int MAX_ENTRIES = 60;
    private static final int MAX_TEXT_CHARS = 12000;

    private final SharedPreferences prefs;
    private final List<Entry> entries = new ArrayList<>();
    private boolean paused;
    private long nextId = 1;
    private Runnable onChange;

    KiboClipboardStore(Context context) {
        prefs = context.getApplicationContext()
                .getSharedPreferences("kibo_clipboard", Context.MODE_PRIVATE);
        load();
    }

    void setOnChangeListener(Runnable listener) {
        onChange = listener;
    }

    private void changed() {
        if (onChange != null) {
            onChange.run();
        }
    }

    private void load() {
        paused = prefs.getBoolean("paused", false);
        String raw = prefs.getString("entries", "[]");
        try {
            JSONArray array = new JSONArray(raw);
            for (int i = 0; i < array.length(); i++) {
                JSONObject object = array.optJSONObject(i);
                if (object == null) {
                    continue;
                }
                String text = object.optString("text", "");
                if (text.length() == 0) {
                    continue;
                }
                Entry entry = new Entry(object.optLong("id", nextId), text,
                        object.optBoolean("pinned", false), object.optLong("time", 0L));
                entries.add(entry);
                nextId = Math.max(nextId, entry.id + 1L);
            }
        } catch (Exception ignored) {
            entries.clear();
        }
    }

    private void save() {
        try {
            JSONArray array = new JSONArray();
            for (Entry entry : entries) {
                JSONObject object = new JSONObject();
                object.put("id", entry.id);
                object.put("text", entry.text);
                object.put("pinned", entry.pinned);
                object.put("time", entry.time);
                array.put(object);
            }
            prefs.edit().putString("entries", array.toString()).apply();
        } catch (Exception ignored) {
            // Keep the in-memory history when persistence fails.
        }
    }

    private Entry byId(long id) {
        for (Entry entry : entries) {
            if (entry.id == id) {
                return entry;
            }
        }
        return null;
    }

    private void trim() {
        for (int i = entries.size() - 1; i >= 0 && entries.size() > MAX_ENTRIES; i--) {
            if (!entries.get(i).pinned) {
                entries.remove(i);
            }
        }
        while (entries.size() > MAX_ENTRIES) {
            entries.remove(entries.size() - 1);
        }
    }

    /** Record a new system clipboard text; ignores paused or empty copies. */
    boolean recordCopy(CharSequence value) {
        if (paused || value == null) {
            return false;
        }
        String original = value.toString();
        if (original.trim().isEmpty()) {
            return false;
        }
        String text = original.length() > MAX_TEXT_CHARS
                ? original.substring(0, MAX_TEXT_CHARS) : original;
        Entry existing = null;
        for (Entry entry : entries) {
            if (entry.text.equals(text)) {
                existing = entry;
                break;
            }
        }
        boolean pinned = existing != null && existing.pinned;
        long id = existing != null ? existing.id : nextId++;
        if (existing != null) {
            entries.remove(existing);
        }
        entries.add(0, new Entry(id, text, pinned, System.currentTimeMillis()));
        trim();
        save();
        changed();
        return true;
    }

    List<Entry> recent() {
        List<Entry> out = new ArrayList<>();
        for (Entry entry : entries) {
            if (!entry.pinned) {
                out.add(entry);
            }
        }
        return out;
    }

    List<Entry> pinned() {
        List<Entry> out = new ArrayList<>();
        for (Entry entry : entries) {
            if (entry.pinned) {
                out.add(entry);
            }
        }
        return out;
    }

    boolean isEmpty() {
        return entries.isEmpty();
    }

    boolean isPaused() {
        return paused;
    }

    void setPaused(boolean value) {
        if (paused == value) {
            return;
        }
        paused = value;
        prefs.edit().putBoolean("paused", value).apply();
        changed();
    }

    void togglePinned(Entry entry) {
        Entry stored = byId(entry.id);
        if (stored == null) {
            return;
        }
        stored.pinned = !stored.pinned;
        save();
        changed();
    }

    void delete(Entry entry) {
        Entry stored = byId(entry.id);
        if (stored == null) {
            return;
        }
        entries.remove(stored);
        save();
        changed();
    }

    /** Replace the text of an existing entry (used by the clipboard editor). */
    boolean update(long id, String value) {
        Entry stored = byId(id);
        if (stored == null || value == null) {
            return false;
        }
        String trimmed = value.trim();
        if (trimmed.isEmpty()) {
            return false;
        }
        String text = trimmed.length() > MAX_TEXT_CHARS
                ? trimmed.substring(0, MAX_TEXT_CHARS) : trimmed;
        for (Entry entry : entries) {
            if (entry != stored && entry.text.equals(text)) {
                entries.remove(entry);
                break;
            }
        }
        stored.text = text;
        save();
        changed();
        return true;
    }
}

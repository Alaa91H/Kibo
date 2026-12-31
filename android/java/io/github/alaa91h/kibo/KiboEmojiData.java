package io.github.alaa91h.kibo;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Bundled emoji and kaomoji data shared by the picker pages. */
final class KiboEmojiData {
    static final class Emoji {
        final String glyph;
        final String name;
        final String keywords;
        final int group;

        Emoji(String glyph, int group, String name, String keywords) {
            this.glyph = glyph;
            this.group = group;
            this.name = name;
            this.keywords = keywords;
        }
    }

    static final class Group {
        final String id;
        final String name;
        final String icon;
        final List<Emoji> emojis = new ArrayList<>();

        Group(String id, String name, String icon) {
            this.id = id;
            this.name = name;
            this.icon = icon;
        }
    }

    static final class Kaomoji {
        final String text;
        final String keywords;

        Kaomoji(String text, String keywords) {
            this.text = text;
            this.keywords = keywords;
        }
    }

    static final class KaomojiCategory {
        final String id;
        final String name;
        final List<Kaomoji> items = new ArrayList<>();

        KaomojiCategory(String id, String name) {
            this.id = id;
            this.name = name;
        }
    }

    private static final int MAX_RECENT = 32;
    private static final int MAX_SEARCH_RESULTS = 240;
    private static final String[][] ARABIC_KEYWORDS = {
            {"قلب", "heart"}, {"حب", "heart love"}, {"وجه", "face smiley"},
            {"وجوه", "face"}, {"يد", "hand"}, {"سيارة", "car"},
            {"طعام", "food"}, {"قطة", "cat"}, {"كلب", "dog"},
            {"شمس", "sun"}, {"قمر", "moon"}, {"نجمة", "star"},
            {"نار", "fire"}, {"ماء", "water"}, {"زهرة", "flower"},
            {"علم", "flag"}, {"بكاء", "cry"}, {"غضب", "angry"},
            {"نوم", "sleep"}, {"موسيقى", "music"}, {"كرة", "ball"},
            {"كتاب", "book"}, {"هاتف", "phone"}, {"ساعة", "clock"},
            {"هدية", "gift"}, {"طائرة", "airplane"}, {"قطار", "train"},
            {"حيوان", "animal"}, {"طبيعة", "nature"}, {"عناق", "hug"},
    };

    private static KiboEmojiData cached;

    static synchronized KiboEmojiData get(Context context) {
        if (cached == null) {
            cached = new KiboEmojiData(context.getApplicationContext());
        }
        return cached;
    }

    private final List<Group> groups = new ArrayList<>();
    private final List<KaomojiCategory> kaomoji = new ArrayList<>();
    private final Map<String, Emoji> byGlyph = new HashMap<>();
    private final List<String> recent = new ArrayList<>();
    private final SharedPreferences prefs;

    private KiboEmojiData(Context context) {
        prefs = context.getSharedPreferences("kibo_emoji", Context.MODE_PRIVATE);
        loadEmoji(context);
        loadKaomoji(context);
        loadRecent();
    }

    private static String readAsset(Context context, String name) {
        try (InputStream in = context.getAssets().open(name)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int read;
            while ((read = in.read(buffer)) != -1) {
                out.write(buffer, 0, read);
            }
            return new String(out.toByteArray(), "UTF-8");
        } catch (Exception error) {
            return "";
        }
    }

    private void loadEmoji(Context context) {
        try {
            JSONObject root = new JSONObject(readAsset(context, "emoji.json"));
            JSONArray groupArray = root.optJSONArray("groups");
            if (groupArray != null) {
                for (int i = 0; i < groupArray.length(); i++) {
                    JSONObject object = groupArray.optJSONObject(i);
                    if (object == null) {
                        continue;
                    }
                    groups.add(new Group(object.optString("id", "group" + i),
                            object.optString("name", ""), object.optString("icon", "")));
                }
            }
            JSONArray emojiArray = root.optJSONArray("emoji");
            if (emojiArray != null) {
                for (int i = 0; i < emojiArray.length(); i++) {
                    JSONArray row = emojiArray.optJSONArray(i);
                    if (row == null) {
                        continue;
                    }
                    String glyph = row.optString(0, "");
                    int groupIndex = row.optInt(1, 0);
                    if (glyph.isEmpty() || groupIndex < 0 || groupIndex >= groups.size()) {
                        continue;
                    }
                    Emoji emoji = new Emoji(glyph, groupIndex,
                            row.optString(3, ""), row.optString(4, ""));
                    groups.get(groupIndex).emojis.add(emoji);
                    if (!byGlyph.containsKey(glyph)) {
                        byGlyph.put(glyph, emoji);
                    }
                }
            }
        } catch (Exception ignored) {
            groups.clear();
            byGlyph.clear();
        }
    }

    private void loadKaomoji(Context context) {
        try {
            JSONObject root = new JSONObject(readAsset(context, "kaomoji.json"));
            JSONArray array = root.optJSONArray("categories");
            if (array == null) {
                return;
            }
            for (int i = 0; i < array.length(); i++) {
                JSONObject object = array.optJSONObject(i);
                if (object == null) {
                    continue;
                }
                KaomojiCategory category = new KaomojiCategory(
                        object.optString("id", "category" + i), object.optString("name", ""));
                JSONArray items = object.optJSONArray("items");
                if (items != null) {
                    for (int j = 0; j < items.length(); j++) {
                        JSONArray row = items.optJSONArray(j);
                        if (row == null) {
                            continue;
                        }
                        String text = row.optString(0, "");
                        if (!text.isEmpty()) {
                            category.items.add(new Kaomoji(text, row.optString(1, "")));
                        }
                    }
                }
                kaomoji.add(category);
            }
        } catch (Exception ignored) {
            kaomoji.clear();
        }
    }

    private void loadRecent() {
        try {
            JSONArray array = new JSONArray(prefs.getString("recent", "[]"));
            for (int i = 0; i < array.length() && recent.size() < MAX_RECENT; i++) {
                String glyph = array.optString(i, "");
                if (byGlyph.containsKey(glyph) && !recent.contains(glyph)) {
                    recent.add(glyph);
                }
            }
        } catch (Exception ignored) {
            recent.clear();
        }
    }

    List<Group> groups() {
        return groups;
    }

    List<KaomojiCategory> kaomojiCategories() {
        return kaomoji;
    }

    List<Emoji> recentEmojis() {
        List<Emoji> out = new ArrayList<>();
        for (String glyph : recent) {
            Emoji emoji = byGlyph.get(glyph);
            if (emoji != null) {
                out.add(emoji);
            }
        }
        return out;
    }

    void addRecentEmoji(String glyph) {
        if (!byGlyph.containsKey(glyph)) {
            return;
        }
        recent.remove(glyph);
        recent.add(0, glyph);
        while (recent.size() > MAX_RECENT) {
            recent.remove(recent.size() - 1);
        }
        try {
            JSONArray array = new JSONArray();
            for (String item : recent) {
                array.put(item);
            }
            prefs.edit().putString("recent", array.toString()).apply();
        } catch (Exception ignored) {
            // Recents still work for this session.
        }
    }

    List<Emoji> search(String rawQuery, boolean arabic) {
        String query = rawQuery == null ? "" : rawQuery.trim().toLowerCase(Locale.ROOT);
        if (query.isEmpty()) {
            return new ArrayList<>();
        }
        if (arabic) {
            for (Group group : groups) {
                String localized = KiboStrings.groupName(true, group.id).toLowerCase(Locale.ROOT);
                if (localized.contains(query) || query.contains(localized)) {
                    return new ArrayList<>(group.emojis);
                }
            }
        }
        List<String> tokens = new ArrayList<>();
        for (String token : query.split("\\s+")) {
            if (!token.isEmpty()) {
                tokens.add(token);
            }
        }
        if (tokens.isEmpty()) {
            return new ArrayList<>();
        }
        // Emoji names and keywords are English only, so Arabic query words are
        // translated to English keywords instead of being matched literally.
        List<String> required = new ArrayList<>();
        List<String> mapped = new ArrayList<>();
        for (String token : tokens) {
            if (KiboStrings.containsArabic(token)) {
                for (String[] pair : ARABIC_KEYWORDS) {
                    if (token.contains(pair[0])) {
                        for (String word : pair[1].split(" ")) {
                            if (!mapped.contains(word)) {
                                mapped.add(word);
                            }
                        }
                    }
                }
            } else if (!required.contains(token)) {
                required.add(token);
            }
        }
        if (required.isEmpty() && mapped.isEmpty()) {
            return new ArrayList<>();
        }
        List<Emoji> results = new ArrayList<>();
        for (Group group : groups) {
            String prefix = (group.id + " " + group.name + " "
                    + KiboStrings.groupName(true, group.id)).toLowerCase(Locale.ROOT);
            for (Emoji emoji : group.emojis) {
                String haystack = (emoji.name + " " + emoji.keywords + " " + prefix)
                        .toLowerCase(Locale.ROOT);
                boolean matches = true;
                for (String term : required) {
                    if (!haystack.contains(term)) {
                        matches = false;
                        break;
                    }
                }
                if (matches && !mapped.isEmpty()) {
                    boolean mappedMatch = false;
                    for (String word : mapped) {
                        if (haystack.contains(word)) {
                            mappedMatch = true;
                            break;
                        }
                    }
                    matches = mappedMatch;
                }
                if (matches) {
                    results.add(emoji);
                    if (results.size() >= MAX_SEARCH_RESULTS) {
                        return results;
                    }
                }
            }
        }
        return results;
    }
}

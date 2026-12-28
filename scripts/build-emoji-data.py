#!/usr/bin/env python3
"""Rebuild data/emoji.json from Unicode emoji-test.txt and the previous file.

Usage:
    python3 scripts/build-emoji-data.py [--test data/emoji-test.txt]
        [--old data/emoji.json] [--out data/emoji.json]

Every fully-qualified entry of emoji-test.txt is kept, so the emoji set
matches the Unicode file exactly (checked by the kibo-core unit test
`emoji_data_matches_emoji_test_exactly`). Keywords of entries already in the
previous emoji.json are preserved; new entries reuse the keywords of their
base emoji (after removing skin tone modifiers) or use the words of their
Unicode name. The `popular` ranking is kept from the previous file.

Exit status is non-zero when the inputs are missing or malformed.
"""
import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIN_TONES = "\U0001F3FB\U0001F3FC\U0001F3FD\U0001F3FE\U0001F3FF"

# Unicode group name -> Kibo group id. Icons come from the previous emoji.json.
GROUP_IDS = {
    "Smileys & Emotion": "smileys",
    "People & Body": "people",
    "Animals & Nature": "animals",
    "Food & Drink": "food",
    "Travel & Places": "travel",
    "Activities": "activities",
    "Objects": "objects",
    "Symbols": "symbols",
    "Flags": "flags",
}


def slug_for_subgroup(name: str, known: list[str]) -> str:
    """Map a Unicode subgroup name to the existing slug when one matches."""
    candidate = name.lower().replace(" ", "-")
    for existing in known:
        if existing.replace("-", " ").replace("&", "and") == name.lower().replace("&", "and"):
            return existing
        if existing == candidate:
            return existing
    return candidate


def parse_emoji_test(text: str):
    """Yield (group_name, subgroup_name, glyph, version, name) for fq entries."""
    group = ""
    subgroup = ""
    out = []
    for line in text.splitlines():
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        if line.startswith("# subgroup:"):
            subgroup = line.split(":", 1)[1].strip()
            continue
        if line.startswith("#") or ";" not in line:
            continue
        codes, rest = line.split(";", 1)
        status, _, tail = rest.partition("#")
        if status.strip() != "fully-qualified":
            continue
        tail = tail.strip()
        match = re.match(r"^(\S+)\s+E(\d+(?:\.\d+)?)\s+(.*)$", tail)
        if not match:
            continue
        glyph, version, name = match.group(1), match.group(2), match.group(3).strip()
        codes = codes.strip()
        if not codes:
            continue
        out.append((group, subgroup, glyph, version, name))
    return out


def name_keywords(name: str) -> list[str]:
    words = []
    for word in re.findall(r"[a-z0-9]+", name.lower()):
        if word not in words:
            words.append(word)
    return sorted(words)


def base_glyph(glyph: str) -> str:
    return "".join(ch for ch in glyph if ch not in SKIN_TONES)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--test", default=str(ROOT / "data" / "emoji-test.txt"))
    parser.add_argument("--old", default=str(ROOT / "data" / "emoji.json"))
    parser.add_argument("--out", default=str(ROOT / "data" / "emoji.json"))
    args = parser.parse_args()

    test_path = Path(args.test)
    old_path = Path(args.old)
    if not test_path.is_file():
        print(f"missing emoji-test file: {test_path}", file=sys.stderr)
        return 1
    test_text = test_path.read_text(encoding="utf-8")
    old = {}
    old_subgroups: list[str] = []
    old_groups: list[dict] = []
    popular: list[str] = []
    cldr_version = ""
    if old_path.is_file():
        old = json.loads(old_path.read_text(encoding="utf-8"))
        old_subgroups = list(old.get("subgroups", []))
        old_groups = list(old.get("groups", []))
        popular = list(old.get("popular", []))
        cldr_version = old.get("cldrVersion", "")

    version_match = re.search(r"^# Version: (\S+)", test_text, re.MULTILINE)
    emoji_version = version_match.group(1) if version_match else ""
    rows = parse_emoji_test(test_text)
    if not rows or not emoji_version:
        print("emoji-test file has no version or entries", file=sys.stderr)
        return 1

    # Keep the known groups first (same ids and icons), then any new group.
    groups = [dict(g) for g in old_groups if g.get("id")]
    group_index = {GROUP_IDS[g["name"]]: i for i, g in enumerate(groups) if g.get("name") in GROUP_IDS}
    icons = {
        "Smileys & Emotion": "😀",
        "People & Body": "👋",
        "Animals & Nature": "🐻",
        "Food & Drink": "🍔",
        "Travel & Places": "🚗",
        "Activities": "⚽",
        "Objects": "💡",
        "Symbols": "🔣",
        "Flags": "🏁",
    }
    for group_name, group_id in GROUP_IDS.items():
        if group_id not in group_index:
            group_index[group_id] = len(groups)
            groups.append({"id": group_id, "name": group_name, "icon": icons[group_name]})

    old_emoji = {e[0]: e for e in old.get("emoji", []) if isinstance(e, list) and e}
    old_by_base: dict[str, list] = {}
    for glyph, entry in old_emoji.items():
        base = base_glyph(glyph)
        if base == glyph or base not in old_by_base:
            old_by_base[base] = entry

    subgroups = list(old_subgroups)
    subgroup_names = {s: s for s in subgroups}
    entries = []
    seen = set()
    for group_name, subgroup_name, glyph, version, name in rows:
        if glyph in seen or group_name not in GROUP_IDS:
            continue
        seen.add(glyph)
        subgroup_key = subgroup_name.strip().lower()
        slug = None
        for existing in subgroups:
            if existing.lower() == subgroup_key or existing == slug_for_subgroup(subgroup_name, subgroups):
                slug = existing
                break
        if slug is None:
            slug = slug_for_subgroup(subgroup_name, subgroups)
            subgroups.append(slug)
            subgroup_names[slug] = subgroup_name
        prev = old_emoji.get(glyph)
        if prev is not None and len(prev) >= 7:
            keywords = prev[4]
            skins = prev[6]
        else:
            source = prev if prev is not None else old_by_base.get(base_glyph(glyph))
            if source is not None and len(source) >= 5 and source[4]:
                keywords = source[4]
            else:
                keywords = "|".join(name_keywords(name))
            skins = 0
        group_id = GROUP_IDS[group_name]
        entries.append(
            [
                glyph,
                group_index[group_id],
                subgroups.index(slug),
                name.lower(),
                keywords,
                version,
                skins,
            ]
        )

    present = {e[0] for e in entries}
    data = {
        "emojiVersion": emoji_version,
        "cldrVersion": cldr_version,
        "groups": groups,
        "subgroups": subgroups,
        "fields": ["emoji", "group", "subgroup", "name", "keywords", "version", "skinTones"],
        "emoji": entries,
        "popular": [g for g in popular if g in present],
    }
    out_path = Path(args.out)
    out_path.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"wrote {len(entries)} emoji ({len(subgroups)} subgroups) to {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

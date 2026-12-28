# Emoji data sources

`emoji.json` and `kaomoji.json` were ported into Kibo from the KBoard reference
repository at commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`
(`data/emoji/`). The KBoard generator (`data/emoji/generate.py`) is not part of
Kibo; these files are shipped as data and read by `kibo_core::emoji`.
`emoji.json` keeps fully-qualified emoji only, with group, subgroup, name,
keywords, Unicode emoji version and the five uniform skin tone variants where
they exist. Kibo added 26 kaomoji to `kaomoji.json` (174 KBoard items -> 200
total); Kibo additions are GPL-3.0-only.

| File | Source | Version | Licence |
| --- | --- | --- | --- |
| `emoji.json` groups, names, order, versions, skin tones (all 3963 fully-qualified entries) | `data/emoji-test.txt` copied from Unicode, https://unicode.org/Public/emoji/latest/emoji-test.txt (Date 2026-04-30) | Emoji 18.0 | Unicode License v3 (https://www.unicode.org/license.txt) |
| `emoji.json` keywords | Unicode CLDR English annotations, npm `cldr-annotations-full` and `cldr-annotations-derived-full` (`annotations/en`, `annotationsDerived/en`) via cdn.jsdelivr.net | CLDR 48.2.0 | Unicode License v3 (https://www.unicode.org/license.txt) |
| `emoji.json` `popular` ranking and file assembly | Curated for KBoard, commit `5988781c` | | GPL-3.0-only |
| `kaomoji.json` base items | Curated for KBoard, commit `5988781c` (174 items) | | GPL-3.0-only |
| `kaomoji.json` additions | Written for Kibo (26 items) | | GPL-3.0-only |

The in-keyboard emoji browser hides emoji whose glyphs the installed fonts
cannot draw (`emoji_ui::keep_supported`, checked with a Pango layout on the
window context); `kibo emoji` searches the full data file.

## Rebuilding emoji.json

`python3 scripts/build-emoji-data.py` rebuilds `data/emoji.json` from
`data/emoji-test.txt` and the previous file. It keeps every fully-qualified
entry of `emoji-test.txt` (so the set matches Unicode exactly), keeps the
previous keywords and skin-tone lists for entries that already existed, takes
keywords for new entries from their base emoji or Unicode name, and keeps the
KBoard `popular` ranking. The unit test
`emoji::tests::emoji_data_matches_emoji_test_exactly` checks the exact match;
entries that need clipboard paste (ZWJ sequences, subdivision flags, keycaps)
are selected by `emoji::needs_paste_fallback`.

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
| `emoji.json` groups, names, order, versions, skin tones | Unicode `emoji-test.txt`, https://unicode.org/Public/18.0.0/emoji/emoji-test.txt | Emoji 18.0 | Unicode License v3 (https://www.unicode.org/license.txt) |
| `emoji.json` keywords | Unicode CLDR English annotations, npm `cldr-annotations-full` and `cldr-annotations-derived-full` (`annotations/en`, `annotationsDerived/en`) via cdn.jsdelivr.net | CLDR 48.2.0 | Unicode License v3 (https://www.unicode.org/license.txt) |
| `emoji.json` `popular` ranking and file assembly | Curated for KBoard, commit `5988781c` | | GPL-3.0-only |
| `kaomoji.json` base items | Curated for KBoard, commit `5988781c` (174 items) | | GPL-3.0-only |
| `kaomoji.json` additions | Written for Kibo (26 items) | | GPL-3.0-only |

Hiding emoji that the installed font cannot draw is planned for the K5 UI and
is not implemented in Kibo yet; `kibo emoji` searches the full data file.

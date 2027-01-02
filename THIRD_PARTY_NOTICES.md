# Third-party notices

Kibo is licensed under **GPL-3.0-only** (see `LICENSE`). On 2026-12-27 the
user approved porting features and data from KBoard, so the combined work is
distributed under GPL-3.0-only. Original Kibo code that predates the port was
GPL-3.0-or-later; it is included here under GPL-3.0-only as part of the
combined work.

This file is the single record of third-party data, fonts, dictionaries,
sounds and licenses. The former source notes under `data/` are merged here.

## KBoard port

Reference: [KBoard](https://github.com/DevL0rd/KBoard) at commit
`5988781c8ad207cbcb4b1868e92897cb771ff18c`, read-only clone at
`../KBoard-ref` (outside this repository). KBoard is licensed GPL-3.0-only.
Copyright: DevL0rd and KBoard contributors (see the SPDX headers in the
reference `src/`); GPL-3.0-only. The KBoard name and logo are not used by Kibo.
Every ported module header names its KBoard source paths and the commit above.

New Rust modules whose behavior and data formats are ported from KBoard carry
`SPDX-License-Identifier: GPL-3.0-only`, `SPDX-FileCopyrightText` lines for
Kibo and KBoard contributors, the KBoard source paths and the commit
`5988781c8ad207cbcb4b1868e92897cb771ff18c` in their header and in this file:

| Kibo file | KBoard source | Notes |
|---|---|---|
| `crates/domain/src/freq.rs` | `data/dictionaries/` format, `src/predict/` behavior | English frequency and n-gram data ported; Arabic frequency and n-gram data built from the same open sources; engine written in Rust |
| `crates/domain/src/typing.rs` | shortcut, nearby-key, double-space and sentence-capitalization behavior | Rust implementation, no KBoard code copied |
| `crates/domain/src/emoji.rs` | `data/emoji/emoji.json`, `data/emoji/kaomoji.json`, `src/emoji/` behavior | Data ported; search/prefs written in Rust |
| `crates/desktop/src/emoji_ui.rs` | `src/emoji/` and emoji picker UI behavior | Rust UI state only, no KBoard code copied |
| `crates/domain/src/clipboard_detect.rs` | `src/clipboard/clipboarddetect.*`, card/OTP behavior | Rust implementation, no KBoard code copied |
| `crates/domain/src/clipboard_chip.rs` | `src/clipboard/clipboardlatest.cpp`, `src/ui/qml/ClipboardChip.qml` behavior | Fresh-copy lifetime and chip state in Rust, no KBoard code copied |
| `crates/domain/src/settings_view.rs` | `src/config/settingsbridge.cpp` and settings UI behavior | Settings page grouping, search matching and modified-marker model in Rust, no KBoard code copied |

## Ported and bundled data

| File | Contents | Source and license |
|---|---|---|
| `data/emoji.json` | 3963 fully-qualified emoji with groups, names, keywords, versions, skin tones (rebuilt 2026-12-28 from `data/emoji-test.txt` by `scripts/build-emoji-data.py`; earlier 1923 entries from KBoard `data/emoji/emoji.json`, commit `5988781c`) | Unicode `emoji-test.txt` 18.0 (Date 2026-04-30) and CLDR 48.2.0 English annotations, Unicode License v3 (https://www.unicode.org/license.txt); popularity ranking curated by KBoard (GPL-3.0-only). |
| `data/emoji-test.txt` | Unicode emoji-test data, Version 18.0, Date 2026-04-30 | Unicode, Inc., https://unicode.org/Public/emoji/latest/emoji-test.txt, Unicode License v3 (https://www.unicode.org/license.txt). |
| `data/fonts/ColorEmojiFont-Regular.ttf`, `data/fonts/OFL.txt` | Bundled color emoji font derived from Noto Color Emoji 2.055 with the family renamed to the neutral `Color Emoji Font`; license copy in `data/fonts/OFL.txt` | Noto Color Emoji, https://github.com/googlefonts/noto-emoji, Copyright 2022 Google Inc., SIL Open Font License 1.1 (https://openfontlicense.org/). |
| `data/hunspell/en_US.aff`, `en_US.dic`, `README_en_US.txt` | SCOWL en_US Hunspell dictionary | LibreOffice `dictionaries` repository (en/), https://github.com/LibreOffice/dictionaries; GPL-2.0 / LGPL-2.1 / MPL-1.1 (see `data/hunspell/README_en_US.txt`). |
| `data/hunspell/ar.aff`, `ar.dic`, `README_ar.txt`, `COPYING.txt` | Ayaspell Arabic Hunspell dictionary | LibreOffice `dictionaries` repository (ar/), https://github.com/LibreOffice/dictionaries; GPL-3.0 / LGPL-2.1 / MPL-1.1 / AGPL-3.0 (see `data/hunspell/COPYING.txt`). |
| `data/kaomoji.json` | Kaomoji categories and items (200 after Kibo additions) | KBoard `data/emoji/kaomoji.json` (commit `5988781c`, GPL-3.0-only), plus 26 additional kaomoji written for Kibo (174 -> 200) (GPL-3.0-only). |
| `data/dictionaries/en.freq` | English word frequency list (~94k words) | KBoard `data/dictionaries/en.freq`. Derived from FrequencyWords / OpenSubtitles 2018 by Hermit Dave, CC-BY-SA-4.0. Adapted database, redistributed under CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/). |
| `data/dictionaries/en.ngram` | English bigram and trigram counts | KBoard `data/dictionaries/en.ngram`. Counts from Tatoeba (https://tatoeba.org), CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/). |
| `data/dictionaries/ar.freq` | Arabic word frequency list (top 40k folded entries) | Built for Kibo from FrequencyWords / OpenSubtitles 2018 (`content/2018/ar/ar_full.txt`, Hermit Dave). Adapted database, redistributed under CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/). |
| `data/dictionaries/ar.ngram` | Arabic bigram and trigram counts | Built for Kibo with `scripts/build-ar-data.py` from Tatoeba Arabic sentences (`ara_sentences.tsv.bz2`, https://tatoeba.org), Tatoeba contributors, CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/); stock character names are excluded. |
| `data/sounds/click.wav` | Short 14 ms, 1700 Hz decaying sine key click (44.1 kHz mono 16-bit) generated by Kibo's own script | Original project data, CC0 1.0 (public domain dedication); no third-party recording was used. |
| `data/translate/latin_words.tsv` | Latin-to-Arabic transliteration word table used by the `arabized_english` writing style | Original project data, GPL-3.0-only as part of the combined work. |
| `data/en_words.txt` | 305 English completion words | Original project data, GPL-3.0-only as part of the combined work. |
| `data/ar_words.txt` | 280 Arabic completion words | Original project data, GPL-3.0-only as part of the combined work. |
| `data/i18n/*.json` | 75 interface locale catalogs | Original project data, GPL-3.0-only as part of the combined work. |

### Emoji data details

`emoji.json` and `kaomoji.json` were ported from the KBoard reference
repository at commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`
(`data/emoji/`). The KBoard generator (`data/emoji/generate.py`) is not part of
Kibo; these files are shipped as data and read by `domain::emoji`.
`emoji.json` keeps fully-qualified emoji only, with group, subgroup, name,
keywords, Unicode emoji version and the five uniform skin tone variants where
they exist. Kibo added 26 kaomoji to `kaomoji.json` (174 KBoard items -> 200
total); Kibo additions are GPL-3.0-only.

- `emoji.json` keywords: Unicode CLDR English annotations, npm
  `cldr-annotations-full` and `cldr-annotations-derived-full`
  (`annotations/en`, `annotationsDerived/en`) via cdn.jsdelivr.net, CLDR
  48.2.0, Unicode License v3.
- `emoji.json` `popular` ranking and file assembly: curated for KBoard, commit
  `5988781c`, GPL-3.0-only.
- Bundled font: derived from Noto Color Emoji 2.055 (2026-09-09) by
  `scripts/rename-emoji-font.py` (COLRv1/SVG build; family `Color Emoji Font`,
  PostScript `ColorEmojiFont`; upstream SHA-256
  `4d82a18d8d95f60ba883ce242bbadbf84a576e987745dd7ba38d71c67cff2d73`, bundled
  SHA-256 `e639d312f8b090c657d482c94b302ea8fb63f5d3e989706ffa139ba97fc8816c`).
  The keyboard registers it with fontconfig before GTK starts
  (`emoji_font::register`). The family is renamed to the neutral
  `Color Emoji Font` so it cannot collide with an older system Noto Color
  Emoji. Emoji labels use that family and the Pango emoji language `und-zsye`
  as label attributes, so Pango picks the bundled color font ahead of text
  fallbacks such as DejaVu, which would draw emoji they cover as monochrome
  symbols. The in-keyboard emoji browser hides emoji whose glyphs the bundled
  font cannot draw (`emoji_ui::keep_supported`, checked against the loaded
  `Color Emoji Font` font and a Pango layout); `kibo emoji` searches the full
  data file.
- Rebuilding: `python3 scripts/build-emoji-data.py` rebuilds `data/emoji.json`
  from `data/emoji-test.txt` and the previous file. It keeps every
  fully-qualified entry of `emoji-test.txt` (so the set matches Unicode
  exactly), keeps the previous keywords and skin-tone lists for entries that
  already existed, takes keywords for new entries from their base emoji or
  Unicode name, and keeps the KBoard `popular` ranking. The unit test
  `emoji::tests::emoji_data_matches_emoji_test_exactly` checks the exact match;
  entries that need clipboard paste (ZWJ sequences, subdivision flags, keycaps)
  are selected by `emoji::needs_paste_fallback`.

### Dictionary data details

`en.freq` and `en.ngram` were copied from the KBoard reference at commit
`5988781c8ad207cbcb4b1868e92897cb771ff18c` (`data/dictionaries/`).
`ar.freq` and `ar.ngram` were built for Kibo with `scripts/build-ar-data.py`
(in this repository) from the same open sources (FrequencyWords / OpenSubtitles
2018 and Tatoeba Arabic sentences) with the same licenses. Kibo ships these
generated files as data; the KBoard build tools named in the reference
(`tools/build_en.py`, `data/emoji/generate.py`) are not part of the Kibo
repository. Kibo loads both the English and Arabic files.

| File | Contents | Licence |
| --- | --- | --- |
| `en.freq` | Top ~94k English words with corpus counts, spelled/cased as accepted by Hunspell `en_US` | CC-BY-SA-4.0 |
| `en.ngram` | English bigram and trigram continuation counts (lowercase keys, `<s>` = sentence start) | CC-BY 2.0 FR |
| `ar.freq` | Top 40k Arabic words with corpus counts, folded with Kibo Arabic rules and shown in the most frequent spelling | CC-BY-SA-4.0 |
| `ar.ngram` | Arabic bigram and trigram continuation counts (folded Arabic keys, up to 8 continuations per context, `<s>` = sentence start), built from Tatoeba Arabic sentences with stock character names excluded | CC-BY 2.0 FR |

Sources:

- **FrequencyWords (OpenSubtitles 2018)**: https://github.com/hermitdave/FrequencyWords
  (`content/2018/en/en_full.txt` and `content/2018/ar/ar_full.txt`), Hermit
  Dave, derived from the OpenSubtitles 2018 corpus
  (http://opus.nlpl.eu/OpenSubtitles2018.php). Content CC-BY-SA-4.0
  (https://creativecommons.org/licenses/by-sa/4.0/); generator code MIT.
  Used for unigram counts in `en.freq` and `ar.freq`; both are adapted
  databases redistributed under CC-BY-SA-4.0. The Arabic snapshot was
  downloaded 2026-12-27 with SHA-256
  `ebb36aeae78e609adc552b32ec91ff2490e1170f8b244d22eef9952d2096d610`; it
  keeps only Arabic-letter words of 2–40 letters, harakat removed, Kibo Arabic
  folding applied, most frequent spelling kept (top 40k entries, 648,568
  bytes).
- **Tatoeba Arabic**: https://downloads.tatoeba.org/exports/per_language/ara/ara_sentences.tsv.bz2,
  Tatoeba contributors, CC-BY 2.0 FR. Snapshot downloaded 2026-12-27 with
  SHA-256
  `cf6c494f11ddac8fa6d2156cf5c8af8e6e211a1be445f55d66c5dff1b5660fb2`.
  Used for bigram/trigram counts in `ar.ngram` (68,978 sentences; 28,397
  contexts: 12,523 single-word and 15,874 two-word; Arabic-letter tokens,
  harakat removed, folded context keys, contexts with at least two
  occurrences, capped at 30,000 bigram and 20,000 trigram contexts, up to 8
  continuations each; 1,535,163 bytes). N-grams containing the corpus' stock
  character names (Tom, Mary, Sami, Layla, Fadil, Dan, Linda, Yanni, Ziri and
  Arabic-attached clitic forms) are excluded.
- **Tatoeba English**: https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences.tsv.bz2,
  Tatoeba contributors, CC-BY 2.0 FR. Used for bigram/trigram counts in
  `en.ngram`, preferred casing of words (`I`, `TV`, `English`) and counts for
  contractions (`don't`, `I'm`) which the OpenSubtitles tokenizer splits
  apart; sentences with stock character names are excluded from the n-grams.
- **Authored word lists**: `CHAT_WORDS` and `TECH_WORDS` in the KBoard
  `tools/build_en.py` (informal chat words such as `lol`, `idk`, `y'all` and
  tech terms such as `KDE`, `GitHub`, `wifi`) were written for KBoard, are
  given a minimum count so they are not autocorrected away, and use the same
  licence as the project.
- **Hunspell en_US build input**: Arch `hunspell-en_us` (SCOWL-derived,
  `/usr/share/hunspell/en_US.dic`), used at build time only to keep valid
  words and pick their spelling; not redistributed in that form.

Rebuilding: the English reference generator is
`python3 tools/build_en.py en_full.txt eng_sentences.tsv.bz2 .` (KBoard
reference). The Arabic data is rebuilt from the snapshots named above with
`python3 scripts/build-ar-data.py ar_full.txt ar.freq ara_sentences.tsv.bz2 ar.ngram`.
It writes `word<TAB>count` for `ar.freq` and `context<TAB>word count...` for
`ar.ngram`, using Kibo's Arabic folding (hamza forms, alef maxsura, teh
marbuta, harakat and tatweel ignored) for keys, keeping the most frequent
corpus spelling for display and skipping n-grams that contain a stock
character name.

Formats: `<lang>.freq` starts with `#kboard-freq 1 <lang>`, then
`word<TAB>count`, sorted by count descending. `<lang>.ngram` starts with
`#kboard-ngram 1 <lang>`, then `context<TAB>next count<TAB>next count...`
where context is one word (bigram) or two words separated by a space
(trigram). Adding a language: add `<lang>.freq` (and optionally
`<lang>.ngram`) under `data/dictionaries/` and install the matching Hunspell
dictionary.

### Hunspell dictionary details

Bundled dictionaries used by `domain::hunspell` are embedded into the binary
and also shipped in `data/hunspell/` for the install script.

| Files | Source | Licence |
| --- | --- | --- |
| `en_US.aff`, `en_US.dic`, `README_en_US.txt` | SCOWL en_US dictionary from LibreOffice `dictionaries` repository (`en/`), https://github.com/LibreOffice/dictionaries | GPL-2.0 / LGPL-2.1 / MPL-1.1 (tri-licensed; see `README_en_US.txt`) |
| `ar.aff`, `ar.dic`, `README_ar.txt`, `COPYING.txt` | Ayaspell Arabic dictionary from LibreOffice `dictionaries` repository (`ar/`), https://github.com/LibreOffice/dictionaries | GPL-3.0 / LGPL-2.1 / MPL-1.1 / AGPL-3.0 (see `COPYING.txt`) |

Downloaded on 2026-12-28 from the `master` branch. `domain::hunspell`
performs affix analysis (prefix, suffix, crossing prefix+suffix, `AF` aliases
and continuation flags); compound rules and suggestion `REP` tables are
ignored.

## Runtime dependencies

Runtime dependencies are listed in `Cargo.lock`; their licenses are reported
by `cargo metadata` and are not copied into this repository. Kibo links GTK4,
xkbcommon, libwayland and X11 libraries from the system. No KBoard binary
code, Qt, KDE Frameworks, whisper.cpp, SDL3 or gamepad database is included.

# Third-party notices

Kibo is licensed under **GPL-3.0-only** (see `LICENSE`). On 2026-12-27 the
user approved porting features and data from KBoard, so the combined work is
distributed under GPL-3.0-only. Original Kibo code that predates the port was
GPL-3.0-or-later; it is included here under GPL-3.0-only as part of the
combined work.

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

## Ported data

| File | Contents | Source and license |
|---|---|---|
| `data/emoji.json` | 3963 fully-qualified emoji with groups, names, keywords, versions, skin tones (rebuilt 2026-12-28 from `data/emoji-test.txt` by `scripts/build-emoji-data.py`; earlier 1923 entries from KBoard `data/emoji/emoji.json`, commit `5988781c`) | Unicode `emoji-test.txt` 18.0 (Date 2026-04-30) and CLDR 48.2.0 English annotations, Unicode License v3 (https://www.unicode.org/license.txt); popularity ranking curated by KBoard (GPL-3.0-only). |
| `data/emoji-test.txt` | Unicode emoji-test data, Version 18.0, Date 2026-04-30 | Unicode, Inc., https://unicode.org/Public/emoji/latest/emoji-test.txt, Unicode License v3 (https://www.unicode.org/license.txt). |
| `data/fonts/ColorEmojiFont-Regular.ttf`, `data/fonts/OFL.txt` | Bundled color emoji font derived from Noto Color Emoji 2.055 with the family renamed to the neutral `Color Emoji Font`; license copy in `data/fonts/OFL.txt` | Noto Color Emoji, https://github.com/googlefonts/noto-emoji, Copyright 2022 Google Inc., SIL Open Font License 1.1 (https://openfontlicense.org/). |
| `data/hunspell/en_US.aff`, `en_US.dic`, `README_en_US.txt` | SCOWL en_US Hunspell dictionary | LibreOffice `dictionaries` repository (en/), https://github.com/LibreOffice/dictionaries; GPL-2.0 / LGPL-2.1 / MPL-1.1 (see `data/hunspell/README_en_US.txt`). |
| `data/hunspell/ar.aff`, `ar.dic`, `README_ar.txt`, `COPYING.txt` | Ayaspell Arabic Hunspell dictionary | LibreOffice `dictionaries` repository (ar/), https://github.com/LibreOffice/dictionaries; GPL-3.0 / LGPL-2.1 / MPL-1.1 / AGPL-3.0 (see `data/hunspell/COPYING.txt`). |
| `data/kaomoji.json` | Kaomoji categories and items (200 after Kibo additions) | KBoard `data/emoji/kaomoji.json` (commit `5988781c`, GPL-3.0-only), plus 26 additional kaomoji written for Kibo (174 -> 200) (GPL-3.0-only). |
| `data/dictionaries/en.freq` | English word frequency list (~94k words) | KBoard `data/dictionaries/en.freq`. Derived from FrequencyWords / OpenSubtitles 2018 by Hermit Dave, CC-BY-SA-4.0. Adapted database, redistributed under CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/). |
| `data/dictionaries/en.ngram` | English bigram and trigram counts | KBoard `data/dictionaries/en.ngram`. Counts from Tatoeba (https://tatoeba.org), CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/). See `data/dictionaries/SOURCES.md`. |
| `data/dictionaries/ar.freq` | Arabic word frequency list (top 40k folded entries) | Built for Kibo from FrequencyWords / OpenSubtitles 2018 (`content/2018/ar/ar_full.txt`, Hermit Dave). Adapted database, redistributed under CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/). See `data/dictionaries/SOURCES.md`. |
| `data/dictionaries/ar.ngram` | Arabic bigram and trigram counts | Built for Kibo with `scripts/build-ar-data.py` from Tatoeba Arabic sentences (`ara_sentences.tsv.bz2`, https://tatoeba.org), Tatoeba contributors, CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/); stock character names are excluded. Snapshot and checksum in `data/dictionaries/SOURCES.md`. |

Source notes copied from the reference: `data/dictionaries/SOURCES.md` and
`data/EMOJI_SOURCES.md`.

## Original Kibo data

| File | Contents | Source and license |
|---|---|---|
| `data/en_words.txt` | 305 English completion words | Original project data, GPL-3.0-only as part of the combined work |
| `data/ar_words.txt` | 280 Arabic completion words | Original project data, GPL-3.0-only as part of the combined work |

## Runtime dependencies

Runtime dependencies are listed in `Cargo.lock`; their licenses are reported
by `cargo metadata` and are not copied into this repository. Kibo links GTK4,
xkbcommon, libwayland and X11 libraries from the system. No KBoard binary
code, Qt, KDE Frameworks, whisper.cpp, SDL3 or gamepad database is included.

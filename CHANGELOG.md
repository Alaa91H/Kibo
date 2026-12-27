# Changelog

All notable changes to Kibo are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Release versions are derived only from git tags (`vMAJOR.MINOR.PATCH`).

## [Unreleased]

KBoard port: user-approved GPL-3.0-only switch, Phase K1 input-method spike, first port batch (K2 typing aids, K3 design keys, K5 emoji/kaomoji engine, K6 clipboard detection, K7 config CLI), and follow-up UI batch (K5 in-window emoji browser, K6 clipboard filter, K3/K7 settings controls).

### Added (KBoard port K2/K3/K7 follow-up: long-press forget, key spacing, settings undo)

- **K2 long-press forget for suggestions** (`assist.rs`, `usage.rs`, `dictionary.rs`): holding a suggestion button long enough (when `long_press.enabled`, delay `max(delay_ms, 300)`) forgets the learned usage count and removes the word from the personal dictionary; a short click still accepts it, and the long press types nothing. With `keyboard.learning` off, the usage file is neither read nor written (dictionary forget still works). New core helpers `Usage::{forget, forget_from, forget_word}` and `dictionary::{forget_from, forget_word}`; the status line says `Forgotten:` / `Not a learned word` and the log records only counts (`KIBO suggest forgotten usage=N dictionary=0|1`), never word content.
- **K3 key spacing** (`keyboard.key_spacing`, 0–16, default 4): applies to the horizontal gap inside rows and the gap between rows, so the keyboard window widens or narrows at once. Config parse/validation, `kibo set key_spacing N`, row rebuild (`rows.rs`) and a settings spin row.
- **K7 settings undo**: every saved settings change (including Reset to defaults) pushes the merged pre-write config onto the core `kibo_core::settings_history::SettingsHistory` stack (cap 20, in memory, consecutive duplicates and no-op changes skipped, so manual `config.json` edits survive Undo). New `Undo` button in the settings window and `kibo settings --undo`; undo saves the previous config, applies it live through the shared `apply_live_window` helper (visual CSS/opacity, margins, Wayland margins, X11 hints/position), rebuilds rows and refreshes suggestions, and reopens the settings window only when it was visible. Logs `KIBO settings undo applied=true|false`; a save error keeps the entry on the stack and logs `KIBO settings save_failed error="..."`.
- Tests: **187 unit tests** (kibo-core 128, kibo-platform 39, kibo-app 20; new `key_spacing` validation test, `Usage`/`Dictionary` forget tests and `SettingsHistory` LIFO/cap/duplicate tests); Sway **PASS=376 FAIL=0** (new Phase G: learned usage forget without accepting, personal dictionary forget, unlearned word no-op, `key_spacing` width change/restore and typing, `kibo settings --undo` restoring `font_size` 17, manual config edit merged and kept by undo, hidden settings window not reopened); X11 **PASS=209 FAIL=0**.
- Not included: remaining K2 gaps (Arabic n-grams/frequency lists, Hunspell, punctuation spacing); remaining K3 gaps (JSON layouts, key bubble/ripple/long-press ring/correction flash, split keyboard, symbol/number/phone pages, swipe down to hide, RTL UI); remaining K7 gaps (settings pages, live preview, search, modified marker); the settings-window Undo, key-spacing spin and typing switches were not clicked in headless tests (undo was verified through `kibo settings --undo`).

### Added (KBoard port K5/K6/K7 UI batch)

- **K5 in-window emoji browser** (`crates/kibo-app/src/emoji_ui.rs`, emoji page): control row (`Top`, `Cat`, `★`, `🕘`, `ツ`, `🔍`, `Skin`, `Fav`), 32-item paging (`‹`/`›`), the 32 curated emoji as the Top view, nine Unicode categories cycled by `Cat`, favorites and recent from `emoji-user.json`, all 200 kaomoji, six skin tones stored per emoji and used when picking (picking with tone 0 clears a saved tone), favorite mode toggling without typing (reset on leaving the emoji page or hiding), and in-keyboard search (`🔍` switches to the letters page for the query, consumes text/control keys, logs only query length, Enter/Esc, English/Arabic results with kaomoji fallback). Logs: `KIBO emoji view=...`, `KIBO emoji search ...`, `KIBO emoji pick ...`, `KIBO emoji favorite ...`, `KIBO emoji skin=...`; no typed query content is logged. Query capture also guards suggestion acceptance, alternate bubbles and translation opening; hiding cancels an unfinished search.
- **K6 clipboard filter UI**: the clipboard page has a `Filter` key cycling All → Text → Links → OTP through `kibo_core::clipboard_detect::filter_texts`; badges and pin marks stay, and the action logs `KIBO clipboard filter=... entries=N`.
- **K3/K7 settings window**: six typing-aid switches (Double space period, Text shortcuts, Next-word prediction, Capitalize sentences, Middle-slot correction, Nearby-key correction), a scrollable settings grid, and a Reset to defaults button (writes defaults, applies live, rebuilds rows, logs `KIBO settings reset`); new strings in Arabic and English.
- Tests: **183 unit tests** (kibo-core 124, kibo-platform 39, kibo-app 20; 3 new `emoji_ui` tests); Sway **PASS=355 FAIL=0** (new Phase F checks: emoji controls, Top/Favorites/Recent/Category/Kaomoji/Search views, paging, skin-tone pick, favorite mode, query isolation, hide-cancels-search, bounded kaomoji width, clipboard filter cycle); X11 **PASS=209 FAIL=0**.
- Not included: emoji suggestions while typing, hiding glyphs the font does not support, clipboard thumbnails/link cards/OTP highlighting/quick-paste strip/swipe delete/pause bar, settings pages/live preview/search/modified marker/undo UI, K4 gestures, K8 add-ons, K9 rest. The new settings controls compile and the settings open/close path runs in both suites, but the new switches and Reset button were not clicked in headless tests.

### Added (KBoard port K1–K7 batch)

- **License (ADR-0021)**: the combined project is now **GPL-3.0-only** (`Cargo.toml`, `LICENSE`, `README.md`); `THIRD_PARTY_NOTICES.md` lists every ported file and data license. Reference: KBoard commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`; no KBoard code was copied and the KBoard name/logo are not used.
- **K1 input-method spike (`docs/INPUT_METHOD_SPIKE.md`)**: assessed KWin `zwp_input_method_v1`, Sway/Hyprland `zwp_input_method_v2`, GTK4 input-panel limits, X11 XTest, portal/libei and options A–E. Outcome: no UI library change; X11 stays XTest; input-method v2 side channel and portal/libei recorded for K9.
- **K2 typing aids (core + app)**:
  - New `kibo_core::freq`: English frequency list and n-gram loader (`data/dictionaries/en.freq`, `en.ngram`, runtime override with embedded fallback), `english_frequency`, `is_known_english`, `preferred_case`, `top_english`, `next_english_words` (trigram then bigram then `<s>`), filtered by the profanity filter. Both tables are warmed at app startup so the first correction or prediction never blocks a keystroke (`freq::warm`).
  - New `kibo_core::typing`: sentence state, double-space period (`". "`), opt-in sentence capitalization, text shortcuts (`brb`, `idk`, `omw`, `pls`, `thx`, `ty`, `انشاءالله`, `الحمدلله`, `ماشاءالله`), and nearby-key corrections for English (frequency-ranked one-key neighbors/transpositions) and Arabic (folded word list).
  - App wiring in `rows.rs` / `assist.rs`: double space replaces the space with `. `; shortcuts expand with one-step Backspace undo; sentence capitalization; opt-in next-word predictions after a completed word; middle-slot correction suggestion; nearby correction on separator when `keyboard.autocorrect` and `typing.nearby_correction` are on. Logs: `KIBO typing double_space=true`, `KIBO shortcut from=... to=... inserted=true`, and existing `KIBO autocorrect ...`.
  - Config `typing` section: `double_space_period` (default `true`), `capitalize_sentences` (`false`), `shortcuts` (`true`), `next_word` (`false`), `middle_correction` (`true`), `nearby_correction` (`true`); new `kibo set` keys `double_space`, `shortcuts`, `next_word`, `capitalize`, `middle_correction`, `nearby_correction`.
- **K3 design keys (partial)**: `keyboard.corner_radius` (0–24, default 8) in config, CSS (`.kibo-key, .kibo-chip, .kibo-suggest`) and `kibo set corner_radius N`; `theme: "system"` follows the GTK preference; settings window still has the existing controls (no new row for corner radius yet).
- **K5 emoji and kaomoji engine (partial)**: `data/emoji.json` (1923 fully-qualified emoji with categories, names, keywords, skins; Unicode 18.0 / CLDR 48.2.0, see `THIRD_PARTY_NOTICES.md`) and `data/kaomoji.json` (200 items, 174 ported from KBoard plus 26 Kibo additions). New `kibo_core::emoji`: categories, English + built-in Arabic keyword search, kaomoji search, `EmojiPrefs` favorites/recent/skin tones saved 0600 to `$XDG_DATA_HOME/kibo/emoji-user.json`, `resolve_skin`. New CLI: `kibo emoji search QUERY [--limit N]`, `kibo emoji kaomoji QUERY [--limit N]`, `kibo emoji recent`, `kibo emoji favorites`, `kibo emoji favorite EMOJI`, `kibo emoji skin EMOJI N`. The in-window emoji browser was added in the follow-up UI batch below.
- **K6 clipboard detection (partial)**: new `kibo_core::clipboard_detect` classifies text as text/link/OTP/email/phone with a short badge and filter helpers; clipboard page and manager labels prepend the badge; new `kibo clipboard detect TEXT`. The filter UI was added in the follow-up UI batch; thumbnails, link cards, OTP highlighting, quick-paste strip, swipe delete and pause bar remain open.
- **K7 config export/import (partial)**: new `kibo config export FILE`, `kibo config import FILE`, `kibo config reset`, `kibo config path` in `config_cli.rs`. Settings pages, search, modified marker and undo UI are not ported yet.
- **Data install**: `scripts/install.sh` now installs `emoji.json`, `kaomoji.json` and `dictionaries/en.freq`, `dictionaries/en.ngram` next to the word lists.
- Tests: **180 unit tests** (kibo-core 124, kibo-platform 39, kibo-app 17); Sway **PASS=317 FAIL=0** (new Phase E checks: emoji English/Arabic search, kaomoji search, favorites and 0600 prefs, skin tone resolve, clipboard detect link/OTP/text and Arabic-Indic digits, config export/import/reset and invalid import refusal, double-space, leading/third-space/Backspace regressions, `omw` shortcut, next-word prediction and Space after acceptance, sentence capitalization, nearby `wrold`→`world` with undo, corner_radius); X11 **PASS=209 FAIL=0**.
- Review fixes: `TypingAid` tracks per-character state history and is updated by Backspace, word replacement, autocorrect/shortcut undo and next-word acceptance; double space no longer fires without a preceding word, after a third space or after Backspace, and `break_word` resets typing state and next-word context; next-word context uses two words (trigram, Latin-only) without a sentence-start fallback after unknown words; `kibo config import` refuses invalid fields and leaves the stored config unchanged; `kibo set theme system` and the settings theme list now include System, and the settings window has a Corner radius row; `kibo clipboard detect` and `kibo emoji` convert Arabic-Indic digits; empty emoji favorites/skin glyphs are refused, `search_kaomoji(..., 0)` returns nothing, and emoji prefs save atomically with 0600 from creation; release tarball includes `THIRD_PARTY_NOTICES.md` and `share/kibo/data`; ported module headers name the KBoard contributors, source paths and commit; `EMOJI_SOURCES.md`/`SOURCES.md` corrected for Kibo (Kibo-added kaomoji, no runtime glyph hiding, reference-only build tools).

### Not included in this batch

- K4 gestures (swipe typing, space-bar cursor, swipe Backspace), K8 add-ons (sounds, vibration, gamepad, offline voice, GIFs) and K9 remaining work (translation extras, `.deb`/AppImage, per-app rules, GNOME/portal/libei).
- K3/K5/K6/K7 UI parts listed above; Fcitx-style input-method integration; real hardware/touch verification (checklist still pending).


### Added (KBoard port plan and Phase K0)

- **KBoard port plan (ADR-0020)**: `docs/ROADMAP.md` now lists phases K0–K9 with the license gate, per-file attribution rules and acceptance criteria; new `THIRD_PARTY_NOTICES.md` says no KBoard code, data or assets have been read or copied yet. Porting any KBoard code turns the combined work into GPL-3.0-only, so K1+ wait for the user's decision. Kibo limits stay (no root/uinput/udev, no focus stealing, no network without consent, no keystroke log, fixed Latin digits on every surface).
- **Keyboard layout and height (K0)**: Ctrl, Alt and Super moved into the space row (`Ctrl Alt Super , Space . ⏎`); Esc joined the navigation row (`Esc ⇥ ← → ⌦ ↑ ↓ Home End PgUp PgDn`), one row shorter. New `keyboard.key_height` (32–64 px, default 44, `KEY_HEIGHT_MIN/MAX/DEFAULT`), settings spin button "Key height" (`settings_key_height`) and `kibo set key_height N`; every key and the window height follow.
- **Shift timing (K0)**: Caps Lock needs two Shift taps within 400 ms (`SHIFT_DOUBLE_TAP`, `shift_transition`); a later second tap cancels Shift instead of locking Caps Lock; the pending tap is cleared on hide, page change and clear-modifiers.
- **`somethe` fix (K0)**: after the 5 s timeout `WordTracker` keeps `stale=true`; typed letters are ignored and suggestions, acceptance and replacement stay empty until the next separator (`on_break`), so a word tail never starts suggestions or inserts a suffix built from part of a word.
- **Clipboard defaults, persistence and encryption (K0)**: pinned items are always saved; unpinned items stay in memory for one hour by default (`MEMORY_EXPIRY_SECS=3600`) and expire; `kibo clipboard persist on|off` opts in to keeping unpinned items on disk with the optional `expiry_days` limit. The store is encrypted at rest with ChaCha20-Poly1305 (`ring`), key file `clipboard.key` (32 random bytes, 0600), envelope `{v,alg,nonce,data}` with hex fields; a legacy plaintext store is read once and rewritten encrypted; corrupt or undecryptable files are copied to `.json.corrupt` (0600) and replaced by an empty store; a key file with the wrong size is kept as `clipboard.key.bad` and replaced. Reloads merge memory items only while `persist_unpinned` was off (offline deletes and `persist off` stay applied when it was on); the clipboard page and manager window use the same merge; export stays plain JSON and import reads plain JSON.
- **Running config merge (K0)**: `Config::read_from` reads and validates `config.json`; settings (`apply_setting`), alternates (`apply_alternates`) and translation choices (`translator::persist_config`) re-read the file before saving, so manual edits made while Kibo runs survive the next save; visual CSS/opacity refresh in all three paths and structural field changes still trigger a relayout.
- **Hardware checklist (K0)**: new `docs/HARDWARE_CHECKLIST.md` with real desktop, physical keyboard and touch screen checks and a report template.
- Tests: 160 unit tests (kibo-core 104, kibo-platform 39, kibo-app 17): 1 new tracker-silence test and updated timeout test, 1 shift-timing test, 18 clipboard store tests in `clipboard_tests.rs` (one-hour memory expiry, persisted expiry days, default pinned-only save, opt-in persistence, legacy plaintext migration, encryption/key permissions/wrong key, reload precedence with persistence on/off, wrong-size key replacement), config `read_from` manual-edit test, `key_height` validation and default, settings key and translations. Clipboard crypto and key helpers live in `clipboard_crypto.rs`. Sway PASS=287 FAIL=0 (new: space-row and nav-row labels, somethe tail silence and return after a space, quick double Shift lock and late second tap cancel, `key_height` 420 → 500 and restore, manual config edit kept, encrypted store and 0600 key, memory-only copy hidden from the CLI, CLI `persist on`/`persist off`). X11 PASS=209 FAIL=0 (new row indices, 400 ms Shift clicks, `persist on` before export).

Completion-plan Phase 5 (partial): better Arabic suggestion matching, personal-word ranking and stale-word timeout.

### Added (completion plan Phase 5, partial)

- **Profanity filter (ADR-0018)**: new `kibo_core::profanity` with a small project-owned stem list (19 English, 10 Arabic stems) and short common suffix lists (`s`, `es`, `ed`, `er`, `ing`, `y`, `ies`, `ه`, `ات`, `ين`, ...). A filtered word is never shown as a suggestion (built-in or personal) and `kibo dictionary add` and `import` refuse it with `word '...' is not allowed by the profanity filter`; import validates every line before changing anything. Matching folds letters as suggestions do and checks Latin and Arabic letter runs separately, so `FUCK`, `fucking`, `dickhead`, `bullshitter`, `شرموطة`, `شراميط`, `عرص`, `قَحْبَة`, `قحبات`, `fuckش` and `شرموطa` are filtered while unrelated words (`class`, `assassin`, `pissarro`, `dicker`, `كتاب`, `زبون`, `ديك`) and all 585 built-in words stay allowed; the list is illustrative and does not cover every compound or form. Words that mix Arabic and Latin letters are refused by dictionary normalization, so they can never be stored or suggested. The writing-aid doctor line now mentions the filter. Unit-tested; Sway checks the CLI refusal for an English, an Arabic and a mixed-script word and for an import file.
- **Optional autocorrect with one-step Backspace undo (ADR-0018)**: off by default (`keyboard.autocorrect`). When on, typing a separator (space, `.` `,` `!` `?` `،` `؛` `:` `;`) after a listed typo of three or more letters replaces it using a small curated typo table only: `teh` → `the`, `adn` → `and`, `thier` → `their`, `هاذا` → `هذا`, `مدرسه` → `مدرسة`, `كلمه` → `كلمة`, `انا` → `أنا` (16 English and 15 Arabic entries). Real words, names and unlisted words (`dog`, `red`, `car`, `علي`, `كاتب`, `حالكم`) are never rewritten; Arabic words with diacritics are left alone; Latin case is kept (`Teh` → `The`, `TEH` → `THE`). No edit-distance guessing is used. The word and separator are replaced through the normal injection path and logged as `KIBO autocorrect from=... to=... undo=false inserted=true`. One immediate Backspace restores the typed word and removes the separator (`KIBO autocorrect ... undo=true`), within 5 seconds; any other key, hide, page or layout switch, settings change, edit-panel use and translation insertion end the undo. `kibo set autocorrect on|off` and the "Autocorrect" switch in the settings window change it; the writing-aid doctor line now mentions it. Unit-tested; Sway checks default off, correction, undo, both log lines and that hide clears the undo.
- **Learned usage ranking with optional learning (ADR-0018)**: `kibo_core::usage` saves only words accepted from the suggestion bar and their counts as `word count` lines in `$XDG_DATA_HOME/kibo/usage.txt` (default `~/.local/share/kibo/usage.txt`), written atomically with owner-only permissions (0600), at most 5000 words and 100000 per count. Never typed text, keystrokes or sentences. Each successful acceptance records one count and logs `KIBO usage recorded count=N` (count only). Only regular UTF-8 files of at most 1 MiB are read; a read or write error leaves the previous file unchanged and logs no count. Suggestions now rank each group (personal words that are not built in first, then built-in words) by usage count first, then shortest, then alphabetical; without usage the old order is unchanged. `keyboard.learning` (default `true`) turns learning on or off in the settings window and with `kibo set learning off|on`; toggling refreshes the bar at once, and when off the usage file is neither read nor written. Unit-tested; Sway checks the count file (0600), the learned reordering, the toggle, and that turning learning off ignores the counts and writes nothing.
- **Word lists as data files (ADR-0018)**: the built-in lists now live in `data/en_words.txt` (305 words) and `data/ar_words.txt` (280 words) instead of source arrays. `kibo_core::worddata` loads them at runtime from `$KIBO_DATA_DIR` when set, else a `data` directory next to the executable, else `<prefix>/share/kibo/data`, and falls back to the copy built into the binary when no file is valid. Files are parsed as one word per line, `#` comments allowed, ASCII lowercased, sorted and unique; only regular files of at most 1 MiB with 1–5000 words of 2–40 letters are accepted (a file with at least one valid word replaces the built-in list). Both lists are project-owned (GPL-3.0-or-later). `scripts/install.sh` installs them to `$PREFIX/share/kibo/data`. `suggest.rs` is split (313 lines plus `suggest_tests.rs`). Unit-tested and install script checked; Sway and X11 re-checked.
- **Arabic spelling folds in suggestions**: matching ignores alef maqsura/yeh (`علي` matches `على`) and teh marbuta/heh (`مدرسه` matches `مدرسة`) in addition to hamza forms, harakat and tatweel. Accepting a suggestion whose spelling differs from the typed letters erases the typed word and types the correct spelling, including same-length corrections (`انا` → slot 0 `أنا`, `اخر` → `آخر`, `علي` → `على`, `مدرسه` → `مدرسة`, 3 or more letters). Two-letter hamza variants stay out of the equal-length rule, so `ان` still suggests `أنا` first. Unit-tested and verified in Sway (`انا` → `أنا` and `علي` → `على`).
- **Personal words rank first**: personal dictionary words that are not built in now come before built-in words; duplicates stay once in their built-in position. Built-in words still sort shortest completion first, then alphabetical (frequency lists are not added yet). Unit-tested.
- **Stale word timeout**: a tracked word is cancelled after 5 seconds without typing (`KIBO suggest cleared reason=timeout`) and the suggestion bar empties; each typed key or accepted suggestion restarts the timer. Unit-tested and verified in Sway.
- Still pending from Phase 5: Hunspell dictionaries and frequency lists (with license review), frequency ranking from word lists, cancel on active-window change, tashkeel help and grammar hints.
- Tests: 149 unit tests (kibo-core 94, kibo-platform 39, kibo-app 16): 5 new profanity tests (variants filtered, ordinary words allowed, built-in lists pass the filter, dictionary add/import refusal, suggestions hide filtered words). Sway PASS=274 FAIL=0 (adds dictionary CLI refusal for filtered English, Arabic and mixed-script words and for an import file); X11 PASS=209 FAIL=0 re-checked.

Completion-plan Phase 4 (partial): persistent clipboard history with pins and a management CLI.

### Added (completion plan Phase 4, partial)

- **Persistent clipboard history**: `kibo_core::clipboard_store::ClipboardStore` stores items as JSON at `$XDG_DATA_HOME/kibo/clipboard.json` (owner-only 0600, atomic save). The store has no item-count or item-length limit; pinned items stay until unpinned or deleted, and digit conversion applies on every path. The app loads the store at startup, saves after each new copy, and reloads it when the clipboard page opens or a copy arrives.
- **Pause**: `paused` in the store stops the watcher from recording new copies (`KIBO clipboard ignored=`), and `kibo clipboard pause on|off` toggles it.
- **Search, pin, delete, clear, export, import**: `ClipboardStore` supports pin/unpin, delete, clear-unpinned, case-insensitive search, manual pinned text, JSON export and import from JSON or one-item-per-line text. Clipboard page shows pinned items first, then newest items (up to 12 rows), so pinned entries stay reachable.
- **CLI**: `kibo clipboard list|add TEXT|pin N|unpin N|delete N|clear-unpinned|search QUERY|export FILE|import FILE|pause on|off|path`.
- **Tests**: 6 new core unit tests (122 total: kibo-core 68, kibo-platform 39, kibo-app 15) cover digit conversion and dedupe, pinned survival across clear, search and display order, 0600 round trip, and export/import. Sway adds 4 checks (PASS=238 FAIL=0) for the CLI list of a pinned item, paused watcher, resume, clear-unpinned keeping the pin and export.
- Review follow-up: a corrupt store file is copied to `clipboard.json.corrupt` before an empty load so the next save cannot destroy it; `add_pinned` reports no change for an item that was already pinned; a missing data directory now reports a save failure instead of being ignored.
- **No read size limit (ADR-0016)**: the 2000-character clipboard read limit is removed on Wayland and X11; text of any length is accepted whole. X11 `INCR` transfers are reassembled from the property chunks instead of being refused; each chunk is read whole before it is acknowledged, and a copy made during an `INCR` transfer is fetched after it finishes instead of being dropped. The Wayland pipe timeout is 10 s. Tests: unit 122 (kibo-core 68, kibo-platform 39, kibo-app 15); Sway PASS=238 FAIL=0 (2500 chars accepted); X11 PASS=189 FAIL=0 (2500 chars and a 1.2 MB `INCR` copy stored whole).
- **Clipboard page controls**: the clipboard page now has a Pause/Resume button (stops and restarts watching, saved in the store) and a Clear unpinned button that needs a second click to confirm. Holding a clipboard entry opens a small action bubble with Pin/Unpin and Delete; pinned entries show a 📌 mark and move to the top. Actions save the store and log result counts without logging content. Tests: 1 new core unit test (123 total: kibo-core 69, kibo-platform 39, kibo-app 15); Sway PASS=246 FAIL=0; X11 PASS=201 FAIL=0. After review: another key click, a page switch or a new copy cancels the Clear unpinned confirmation; a failed save reverts Pause/Resume, Pin/Unpin, Delete and Clear; the hold bubble follows the long-press setting; Clear does nothing when no unpinned items exist.
- **Optional expiry and large-text handling**: each item records `added_at` (Unix seconds); `kibo clipboard expiry N` sets automatic expiry in days (0 turns it off), drops older unpinned items at once, and the app prunes on load. Pinned items and items with unknown age never expire. `summarize` stops after the label limit instead of copying the whole text. Measured with the debug CLI: importing 10,000 items plus a 10 MB text took 3.2 s, store file 20 MB, `list` 0.9 s, `search` 0.6 s; the GUI was not driven with 10,000 items. After review: a load that prunes expired items or stamps legacy items (unknown age gets the current time, starting their expiry window) writes the cleaned store back to disk; label truncation stops exactly at the limit; clipboard page actions reload the store before saving so CLI changes are not overwritten. Tests: 3 new unit tests (126 total: kibo-core 72, kibo-platform 39, kibo-app 15); Sway PASS=247 FAIL=0.
- **Clipboard manager window**: a new focusable window (`kibo clipboard-window`, closed with `kibo clipboard-window --close`, or opened from the new `Manage` button on the clipboard page) gives search, editing, manual pinned text, pin/unpin, delete and clear-unpinned with keyboard access. It shows pinned items first, then newest items (up to 200 rows), each with a `📌` mark, a 40-character label and its size in characters. A search entry filters the list as you type; selecting a row loads its text into an editor; `Save edit` replaces the selected item with the edited text (`ClipboardStore::replace_text`, which keeps position and pin state and merges duplicates), `Add pinned` stores the editor text as a pinned item, and the item buttons act on the selected row. Every action reloads the store from disk before saving, so CLI changes are not lost, and a successful save updates the app's clipboard store so the clipboard page shows the change at once. Logs record counts and lengths only (`KIBO clipboard window open entries=N`, `search query_chars=N matches=N`, `selected chars=N pinned=0|1`, `action=... entries=N`, `closed`), never content. The size unit in each row is localized; any other window action cancels a pending Clear unpinned confirmation. Tests: 1 new core unit test (127 total: kibo-core 73, kibo-platform 39, kibo-app 15); Sway PASS=249 FAIL=0 (window opens and closes); X11 PASS=209 FAIL=0 (Manage opens the window, it is found by title, typing `Xclip` in the search entry filters to 1 match, keyboard selection loads the item in the editor, Save edit replaces it in `clipboard.json`, the clipboard page shows the edit without reopening it, and closing the window returns focus to the field).
- Still pending from ADR-0016 and the Phase 4 plan: optional encryption, deleting several selected items at once, on-demand loading for very large histories (the manager shows up to 200 rows), long paste through the clipboard with Ctrl+V and restore for history entries, and a pause switch or privacy hint inside the manager window.

Completion-plan Phases 1–3: settings window and number row, long-press alternates and modifiers, and the text-editing panel.

### Added (completion plan Phases 1–3)

- **Settings window (Phase 1)**: the `⚙` toolbar button opens a separate focusable GTK window with appearance (theme `dark`/`light`, font size, opacity), keyboard (number row, side/bottom margin, always-on-top, suggestions), long-press (enabled, delay 150–1500 ms) and alternate-symbol controls. Changes apply at once, save to `config.json` without dropping the translation settings, reject invalid values with an error message, and log `KIBO settings changed key="..." value="..."`. New CLI commands `kibo settings` (open the window), `kibo settings --close` and `kibo set <key> <value>` (non-zero exit code and a message on stderr for an unknown key or invalid value). New config fields: `number_row`, `theme`, `font_size`, `opacity`, `alternates`, `long_press.enabled`, `long_press.delay_ms` (ADR-0017, ADR-0019).
- **Number row (Phase 1)**: an optional fixed Latin row `1234567890` above the letter rows; it never comes from the XKB layout (ADR-0015).
- **Modifier row (Phase 1)**: Ctrl, Alt, Super and Esc next to the navigation keys; the `Fn` toolbar button opens an F1–F12 page.
- **Long-press alternates (Phase 2)**: holding a key with alternates opens a bubble without taking focus; a corner hint marks the first alternate. Defaults include `ا ← أ إ آ`, `ي ← ى ئ`, `و ← ؤ`, `. ← ، ؟ !`; when the number row is hidden the digits move to the top row of the letters page. Alternate lists can be edited in the settings window (key + comma-separated values, Apply/Reset) or through config (`alternates`).
- **Modifiers and repeat (Phase 2)**: Ctrl, Alt, Super and Shift are one-shot on a single press and lock on a double press; a double Shift is Caps Lock and keeps shifted labels. Space, Backspace, Delete and the arrow keys repeat while held. Hiding or closing clears every modifier and the bubble. Chords log `KIBO key chord mods=ctrl+c key=c injected=true`. On Wayland `tap_chord` sends the `zwp_virtual_keyboard_v1.modifiers` request around the key (clients read modifier state from `wl_keyboard.modifiers`).
- **Text-editing panel (Phase 3)**: the `✏` toolbar button opens a page with word jumps (`Ctrl+Left/Right`), arrows, Home/End, Select (arrows send Shift+arrows), All (`Ctrl+A`), Copy, Cut, Paste, Undo, Redo, Backspace, Delete, Up, Down, space and Enter. Terminal mode sends `Ctrl+Shift+C/X/V` for copy, cut and paste. Paste converts forbidden digits in the clipboard before `Ctrl+V` using `wl-copy`/`xclip`, restores the original clipboard text after 900 ms and logs `KIBO edit paste mods=... digits_converted=0|1 chars=N`; a newer copy during those 900 ms cancels the pending restore. The raw clipboard text is kept in memory only. Leaving the page resets both modes.

### Changed (completion plan Phases 1–3)

- `kibo-core::alternates`: default alternate table for the us and ara layouts, digit alternates when the number row is off, and custom add/remove/reorder/reset operations.
- `ControlKey` now also covers Escape, F1–F12, KeyA/C/V/X/Y/Z and `letter()`; new `Modifier` enum (Ctrl 29, Alt 56, Shift 42, Super 125, `xkb_mask()` Shift 1, Ctrl 4, Alt 8, Super 64) and `TapChord` in kibo-platform.
- The status line keeps a fixed 18 px height (ellipsized, single line) so showing a message never changes the window height.
- The test suite helpers: `kibo settings`/`kibo set` driven settings checks, geometry mode `edit` (`select|terminal`), X11 click origin refreshed before every click, and the mock LibreTranslate server returns 5000 Latin characters for a five-character `طويل…` input so the X11 cancel test uses the slower spare-key-code path.

### Tests (completion plan Phases 1–3)

- Unit tests: 116 (kibo-core 62, kibo-platform 39, kibo-app 15), including alternates defaults and custom operations, `ControlKey` names and letters, `Modifier::xkb_mask`, `TapChord`, the us keymap modifier-state test, settings validation and saving.
- Review follow-up: `kibo set` returns a non-zero exit code with a message on stderr for rejected keys/values, a failed config save aborts the setting instead of logging success, `kibo settings --close` does not start the keyboard when no instance runs, the settings window is rebuilt on open so its controls match the current config, and a newer clipboard copy cancels a pending paste-restore timer.
- Sway PASS=234 FAIL=0 and X11 PASS=189 FAIL=0 cover the settings window and `kibo set`, number row, Fn page (F1, F12, Esc), modifier row, one-shot/locked Ctrl, Caps Lock, long-press bubble and alternate click, repeat, hide clearing modifiers, and the edit panel chords, terminal mode, digit-converting paste with clipboard restore and mode reset.

Bug-fix batch after 0.2.0 plus completion-plan Phase 0: background typing, correct X11 layout typing, lenient config loading with visible warnings, suggestion ordering with Arabic hamza matching, clipboard password-hint filtering, Shift inside the translation panel, injection cancellation and the fixed digits rule.

### Added

- **Fixed digits rule**: Kibo types and displays only the Latin digits `0123456789`. A single function in `kibo-core::digits` converts Arabic-Indic (U+0660–U+0669) and Extended Arabic-Indic/Persian (U+06F0–U+06F9) digits to `0`–`9`, and every text path calls it before Kibo stores, shows or types text: key labels and clicks, suggestions, dictionary input, translation input and output, the panel buffer, and clipboard history on save and paste. There is no toggle (ADR-0015).
- **Visible config warnings**: `Config::from_json_report` and `Config::load_report` return the path of every rejected value (for example `translation.target`). The keyboard shows a status-line warning and logs `KIBO config warnings=<count> fields=<list>`; the CLI prints one warning per rejected field on stderr.
- **Injection cancellation**: `hide` and `quit` stop the action being typed between key events and fail every action queued before the cancel with `cancelled`; actions queued afterwards run normally (ADR-0011 extension).

### Fixed

- **Hide/quit stops long typing**: a 5000-character translation result is cancelled by `kibo hide` on Wayland and X11. A cancelled action keeps its log line but no longer shows a failure message in the status line. On X11, key events already delivered to the X server before the cancel are still processed by the application, so a cancelled action can leave a short suffix in the field.

- **Shift in the translation panel**: Shift now toggles and latches while the panel is open instead of being consumed by the panel. A latched Shift is consumed by the next panel key and the shifted key edits the panel buffer.
- **Long text no longer freezes the window**: key, control and text injection runs on a background worker thread that owns the backend connection. A long clipboard entry or translation result is typed while the GTK window stays responsive and keeps processing clicks.
- **X11 typed the wrong characters after a layout switch**: the XTest backend did not enable the XKB extension, so it pressed US key codes under the Arabic layout. It now enables XKB, reads the active group and its key symbol map (`XkbGetMap`), converts each keysym to the Unicode character it produces (Arabic layouts store legacy keysyms), and types characters already in the layout directly with their key codes (Shift_L for level 1), flushing queued events every 32 key taps; characters the layout does not produce as a single character (other scripts, dead keys, ligatures) use the spare-key-code remap.
- **One invalid config value no longer discards the config**: loading is lenient per field. An invalid value such as `"target": "arabic"` falls back to the default for that field while valid fields (provider, LibreTranslate URL, consent, keyboard settings) are kept. Malformed JSON or a non-object root still reports an error, and saving still validates. The rejected fields are now shown as a warning instead of being replaced silently.
- **Suggestions order and Arabic hamza matching**: suggestions are ordered shortest first, then alphabetically, so `th` shows `the` in slot 0 and `hel` shows `help`, `hello`, `helpful`. Arabic matching folds hamza forms (`أ إ آ ٱ` → `ا`, `ؤ` → `و`, `ئ` → `ي`) and ignores harakat and tatweel while returning the original spelling, so `ان` suggests `أنا`. Accepting such a suggestion erases the raw typed prefix, including any harakat (`انَ` needs 3 Backspaces), and types the correctly spelled word.
- **Copied passwords**: clipboard offers that carry the KDE `x-kde-passwordManagerHint` type are skipped and never stored or shown, on Wayland (offer MIME list) and on X11 (`TARGETS` list queried before reading text). On X11, text fetched while a newer selection arrives is discarded and fetched again, so a hint verdict is never applied to another selection's text.

### Changed

- New `InjectAction` (`TypeText`, `TapControl`, `Replace`) and `InjectDone` messages with `InjectHandle`; `Injector::type_block` normalizes CRLF/CR and tabs and sends Enter between lines. The suggestion bar and word tracker update at click time while the worker types in click order.
- `InjectHandle::cancel` and generation-based cancellation on queued actions; `Injector::type_text` and `type_block` take a cancellation check; XTest flushes queued direct key events every 32 key taps so text arrives while it is typed and a cancel takes effect quickly.
- New `kibo_core::digits` module (`latin_digits`, `is_forbidden_digit`, `has_forbidden_digit`); `Config::from_json_report` and `Config::load_report`; new UI string for the invalid-settings warning.
- `suggestions_for` and `suggestions_with` sort shortest first; new `requires_replacement`, `WordTracker::raw_len` and `WordTracker::replace_with`; accepting a hamza-variant suggestion uses `InjectAction::Replace`.
- X11 `TARGETS` is requested before the clipboard text, with a 700 ms timeout; Wayland text delay is 1 ms and the XTest remap fallback delay is 10 ms.

### Tests

- Unit tests: 105 (kibo-core 56, kibo-platform 37, kibo-app 12), including config leniency and rejected-field reports, the digits rule (all 20 digits, idempotence, key labels and key/paste text, panel buffer, translation input/output, clipboard save, dictionary input, suggestion words, all Arabic and English UI strings), cancel generation, hamza matching and replacement, clipboard password hint, XKB group symbol lookup and keysym-to-Unicode conversion.
- End-to-end suites: Sway PASS=162 FAIL=0 (adds Wayland cancellation of a 5000-character translation result with `kibo hide` and Shift latched before opening the panel); X11 PASS=116 FAIL=0 (includes Shift in the panel, `th` → `the`, `انَ` → `أنا`, a hinted clipboard offer skipped while a plain offer is stored, a 300-character Arabic clipboard entry typed in about 0.3 s, the invalid-config warning with provider settings kept, a page click answered in 373 ms while a 5000-character translation result was still arriving, and `kibo hide` cancelling a second 5000-character result); translation CLI PASS=28 FAIL=0; spike check passed.
- The mock LibreTranslate server returns a 5000-character reply for the input `طويل` (and `long`) for the responsiveness and cancellation checks; the Sway and X11 field harness helpers measure field text length.
- The test field harness (`spikes/harness/python/field_gtk.py`) now coalesces burst text changes into one state dump so its file writes do not throttle timing checks.
- Test-mode geometry blocks wait for the key layout to settle (all keys with real bounds inside the window and distinct centers on two consecutive checks), and the X11 suite re-reads the window origin before each click because Openbox moves the window when it grows.
- The X11 Left/Delete/Right checks now run on plain Latin text (the late checks keep Home/End/PgUp/PgDn and Tab on mixed-direction text): GTK Entry moves the caret visually, so in mixed Arabic/Latin text Left jumps to the edge of the Arabic run.
- New helper `spikes/harness/python/clip_hint_owner.py` owns the X11 CLIPBOARD selection and can advertise `x-kde-passwordManagerHint`; the X11 suite uses it to show that a hinted offer is skipped while a plain offer from the same helper is stored, and checks the `انَ` → `أنا` replacement with a fatha.

## [0.2.0] - 2026-12-26

Extends the keyboard with a navigation cluster, a personal dictionary for word suggestions, a manual translation source picker and desktop integration packaging.

### Added

- **Navigation keys**: Up, Down, Home, End, PageUp and PageDown join Tab, Left, Right and Delete on the letters-page control row. All send real key events through the existing Wayland and X11 paths.
- **Personal dictionary** (`kibo dictionary`):
  - Local dictionary at `$XDG_DATA_HOME/kibo/dictionary.txt` (default `~/.local/share/kibo/dictionary.txt`), one word per line, sorted, owner-only permissions, atomic save.
  - Commands `list`, `add`, `remove`, `import`, `export`, `reset` and `path`. Only explicit commands change the file; nothing is learned from typed text.
  - Validation and normalization: ASCII Latin or Arabic letters only; 2–40 characters; Latin stored lowercase; Arabic diacritics and tatweel removed; invalid imports are rejected before anything is written.
  - Dictionary words are merged into the suggestion bar under the same prefix, ordering and de-duplication rules. The file is re-read on each refresh so CLI edits apply without restarting the app.
- **Translation source picker**: the panel has a source button (`Auto →` or `XX →`) that opens the language page in source mode with an `Auto` key plus the 16 languages. The choice is saved in `config.json` and cancels an in-flight request like the target picker.
- **Desktop integration and packaging**: `.desktop` entry (`io.github.alaa91h.Kibo.desktop`), scalable SVG icon, `scripts/install.sh` user installer (binary, desktop entry, icon), and release tarballs now include `share/applications/` and `share/icons/hicolor/scalable/apps/`.
- **Tests**: workspace unit tests now 86 (kibo-core 48, kibo-platform 32, kibo-app 6); Sway end-to-end suite 151 checks; Xvfb + Openbox suite 101 checks; translation CLI suite 28 checks.

### Changed

- The control row has ten keys; `ControlKey` adds Home (102), Up (103), PageUp (104), End (107), Down (108) and PageDown (109).
- `suggestions_with(prefix, max, extra)` and `WordTracker::suggestions_with` accept personal words; `suggestions_for` keeps the built-in-only behaviour.
- The translation panel language page shows an `Auto` key in source mode; target mode is unchanged.

## [0.1.0] - 2026-12-26

First public release. Includes the Phase 0 feasibility work, the M1 product core, milestones M2a–M2d and the first writing-aid milestone M3a.

### Added

- **Virtual keyboard application** (`kibo`, GTK4):
  - Window built from the active XKB layout with Shift latch, Backspace, Enter and space.
  - Arabic layout support with lam-alef decomposition and harakat at Shift level.
  - Language button that switches the system layout and rebuilds the rows.
  - Toolbar with `123` numbers/symbols page, `😀` emoji picker (32 emoji), `📋` clipboard history and `🌐` translation panel.
  - Drag handle, position retention across hide/show, and `show`, `hide`, `toggle`, `quit` commands over D-Bus with a single running instance.
  - Arabic and English interface strings.
- **No-focus window**:
  - Wayland: `gtk4-layer-shell` on the `top` layer with `keyboard_mode=none`, anchored left and bottom.
  - X11: `WM_HINTS.input=False`, removal of `WM_TAKE_FOCUS`, utility/above/skip-taskbar hints, undecorated window, automatic restore of the previously focused window after the first map, hide through ICCCM iconify.
- **Input injection**:
  - Wayland `zwp_virtual_keyboard_v1` with a persistent connection and a text keymap for arbitrary Unicode.
  - X11 XTest with spare-keycode remapping for Unicode text.
  - Control keys Tab, Left, Right and Delete on a fourth row of the letters page, sent as real key events through the same path as Backspace and Enter.
- **Capability reporting**:
  - `kibo doctor [--json]` reports platform capabilities and per-feature status (`supported`, `partial`, `unsupported`) with reasons.
  - `kibo --test-io` hidden harness mode with key geometry output and stdin commands.
- **Clipboard history**:
  - Focus-free watchers: `wlr-data-control` on Wayland, XFixes on X11.
  - Last 8 text entries in memory, newest first, no duplicates; clicking an entry types it; multi-line text sends Enter between lines and turns tabs into spaces.
- **Translation (online services only)**:
  - Providers: MyMemory (default, no API key, chunking at 450 bytes) and LibreTranslate (custom server URL).
  - `kibo translate` CLI with text or stdin input, `--to`, `--from`, `--provider`, `--url`, `--allow-network` and `--json`.
  - 16 languages, local Arabic/Latin script detection, 8-second timeout, 256 KiB reply cap, redirects refused, response sanitising and 5000-character output cap.
  - Mandatory network consent through `--allow-network` or `translation.network_consent=true`.
  - In-window translation panel: editable buffer, worker-thread request, insertion of the cleaned result into the focused application without Enter or clipboard use, target-language picker page persisted in `config.json`, direction swap, cancellation of in-flight requests on edits, target changes, swaps and panel close.
- **Writing aid**:
  - Three-slot local word-suggestion bar above the keys, always present to keep the window height constant.
  - Built-in word lists (305 English, 280 Arabic words), prefix minimum of 2 characters, up to 3 suggestions sorted longest first then alphabetically, Arabic matching that ignores harakat and tatweel.
  - Accepting a suggestion types only the missing letters, with case following the typed prefix (`Hel` → `Hello`, `HEL` → `HELLO`).
  - Word tracking from Kibo key presses, with Arabic diacritics preserved for Backspace; `keyboard.suggestions` configuration toggle.
- **Configuration**: `$XDG_CONFIG_HOME/kibo/config.json` with keyboard and translation sections, validation, defaults, atomic save, unknown top-level field retention and corrupt-file protection.
- **Tray icon**: StatusNotifierItem icon (22×22 ARGB) when a watcher and host are available.
- **Tooling and tests**:
  - Workspace unit tests: 81 (kibo-core 43, kibo-platform 32, kibo-app 6).
  - Headless Sway end-to-end suite: 121 checks.
  - Xvfb + Openbox end-to-end suite: 90 checks.
  - Translation CLI end-to-end suite: 28 checks against a local mock server.
  - Phase 0 spikes and check scripts, WSL2 provisioning script, `gtk4-layer-shell` build script, geometry and screenshot helpers.
  - Single CI workflow running formatting, Clippy, unit tests and release build; tag-triggered release job that derives the version from the tag, verifies the binary version and publishes a tarball with SHA-256 checksum.

### Changed

- Default translation provider set to MyMemory, with explicit consent still required before any request.
- Translating and accepting text now end the tracked word so stale suggestions cannot be inserted.
- Switching the layout ends the tracked word.
- Accepting a suggestion updates both the tracked word and the raw text, keeping typed diacritics in sync with the field.
- Repository documentation consolidated into `README.md`, `AGENTS.md`, `CHANGELOG.md` and five files under `docs/`.
- Package version now comes only from git tags; the workspace placeholder is `0.0.0`.
- Test logs moved to the ignored `target/test-logs/` directory.

### Fixed

- Arabic lam-alef presentation forms are decomposed to logical characters before injection, so fields receive `لا` instead of `U+FEFB`.
- Backspace over an Arabic diacritic removes only the mark and keeps the base letter.
- Suggestion bar no longer offers completions after a layout switch, page switch, translation or control key.
- Suggestion acceptance no longer leaves stale tracked text after accepting an Arabic completion on a marked prefix.
- Translation panel: edits, target changes and swaps cancel in-flight requests so late replies never replace new text; closing the panel discards pending replies; closing on the language page returns to the letters page.
- Config save can no longer truncate or overwrite a corrupt `config.json`; saves are atomic and keep unknown top-level fields.
- Translation HTTP transport refuses redirects (prevents host changes or HTTPS downgrade) and rejects malformed ports/IPv6 suffixes in endpoint URLs.
- Clipboard: X11 `INCR` transfers are detected and refused with a clear error, selection changes during a fetch are not lost, and oversized text is rejected consistently.
- Symbols page keeps Backspace on the third row only.
- Window keeps a minimum width across pages so emoji and clipboard pages do not shrink.
- X11 first map restores the previous focused window; hide/show keeps position and focus.

### Security

- No local translation engine and no model downloads.
- Network translation requires explicit consent before any request is sent.
- Replies are sanitised as untrusted data; redirects are disabled; remote endpoints must use HTTPS (HTTP allowed only for localhost).
- No keystroke log, clipboard log or translation history is written to disk.

[Unreleased]: https://github.com/Alaa91H/Kibo/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/Alaa91H/Kibo/releases/tag/v0.2.0
[0.1.0]: https://github.com/Alaa91H/Kibo/releases/tag/v0.1.0

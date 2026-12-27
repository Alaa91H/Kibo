# Session Log

Short record of completed development sessions. Dates use the project time zone (UTC+3).

## 2026-12-27

### KBoard port K2 follow-up (frequency-ranked prefix completions)

- `kibo_core::freq::{english_prefix_words, arabic_prefix_words}` query the shipped frequency lists by prefix (folded Arabic keys, corpus spelling); `kibo_core::suggest::suggestions_ranked` now combines the built-in word lists, frequency prefix matches, learned usage words (`Usage::iter`) and the personal dictionary, ordered inside each group by accepted usage count, corpus frequency, shortest, then alphabetical; personal words outside the built-in list remain first and the profanity filter covers all candidates.
- Candidate guard: words over 40 characters, containing non-word characters or mixing Arabic and Latin letters are rejected before ranking; regression test added. Profanity filter adds the `fuckhead` stem; suggestion ranking, filter and prefix-query tests updated/added; frequency tests moved to `freq_tests.rs` to keep `freq.rs` below 500 lines.
- Tests: 202 unit tests (kibo-core 143, kibo-platform 39, kibo-app 20); Sway PASS=418 FAIL=0 (new checks for `wo` → `would` and `شك` → `شكرا`); X11 PASS=213 FAIL=0 (same frequency-completion checks).
- Not done: Hunspell, cancel on active-window change, tashkeel help, grammar hints, coverage/latency measurements; K3/K4/K5/K6/K8/K9 open gaps unchanged.

### KBoard port K2 follow-up (Arabic frequency list and n-grams)

- Built `data/dictionaries/ar.freq` (top 40k folded Arabic entries from FrequencyWords / OpenSubtitles 2018, CC-BY-SA-4.0, most frequent corpus spelling) and `data/dictionaries/ar.ngram` (Tatoeba Arabic snapshot, CC-BY 2.0 FR, 68,978 sentences, stock character names and clitic forms excluded, 28,397 contexts: 12,523 single-word and 15,874 two-word, up to 8 continuations) with the shipped `scripts/build-ar-data.py`; both files now use the standard `#kboard-freq 1 ar` / `#kboard-ngram 1 ar` headers. Sources, snapshot SHA-256 checksums, licenses, install script and CI tarball updated.
- `kibo_core::freq`: Arabic frequency loader (`arabic_frequency`, `is_known_arabic`, `preferred_arabic`, `top_arabic`, `is_arabic_word`), Arabic n-gram loader and `next_arabic_words` (trigram, bigram, `<s>`, folded context keys), `warm()` loads all four data files; parser generalized for English/Arabic folding, runtime overrides pick the highest-count spelling and merge duplicate contexts, `is_arabic_word` rejects mark-only text; new unit tests.
- `kibo_core::typing::nearby_correction`: Arabic candidates now ranked by `ar.freq` with corpus spelling and folded word-list fallback, with the profanity filter on both paths; `assist::refresh` uses `next_arabic_words` when the previous word is Arabic. Typing tests moved to `typing_tests.rs` (keeps `typing.rs` below 500 lines).
- Tests: 200 unit tests (kibo-core 141, kibo-platform 39, kibo-app 20); Sway PASS=414 FAIL=0 (new Phase J: Arabic next-word prediction `شكرا` → `على`, acceptance log, Arabic nearby correction `السلما.` → `السلام.`, correction log, Backspace undo); X11 PASS=209 FAIL=0. First check run failed Clippy on a redundant closure in `freq.rs`; fixed. The X11 helper now waits for the X window to reach the logged size and a stable position, and the long-clipboard check waits for the five-entry clipboard layout instead of a fixed pixel size.
- Not done: Hunspell, frequency-ranked prefix completions, cancel on active-window change, tashkeel help, grammar hints, coverage/latency measurements; K3/K4/K5/K6/K8/K9 open gaps unchanged.

### KBoard port K7 follow-up (settings pages, search, live preview, modified marker)

- Core `kibo_core::settings_view` (noticed in `THIRD_PARTY_NOTICES.md`): `SettingsPage` with stable names, `page_for_key`, `modified_keys`/`is_modified` against `Config::default()`, `matches_query` (all whitespace terms, case-insensitive); three unit tests.
- New `settings_ui.rs` builds the settings window (apply/save/undo logic stays in `settings.rs`): three pages in a `GtkStack` (Appearance 9 rows, Typing 10 rows, Keyboard 4 rows including the alternates editor), search entry filtering rows across pages and jumping to the first matching page, no-results label, preview label styled live from font size/corner radius, and a `Defaults`/`Modified` marker with changed-key tooltip. `settings_ui::refresh_status` runs after each apply, alternate edit and undo; handles clear on close.
- CLI: `kibo settings --page appearance|typing|keyboard`, `kibo settings --search QUERY` (empty clears); unknown page exits 1 and logs `KIBO settings page_error=...` without opening the window. Test-io commands `settings page <name>` and `settings search <text>` added.
- Logs: `KIBO settings marker modified=0|1 count=N`, `KIBO settings preview font_size=N corner_radius=N opacity=N`, `KIBO settings search chars=N matches=M page=name` (query length only), `KIBO settings page name=name`.
- Tests: 195 unit tests (kibo-core 136, kibo-platform 39, kibo-app 20); Sway PASS=409 FAIL=0 (new Phase I: 12 checks for marker, preview, pages, search, clear, live updates, invalid page, close); X11 PASS=209 FAIL=0. Crash on settings close from borrowing state during cleanup was fixed by cloning the window first.
- Review fixes: empty tabs under an active search show the no-results label; the preview CSS provider is removed from the display on close; unknown `--page` is validated before `ensure_app`; write-only `settings_preview` handle removed and `is_modified` used for the marker.
- Not done: K2 Arabic n-grams/frequency lists and Hunspell; K6 thumbnails/link cards/swipe delete; K3 JSON layouts/bubble/ripple/split/phone/RTL UI; K4 gestures, K8 add-ons, K9 rest; settings-window switches/spins/Undo/Reset still not clicked in headless tests; preview/theme visuals not screenshot-compared.

### KBoard port K2/K6 follow-up (punctuation spacing, quick-paste chip, OTP highlight, pause banner)

- K2: `typing.punctuation_spacing` (default true, `kibo set punctuation_spacing`, settings switch) plus `kibo_core::typing::punctuation_spacing`; a mark in `. , ! ? ; : ، ؛ ؟` after a word and one space becomes `mark + " "` through a one-backspace Replace, logged as `KIBO typing punctuation_spacing=true`.
- K6: fresh copy sets `KeyboardApp.clip_fresh` (`ClipFresh`, 20 s); toolbar quick-paste chip (before the flexible title) and `✕` dismiss; clicking pastes through `rows::press_text` (OTP only digits), logs lengths/flags, hides; expiry checked by the 150 ms clipboard poller. `clipboard_detect::format_otp` groups 6 digits; OTP rows show `🔑 654 321` with a monospace accent style; paused clipboard page shows a clickable `⏸ New copies are not being saved` banner and highlighted Pause key.
- Core `clipboard_chip.rs` (noticed in `THIRD_PARTY_NOTICES.md`) owns `QuickChip`/`FreshCopy`: OTP digit extraction, label, 20 s lifetime with caller-supplied `Instant`, duplicate refresh, take/dismiss/expiry, with three unit tests; `KeyboardApp.quick_chip` replaces the GTK-only `ClipFresh`, and every non-paused copy refreshes it (including duplicate newest items).
- Tests: 192 unit tests (kibo-core 133, kibo-platform 39, kibo-app 20); Sway PASS=397 FAIL=0 (new Phase H: punctuation spacing on/off, quick chip plain/OTP show/paste/hide/dismiss, repeat copy refreshes the chip, OTP grouped label, pause banner show/resume); X11 PASS=209 FAIL=0.
- Review fixes: quick chip moved before the flexible toolbar title so existing toolbar buttons keep their frame coordinates when the chip appears; duplicate newest copies now refresh the chip; chip state/lifetime moved to tested core `clipboard_chip::QuickChip`; punctuation spacing also handles the automatic space after double-space period; README clarifies that CLI pause on an already-open page appears at the next refresh; test count capture fixed for the hidden log.
- Not done: K2 Arabic n-grams/frequency lists and Hunspell; K6 thumbnails/link cards/swipe delete; K7 settings pages/live preview/search/modified marker; K3 JSON layouts/bubble/ripple/split/phone/RTL UI; K4 gestures, K8 add-ons, K9 rest; 20 s quick-chip expiry wait and new settings switch not exercised in headless tests.

### KBoard port K2/K3/K7 follow-up (long-press forget, key spacing, settings undo)

- K2: long-press suggestion buttons (Capture-phase `GestureClick`, delay `max(delay_ms, 300)` when `long_press.enabled`) forget one learned usage record and/or the personal dictionary entry without accepting the suggestion; core `Usage::{forget, forget_from, forget_word}` and `dictionary::{forget_from, forget_word}` with unit tests; status `Forgotten:` / `Not a learned word`; count-only log `KIBO suggest forgotten usage=N dictionary=0|1`; the usage-file path is skipped entirely when `keyboard.learning` is off.
- K3: `keyboard.key_spacing` (0–16, default 4) in config/validation/`kibo set`, applied in `rows::rebuild_rows` to row gaps and between rows, with a settings spin row.
- K7: core `kibo_core::settings_history::SettingsHistory` (cap 20, in memory, LIFO, duplicate/no-op skip) owns the undo stack; saved changes push the merged pre-write config (manual edits survive undo), Reset pushes the on-disk config; shared `apply_live_window` helper; `Undo` button in the settings window and `kibo settings --undo`; undo reopens the settings window only when it was visible; logs `KIBO settings undo applied=true|false`.
- Tests: 187 unit tests (kibo-core 128, kibo-platform 39, kibo-app 20); Sway PASS=376 FAIL=0 (new Phase G: learned usage forget, personal dictionary forget, unlearned no-op, no leaked typing, key_spacing width 792→888→792 and typing, `kibo settings --undo` restoring font_size 17, manual config edit merged and kept by undo, hidden settings window not reopened); X11 PASS=209 FAIL=0.
- Review fixes: long-press forget skips `usage.txt` when learning is off; undo snapshots use the merged pre-write config so manual edits survive; no-op changes add no undo step; undo no longer opens a closed settings window; undo history moved to a tested core type; test fixes separated tracker words with Space and used the top-ranked `hello`; app log excludes suggestion word content.
- Not done: remaining K2 Arabic n-grams/frequency lists, Hunspell and punctuation spacing; K3 JSON layouts/bubble/ripple/split/phone/RTL UI; K7 settings pages/live preview/search/modified marker; settings-window Undo/Reset/spacing controls not clicked in headless tests; K4 gestures, K8 add-ons, K9 rest.

### KBoard port K5/K6/K7 UI batch

- K5 in-window emoji browser (`crates/kibo-app/src/emoji_ui.rs`): emoji page control row (`Top`, `Cat`, `★`, `🕘`, `ツ`, `🔍`, `Skin`, `Fav`), 32-item paging, curated Top grid, categories, favorites/recent from `emoji-user.json`, kaomoji tab, in-keyboard search (letters page query mode; text/control keys captured; only query length logged), six skin tones persisted per emoji, favorite-mode toggle without typing; `KeyKind::Emoji(EmojiAction)` in rows/specs and translator fallthrough.
- K6 filter UI: clipboard page Filter key cycles All/Text/Links/OTP with `filter_texts`; log `KIBO clipboard filter=... entries=N`.
- K7/K3 settings window: typing-aid switches, scrollable grid, Reset to defaults (default config save, live apply, rows rebuild, window rebuild, `KIBO settings reset`), new Arabic/English strings.
- Tests: 183 unit tests (kibo-core 124, kibo-platform 39, kibo-app 20); Sway PASS=355 FAIL=0 (new Phase F, including hide-cancels-search and bounded kaomoji width); X11 PASS=209 FAIL=0.
- Review fixes: query isolation now also covers alternate-bubble clicks, suggestion acceptance and opening the translation panel; hiding the window cancels an unfinished search and favorite mode; tone 0 clears a saved emoji skin; emoji/kaomoji keys are width-limited with ellipsis so kaomoji pages do not widen the window; `emoji_ui.rs` header and `THIRD_PARTY_NOTICES.md` list its KBoard behavior source; stale ROADMAP/PROJECT_STATUS/DECISIONS/README lines corrected.
- Not done: K4 gestures, K8 add-ons, K9 rest; K5 emoji suggestions/font glyph hiding; K6 thumbnails/link cards/OTP highlight/quick-paste strip/swipe delete/pause bar; K7 settings pages/live preview/search/modified marker/undo UI; K3 JSON layouts/bubble/ripple/split/phone/RTL UI; hardware/touch checks. New settings-window switches/Reset button were not clicked in headless tests; emoji browser state still lives in `kibo-app` rather than `kibo-core`.

### KBoard port K1–K7 partial batch

- User instruction to complete the project approved the license gate: `Cargo.toml`/`README.md` changed to GPL-3.0-only, `THIRD_PARTY_NOTICES.md` lists ported modules/data and licenses, and ADR-0021 records the decision. Reference read-only at `../KBoard-ref` commit `5988781c...`; behavior/data ported, no KBoard source code copied.
- K1: `docs/INPUT_METHOD_SPIKE.md` (no UI library change; X11 stays XTest; input-method v2/portal deferred to K9).
- K2: new `kibo_core::freq` (`data/dictionaries/en.freq`, `en.ngram`, `warm()`) and `kibo_core::typing` (double-space, sentence state/capitalization, shortcuts, nearby-key corrections); config `typing` section and `kibo set` keys; app wiring in `rows.rs`/`assist.rs` for double space, shortcuts, next-word prediction, middle-slot correction, nearby correction with Backspace undo and sentence capitalization. Fixed a first-run UI stall: `freq::warm()` now runs in `ensure_app` before the window starts, because loading `en.freq` on the first 3-letter word blocked the GTK loop for ~0.4 s and dropped fast test clicks (B3 and Phase E).
- K3/K5/K6/K7 partial: `corner_radius` + `theme: "system"`; `data/emoji.json` (1923) and `data/kaomoji.json` (200 = 174 + 26 Kibo additions), `kibo_core::emoji` + `kibo emoji` CLI; `kibo_core::clipboard_detect` badges + `kibo clipboard detect`; `kibo config export|import|reset|path`; `scripts/install.sh` installs the new data.
- Tests: 180 unit tests (kibo-core 124, kibo-platform 39, kibo-app 17); Sway PASS=317 FAIL=0 (new Phase E checks); X11 PASS=209 FAIL=0.
- Review fixes: `TypingAid` keeps per-character state history and is updated on Backspace, word replacement, undo and next-word acceptance (fixes double space firing at field start/triple space/after Backspace and sentence state for shortcuts/undo); `break_word` resets typing aid, `last_word` and `prev_word`; next-word prediction uses trigram context when available and never falls back to sentence starters after an unknown word; config import refuses invalid fields; settings gain theme `system` and a Corner radius row; `kibo clipboard detect`/`kibo emoji` convert Arabic-Indic digits; emoji favorite/skin validation, kaomoji limit 0, atomic 0600 emoji prefs; tarball includes notices and data; per-file KBoard copyright/source/commit headers; source notes corrected.
- Not done: K4 gestures, K8 add-ons, K9 rest; K3 JSON layouts/bubbles/ripple/split/phone/RTL UI; K5 in-window emoji UI/category/search/skins/glyph hiding; K6 thumbnails/cards/OTP highlight/quick paste/swipe delete/filters/pause bar; K7 settings pages/preview/search/modified marker/undo UI; Hunspell/Arabic frequency data; hardware/touch checks.

### KBoard port plan and Phase K0

- Added the KBoard port plan (Phases K0–K9, license gate) to `docs/ROADMAP.md`, created `THIRD_PARTY_NOTICES.md` and `docs/HARDWARE_CHECKLIST.md`, and recorded ADR-0020. No KBoard code or data was cloned, read or copied; porting KBoard code makes the combined project GPL-3.0-only and waits for user approval.
- Phase K0 implemented from the prompt text only: `somethe` silence fix (`WordTracker.stale` until the next separator), 400 ms double-Shift Caps Lock window with late-tap cancel, clipboard pinned-always-saved / unpinned memory-only one-hour default / opt-in persistence / ChaCha20-Poly1305 encryption with 0600 key and legacy migration, space row with Ctrl/Alt/Super and merged navigation row with Esc, `keyboard.key_height` (32–64, default 44) in config, settings and CLI, and `Config::read_from` so settings/alternates/translation saves keep manual config edits.
- Tests: 160 unit tests (kibo-core 104, kibo-platform 39, kibo-app 17), Sway PASS=287 FAIL=0, X11 PASS=209 FAIL=0. Fixed two Sway test issues found on the first run: the timeout check now types Arabic letters on the Arabic layout, and opening the clipboard page now uses `reload_keep_session` so memory-only items survive the page switch.
- Review fixes: clipboard reloads now merge memory items only when the old store had `persist_unpinned=false` (offline deletes and `persist off` stay applied when it was on; 3 regression tests), wrong-size key files are renamed `clipboard.key.bad` and replaced, alternates and translation saves refresh visual CSS/opacity, clipboard crypto moved to `clipboard_crypto.rs` and store tests to `clipboard_tests.rs`, and docs corrected (ADR-0020 added).
- Not verified: real hardware and touch screens (checklist added); encryption key sits next to the store; persistence has no settings-window switch; license approval pending before Phase K1.

### Completion plan Phase 5 (partial) — local profanity filter

- New `kibo_core::profanity`: `is_blocked(word)` checks the Latin lowercase and folded Arabic letter runs of a word against a small project-owned stem list (19 English stems and 10 Arabic stems) optionally followed by one listed short suffix (English `s`, `es`, `ed`, `er`, `ers`, `ing`, `in`, `y`, `ty`, `ies`, `ier`, `iest`, `ting`; Arabic `ه`, `ات`, `ين`, `ون`, `ان`, `تين`, `هات`) after the suggestion normalization. `FUCK`, `fucking`, `dickhead`, `bullshitter`, `شرموطة`, `شراميط`, `عرص`, `قَحْبَة`, `قحبات`, `fuckش` and `شرموطa` are filtered while `pissarro`, `class`, `assassin`, `dicker`, `كتاب`, `زبون`, `ديك` and all 585 built-in words pass (covered by a unit test over both data lists).
- `normalize_word` now refuses a word that mixes Latin and Arabic letters, closing the mixed-script bypass where `fuckش` was stored and then treated as a Latin suggestion candidate; tests cover the mixed words. `suggestions_ranked` drops blocked words from built-in and personal candidates; `Dictionary::add` and `import` share one `ensure_allowed` check and refuse blocked words with `word '...' is not allowed by the profanity filter` (import validates all lines before changing anything; loading an old file keeps stored words, which suggestions then hide, and `remove` still removes them). `normalize_arabic` and `is_arabic_mark` moved to a leaf `arabic` module so `profanity` no longer depends on `suggest`. The doctor writing-aid line mentions the filter.
- Tests: 3 profanity unit tests, 1 dictionary test, 1 suggestion test (149 total: kibo-core 94, kibo-platform 39, kibo-app 16). Sway checks `kibo dictionary add` refusing `fuck`, `شرموطة` and mixed-script `fuckش`, that none enters `dictionary.txt`, and that `import` refuses a file with a filtered word without adding its valid words (PASS=274). X11 PASS=209.
- Still open from Phase 5: Hunspell dictionaries, frequency lists and frequency ranking, cancel on active-window change, tashkeel help, grammar hints, coverage and latency measurements, a CLI to view or clear the usage file; the profanity list has no toggle.

### Completion plan Phase 5 (partial) — optional autocorrect with one-step Backspace undo

- New `kibo_core::autocorrect`: `correction_for(word)` looks up a curated typo table only (16 English, 15 Arabic entries: `teh` → `the`, `adn` → `and`, `thier` → `their`, `هاذا` → `هذا`, `مدرسه` → `مدرسة`, `كلمه` → `كلمة`, `انا` → `أنا`), keeps Latin case (`Teh` → `The`, `TEH` → `THE`), and leaves Arabic words with diacritics alone. A review showed edit-distance guessing over the 305/280-word lists rewrote ordinary words (`dog` → `do`, `red` → `read`, `car` → `can`, `حالكم` → `حالك`), so the algorithm was replaced by the curated table; ordinary words, names and unlisted words are never changed. `UNDO_TIMEOUT` is 5 s.
- `KeyboardConfig::autocorrect` (default false) with the `keyboard.autocorrect` warning, `kibo set autocorrect on|off` and the "Autocorrect" switch in the settings window (`settings_autocorrect` in Arabic and English); the doctor writing-aid line now lists the data word lists, learned usage and optional autocorrect.
- App wiring: `AutocorrectUndo` in `app.rs`; `press_text` in `rows.rs` replaces the tracked word plus separator through `InjectAction::Replace` when a separator key (space, `. , ! ? ، ؛ : ;`) ends a correctable word, then remembers one undo; any other key clears it. An immediate Backspace sends another `Replace` that restores the typed word and removes the separator. Logs: `KIBO autocorrect from=... to=... undo=false|true inserted=true|false`, with a failed injection clearing the undo and tracker.
- Tests: 3 new kibo-core tests (English typos, Arabic typos and spelling, edit distance) → 143 total (kibo-core 89, kibo-platform 39, kibo-app 15). Sway adds a default-off check, `teh` + `.` → `the.` with log, and Backspace undo `the.` → `teh` with log in the Phase B3 instance (PASS=269). X11 PASS=209.
- Still open from Phase 5: Hunspell dictionaries, frequency lists and frequency ranking, cancel on active-window change, profanity filter, tashkeel help, grammar hints, coverage and latency measurements, a CLI to view or clear the usage file.
- After review: replaced edit-distance guessing with the curated typo table (tests for `dog`, `red`, `car`, `علي`, `كاتب`, `حالكم`, words with diacritics and case); `AutocorrectUndo` now carries its creation time and expires after `UNDO_TIMEOUT` (5 s); `KeyboardApp::break_word` clears the tracked word and the undo and is used on hide, page and layout switches, edit-panel paste, translation open/insert and injection failures, and settings changes clear the undo too. A new `rows.rs` unit test covers the separator predicate (144 total: kibo-app 16). Sway adds a hide → show → Backspace check that a stale undo is not applied (PASS=270); docs aligned.

### Completion plan Phase 5 (partial) — learned usage ranking with optional learning

- New `kibo_core::usage`: `$XDG_DATA_HOME/kibo/usage.txt` stores only accepted suggestion words and counts as `word count` lines (never typed text, keystrokes or sentences), saved atomically with 0600, at most 5000 words, counts capped at 100000, words validated with `dictionary::normalize_word`. `load_usage` and `record_accepted` are used by the app.
- `suggestions_ranked(prefix, max, extra, usage)` and `WordTracker::suggestions_ranked` order personal words that are not built in first, then built-in words, and inside each group by usage count, then shortest, then alphabetical; `suggestions_with` keeps the old order with empty usage.
- `KeyboardConfig::learning` (default true) is parsed in `Config::from_json_report` (warning `keyboard.learning` on a bad value), exposed as `kibo set learning on|off`, and added to the settings window as the "Learn accepted words" switch (`settings_learning` in Arabic and English). When off, the app neither loads nor writes usage counts; accepted words are recorded only after a successful insertion, and the log line carries only the new count (`KIBO usage recorded count=N`).
- Tests: 5 new kibo-core unit tests (usage roundtrip, bad lines/caps, record caps, owner-only save, usage ranking) -> 139 total (kibo-core 85, kibo-platform 39, kibo-app 15). Sway adds usage file/count/mode checks, the learned reordering (`hel` now ranks `hello` first and uses slot 0 in the later capitalized check) and the `learning` toggle check (PASS=261). X11 PASS=209.
- Still open from Phase 5: Hunspell dictionaries, frequency lists and frequency ranking, autocorrect off by default with Backspace undo, cancel on active-window change, profanity filter, tashkeel help, grammar hints, coverage and latency measurements; no CLI to view or clear the usage file yet.

- After review: `Usage::load` accepts only regular UTF-8 files of at most 1 MiB and returns errors otherwise; `record_accepted` returns 0 without saving or logging when the file cannot be read or written, and the app logs `KIBO usage recorded` only when a count was saved. Toggling `learning` in settings refreshes the bar at once. New unit test for non-regular, oversized and non-UTF-8 files (140 total: kibo-core 86). Sway adds a learning-off instance (Phase B3) that accepts `help` for `hel` while the usage file has `hello` counts (counts ignored), checks that the usage file and the `KIBO usage recorded` log do not change, and restores the config (PASS=264); the learning switch saved in Phase D is checked through `kibo set`; docs aligned.

### Completion plan Phase 5 (partial) — word lists in `data/` files (ADR-0018)

- Moved the built-in lists out of `suggest.rs` into `data/en_words.txt` (305 words) and `data/ar_words.txt` (280 words), one word per line with `#` comments allowed and a GPL-3.0-or-later header (project-owned lists, derived from the existing ADR-0009 lists).
- New `kibo_core::worddata`: `parse_words` (Arabic letters or ASCII Latin only, Latin lowercased, sorted, unique), `candidate_dirs` (`$KIBO_DATA_DIR` when set and not empty, then `data` next to the executable, then `<prefix>/share/kibo/data`), `load_words` with the `include_str!` copy as fallback for a missing, empty or invalid file, and `english_words` / `arabic_words` used by `suggestions_with`.
- Split the suggestion tests into `crates/kibo-core/src/suggest_tests.rs`; `suggest.rs` is 313 lines. 3 new worddata unit tests (133 total: kibo-core 79, kibo-platform 39, kibo-app 15).
- `scripts/install.sh` installs both data files to `$PREFIX/share/kibo/data`; checked with a temporary prefix in WSL (files present and identical to `data/`). Sway and X11 re-checked (PASS=256 and PASS=209).
- After review: `worddata` is crate-internal; words must be 2–40 letters (the tracker cap, so a runtime word can no longer push the tracker past `MAX_WORD_CHARS`); files must be regular files of at most 1 MiB with at most 5000 valid words, otherwise the next directory or the built-in copy is used; a file with at least one valid word still replaces the list. Discovery is a pure `candidate_dirs_from` with an order test; env-dependent duplicate list test removed from `suggest_tests.rs`; 2 more worddata tests (134 total: kibo-core 80).
- Still open: Hunspell dictionaries and frequency lists (license review first), frequency/usage ranking, learned word counts, autocorrect with Backspace undo, cancel on active-window change, profanity filter, tashkeel help, grammar hints, acceptance coverage/timing measurements.

### Completion plan Phase 5 (partial) — Arabic spelling folds, personal-word rank, stale-word timeout

- Arabic suggestion matching now also folds alef maqsura into yeh (`علي` matches `على`) and teh marbuta into heh (`مدرسه` matches `مدرسة`). A same-length Arabic word of three or more letters with another spelling that folds to the typed letters is offered as a correction (`انا` → `أنا`, `اخر` → `آخر`, `علي` → `على`); accepting it erases the typed word and types the correct spelling. Two-letter hamza variants (`ان` → `إن`) stay out of the equal-length rule, so `ان` still suggests `أنا` first. After review: the correction rule was unified for hamza and final letters; the timeout log and refresh now run only when suggestions are enabled; pending lists in the docs now include the `data/` word-list move and learned word counts.
- Personal dictionary words that are not built in now rank before built-in words; duplicates keep their built-in position. Built-in order is unchanged (shortest, then alphabetical).
- `WordTracker` records the time of the last change and `expire(now)` clears the word after `WORD_TIMEOUT` (5 s). The app checks once per second, logs `KIBO suggest cleared reason=timeout` and refreshes the bar; each typed key or accepted suggestion restarts the timer.
- Tests: 3 new kibo-core unit tests (130 total: kibo-core 76, kibo-platform 39, kibo-app 15); Sway PASS=256 FAIL=0 (adds `انا` → `أنا`, `علي` → `على`, stale-word timeout, inactive slot after timeout and post-timeout focus checks); X11 PASS=209 FAIL=0 re-checked.
- Still open from Phase 5: Hunspell dictionaries and frequency lists (license review first), frequency/usage ranking, autocorrect off by default with Backspace undo, cancel on active-window change, profanity filter, tashkeel help and non-blocking grammar hints.

### Completion plan Phase 4 (continued) — focusable clipboard manager window

- New focusable window (`crates/kibo-app/src/clipboard_window.rs`, `kibo clipboard-window [--close]`, `Manage` button on the clipboard page): search entry, list of pinned items first then newest (up to 200 rows, `📌` mark, 40-character label, size in characters), editor for the selected item, `Save edit`, `Add pinned`, `Pin/Unpin`, `Delete`, `Clear unpinned` (two clicks confirm), `Close`.
- `ClipboardStore::replace_text` replaces an item's text, keeps its position and pin state, merges duplicates and converts digits; it returns false for a missing item, empty text or unchanged text. One new unit test (127 total: kibo-core 73, kibo-platform 39, kibo-app 15).
- Every action reloads the store from disk, saves it, updates the app's clipboard store so the clipboard page shows the change at once, logs counts and lengths only, and requests a clipboard page rebuild. The window hides and stays referenced like the settings window, so closing never drops GTK widgets while state is borrowed. Row selection updates the editor without rebuilding the list; any other window action cancels a pending Clear unpinned confirmation; the size unit in rows comes from the UI strings.
- Tests: Sway PASS=249 FAIL=0 (window opens with entry count, closes); X11 PASS=209 FAIL=0 (Manage opens the window with 5 entries, the window is found by title, typing `Xclip` in the search entry logs 1 match, keyboard selection loads the item in the editor, Save edit replaces it in `clipboard.json`, the clipboard page shows the edit without reopening it, and closing the window returns focus to the field automatically without raising it above the keyboard).
- Follow-up after review: saving from the window now updates `KeyboardApp::clip_store` so the clipboard page is not stale; row activation no longer rebuilds the row list from inside the signal; Clear unpinned confirmation resets after any other window action; the `chars` unit is localized; `Add pinned` on an existing pinned item logs `changed=0`.
- Still open from ADR-0016 and the Phase 4 plan: optional encryption, multi-select delete, on-demand loading for very large histories (the manager shows up to 200 rows), long paste via the clipboard with Ctrl+V and restore, and a pause switch or privacy hint inside the manager window.

### Completion plan Phase 4 (continued) — expiry, large-text labels, measured size test

- Store items now carry `added_at` and the store has `expiry_days`; `kibo clipboard expiry N` sets days (0 off), drops old unpinned items at once, and `load` prunes when expiry is on. Pinned items and items with unknown age stay.
- `history::summarize` stops after the label limit instead of copying the full text, so a 10 MB clipboard item does not slow label building.
- Measured with the debug CLI on a temp store: 10,000 items plus a 10 MB Arabic text imported in 3.2 s (store file 20 MB); `list` 0.9 s; `search` 0.6 s. The GUI was not driven with 10,000 items.
- Tests: 3 new unit tests (126 total: kibo-core 72, kibo-platform 39, kibo-app 15); Sway PASS=247 FAIL=0 (expiry option saved and shown by `list`); X11 PASS=201 FAIL=0.
- Follow-up after review: `summarize` truncates exactly at the limit (boundary tests added); a load that prunes expired items or stamps legacy `added_at: 0` items to the current time writes the cleaned store back to disk (unit-tested); clipboard page actions reload the store before saving so CLI changes are not overwritten. Re-checked: unit 126, Sway PASS=247 FAIL=0, X11 PASS=201 FAIL=0.
- Still open from ADR-0016: in-page text editing and search, optional encryption.

### Completion plan Phase 4 (continued) — clipboard page controls

- Clipboard page: Pause/Resume button (toggles `paused`, saved), Clear unpinned button (first click asks for confirmation, second deletes unpinned items), holding an entry opens Pin/Unpin and Delete actions; pinned entries show `📌 ` and move first. All actions save the store and log counts only.
- New `ClipboardStore` helpers `is_pinned`, `toggle_pin_text`, `delete_text` with one new unit test (123 total: kibo-core 69, kibo-platform 39, kibo-app 15). Sway PASS=246 FAIL=0; X11 PASS=201 FAIL=0 (hold-entry bubble, Pin/Unpin/Delete, Pause/Resume, Clear confirmation).
- Follow-up after review: a key click, page switch or new copy cancels a pending Clear unpinned confirmation (Sway adds a check); a failed store save reverts Pause/Resume, Pin/Unpin, Delete and Clear; the hold bubble follows the long-press setting; Clear does nothing when no unpinned items exist. Re-checked: unit 123, Sway PASS=246 FAIL=0, X11 PASS=201 FAIL=0.
- Still open from ADR-0016: in-page text editing and search, optional expiry and encryption.

### Completion plan Phase 4 (continued) — no read size limit, X11 INCR

- Removed `MAX_TEXT_CHARS` from `kibo-platform`: `deliver` keeps all text whole, and the Wayland pipe read has no byte cap. X11 now reassembles ICCCM `INCR` transfers from `PropertyNotify` chunks (10 s timeout, empty chunk ends); a single large property is read in one larger request instead of failing.
- Tests: platform unit test now checks that 300,000 characters are delivered whole (122 unit tests total: kibo-core 68, kibo-platform 39, kibo-app 15). Sway PASS=238 FAIL=0 (2500-character copy accepted). X11 PASS=189 FAIL=0 (2500-character copy accepted with entries=2; 1.2 MB `INCR` copy reassembled whole with entries=3; later entry counts updated for the stored items).
- Docs updated: Phase 4 is still partial because in-page pin/edit/delete/search controls, optional expiry and encryption are not built; those actions exist only in `kibo clipboard` today.
- Follow-up after review: `read_incr` now reads each chunk whole before deleting the property and records X11 selection changes during the transfer (`again`) so the newest copy is fetched next; the Wayland pipe timeout is 10 s and the docs state that a transfer must finish within a timeout. Re-checked: unit 122, X11 PASS=189 FAIL=0, Sway PASS=238 FAIL=0.

### Completion plan Phase 4 (partial) — persistent clipboard history

- Added `kibo_core::clipboard_store`: JSON store at `$XDG_DATA_HOME/kibo/clipboard.json` (0600, atomic save, no count/length limit in the store), pin/unpin, manual pinned text, delete, clear-unpinned, case-insensitive search, export, import (JSON or text lines), pause flag, digits conversion and dedupe.
- App: clipboard history now uses the persistent store (load at startup, save on each copy, reload on clipboard page open and on each copy), logs `KIBO clipboard ignored=` while paused, and shows pinned items first in the clipboard page (up to 12 rows). Edit-panel paste uses the newest stored item.
- CLI: `kibo clipboard list|add|pin|unpin|delete|clear-unpinned|search|export|import|pause|path`.
- Tests: 5 new kibo-core unit tests (121 total); Sway adds 4 Phase 4 checks (PASS=238 FAIL=0); X11 unchanged PASS=189 FAIL=0. Still pending from ADR-0016: 2000-character read limit removal, X11 `INCR`, in-page edit/delete UI, optional expiry/encryption.

### Completion plan Phases 1–3 — settings, modifiers, edit panel

- Phase 1: added the focusable settings window (`settings.rs`, `⚙` toolbar button), `kibo settings [--close]` and `kibo set <key> <value>`, new config fields (`number_row`, `theme`, `font_size`, `opacity`, `alternates`, `long_press`), the fixed Latin number row, the Ctrl/Alt/Super/Esc row and the Fn page (F1–F12). Validation rejects bad values with an error message; saving keeps translation settings.
- Phase 2: `kibo-core::alternates` (us/ara defaults, digit alternates when the number row is off, custom add/remove/reorder/reset), extended `ControlKey` (Escape, F1–F12, letter chords), `Modifier` and `TapChord`, one-shot/locked modifiers, Caps Lock on double Shift, long-press bubble via Capture-phase `GestureClick` plus GLib timeout (GTK 4.14 has no `GtkGestureLongPress` delay property), key repeat for space/Backspace/Delete/arrows, and `zwp_virtual_keyboard_v1.modifiers` around Wayland chords (clients only learn modifier state from `wl_keyboard.modifiers`). Hiding clears modifiers and the bubble.
- Phase 3: text-editing panel (`edit.rs`, `Page::Edit`), word jumps, arrows, Home/End, Select/All/Copy/Cut/Paste/Undo/Redo, Backspace/Delete/Up/Down, terminal mode (`Ctrl+Shift+C/X/V`), digit-converting paste with `wl-copy`/`xclip`, original clipboard restored after 900 ms, raw clipboard text kept in memory only, modes reset on leaving the page, geometry `edit` mode line.
- Fixes found by the suites: status line now keeps a fixed 18 px single-line height (showing a status no longer changes the window height and invalidates test geometry); `wl-copy`/`xclip` children are spawned without piped stdout/stderr so the forked selection owner does not block the GTK loop; X11 test synchronization for panel, layout, Caps Lock and clipboard checks; the mock LibreTranslate server returns 5000 Latin characters for a five-character `طويل…` input so the X11 cancel test uses the slower spare-key-code path.
- Verified: `scripts/check-product.sh` passed (116 unit tests: kibo-core 62, kibo-platform 39, kibo-app 15); Sway PASS=234 FAIL=0; X11 PASS=189 FAIL=0. Not verified: real touch long-press, portal/libei, real GNOME/KDE sessions, physical hardware.

## 2026-12-26

### Phase 0 — feasibility spikes

- Set up WSL2 Ubuntu 24.04 toolchain (Rust stable, Sway 1.9 headless, Xvfb + Openbox, `gtk4-layer-shell` 1.3.0 built from source).
- Built spike crates for injection (`kibo-inject`), overlay window (`kibo-overlay`), capability probe (`kibo-probe`), tray icon (`kibo-sni`), clipboard (`kibo-clip`), input source (`kibo-inputsrc`) and accessibility check (`kibo-atspi`).
- Verified on Sway headless and Xvfb + Openbox: `zwp_virtual_keyboard_v1` and XTest injection (20/20 keystrokes, focus kept), Unicode outside the active layout, Arabic lam-alef decomposition, harakat with Shift, overlay placement and drag, tray registration with a mock watcher, clipboard watchers, layout read/switch.
- Recorded Go for wlroots Wayland and X11 backends; GNOME/KDE portal path left as `partial`.

### M1 — product core

- Created the Cargo workspace: `kibo-core`, `kibo-platform`, `kibo-app`; added GPL-3.0-or-later license and tooling (`justfile`, CI, check scripts).
- Implemented keysym-to-text resolution, XKB layout rows, config load/validation, Wayland and X11 injection backends, capability probe and `doctor`, input-source adapters, tray icon, GTK4 keyboard window with Shift, Backspace, Enter, language button, drag handle and hide/show/quit actions.
- Added the bilingual (Arabic/English) interface and `--test-io` harness mode.
- Verified with headless Sway and X11 end-to-end suites.

### M2a — pages, emoji and clipboard

- Added static pages in `kibo-core`: `123` numbers/symbols and 32 emoji, plus clipboard history helpers.
- Added focus-free clipboard watchers for `wlr-data-control` and XFixes, with a shared backend rule, 2000-character limit, X11 `INCR` refusal and multi-line typing (Enter between lines, tab as space).
- Added toolbar page buttons and page-specific row building; fixed the minimum window width across pages.
- Extended both end-to-end suites with page, emoji and clipboard checks.

### M2b — control keys

- Added `ControlKey` with Tab, Left, Right and Delete codes and a fixed `us` keymap for control events.
- Added a fourth row on the letters page; unified Backspace/Enter into the same control path.
- Added focus-out tracking to the GTK field harness and covered Left/Delete, Right and Tab in the Sway and X11 suites.

### M2c — translation engine and CLI

- Added core translation helpers: 16 languages, local Arabic/Latin detection, input and output cleaning, chunk splitting, provider trait and direction swap helper.
- Added LibreTranslate and MyMemory providers over a `ureq` + rustls transport with network consent, endpoint validation, 8-second timeout, 256 KiB reply cap and redirect refusal.
- Implemented `kibo translate` with stdin support and JSON output; added the CLI end-to-end suite against a local mock server (28 checks).

### M2d — translation panel (online services only)

- Adopted the online-only decision: no local translation engine, no model downloads; default provider MyMemory with explicit consent.
- Added the in-window panel: toolbar button, editable buffer, Translate/Close buttons, background worker thread, insertion of cleaned results, cancellation on edits and panel close.
- Added target-language picker page (16 languages), persisted target in config, direction swap with source detection, and request cancellation on swap or target change.
- Hardened config saving: atomic replacement, unknown top-level fields preserved, corrupt file never overwritten.
- Extended both end-to-end suites with translation panel checks against the mock server.

### M3a — word suggestions

- Added local word lists (305 English, 280 Arabic) and pure suggestion matching in `kibo-core`; added `WordTracker` with raw text tracking so Backspace over Arabic diacritics removes only the mark.
- Added the fixed three-slot suggestion bar with accept-by-injection, logging and the `keyboard.suggestions` toggle.
- Follow-up fixes: layout switch and page changes end the tracked word; case-aware completion suffix (`completion_suffix`) so `Hel` → `Hello` and `HEL` → `HELLO`; `accept_suggestion` updates word and raw text together; shared script-range helpers with the translation module.
- Extended the Sway suite with a capitalized prefix case and a `suggestions=false` phase; extended the X11 suite with Arabic suggestions and layout-switch invalidation.

### 0.2.0 — navigation keys, personal dictionary, source picker, packaging

- Added navigation keys to the control row and `ControlKey`: Up, Down, Home, End, PageUp, PageDown, with keymap names and unit tests.
- Added `kibo-core::dictionary` (validation, normalization, atomic save, owner-only permissions) and the `kibo dictionary` CLI (`list`, `add`, `remove`, `import`, `export`, `reset`, `path`).
- Added `suggestions_with` / `WordTracker::suggestions_with` and merged the personal dictionary into the suggestion bar, re-reading the file on each refresh.
- Added the translation panel source picker (`Auto →` / `XX →`), a source-mode language page with an `Auto` key, persistence of `translation.source` and cancellation on source changes.
- Added desktop entry, SVG icon, `scripts/install.sh` and release tarball share files.
- Verified: `scripts/check-product.sh` passed (fmt, Clippy, 86 unit tests: kibo-core 48, kibo-platform 32, kibo-app 6); Sway suite PASS=151 FAIL=0; X11 suite PASS=101 FAIL=0; translation CLI PASS=28 FAIL=0; spikes check passed; install script and desktop/icon file validation passed.
- Follow-up fixes from review: keyboard validation now accepts only ASCII Latin or Arabic letters so every stored word is reachable by the suggestion matcher; the source button shows the locally detected language while typing; the `doctor` writing-aid line was updated; install script executable bit and argument checks fixed; Sway suite verifies a request sent with the picked explicit source.

### Hardening and release preparation

- Fixed cancellation edge cases in the translation panel, config write guards, clipboard error handling, window width, and X11 focus/hide behaviour found during end-to-end testing.
- Consolidated repository documentation and removed development-only documents and logs; test logs now go to the ignored `target/test-logs/` directory.
- Replaced CI with a single workflow for checks and tag-driven releases; set the workspace version placeholder to `0.0.0` so release versions come only from git tags.
- Rewrote commit history under a single author identity and merged everything onto `main`; created the public repository and pushed `main` with tag `v0.1.0`.
- Final verification before release: `scripts/check-product.sh` passed (fmt, Clippy, 81 unit tests, build); Sway suite PASS=121 FAIL=0; X11 suite PASS=90 FAIL=0; translation CLI PASS=28 FAIL=0.

### Post-0.2.0 fixes — background typing, X11 layout typing, config, suggestions, clipboard (unreleased)

- Moved key, control and text injection to a background worker thread (`InjectHandle`, `InjectAction::TypeText`/`TapControl`/`Replace`, `InjectDone`) with a 5 ms poller; the suggestion bar and word tracker update at click time. `Injector::type_block` normalizes CRLF/CR and tabs and sends Enter between lines; Wayland text delay is 1 ms and the XTest remap fallback delay is 10 ms.
- Fixed X11 direct typing: enable the XKB extension, read the active group and its key symbol map (`XkbGetMap`), convert each keysym to the Unicode code point it produces (Arabic layouts store legacy keysyms), then queue direct key events with Shift_L for level 1 (flushed every 32 key taps since completion-plan Phase 0); only characters outside the layout use the spare-key-code remap. Core keyboard mapping is the single-group fallback.
- Fixed Shift inside the translation panel: the key rows toggle Shift before the panel handler, and the panel consumes the latch on the next key.
- Made config loading lenient per field (an invalid value falls back to that field's default while valid fields are kept; malformed JSON still errors; saving validates). Suggestions are shortest first then alphabetical; Arabic matching folds hamza forms and ignores harakat and tatweel; accepting a variant uses `InjectAction::Replace` (`requires_replacement`, `WordTracker::replace_with`, `WordTracker::raw_len` so the raw typed prefix including harakat is erased). Clipboard offers with `x-kde-passwordManagerHint` are skipped on Wayland MIME lists and on X11 after a `TARGETS` query; on X11, text fetched while a newer selection arrives is discarded and fetched again so a hint verdict always matches the delivered text.
- Test fixes: the field harness coalesces change dumps and dumps the entry cursor; test-mode geometry blocks wait for two equal valid layout snapshots; X11 clicks re-read the window origin; Left/Right/Delete checks moved to plain Latin text because GTK Entry moves the caret visually in mixed-direction text; Sway and X11 suites cover Shift in the panel and the hamza replacement; the X11 suite times a 300-character Arabic clipboard entry.
- Review follow-up: fixed the replacement backspace count (`انَ` → `أنا` now erases all 3 typed characters); X11 clipboard fetch retries on newer selections; added `spikes/harness/python/clip_hint_owner.py` (an X11 selection owner that can advertise the hint) and X11 checks where a hinted offer is skipped and a plain control offer is stored; added an X11 `انَ` → `أنا` replacement case; corrected the docs wording about which characters use the remap fallback.
- Verified: `scripts/check-product.sh` passed (fmt, Clippy, 92 unit tests: kibo-core 50, kibo-platform 36, kibo-app 6); Sway PASS=157 FAIL=0; X11 PASS=109 FAIL=0 (300-character entry typed in about 0.3 s); translation CLI PASS=28 FAIL=0; spike check passed.

### Completion plan adopted; Phase 0 fixed (unreleased)

- Adopted the completion plan in `docs/ROADMAP.md` (Phases 0–9 with acceptance criteria, quality rules, fixed digits rule, superseded decisions) and recorded ADR-0015 to ADR-0018 in `docs/DECISIONS.md`; updated `AGENTS.md`, `docs/ARCHITECTURE.md` and `docs/PROJECT_STATUS.md`.
- Fixed digits rule: added `kibo_core::digits` (`latin_digits`, `is_forbidden_digit`, `has_forbidden_digit`) and applied it before storing, showing or typing text: key labels and clicks (`text_key`, `clean_key_text`), the translation panel buffer, translation input and output, clipboard history on save and paste, dictionary input, and suggestion labels and acceptance (`clean_word`). Unit tests cover all 20 forbidden digits, idempotence, neighbours outside the two blocks, every applied path, and every Arabic and English UI string.
- Injection cancellation: each queued action carries the cancel generation it was queued in; `InjectHandle::cancel()` advances the generation, so the running action stops between key events and earlier queued actions fail with `cancelled`, while later actions run. XTest flushes queued direct key events every 32 key taps, checks the cancel flag per character and restores the spare key mapping before returning `cancelled`; Wayland checks before every character and between block lines; `hide` and `quit` call it. A cancelled action keeps its log line but no longer shows a failure message in the status line. Unit test for the cancel generation.
- Config warnings: `Config::from_json_report` and `Config::load_report` return the path of every rejected value; the app shows the rejected fields in the status line and logs `KIBO config warnings=<count> fields=<list>`; `Config::load` (CLI) prints one warning per rejected field on stderr. Unit tests cover each field, a non-object section and a clean config.
- Tests: the X11 suite seeds `translation.target=arabic` with valid provider settings (asserts the warning line, default target, and provider settings kept after picking a new target); the mock LibreTranslate server returns a 5000-character translation for `طويل` (and `long`); X11 types that result while measuring a page click (373 ms in the recorded run, text still arriving) and cancels a second 5000-character result with `kibo hide` (recorded field stopped at 4417 of 5001 chars); Sway cancels a 5000-character result with `kibo hide` (recorded field stopped at 26 chars, start 14) and checks Shift latched before the panel opens.
- Review follow-up: added path unit tests for dictionary input, key labels and key/paste text, suggestion words and the cancelled-status rule; added the missing roadmap details for Phases 2, 4, 6 and 8; fixed the stale XTest sync wording in ADR-0011, `CHANGELOG.md` and `xtest.rs`.
- Verified: `scripts/check-product.sh` passed (fmt, Clippy, 105 unit tests: kibo-core 56, kibo-platform 37, kibo-app 12); X11 PASS=116 FAIL=0 (after one flaky run caused by host load); Sway PASS=162 FAIL=0; translation CLI PASS=28 FAIL=0; spike check passed.

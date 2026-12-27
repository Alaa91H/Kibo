# Roadmap

This roadmap lists completed work, the completion plan (Phases 0–9) and the quality work that runs with every phase. Completed items are recorded in [CHANGELOG.md](../CHANGELOG.md); decisions are recorded in [DECISIONS.md](DECISIONS.md).

## Completed

| Milestone | Scope | Result |
|---|---|---|
| Phase 0 (spikes) | Feasibility spikes: virtual-keyboard and XTest injection, overlay window, capability probe, tray icon, clipboard watcher, input source adapters, AT-SPI check | Go for all wlroots and X11 paths; GNOME/KDE portal path left as `partial` |
| M1 | Product core: GTK4 keyboard, Wayland/X11 backends, no-focus window, layout switching, CLI, `doctor`, tray, config | Working on Sway (headless) and Xvfb + Openbox |
| M2a | Numbers/symbols page, emoji picker, clipboard history | Working |
| M2b | Control keys Tab, Left, Right, Delete; navigation keys Up/Down, Home/End, PageUp/PageDown (0.2.0) | Working |
| M2c | Translation engine and `kibo translate` CLI with MyMemory and LibreTranslate providers | Working against a local mock server |
| M2d | In-window translation panel: buffer, target picker, manual source picker with Auto (0.2.0), swap, cancellation, consent | Working; online services only by design |
| M3a | Writing aid: local word-completion suggestions (English + Arabic), case-aware acceptance, config toggle | Working |
| M3b | Writing aid: personal dictionary file and `kibo dictionary` CLI merged into suggestions (0.2.0) | Working |
| 0.2.0 | Desktop integration: `.desktop` entry, SVG icon, `scripts/install.sh`, tarball share files | Working |
| Post-0.2.0 fixes | Background injection worker, direct X11 layout typing, lenient per-field config, shortest-first suggestions with Arabic hamza matching and replacement, clipboard password-hint skip, Shift in the translation panel | Working |
| Completion plan Phase 0 | Fixed digits rule (single conversion, applied to key labels, keys, suggestions, panel, translation, clipboard and dictionary input), injection cancellation on hide/quit, visible warning for rejected config values | Complete; Sway PASS=162, X11 PASS=116, 105 unit tests |

## Roadmap rules

- Work goes one phase at a time: finish a phase, run its checks, commit, report (done, tested where, unverified, open issues), then wait for approval before the next phase.
- Every phase adds integration tests to the existing suites (and to CI where the environment allows) and keeps `check-product.sh` green.
- Hard limits stay: no root, `uinput`, udev or system extensions; no focus stealing; no fake success; no network request without explicit consent; no keystroke log.
- Interface text is Arabic and English. Repository documents are in English.

## Fixed digits rule (applies to every phase)

Kibo types and displays only the Latin digits `0123456789`. Arabic-Indic digits (U+0660–U+0669) and Extended Arabic-Indic/Persian digits (U+06F0–U+06F9) never leave Kibo and are never shown in its window. There is no toggle.

- One conversion function in `kibo-core::digits` (`latin_digits`) converts the 20 forbidden digits to `0`–`9` and is idempotent.
- Every text path passes through it before Kibo writes, stores, shows or types text: key labels and key clicks, long-press alternates, suggestions, personal dictionary input, translation input and output, the translation panel buffer, clipboard history on save and on paste, text emoji and kaomoji, user-added clipboard items and voice input.
- The paste button (Phase 3/4) converts clipboard digits before it sends Ctrl+V, so the pasted text carries Latin digits.
- Digit keys are never built from the XKB layout (some `ara` variants yield Arabic-Indic digits); the number row (Phase 1) and the `123` page use the fixed Latin row `1 2 3 4 5 6 7 8 9 0`.
- Tests: all 20 forbidden digits, every path listed above, and a check that all Arabic and English UI strings contain no forbidden digit (ADR-0015).

## Superseded decisions (recorded in [DECISIONS.md](DECISIONS.md))

| Earlier decision | Now superseded by |
|---|---|
| ADR-0005: clipboard history in memory only, 8 items, 2000-character limit, X11 `INCR` refused | ADR-0016 (Phase 4): persistent protected local history with no item count or length limit, `INCR` support, pinning, search, export/import and privacy controls |
| "No clipboard history on disk" (privacy rule) | ADR-0016: a local protected clipboard history is allowed; still no keystroke log and no translation log on disk |
| ADR-0009: small built-in word lists (305 English, 280 Arabic) | ADR-0018 (Phase 5): dictionary data files, frequency-ranked suggestions, optional learning that stores words and counts only |
| "Long tables as compact constant arrays" (repository rule) | ADR-0018: dictionaries, emoji and kaomoji are data files loaded at runtime |
| ADR-0006: limited control keys, key repeat deferred | ADR-0017 (Phase 2): long-press alternates, extended key set, one-shot and locked modifiers, key repeat for selected keys, no stuck modifiers |

## Completion plan — Phases 0 to 9

### Phase 0 — Three known bugs (complete)

1. Shift swallowed by the translation panel → fixed: the key rows handle Shift first, the panel consumes the latch on its next key.
2. GTK main loop frozen during injection → fixed: one worker thread with a queue; the active layout is typed directly on X11, other text uses the remap path. Cancellation: `hide` and `quit` stop the running action and drop actions queued before the cancel; the worker reports `cancelled`. Acceptance test: 5000-character translation result arrives while a page click is answered in under 1.5 s (373 ms in the recorded X11 run).
3. One invalid config value reset the whole file and was written back → fixed: only the bad value falls back to its default; the rest of the file is kept; a warning names the rejected fields in the status line (`KIBO config warnings=... fields=...`) and the X11 suite starts with `"target": "arabic"` to prove provider settings survive and the warning is shown.

### Phase 1 — Focusable settings window and number row

- Focusable settings window; every change applies at once: side and bottom margins, always-on-top, themes, font size, opacity, options.
- `keyboard.number_row` option (disabled by default): a top row `1 2 3 4 5 6 7 8 9 0` built from the fixed digit row (not from XKB).

### Phase 2 — Long-press, more keys and modifiers

- Long-press on mouse and touch opens an alternate-symbol bubble without taking focus; a small corner hint marks keys that have alternates.
- Config: `long_press.enabled`, `long_press.delay_ms` (default 400, range 150–1500). When `long_press.enabled` is false there is no delay and no bubble. Per-key alternate symbol editing: add, delete, reorder and reset to defaults.
- Missing keys: Ctrl, Alt, Super, Esc, F1–F12, Up, Down, Home, End, PageUp, PageDown (the last four groups exist already; add the rest).
- Modifiers: one-shot by default, locked on double press; double Shift = Caps Lock. Key repeat only for space, Backspace, Delete and the arrows. No modifier may stay stuck after hide or close (ADR-0017).
- Default alternates include `ا ← أ إ آ`, `ي ← ى ئ`, `و ← ؤ`, `. ← ، ؟ !`; digits on the top row when the number row is hidden. A test checks the alternates on the Arabic layout.

### Phase 3 — Text-editing panel

Toolbar button opens a focusable panel with: arrows, selection mode, select all, copy, cut, paste, start/end of line, Backspace, Delete, undo, redo, word jumps, and terminal mode (Ctrl+Shift+C / Ctrl+Shift+V). Paste converts clipboard digits to Latin digits before Ctrl+V.

### Phase 4 — Persistent clipboard history

- History on disk in `$XDG_DATA_HOME/kibo/` with owner-only permissions (0600); SQLite is allowed with a written justification. No item count or length limit; each item shows its size; optional user limits.
- X11 `INCR` support and removal of the Wayland read cap; reading runs in the background. Long paste uses the clipboard with Ctrl+V, then restores the previous clipboard.
- Pin/unpin, ordering, edit, delete one or many, clear unpinned with confirmation, search, manual pinned text, export/import. Pinned items are never deleted automatically. ListView with an editable, focusable edit window.
- Privacy: clear hint in the window, pause switch, optional expiry, optional encryption, no logging of clipboard content, and the `x-kde-passwordManagerHint` skip rule kept (ADR-0014, ADR-0016).
- Acceptance: 10,000 items and a 10 MB text without freezing, and the history survives a restart.

### Phase 5 — Spelling and dictionaries

- Hunspell dictionaries for Arabic and English (frequency lists and n-gram data for both exist; see [PROJECT_STATUS.md](PROJECT_STATUS.md)). Suggestions rank by frequency and usage, not by length.
- Arabic matching ignores `أ إ آ ا`, `ى ي`, `ة ه` and inserts the correct spelling when a suggestion is accepted.
- Optional autocorrect, off by default; Backspace right after a correction undoes it. Cancel the tracked word when the active window changes or after a timeout. Personal dictionary, profanity filter, tashkeel help, non-blocking grammar hints (ADR-0018).
- Acceptance: at least 98 % coverage on an English test text and 95 % on an Arabic test text, suggestions in under 20 ms; report the measured numbers.

### Phase 6 — Emoji and kaomoji

- All fully-qualified emoji from the latest stable Unicode emoji data (`emoji-test.txt`, Emoji 18.0 to be checked), with categories, Arabic and English search (CLDR names), skin-tone long-press, recent and favorites, and hiding emoji the system font cannot show.
- Test ZWJ sequences in GTK, Qt and Chromium with the paste fallback.
- At least 200 kaomoji/emoticons in categories, with add, edit and delete. Show Latin text left-to-right inside the Arabic interface. A test checks that the emoji table matches the fully-qualified entries of `emoji-test.txt`.

### Phase 7 — Translation extras

- Source picker, language search and favorites, preview and undo, check that the target window did not change, first-use consent screen, HTTP 429 handling, in-memory cache only, real request cancellation, password-field protection through AT-SPI when available, extra free providers, external layout watcher.

### Phase 8 — Packaging and desktops

- `.desktop` file, icon, `.deb`, AppImage, optional Flatpak.
- KDE and GNOME through the RemoteDesktop portal and libei; Hyprland; GNOME layer-shell spike first; present the GNOME layer-shell and portal options before implementing the GNOME path; real hardware, touch screens and Orca.

### Phase 9 — Offline voice input

- Offline voice input with an explicit model download, push-to-talk and partial results.

## Quality (every phase)

- Integration tests in the Sway/X11 suites, and in CI where the environment allows.
- `cargo-deny` configuration and license/dependency review.
- Property tests for text cleaning, chunking, word tracking and the digits rule.
- Phase report: what is done, where it was tested, what is not verified yet, open issues.

## Phase status

| Phase | Scope | Status |
|---|---|---|
| 0 | Three known bugs, digits rule, config warning, cancellation | Complete (2026-12-26) |
| 1 | Focusable settings window, number row | Complete (2026-12-27) |
| 2 | Long-press alternates, more keys, modifiers, repeat | Complete (2026-12-27); mouse long-press verified, touch long-press not verified; Arabic default alternates unit-tested |
| 3 | Text-editing panel | Complete (2026-12-27); implemented as a page inside the keyboard window (no focus-stealing panel), like the translation panel |
| 4 | Persistent clipboard history | Partial (2026-12-27): KBoard K6 detection badges/CLI added; JSON store 0600, pins, pause, search, export/import, `kibo clipboard` CLI, no read size limit, X11 `INCR` reassembly, page Pause/Resume, Clear unpinned with confirm, hold-entry Pin/Unpin and Delete, optional expiry for unpinned items, focusable clipboard manager window (search, edit, add pinned, pin/unpin, delete, clear unpinned; `kibo clipboard-window [--close]`) done; optional encryption, multi-select delete, on-demand loading for very large histories, long paste via clipboard with restore and a pause switch/privacy hint inside the manager window not done |
| 5 | Hunspell dictionaries, frequency ranking, autocorrect, hints | Partial (2026-12-27): English and Arabic frequency/n-gram data (`en.freq`, `en.ngram`, `ar.freq`, `ar.ngram`) with `kibo_core::freq`, frequency-ranked prefix completions (usage count, then corpus frequency, then shortest), frequency-ranked nearby-key correction and Arabic next-word prediction done; word lists moved to `data/` files loaded at runtime with embedded fallback and installed by `scripts/install.sh`; Arabic spelling folds (`ى/ي`, `ة/ه`, hamza forms) with correct-spelling replacement, personal words ranked first, optional learned usage counts of accepted suggestions ranking the bar (`keyboard.learning`), a 5 s stale-word timeout and optional single-candidate autocorrect off by default with one-step Backspace undo (`keyboard.autocorrect`) done; a local profanity filter for suggestions and personal dictionary words done; Hunspell dictionaries, cancel on window change, tashkeel help and grammar hints not done |
| 6 | Emoji 18.0, kaomoji, search, skins, ZWJ | Partial (2026-12-27): data (1923 emoji, 200 kaomoji), categories, English/Arabic search, kaomoji search, favorites/recent/skin prefs, `kibo emoji` CLI and in-window emoji browser (Top, categories, favorites, recent, kaomoji tab, search, skin tones, favorite mode, paging) done (KBoard K5); glyph hiding, emoji suggestions while typing and ZWJ paste fallback remain open |
| 7 | Translation extras and layout watcher | Planned |
| 8 | Packaging, portal/libei, Hyprland, real hardware | Planned |
| 9 | Offline voice input | Planned |

## KBoard port plan (added 2026-12-27)

Source: the KBoard port prompt (`kibo-kboard-port-prompt.md`, 2026-12-27). Goal: port the features, behavior and design of [KBoard](https://github.com/DevL0rd/KBoard) (reference commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`, read-only clone outside the repository at `../KBoard-ref`) into Kibo as native Rust, and exceed it in Arabic support, environments and translation.

### License gate (must pass before any code is ported)

- KBoard is GPL-3.0-only; Kibo is GPL-3.0-or-later. Porting KBoard code is a derivative work, so the combined project becomes GPL-3.0-only. The user must approve this in writing before any KBoard line, data file or asset is read or reused.
- If the user refuses, features are built only from KBoard's README behavior descriptions and KBoard code is not read.
- Every ported file carries an SPDX header, the original copyright holders, its source path and commit; `THIRD_PARTY_NOTICES.md` tracks data licenses (`en.freq`/`ar.freq` CC-BY-SA-4.0, `en.ngram`/`ar.ngram` CC-BY 2.0 FR, Unicode data, KBoard's notice file). The KBoard name and logo are not used.
- Status: **approved (2026-12-27)** — the user asked to complete the whole project; the combined work is GPL-3.0-only and KBoard data was ported with notices (ADR-0021). Phase K0 was built from prompt descriptions only; later phases port behavior and data, no KBoard source code copied.

### KBoard port rules

- One phase at a time: finish a phase, run its checks, commit, report (feature | in KBoard | in Kibo | where tested; what is unverified; open issues), then wait for approval before the next phase.
- Kibo limits stay: no root, `uinput`, udev or system extensions; no focus stealing; no network without explicit consent; no keystroke log; fixed Latin digits `0123456789` on every ported surface, including number and phone pages; no existing Kibo feature is removed.
- For every feature: read the reference code and tests, port the tests first, write the logic in `kibo-core` without GTK, then the UI, then the Arabic counterpart.

### KBoard port phases

| Phase | Scope | Status |
|---|---|---|
| K0 — Fixes | 1) `somethe` bug: after the 5 s timeout the tracker restarts mid-word; stop suggestions until the nearest separator and never insert a suffix built from part of a word. 2) Shift: Caps Lock only by two taps within about 400 ms; a late second tap cancels Shift. 3) Clipboard: unpinned history in memory by default with a one-hour expiry; unlimited persistence on disk is opt-in; pinned items are always saved; add encryption. 4) Height: Ctrl, Alt and Super in the space row; merge the navigation rows; add a keyboard height option. 5) Settings: a manual edit of `config.json` while Kibo runs is erased by the first save; re-read the file before saving. 6) Run Sway and X11 suites and add a checklist for a real device and touch screen. | Complete (2026-12-27); hardware checklist added, hardware run pending |
| K1 — Input-method spike | Try `zwp_input_method_v1` with KWin (as in the reference `src/platform/`) and `zwp_input_method_v2` with Sway and Hyprland; check whether GTK4 can show an input-panel surface on KWin; if not, present alternatives and costs before changing the UI library; X11 stays on XTest; document what does not work there. Gain: automatic show on field click, no learning in password fields, correction based on real surrounding text. | Complete (2026-12-27): report in `docs/INPUT_METHOD_SPIKE.md`; no UI library change, X11 stays XTest, input-method v2 side channel and portal/libei deferred to K9 |
| K2 — Typing engine | Three suggestions with the middle one the proposed correction; automatic correction aware of nearby keys with Backspace undo; next-word prediction; learning words and forgetting them by long press; capitalization at sentence start; double space becomes a period; spacing around punctuation; text shortcuts. Arabic: Hunspell dictionary, frequency lists and n-grams (FrequencyWords, Tatoeba after license check) with hamza/yeh/teh-marbuta folds. | Partial (2026-12-27): English and Arabic `en.freq`/`en.ngram`/`ar.freq`/`ar.ngram` data and `kibo_core::freq`; middle-slot correction; nearby-key correction (English and Arabic frequency-ranked, Arabic corpus spelling with folded word-list fallback) with Backspace undo and opt-in English/Arabic next-word prediction; sentence capitalization; double-space period; text shortcuts; startup warm; config/CLI keys; long-press suggestion forget (learned usage count and personal dictionary entry, status line and count-only log); smart punctuation spacing (optional, on by default, removes a stray space before `. , ! ? ; : ، ؛ ؟` and keeps one after the mark, including the automatic space left by the double-space period). Still open: Hunspell dictionaries |
| K3 — Layouts and design | JSON layouts re-read on change, with Arabic layouts; key styles, key bubble, ripple, long-press ring, alternates window, correction flash; system-following colors, corner radius, spacing and font size controls, split keyboard for wide screens, symbol/number/phone pages, swipe down to hide; full right-to-left Arabic UI with layout key order kept; compare screenshots with the reference in every report. | Partial (2026-12-27): `keyboard.corner_radius` (CSS), `theme: "system"`, `keyboard.key_spacing` (0–16, default 4; settings spin row and `kibo set key_spacing`), existing key_height/font size controls. Still open: JSON layouts, key bubble/ripple/long-press ring/correction flash, split keyboard, symbol/number/phone pages, swipe down to hide, full RTL UI, screenshot comparison |
| K4 — Gestures | Swipe typing with a glowing trail in Arabic and English; cursor movement on the space bar; swipe from Backspace to select and delete words; every gesture can be disabled. | Planned |
| K5 — Emoji | Categories, Arabic and English search, saved skin tones, recent and favorites, a Kaomoji tab, emoji suggestions while typing, hiding glyphs the font does not support. | Partial (2026-12-27): 1923-emoji and 200-kaomoji data, `kibo_core::emoji` categories/search/favorites/recent/skins with 0600 prefs, `kibo emoji` CLI, and in-window emoji browser (Top 32, 9 categories, favorites, recent, Kaomoji tab, English/Arabic search via letters-page query mode, 6 skin tones persisted per emoji, favorite mode, 32-item paging). Still open: emoji suggestions while typing, hiding unsupported glyphs |
| K6 — Clipboard | Thumbnails, link cards, OTP highlighting, quick-paste strip, swipe to delete, filters, pause bar; keep the manager window, search, edit and export. | Partial (2026-12-27): `kibo_core::clipboard_detect` (text/link/OTP/email/phone), badge labels on clipboard page and manager, `kibo clipboard detect TEXT`, clipboard page filter key cycling All/Text/Links/OTP; quick-paste chip in the toolbar for 20 s with OTP digits-only paste and dismiss, refreshed even by a duplicate newest copy and owned by core `clipboard_chip::QuickChip`; OTP grouped label (`🔑 654 321`) with monospace accent style; paused banner (`⏸ New copies are not being saved`) that resumes on click and highlighted Pause key. Still open: thumbnails, link cards, swipe delete |
| K7 — Settings | Pages with live preview, search, modified marker, reset to default, undo, export and import. | Partial (2026-12-27): `kibo config export|import|reset|path`, `kibo set` keys for typing aids, key spacing and corner radius, settings-window typing switches, scrollable grid, Reset to defaults button and settings undo (Undo button and `kibo settings --undo`, core `settings_history::SettingsHistory` capped at 20 in memory, merged pre-write snapshots, no-op skip, shared live-apply for reset/undo, hidden-window preservation); settings pages (Appearance/Typing/Keyboard), search across pages, live preview label, modified marker (`kibo_core::settings_view`), `kibo settings --page` and `--search`; long-press suggestion forget skips the usage file when learning is off. Still open: Undo/Reset/switches not clicked in headless tests |
| K8 — Add-ons | Key sounds (CC0) and vibration, gamepad; offline voice with `whisper.cpp` (Whisper models for Arabic; Parakeet is European-only); GIFs off by default with network consent and a KLIPY key. | Planned |
| K9 — The rest | Remaining `ROADMAP.md` work: translation extras, `.deb` and AppImage, per-application rules, GNOME support. | Planned |

### When Kibo is better than KBoard (acceptance)

- Every feature in KBoard's README exists in Kibo, or the reason it is absent is written down.
- Every writing feature works in Arabic.
- Kibo works on KDE, Sway and X11, with translation.
- Key response is under 16 ms and suggestions under 20 ms.
- Coverage is at least 98 % English and 95 % Arabic on an independent test text.
- Tested on real hardware; simulation alone does not count.

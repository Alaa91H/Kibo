# Project Status

Last updated: 2026-12-27. Release: **0.2.0** (tag `v0.2.0`).

## Milestones

| Milestone | Scope | Status |
|---|---|---|
| Phase 0 | Feasibility spikes: injection, overlay window, capability probe, tray, clipboard, input source, AT-SPI | Complete |
| M1 | Product core: GTK4 keyboard window, Wayland and X11 backends, focus handling, layout switching, CLI, `doctor`, tray icon, config | Complete |
| M2a | Numbers/symbols page, emoji picker, clipboard history | Complete |
| M2b | Control keys: Tab, Left, Right, Delete; navigation cluster Up/Down, Home/End, PageUp/PageDown | Complete |
| M2c | Translation engine and `kibo translate` CLI (server providers only) | Complete |
| M2d | In-window translation panel; free online services only, no local engine; target and manual source pickers | Complete |
| M3a | Writing aid: local word-completion suggestions (English + Arabic) | Complete |
| M3b | Writing aid: personal dictionary (WA-08) merged into the suggestion bar | Complete |
| 0.2.0 | Desktop entry, SVG icon, install script, tarball share files | Complete |
| Post-0.2.0 fixes (unreleased) | Background injection worker, direct X11 layout typing, lenient config, suggestions order with Arabic hamza matching, clipboard password hint, Shift in the translation panel | Complete |
| Completion plan Phase 0 | Fixed digits rule (Latin digits only), injection cancellation on hide/quit, visible warning for rejected config values | Complete; Sway PASS=162, X11 PASS=116, 105 unit tests |
| Completion plan Phase 1 | Focusable settings window, fixed Latin number row, modifier row, Fn page, `kibo settings`/`kibo set` | Complete (2026-12-27); Sway and X11 PASS |
| Completion plan Phase 2 | Long-press alternates, extended keys, one-shot/locked modifiers, Caps Lock, key repeat | Complete (2026-12-27); Sway and X11 PASS |
| Completion plan Phase 3 | Text-editing panel with selection/terminal modes and digit-converting paste | Complete (2026-12-27); Sway and X11 PASS |
| Completion plan Phase 4 | Persistent clipboard history (JSON store 0600, pins, pause, search, export/import, `kibo clipboard` CLI, no size limit, X11 `INCR`, clipboard page Pause/Resume, Clear unpinned with confirm, hold-entry Pin/Unpin and Delete, optional expiry in days for unpinned items, focusable clipboard manager window with search/edit/add/pin/delete/clear and `kibo clipboard-window [--close]`) | Partial (2026-12-27); optional encryption, multi-select delete, on-demand loading for very large histories, long paste via clipboard with restore and a pause switch/privacy hint inside the manager window still pending |
| Completion plan Phase 5 | Spelling and dictionaries: `data/` word-list files loaded at runtime with embedded fallback, Arabic spelling folds (`ى/ي`, `ة/ه`, hamza forms) with correct-spelling replacement, personal words ranked first, frequency-ranked prefix completions and learned usage counts of accepted suggestions (`keyboard.learning`, owner-only usage file) ranking suggestions, 5 s stale-word timeout, optional autocorrect off by default from a curated typo table with case kept and one-step Backspace undo (`keyboard.autocorrect`), local profanity filter for suggestions and personal dictionary words | Partial (2026-12-27); English and Arabic frequency lists and n-gram data are done (prefix completions and nearby-key correction rank by usage and frequency, next-word uses the n-grams), while Hunspell dictionaries, cancellation on active-window change, tashkeel help, grammar hints and coverage/latency measurements are pending |
| Completion plan Phases 6–9 | Emoji data and kaomoji, translation extras, packaging and desktops, voice input | Partial: emoji/kaomoji data and search engine (`kibo_core::emoji`, `kibo emoji` CLI), in-window emoji browser, clipboard detection (`kibo_core::clipboard_detect`) and filter UI done (2026-12-27); translation extras, packaging and voice input pending; see [ROADMAP.md](ROADMAP.md) |
| M3c–M3d | Autocorrect, grammar/spell checking, profanity filter | Autocorrect (off by default), profanity filter and K2 typing aids (double space, shortcuts, next-word, nearby correction, sentence case) done (2026-12-27); grammar/spell checking planned (Phase 5) |
| Voice | Voice input | Planned (Phase 9) |

## Verification summary

All results are from WSL2 Ubuntu 24.04 on a Windows host (Sway 1.9 headless, wlroots 0.17.1, GTK 4.14.5, gtk4-layer-shell 1.3.0, Xvfb 21.1.12 + Openbox 3.6.1). No test has run yet on a physical Linux desktop session.

| Suite | Command | Result | Evidence |
|---|---|---|---|
| Formatting, Clippy, unit tests, debug build | `scripts/check-product.sh` | Pass; 202 unit tests (kibo-core 143, kibo-platform 39, kibo-app 20) | `target/test-logs/` after a local run; CI log on GitHub |
| Sway end-to-end | `scripts/test-m1-sway.sh` | PASS=418 FAIL=0, including Phases 1–4, Phase 5 partial, KBoard port K0, the K1–K7 batch (Phase E), the K5/K6/K7 UI batch (Phase F: emoji controls, Top/Favorites/Recent/Category/Kaomoji/Search views, 32-item paging, skin-tone pick, favorite mode, query isolation, hide-cancels-search, bounded kaomoji width, clipboard filter cycle), the K2/K3/K7 follow-up (Phase G: long-press suggestion forget for learned usage and personal dictionary words, unlearned no-op, key_spacing width change/restore, `kibo settings --undo` restoring `font_size`, manual config edit merged and kept by undo, hidden settings window not reopened) and the K2/K6 follow-up (Phase H: punctuation spacing on/off, quick-paste chip for plain text and OTP with paste/dismiss/hide, repeat copy refreshes the chip, OTP grouped label, paused banner show and resume) the K7 follow-up (Phase I: settings modified marker, preview values, `--page typing`, search filter/jump/no-match/clear, live preview and marker updates on `kibo set`, preview restore, unknown-page rejection and error log, close) the Arabic K2 follow-up (Phase J: Arabic next-word prediction `شكرا` → `على`, acceptance log, frequency-ranked nearby-key correction `السلما.` → `السلام.`, correction log, Backspace undo) and frequency-ranked prefix completions in Phases A and J (`wo` → `would`, `شك` → `شكرا`) | `target/test-logs/sway/m1-sway.log` |
| X11 end-to-end | `scripts/test-m1-x11.sh` | PASS=213 FAIL=0, including Phases 1–4 on X11 (clipboard manager window open, search, edit export with `persist on`, close returns focus) and the Phase 0 checks (layout-aware typing, translation panel, 5000-character result with UI response and cancellation, config warning), with K0 row indices and 400 ms Shift clicks; re-run in full with the K5/K6/K7 UI batch, the K2/K3/K7, K2/K6 and Arabic K2 follow-ups and frequency-ranked prefix completions (`wo` → `would`, `شك` → `شكرا`) | `target/test-logs/x11/m1-x11.log` |
| Translation CLI | `scripts/test-translate.sh` | PASS=28 FAIL=0, against a local mock server | `target/test-logs/translate/translate.log` |

| Phase 0 spikes | `scripts/check-spikes.sh` | Pass (fmt, Clippy, unit tests for all spike crates) | local run |

Real hardware and touch screen checks are listed in [HARDWARE_CHECKLIST.md](HARDWARE_CHECKLIST.md); they have not been run yet.

CI (`.github/workflows/ci.yml`) runs formatting, Clippy with warnings denied, the unit tests and a release build on every push to `main` and every pull request. The end-to-end suites are not part of CI because they need headless Sway/Xvfb and helper tools; they are run locally in WSL2.

## Feature status

Legend: **Verified (simulated)** — tested end to end in WSL2 with a headless compositor or X server; **Unit-tested** — covered by unit tests only; **Not implemented**.

| Area | Feature | State | Verification |
|---|---|---|---|
| Keyboard | Rows from active XKB layout, Shift latch (also while the translation panel is open), Backspace, Enter, space | Working | Verified (simulated) |
| Keyboard | Arabic layout rows, lam-alef codepoint decomposition, harakat with Shift | Working | Verified (simulated) |
| Keyboard | Language button switches system layout (Sway IPC, X11 XKB groups) | Working | Verified (simulated) |
| Keyboard | Drag handle, hide/show/toggle/quit over D-Bus, position kept | Working | Verified (simulated) |
| Keyboard | Up, Down, Home, End, PageUp, PageDown keys | Working | Verified (simulated) |
| Keyboard | Key repeat for space, Backspace, Delete and arrows while held | Working | Verified (simulated) |
| Keyboard | Long-press alternates bubble with hints and editable alternates; digits on the top row when the number row is off | Working | Verified (simulated) |
| Keyboard | One-shot and locked Ctrl/Alt/Super/Shift, Caps Lock (double Shift), Fn page F1–F12, Esc; chords via Wayland `modifiers` request and X11 XTest | Working | Verified (simulated) |
| Settings | Focusable scrollable settings window (`⚙`, `kibo settings`, `kibo settings --close`) with appearance, keyboard, typing-aid switches and Reset to defaults, `kibo set <key> <value>`, validated save keeping translation settings | Working | Verified (simulated open/close and CLI settings; new switches/Reset button not clicked in headless tests) |
| Edit panel | Word jumps, arrows, Home/End, Select/All/Copy/Cut/Paste/Undo/Redo, Backspace/Delete/Up/Down, terminal mode Ctrl+Shift+C/X/V, paste digit conversion with clipboard restore, mode reset on leaving | Working | Verified (simulated) |
| Window | Wayland layer-shell (`top`, `keyboard_mode=none`), no focus steal | Working | Verified (simulated) |
| Window | X11 hints (`input=False`, above, utility, no decorations), first-map focus restore | Working | Verified (simulated) |
| Injection | Wayland `zwp_virtual_keyboard_v1` with persistent connection and text keymap | Working | Verified (simulated) |
| Injection | X11 XTest: direct key codes for characters the active XKB layout produces (key symbol map of the active group, legacy keysyms converted to Unicode), spare-keycode remap for other text | Working | Verified (simulated) |
| Injection | Background worker thread: key, control and text injection runs off the GTK main loop in click order; long clipboard entries and translation results do not freeze the window | Working | Verified (simulated) |
| Injection | Cancellation: `hide` and `quit` stop the running action between key events and drop actions queued before the cancel (`cancelled`); actions queued after the cancel run | Working | Verified (simulated: X11 and Sway hide during a 5000-character translation result) |
| Digits | Fixed digits rule: Kibo types and displays only `0123456789`; Arabic-Indic and Extended Arabic-Indic digits are converted by `kibo_core::digits::latin_digits` on keys, labels, suggestions, panel, translation, clipboard save/paste and dictionary input; UI strings contain no forbidden digit | Working | Unit-tested (all 20 digits, idempotence, each path, AR/EN strings) |
| Injection | Control keys Tab, Left, Right, Delete, Up, Down, Home, End, PageUp, PageDown, Backspace, Enter | Working | Verified (simulated) |
| Pages | `123` numbers and symbols, emoji browser (Top 32, 9 categories, favorites, recent, 200 kaomoji, English/Arabic search, 6 skin tones, favorite mode, 32-item paging) | Working | Unit-tested (`emoji_ui` helpers, core emoji) and verified (simulated Sway Phase F) |
| Clipboard | Pinned items always saved (encrypted ChaCha20-Poly1305 store `clipboard.json` 0600, key `clipboard.key` 0600); unpinned items memory-only with one-hour expiry by default; `kibo clipboard persist on|off` opts in to unlimited unpinned persistence; pause, search, export/import (plain JSON), `kibo clipboard` CLI, watched without focus, multi-line typing, no read size limit, X11 `INCR` reassembly, page Pause/Resume, Clear unpinned with confirm, hold-entry Pin/Unpin and Delete, optional `expiry_days` for persisted items, focusable clipboard manager window (search, edit, add pinned, pin/unpin, delete, clear unpinned; `kibo clipboard-window [--close]`) merging memory items; no multi-select delete, on-demand loading, long paste via clipboard with restore or pause switch/privacy hint inside the manager window | Partial | Unit-tested (store crypto, TTL, persistence, reload precedence) and verified (simulated page controls and manager search/edit in Sway and X11, 2500-char and 1.2 MB INCR copies in X11) |
| Clipboard | Password-manager offers (`x-kde-passwordManagerHint`) skipped on Wayland MIME lists and on X11 `TARGETS`; text fetched while a newer selection arrives is refetched | Working | Unit-tested and verified (simulated X11 helper owner; Wayland MIME filter unit-tested only) |
| Translation | `kibo translate` CLI: MyMemory and custom LibreTranslate server | Working | Verified (simulated, mock server) |
| Translation | In-window panel: buffer, target picker (16 languages), manual source picker with Auto (local detection), swap, cancellation on edit/source/target change/swap, late-reply discard | Working | Verified (simulated, mock server) |
| Translation | Consent gate, URL validation, 8 s timeout, 256 KiB reply cap, no redirects, response cleaning | Working | Unit-tested and CLI-tested |
| Translation | Language search/favorites, preview/undo, window identity check, 429 backoff, cache, worker cancellation on close, additional providers | Not implemented | — |
| Writing aid | Word-completion bar: 305 English + 280 Arabic words from `data/` files (runtime load, embedded fallback, installed by `scripts/install.sh`), prefix ≥ 2, max 3 suggestions, personal words first, then usage count, corpus frequency, shortest, alphabetical, with completions from the built-in and frequency lists, case-aware suffix, Arabic hamza/`ى`/`ة` folding with replacement acceptance, 5 s stale-word timeout, `keyboard.suggestions` toggle, optional learned usage counts of accepted words (`keyboard.learning`, 0600 file), `learning` settings switch, optional autocorrect off by default with one-step Backspace undo (`keyboard.autocorrect`), profanity filter for suggestions and personal dictionary words | Working | Unit-tested and verified (simulated Sway, including `انا` → `أنا`, `علي` → `على`, timeout, usage file, learned ranking, autocorrect `teh` → `the` with undo and default off); install script checked in WSL |
| Writing aid | Personal dictionary: local file, `kibo dictionary` CLI (list/add/remove/import/export/reset/path), validation and normalization, merged into suggestions | Working | Unit-tested and verified (simulated CLI + Sway suggestion) |
| Writing aid | Grammar/spell checking, tashkeel help, grammar hints | Not implemented | — |
| Voice input | Voice dictation | Not implemented | — |
| Tray | StatusNotifierItem icon (22×22 ARGB) | Working | Verified (simulated, mock watcher) |
| CLI | `show`, `hide`, `toggle`, `quit`, `doctor [--json]`, `translate`, `dictionary`, `--test-io` harness | Working | Verified (simulated) |
| Packaging | `.desktop` entry, scalable SVG icon, `scripts/install.sh`, release tarball share files | Working | Install script and file validation tested locally; tarball built by CI |
| Config | Load (lenient per field), validate, defaults, atomic save, unknown top-level fields kept, corrupt file not overwritten | Working | Unit-tested and end-to-end |
| Keyboard layout and height (K0) | Ctrl, Alt and Super sit in the space row; Esc merged into the navigation row; `keyboard.key_height` 32–64, default 44 | Working | Unit-tested (`key_height`) and verified in Sway (row labels, height 420 → 500 and restore) |
| Typing aids (K2) | Double-space period, punctuation spacing, shortcuts, next-word prediction (two-word context, English and Arabic n-grams warmed at startup), sentence capitalization, middle-slot and nearby-key correction (English and Arabic frequency-ranked) with Backspace undo; state kept in sync on Backspace, undo and acceptance; reset on hide/page/layout | Working (partial K2) | Unit-tested (`freq.rs`, `typing.rs`/`typing_tests.rs`, `settings_history.rs`, `clipboard_chip.rs`, `settings_view.rs`, 202 total) and verified in Sway Phase A/E/G/H/J (including frequency-ranked prefix completions `wo` → `would`, `شك` → `شكرا`, leading/third-space/Backspace, next-word + Space regressions, long-press forget of learned usage and dictionary words, punctuation spacing on/off, Arabic next-word and Arabic nearby-key correction with undo); Hunspell remains open |
| Shift timing (K0) | Two Shift taps within 400 ms lock Caps Lock; a later second tap cancels Shift | Working | Unit-tested (`shift_transition`) and verified in Sway (quick lock, late cancel) |
| Suggestions stale word (K0) | After the 5 s timeout suggestions stay off until the next separator; no suffix from a word tail (`somethe`) | Working | Unit-tested and verified in Sway (tail silence, return after a space) |
| Running config merge (K0) | `Config::read_from`; settings, alternates and translation re-read `config.json` before saving so manual edits survive | Working | Unit-tested and verified in Sway (manual edit kept) |
| KBoard port K2–K7 batch | Typing aids (double-space, shortcuts, next-word, sentence capitalization, middle-slot and nearby-key correction, long-press suggestion forget), key_spacing and corner_radius/system theme, in-window emoji browser (categories, favorites, recent, kaomoji, English/Arabic search, skin tones, favorite mode, paging), emoji/kaomoji engine + CLI, punctuation spacing, clipboard detection badges + CLI + filter UI, quick-paste chip for fresh copies (20 s, OTP digits only, dismiss, repeat copy refreshes, core `QuickChip`), OTP grouped highlight, clipboard pause banner, config export/import/reset CLI, settings typing switches, settings pages (Appearance/Typing/Keyboard), live preview, modified marker, search across pages, Reset to defaults and settings undo (Undo button + `kibo settings --undo`, core `SettingsHistory` stack of 20 in memory, merged snapshots, no-op skip, hidden window preserved), `kibo settings --page` and `--search` CLI options, Arabic frequency/n-gram data (`ar.freq`/`ar.ngram`, stock character names excluded, rebuilt by `scripts/build-ar-data.py`) powering Arabic next-word prediction and frequency-ranked nearby-key correction; usage- and frequency-ranked prefix completions from the English and Arabic frequency lists | Partial | Unit-tested (202 tests) and verified in Sway Phase A/E/F/G/H/I/J (PASS=418) and X11 (PASS=213) |
| Config | Rejected values reported: status-line warning and `KIBO config warnings=... fields=...` in the app, stderr warnings in the CLI; valid fields stay in use | Working | Unit-tested and verified (X11 suite starts with `translation.target=arabic`) |
| UI | Arabic and English interface strings | Working | Verified (simulated) |

## Verified environments

| Environment | Components | Classification |
|---|---|---|
| Sway headless | WSL2 Ubuntu 24.04, Sway 1.9, wlroots 0.17.1, GTK 4.14.5, xkbcommon 1.6.0, gtk4-layer-shell 1.3.0 built from source | Verified (simulated) |
| X11 | Xvfb 21.1.12 + Openbox 3.6.1, GTK 4.14.5, xdotool, xclip | Verified (simulated) |
| D-Bus | Private session with a mock `StatusNotifierWatcher` | Verified (simulated) |

## Not verified yet

- GNOME Wayland and KDE Wayland sessions (portal/libei injection is not implemented).
- Hyprland (input-source adapter not implemented; wlroots virtual-keyboard path is expected to work but untested).
- Physical Sway/KDE/GNOME desktops with real keyboards, real tray hosts and real touch screens: use [HARDWARE_CHECKLIST.md](HARDWARE_CHECKLIST.md) (headless WSL2 suites are not hardware verification).
- KBoard port: K4 gestures, K8 add-ons and K9 remaining work are not implemented; K5 still lacks emoji suggestions while typing and font glyph hiding; K6 lacks thumbnails, link cards and swipe delete; K3 still lacks JSON layouts, key bubble/ripple/long-press ring/correction flash, split keyboard, symbol/number/phone pages, swipe down to hide, RTL UI and screenshot comparison; K7 has no listed feature gaps but its switches, spins, Undo and Reset buttons are still not clicked by headless tests; the 20 s quick-chip expiry is unit-tested with a synthetic clock but no suite waits 20 s, `kibo clipboard pause` while the page is already open is reflected after the next page refresh, and the settings-window switches (including the punctuation switch), key-spacing spin, Undo and Reset buttons were not clicked in headless tests (settings undo and punctuation spacing were verified through `kibo set`); settings pages, search, live preview and the modified marker are verified through CLI options and logs in Sway Phase I, not by typing into the settings window. No KBoard source code was copied, only behavior and data with notices. License gate approved 2026-12-27 (GPL-3.0-only, ADR-0021).
- Qt and Chromium applications on Wayland.
- Real internet requests to MyMemory or a public LibreTranslate server (tests use a local mock server).
- Wayland before Kibo starts: clipboard items copied earlier are not visible; `ext-data-control` is not implemented.

## Known limitations

- **Translation**: only 16 languages, local script detection distinguishes Arabic from Latin only, no translation history, panel ignores late replies but does not kill the worker thread, no protection for sensitive fields, no rate-limit backoff.
- **Word suggestions**: completions come from the built-in lists in `data/en_words.txt` and `data/ar_words.txt`, the frequency lists (`en.freq`/`ar.freq`), learned usage words and the personal dictionary (not Hunspell; English and Arabic frequency/n-gram data also powers nearby-key correction and next-word prediction, with Hunspell still open); learned usage counts are stored in `usage.txt`; after the 5 s timeout suggestions stay off until the next separator so a word tail is never completed (`somethe`); there is no swipe typing, no grammar hints and no tashkeel help yet.
- **Injection**: a single background worker handles injections in click order, so clicks made while a long entry is being typed run after it. `hide` and `quit` cancel the running action and queued actions; on X11, key events already delivered to the X server before the cancel are still processed by the application, so a cancelled action can leave a short suffix in the field. X11 direct typing covers characters the active group produces as one Unicode code point (dead keys and ligatures use the remap fallback); Wayland text keys use a fixed key map and remap a spare key code for non-ASCII text.
- **Personal dictionary**: plain text file (not encrypted), maximum 5000 words, ASCII Latin or Arabic letters only, one script per word (no digits, punctuation or mixed Arabic+Latin), Latin words stored lowercase, Arabic diacritics and tatweel removed; a word must use one script (mixed Arabic+Latin is refused); no in-app editor (CLI only).
- **Control keys and modifiers**: key repeat applies to space, Backspace, Delete and the arrows only; Ctrl, Alt and Super sit in the space row and Esc in the navigation row on the letters page; two Shift taps lock Caps Lock only within 400 ms and a later second tap cancels Shift. Touch long-press, portal/libei, real GNOME/KDE sessions and multi-touch gestures are not verified yet.
- **Clipboard**: pinned items are always saved; unpinned items stay in memory for one hour by default (`kibo clipboard persist on` keeps them on disk without the one-hour limit, `persist off` removes them from disk). The store is encrypted with ChaCha20-Poly1305, but the key file `clipboard.key` (0600) sits next to `clipboard.json` (0600), so it protects copies of the data file without the key file, not a compromised user account. Export is plain JSON. Persistence is toggled only through the CLI (no settings-window switch). no read size limit and X11 `INCR` support; the clipboard page can pause, clear unpinned (two clicks), pin/unpin entries, search, export/import and open the manager window; the manager window edits items and merges memory-only items.
- **Window**: X11 depends on window manager support for `WM_HINTS.input` and `_NET_WM_STATE_ABOVE`; the first X11 map takes focus once and Kibo restores the previous window; window height follows rows on Wayland bottom anchoring.
- **Sway**: in a headless session without a physical keyboard, layout switching after the first text injection is not possible; the X11 suite covers layout switching after typing.
- **Tray**: tested with a mock watcher only; a missing host reports `tray=unavailable` without disabling the keyboard.
- **Packaging**: `.desktop` file, SVG icon, install script and release tarball share files are included, but there is no `.deb`, AppImage or Flatpak yet. `cargo-deny` is not configured.
- **CI**: unit tests and builds only; the Sway/X11/translation suites are local.
- **Digits rule**: applied to all existing text paths; future text paths (long-press alternates, clipboard edit and manual items, emoji/kaomoji text, the paste button, voice input) must call `latin_digits`.

## Next steps

The KBoard port plan (Phases K0–K9) is in [ROADMAP.md](ROADMAP.md); the license gate is approved (GPL-3.0-only, ADR-0021), K0 and K1 are complete, and K2/K3/K5/K6/K7 are partial as listed there (the K5 in-window emoji browser, K6 filter UI and K7 settings switches/reset were added). K4, K8 and K9 remain planned. The completion plan covers Phases 0–9. Phase 0 is complete; Phase 1 (focusable settings window and `keyboard.number_row`) waits for approval. [DECISIONS.md](DECISIONS.md) records the decisions behind the current scope and the superseded rules (ADR-0015 to ADR-0018).

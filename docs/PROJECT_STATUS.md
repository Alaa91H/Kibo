# Project Status

Last updated: 2026-12-26. Release: **0.2.0** (tag `v0.2.0`).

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
| Completion plan Phase 5 | Spelling and dictionaries: `data/` word-list files loaded at runtime with embedded fallback, Arabic spelling folds (`ى/ي`, `ة/ه`, hamza forms) with correct-spelling replacement, personal words ranked first, learned usage counts of accepted suggestions (`keyboard.learning`, owner-only usage file) ranking suggestions, 5 s stale-word timeout, optional autocorrect off by default from a curated typo table with case kept and one-step Backspace undo (`keyboard.autocorrect`), local profanity filter for suggestions and personal dictionary words | Partial (2026-12-27); Hunspell dictionaries, frequency lists and frequency ranking, cancel on active-window change, tashkeel help and grammar hints pending |
| Completion plan Phases 6–9 | Emoji data and kaomoji, translation extras, packaging and desktops, voice input | Planned; see [ROADMAP.md](ROADMAP.md) |
| M3c–M3d | Autocorrect, grammar/spell checking, profanity filter | Autocorrect (off by default) and profanity filter done (2026-12-27); grammar/spell checking planned (Phase 5) |
| Voice | Voice input | Planned (Phase 9) |

## Verification summary

All results are from WSL2 Ubuntu 24.04 on a Windows host (Sway 1.9 headless, wlroots 0.17.1, GTK 4.14.5, gtk4-layer-shell 1.3.0, Xvfb 21.1.12 + Openbox 3.6.1). No test has run yet on a physical Linux desktop session.

| Suite | Command | Result | Evidence |
|---|---|---|---|
| Formatting, Clippy, unit tests, debug build | `scripts/check-product.sh` | Pass; 149 unit tests (kibo-core 94, kibo-platform 39, kibo-app 16) | `target/test-logs/` after a local run; CI log on GitHub |
| Sway end-to-end | `scripts/test-m1-sway.sh` | PASS=274 FAIL=0, including Phases 1–4 (settings window and `kibo set`, number row, Fn page, modifiers/Caps Lock, long-press bubble, repeat, edit panel chords, paste with digit conversion and clipboard restore, clipboard manager window open/close) and Phase 5 partial (`انا` → `أنا`, `علي` → `على`, stale-word timeout, inactive slot after timeout, post-timeout focus, usage file 0600 with counts, learned reordering, `learning` toggle, learning-off no-read/no-write, autocorrect default off, `teh` → `the.`, undo and hide clearing the undo; dictionary CLI rejecting filtered English, Arabic and mixed-script words and a refused import) | `target/test-logs/sway/m1-sway.log` |
| X11 end-to-end | `scripts/test-m1-x11.sh` | PASS=209 FAIL=0, including Phases 1–4 on X11 (clipboard manager window open, visible by title, search filters to 1 match, row selection loads the editor, Save edit updates `clipboard.json` and the clipboard page, close returns focus to the field) and the Phase 0 checks (layout-aware typing, translation panel, 5000-character result with UI response and cancellation, config warning) | `target/test-logs/x11/m1-x11.log` |
| Translation CLI | `scripts/test-translate.sh` | PASS=28 FAIL=0, against a local mock server | `target/test-logs/translate/translate.log` |
| Phase 0 spikes | `scripts/check-spikes.sh` | Pass (fmt, Clippy, unit tests for all spike crates) | local run |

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
| Settings | Focusable settings window (`⚙`, `kibo settings`, `kibo settings --close`), `kibo set <key> <value>`, validated save keeping translation settings | Working | Verified (simulated) |
| Edit panel | Word jumps, arrows, Home/End, Select/All/Copy/Cut/Paste/Undo/Redo, Backspace/Delete/Up/Down, terminal mode Ctrl+Shift+C/X/V, paste digit conversion with clipboard restore, mode reset on leaving | Working | Verified (simulated) |
| Window | Wayland layer-shell (`top`, `keyboard_mode=none`), no focus steal | Working | Verified (simulated) |
| Window | X11 hints (`input=False`, above, utility, no decorations), first-map focus restore | Working | Verified (simulated) |
| Injection | Wayland `zwp_virtual_keyboard_v1` with persistent connection and text keymap | Working | Verified (simulated) |
| Injection | X11 XTest: direct key codes for characters the active XKB layout produces (key symbol map of the active group, legacy keysyms converted to Unicode), spare-keycode remap for other text | Working | Verified (simulated) |
| Injection | Background worker thread: key, control and text injection runs off the GTK main loop in click order; long clipboard entries and translation results do not freeze the window | Working | Verified (simulated) |
| Injection | Cancellation: `hide` and `quit` stop the running action between key events and drop actions queued before the cancel (`cancelled`); actions queued after the cancel run | Working | Verified (simulated: X11 and Sway hide during a 5000-character translation result) |
| Digits | Fixed digits rule: Kibo types and displays only `0123456789`; Arabic-Indic and Extended Arabic-Indic digits are converted by `kibo_core::digits::latin_digits` on keys, labels, suggestions, panel, translation, clipboard save/paste and dictionary input; UI strings contain no forbidden digit | Working | Unit-tested (all 20 digits, idempotence, each path, AR/EN strings) |
| Injection | Control keys Tab, Left, Right, Delete, Up, Down, Home, End, PageUp, PageDown, Backspace, Enter | Working | Verified (simulated) |
| Pages | `123` numbers and symbols, 32 emoji picker | Working | Verified (simulated) |
| Clipboard | Persistent history (JSON store 0600, pins, pause, search, export/import, `kibo clipboard` CLI), watched without focus, multi-line typing, no read size limit, X11 `INCR` reassembly, page Pause/Resume, Clear unpinned with confirm, hold-entry Pin/Unpin and Delete, optional expiry in days, focusable clipboard manager window (search, edit, add pinned, pin/unpin, delete, clear unpinned; `kibo clipboard-window [--close]`); no multi-select delete, on-demand loading, long paste via clipboard with restore or pause switch/privacy hint inside the manager window | Partial | Unit-tested (store) and verified (simulated page controls and manager search/edit in Sway and X11, 2500-char and 1.2 MB INCR copies in X11) |
| Clipboard | Password-manager offers (`x-kde-passwordManagerHint`) skipped on Wayland MIME lists and on X11 `TARGETS`; text fetched while a newer selection arrives is refetched | Working | Unit-tested and verified (simulated X11 helper owner; Wayland MIME filter unit-tested only) |
| Translation | `kibo translate` CLI: MyMemory and custom LibreTranslate server | Working | Verified (simulated, mock server) |
| Translation | In-window panel: buffer, target picker (16 languages), manual source picker with Auto (local detection), swap, cancellation on edit/source/target change/swap, late-reply discard | Working | Verified (simulated, mock server) |
| Translation | Consent gate, URL validation, 8 s timeout, 256 KiB reply cap, no redirects, response cleaning | Working | Unit-tested and CLI-tested |
| Translation | Language search/favorites, preview/undo, window identity check, 429 backoff, cache, worker cancellation on close, additional providers | Not implemented | — |
| Writing aid | Word-completion bar: 305 English + 280 Arabic words from `data/` files (runtime load, embedded fallback, installed by `scripts/install.sh`), prefix ≥ 2, max 3 suggestions, personal words first, then usage count, shortest, alphabetical, case-aware suffix, Arabic hamza/`ى`/`ة` folding with replacement acceptance, 5 s stale-word timeout, `keyboard.suggestions` toggle, optional learned usage counts of accepted words (`keyboard.learning`, 0600 file), `learning` settings switch, optional autocorrect off by default with one-step Backspace undo (`keyboard.autocorrect`), profanity filter for suggestions and personal dictionary words | Working | Unit-tested and verified (simulated Sway, including `انا` → `أنا`, `علي` → `على`, timeout, usage file, learned ranking, autocorrect `teh` → `the` with undo and default off); install script checked in WSL |
| Writing aid | Personal dictionary: local file, `kibo dictionary` CLI (list/add/remove/import/export/reset/path), validation and normalization, merged into suggestions | Working | Unit-tested and verified (simulated CLI + Sway suggestion) |
| Writing aid | Grammar/spell checking, tashkeel help, grammar hints | Not implemented | — |
| Voice input | Voice dictation | Not implemented | — |
| Tray | StatusNotifierItem icon (22×22 ARGB) | Working | Verified (simulated, mock watcher) |
| CLI | `show`, `hide`, `toggle`, `quit`, `doctor [--json]`, `translate`, `dictionary`, `--test-io` harness | Working | Verified (simulated) |
| Packaging | `.desktop` entry, scalable SVG icon, `scripts/install.sh`, release tarball share files | Working | Install script and file validation tested locally; tarball built by CI |
| Config | Load (lenient per field), validate, defaults, atomic save, unknown top-level fields kept, corrupt file not overwritten | Working | Unit-tested and end-to-end |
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
- Physical Sway/KDE/GNOME desktops with real keyboards, real tray hosts and real touch screens.
- Qt and Chromium applications on Wayland.
- Real internet requests to MyMemory or a public LibreTranslate server (tests use a local mock server).
- Wayland before Kibo starts: clipboard items copied earlier are not visible; `ext-data-control` is not implemented.

## Known limitations

- **Translation**: only 16 languages, local script detection distinguishes Arabic from Latin only, no translation history, panel ignores late replies but does not kill the worker thread, no protection for sensitive fields, no rate-limit backoff.
- **Word suggestions**: completions come only from small built-in lists in `data/en_words.txt` and `data/ar_words.txt` plus the personal dictionary (not Hunspell, no frequency lists); learned usage counts only count accepted suggestions (never typed text), and ranking uses them only while `keyboard.learning` is on (verified in a Sway instance with learning off: counts are ignored and nothing is written); usage counts are not updated when injection fails, a damaged or oversized usage file is left unchanged, and there is no CLI yet to view or clear the usage file; the new settings switch was not clicked in the UI (the setting was checked through `kibo set`); runtime loading is unit-tested (regular files only, at most 1 MiB, 1–5000 words of 2–40 letters; a file with one valid word replaces the built-in list) and the install script copies the files, but no end-to-end run used a replaced `$KIBO_DATA_DIR` file; tracked word comes from Kibo key presses only, so text pasted or translated ends the word, and it expires after 5 s without typing; injection-failure logging path has no end-to-end test (the failure path cannot be disabled easily in the harness); replacement acceptance is tested for `ان` → `أنا`, `انَ` → `أنا` (fatha erased too), `انا` → `أنا` and `علي` → `على`; `اخر` → `آخر` and `ة/ه` folding (`مدرسه` → `مدرسة`) are unit-tested only. Autocorrect only changes words in a small curated typo table (16 English, 15 Arabic entries), not arbitrary misspellings; Arabic autocorrect, case-preserving fixes above lowercase and the 5-second undo timeout are unit-tested only (Sway checks English `teh` → `the`, its undo, default off and hide clearing the undo), and the new settings switch was not clicked in the UI (checked through `kibo set`). Typing the same separator again after an undo corrects the word again. Profanity filter is a small illustrative stem list in source (19 English, 10 Arabic stems plus short suffixes); it hides filtered suggestions and refuses `kibo dictionary add/import` (mixed Arabic+Latin words are refused by normalization), but there is no toggle, words already stored before the filter are kept and only hidden from suggestions, compounds and forms outside the list are not covered, and the suggestion-hiding path is unit-tested only (Sway checks the CLI refusals). Tashkeel help and grammar hints are not built.
- **Injection**: a single background worker handles injections in click order, so clicks made while a long entry is being typed run after it. `hide` and `quit` cancel the running action and queued actions; on X11, key events already delivered to the X server before the cancel are still processed by the application, so a cancelled action can leave a short suffix in the field. X11 direct typing covers characters the active group produces as one Unicode code point (dead keys and ligatures use the remap fallback); Wayland text keys use a fixed key map and remap a spare key code for non-ASCII text.
- **Personal dictionary**: plain text file (not encrypted), maximum 5000 words, ASCII Latin or Arabic letters only, one script per word (no digits, punctuation or mixed Arabic+Latin), Latin words stored lowercase, Arabic diacritics and tatweel removed; a word must use one script (mixed Arabic+Latin is refused); no in-app editor (CLI only).
- **Control keys and modifiers**: key repeat applies to space, Backspace, Delete and the arrows only; the control and modifier rows appear on the letters page. Touch long-press, portal/libei, real GNOME/KDE sessions and physical hardware are not verified.
- **Clipboard**: history is persistent (`$XDG_DATA_HOME/kibo/clipboard.json`, 0600) with no read size limit and X11 `INCR` support; the clipboard page can pause, clear unpinned (two clicks), pin/unpin and delete entries, and open the focusable manager window (search, edit, add pinned, pin/unpin, delete, clear unpinned; it shows up to 200 rows, has no pause switch inside and no multi-select delete; long paste via the clipboard with restore is not built); export/import stay in `kibo clipboard`; optional expiry removes old unpinned items; no direct paste, images or files; only the KDE password-manager hint is honored (other password managers are not detected), and the X11 hint is read from the `TARGETS` reply (700 ms timeout) with the text read if the owner does not answer. Entries are stored with Latin digits.
- **Window**: X11 depends on window manager support for `WM_HINTS.input` and `_NET_WM_STATE_ABOVE`; the first X11 map takes focus once and Kibo restores the previous window; window height follows rows on Wayland bottom anchoring.
- **Sway**: in a headless session without a physical keyboard, layout switching after the first text injection is not possible; the X11 suite covers layout switching after typing.
- **Tray**: tested with a mock watcher only; a missing host reports `tray=unavailable` without disabling the keyboard.
- **Packaging**: `.desktop` file, SVG icon, install script and release tarball share files are included, but there is no `.deb`, AppImage or Flatpak yet. `cargo-deny` is not configured.
- **CI**: unit tests and builds only; the Sway/X11/translation suites are local.
- **Digits rule**: applied to all existing text paths; future text paths (long-press alternates, clipboard edit and manual items, emoji/kaomoji text, the paste button, voice input) must call `latin_digits`.

## Next steps

The completion plan in [ROADMAP.md](ROADMAP.md) covers Phases 0–9. Phase 0 is complete; Phase 1 (focusable settings window and `keyboard.number_row`) waits for approval. [DECISIONS.md](DECISIONS.md) records the decisions behind the current scope and the superseded rules (ADR-0015 to ADR-0018).

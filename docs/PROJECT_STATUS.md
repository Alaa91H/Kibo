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
| Completion plan Phases 1–9 | Settings window and number row, long-press and modifiers, text-editing panel, persistent clipboard history, Hunspell dictionaries, emoji data and kaomoji, translation extras, packaging and desktops, voice input | Planned; see [ROADMAP.md](ROADMAP.md). Phase 1 waits for approval |
| M3c–M3d | Autocorrect, grammar/spell checking, profanity filter | Planned (Phase 5) |
| Voice | Voice input | Planned (Phase 9) |

## Verification summary

All results are from WSL2 Ubuntu 24.04 on a Windows host (Sway 1.9 headless, wlroots 0.17.1, GTK 4.14.5, gtk4-layer-shell 1.3.0, Xvfb 21.1.12 + Openbox 3.6.1). No test has run yet on a physical Linux desktop session.

| Suite | Command | Result | Evidence |
|---|---|---|---|
| Formatting, Clippy, unit tests, debug build | `scripts/check-product.sh` | Pass; 105 unit tests (kibo-core 56, kibo-platform 37, kibo-app 12) | `target/test-logs/` after a local run; CI log on GitHub |
| Sway end-to-end | `scripts/test-m1-sway.sh` | PASS=162 FAIL=0, including Wayland cancellation of a 5000-character translation result with `kibo hide` (recorded run: field settled at 26 chars, start 14) | `target/test-logs/sway/m1-sway.log` |
| X11 end-to-end | `scripts/test-m1-x11.sh` | PASS=116 FAIL=0, no process aborts; 300-character Arabic entry typed in about 0.3 s; 5000-character translation result: a page click was answered in 373 ms while the text was still arriving (recorded run), and `kibo hide` cancelled a second 5000-character insertion (field stopped at 4417 of 5001 chars); seeded config with `translation.target=arabic` reported `warnings=1 fields=translation.target` and kept provider settings | `target/test-logs/x11/m1-x11.log` |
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
| Keyboard | Key repeat | Not implemented | — |
| Window | Wayland layer-shell (`top`, `keyboard_mode=none`), no focus steal | Working | Verified (simulated) |
| Window | X11 hints (`input=False`, above, utility, no decorations), first-map focus restore | Working | Verified (simulated) |
| Injection | Wayland `zwp_virtual_keyboard_v1` with persistent connection and text keymap | Working | Verified (simulated) |
| Injection | X11 XTest: direct key codes for characters the active XKB layout produces (key symbol map of the active group, legacy keysyms converted to Unicode), spare-keycode remap for other text | Working | Verified (simulated) |
| Injection | Background worker thread: key, control and text injection runs off the GTK main loop in click order; long clipboard entries and translation results do not freeze the window | Working | Verified (simulated) |
| Injection | Cancellation: `hide` and `quit` stop the running action between key events and drop actions queued before the cancel (`cancelled`); actions queued after the cancel run | Working | Verified (simulated: X11 and Sway hide during a 5000-character translation result) |
| Digits | Fixed digits rule: Kibo types and displays only `0123456789`; Arabic-Indic and Extended Arabic-Indic digits are converted by `kibo_core::digits::latin_digits` on keys, labels, suggestions, panel, translation, clipboard save/paste and dictionary input; UI strings contain no forbidden digit | Working | Unit-tested (all 20 digits, idempotence, each path, AR/EN strings) |
| Injection | Control keys Tab, Left, Right, Delete, Up, Down, Home, End, PageUp, PageDown, Backspace, Enter | Working | Verified (simulated) |
| Pages | `123` numbers and symbols, 32 emoji picker | Working | Verified (simulated) |
| Clipboard | History of last 8 text items, watched without focus, multi-line typing, 2000-character limit, X11 `INCR` refusal | Working | Verified (simulated) |
| Clipboard | Password-manager offers (`x-kde-passwordManagerHint`) skipped on Wayland MIME lists and on X11 `TARGETS`; text fetched while a newer selection arrives is refetched | Working | Unit-tested and verified (simulated X11 helper owner; Wayland MIME filter unit-tested only) |
| Translation | `kibo translate` CLI: MyMemory and custom LibreTranslate server | Working | Verified (simulated, mock server) |
| Translation | In-window panel: buffer, target picker (16 languages), manual source picker with Auto (local detection), swap, cancellation on edit/source/target change/swap, late-reply discard | Working | Verified (simulated, mock server) |
| Translation | Consent gate, URL validation, 8 s timeout, 256 KiB reply cap, no redirects, response cleaning | Working | Unit-tested and CLI-tested |
| Translation | Language search/favorites, preview/undo, window identity check, 429 backoff, cache, worker cancellation on close, additional providers | Not implemented | — |
| Writing aid | Word-completion bar: 305 English + 280 Arabic words, prefix ≥ 2, max 3 suggestions, shortest first then alphabetical, case-aware suffix, Arabic hamza folding and replacement acceptance, `keyboard.suggestions` toggle | Working | Verified (simulated) |
| Writing aid | Personal dictionary: local file, `kibo dictionary` CLI (list/add/remove/import/export/reset/path), validation and normalization, merged into suggestions | Working | Unit-tested and verified (simulated CLI + Sway suggestion) |
| Writing aid | Autocorrect, grammar/spell checking, profanity filter | Not implemented | — |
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
- **Word suggestions**: completions come only from small built-in lists plus the personal dictionary (not Hunspell); tracked word comes from Kibo key presses only, so text pasted or translated ends the word; injection-failure logging path and extending an accepted word have no end-to-end test (the failure path cannot be disabled easily in the harness); hamza replacement is tested for `ان` → `أنا` and `انَ` → `أنا` (fatha erased too), other hamza words follow the same rule.
- **Injection**: a single background worker handles injections in click order, so clicks made while a long entry is being typed run after it. `hide` and `quit` cancel the running action and queued actions; on X11, key events already delivered to the X server before the cancel are still processed by the application, so a cancelled action can leave a short suffix in the field. X11 direct typing covers characters the active group produces as one Unicode code point (dead keys and ligatures use the remap fallback); Wayland text keys use a fixed key map and remap a spare key code for non-ASCII text.
- **Personal dictionary**: plain text file (not encrypted), maximum 5000 words, ASCII Latin or Arabic letters only (no digits or punctuation), Latin words stored lowercase, Arabic diacritics and tatweel removed; no in-app editor (CLI only).
- **Control keys**: key repeat is missing; the control row appears on the letters page only.
- **Clipboard**: history is in memory only (lost on exit) until completion-plan Phase 4; text longer than 2000 characters and X11 `INCR` transfers are refused; no direct paste, images or files; only the KDE password-manager hint is honored (other password managers are not detected), and the X11 hint is read from the `TARGETS` reply (700 ms timeout) with the text read if the owner does not answer. Entries are stored with Latin digits.
- **Window**: X11 depends on window manager support for `WM_HINTS.input` and `_NET_WM_STATE_ABOVE`; the first X11 map takes focus once and Kibo restores the previous window; window height follows rows on Wayland bottom anchoring.
- **Sway**: in a headless session without a physical keyboard, layout switching after the first text injection is not possible; the X11 suite covers layout switching after typing.
- **Tray**: tested with a mock watcher only; a missing host reports `tray=unavailable` without disabling the keyboard.
- **Packaging**: `.desktop` file, SVG icon, install script and release tarball share files are included, but there is no `.deb`, AppImage or Flatpak yet. `cargo-deny` is not configured.
- **CI**: unit tests and builds only; the Sway/X11/translation suites are local.
- **Digits rule**: applied to all existing text paths; future text paths (long-press alternates, clipboard edit and manual items, emoji/kaomoji text, the paste button, voice input) must call `latin_digits`.

## Next steps

The completion plan in [ROADMAP.md](ROADMAP.md) covers Phases 0–9. Phase 0 is complete; Phase 1 (focusable settings window and `keyboard.number_row`) waits for approval. [DECISIONS.md](DECISIONS.md) records the decisions behind the current scope and the superseded rules (ADR-0015 to ADR-0018).

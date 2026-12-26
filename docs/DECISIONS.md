# Design Decisions

This file records the design decisions behind Kibo. Records use identifiers `ADR-0001` to `ADR-0010`; earlier milestones tracked them as separate files and they are consolidated here.

| ID | Decision | Status |
|---|---|---|
| ADR-0001 | Key injection paths and backend selection | Accepted |
| ADR-0002 | UI toolkit: GTK4 with gtk4-layer-shell and x11rb hints | Accepted |
| ADR-0003 | License: GPL-3.0-or-later | Accepted |
| ADR-0004 | Product architecture and M1 scope | Accepted |
| ADR-0005 | Pages, emoji picker and clipboard history | Accepted |
| ADR-0006 | Control keys: Tab, Left, Right, Delete; navigation cluster | Accepted (extended in 0.2.0) |
| ADR-0007 | Translation engine and `kibo translate` CLI | Accepted (extended by ADR-0008) |
| ADR-0008 | In-window translation panel; free online services only | Accepted (source picker added in 0.2.0) |
| ADR-0009 | Writing aid: local word-completion suggestions | Accepted |
| ADR-0010 | Personal dictionary storage, CLI and suggestion merging | Accepted |

## ADR-0001 — Key injection paths and backend selection

**Context.** Kibo must type into the focused application without taking focus away, on Wayland (wlroots) and X11. Phase 0 spikes showed that raw injection of Arabic layout keysyms delivers presentation forms (`U+FEFB`) instead of logical characters, and that creating a new virtual-keyboard object per keystroke swaps seat capabilities and breaks focus.

**Decision.**
- Select the backend at runtime from capabilities, not from the desktop name. XWayland is not treated as an X11 session; the session type is read first.
- Wayland with `zwp_virtual_keyboard_manager_v1`: supported through `zwp_virtual_keyboard_v1`. Wayland with only the RemoteDesktop portal: `partial` until a portal/libei path is implemented. Wayland with neither: `unsupported` with a reason.
- X11 session: XTest.
- Use one persistent virtual-keyboard connection with a single uploaded keymap, then send key presses.
- Separate text from key events. Keys that produce more than one character or a non-direct character go through keysym-to-text resolution first (`UFEFB` becomes `U+0644 U+0627`). Characters outside the active layout use a temporary text keymap: up to 100 distinct characters on Wayland; one spare keycode (248) remapped per character on X11.
- Hard limits: no `uinput`, `ydotool`, root or udev rules. Unverified paths report `partial` or `unsupported` with a reason.

**Consequences.** Injection works without privileges on Sway and X11. GNOME and KDE Wayland remain `partial`; the portal path is future work. Arabic lam-alef and diacritics are delivered as logical Unicode text.

## ADR-0002 — UI toolkit: GTK4

**Context.** Kibo needs a floating window that stays above others without taking keyboard focus, full Arabic RTL rendering, accessibility, and integration with wlroots layer-shell and X11 window managers. GTK4 and libadwaita are available in target distributions.

**Decision.**
- Use GTK4 (4.14 on Ubuntu 24.04), `gtk4-layer-shell` 1.3.0 for wlroots, and `gdk4-x11` with `x11rb` for X11 window properties. libadwaita was evaluated; the product UI uses plain GTK4 with custom CSS.
- Wayland: layer `top` (not `overlay`), `keyboard_mode=none`, `exclusive_zone=0`, anchors `left+bottom`, movement by changing margins, drag through a dedicated handle. Missing `zwlr_layer_shell_v1` means `unsupported` with a reason.
- X11: after map, set `WM_HINTS.input=False`, remove `WM_TAKE_FOCUS` from `WM_PROTOCOLS`, set `_NET_WM_WINDOW_TYPE_UTILITY`, `_NET_WM_STATE_ABOVE`, `SKIP_TASKBAR`, `SKIP_PAGER` and undecorated `_MOTIF_WM_HINTS`; re-apply hints after 300 ms; position with `ConfigureWindow`; restore the previously focused window after the first map.
- `gtk4-layer-shell` is not packaged on Ubuntu 24.04; build it from source (version 1.3.0) with meson and install under `/usr/local`.
- GNOME Wayland has no layer-shell. GNOME is reported as `partial`/unverified for now instead of adding a Shell extension.

**Consequences.** X11 no-focus behaviour depends on window manager support for these hints. First map on X11 takes focus once and is corrected immediately.

## ADR-0003 — License: GPL-3.0-or-later

**Context.** Kibo is a desktop application, not a linked library. The license was not fixed upfront.

**Decision.** Use GPL-3.0-or-later in the workspace and crate manifests and include the official GPL-3.0 text in `LICENSE`. Main dependencies (GTK4, wlroots protocols, xkbcommon, x11rb, zbus, ksni, clap, serde, anyhow, ureq) are MIT, Apache-2.0 or LGPL-2.1-or-later and compatible with GPL-3.0-or-later.

**Consequences.** Redistributions and derivatives must remain free software under the same license. `cargo-deny` is not configured yet.

## ADR-0004 — Product architecture and M1 scope

**Context.** The project needed a working product core after Phase 0. The written specification ended at the voice-input items (VO-08), so M1 scope had to be fixed explicitly.

**Decision.**
- Workspace with `kibo-core` (pure logic), `kibo-platform` (Linux integration) and `kibo-app` (binary `kibo`); `spikes/` stays a separate workspace.
- M1 covers: GTK4 window built from the active XKB layout, Shift latch, Backspace/Enter as key events, language button switching the system layout, drag handle, hide/show preserving position and focus, single instance over D-Bus actions, `doctor [--json]`, tray icon, config file, Arabic/English strings, hidden `--test-io` harness.
- `doctor` reports every feature honestly as `supported`, `partial` or `unsupported` with a reason; unimplemented features are marked unsupported instead of pretending to work.
- Adopt Go for M1, GPL-3.0-or-later (ADR-0003), GTK4 (ADR-0002) and GNOME as partial.

**Consequences.** The product is split so pure logic is unit-testable without a display, and platform code is isolated behind small interfaces.

## ADR-0005 — Pages, emoji picker and clipboard history

**Context.** M2a adds pages beyond the letters layout: numbers and symbols, an emoji picker and clipboard history, while keeping the no-focus, no-root constraints.

**Decision.**
- Keep page data static in `kibo-core`: 3×10 ASCII numbers/symbols and 32 emoji in 4×8.
- Clipboard history keeps the last 8 text items, newest first, without duplicates, in memory only.
- Watch the clipboard without focus: `wlr-data-control` on Wayland and XFixes on X11. Backend selection is one shared rule used by both the app and `doctor`.
- Reject text longer than 2000 characters with a message. On Wayland read at most 8001 bytes before the size check and ignore primary selection. On X11 detect `INCR` from the retrieved property type and reject it with an explicit error; keep selection events that arrive during a fetch and fetch them afterwards.
- Clicking a history item types its text: multi-line text sends Enter between lines and converts tabs to spaces. No direct paste, images or files.
- Keep a minimum window width across pages so emoji and clipboard pages do not shrink; window height follows the rows.

**Consequences.** Clipboard handling stays private and bounded. Large X11 transfers and content copied before Kibo starts on Wayland are not available.

## ADR-0006 — Control keys

**Context.** M2b adds editing keys beyond Backspace and Enter.

**Decision.**
- `ControlKey` covers Tab (15), Left (105), Right (106), Delete (111) plus Backspace (14) and Enter (28) with one shared name used in logs.
- Add a fourth row to the letters page only with Tab, Left, Right and Delete glyphs.
- Send control keys as real key events through the fixed `us` keymap on Wayland and XTest on X11, so they work while focus stays in the application.
- Extended in 0.2.0: `ControlKey` adds Home (102), Up (103), PageUp (104), End (107), Down (108) and PageDown (109); the fourth row shows `↑`, `↓`, `Home`, `End`, `PgUp` and `PgDn` next to Tab, Left, Right and Delete.
- Key repeat is still deferred.

**Consequences.** Editing and navigation work in applications that accept standard key events. The control row is not shown on other pages; on single-line GTK entries, Up/Down may move widget focus by toolkit design.

## ADR-0007 — Translation engine and `kibo translate` CLI

**Context.** Translation was planned around server providers and an optional local engine. Network use must be explicit and replies are untrusted.

**Decision.**
- Support server providers without API keys: LibreTranslate (custom server URL, POST JSON) and MyMemory (GET, input split into chunks of at most 450 bytes).
- Require HTTPS for remote endpoints; allow HTTP only for localhost. Disable HTTP redirects, use an 8-second timeout and cap replies at 256 KiB.
- Require explicit network consent: `--allow-network` for one call or `translation.network_consent=true` in the config.
- Support 16 languages with Arabic and English names. Detect only Arabic versus Latin script locally; any other source needs `--from`.
- Sanitise input and output: newlines become spaces, control characters are removed, whitespace is collapsed, output is capped at 5000 characters. Treat replies as untrusted data.
- Provide a `TranslationProvider` trait, a unified `run()` path, config validation, JSON output and an honest `partial` doctor line.
- Do not store translation history.

**Consequences.** The CLI works offline in tests against a mock server and does not require API keys. The local engine mentioned in earlier drafts is superseded by ADR-0008.

## ADR-0008 — In-window translation panel; free online services only

**Context.** The user explicitly asked for no local translation engine: only free online services. Translation also needed to be usable from the keyboard window without switching applications.

**Decision.**
- Remove local translation engines and model downloads from the plan permanently.
- Default provider is MyMemory, with explicit consent still required. `"provider": null` disables translation with a clear message. LibreTranslate remains available through a user-configured server URL.
- Add a translation panel opened by the `🌐` button: source and target language buttons, editable buffer, Translate and Close buttons. While open, key clicks edit the panel buffer.
- Enter sends the text on a worker thread; the cleaned result is typed into the focused application without pressing Enter and without touching the clipboard.
- Add a target-language picker page (16 languages) reached from the target button; persist the choice in `config.json` atomically, preserving unknown top-level fields and refusing to overwrite a corrupt file.
- Extended in 0.2.0: add a source button (`Auto →` or `XX →`) that opens the same language page in source mode, with an extra `Auto` key for local detection. Picking a language or `Auto` persists `translation.source` in `config.json` and returns to the letters page.
- Add a swap button that switches translation direction, clears the buffer and cancels a running request; fail with a clear message when the source is unknown.
- Cancel in-flight requests when the buffer is edited, the source or target changes, or the direction is swapped; discard late replies after the panel closes. Closing the panel on the language page returns to the letters page.

**Consequences.** Translation quality and availability depend on free external services. Not yet included: language search/favorites, preview/undo, window identity check, a first-use consent screen, 429 backoff, cache, killing the worker thread on close, protection for sensitive fields, extra providers.

## ADR-0009 — Writing aid: local word-completion suggestions

**Context.** Kibo is an external keyboard: it does not read the focused field or access its text through assistive technology. Writing aid (WA-01 to WA-08) starts with a local, optional, non-blocking feature that is fully testable.

**Decision.**
- Embed compact word lists in `kibo-core::suggest`: 305 English words and 280 Arabic words, sorted and unique, checked by a unit test. No network, no keystroke log, no field reading.
- `suggestions_for(prefix, max)`: prefix of at least 2 characters, at most 3 suggestions; Latin matched case-insensitively and returned lowercase; Arabic matched exactly after ignoring harakat and tatweel; longest first, then alphabetical; exact-equal words are not suggested.
- `WordTracker` follows the word typed through Kibo key presses. Letters extend it; Backspace deletes; space, punctuation, emoji, control keys, page changes, layout changes and translation panel activity end it. Arabic diacritics are ignored for matching but kept in the raw text so Backspace over a diacritic removes only the mark. Cap: 40 characters.
- `completion_suffix(typed, suggestion)` returns the missing letters; the suffix is uppercase only when all letters of the typed prefix are uppercase (`HEL` → `HELLO`, `Hel` → `Hello`, `hEL` → `hELlo`).
- `WordTracker::accept_suggestion` appends the suffix to the tracked word and the raw text together, keeping diacritics in sync with the field.
- The app shows a fixed three-slot bar above the keys on the letters page when the translation panel is closed. Empty slots stay in place and are insensitive, so the window height never changes. Accepting types only the missing letters through the normal injection path and logs `KIBO suggest accept word=... chars=... inserted=...`.
- `keyboard.suggestions` (default `true`) shows or hides the bar. Switching the layout ends the tracked word so a stale suggestion is never injected into the new language.
- `doctor` reports `writing aid` as `partial`; `voice input` remains `unsupported`.

**Consequences.** Suggestions cover only words in the built-in lists plus the personal dictionary added in ADR-0010. Autocorrect, grammar checking and spell checking are not included. The injection-failure path and extending an accepted word are covered by unit tests, not by an end-to-end test.

## ADR-0010 — Personal dictionary (WA-08)

**Context.** WA-08 asks for a personal dictionary learned from explicit user actions only, without reading the target field or logging typed text. The suggestion bar already matches prefixes against local word lists; users need their own names and terms without waiting for a release.

**Decision.**
- Store the dictionary as plain UTF-8 text, one word per line, sorted and unique, at `$XDG_DATA_HOME/kibo/dictionary.txt` (default `~/.local/share/kibo/dictionary.txt`). Saves are atomic (temporary file then rename) and the file is created with owner-only permissions (0600) on Unix. Maximum 5000 words.
- Manage it exclusively through explicit CLI commands: `kibo dictionary list|add|remove|import|export|reset|path`. The app only reads the file; nothing is learned from typed text and there is no in-app editor yet.
- Validation and normalization in `kibo-core::dictionary`: ASCII Latin (`a-z`, `A-Z`) or Arabic letters only, 2–40 characters. Latin letters are stored lowercase; Arabic diacritics and tatweel are removed so matching stays consistent with `WordTracker`. Blank lines and `#` comments are ignored. An invalid line rejects the whole file with its line number, and imports validate everything (including the 5000-word limit) before changing anything.
- Merge personal words into suggestions through `suggestions_with(prefix, max, extra)` (used by `WordTracker::suggestions_with`) under the same prefix, ordering and de-duplication rules as built-in words. `suggestions_for` keeps the built-in-only behaviour.
- The app re-reads the dictionary on each suggestion refresh so CLI changes apply without restarting the app.

**Consequences.** Personal words work offline and are easy to back up or script. The file is not encrypted, Latin casing is normalized to lowercase, Arabic diacritics are dropped, words with digits or punctuation are rejected so every stored word stays reachable by the suggestion matcher, and adding words needs the CLI or a text editor.

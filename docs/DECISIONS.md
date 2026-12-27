# Design Decisions

This file records the design decisions behind Kibo. Records use identifiers `ADR-0001` to `ADR-0018`; earlier milestones tracked them as separate files and they are consolidated here. ADR-0015 to ADR-0018 come from the completion plan (`docs/ROADMAP.md`) and supersede parts of ADR-0005, ADR-0006 and ADR-0009.

| ID | Decision | Status |
|---|---|---|
| ADR-0001 | Key injection paths and backend selection | Accepted |
| ADR-0002 | UI toolkit: GTK4 with gtk4-layer-shell and x11rb hints | Accepted |
| ADR-0003 | License: GPL-3.0-or-later | Accepted |
| ADR-0004 | Product architecture and M1 scope | Accepted |
| ADR-0005 | Pages, emoji picker and clipboard history | Superseded by ADR-0016 for clipboard history (pages and password-hint rules stay) |
| ADR-0006 | Control keys: Tab, Left, Right, Delete; navigation cluster | Superseded by ADR-0017 (extended in 0.2.0) |
| ADR-0007 | Translation engine and `kibo translate` CLI | Accepted (extended by ADR-0008) |
| ADR-0008 | In-window translation panel; free online services only | Accepted (source picker added in 0.2.0) |
| ADR-0009 | Writing aid: local word-completion suggestions | Superseded by ADR-0018 (extended by ADR-0013) |
| ADR-0010 | Personal dictionary storage, CLI and suggestion merging | Accepted (extended by ADR-0018) |
| ADR-0011 | Background injection worker, direct XTest layout typing and Shift in the panel | Accepted (extended in Phase 0: cancellation on hide/quit) |
| ADR-0012 | Lenient per-field config loading | Accepted (extended in Phase 0: visible warnings for rejected values) |
| ADR-0013 | Suggestion order, Arabic hamza folding and replacement acceptance | Accepted (supersedes parts of ADR-0009) |
| ADR-0014 | Skip clipboard offers marked as passwords | Accepted |
| ADR-0015 | Fixed digits rule: Kibo types and displays Latin digits only | Accepted |
| ADR-0016 | Persistent clipboard history on disk and revised privacy rule | Accepted (supersedes clipboard parts of ADR-0005) |
| ADR-0017 | Long-press alternates, extended key set, modifiers and key repeat | Accepted (supersedes ADR-0006) |
| ADR-0018 | Data-file dictionaries, emoji data and learned frequency | Accepted (supersedes ADR-0009 and the constant-array rule) |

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

**Status.** The clipboard parts (memory-only 8 items, 2000-character limit, X11 `INCR` refused) are superseded by ADR-0016. Pages, the shared watcher backend rule and the password-hint rule stay in force.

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

**Status.** Superseded by ADR-0017 from the completion plan Phase 2 (extended key set, one-shot and locked modifiers, key repeat for selected keys). The existing control keys and their codes stay.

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

**Status.** Superseded by ADR-0018 from the completion plan Phase 5 (dictionary data files, frequency ranking, optional learning that stores words and counts only). The local-only privacy rule and the `WordTracker` design stay.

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

## ADR-0011 — Background injection worker, direct XTest layout typing and Shift in the panel

**Context.** Long text blocked the GTK main loop: the injection call ran inside the click handler, so a 199-character clipboard entry took about 25 seconds and a 2000-character paste several minutes, during which the window froze. The X11 backend commented that layout characters are typed directly, but the code remapped a spare key code for every character. Separately, Shift clicks were sent to the translation panel like text, so Shift did not work while the panel was open.

**Decision.**
- Run all injection on one worker thread (`InjectHandle::spawn`) that connects and owns the backend. The GTK side queues `InjectAction` values (`TypeText`, `TapControl`, `Replace { backspaces, text }`) with an id and receives one `InjectDone` per action in order through a 5 ms main-loop poller. Suggestion completions and the word tracker update at click time; errors still roll back the tracked word and set the status message.
- `Injector::type_block` normalizes CRLF/CR line endings, turns tabs into spaces and sends Enter between lines; control characters are never sent as text.
- On X11, enable the XKB extension on the XTest connection, read the active group and group count (`XkbGetState`, `XkbGetControls`) and the key symbol map (`XkbGetMap`). For each key, the level 0 and level 1 keysyms of the active group are taken from its `width`-wide group section and converted to the Unicode code points they produce with xkbcommon (Arabic layouts use legacy `0x05d0..` keysyms, not Unicode values). Characters found in the map are queued as XTest key events, with Shift_L around level-1 characters, and flushed every 32 key taps (originally one sync per run; extended in the completion plan Phase 0 so text arrives while it is typed and a cancel takes effect quickly). Characters the layout does not produce as a single character (other scripts, dead keys, ligatures) fall back to the spare-key-code Unicode remap (10 ms around each change, mapping always restored). When XKB is unavailable, the single-group core keyboard mapping is used. The Wayland text delay is 1 ms.
- The key rows handle a Shift click before the translator: they toggle the latch, log it and rebuild the rows. The panel ignores Shift as text and consumes the latch on its next non-Shift key, then requests a rebuild.

**Consequences.** Long clipboard entries and translation results no longer block the window; clicks made during typing wait in the queue behind the current action. X11 typing corrects characters pressed after a layout switch and avoids one keymap change per character. Keysyms that produce no single character (dead keys, modifiers, ligatures) are not in the map and use the remap fallback; if the X server lacks XKB, the mapping is read as a single group. The panel supports shifted characters (uppercase Latin, harakat and other shifted keys).

**Extended in the completion plan Phase 0 (cancellation).** Each queued action carries the cancel generation it was queued in; `InjectHandle::cancel()` advances the generation, so the running action stops between key events and every action queued before the cancel fails with `cancelled`, while actions queued afterwards run normally. `hide` and `quit` call it. XTest flushes queued direct key events every 32 characters so a cancel takes effect quickly, and it flushes already queued events and restores the spare key mapping before returning `cancelled`; Wayland checks before every character and between block lines. Key events already delivered to the X server before the cancel are still processed by the focused application, so a cancelled X11 action may leave a short suffix in the field. Tested in the X11 suite (5000-character translation result stopped by `hide`) and the Sway suite.

## ADR-0012 — Lenient per-field config loading

**Context.** `Config::from_json` rejected the whole file when one value was invalid. A typo such as `"target": "arabic"` made the app load defaults (provider MyMemory, no LibreTranslate URL), and the next save wrote those defaults over the user's working settings.

**Decision.**
- Parse the file as a JSON value and read each keyboard and translation field separately from the object. A missing or invalid value keeps the default for that field; valid fields (provider, LibreTranslate URL, consent, margins, suggestions, layout override) are kept.
- Unknown fields are still ignored on load. Malformed JSON or a non-object root remains an error; `Config::load` reports it and uses defaults without overwriting the file.
- `Config::save_to` still validates the configuration and still refuses to overwrite an existing file that is not a valid JSON object.

**Consequences.** One bad value no longer wipes unrelated settings. An invalid field is replaced by its default, and the corrected value is written on the next save.

**Extended in the completion plan Phase 0 (warnings).** `Config::from_json_report` and `Config::load_report` return the path of every rejected value (for example `translation.target`), including a section that is not an object. The GUI shows a status-line warning that names the rejected fields and logs `KIBO config warnings=<count> fields=<list>`; `Config::load` (used by the CLI) prints one warning per rejected field on stderr. A missing file, an unreadable file or malformed JSON produces no field warnings. The X11 suite starts with `"target": "arabic"` and valid provider settings to prove that the warning names `translation.target`, the default target is used, and the provider, URL and consent survive the next save.

## ADR-0013 — Suggestion order, Arabic hamza folding and replacement acceptance

**Context.** Suggestions were sorted longest first, so with three slots `th` showed `that`, `them`, `then` and never `the`. Arabic matching compared letters exactly after removing harakat, so typing `ان` (without hamza) did not suggest `أنا`.

**Decision.**
- Sort suggestions shortest first, then alphabetically; built-in and personal words share the same order. This supersedes the longest-first rule and the exact Arabic matching rule of ADR-0009.
- Normalize Arabic for matching only: drop harakat and tatweel and fold `أ إ آ ٱ` to `ا`, `ؤ` to `و` and `ئ` to `ي`; return the original spelling for display and insertion. Personal words are matched with the same normalization.
- Add `requires_replacement(typed, suggestion)`: true when the typed Arabic prefix equals the suggestion's prefix only after folding and the spelling differs (for example `ان` + `أنا`). Accepting such a suggestion erases the typed prefix with Backspaces and types the full suggestion (`InjectAction::Replace`), then `WordTracker::replace_with` stores the suggestion. Other completions still append only the case-aware suffix.

**Consequences.** Short, common words rank first (`the` for `th`; `help`, `hello`, `helpful` for `hel`; `أنا` first for `ان`). Accepting a hamza-variant suggestion replaces the typed prefix and logs the full suggestion as `chars`. The completion is not available when the typed prefix already equals the suggestion.

## ADR-0014 — Skip clipboard offers marked as passwords

**Context.** KDE password managers mark copied secrets with the `x-kde-passwordManagerHint` MIME type/target so clipboard managers do not store them. Kibo's clipboard history ignored the marker and could show a copied password on a button.

**Decision.**
- Add the shared constant `PASSWORD_HINT = "x-kde-passwordManagerHint"` and `has_password_hint`, which matches case-insensitively.
- Wayland (`wlr-data-control`): skip an offer when its MIME type list contains the hint.
- X11 (XFixes): request `TARGETS` before reading text (700 ms timeout) and skip the selection when the interned hint atom is listed; text fetched while a newer selection arrives is discarded and fetched again, so the hint verdict always belongs to the delivered text.
- The skipped selection is not read, stored, logged or shown.

**Consequences.** KDE-style password copies never reach the history. Password managers that do not set this hint, and applications that mark fields without using it, are not detected. X11 copies take one extra `TARGETS` round trip; when the owner does not answer `TARGETS`, the watcher proceeds with the text request. The rule is covered by unit tests and by the X11 suite with a helper selection owner that advertises the hint (and a control owner without it).

## ADR-0015 — Fixed digits rule: Latin digits only

**Context.** Arabic keyboard layouts, clipboard text and online translations can carry Arabic-Indic digits (٠–٩, U+0660–U+0669) or Extended Arabic-Indic/Persian digits (۰–۹, U+06F0–U+06F9). Some `ara` XKB variants produce Arabic-Indic digits on the digit row, so building digit keys from the layout would leak them. The completion plan makes Western digits a single fixed rule with no toggle.

**Decision.**
- Add `kibo_core::digits` with one conversion function `latin_digits(&str) -> String` that maps all 20 forbidden digits to the matching Latin digit `0`–`9` and leaves every other character unchanged (so it is idempotent), plus `is_forbidden_digit` and `has_forbidden_digit` for tests.
- Every text path calls it before Kibo stores, displays or types text: key labels (`specs::text_key`), key clicks (`rows`), the translation panel buffer (`translator::push_text`), translation input and output (`translation::clean_input`, `clean_output`), clipboard history on save (`history::push_history`) and on paste (the click path), the personal dictionary input (`dictionary::normalize_word`, before validation), suggestion labels and acceptance (`assist`).
- Digit keys never come from the XKB layout: the `123` page keeps the fixed row `1234567890`, and the Phase 1 number row will use the same fixed Latin row.
- Tests cover the 20 forbidden digits, idempotence, untouched neighbours (U+065F, U+066A, U+06EF, U+06FA), every applied path (key labels and key/paste text, panel buffer, translation input and output, clipboard history save, dictionary input, suggestion labels and acceptance) and a check that all Arabic and English UI strings contain no forbidden digit.

**Consequences.** Kibo never types or shows Arabic-Indic digits, and pasted or translated numbers are Western digits. Clipboard entries copied with Arabic digits are stored with Latin digits, so they dedupe with a later copy that already uses Latin digits. Later phases (long-press alternates, clipboard edit and manual items, emoji/kaomoji text, the paste button, voice input) must call `latin_digits` before the text enters Kibo or the clipboard is pasted.

## ADR-0016 — Persistent clipboard history on disk and revised privacy rule

**Context.** ADR-0005 kept the last 8 clipboard entries in memory with a 2000-character limit and refused X11 `INCR` transfers, and the privacy rule forbade any clipboard history on disk. The completion plan (Phase 4) requires a persistent, protected, searchable history with pinning and privacy controls. This supersedes the clipboard parts of ADR-0005 and the "no clipboard history on disk" privacy rule.

**Decision.**
- Store the history under `$XDG_DATA_HOME/kibo/` with owner-only permissions (0600). SQLite is allowed if its use is justified in the phase report.
- No item count or length limit; each item shows its size; optional user limits. Remove the Wayland read cap and the X11 `INCR` refusal (support `INCR`); reads run in the background. Long paste uses the clipboard with Ctrl+V and then restores the previous clipboard. The paste path converts digits with `latin_digits` before Ctrl+V.
- Pin/unpin, ordering, edit, delete single or multiple, clear unpinned with confirmation, search, manual pinned text, export and import. Pinned items are never deleted automatically. A ListView shows items; editing uses a focusable window.
- Privacy: a clear hint in the window, a pause switch, optional expiry, optional encryption, and no logging of clipboard content in logs or test output. The fixed digits rule (ADR-0015) applies on save, display, edit and paste.
- The rule "no keystroke log, no translation log on disk" stays.

**Consequences.** Pinned clipboard content is kept across restarts on disk; unpinned items stay in memory for one hour by default unless `persist_unpinned` (`kibo clipboard persist on`) is set (ADR-0020, Phase K0). The store is encrypted at rest with a local key. **Implementation status (2026-12-27, partial):** the store is a JSON file at `$XDG_DATA_HOME/kibo/clipboard.json` (0600, atomic save, no count/length limit in the store) with pins, pause, search, manual pinned text, export/import and the `kibo clipboard` CLI; the clipboard page shows pinned items first and reloads the file on open and on each copy. The 2000-character read limit is removed and X11 `INCR` transfers are reassembled. The clipboard page has Pause/Resume, Clear unpinned (two clicks confirm) and Manage (opens the focusable clipboard manager window), and hold-entry Pin/Unpin and Delete (pinned entries show a 📌 mark). The clipboard manager window (`kibo clipboard-window [--close]`) provides search, an editor for the selected item, manual pinned text, pin/unpin, delete and clear-unpinned with two-click confirmation; it shows pinned items first, reloads the store before each action and logs counts and lengths only. Optional expiry is implemented as `expiry_days` in the store (`kibo clipboard expiry N`): unpinned items older than N days are pruned on load and when the setting is applied, while pinned items and items with unknown age stay. Still open from this ADR and the Phase 4 plan: optional encryption, delete of several selected items at once, on-demand loading for very large histories (the manager lists up to 200 rows), long paste via the clipboard with Ctrl+V and restore, and a pause switch or privacy hint inside the manager window.

## ADR-0017 — Long-press alternates, extended key set, modifiers and key repeat

**Context.** ADR-0006 limited the control keys and deferred key repeat. The completion plan (Phase 2) asks for alternate symbols per key, a fuller key set, clear modifier behaviour and repeat for selected keys. This supersedes ADR-0006; the existing control key codes stay.

**Decision.**
- Long-press on mouse or touch opens an alternate-symbol bubble without taking focus; a small corner hint marks keys that have alternates. Options: `long_press.enabled` and `long_press.delay_ms` (default 400, range 150–1500). Each key's alternate symbol can be edited, and the defaults can be reset.
- Default alternates include `ا ← أ إ آ`, `ي ← ى ئ`, `و ← ؤ`, `. ← ، ؟ !`. When the number row is hidden, digits move to the top row of the letters page (Latin digits per ADR-0015).
- Add the missing keys: Ctrl, Alt, Super, Esc, F1–F12, next to Up, Down, Home, End, PageUp, PageDown.
- Modifiers are one-shot by default and lock on a double press; a double Shift is Caps Lock. Key repeat applies only to space, Backspace, Delete and the arrow keys. No modifier may stay stuck after hiding or closing the keyboard.
- Tests cover long-press timing and focus, alternates and reset, each new key, one-shot and locked modifiers, Caps Lock, repeat scope and modifier cleanup on hide/close.

**Consequences.** All text produced by alternates passes through `latin_digits`. Modifier state lives in one place with an explicit reset on hide, close and layout change.

## ADR-0018 — Data-file dictionaries, emoji data and learned frequency

**Context.** ADR-0009 embedded small built-in lists (305 English, 280 Arabic words) in source and the repository rule folded long tables into compact constant arrays. The completion plan (Phases 5 and 6) needs Hunspell dictionaries, frequency lists, the full Unicode emoji set and at least 200 kaomoji. This supersedes ADR-0009 and the constant-array rule; ADR-0010 (personal dictionary) stays and is extended.

**Decision.**
- Put dictionaries, frequency lists, emoji data and kaomoji in data files loaded at runtime (`data/` in the repository, installed with the application). Check GPL-3.0-or-later compatibility of every data file's license before adding it (in particular Hunspell dictionaries and frequency lists).
- Phase 5: Hunspell dictionaries for Arabic and English plus frequency lists; suggestions rank by frequency and usage, not by length; Arabic matching ignores `أ إ آ ا`, `ى ي`, `ة ه` and acceptance inserts the correct spelling; optional autocorrect off by default with immediate Backspace undo; cancel the tracked word when the active window changes or after a timeout; personal dictionary, profanity filter, tashkeel help and non-blocking grammar hints.
- Optional learning stores words and counts only (never keystroke text or sentences) in the user data directory with owner-only permissions, and can be turned off.
- Phase 6: all fully-qualified emoji from the latest stable Unicode emoji data (`emoji-test.txt`, Emoji 18.0 to be checked), with categories, Arabic and English search (CLDR), skin tones, recent and favorites, hiding emoji the system font cannot show, and at least 200 kaomoji in categories with add, edit and delete. ZWJ sequences are tested in GTK, Qt and Chromium with the paste fallback.
- Acceptance numbers are measured and reported: at least 98 % coverage on an independent English test text and 95 % on an Arabic test text, and suggestion time under 20 ms.

**Consequences.** Repository size grows with data files and their licenses must be tracked. **Implementation status (2026-12-27, partial):** the ADR-0009 word lists now live in `data/en_words.txt` and `data/ar_words.txt` (project-owned, GPL-3.0-or-later) and `kibo-core::worddata` reads them at run time from `$KIBO_DATA_DIR`, a `data` folder next to the executable, or `<prefix>/share/kibo/data`, with the compiled-in copy as fallback; only regular files of at most 1 MiB with 1–5000 words of 2–40 letters are accepted, and the first valid non-empty file wins. `scripts/install.sh` installs them to `$PREFIX/share/kibo/data`. Arabic matching folds alef maqsura/yeh and teh marbuta/heh as well as hamza forms and inserts the correct spelling on acceptance, personal words that are not built in rank before built-in words, and a tracked word expires after 5 s without typing. Optional learning (ADR-0018) now stores only accepted suggestion words and their counts in `$XDG_DATA_HOME/kibo/usage.txt` (owner-only 0600, at most 5000 words; only regular UTF-8 files of at most 1 MiB are read, and a read or write error leaves the file unchanged and logs no count), ranks each group by accepted usage count, then corpus frequency from the frequency lists, then shortest, then alphabetical (prefix completions use those frequency lists too), and is controlled by `keyboard.learning` (default on; off means the file is neither read nor written; toggling refreshes the bar). Optional autocorrect (`keyboard.autocorrect`, default off) is implemented with a small curated typo table (16 English, 15 Arabic entries; no edit-distance guessing, so real words, names and unlisted words are never changed): typing space or punctuation after a listed typo replaces it and keeps Latin case; Arabic words with diacritics are left alone. One immediate Backspace within 5 seconds restores the typed word and removes the separator; any other key, hide, page or layout switch, settings change, edit-panel use and translation insertion end the undo. The profanity filter is a small illustrative project-owned stem list in `kibo_core::profanity` (19 English, 10 Arabic stems plus short suffixes, no toggle): filtered words are hidden from suggestions and refused by `kibo dictionary add`/`import`, while unrelated words (`class`, `assassin`, `pissarro`, `dicker`, `كتاب`, `زبون`, `ديك`) pass; words that mix Arabic and Latin letters are refused by dictionary normalization, and compounds or forms outside the list are not covered. Hunspell dictionaries, frequency lists and frequency ranking, cancel on active-window change, tashkeel help, grammar hints and Phase 6 remain open. All text loaded later from data files and all user edits pass through `latin_digits` (ADR-0015).

- **Arabic data (2026-12-27).** `data/dictionaries/ar.freq` (top 40k folded FrequencyWords entries with the most frequent corpus spelling) and `data/dictionaries/ar.ngram` (Tatoeba Arabic bigram/trigram contexts with stock character names excluded, like the English data) are built by the shipped `scripts/build-ar-data.py` and loaded by `kibo_core::freq` with the same runtime override and embedded fallback; snapshot URLs and SHA-256 checksums are in `data/dictionaries/SOURCES.md`. Arabic nearby-key correction ranks candidates by `ar.freq` and returns the corpus spelling through the profanity filter; Arabic next-word prediction uses folded `ar.ngram` context keys (`شكرا` → `على`). Prefix completions now use the frequency lists (and learned usage counts) through `kibo_core::suggest`; Hunspell remains open.

## ADR-0019 — Implementation notes for Phases 1–3 (settings, modifiers, edit panel)

**Context.** Phases 1–3 of the completion plan (settings window, long-press alternates and modifiers, text-editing panel) were implemented on top of the existing architecture.

**Decision.**
- Settings live in the existing `config.json`; the settings window and `kibo set` use the same validated `Config` save path. The status line is always allocated at a fixed 18 px, single-line ellipsized height so status messages never change window height or stale test geometry.
- `zwp_virtual_keyboard_v1.tap_chord` uploads the compiled `us` keymap, sends `modifiers(mask, 0, 0, 0)` (Shift 1, Ctrl 4, Alt 8, Super 64), presses and releases the key, then sends `modifiers(0, 0, 0, 0)`. Sending modifier key events alone did not update `wl_keyboard.modifiers` on Sway.
- Long-press uses a Capture-phase `GestureClick` plus a GLib timeout instead of `GtkGestureLongPress` (GTK 4.14 has no `delay` property). Repeat uses the same Capture-phase press/release pair for space, Backspace, Delete and the arrows.
- Edit-panel paste keeps the raw newest clipboard text in memory (the stored history item is already converted to Latin digits). When the raw text needs digit conversion, Paste runs `wl-copy` (Wayland) or `xclip -selection clipboard -i` (X11) with the converted text, queues `Ctrl+V`, logs the conversion, and restores the original text after 900 ms with a GLib timeout. Child stdout/stderr are not piped so the forked selection owner does not block the GTK loop. Terminal mode uses Ctrl+Shift+C/X/V. The edit modes reset when the page is left.
- Leaving Phase 1–3 limits: real touch long-press, portal/libei, real GNOME/KDE sessions and physical hardware are not verified; Phases 4–9 stay planned.

**Consequences.** The settings window, number row, long-press bubble, modifier states and edit panel share one state model with tests in both suites; later phases build on `Config`, `ControlKey`/`Modifier` and the clipboard raw-text buffer.

## ADR-0020 — KBoard port plan, licensing gate and Phase K0 fixes

**Context.** The KBoard port prompt (2026-12-27, attached as `kibo-kboard-port-prompt.md`) asks Kibo to port the features, behavior and design of KBoard (GPL-3.0-only, reference commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`) as native Rust and to exceed it in Arabic support, environments and translation. Kibo is GPL-3.0-or-later, so combining Kibo with KBoard code makes the combined work a derivative of GPL-3.0-only code. The prompt also lists Phase K0 behavior fixes that Kibo can implement from the descriptions alone, without reading KBoard code.

**Decision.**
- License gate: no KBoard source line, data file or asset is cloned, read or reused until the user approves changing the combined project license to GPL-3.0-only. If the user refuses, only behavior described in the prompt or KBoard's public documentation is implemented. The reference clone stays outside the repository (`../KBoard-ref`), read-only, at the pinned commit. KBoard's name and logo are never used. Each ported file gets an SPDX header, the original copyright holders, the source path and the commit; `THIRD_PARTY_NOTICES.md` tracks data licenses (`en.freq` CC-BY-SA-4.0, `en.ngram` CC-BY 2.0 FR, Unicode data, KBoard notices). Kibo limits stay: no root, `uinput`, udev or system extensions; no focus stealing; no network without consent; no keystroke log; fixed Latin digits `0123456789` on every surface; no existing feature removed.
- Plan: phases K0–K9 are listed in `docs/ROADMAP.md`; work goes one phase at a time with a report table and a user approval before the next phase. `docs/HARDWARE_CHECKLIST.md` lists the real desktop, physical keyboard and touch screen checks.
- Phase K0 (from the prompt text only, no KBoard code):
  1. `somethe` bug: `WordTracker` keeps `stale=true` after the 5 s timeout; letters are ignored and `suggestions*`, `accept_suggestion` and `replace_with` return empty until `on_break()` sees a separator, so a word tail never starts a suggestion or inserts a suffix.
  2. Shift: `SHIFT_DOUBLE_TAP` is 400 ms; `shift_transition` returns `Unlock`, `Lock`, `Cancel` or `Latch`; a late second tap cancels Shift instead of locking Caps Lock.
  3. Clipboard: pinned items are always saved; unpinned items stay in memory for one hour by default (`MEMORY_EXPIRY_SECS=3600`) and expire; `persist_unpinned` (`kibo clipboard persist on|off`) opts in to keeping unpinned items on disk with the optional `expiry_days` limit. The store is encrypted at rest with ChaCha20-Poly1305 (`ring`), key file `clipboard.key` (32 random bytes, 0600). A legacy plaintext store is read once and rewritten encrypted. Corrupt or undecryptable stores are copied to `clipboard.json.corrupt` (0600) and replaced by an empty store; a key file with the wrong size is renamed `clipboard.key.bad` and replaced so saves are never blocked. Reloads merge memory items only when the old store had `persist_unpinned=false`; when it was on, the disk copy is authoritative so offline deletes and `persist off` stay applied. Export and import stay plain JSON.
  4. Height and layout: Ctrl, Alt and Super move into the space row (`Ctrl Alt Super , Space . ⏎`); Esc joins the navigation row (`Esc ⇥ ← → ⌦ ↑ ↓ Home End PgUp PgDn`), one row fewer. New `keyboard.key_height` (32–64 px, default 44) in config, settings window and `kibo set key_height N`.
  5. Config merge: `Config::read_from(path)` reads and validates the file; settings, alternates and translation choices re-read it before saving so manual edits made while Kibo runs survive; visual CSS/opacity refreshes after those saves and structural changes still relayout.
  6. Verification: Sway and X11 suites cover the changes and a real device/touch checklist is added.

**Consequences.** Pinned items survive restart; unpinned items are memory-only by default and expire after one hour; the encryption key sits next to the store (0600), so it protects copies of the data file without the key file, not a compromised user account. Phase K0 is verified in headless WSL2 only (160 unit tests: kibo-core 104, kibo-platform 39, kibo-app 17; Sway PASS=287 FAIL=0; X11 PASS=209 FAIL=0); real hardware and touch verification is pending (`docs/HARDWARE_CHECKLIST.md`). The license gate was approved on 2026-12-27 (ADR-0021): the combined work is GPL-3.0-only and KBoard data was ported with notices.

## ADR-0021 — KBoard port approval, license switch and first port batch (K1–K7 partial)

**Context.** The user asked to complete the whole project without stopping, which approves the license gate from ADR-0020 and the KBoard port plan. The reference clone is available read-only at `../KBoard-ref` (commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`). KBoard is GPL-3.0-only, so the combined project license changes from GPL-3.0-or-later to GPL-3.0-only.

**Decision.**
- License and attribution: `Cargo.toml` and `README.md` use GPL-3.0-only; `THIRD_PARTY_NOTICES.md` lists every ported module, data file, source path, commit and data license (`en.freq` CC-BY-SA-4.0, `en.ngram` CC-BY 2.0 FR, Unicode data and CLDR, KBoard GPL-3.0-only data). The KBoard name and logo are not used. New modules carry `SPDX-License-Identifier: GPL-3.0-only` and name the KBoard source; only behavior and data were ported, no KBoard source code was copied.
- K1 input-method spike (`docs/INPUT_METHOD_SPIKE.md`): GTK4 cannot use KWin `zwp_input_method_v1`, Sway/Hyprland `zwp_input_method_v2` or an input-panel surface on KWin; no UI library change is made. X11 stays on XTest; input-method v2 side channel and portal/libei stay deferred to K9.
- K2 typing aids (follow-up: long-press a suggestion when `long_press.enabled` to forget one learned usage record and/or the personal dictionary word through `Usage::forget_word`/`dictionary::forget_word` (when `keyboard.learning` is off the usage file is neither read nor written); a short click still accepts; the log carries only counts, never word content): `kibo_core::freq` (English frequency and n-gram data, `warm()` called in `ensure_app` before the window starts so the first parse never blocks a keystroke) and `kibo_core::typing` (sentence state, double-space period, capitalization, shortcuts, nearby-key corrections for English and Arabic). Config `typing` flags (`double_space_period=true`, `punctuation_spacing=true`, `capitalize_sentences=false`, `shortcuts=true`, `next_word=false`, `middle_correction=true`, `nearby_correction=true`) with `kibo set` keys; app wiring in `rows.rs` and `assist.rs` with one-step Backspace undo for shortcuts and nearby corrections, opt-in next-word prediction, and a middle-slot correction. Punctuation spacing is implemented (`kibo_core::typing::punctuation_spacing`, default-on switch, `kibo set punctuation_spacing`, also handles the automatic space after double-space period via `TypingAid.auto_space`); Hunspell dictionaries and Arabic frequency/n-gram lists remain open.
- K3 partial: `keyboard.corner_radius` (0–24, default 8) in config, CSS and `kibo set`; `keyboard.key_spacing` (0–16, default 4) in config, validation, `kibo set`, settings spin row and `rows::rebuild_rows` (row gaps and gap between rows); `theme: "system"` follows GTK's dark preference. JSON layouts, key bubble/ripple/long-press ring/correction flash, split keyboard, phone page, swipe down to hide and full RTL UI remain open.
- K5 partial: ported `data/emoji.json` (1923 emoji) and `data/kaomoji.json` (200 items: 174 KBoard + 26 Kibo additions), new `kibo_core::emoji` (categories, English + built-in Arabic keyword search, kaomoji search, `EmojiPrefs` favorites/recent/skins saved 0600 to `$XDG_DATA_HOME/kibo/emoji-user.json`, `resolve_skin`) and the `kibo emoji` CLI. The in-window emoji browser adds Top (32 curated), category cycle, favorites/recent, Kaomoji tab, English/Arabic search via letters-page query mode, six skin tones (picking with tone 0 clears a saved tone), favorite mode (reset on leaving the page or hiding) and 32-item paging (`emoji_ui.rs`). Typing suggestions and glyph hiding remain open.
- K6 partial: `kibo_core::clipboard_detect` (text/link/OTP/email/phone, badge, filters), clipboard page/manager badge labels, `kibo clipboard detect TEXT` and a clipboard page filter key cycling All/Text/Links/OTP through `filter_texts`. Follow-up: OTP entries highlight with a lock badge and grouped digits (`format_otp`, `kibo-key-otp` monospace style); every non-paused copy refreshes core `clipboard_chip::QuickChip` for 20 s (a duplicate newest copy adds no store entry but still refreshes) and shows a toolbar quick-paste chip (OTP digit-only paste, length/flag-only logs, `✕` dismiss, expiry); notices list `clipboard_chip.rs`; `kibo clipboard pause` on an already-open page is reflected at the next page refresh while page controls update at once; while paused the clipboard page shows a clickable `⏸ New copies are not being saved` banner and an active Pause key; quick buttons sit before the flexible title so other toolbar coordinates stay stable. Thumbnails, link cards and swipe delete remain open.
- K7 partial: `kibo config export|import|reset|path` in `config_cli.rs`, settings-window typing-aid switches, scrollable grid and Reset to defaults (default config save, live apply, rows/window rebuild). Follow-up: every saved settings change pushes the merged pre-write config onto the core `kibo_core::settings_history::SettingsHistory` stack (cap 20, in memory, duplicate/no-op skip) and Reset pushes the current on-disk config; the settings-window `Undo` button and `kibo settings --undo` pop, save, apply live through `apply_live_window`, rebuild rows and refresh suggestions, reopen settings only when it was visible (log `KIBO settings undo applied=true|false`); a save failure keeps the entry. Follow-up: core `settings_view` (page grouping, search matching, modified keys) drives settings pages (Appearance/Typing/Keyboard) in `settings_ui.rs`, a cross-page search entry that logs only query length, a live preview label styled from font size/corner radius, and a `Defaults`/`Modified` marker; `kibo settings --page` and `--search` expose the same view for CLI use; search matches titles and keys, not values; Undo/Reset/switches were not clicked in headless tests.
- K4 gestures, K8 add-ons and K9 remaining work stay planned. Every ported surface keeps the Kibo limits: no root/uinput/udev, no focus stealing, no network without consent, no keystroke log, fixed Latin digits `0123456789`, no existing feature removed.

**Consequences.** The project is now GPL-3.0-only; old Kibo code is included under GPL-3.0-only as part of the combined work. Data files increase the source size and carry their own licenses in `THIRD_PARTY_NOTICES.md`; `scripts/install.sh` installs them. Verification after the follow-up K5/K6/K7 UI batch: 183 unit tests (kibo-core 124, kibo-platform 39, kibo-app 20), Sway PASS=355 FAIL=0 (Phase E covers the CLI/typing batch and Phase F covers the in-window emoji browser and clipboard filter), X11 PASS=209 FAIL=0. Review fixes keep `TypingAid` in sync on Backspace, replacement, undo and acceptance; `break_word` resets typing and next-word context; next-word context uses up to two words; imported configs with invalid fields are refused; theme `system` and corner radius are available in `kibo set` and the settings window; emoji prefs save atomically with 0600; ported headers name KBoard copyright, source paths and commit. The new settings-window switches and Reset button were compiled but not clicked in headless tests. Query capture also guards suggestion acceptance, alternate bubbles and translation opening; hiding the window cancels an unfinished emoji search. Later verification after the K2/K3/K7, K2/K6 and K7 follow-ups: 195 unit tests (kibo-core 136, kibo-platform 39, kibo-app 20), Sway PASS=409 FAIL=0 (Phase G settings undo/key spacing/long-press forget; Phase H punctuation spacing/quick chip including duplicate copy/OTP highlight/pause banner; Phase I settings pages/search/live preview/modified marker), X11 PASS=209 FAIL=0. K4/K8/K9, the remaining K3/K5/K6 UI parts, headless clicks on K7 controls, and real hardware/touch checks are not done.

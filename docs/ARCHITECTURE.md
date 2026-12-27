# Architecture

Kibo is a Cargo workspace with three crates and one binary (`kibo`). Pure logic lives in `kibo-core`, Linux desktop integration in `kibo-platform`, and the GTK4 application in `kibo-app`. Phase 0 feasibility prototypes live in a separate workspace under `spikes/` and are not linked into the product.

```
kibo (clap CLI)
├── doctor ───────────────► kibo-platform::probe → Capabilities → doctor text/JSON
├── translate ────────────► kibo-core::translate + kibo-platform::translate → HTTP provider
├── dictionary ───────────► kibo-core::dictionary → $XDG_DATA_HOME/kibo/dictionary.txt
└── show|hide|toggle|quit ► GtkApplication (single instance, D-Bus actions)
                              └── KeyboardApp (kibo-app)
                                    ├── rows/specs (kibo-core::layout, pages, keys)
                                    ├── assist (kibo-core::suggest, kibo-core::dictionary)
                                    ├── translator (kibo-core::translate, platform::translate)
                                    ├── clipboard (platform::clipboard, core::history)
                                    ├── inject (platform::inject, core::keys)
                                    ├── input_source (platform::input_source)
                                    ├── tray (platform::tray)
                                    └── config (kibo-core::config)
```

## Crates

### kibo-core (pure, no OS calls)

| Module | Contents |
|---|---|
| `keys` | Keysym-to-text resolution (`text_for_keysym`), decomposition of Arabic lam-alef presentation forms (`U+FEF5..U+FEFC`, `U+FEFB`), display labels (dotted circle for diacritics), physical key rows |
| `layout` | XKB layout compiled through `xkbcommon`; level 0/1 row labels; `LayoutId::from_system_name` and short labels |
| `clipboard_chip` | Fresh-copy quick-paste chip state (KBoard port K6): `FreshCopy { text, otp }` (OTP keeps digits, `label()` gives `🔑 654 321` or `⇩ summary`), `QuickChip { lifetime, entry }` with `refresh`/`expire`/`current`/`take`/`dismiss`/`is_empty`, default lifetime 20 s (`QUICK_CHIP_SECS`), duplicate copies reset the deadline, callers pass `Instant` |
| `settings_history` | In-memory settings undo stack: `SettingsHistory` (push/pop/len/is_empty), cap `SETTINGS_UNDO_MAX` = 20, drops the oldest entry when full, ignores a snapshot equal to the newest entry |
| `config` | `Config` JSON model for `keyboard` and `translation`; defaults; validation; atomic save that keeps unknown top-level fields and refuses to overwrite a corrupt file; `from_json_report` / `load_report` return the path of every rejected value; `Config::read_from` reads and validates the file (missing file gives defaults), and settings, alternates and translation re-read it before saving so manual edits survive (K0) |
| `digits` | Fixed digits rule (ADR-0015): `latin_digits` converts Arabic-Indic (U+0660–U+0669) and Extended Arabic-Indic/Persian (U+06F0–U+06F9) digits to Latin `0`–`9`; `is_forbidden_digit`, `has_forbidden_digit` |
| `pages` | Static numbers/symbols table (3×10) and 32 emoji in 4×8 |
| `history` | Clipboard history helpers: last 8 entries, newest first, no duplicates, Arabic digits converted to Latin on save; button summary text |
| `translate` | 16 languages with Arabic and English names, local Arabic/Latin script detection, `clean_input`, `clean_output`, `split_chunks` (byte limit without splitting characters), `TranslationProvider` trait, `TranslateError`, `swap_direction` |
| `worddata` | Word-list data files (ADR-0018, crate-internal): `data/en_words.txt` (305) and `data/ar_words.txt` (280) with `include_str!` fallback, `parse_words` (2–40 letters), `candidate_dirs_from` (`$KIBO_DATA_DIR`, `data` next to the executable, `<prefix>/share/kibo/data`), `load_words` (regular files only, at most 1 MiB and 1–5000 words), `english_words`, `arabic_words` |
| `autocorrect` | Optional autocorrect (ADR-0018): `correction_for(word)` looks up a curated typo table (16 English, 15 Arabic entries; no edit-distance guessing), keeps Latin case, leaves Arabic words with diacritics alone; `UNDO_TIMEOUT` is 5 s |
| `arabic` | Leaf module: `is_arabic_mark` and `normalize_arabic` (harakat/tatweel drop, hamza, `ى`/`ي`, `ة`/`ه` folds) shared by `suggest`, `profanity`, `autocorrect` and `dictionary` |
| `profanity` | Local profanity filter (ADR-0018): `is_blocked(word)` checks the Latin lowercase and folded Arabic letter runs of a word against a small stem list (19 English, 10 Arabic stems) plus listed short suffixes after suggestion normalization; used by `suggestions_ranked` and `dictionary::{add, import}` |
| `suggest` | Matching and tracker over the word lists from `worddata`, `suggestions_for(prefix, max)`, `suggestions_with(prefix, max, extra)`, `completion_suffix(typed, suggestion)`, `requires_replacement(typed, suggestion)`, personal words first then shortest-first ordering, Arabic folding (hamza forms, `ى`/`ي`, `ة`/`ه`) with same-length corrections, `WordTracker` (with `replace_with` and the 5 s `expire` timeout); after the 5 s timeout `stale` stays set, letters are ignored and suggestions/accept/replace stay empty until `on_break()` sees a separator (K0, `somethe` fix) |
| `usage` | Learned usage counts of accepted suggestions (ADR-0018): `$XDG_DATA_HOME/kibo/usage.txt`, `word count` lines, `Usage::{from_text, load, save, record, count, forget}`, `forget_from`/`forget_word`, caps 5000 words and 100000 per count, reads only regular UTF-8 files up to 1 MiB, `load_usage`, `record_accepted` (atomic save, 0600; errors yield 0 and log nothing) |
| `dictionary` | Personal dictionary (WA-08): `normalize_word` (digit conversion before validation; refuses mixed Latin+Arabic words), `dictionary_path` (`$XDG_DATA_HOME/kibo/dictionary.txt`), `Dictionary` load/save (atomic, 0600)/add/remove/import/clear, `load_words`, `forget_from`/`forget_word` (removes one word from the personal file) |
| `freq` | KBoard port K2 English data: `data/dictionaries/en.freq` and `en.ngram` (runtime override, embedded fallback), `english_frequency`, `is_known_english`, `preferred_case`, `top_english`, `next_english_words` (trigram, bigram, `<s>`), `warm()` |
| `typing` | KBoard port K2 typing aids: `TypingAid`, `is_double_space`, `DOUBLE_SPACE_TEXT`, `apply_sentence_case`, `shortcut_for`, `nearby_candidates`, `nearby_correction` (English frequency-ranked, Arabic folded word list) |
| `emoji` | KBoard port K5 emoji/kaomoji engine: categories, English + Arabic keyword search, kaomoji search, `EmojiPrefs` (favorites/recent/skins, 0600 `emoji-user.json`), `resolve_skin` |
| `clipboard_detect` | KBoard port K6 clipboard classification: `ClipKind` (Text/Link/Otp/Email/Phone), `detect`, `badge`, `ClipFilter`, `filter_texts` |

### kibo-platform (Linux integration)

| Module | Contents |
|---|---|
| `inject` | `Injector` abstraction over Wayland and X11 backends; background worker (`InjectHandle`, `InjectAction::TypeText`/`TapControl`/`Replace`, `InjectDone`); generation-based cancellation (`InjectHandle::cancel`); `type_block` normalization; `ControlKey` codes (Backspace 14, Tab 15, Enter 28, Home 102, Up 103, PageUp 104, Left 105, Right 106, End 107, Down 108, PageDown 109, Delete 111) and shared names |
| `vkbd`, `protocol` | Wayland `zwp_virtual_keyboard_v1` backend and generated protocol bindings; cancellation checked before every character |
| `xtest` | X11 XTest backend: direct typing of characters in the active XKB group from its key symbol map with queued events (flushed every 32 key taps), spare-key-code remap fallback for characters outside the layout, cancellation checks |
| `keymap_text` | Builds XKB keymaps: temporary text keymap mapping spare keycodes to Unicode keysyms, and the fixed `us` keymap for control keys |
| `probe`, `doctor` | `Capabilities::detect` from session type, Wayland globals, X11 extensions, tray host and D-Bus portals; feature lines `supported` / `partial` / `unsupported` with reasons; text and JSON output |
| `input_source` | Layout read/switch adapters: Sway IPC and X11 XKB groups (`XkbGetState` / `XkbLatchLockState`) |
| `clipboard`, `clipboard_wayland`, `clipboard_x11` | Background clipboard watchers: `wlr-data-control` on Wayland, XFixes on X11; shared backend selection rule (`choose`); password-hint filtering (`PASSWORD_HINT`, `has_password_hint`), X11 `TARGETS` check before reading text |
| `translate`, `translate_http`, `translate_libretranslate`, `translate_mymemory` | Validation, consent enforcement, provider selection and HTTP transport (`ureq` with rustls) |
| `tray` | StatusNotifierItem icon through `ksni` (22×22 ARGB) |

### kibo-app (GTK4 application)

| Module | Contents |
|---|---|
| `main` | CLI definition, `doctor`, `translate`, `dictionary`, `clipboard`, `emoji`, `config` dispatch, single-instance GtkApplication actions; warms `freq` (`freq::warm`) before the window starts |
| `app` | `KeyboardApp` state: pages, rows, shift latch, mode buttons, status bar, geometry logging, rebuild logic |
| `window` | Window creation for Wayland layer-shell and X11, anchoring, drag handling, hide/show |
| `x11` | X11 window hints and focus restore through `x11rb` |
| `rows` | Builds key/control/suggestion rows per page; converts clicked text with `latin_digits`; queues text and key events on the injection worker and logs completions; handles Shift before the translator; updates the word tracker |
| `specs` | Page layouts and key specifications, including control row and source-mode language keys; `text_key` converts labels and key text to Latin digits |
| `assist` | Suggestion bar refresh (built-in plus personal dictionary, re-read on refresh; middle-slot correction, next-word prediction when enabled) and accept logic, including replacement of hamza-variant prefixes and whole-word next-word typing; labels and accepted words pass through `latin_digits` |
| `translator` | Translation panel UI (target and source pickers), worker thread, request cancellation, latched Shift handling, digit conversion for panel input, and result insertion |
| `translate_cli` | `kibo translate` implementation |
| `dictionary_cli` | `kibo dictionary` implementation (`list`, `add`, `remove`, `import`, `export`, `reset`, `path`) |
| `clipboard` | Clipboard event channel and history updates |
| `i18n` | Arabic and English interface strings (tested to contain no Arabic-Indic digits) |
| `ui` | Window shell, toolbar, CSS classes |

## Runtime flow

1. `clap` parses the command: `show` (default), `hide`, `toggle`, `quit`, `doctor [--json]`, `translate`, `dictionary`, or the hidden `--test-io` test mode.
2. `doctor`, `translate` and `dictionary` run without starting GTK.
3. `show`/`hide`/`toggle`/`quit` start (or message) the single GTK application. Actions are exposed as D-Bus SimpleActions so later invocations control the running instance.
4. On startup the app loads the config with `Config::load_report`; rejected values produce a status-line warning and `KIBO config warnings=<count> fields=<list>`. It then detects capabilities, chooses the backend, compiles the active XKB layout, creates the window and registers the tray icon when a StatusNotifier host is available.
5. Key clicks either inject text/key events into the focused application, edit the translation buffer while the panel is open, or trigger UI actions (Shift, language button, page buttons, hide, drag).

## Injection

- **Background worker**: `InjectHandle::spawn` starts one `kibo-inject` thread that connects the backend and owns it. The GTK side queues `InjectAction` values (`TypeText`, `TapControl`, `Replace { backspaces, text }`) with an id; the worker sends one `InjectDone` per action in click order and the app logs the result from a 5 ms main-loop poller. The suggestion bar and word tracker update at click time, so the window stays responsive while long clipboard entries or translation results are typed. `type_block` normalizes CRLF/CR, turns tabs into spaces and sends Enter between lines.
- **Cancellation**: every queued action carries the cancel generation it was queued in. `InjectHandle::cancel()` advances the generation; `hide` and `quit` call it. The worker stops the running action between key events (XTest flushes queued events, restores the spare key mapping and fails with `cancelled`; Wayland checks before each character), and actions queued before the cancel fail with `cancelled` without running. Actions queued after the cancel carry the new generation and run normally. XTest flushes direct key events every 32 key taps so text reaches the focused app while it is typed and a cancel takes effect quickly; key events already delivered to the X server are still processed by the application.
- **Wayland (wlroots)**: one persistent `zwp_virtual_keyboard_v1` connection. A temporary keymap maps spare keycodes to Unicode keysyms for text (up to 100 distinct characters per keymap, 1 ms per key); control keys use a compiled `us` keymap. Creating a new virtual keyboard per keystroke is avoided because it makes the compositor swap seat capabilities and disturbs focus. The cancel check runs before every character and before Enter between block lines.
- **X11**: XTest. The connection enables the XKB extension and reads the active group, the group count and the key symbol map (`XkbGetState`, `XkbGetControls`, `XkbGetMap`). For each key, the level 0 and level 1 keysyms of the active group (the map stores `width` keysyms per group, which can differ between keys) are converted to the Unicode code points they produce; layouts such as Arabic use legacy keysyms in the `0x05d0..` range, so conversion through xkbcommon is required. Characters already produced by the layout map directly to their key code and Shift level, and their key events are queued and flushed every 32 key taps, with Shift_L pressed around level-1 characters. Characters outside the layout fall back to remapping a spare key code to their Unicode keysym (10 ms around the change, mapping always restored). When the X server lacks XKB, the single-group core keyboard mapping is used. Control keys use key events. The cancel check runs before every character, before each remap tap and before Enter between lines.
- **Arabic**: keysyms for lam-alef presentation forms (`U+FEFB`, …) are decomposed to logical characters (`U+0644 U+0627`, …) before injection. Harakat keys arrive at Shift level and are sent with Shift held. Shift is handled by the key rows even while the translation panel is open, and the panel consumes the latch on its next key.

## Window behaviour

- **Wayland**: `gtk4-layer-shell`, namespace `kibo`, layer `top`, `keyboard_mode=none`, `exclusive_zone=0`, anchored left + bottom with margins from the config. Dragging adjusts the margins.
- **X11**: window created through GDK X11, then `x11rb` sets `WM_HINTS.input=False` after map, removes `WM_TAKE_FOCUS` from `WM_PROTOCOLS`, sets `_NET_WM_WINDOW_TYPE_UTILITY`, `_NET_WM_STATE_ABOVE`, `SKIP_TASKBAR`, `SKIP_PAGER` and undecorated `_MOTIF_WM_HINTS`, re-applies hints after 300 ms, and restores the previously focused window after the first map. Hide uses ICCCM iconify on X11.

## Layout and input source

- Rows come from the XKB layout compiled with `xkbcommon`; level 1 (Shift) labels are shown after latching Shift. English and Arabic layouts have fixed mappings via `LayoutId::from_system_name`; unknown layout names keep the current rows and show a message.
- The language button asks the input-source adapter to switch to the next layout: Sway IPC prefers non-default keyboards; X11 latches the next XKB group. Switching the layout ends the tracked word for suggestions.

## Word suggestions

- `kibo-core::worddata` loads the word lists (`data/en_words.txt`, `data/ar_words.txt`) at run time: `$KIBO_DATA_DIR` first, then `data` next to the executable, then `<prefix>/share/kibo/data`, else the copy compiled into the binary; files allow `#` comments, require 2–40 letters per word, and are sorted and unique; files must be regular files of at most 1 MiB with 1–5000 valid words. `scripts/install.sh` installs them to `$PREFIX/share/kibo/data`. `kibo-core::suggest` holds the pure matching logic and the tracker: minimum prefix 2, maximum 3 results, personal words first then shortest-first alphabetical; Latin is case-insensitive and Arabic matching strips harakat and tatweel and folds hamza forms (`أ إ آ ٱ` → `ا`, `ؤ` → `و`, `ئ` → `ي`) while returning the original spelling.
- `WordTracker` keeps two views: the base `word` used for matching and the `raw` text used for Backspace. Arabic marks are stored in `raw` only, so Backspace over a mark removes the mark and keeps the base letter. `accept_suggestion` appends the case-aware `completion_suffix` to both views. When `requires_replacement` finds that the typed prefix matches a suggestion only after hamza folding (`ان` + `أنا`), accepting erases the typed prefix with Backspaces and types the full suggestion (`InjectAction::Replace`), then `replace_with` updates both views.
- The app bar has three fixed-size buttons above the keys. Empty slots are present but insensitive, so the window height does not change. Suggestions refresh only when the letters page is shown, the translation panel is closed and `keyboard.suggestions` is true. Each refresh re-reads the personal dictionary file, and its words are merged with the built-in lists under the same prefix and de-duplication rules. While `keyboard.learning` is true it also loads usage counts (`kibo-core::usage`); `suggestions_ranked` orders personal words that are not built in first, then built-in words, and inside each group by usage count, then shortest, then alphabetical. A successful acceptance records one count for the completed word in `$XDG_DATA_HOME/kibo/usage.txt` (0600) and logs `KIBO usage recorded count=N`; when learning is off the file is neither read nor written, and toggling `learning` in settings refreshes the bar. `suggestions_ranked` also drops words for which `kibo_core::profanity::is_blocked` is true, and `Dictionary::add`/`import` refuse such words. Each suggestion button also has a Capture-phase `GestureClick`: a short click accepts, while holding it (when `long_press.enabled`, delay at least 300 ms) calls `assist::forget`, which takes one learned usage record (`Usage::forget_word`) and/or removes the personal dictionary word, logs `KIBO suggest forgotten usage=N dictionary=0|1` without word content, updates the status line and refreshes the bar; the release after a fired long press never accepts.
- **Autocorrect** (`keyboard.autocorrect`, off by default): `press_text` in `rows.rs` asks `kibo_core::autocorrect::correction_for` when a single separator key (space, `. , ! ? ، ؛ : ;`) ends a tracked word. On a listed typo it sends `InjectAction::Replace` (erase the typed word, type the correction and the separator), sets the tracker to the corrected word, stores an `AutocorrectUndo` (with its creation time) in the app, and logs `KIBO autocorrect from=... to=... undo=false inserted=true`. The next key clears the undo; an immediate Backspace within `UNDO_TIMEOUT` (5 s) instead sends `Replace` erasing the corrected word plus separator and typing the original word (`undo=true`). `KeyboardApp::break_word` clears both the tracked word and the undo, and is used on hide, page and layout switches, edit-panel paste, translation open/insert and injection failures; settings changes also clear the undo. Any other key path is unchanged.

## Translation

- `kibo-core::translate` keeps the language table, local script detection (Arabic vs Latin only), text cleaning and the provider trait. `kibo-platform::translate` validates provider, languages, endpoint URL and consent.
- Providers: MyMemory (GET, splits input into chunks of at most 450 bytes) and LibreTranslate (POST JSON). HTTPS is required for remote hosts; HTTP is allowed only for localhost. Redirects are disabled, timeout is 8 seconds, replies are capped at 256 KiB. `clean_output` turns newlines into spaces, removes control characters, collapses whitespace and caps output at 5000 characters.
- The panel keeps its own editable buffer; key clicks edit that buffer, and Shift latches through the key rows so shifted characters edit it too. Enter or the Translate button spawns a worker thread and the GTK main loop polls a channel. Editing, swapping direction, changing source or target, or closing the panel marks the request as cancelled so late replies are ignored. Results are queued on the injection worker and typed through the normal text path without pressing Enter.
- The target button opens the language page in target mode; the source button opens it in source mode, which prepends an `Auto` key to the 16 languages. Both choices are persisted in `config.json` and return to the letters page.

## Fixed digits

- `kibo-core::digits::latin_digits` converts Arabic-Indic (U+0660–U+0669) and Extended Arabic-Indic/Persian (U+06F0–U+06F9) digits to Latin `0`–`9` and is idempotent (ADR-0015). There is no toggle.
- Kibo calls it before storing, showing or typing text: key labels and key clicks (`specs::text_key`, `rows`), translation input and output (`clean_input`, `clean_output`), the panel buffer (`translator::push_text`), clipboard history on save (`push_history`) and on paste (the click path), dictionary input (`normalize_word`), and suggestion labels and acceptance. The `123` page uses the fixed row `1234567890`; digit keys never come from the XKB layout.
- Tests cover all 20 forbidden digits, idempotence, every applied path, and every Arabic and English UI string.

## Clipboard

- A background thread watches selections without focus: `wlr-data-control` on Wayland (primary selection ignored) and XFixes on X11 (large transfers arrive through ICCCM `INCR` chunks and are reassembled). There is no read size limit. History is stored in a JSON file at `$XDG_DATA_HOME/kibo/clipboard.json` (0600, pins, pause, search, export/import; ADR-0016); a running keyboard reloads it when a copy arrives and when the clipboard page opens.
- Offers that carry the KDE password-manager hint (`x-kde-passwordManagerHint`, matched case-insensitively) are skipped and never stored or shown: on Wayland when the offer's MIME list contains it, on X11 when the selection owner's `TARGETS` list (queried before the text, 700 ms timeout) contains the interned atom. If a newer CLIPBOARD selection arrives while an X11 fetch is running, the fetched text is discarded and fetched again, so a hint verdict is never applied to another selection's text.
- Multi-line entries are typed with Enter between lines and tabs converted to spaces.

## Configuration

`$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`). `Config::from_json` ignores unknown fields and reads each field on its own: an invalid value falls back to that field's default while the other valid fields are kept; malformed JSON or a non-object root is an error. `Config::from_json_report` and `Config::load_report` also return the path of every rejected value (for example `translation.target` or a section that is not an object). The app shows the rejected fields in its status line and logs `KIBO config warnings=<count> fields=<list>`; `Config::load` prints one warning per rejected field on stderr for the CLI. `Config::save` validates, writes a temporary file and renames it over the target, preserves unknown top-level fields, and refuses to overwrite a file that cannot be parsed. See `README.md` for all fields and defaults.

The personal dictionary is stored separately at `$XDG_DATA_HOME/kibo/dictionary.txt` (default `~/.local/share/kibo/dictionary.txt`): sorted words, one per line, atomic save, owner-only permissions on Unix. Invalid lines reject the whole file (with the line number), and imports validate everything before changing anything.

## Packaging

- `packaging/io.github.alaa91h.Kibo.desktop` is the desktop entry (`Exec=kibo`, icon `io.github.alaa91h.Kibo`, category Utility/Accessibility).
- `packaging/io.github.alaa91h.Kibo.svg` is the scalable application icon.
- `scripts/install.sh` installs the binary into `$PREFIX/bin` and the desktop entry and icon into `$PREFIX/share` (default `$PREFIX=$HOME/.local`).
- The release tarball includes the binary, `README.md`, `CHANGELOG.md`, `LICENSE`, and the same `share/applications` and `share/icons/hicolor/scalable/apps` files.

## Settings, modifiers and edit panel (completion plan Phases 1–3)

- `settings.rs` builds the separate focusable settings window from `Config`; every control validates its value, applies it at once and saves through the same atomic save path as the CLI (`kibo settings`, `kibo settings --close`, `kibo settings --undo`, `kibo set <key> <value>`). Every successful change pushes the merged pre-write `Config` (`Config::read_from` before the save, so manual file edits survive Undo) onto `KeyboardApp.settings_undo` (`kibo_core::settings_history::SettingsHistory`, capped at 20 entries, consecutive duplicates and no-op changes skipped); Reset to defaults pushes the current on-disk config. `undo_settings` pops one, saves it, applies it live through `apply_live_window` (visual CSS/opacity, margins, Wayland margins, X11 hints/position), rebuilds rows and refreshes suggestions, reopens the settings window only when it was visible, and pushes the entry back on a save failure. `keyboard.key_spacing` (0–16, default 4) is applied in `rows::rebuild_rows` to row gaps and between-row spacing.
- `kibo-app` holds modifier state (`ctrl`/`alt`/`super` one-shot or locked, Shift latch and Caps Lock) in one place; `shift_active()` drives key labels, and hide/close/layout change call `clear_modifiers()`. Chords go through `Injector::tap_chord`: on Wayland `vkbd::tap_chord` uploads the `us` keymap, sends `zwp_virtual_keyboard_v1.modifiers(mask, 0, 0, 0)` around the key, then clears it; on X11 `xtest::tap_chord` holds the modifier key codes around the key.
- Long-press alternates (`kibo-core::alternates`, `rows.rs`) use a Capture-phase `GestureClick` plus a GLib timeout; the bubble is built inside the keyboard window so focus never leaves the app. Repeat uses the same press/release gesture for space, Backspace, Delete and arrows.
- `edit.rs` implements the `Page::Edit` keys; it queues the same `InjectAction` chords as the rest of the app. Paste reads the raw clipboard text kept in memory, converts forbidden digits, places the converted text on the clipboard (`wl-copy`/`xclip`), queues `Ctrl+V`, and restores the original text after 900 ms. The status line has a fixed 18 px single-line height so status messages do not change window geometry.

## Test architecture

- `kibo --test-io` prints key geometry blocks (`KIBO keys_begin`, `KIBO key_geom`, `KIBO button name=... x= y= w= h=`, `KIBO keys_end`) and reads commands from stdin. Log lines such as `KIBO ready`, `KIBO page`, `KIBO key control=...`, `KIBO suggest accept ...` and translation events let the end-to-end suites assert behaviour precisely.
- `scripts/test-m1-sway.sh` runs headless Sway at 1280×720 inside a private D-Bus session with a mock StatusNotifier watcher, a mock LibreTranslate server and a GTK4 field harness (`spikes/harness/python/field_gtk.py`). It checks injection, focus retention, Shift (including Shift latched before opening the panel), Arabic codepoints, control and navigation keys, pages, emoji, clipboard, drag, hide/show, tray registration, translation panel with source picker, suggestions, the `kibo dictionary` CLI, a personal-dictionary suggestion and Wayland cancellation of a 5000-character translation result with `kibo hide`. Screenshots use grim; geometry is parsed with `scripts/m1-geom.py` and `scripts/m1-bbox.py`.
- `scripts/test-m1-x11.sh` runs Xvfb + Openbox at 1280×800 with `xdotool`, `xclip` and the same field harness. It also checks Shift inside the panel, the hamza suggestion replacement, and times a 300-character clipboard entry typed in an Arabic layout. It starts with `"target": "arabic"` in the seeded config and asserts the `KIBO config warnings=1 fields=translation.target` line while provider settings survive. The mock server returns a 5000-character translation for the input `طويل`: the suite checks that a page click is answered in under 1.5 s while the text is still arriving (recorded run: 373 ms), and that `kibo hide` cancels a second 5000-character insertion (the worker logs `inserted=false error="cancelled"` and the field stops before the full length). The field harness coalesces bursts of `changed` signals into one state dump so its JSON writes do not throttle these timing checks. Clipboard privacy is checked with `spikes/harness/python/clip_hint_owner.py`, a small X11 selection owner that can advertise `x-kde-passwordManagerHint` in `TARGETS`: a hinted offer must not be stored, while a plain offer from the same helper is stored. Test-mode geometry blocks (`KIBO keys_begin` … `KIBO keys_end`) are emitted only after two consecutive checks see the same valid layout (all keys with real bounds inside the window and distinct centers), and each X11 click re-reads the window origin with `xwininfo` because Openbox moves the window upward when the translation panel makes it taller.
- `scripts/test-translate.sh` runs `kibo translate` against `scripts/mock-libretranslate.py` with no internet access.
- `scripts/check-product.sh` runs formatting, Clippy with `-D warnings`, workspace unit tests and a debug build. `scripts/check-spikes.sh` does the same for the Phase 0 spikes.
- Logs go to `target/test-logs/` and are ignored by git.

## Privacy and security

- No local translation engine and no model downloads.
- Network translation requires explicit consent (`translation.network_consent=true` or `--allow-network`).
- No keystroke log and no translation history on disk. Clipboard history is a protected local store under `$XDG_DATA_HOME/kibo/` (0600; ADR-0016) with no content logging, a pause switch, optional expiry, pinned items always saved, unpinned items memory-only for one hour by default (`persist_unpinned` opt-in) and ChaCha20-Poly1305 encryption at rest with a 0600 `clipboard.key` (ADR-0020). The focusable clipboard manager window logs counts and lengths only.
- Network replies are treated as untrusted data and sanitised before display or insertion.
- The project is licensed GPL-3.0-only (ADR-0021); third-party dependencies are common permissive or LGPL libraries compatible with that license. Ported KBoard data and behavior are listed in `THIRD_PARTY_NOTICES.md`.

### KBoard port Phase K0 notes

- Layout: `specs.rs` letters rows are three letter rows, the space row `Ctrl Alt Super , Space . ⏎` (row 3 when `number_row` is off, row 4 with it) and the navigation row `Esc ⇥ ← → ⌦ ↑ ↓ Home End PgUp PgDn` right after it (row 4 or 5). `rows.rs` sizes every key from `config.keyboard.key_height` (`KEY_HEIGHT_MIN=32`, `KEY_HEIGHT_MAX=64`, `KEY_HEIGHT_DEFAULT=44`); CSS `min-height` follows it and the window height is recomputed from the rows.
- Shift: `SHIFT_DOUBLE_TAP` is 400 ms. `shift_transition(locked, latched, elapsed)` returns `Unlock`, `Lock`, `Cancel` or `Latch`; `KeyboardApp.shift_tap` records the last Shift press and is cleared by clear-modifiers, clear-one-shot, hide and page switches.
- Clipboard flow: `KeyboardApp.clip_store` is the source of truth in memory. `rows::reload_clipboard`, the page switch, clipboard events and `clipboard_window::fresh_store` load the disk store and call `ClipboardStore::merge_memory`, which keeps unpinned items only when the old store had `persist_unpinned=false` (otherwise the disk copy is authoritative, so offline deletes and `persist off` apply). `save` writes only pinned items unless `persist_unpinned` is true; the in-memory TTL is 3600 s (`MEMORY_EXPIRY_SECS`) and a poll timer removes expired items with `KIBO clipboard expired=N entries=M`.
- Store file: JSON envelope `{"v":1,"alg":"chacha20poly1305","nonce":...,"data":...}` with hex-encoded nonce and ciphertext (`clipboard_crypto.rs`); key file `clipboard.key` holds 32 random bytes from `ring::rand::SystemRandom` with mode 0600. Legacy plaintext JSON is loaded once and rewritten encrypted; a bad JSON, bad key or failed authentication moves the file to `clipboard.json.corrupt` (0600) and starts empty; a key file with the wrong size is renamed `clipboard.key.bad` and replaced. Export and import stay plain JSON.
- Configuration: `Config::read_from(path)` returns defaults for a missing file, an error for invalid JSON and validated fields otherwise. `settings::apply_setting` and `apply_alternates` read the current file, apply one field via `apply_to_config`, save, replace `st.config`, refresh visual CSS/opacity and relayout when structural fields changed; `translator::persist_config` re-reads and writes only translation fields, then refreshes visual CSS/opacity.

### KBoard port K1–K7 batch notes

- K1: `docs/INPUT_METHOD_SPIKE.md` records the input-method options and the decision to keep GTK4, XTest on X11 and defer input-method v2/portal to K9.
- K2: `kibo_core::freq` parses `data/dictionaries/en.freq` and `en.ngram` (CC-BY-SA-4.0 and CC-BY 2.0 FR, see `THIRD_PARTY_NOTICES.md`); `main.rs::ensure_app` calls `kibo_core::freq::warm()` before the window starts so the first nearby correction or next-word prediction does not block a keystroke. `Config.typing` holds seven switches; `kibo_core::typing::punctuation_spacing` returns `mark + " "` when one of `. , ! ? ; : ، ؛ ؟` follows a single trailing space, and `rows::press_text` sends it as a one-backspace Replace (`KIBO typing punctuation_spacing=true`); `TypingAid.auto_space` (set by `mark_auto_space` after double-space period and punctuation replacement, cleared by normal text and restored by Backspace) lets the next mark tidy the automatic trailing space too; `rows::press_text` applies double-space period, nearby correction (when `keyboard.autocorrect` and `typing.nearby_correction`), shortcuts (with the existing one-step Backspace undo) and sentence capitalization, and saves `last_word` after a space; `assist::refresh` adds next-word predictions and inserts a correction in the middle slot when not already listed; `assist::accept` types whole next-word suggestions and whole-word corrections.
- K3: `dynamic_css` adds the `keyboard.corner_radius` rule; `theme: "system"` reads the GTK dark preference. K5 follow-up: `emoji_ui.rs` drives the in-window emoji browser (`EmojiView`/`EmojiAction`, 32-item paging, Top/Category/Favorites/Recent/Kaomoji/Search, skin-tone cycle, favorite mode); search reuses the letters page as a query editor with `emoji_query_active` consuming text/control keys and never logging query content, and `specs.rs` renders control/emoji/page rows as `KeyKind::Emoji`. K6 follow-up: `specs.rs` filters `visible_texts` with `ClipFilter`/`filter_texts` and adds the Filter key (`KeyboardApp.clip_filter`), shows a paused banner row (`KeyKind::ClipPausedBanner`, clicking resumes) while `clip_store.paused`, and renders OTP rows as `🔑` plus `clipboard_detect::format_otp` grouped digits with the `kibo-key-otp` style. `clipboard.rs` keeps `KeyboardApp.quick_chip` (`kibo_core::clipboard_chip::QuickChip`, 20 s) and refreshes it on every non-paused copy (including a repeat of the newest item, which adds no store entry); `update_quick_chip` labels the hidden `quick_button`/`quick_clear_button` widgets in the toolbar (before the flexible title, so other toolbar buttons keep their coordinates), `quick_paste` takes the fresh copy and types it through `rows::press_text` (OTP text holds digits only), `dismiss_quick` clears it, and the clipboard poller hides it at expiry; logs carry only flags and lengths. K7 follow-up: `settings.rs` adds typing switches, a scrolled grid, `key_spacing` spin row, Reset to defaults and Undo (stack of 20 configs; `kibo settings --undo`; shared `apply_live_window`; row rebuild and window rebuild). K2 close-out: long-press suggestion forget (`assist::forget`, `Usage::forget_word` skipped when learning is off, `dictionary::forget_word`, count-only log).
- Still open: K4 gestures, K8 add-ons, K9 rest; K5 emoji suggestions/font glyph hiding; K6 thumbnails/link cards/swipe delete; K7 settings pages/live preview/search/modified marker (Undo/Reset buttons not clicked in headless tests); K3 JSON layouts/bubble/ripple/split/phone/RTL UI; hardware/touch verification.

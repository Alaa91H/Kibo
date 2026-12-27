# Kibo

Kibo is a virtual keyboard and translator for Linux desktops, written in Rust with GTK4.
It types into the focused application without taking keyboard focus away, follows the active system layout (including Arabic), and runs on Wayland (wlroots) and X11.

[![CI](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml/badge.svg)](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

## Status

Current release: **0.2.0**. See [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) for the full status snapshot and known limitations.

| Milestone | Scope | Status |
|---|---|---|
| Phase 0 | Feasibility spikes for injection, overlay windows, tray, clipboard, input source | Complete |
| M1 | Product core: GTK4 keyboard, Wayland/X11 backends, layout switch, CLI, `doctor`, tray | Complete |
| M2a | Numbers/symbols page, emoji picker, clipboard history | Complete |
| M2b | Control keys: Tab, Left, Right, Delete, plus Up/Down and Home/End/PgUp/PgDn navigation keys | Complete |
| M2c | Translation engine and `kibo translate` CLI | Complete |
| M2d | In-window translation panel (free online services only) with target and source pickers | Complete |
| M3a | Writing aid: local word-completion suggestions (English + Arabic) | Complete |
| M3b | Writing aid: personal dictionary (`kibo dictionary`) merged into suggestions | Complete |
| 0.2.0 | Desktop entry, SVG icon, install script and release tarball integration | Complete |
| Completion plan Phase 0 | Fixed digits rule, injection cancellation on hide/quit, visible warnings for rejected config values | Complete |
| Completion plan Phase 1 | Focusable settings window, number row, modifier row, Fn page | Complete |
| Completion plan Phase 2 | Long-press alternates, modifier keys, Caps Lock, key repeat | Complete |
| Completion plan Phase 3 | Text-editing panel | Complete |
| Completion plan Phases 4–9 | Persistent clipboard history, Hunspell dictionaries, emoji data and kaomoji, translation extras, packaging and desktops, voice input | Partial: clipboard history, emoji/kaomoji data and search engine (`kibo emoji`), clipboard detection (`kibo clipboard detect`) and in-window emoji browser done; Hunspell dictionaries, translation extras, packaging and voice input pending; see [docs/ROADMAP.md](docs/ROADMAP.md) |
| KBoard port (K0–K9) | Plan K0–K9 in [docs/ROADMAP.md](docs/ROADMAP.md): K0 fixes, K1 input-method spike report ([docs/INPUT_METHOD_SPIKE.md](docs/INPUT_METHOD_SPIKE.md)), K2 typing aids, K3 corner radius/system theme, K5 emoji/kaomoji engine, CLI and in-window browser, K6 clipboard detection, filter UI, K7 config export/import/reset and settings controls; [docs/HARDWARE_CHECKLIST.md](docs/HARDWARE_CHECKLIST.md) | License changed to GPL-3.0-only (ADR-0021); K0 and K1 complete; K2/K3/K5/K6/K7 partial; K4/K8/K9 planned. Ported data and behavior listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md); no KBoard source code copied |

## Features

- **Virtual keyboard window** — GTK4 window built from the active XKB layout, with a Shift latch, Backspace/Enter, a drag handle, and `show` / `hide` / `toggle` / `quit` commands over D-Bus (single instance).
- **No focus stealing** — Wayland layer-shell (`keyboard_mode=none`) on wlroots; on X11, `WM_HINTS.input=False`, no `WM_TAKE_FOCUS`, utility/above hints, and the previously focused window is restored after the first map.
- **Text injection** — `zwp_virtual_keyboard_v1` on Wayland, XTest on X11. Typing runs on a background worker thread, so long text does not freeze the window. `kibo hide` and `kibo quit` stop the running injection and drop queued actions. On X11, characters the active layout produces as a single character are sent directly with their key codes; other characters (other scripts, dead keys, ligatures) fall back to a temporary key-code remap. Arabic presentation forms (lam-alef) are decomposed to logical characters, and harakat are sent with Shift.
- **Layout switching** — Sway IPC and X11 XKB groups; the language button switches the system layout, and rows rebuild for the new layout.
- **Digits** — Kibo types and displays only the Latin digits `0`–`9`. Arabic-Indic (٠–٩) and Extended Arabic-Indic/Persian digits are converted before text is stored, shown or typed: keys, suggestions, the translation panel, translation results, the dictionary and clipboard history (on save and on paste). There is no toggle.
- **Pages** — `123` numbers and symbols (fixed Latin digit row `1234567890`), an emoji browser (Top 32, nine categories, favorites, recent, 200 kaomoji, English/Arabic search, skin tones, favorite mode and paging; `kibo emoji` searches the full 1923-emoji data), and clipboard history (pinned items are always saved; unpinned items stay in memory for one hour by default; entries carry type badges for link/OTP/email/phone and a Filter key cycling All/Text/Links/OTP, see Clipboard).
- **Control keys** — Tab, Left, Right, Delete, Up, Down, Home, End, PageUp and PageDown share one navigation row with Esc; Ctrl, Alt and Super sit in the space row next to punctuation, space, period and Enter (KBoard port Phase K0).
- **Long-press alternates and repeat** — holding a key that has alternates opens a bubble without taking focus (for example `. → ، ؟ !`, `ا → أ إ آ`); a small hint marks the first alternate. Space, Backspace, Delete and the arrow keys repeat while held. Configure `long_press.enabled`, `long_press.delay_ms` (150–1500) and custom `alternates` in the settings window or in the config.
- **Modifiers and Caps Lock** — Ctrl, Alt, Super and Shift latch for one key; a double press locks the modifier. Two Shift taps within 400 ms lock Caps Lock; a second Shift tap after more than 400 ms cancels Shift instead of locking it. Hiding or closing the keyboard clears every modifier.
- **Function page** — the `Fn` toolbar button opens F1–F12.
- **Settings window** — the `⚙` toolbar button (or `kibo settings`) opens a separate focusable, scrollable window with three pages: Appearance (margins, always-on-top, theme including `system`, font size, key height, key spacing, corner radius, opacity), Typing (suggestions, learning, autocorrect, double-space period, punctuation spacing, shortcuts, next-word prediction, capitalize sentences, middle-slot correction, nearby-key correction) and Keyboard (number row, long-press switch and delay, alternate symbols). A search field filters rows on all pages by title or setting key and switches to the matching page; an empty search shows all rows and no match (or a tab with no matching rows) shows `No settings match`. A preview label follows the current font size and corner radius live, and a header marker shows `Defaults` or `Modified` with the changed keys in its tooltip. Changes apply at once and save to `config.json`; the window is rebuilt on each open so it shows the current config. Undo steps back through up to 20 saved changes in memory (history resets when Kibo restarts). Config/CLI equivalents: `kibo config export|import|reset|path`, `kibo set ...`, `kibo settings --page appearance|typing|keyboard`, `kibo settings --search QUERY`.
- **Text-editing panel** — the `✏` toolbar button opens a page with word jumps (`Ctrl+Left/Right`), arrows, Home/End, Select (arrows send Shift+arrows), All, Copy, Cut, Paste, Undo, Redo, Backspace, Delete, Up, Down and a Terminal mode that uses `Ctrl+Shift+C/X/V`. Paste converts forbidden digits before `Ctrl+V`, restores the previous clipboard text, and logs `KIBO edit paste mods=... digits_converted=0|1 chars=N`.
- **Translation (online only)** — MyMemory (default) or a LibreTranslate server URL you configure. Network use requires explicit consent. No local translation engine and no model downloads.
- **Translation panel** — toolbar button opens an in-window panel with editable text, target-language and source-language pickers, direction swap, Translate and Close buttons. The result is typed into the focused application.
- **Word suggestions and typing aids** — a fixed three-slot bar above the keys shows up to three completions for the word typed on Kibo, from the built-in English (305 words) and Arabic (280 words) lists, the English and Arabic frequency lists, learned usage words and your personal dictionary; personal words that are not built in come first, then each group is ordered by accepted usage count, corpus frequency, shortest, alphabetical, and Arabic matching folds hamza spelling, `ى`/`ي` and `ة`/`ه`. A proposed correction can sit in the middle slot; opt-in next-word prediction uses the ported English and Arabic n-grams, and the frequency lists rank nearby-key correction and prefix completions. Optional typing aids (KBoard K2): double space becomes `. `, text shortcuts (`omw` → `On my way!`, `brb`, `idk`, `pls`, `thx`, `ty`, Arabic shortcuts), sentence capitalization, and nearby-key correction with Backspace undo. See [Typing aids](#typing-aids-kboard-port-k2).
- **Personal dictionary** — `kibo dictionary` adds, removes, imports, exports and resets your own words in a local file that feeds the suggestion bar.
- **CLI** — `kibo doctor [--json]` reports platform capabilities as `supported`, `partial` or `unsupported` with a reason for each feature.
- **Bilingual UI** — Arabic and English interface strings.

## Architecture

| Path | Contents |
|---|---|
| `crates/kibo-core` | Pure logic: keysyms, XKB layout, config, pages, clipboard history, translation helpers, word suggestions, personal dictionary |
| `crates/kibo-platform` | Linux integration: injection (Wayland vkbd, X11 XTest), capability probe and doctor, input source adapters, clipboard watchers, network translation providers, tray |
| `crates/kibo-app` | The `kibo` binary: GTK4 window, pages, Shift, language button, translation panel, suggestion bar, drag, i18n |
| `spikes/` | Phase 0 feasibility prototypes and test harnesses (not part of the product workspace) |
| `docs/` | Project status, architecture, roadmap, decisions, session log |
| `packaging/` | Desktop entry and scalable SVG application icon |
| `scripts/` | Environment setup, checks, install script and integration test suites |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for details.

## Build and run

Requirements: Linux with Rust stable, GTK 4.14+, `libxkbcommon`, Wayland and X11 development libraries, and `gtk4-layer-shell` 1.3.0. Ubuntu 24.04 does not package `libgtk4-layer-shell-dev`, so the helper script builds it from source. On Windows, use WSL2 with Ubuntu 24.04.

```bash
# One-time environment setup (root required, WSL2 Ubuntu 24.04)
sudo bash scripts/wsl-provision.sh
sudo bash scripts/wsl-install-layer-shell.sh

# Full check: formatting, Clippy with warnings denied, unit tests, debug build
bash scripts/check-product.sh

# Build and run
cargo build -p kibo-app
./target/debug/kibo
```

### Install for the current user

The release tarball contains the `kibo` binary, `README.md`, `CHANGELOG.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, the desktop entry, the SVG icon and the `share/kibo/data` files (word lists, emoji/kaomoji data and dictionaries). After a release build you can also install from the repository:

```bash
bash scripts/install.sh --binary target/release/kibo
```

This installs `kibo` to `$PREFIX/bin` (default `~/.local/bin`), the desktop entry to `$PREFIX/share/applications/io.github.alaa91h.Kibo.desktop` and the icon to `$PREFIX/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg`. Set `PREFIX` to another prefix if needed. From a release tarball, copy `kibo` into `~/.local/bin` and the contents of its `share/` directory into `~/.local/share/`.

### Commands

| Command | Purpose |
|---|---|
| `kibo` / `kibo show` | Show the keyboard (starts the single instance if needed) |
| `kibo hide` / `kibo toggle` / `kibo quit` | Hide, toggle or quit the running instance over D-Bus |
| `kibo doctor [--json]` | Report platform capabilities and feature status with reasons |
| `kibo translate ...` | Translate text through the configured online provider |
| `kibo dictionary list\|add WORD\|remove WORD\|import FILE\|export FILE\|reset\|path` | Manage the local personal dictionary used by word suggestions |
| `kibo clipboard list\|add TEXT\|pin N\|unpin N\|delete N\|clear-unpinned\|search QUERY\|export FILE\|import FILE\|expiry N\|pause on\|off\|persist on\|off\|path` | Manage the clipboard history: pinned items are always saved, `persist on` also keeps unpinned items on disk |
| `kibo clipboard-window [--close]` | Open the focusable clipboard manager window in the running instance, or close it |
| `kibo settings [--close]` / `kibo settings --undo` / `kibo settings --page NAME` / `kibo settings --search QUERY` | Open the settings window in the running instance (optionally on a page or with a search filter), close it, or undo the last saved settings change; an unknown page fails with exit code 1 |
| `kibo set <key> <value>` | Change one setting (for example `kibo set number_row on`, `kibo set font_size 18`, `kibo set key_height 56`, `kibo set key_spacing 8`, `kibo set corner_radius 16`; typing keys: `double_space`, `punctuation_spacing`, `shortcuts`, `next_word`, `capitalize`, `middle_correction`, `nearby_correction`) and save it; an unknown key or invalid value prints an error on stderr and exits with status 1 |
| `kibo emoji search QUERY [--limit N]` / `kaomoji QUERY [--limit N]` / `recent` / `favorites` / `favorite EMOJI` / `skin EMOJI N` | Search the ported emoji and kaomoji data (English and Arabic keywords), manage favorites/recent/skins in `emoji-user.json` (0600) |
| `kibo clipboard detect TEXT` | Classify text as `text`, `link`, `otp`, `email` or `phone` and print its badge |
| `kibo config export FILE` / `import FILE` / `reset` / `path` | Export, import, reset or locate `$XDG_CONFIG_HOME/kibo/config.json` (reset writes defaults) |
| `kibo --version` | Print the version (release builds take it from the git tag) |

### Pages

The toolbar has buttons for `123` (numbers and symbols), `😀` (emoji browser), `📋` (clipboard history), `Fn` (F1–F12), `✏` (text-editing panel), `⚙` (settings window) and the language button; pressing an open page button returns to the letters page.

- **Text-editing panel** — word jumps, arrows (Shift+arrows in Select mode), Home/End, Select, All, Copy, Cut, Paste, Undo, Redo, Backspace, Delete, Up, Down, space and Enter. Terminal mode sends `Ctrl+Shift+C/X/V`. Paste converts Arabic-Indic digits to Latin digits before `Ctrl+V` by placing the converted text on the clipboard, and restores the previous clipboard text after 900 ms.
- **Settings** — a separate focusable GTK window; every change is validated, applied immediately and saved to `config.json`.

- **Clipboard** — entries are classified as text, link, OTP, email or phone (`kibo_core::clipboard_detect`); the clipboard page and manager labels prepend a short badge, the clipboard page has a Filter key cycling All → Text → Links → OTP, and `kibo clipboard detect TEXT` prints the classification. OTP entries show a lock badge with grouped digits (`🔑 654 321`) in a monospace accent style. A fresh copy shows a quick-paste chip in the toolbar for 20 seconds (plain text summary or the OTP code, plus `✕` dismiss); clicking it types the fresh copy (OTP pastes only digits) and hides it, clicking `✕` hides it without typing. While saving is paused the clipboard page shows a `⏸ New copies are not being saved` banner; clicking the banner or Resume starts saving again. `kibo clipboard pause on|off` changes the store file, so an already-open page shows that change after its next refresh (switching pages or pressing a page control); the page Pause button and banner update at once. A repeat copy of the newest item adds no new store entry but still refreshes the quick-paste chip. No thumbnails, link cards or swipe delete yet. Watched without focus through `wlr-data-control` on Wayland or XFixes on X11. Pinned items are always saved to `$XDG_DATA_HOME/kibo/clipboard.json` (owner-only 0600) and stay until unpinned or deleted. Unpinned items stay in memory for one hour by default and expire after that; `kibo clipboard persist on` opts in to keeping unpinned items on disk without that one-hour expiry (`persist off` removes them from disk again). The file is encrypted at rest with ChaCha20-Poly1305; the random key lives next to it in `clipboard.key` (0600). There is no item-count or length limit in the store, newest first, without duplicates; Arabic digits are stored and typed as Latin digits. The clipboard page shows pinned items first (with a 📌 mark), then the newest items (up to 12 rows). The page has Pause/Resume, Clear unpinned (two clicks confirm) and Manage; holding an entry opens Pin/Unpin and Delete. The Manager window (the `Manage` button or `kibo clipboard-window`) is a separate focusable GTK window with a search entry, a list of pinned items first and then newest items, an editor for the selected item, and buttons for Save edit, Add pinned, Pin/Unpin, Delete, Clear unpinned and Close; it lists up to 200 rows, every action reloads and saves the store and refreshes the clipboard page, and `kibo clipboard-window --close` closes it. Offers that carry the KDE password-manager hint (`x-kde-passwordManagerHint`) are skipped and never stored or shown (checked in the Wayland MIME list and the X11 `TARGETS` list). The watchers have no size cap: long text and X11 `INCR` transfers are read whole, and a transfer must finish within a timeout (Wayland 10 s, X11 `INCR` 10 s); `kibo clipboard` lists, pins, deletes, searches, exports, imports, pauses/resumes the history and sets optional expiry in days for unpinned items (`kibo clipboard expiry N`, 0 turns it off; pinned items never expire). Clicking an entry types its text in the background; multi-line text sends Enter between lines and turns tabs into spaces.
- **Emoji** — the in-window emoji page is a browser over the ported data (1923 emoji, 200 kaomoji): `Top` (32 curated emoji), `Cat` (cycles the nine Unicode categories), `★` favorites, `🕘` recent, `ツ` kaomoji, `🔍` search (uses the letters page to type an English or Arabic query, then shows emoji results with kaomoji fallback), `Skin` (cycles default, light, medium-light, medium, medium-dark, dark and stores the tone per emoji), `Fav` (toggles favorite mode: while on, shown as `Fav✓`, picks toggle favorites instead of typing; leaving the emoji page or hiding resets it), and `‹`/`›` paging (32 per page). Favorites, recent and skin tones persist in `emoji-user.json` (0600). Still open: emoji suggestions while typing and hiding glyphs the font does not support.
- **123** — Western digits and ASCII symbols with `⌫` on the third row, plus space and `⏎`.

### Control keys

The navigation row on the letters page only (row 4, or row 5 when the number row is shown): `Esc`, `⇥` (Tab), `←` (Left), `→` (Right), `⌦` (Delete), `↑` (Up), `↓` (Down), `Home`, `End`, `PgUp` (PageUp) and `PgDn` (PageDown). They are sent as real key events through the same path as `⌫` and `⏎` (Wayland keymap `us`, X11 XTest), so they work while focus stays in the application. Key repeat is not implemented yet.

### Word suggestions

A three-slot bar above the keys is always present inside the window (empty slots are insensitive) so the window height never changes. Suggestions come from the built-in local word lists (305 English, 280 Arabic words) in `data/en_words.txt` and `data/ar_words.txt`, the English and Arabic frequency lists, learned usage words and the personal dictionary, with no network access, no keystroke log and no reading of the target application. Kibo reads the files at run time from `$KIBO_DATA_DIR` when set, else a `data` folder next to the app, else `<prefix>/share/kibo/data`; a file is used only when it is a regular file of at most 1 MiB with 1–5000 valid words of 2–40 letters, and otherwise the copy built into the app is used. `scripts/install.sh` installs the files.

- A small built-in profanity filter (20 English and 10 Arabic stems plus short suffixes such as `s`, `ing`, `ه`, `ات`, with separate Latin and Arabic letter checks) works with the suggestion normalization: filtered words are never suggested and `kibo dictionary add` or `import` refuses them with an error. Unrelated words (`class`, `assassin`, `pissarro`, `dicker`, `كتاب`, `زبون`, `ديك`) are allowed, but the list is illustrative and does not cover every compound or form. Words that mix Arabic and Latin letters are refused by dictionary normalization.
- Prefix length is at least 2 characters; up to 3 suggestions are shown. Personal words that are not in the built-in word list come first, then built-in and frequency-list words; inside each group words with a higher accepted-usage count come first, then higher corpus frequency (`en.freq`/`ar.freq`), then shortest, then alphabetically. The frequency lists add common completions outside the small built-in lists, and the profanity filter applies to all candidates.
- **Learned usage**: each word you accept from the bar adds one count for that word in `$XDG_DATA_HOME/kibo/usage.txt` (default `~/.local/share/kibo/usage.txt`, owner-only 0600, at most 5000 words). Only the accepted word and its count are stored, never typed text or keystrokes. Turn learning off with the "Learn accepted words" switch in settings or `keyboard.learning: false`; Kibo then neither reads nor writes this file. Only regular files up to 1 MiB are read; a damaged or oversized file is ignored and left unchanged.
- Latin text is matched case-insensitively; Arabic matching folds hamza forms (`أ إ آ ٱ` → `ا`, `ؤ` → `و`, `ئ` → `ي`), folds alef maqsura into yeh (`ى` → `ي`) and teh marbuta into heh (`ة` → `ه`), and ignores harakat and tatweel while keeping the original spelling for display and insertion.
- Examples: `hel` → `help`, `hello`, `hell`; `th` → `the`, `that`, `this`; `مرح` → `مرحبا`, `مرحلة`, `مرحى`; `شك` → `شكرا` (frequency list); `ان` → `أنا`; `علي` → `على`; `مدرسه` → `مدرسة`.
- Accepting a suggestion types only the missing letters through the normal injection path (no clipboard and no Enter). The suffix follows the typed case: `Hel` + `hello` → `Hello`, `HEL` + `hello` → `HELLO`, mixed case `hEL` gives `hELlo`. When the typed letters differ from the suggestion only in Arabic spelling (hamza forms, `ى`/`ي` or `ة`/`ه`), accepting erases the typed word and types the suggestion (`ان` + `أنا` → `أنا`, `علي` + `على` → `على`).
- The tracked word comes from Kibo key presses only; it ends on space, punctuation, emoji, control keys, page changes, layout changes, opening or closing the translation panel, and after 5 seconds without typing. After that timeout suggestions stay off until the next space or punctuation, so typing the tail of a word (`somethe` → `the`) never starts suggestions or inserts a suffix built from part of a word. Backspace over an Arabic diacritic removes only the mark.
- Long-press a suggestion (when `long_press.enabled` is true, using at least a 300 ms delay) to forget it: Kibo removes the learned usage count for that word and the word from the personal dictionary, shows `Forgotten:` or `Not a learned word`, logs only the removed counts (`KIBO suggest forgotten usage=N dictionary=0|1`) and types nothing. A short click still accepts the suggestion. With `keyboard.learning` off, the usage file is not read or written by the forget action either.
- **Punctuation spacing (on by default)** — typing `. , ! ? ; :` or Arabic `، ؛ ؟` right after a word and one space replaces the stray space with the mark plus one space (`hi .` → `hi. `). It also tidies the automatic space left by the double-space period (`hi  ` → `hi. `, then `!` → `hi.! `). It does nothing at sentence start, after two spaces or when `kibo set punctuation_spacing off` (or the "Punctuation spacing" switch in settings) turns it off.
- Set `keyboard.suggestions` to `false` in the configuration to disable the bar, and `keyboard.learning` to `false` to stop learning accepted words (both have switches in the settings window; `kibo set suggestions off` and `kibo set learning off` also work).
- **Autocorrect (off by default)** — set `keyboard.autocorrect` to `true` (the "Autocorrect" switch in settings or `kibo set autocorrect on`) to fix a word from a small typo table when you type a space or separator (`. , ! ? ، ؛ : ;`). The table has 16 English and 15 Arabic entries, for example `teh` → `the`, `adn` → `and`, `thier` → `their`, `هاذا` → `هذا`, `مدرسه` → `مدرسة`, `كلمه` → `كلمة`, `انا` → `أنا`. Real words, names and unlisted words (`dog`, `red`, `car`, `علي`, `كاتب`, `حالكم`) stay as typed; Arabic words with diacritics are left alone; Latin case is kept (`Teh` → `The`, `TEH` → `THE`). One immediate Backspace (within 5 seconds) restores the typed word and removes the separator; any other key, hide, page or layout switch, settings change, edit-panel use or translation insertion ends that undo. Typing the same separator again corrects the word again.

### Typing aids (KBoard port K2)

The English frequency list (`data/dictionaries/en.freq`, ~94k words) and n-gram table (`en.ngram`) are ported from KBoard; the Arabic frequency list (`ar.freq`, top 40k folded entries) and n-gram table (`ar.ngram`, stock character names excluded) are built by `scripts/build-ar-data.py` from the same open sources (FrequencyWords and Tatoeba). Build steps, snapshot checksums and licenses are in `data/dictionaries/SOURCES.md` and `THIRD_PARTY_NOTICES.md`; all four parse at app startup (`kibo_core::freq::warm`) so the first completion, correction or prediction does not delay a keystroke. The flags live in the `typing` config section and can be changed with `kibo set`:

- **Double space** (`double_space_period`, on by default): pressing space twice after a word replaces the first space with `. `; the action is logged as `KIBO typing double_space=true`.
- **Shortcuts** (`shortcuts`, on by default): a completed word followed by a space expands `brb` → `Be right back`, `idk` → `I don't know`, `omw` → `On my way!`, `pls` → `Please`, `thx` → `Thanks`, `ty` → `Thank you`, and Arabic `انشاءالله`, `الحمدلله`, `ماشاءالله`; an immediate Backspace restores the typed shortcut (`KIBO shortcut from=... to=... inserted=true`).
- **Sentence capitalization** (`capitalize_sentences`, off by default): the first Latin lowercase letter after `.`, `!`, `?` or `؟` becomes uppercase.
- **Next-word prediction** (`next_word`, off by default): after a space the bar suggests the next word from the n-gram data for English (`thank` → `you`) and Arabic (`شكرا` → `على`, `السلام` → `عليكم`); clicking types the whole word. Arabic context matching folds hamza forms, `ى`/`ي`, `ة`/`ه` and harakat.
- **Middle correction** (`middle_correction`, on by default): the proposed correction goes in the middle suggestion slot when it is not already a completion.
- **Nearby-key correction** (`nearby_correction`, on by default): when autocorrect is on, a word completed by a separator is fixed from one-key neighbors or an adjacent transposition using the English or Arabic frequency list (`wrold.` → `world.`, `السلما.` → `السلام.`) with the folded Arabic word list as a fallback (`مدرسه` → `مدرسة`); Backspace within 5 seconds restores the typed word (`KIBO autocorrect ...`). Words already known to the frequency list and the profanity filter are respected; words with Arabic diacritics are left alone.

KBoard port K4 (swipe typing, space-bar cursor, swipe Backspace), K8 (sounds, gamepad, voice, GIFs), Hunspell dictionaries and the remaining K3/K5/K6/K9 parts (emoji suggestions/font glyph hiding, clipboard thumbnails/link cards/swipe delete, JSON layouts/bubble/ripple/split/RTL UI) are not implemented yet; see [docs/ROADMAP.md](docs/ROADMAP.md).

### Personal dictionary

`kibo dictionary` manages a local list of your own words for the suggestion bar, stored at `$XDG_DATA_HOME/kibo/dictionary.txt` (default `~/.local/share/kibo/dictionary.txt`), one word per line, sorted and readable only by you.

```bash
kibo dictionary add Kibology
kibo dictionary list
kibo dictionary remove Kibology
kibo dictionary import words.txt
kibo dictionary export words.txt
kibo dictionary reset
kibo dictionary path
```

- Words may use ASCII Latin or Arabic letters only, one script per word (mixed words such as `fuckش` are refused), must be 2–40 characters and must pass the profanity filter; a refused word is reported and the dictionary is not changed (imports check every line first). Latin words are stored lowercase; Arabic diacritics and tatweel are removed; imports validate every line before changing anything.
- Personal words are merged with the built-in lists from `data/` under the same matching and duplicate rules (prefix of at least 2 characters, up to 3 suggestions, with the same Arabic folds); personal words that are not built in rank before built-in words, and each group is ordered by accepted usage count, then corpus frequency, then shortest, then alphabetical.
- The file is re-read on each suggestion refresh, so changes made with the CLI apply without restarting the app. Only explicit commands change the dictionary; Kibo never learns from typed text.

Autocorrect is optional and off by default; the profanity filter is always on for suggestions and the personal dictionary. Grammar checking and spell checking are not implemented yet. The usage file is only read for ranking; Kibo has no command to view or clear it yet.

### Translation

Translation uses free online services only: **MyMemory** (default, no API key) or a **LibreTranslate** server URL that you configure. There is no local translation engine and no model download. Network providers never send anything without explicit consent: set `translation.network_consent` to `true` in the configuration (persistent consent), or pass `--allow-network` for one CLI call. Setting `"provider": null` disables translation with a clear message.

**In-window panel** — the `🌐` toolbar button opens a panel with source and target language buttons, an editable text buffer, and Translate and Close buttons. While the panel is open, key clicks edit the panel buffer instead of the focused application; Shift still latches and shifted keys edit the buffer like normal keys. `⏎` or Translate sends the text to the configured service on a background thread and types the cleaned result into the focused application without pressing Enter and without touching the clipboard. The panel requires `translation.network_consent=true` and shows a clear message on any error. Editing the text, changing the source or target, or swapping direction cancels an in-flight request; closing the panel discards any late reply. The target button (`→ XX`) opens a 16-language picker page and saves the choice in `config.json`; the source button (`Auto →` or `XX →`) opens the same page in source mode with an `Auto` key for local detection and saves the chosen source. The swap button (`⇄`) switches the translation direction, clears the buffer and fails with a clear message when the source cannot be determined. Language search, preview and undo are not implemented yet.

**Command line**

```bash
# Free default provider MyMemory (no API key; requests split at 450 bytes; consent required)
kibo translate --allow-network --to ar "Hello world"

# Custom LibreTranslate server (HTTPS for remote hosts; HTTP only for localhost)
kibo translate --provider libretranslate --url https://translate.example --allow-network --to en "مرحبا بالعالم"

# Text from stdin, JSON output with provider and languages
printf 'نص من لوحة' | kibo translate --provider mymemory --allow-network --to en --json
```

- The `auto` source detects Arabic versus Latin script locally only; any other script needs `--from`.
- Any network provider needs explicit consent: `--allow-network` for the current call or `translation.network_consent=true` in the configuration. Without it, the command refuses before sending any request.
- Replies are treated as untrusted data: newlines become spaces, control characters are removed, whitespace is collapsed, the output is capped at 5000 characters, the timeout is 8 seconds, and HTTP redirects are refused. No translation history is stored.
- `doctor` reports `translation` as `partial` (online services only, no local engine).

## Configuration

`$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`). All fields are optional:

```json
{
  "keyboard": {
    "side_margin": 24,
    "bottom_margin": 24,
    "always_on_top": true,
    "layout_override": null,
    "suggestions": true,
    "learning": true,
    "autocorrect": false,
    "number_row": false,
    "key_height": 44,
    "key_spacing": 4,
    "corner_radius": 8,
    "theme": "dark"
  },
  "typing": {
    "double_space_period": true,
    "punctuation_spacing": true,
    "capitalize_sentences": false,
    "shortcuts": true,
    "next_word": false,
    "middle_correction": true,
    "nearby_correction": true
  },
  "translation": {
    "provider": "mymemory",
    "libretranslate_url": null,
    "source": "auto",
    "target": "en",
    "network_consent": false
  }
}
```

- `side_margin`, `bottom_margin` — initial position (layer-shell margins on Wayland, starting position on X11).
- `always_on_top` — applies on X11 (`_NET_WM_STATE_ABOVE`); on Wayland the window always sits in the `top` layer.
- `layout_override` — XKB layout name used instead of the system layout (for example `"ara"`).
- `number_row` — show the fixed Latin number row `1234567890` (default `false`).
- `theme` (`dark`, `light` or `system`), `font_size` (10–32), `key_height` (32–64, default 44), `key_spacing` (0–16, default 4), `corner_radius` (0–24, default 8), `opacity` (40–100) — appearance; applied at once. `key_height` changes the height of every key and of the keyboard window; `key_spacing` sets the gap inside and between key rows; `corner_radius` sets key/chip/suggestion corner radius; `system` follows the GTK dark-theme preference.
- `typing` — KBoard K2 typing aids: `double_space_period` (default `true`), `punctuation_spacing` (default `true`), `capitalize_sentences` (default `false`), `shortcuts` (default `true`), `next_word` (default `false`), `middle_correction` (default `true`), `nearby_correction` (default `true`).
- `alternates` — custom long-press alternate lists per key label (for example `{"a": ["à", "á"]}`); digits move to the top row when `number_row` is off.
- `long_press.enabled` (default `true`) and `long_press.delay_ms` (150–1500, default 400) — long-press bubble.
- `suggestions` — show the word-suggestion bar (default `true`).
- `translation` — settings for the CLI and the panel: `provider` (`mymemory`, `libretranslate`, or `null` to disable), `libretranslate_url`, `source` (`auto` or a language code), `target`, and `network_consent` (default `false`).

Loading is lenient per field: an invalid value (for example `"target": "arabic"` or a negative margin) falls back to the default for that field while every valid field is kept; a file that is not valid JSON still reports an error. Settings changes and language choices in a running Kibo re-read `config.json` before saving, so a manual edit made while Kibo runs survives the next save. The keyboard shows a warning in its status line that names the rejected fields and logs `KIBO config warnings=<count> fields=<list>`; `kibo translate` prints the same warnings on stderr. Saving is atomic (temporary file then rename), validates values, keeps unknown top-level fields, and refuses to overwrite a corrupt configuration file.

## Testing

```bash
bash scripts/check-product.sh     # fmt, clippy -D warnings, unit tests, debug build
bash scripts/check-spikes.sh      # Phase 0 spikes: fmt, clippy, tests
bash scripts/test-m1-sway.sh      # headless Sway end-to-end suite
bash scripts/test-m1-x11.sh       # Xvfb + Openbox end-to-end suite
bash scripts/test-translate.sh    # translation CLI against a local mock server
```

Integration suites need a prepared WSL2 Ubuntu 24.04 environment with Sway, grim, wl-clipboard, xdotool, Xvfb, Openbox and xclip. They write logs to `target/test-logs/` (ignored by git). Results of the latest run are summarised in [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md).

## Platform support

| Environment | Injection | No-focus window | Layout switch | Tray | Clipboard | Status |
|---|---|---|---|---|---|---|
| Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell (`top`, `keyboard_mode=none`) | Sway IPC | StatusNotifierItem (mock watcher tested) | `wlr-data-control` | Verified (simulated) |
| X11 | XTest | `WM_HINTS.input=False`, ABOVE, UTILITY; first-map focus restore; hide via ICCCM iconify | XKB groups | StatusNotifierItem (mock watcher tested) | XFixes CLIPBOARD (`INCR` supported) | Verified (simulated) |
| GNOME Wayland | Not implemented (RemoteDesktop portal / libei needed) | — | — | — | partial | Unverified |
| KDE Wayland / Hyprland | Not implemented | — | — | — | — | Unverified |

"Verified (simulated)" means tested in WSL2 with a headless compositor (Sway 1.9) or Xvfb + Openbox. Real desktop sessions, physical keyboards, real tray hosts and touch screens are not verified yet.

## Releases

The version number comes only from git tags of the form `vMAJOR.MINOR.PATCH`. On a tag push, the CI workflow derives the version from the tag, sets the workspace package version, builds the release binary, verifies `kibo --version`, packages a tarball with the binary, documentation, desktop entry, icon and a SHA-256 checksum, and publishes a GitHub release. See [CHANGELOG.md](CHANGELOG.md).

## Documentation

- [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) — status, verification results and known limitations
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — components, data flow and platform details
- [docs/ROADMAP.md](docs/ROADMAP.md) — completed and planned work
- [docs/DECISIONS.md](docs/DECISIONS.md) — accepted design decisions
- [docs/SESSION_LOG.md](docs/SESSION_LOG.md) — development log
- [CHANGELOG.md](CHANGELOG.md) — release history
- [AGENTS.md](AGENTS.md) — repository guidelines

## License

GPL-3.0-only. See [LICENSE](LICENSE). Kibo ports features and data from KBoard (GPL-3.0-only); see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

# Changelog

All notable changes to Kibo are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release versions are derived only from git tags named `vMAJOR.MINOR.PATCH`; the workspace keeps `0.0.0` until the release pipeline sets it from the tag.

## [0.5.0] - 2026-12-31

Kibo 0.5.0 expands the keyboard into a fuller writing workspace: Arabic writing styles, voice input, a sticker gallery, richer GIF and clipboard workflows, a rebuilt translation bar, a configurable desktop toolbar, flexible layout options, and a polished desktop and Android interface.

### Added

- **Arabic writing styles:** 13 `keyboard.arabic_style` values — `off`, `tashkeel_dense`, `tashkeel_quranic`, `tashkeel_light`, `arabizi_digits`, `arabizi_letters`, `elongated`, `ornate_roses`, `ornate_stars`, `ornate_quran`, `dialect_egyptian`, `dialect_gulf` and `dialect_levantine` — with a dedicated keyboard style key and active-style badge. Character styles transform each key press; ornate frames and dialect word maps rewrite completed words on space, punctuation or Enter; Backspace removes a fully styled letter unit with all its combining marks.
- **Voice input:** a desktop toolbar microphone button, real microphone capture through WinMM waveIn on Windows and existing PipeWire/PulseAudio/ALSA recorders on Linux, a live waveform from the actual input level, live transcript insertion into the focused window, recording that keeps running across keyboard pages with a persistent listening status, and a Voice settings section to choose the primary `tiny`, `base` or `small` model, download any model and install the official whisper.cpp CLI in one click (Windows, SHA-256 verified, atomic folder swap).
- **Sticker gallery:** a local sticker tab inside the emoji bottom bar for PNG, GIF, WebP, JPEG and BMP images, filled from a multi-select picker, pasted clipboard images or image paths, dragged files (including Windows `CF_HDROP` drops) and the `kibo/stickers` data folder; picking a sticker copies the image and sends one paste chord.
- **Clipboard edit card and scrolling:** editing any clipboard entry opens a rounded dark card above the keyboard with an underlined field, Save/Cancel and a movable cursor. Buttons are reachable with the keyboard or pointer; long text scrolls by drag, mouse wheel and arrow/page keys. The clipboard page drops the old bottom bar and scrolls the full page by drag, wheel or arrow/PageUp/PageDown keys; a low-level physical keyboard hook consumes those keys only while the clipboard page is open.
- **GIF search and copying:** multi-provider GIF support (KLIPY, GIPHY, Tenor and a custom endpoint), a Custom GIF endpoint field in settings and `kibo set gif_endpoint URL` with HTTPS-or-localhost validation, provider-aware cache clearing, localised search suggestions for every interface language, asynchronous preview thumbnails, and picking a GIF downloads the original file (10 MB cap, 15 s timeout, GIF signature check). On Windows the animated GIF and its link are copied together with a short clipboard-open retry, a visible localised «Copy GIF» status and tooltip, a localised failure message and link-only fallback; temporary GIFs are removed after one day.
- **Desktop toolbar editor:** `keyboard.toolbar_items` and a settings editor to show, hide and reorder toolbar buttons, with the default eight-icon bar (grid, expand, clipboard, text edit, translate, voice, emoji, settings) and optional Fn and phone keys.
- **Layout and window options:** letter arrangements (Auto, QWERTY, QWERTZ, AZERTY, Dvorak, Colemak, Arabic keyboard, Arabic alphabetical) applied to every Latin-script and Arabic-script keyboard while keeping extra letters; show-on-input modes (`always`, `text`, `touch`) with periodic Windows foreground text-field detection; optional close on physical keyboard input (`hide_on_physical_key`, off by default, ignoring injected Kibo keys); above-taskbar placement on Windows (default) and a preference to overlap the taskbar; expanded full-width mode up to 40% of screen height anchored at the bottom centre, toggled from the toolbar or by dragging the top corners.
- **Desktop pages:** Gboard-style clipboard manager with header pills (manage, pause, clear, filter), title, pinned and recent two-column text cards, empty-state row, paging footer, utility row and a long-press menu (Paste, Pin/Unpin, Edit, Delete); text-editing page with a spanning grid of tall Left/Right chevrons, Up/Select/Down, All/Copy/Paste and Home/End/Backspace; shared emoji/kaomoji/GIF search bar, category tabs or chips, 8×4 emoji and 4×4 kaomoji grids, and a bottom bar with letters, kaomoji, stickers, emoji, GIF and Backspace keys. Non-letter pages close with the top-left X and grow the window upward, then return to the configured letter size.
- **Android Gboard pages:** local persistent clipboard history (`KiboClipboardStore`) with pin, delete, long-press menu, pause and inline edit; text-editing arrow page; emoji picker with search, recents and categories; kaomoji categories; localised strings and bundled emoji/kaomoji assets (`KiboEmojiData`, `KiboStrings`); double-tap Shift Caps Lock and improved toolbar/page handling.
- **Translation bar:** rounded two-pill design with native language names, a circular send button, editable caret with click placement and cursor/Home/End/Delete editing, a typing-target switch that keeps the bar open while typing into the focused application, automatic consent when the source language is selected, and no blocking consent prompt. Arabic-script interfaces keep the bar right-to-left while Latin text stays left-to-right.
- **Keyboard features and settings:** double-tap Shift Caps Lock on desktop and Android with a combined shift glyph; Arabic layouts include Shift; tashkeel marks on the Arabic dot key; a settings window that opens above other windows with search, modified markers, Undo, Reset, per-row reset icons, colour pickers, Voice and GIF sections, letter-layout choices, show-on-input choices and the toolbar editor; key text and hint size defaults increased (font 22 px, hint 13 px); colour emoji flags registered for Pango and platform colour emoji fonts resolved on Windows and macOS; key sounds fixed on Windows.
- **Release and documentation:** single GitHub Actions workflow with current action releases and Inno Setup 7.1.1, tag-only version derivation, release notes generated from the matching `CHANGELOG.md` section, and updated project documentation.

### Changed

- Desktop defaults: unified 461×350 window height with a 350 px minimum shared by all pages, key height 34 px, font size 22 px, hint size 13 px, system theme/language by default, and dark Gboard palette when dark mode is active. Arabic layouts use 11/11/10 letter rows with Shift and Backspace.
- Clipboard pages, emoji/kaomoji/GIF pages and translation bar now follow right-to-left start alignment where the interface language is RTL, while key rows remain explicitly left-to-right on every system locale.
- Window height and position are restored to the configured compact size when leaving expanded mode, showing from hidden/minimized state or changing key/window size; secondary overlays re-anchor above the keyboard.
- The CLI and settings accept `kibo set gif_endpoint URL`; provider, key or endpoint changes clear cached GIF results.

### Fixed

- Word styles applied on space no longer trigger the double-space period rule in the same key press; a second space still produces `. ` as expected.
- Backspace under tashkeel styles deletes the base letter together with all trailing combining marks using the raw word buffer, not only the last mark.
- Windows voice input keeps recording past the first 0.6 s: returned WinMM buffers clear only `WHDR_DONE`, keep `WHDR_PREPARED`, reject failed requeues and reject silent recordings instead of sending silent fragments to whisper.cpp.
- Reopening the settings window after closing it no longer crashes the app: the topmost guard timer forgets its GLib source id and closing the window cancels it.
- Windows sticker drops from Explorer work with `CF_HDROP` payloads (UTF-16 and ANSI `DROPFILES`), and drag enter/motion return COPY so crossing keys does not reject the drop.
- Leaving expanded mode returns the window to the compact configured size at the bottom centre on Windows; dragging a top corner while expanded starts from the compact size.
- Clipboard context menu is placed above the keyboard window on Windows; page arrows and indicators stay left-to-right on Arabic RTL keyboards; page titles, section labels and clipboard cards align to the RTL start side; clipboard edit starts from the existing entry text and preserves save errors and light-theme colours.
- Key rows are packed left-to-right under RTL system locales.
- Shift double-tap locks Caps Lock reliably by handling Shift on release instead of collapsed `GtkButton::clicked` signals.
- Color emoji render on Windows and macOS through the platform colour emoji font, and emoji stay visible when no checker font is available.
- Android emoji search maps Arabic query words to English keywords; Home/End falls back to `InputConnection.setSelection`; emoji data loads on first open; unused view scaffolding and per-frame popup paints were removed; Android key taps compare pressed row/column instead of object identity.
- Repository warnings: removed unused `mut` and Linux-only fields, trimmed cargo-deny allowances and skipped the duplicate `zruntime 0.2.5` ban warning, renamed Flatpak vendored `cargo/config` to `config.toml`, and cleared Android `javac -Xlint:all` deprecation warnings.

## [0.4.0] - 2026-12-31

Kibo 0.4.0 introduced the unified Gboard-inspired dark design on desktop and Android, added keyboard window and key dimension settings, expanded translation editing, and fixed Android setup, focus handling and Flatpak packaging.

### Added

- Shared dark Gboard design: black background, rounded dark keys (`#1e1e22`), white labels, teal special keys (`#3d5a63`), wider language-labelled Space bar, pill-shaped bottom keys and light-blue (`#9ad9f7`) selections.
- Compact six-icon top toolbar shared by desktop and Android (grid, clipboard, cursor, translate, emoji, settings), mirrored in Arabic-script layouts.
- Two Gboard-style symbol pages on desktop and Android with the 1–0 row, Backspace and letters return key; 1–0 number row on letter pages; comma long-press 8×2 symbol card.
- Desktop keyboard window size settings `keyboard.window_width` and `keyboard.window_height`, key width scale and height range, larger key text defaults.
- Translation input caret with click placement, blinking caret, cursor/Home/End/Delete editing and a typing-target button.
- Custom Cairo toolbar icons, tooltips and accessible labels.
- Android `MainActivity` launcher setup screen, Arabic resources, application icon and visual left-to-right Arabic rows.

### Changed

- Compact defaults: dark Gboard palette, number row on, new-line key off, 461 px width and 34 px key height; six-icon toolbar replaces the earlier private-mode, Fn, phone, language, hide and quick-paste buttons.
- Android launcher colours, emoji toolbar visibility switch, `↵` new-line glyph, compact translation bar width, shared `window_metrics` sizing helper and 75-locale translations for new strings.
- Release tooling consolidated into one CI workflow, Inno Setup 7.1.1, a reusable Windows installer smoke test and refreshed `Cargo.lock` (zbus 6.11.0).

### Fixed

- Flatpak offline builds after the dependency refresh; Android edge-to-edge insets; localized Android Space and letters labels; Android 14+ launcher crash and persistent local debug signing key.
- Windows always-on-top promotion and periodic re-assert; removed keyboard margins and bottom strips; translation caret placement for LTR/RTL; window re-anchoring after size changes; long-press selection shape; Android key taps on every page; X11 overlay focus-free DOCK windows and placement.

## [0.3.0] - 2026-12-29

Kibo 0.3.0 was the first consolidated cross-platform release.

### Added

- GTK4 virtual keyboard for Linux (Sway/wlroots Wayland layer-shell and X11), Windows 10/11 (x86_64 and arm64) and macOS 12+ (x86_64 and arm64), plus a standalone Android IME (API 21+).
- Focus-free keyboard behaviour on every desktop platform, native single-instance commands, Windows tray with close-to-background and `--minimized` startup, and a per-user Inno Setup installer.
- Linux layout switching through Sway/i3, Hyprland and X11, configurable input-language cycle, JSON layout editor with drag-and-drop editing and live apply.
- 76 writing layouts, configurable number row and extra keys, split keyboard, position modes, margins, font size, key height and spacing, corner radius, opacity, key text colour, key sounds, RTL interface and live drag preview.
- Swipe typing, space-bar cursor drag, gestures for Backspace, hide and clipboard delete, feedbackd haptics, evdev gamepad navigation and key sounds through common audio players.
- Local English and Arabic suggestions with frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries and autocorrect with Backspace undo; next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalisation, grammar/tashkeel hints and emoji suggestions.
- Encrypted clipboard history with platform watchers, classification, filters, pinned entries, expiry, pause/persist controls, manager window, keyboard pages and long paste with clipboard restoration.
- Text-editing panel, `kibo wipe`, runtime log redaction, private-mode engine policy and typed configuration handling.
- Online translation bar and CLI with 12 keyless providers, 75 languages, local script detection, consent card, LRU cache, 429 backoff, preview on focus change and 30-second undo.
- Unicode Emoji 18.0 set, color emoji font, 200 built-in kaomoji, offline voice transcription through external `whisper-cli`, optional GIF search and settings window with per-application rules and 75 embedded interface locales.

### Fixed

- X11 overlay focus theft, Wayland/X11 injection edge cases, Android IME rendering and clipboard security issues addressed during the initial release cycle.

## [0.2.0] - 2026-12-26

### Added

- Navigation keys (Up/Down, Home/End, PageUp/PageDown) and a personal dictionary CLI merged into suggestions.
- Manual source-language picker with local detection in the translation panel.
- Desktop packaging baseline: desktop entry, SVG icon, install script and release tarball.
- CLI configuration export/import/reset/path, settings window enhancements and atomic configuration handling.

### Fixed

- Background injection worker, direct X11 layout typing, lenient per-field configuration, shortest-first suggestion ordering with Arabic hamza matching, clipboard password-hint skip and Shift handling in the translation panel.

## [0.1.0] - 2026-12-26

### Added

- Initial product: GTK4 virtual keyboard on wlroots Wayland and X11, focus-free window behaviour, layout switching, single-instance D-Bus commands, `doctor`, tray icon, numbers/symbols and emoji pages, clipboard history and online translation CLI/panel with MyMemory and LibreTranslate.
- Local English/Arabic word suggestions, personal dictionary foundation, configuration, desktop entry, icon and CI checks.

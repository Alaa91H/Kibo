# Changelog

All notable changes to Kibo are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release versions are derived only from git tags named `vMAJOR.MINOR.PATCH`.

## [0.3.0] - 2026-12-29

### Added

- GTK4 virtual keyboard for Linux (Sway/wlroots Wayland layer-shell and X11), Windows 10/11 x86_64/arm64 and macOS 12+ x86_64/arm64, plus a standalone Android IME (API 21+, universal APK) with Arabic and English layouts.
- Neutral four-crate workspace (`domain`, `engine`, `platform`, `desktop`) with a host-free engine session, typed contract events, deterministic `TestHost`, facade modules and sibling tests.
- Focus-free keyboard window behavior on every desktop platform, native single-instance commands, Windows notification-area tray with close-to-background and `--minimized` startup, and a per-user Inno Setup installer with shortcuts, optional startup task and clean uninstall.
- Keyboard pages for letters, numbers and symbols, emoji, clipboard history, function keys, text editing, phone dial pad, settings and translation; Shift/Caps Lock, latched or locked Ctrl/Alt/Super modifiers, key repeat, long-press alternates, similar Arabic letter groups and emoji skin tones in one popup above the held key.
- 76 writing layouts with XKB mapping on Linux, embedded key rows on Windows/macOS, Sway/i3, Hyprland and X11 layout switching, an input-language cycle list and a JSON layout editor with drag-and-drop key editing and live apply.
- Keyboard options for number row, extra keys, new-line key beside Enter (default on), language key beside Space, split keyboard, position modes, margins, font size, key height/spacing, corner radius, opacity, key text color, key sounds, RTL interface and a live drag preview.
- Local English/Arabic suggestions in a separate strip window, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell English/Arabic dictionaries, optional autocorrect with Backspace undo, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints, emoji suggestions and automatic trailing space after a word suggestion.
- Swipe typing with a drawn trail, space-bar cursor drag, swipe gestures for Backspace/hide/clipboard delete, optional feedbackd haptics, evdev gamepad navigation and key sounds through common audio players.
- Clipboard history watching via `wlr-data-control`, XFixes, Win32 clipboard polling or macOS pasteboard polling; text/link/OTP/email/phone classification, filters, pinned entries, one-hour unpinned expiry, pause/persist, quick-paste chip, manager window, 12-entry keyboard pages with wheel paging, long paste with clipboard restoration and encrypted at-rest storage (ChaCha20-Poly1305, owner-only files).
- Text-editing panel with word jumps, arrows, Home/End, Select, All, Copy, Cut, Paste, Undo/Redo, Backspace/Delete, up/down and terminal mode.
- One-touch private mode with a localized toolbar button and engine-enforced policy for suggestions, learning, clipboard capture, translation, probes, sounds, haptics, preview and grammar; clears transient text, probes, queued worker events, translation state and voice work, blocks new voice input and drops late results; `kibo wipe [--yes]` removes local data and config roots safely; runtime log redaction covers typed text, labels, suggestions, alternate and layout values, sensitive settings and config paths.
- Online translation bar and CLI with 12 keyless/free providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate), 75-language picker, local script detection, consent card, fixed `hello` availability probe, provider-scoped LRU cache, HTTP 429 backoff, focus-change preview, 30-second undo and sanitised output without local history.
- Unicode Emoji 18.0 set (3963 entries) with categories, recents, favorites, skin-tone groups, paging, English/Arabic search, bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) with strict color-glyph filtering, and 200 built-in plus user-managed kaomoji.
- Offline voice transcription through external `whisper-cli` with `pw-record`/`parecord`/`arecord`, consent-gated HTTPS model download and Latin-digit transcript cleanup; optional KLIPY GIF search through the CLI.
- Focusable settings window with Appearance, Typing, Keyboard and Layout pages, search, modified marker, Undo, Reset, per-application rules and a lenient atomic `config.json`; CLI configuration export/import/reset/path, `kibo set`, `kibo doctor`, clipboard, dictionary, emoji, voice, GIF and wipe commands.
- 75 embedded interface locales with native names, RTL support and English fallback, plus System/Dark/Light theme support through the desktop portal.
- Complete packaging for Linux x86_64/aarch64 (tarball, `.deb`, `.rpm`, Arch package, Alpine `.apk`, AppImage, Flatpak with `org.gnome.Platform//51`), Windows x86_64/arm64 (portable ZIP and Inno Setup installer), macOS x86_64/arm64 (`Kibo.app` in DMG and tar.gz) and universal Android APK, with one official dark minimal icon set across SVG, `.ico`, `.icns` and Android vector drawable.
- Single CI workflow covering formatting, Clippy, dependency policy, unit tests, translation CLI tests, all platform/distribution/architecture package builds, installer and bundle checks, and tag-gated releases with `SHA256SUMS`; release versions are derived only from `v*` tags.
- Deterministic boundary tests for the Windows IPC frame codec, custom-layout parser, config JSON, GIF response JSON, evdev gamepad streams, Hunspell affix fixtures, Hyprland device JSON and HTTP/HTTPS endpoint validation.

### Changed

- Consolidated on `main` with neutral crate names and role-based modules; split large files into facades and submodules and moved tests to sibling `tests.rs` files.
- Moved keyboard session state, next-word context, suggestion state, undo and privacy policy into the host-free `engine` crate while GTK, injection, storage and network remain in the desktop host.
- Encapsulated transient session state (`TransientState`, `SessionText`) behind focused methods and replaced raw setting-key dispatch with typed `SettingValue` groups covering all 46 setting keys, including typed UI-effect and log-visibility classification.
- Updated workspace dependencies and CI actions to current releases; CMake-free/Qt-free GTK4 stack, direct TLS through `ureq` 3 with `rustls`, and owner-only data files.
- Renamed the bundled emoji font and asset to neutral `Color Emoji Font` / `ColorEmojiFont-Regular.ttf` and unified application icons under one master design.

### Fixed

- Windows single-instance and tray behavior now use a session-scoped named mutex and local named pipe without bundling or spawning `gdbus.exe`; installer and uninstaller wait for the running tray process and tray window before replacing or deleting files.
- Arabic lam-alef presentation forms are decomposed to logical characters; diacritics are injected with Shift and Backspace removes only a diacritic.
- Suggestion state resets after layout, page, translation, control-key or focus changes; accepting a suggestion follows typed case and Arabic spelling differences.
- Translation panel cancels in-flight work on edits, target changes, swaps and close; late replies never overwrite new text.
- Config saves are atomic, preserve unknown fields and never overwrite a corrupt file; rejected fields are reported visibly.
- Clipboard watchers block on events, handle X11 `INCR` transfers, keep entries consistent during rapid copies and restore the clipboard after long paste.
- X11 height anchoring keeps the keyboard bottom edge fixed across page height changes; first map restores the previously focused window.
- Provider cache, backoff and probe state are isolated per provider and server URL; custom URLs invalidate stale results.
- Layout editor closes without borrow panics and refreshes the settings page after save or clear.

### Security

- User text is sent to translation providers only after explicit consent; only the fixed `hello` probe is allowed before consent.
- HTTP redirects are refused, remote endpoints require HTTPS (HTTP only for localhost), and response size, timeout and output length are capped.
- Clipboard history is encrypted at rest with owner-only key and data files; usage and dictionary files are owner-only and optional.
- Private mode clears transient session state and worker queues and enforces the privacy policy across in-flight translation, probe and voice paths.
- No keystroke log, translation log or target-application reading is used for suggestions; runtime logs redact user text, labels and sensitive setting values.

## [0.2.0] - 2026-12-26

### Added

- Navigation keys (Up/Down, Home/End, PageUp/PageDown), personal dictionary CLI merged into suggestions, manual source-language picker with local detection in the translation panel, and desktop packaging baseline (desktop entry, SVG icon, install script and release tarball).
- CLI configuration export/import/reset/path, settings window enhancements and atomic configuration handling.

### Fixed

- Background injection worker, direct X11 layout typing, lenient per-field configuration, shortest-first suggestion ordering with Arabic hamza matching, clipboard password-hint skip and Shift handling in the translation panel.

## [0.1.0] - 2026-12-26

### Added

- Initial product: GTK4 virtual keyboard on wlroots Wayland and X11, focus-free window behavior, layout switching, single-instance D-Bus commands, `doctor`, tray icon, numbers/symbols and emoji pages, clipboard history and online translation CLI/panel with MyMemory and LibreTranslate.
- Local English/Arabic word suggestions, personal dictionary foundation, configuration, desktop entry, icon and CI checks.

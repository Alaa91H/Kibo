# Changelog

All notable changes to Kibo are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release versions are derived only from git tags named `vMAJOR.MINOR.PATCH`.

## [Unreleased]

### Added

- Native Windows installer built with Inno Setup for x86_64 and arm64: per-user install without UAC, Start Menu and optional desktop shortcuts, optional startup-at-sign-in task running `kibo.exe --minimized`, application icon and manifest, and install/uninstall code that stops a running tray instance and waits for its process and tray window to exit before replacing or removing files.
- Windows notification-area icon (`Shell_NotifyIconW`) with left-click show/hide, localized right-click menu, `TaskbarCreated` restore, sign-in retry while Explorer loads and removal on exit; closing the keyboard window keeps Kibo running in the background while the tray is active on Windows; `--minimized` starts hidden in the tray on Windows with fallback to a visible window; runtime environment bootstrap and native named-mutex/named-pipe single-instance forwarding for `show`/`hide`/`toggle`/`quit`, settings and clipboard-window commands.
- Twelve selectable keyless/free translation providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate), with a provider picker, per-provider language mapping, availability probes using the fixed word `hello`, provider-scoped cache and HTTP 429 backoff.
- 75 interface locales with native names, RTL support and embedded catalogs, plus 76 writing layouts mapped to XKB layout/variant specifications and validated with xkbcommon.
- Translation language support and local script detection for 75 languages, a four-page language picker, favorites, local script hints for Latin, Arabic and Cyrillic variants, and swap/source/target persistence.
- Translation bar above the keyboard with consent card, mirrored text buffer, focus-change preview, in-memory LRU cache, request cancellation and 30-second undo.
- Custom JSON keyboard layouts with live reload, a focusable drag-and-drop layout editor (edit, swap, add/delete keys and rows, keyboard-only swapping), layout naming and immediate apply.
- Keyboard options: input-language cycle list, opt-in Arabic-Indic digits for Arabic-script layouts, new-line key (Shift+Enter), compact language-beside-Space bottom row, split keyboard, RTL interface, free/center/custom position modes with monitor preview, key text color, key sounds, swipe typing with trail overlay, opt-in gestures, haptics and gamepad navigation.
- Writing aids: bundled Hunspell English/Arabic dictionaries, frequency-ranked English/Arabic suggestions and next-word prediction, nearby-key and middle-slot correction, optional autocorrect with Backspace undo, shortcuts, double-space period, punctuation spacing, sentence capitalization, grammar/tashkeel hints and emoji suggestions.
- Unicode Emoji 18.0 browser (3963 fully-qualified entries) with categories, recents, favorites, skin-tone popup, English/Arabic search and paste fallback for complex sequences, plus 200 built-in kaomoji and user kaomoji management.
- Persistent encrypted clipboard history (ChaCha20-Poly1305) with type badges, filters, pinned/unpinned expiry, pause/persist controls, quick-paste chip, clipboard manager window, long-paste restoration and skip for password-marked offers.
- Offline voice input through external `whisper-cli` with microphone capture, consent-gated HTTPS model fetch and Fn-page voice key; optional KLIPY GIF search CLI; text-editing panel with terminal mode; phone dial pad.
- Focusable settings window with Appearance, Typing, Keyboard and Layout pages, search, modified marker, Undo, Reset, per-application rules and JSON config export/import/reset.
- Packaging for tarball, Debian/Ubuntu `.deb`, Fedora/openSUSE `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage and Flatpak, including AppStream metadata, manual page, desktop entry, icon and bundled `libgtk4-layer-shell.so.0`.
- Single CI workflow using current action versions, a check job, x86_64 and aarch64 Linux package builds, native Alpine packaging, Flatpak verification, Windows packages (UCRT64 x86_64, CLANGARM64 arm64), macOS bundles (x86_64, arm64), the Android universal APK and a tag-gated release job with SHA-256 checksums.
- Windows and macOS desktop builds: embedded static key-row table for all 76 layouts (no xkbcommon outside Linux), Win32 `SendInput` injection with clipboard polling and foreground-window lookup, CoreGraphics `CGEvent` injection with `pbpaste`/`pbcopy` clipboard polling and Accessibility-permission reporting, native no-focus window helpers, and portable Windows ZIP / macOS `Kibo.app` DMG and tar.gz packaging.
- Android input method app (`android/`) with Arabic and English layouts, numbers/symbols, Shift, Backspace, Space and Enter; universal APK built with Android SDK tools (minSdk 21, targetSdk 35).
- Flatpak runtime switched to `org.gnome.Platform//51` / `org.gnome.Sdk//51` so GTK4 is available; Alpine container builds now receive host UID/GID values correctly.

### Changed

- Windows packaging now includes `kibo.ico`, `kibo.exe.manifest`, `THIRD_PARTY_NOTICES.md` and a gdk-pixbuf loader cache with paths relative to the application root; the Windows CI job builds and smoke-tests the installer (install, tray show/hide, close-to-background, commands, no surviving helper process, uninstall while running and full install-directory removal).
- Release version is derived only from `v*` git tags; CI updates `Cargo.toml` and `Cargo.lock` together and untagged builds use `0.0.0`.
- Interface language and theme default to the system, follow the desktop portal when available and localize keyboard, translation bar, clipboard manager, settings, layout editor and tray labels.
- Suggestions rank personal words first, then accepted usage, corpus frequency, length and alphabetical order, with Arabic spelling folding.
- Translation output is treated as untrusted data: sanitized, capped, no redirects, HTTPS for remote hosts and no on-disk translation history.
- Event-driven workers and watchers replace polling loops; frequency tables warm lazily; X11 helpers and metadata caches persist; release profile uses thin LTO and one codegen unit.
- Repository documentation consolidated into `README.md`, `AGENTS.md`, `CHANGELOG.md` and the files under `docs/`; package scripts share one staging layout and version rule.

### Fixed

- Windows GNU builds no longer link clap's default color stack (`anstream`/`anstyle-wincon` → `windows-sys 0.101`), which produced a duplicate `__IMPORT_DESCRIPTOR_kernel32` and crashed the real `kibo.exe` on `CloseHandle`; help, version and all commands work without color.
- Windows single-instance commands now use a session-scoped named mutex and local named pipe instead of GApplication's shared D-Bus session bus, so Kibo does not bundle or spawn `gdbus.exe` and closing or uninstalling Kibo cannot disrupt other GLib applications; `clipboard-window --close` and `settings --close`/`--undo` accept both local `--flag` and forwarded `flag` forms.
- The Windows installer and uninstaller wait deterministically for the running tray process to exit before replacing or deleting files instead of waiting on a fixed D-Bus helper delay.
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
- No keystroke log, translation log or target-application reading is used for suggestions.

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

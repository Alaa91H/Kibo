# Changelog

All notable changes to Kibo are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release versions are derived only from git tags named `vMAJOR.MINOR.PATCH`.

## [Unreleased]

## [0.4.0] - 2026-12-31

Kibo 0.4.0 introduces the unified Gboard-inspired dark design on desktop and Android, adds keyboard window and key dimension settings, expands translation editing, and fixes Android setup, focus handling and Flatpak packaging.

### Added

- Unified Gboard-inspired dark design on desktop and Android: black background, rounded dark keys (`#1e1e22`), white labels, teal special keys (`#3d5a63`), wider Space bar labelled with the active language (`English`, `Deutsch` and `العربية` on desktop; `English` and `العربية` on Android), pill-shaped bottom-row keys and light-blue (`#9ad9f7`) active and popup selections.
- Compact six-icon top toolbar shared by desktop and Android in this order: 2×2 grid, clipboard, cursor, translate, emoji and settings. On Android the grid switches letters/symbol page 1 and emoji opens the emoji page; clipboard, cursor, translate and settings send their actions to the IME service.
- Two Gboard-style symbol pages on desktop and Android. Page 1 keeps the 1–0 row and shows `@ # $ _ - & + ( ) /` and `* " ' : ; ! ?`; page 2 keeps the 1–0 row and shows `~`, `` ` ``, `|`, `•`, `√`, `π`, `÷`, `×`, `§`, `Δ`, then `% © ® ™ ✓ [ ]`. The `=\<` and `?123` keys switch between the pages, Backspace follows the symbol row, and the letters key returns to the letters page.
- The 1–0 number row is always shown on letter pages. Arabic layouts use the `ض…ج`, `ش…ط` and `ذ…د` rows (11/11/10 keys, Backspace on the last row, no Shift). English QWERTY uses Shift and Backspace on desktop and Android, and German QWERTZ uses Shift and Backspace on desktop.
- In Arabic-script layouts the six-icon toolbar mirrors like the reference: Settings on the left and the 2×2 grid on the right; Latin layouts keep Grid on the left and Settings on the right.
- Long-pressing the comma key on desktop, or the comma, Arabic comma or period key on Android, opens an 8-column by 2-row dark card with the 16 symbols `& % + " - : ' @ / ; ( ) # ! ؟ ?` and a round light-blue selected item.
- Android keyboard code is split into `KiboKeyboardView`, `KiboLayouts`, `KiboRenderer`, `KiboIcons` and `KiboPopup`; desktop gained `KeyKind::SymbolsPage`, `KeyKind::LettersPage`, `GBOARD_SYMBOLS_PAGE1/2` and the `Keypad`, `Edit` (cursor), `Translate`, `Settings` and `Globe` toolbar icons.
- Keyboard window size settings `keyboard.window_width` (320–8192 px, default 461) and `keyboard.window_height` (100–4096 px, default 212), key box width scale `keyboard.key_width` (20–500%, default 100%) and a key box height range of 12–512 px; larger keys grow the window, smaller keys stay centered.
- Translation input caret with click-to-place, blinking caret, Left/Right/Home/End/Delete editing and a typing-target button that switches keys between the translation box and the focused main application window while the translation bar stays open.
- Custom Cairo line icons for every top toolbar action and the drag handle, with tooltips and accessible labels.
- Android launcher activity with enable/select/test steps, Arabic resources and an application icon entry in the launcher; Arabic key rows are stored in visual left-to-right order for correct right-to-left typing order.

### Changed

- Defaults now match the compact design: `window_height` 212, `key_height` 34, `number_row` on, dark theme and `newline_key` off (available as an option); default keyboard content is 461×212 px.
- The six-icon toolbar replaces the previous fuller toolbar. The earlier private-mode, Fn, phone, language, hide and quick-paste buttons are not shown in the compact bar; hide remains available through `kibo hide` and `kibo toggle`, and language switching through the globe key and translation pickers.
- Android launcher colors follow the same black, dark-key and teal palette as the keyboard.
- The emoji toolbar button is visible by default, with a `keyboard.emoji_button` switch to hide it and close the emoji page if open.
- The new-line key shows the `↵` symbol instead of a long text label.
- Translation bar is compact and follows the configured keyboard width, so it fits narrow keyboards.
- Window and root sizes share one helper module (`window_metrics`: `WINDOW_MARGIN`, `window_outer_size`, `apply_keyboard_size`), so keys fill the configured 461×212 content area without a double side margin; key rows and free-mode window positions follow width changes immediately.
- Seven new interface strings are natively translated in all 75 locale catalogs, with no English fallback.
- Android `KiboRenderer` draws an outlined smiley and comma for the emoji/comma key, and `KiboLayouts` caches rows per page, language and Shift state.
- Release tooling and documentation were consolidated: one `.github/workflows/ci.yml` workflow with current action releases and Inno Setup 7.1.1, a reusable Windows installer smoke test in `scripts/test-windows-installer.ps1`, a refreshed `Cargo.lock` (zbus 6.11.0 and related crates), and rewritten project documentation.

### Fixed

- Flatpak offline builds failed after the dependency refresh because `packaging/flatpak/cargo-sources.json` still vendored older crate versions. The manifest now matches `Cargo.lock`, includes zbus 6.11.0 and its new dependencies, and restores x86_64 and aarch64 Flatpak builds.
- Android IME draws edge-to-edge with transparent system bars and applies window insets inside the key grid, removing the empty bottom strip while keeping keys above the navigation bar.
- Android keyboard bottom-row labels are now localized through string resources: the Space bar shows the active language name (`English` or `العربية`), and the letters toggle shows `abc` or `أ ب ج`.
- The Android launcher no longer crashes on Android 14+ (target SDK 35). Enabled-keyboard detection now uses `InputMethodManager.getEnabledInputMethodList()` instead of the restricted `Settings.Secure.ENABLED_INPUT_METHODS` key, and the selected-keyboard read uses `InputMethodManager.getCurrentInputMethodInfo()` on Android 14+ with a guarded fallback on older releases. Local Android debug builds reuse one signing key at `build/android-debug.keystore`, so rebuilds install over the previous build.
- Windows always-on-top now promotes windows with `HWND_TOPMOST`/`HWND_NOTOPMOST` and re-asserts the topmost band once per second for the keyboard, translation bar and suggestion strip.
- Keyboard margins, row gaps and empty bottom strips were removed so the desktop keyboard sits tight against the bottom edge.
- Translation caret and click placement now match Pango boundaries for both left-to-right and Arabic right-to-left text. Translation typing no longer leaks the new-line key or edits into the application while the translation input is selected.
- Window positions in center/custom modes re-anchor after keyboard or key size changes; the suggestion strip is only kept topmost when always-on-top is enabled or the translation bar is open.
- The long-press selected item stays circular instead of inheriting the key corner radius, and the active toolbar icon uses a light-blue transparent highlight.
- Android key taps activate reliably on every page (the release hit test compares the pressed row and column instead of object identity, since each layout build creates fresh key objects).
- X11 suggestion strip and translation bar are DOCK windows with no-focus hints: clicking suggestion or translation controls no longer takes focus, accepted suggestions and translated text go to the focused application, both overlays are placed again on every open, and the translation bar buttons report keyboard-relative geometry.

## [0.3.0] - 2026-12-29

Kibo 0.3.0 is the first consolidated cross-platform release. It brings the desktop application, writing tools, translation, packaging and CI together in one workspace, with native packages for Linux, Windows, macOS and Android.

### Added

#### Applications and platform support

- GTK4 virtual keyboard for Linux (Sway/wlroots Wayland layer-shell and X11), Windows 10/11 (x86_64 and arm64) and macOS 12+ (x86_64 and arm64), with Arabic and English layouts.
- Standalone Android input method (IME) for Android 5.0+ (API 21+), distributed as a universal APK with Arabic and English keyboards.
- Focus-free keyboard behavior on every desktop platform, native single-instance commands, and a Windows notification-area tray with close-to-background and `--minimized` startup.
- Per-user Windows installer built with Inno Setup, with Start Menu and optional desktop shortcuts, optional sign-in startup, and an uninstaller that stops a running tray instance before removing files.
- Linux layout switching through Sway/i3, Hyprland and X11, with a configurable input-language cycle list and a JSON layout editor with drag-and-drop key editing and live apply.

#### Keyboard and input

- Keyboard pages for letters, numbers and symbols, emoji, clipboard history, function keys, text editing, phone dial pad, settings and translation.
- Shift and Caps Lock, latched or locked Ctrl/Alt/Super modifiers, key repeat, long-press alternates, similar Arabic letter groups and emoji skin tones in one popup above the held key.
- 76 writing layouts: XKB mapping on Linux and embedded key rows on Windows and macOS.
- Configurable number row, extra keys, new-line key beside Enter (enabled by default), language key beside Space, split keyboard, position modes, margins, font size, key height and spacing, corner radius, opacity, key text color, key sounds, RTL interface and live drag preview.
- Swipe typing with a drawn trail, space-bar cursor drag, swipe gestures for Backspace, hide and clipboard delete, optional feedbackd haptics, Linux evdev gamepad navigation and key sounds through common audio players.

#### Writing and clipboard

- Local English and Arabic suggestions in a separate strip window, with frequency ranking, learned usage, a personal dictionary, profanity filtering, bundled Hunspell English/Arabic dictionaries and an optional trailing space after accepted word suggestions.
- Optional autocorrect with Backspace undo, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints and emoji suggestions.
- Encrypted clipboard history with watchers for `wlr-data-control`, XFixes, Win32 clipboard polling and the macOS pasteboard; text/link/OTP/email/phone classification; filters; pinned entries; one-hour expiry for unpinned entries; pause/persist controls; quick-paste chip; manager window; 12-entry keyboard pages with wheel paging; and long paste with clipboard restoration.
- Clipboard history encryption at rest with ChaCha20-Poly1305 and owner-only key and data files.
- Text-editing panel with word jumps, arrows, Home/End, Select, All, Copy, Cut, Paste, Undo/Redo, Backspace/Delete, up/down and terminal mode.
- One-touch private mode with a localized toolbar button and engine-enforced policy for suggestions, learning, clipboard capture, translation, probes, sounds, haptics, preview and grammar. Private mode clears transient text, probes, queued worker events, translation state and voice work, blocks new voice input and drops late results.
- `kibo wipe [--yes]` removes local data and configuration directories safely, and runtime log redaction covers typed text, labels, suggestions, alternate and layout values, sensitive settings and configuration paths.

#### Translation, emoji and voice

- Online translation bar and CLI with 12 keyless/free providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate), a 75-language picker, local script detection, consent card and fixed `hello` availability probe.
- Provider-scoped LRU cache, HTTP 429 backoff, focus-change preview, 30-second undo and sanitized output without local translation history.
- Unicode Emoji 18.0 set (3963 entries) with categories, recents, favorites, skin-tone groups, paging and English/Arabic search.
- Bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) with strict color-glyph filtering, 200 built-in kaomoji and user-managed kaomoji.
- Offline voice transcription through external `whisper-cli`, microphone capture through `pw-record`, `parecord` or `arecord`, consent-gated HTTPS model download and Latin-digit transcript cleanup.
- Optional KLIPY GIF search through the CLI, disabled by default and requiring enablement, consent and an API key.

#### Settings, configuration and localization

- Focusable settings window with Appearance, Typing, Keyboard and Layout pages, search, modified marker, Undo, Reset, per-application rules and a lenient atomic `config.json`.
- CLI commands for configuration export/import/reset/path, `kibo set`, `kibo doctor`, clipboard, dictionary, emoji, voice, GIF and wipe.
- 75 embedded interface locales with native names, RTL support for Arabic-script languages and Hebrew, English fallback, and System/Dark/Light themes through the desktop portal.

#### Architecture, packaging and CI

- Neutral four-crate Rust workspace (`domain`, `engine`, `platform`, `desktop`) with a host-free engine session, typed contract events, deterministic `TestHost`, facade modules and sibling tests.
- Complete packaging for Linux x86_64/aarch64 (tarball, `.deb`, `.rpm`, Arch package, Alpine `.apk`, AppImage and Flatpak with `org.gnome.Platform//51`), Windows x86_64/arm64 (portable ZIP and Inno Setup installer), macOS x86_64/arm64 (`Kibo.app` in DMG and tar.gz) and universal Android APK.
- One official dark minimal icon set shared across SVG, `.ico`, `.icns` and the Android vector drawable.
- Single CI workflow covering formatting, Clippy, dependency policy, unit tests, the translation CLI suite, all platform and distribution package builds, installer and bundle checks, and tag-gated releases.
- Deterministic boundary tests for the Windows IPC frame codec, custom layout parser, config JSON, GIF response JSON, evdev gamepad streams, Hunspell affix fixtures, Hyprland device JSON and HTTP/HTTPS endpoint validation.

### Changed

- Consolidated on `main` with neutral crate names and role-based modules; split large files into facades and submodules, and moved tests to sibling `tests.rs` files.
- Moved keyboard session state, next-word context, suggestion state, undo and privacy policy into the host-free `engine` crate while GTK, injection, storage and network remain in the desktop host.
- Encapsulated transient session state (`TransientState`, `SessionText`) behind focused methods and replaced raw setting-key dispatch with typed `SettingValue` groups covering all 46 setting keys, including typed UI-effect and log-visibility classification.
- Updated workspace dependencies and CI actions to current releases; the Linux stack is GTK4-only and uses TLS through `ureq` 3 with `rustls`.
- Renamed the bundled emoji font and asset to `Color Emoji Font` / `ColorEmojiFont-Regular.ttf` and unified application icons under one master design.
- Standardized Linux release asset names as `kibo-linux-<distribution>-<architecture>-<version>.<extension>`, for example `kibo-linux-deb-x86_64-0.3.0.deb`.
- Removed per-asset `.sha256` sidecar files from published releases; a single `SHA256SUMS` file covers every release asset.

### Fixed

- Windows single-instance and tray behavior now use a session-scoped named mutex and local named pipe without bundling or spawning `gdbus.exe`; installer and uninstaller wait for the running tray process and tray window before replacing or deleting files.
- Windows arm64 CI accepts the visible-window fallback when the headless runner has no notification area, and still verifies show, hide, quit and uninstall cleanup.
- Arabic lam-alef presentation forms are decomposed to logical characters; diacritics are injected with Shift, and Backspace removes only a diacritic.
- Suggestion state resets after layout, page, translation, control-key or focus changes; accepting a suggestion follows typed case and Arabic spelling differences.
- The translation panel cancels in-flight work on edits, target changes, swaps and close; late replies never overwrite new text.
- Configuration saves are atomic, preserve unknown fields and never overwrite a corrupt file; rejected fields are reported visibly.
- Clipboard watchers block on events, handle X11 `INCR` transfers, keep entries consistent during rapid copies and restore the clipboard after long paste.
- X11 height anchoring keeps the keyboard bottom edge fixed across page height changes; first map restores the previously focused window.
- Provider cache, backoff and probe state are isolated per provider and server URL; custom URLs invalidate stale results.
- The layout editor closes without borrow panics and refreshes the settings page after save or clear.
- macOS app bundles keep runtime data in `Contents/Resources/data` and launch with `KIBO_DATA_DIR`; CI verifies x86_64 and arm64 bundles, Mach-O library references and code signatures.
- The release job uploads only regular files and skips `.sha256` sidecars.

### Security

- User text is sent to translation providers only after explicit consent; only the fixed `hello` probe is allowed before consent.
- HTTP redirects are refused, remote endpoints require HTTPS (HTTP only for localhost), and response size, timeout and output length are capped.
- Clipboard history is encrypted at rest with owner-only key and data files; usage and dictionary files are owner-only and optional.
- Private mode clears transient session state and worker queues and enforces the privacy policy across in-flight translation, probe and voice paths.
- Kibo keeps no keystroke log, translation log or target-application reader for suggestions; runtime logs redact user text, labels and sensitive setting values.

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

- Initial product: GTK4 virtual keyboard on wlroots Wayland and X11, focus-free window behavior, layout switching, single-instance D-Bus commands, `doctor`, tray icon, numbers/symbols and emoji pages, clipboard history and online translation CLI/panel with MyMemory and LibreTranslate.
- Local English/Arabic word suggestions, personal dictionary foundation, configuration, desktop entry, icon and CI checks.

# Project Status

Updated: 2026-12-31.

Kibo is a virtual keyboard, writing assistant, clipboard manager and online translator. The desktop application is written in Rust with GTK4 for Linux, Windows and macOS; Android is a standalone Java IME app. Release versions come only from git tags; the workspace version stays `0.0.0` until the release pipeline sets it from a tag.

## Capabilities

| Area | Current behavior |
|---|---|
| Workspace | Four-crate Rust workspace (`domain`, `engine`, `platform`, `desktop`) with facade modules, focused submodules and sibling `tests.rs` modules |
| Engine | Host-free `engine` crate depends only on `domain`: session state, base and raw word buffers, next-word context, page and modifier state, suggestions, autocorrect undo, typed contract events, revisions, privacy policy gate and deterministic `TestHost`; desktop uses it for keyboard session state |
| Window and focus | GTK4 keyboard with no-focus behavior: Wayland layer-shell `top`/`keyboard_mode=none` on wlroots, X11 input/above hints with first-map focus restore, Windows no-activate tool window and macOS floating window; single-instance commands over D-Bus, native named mutex/named pipe or GApplication; Windows close hides to tray and `--minimized` starts hidden; compact 461×350 window with 350 px minimum, expanded mode up to 40% screen height and restoration of compact size on hide/show/collapse |
| Injection | Persistent Wayland virtual-keyboard or X11 XTest worker; direct layout key codes plus temporary remap fallback; logical Arabic lam-alef decomposition; complex emoji paste fallback; cancellation on hide or quit |
| Layouts | 76 writing layouts mapped to XKB on Linux and embedded key rows on Windows/macOS; Sway/i3 IPC, Hyprland `hyprctl` and X11 XKB group switching; optional fixed input-language cycle; custom JSON layouts (8×16 keys) with drag-and-drop editor and live reload; letter arrangements (Auto, QWERTY, QWERTZ, AZERTY, Dvorak, Colemak, Arabic keyboard, Arabic alphabetical) across every Latin/Arabic-script layout while keeping extra letters; Western digits by default with opt-in Arabic-Indic digits on pure digit keys of Arabic-script layouts |
| Keyboard | Unified Gboard-inspired dark design on desktop and Android: black background, rounded dark keys, teal special keys, white labels, language-labelled wide Space bar, pill bottom-row keys, toolbar mirrored in Arabic-script layouts (Android six icons; desktop eight default icons plus a toolbar order/visibility editor with optional Fn and phone), permanent 1–0 number row, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows with Shift and Backspace, two symbol pages (`?123` and `=\<`), and a dark 8×2 long-press symbol card with round light-blue selection. Desktop pages cover letters, symbols, emoji/kaomoji/stickers/GIF, clipboard history, text editing and settings, plus translation language pickers. Shift/Caps Lock via double-tap, latched/locked modifiers, key repeat, grouped Arabic letters, emoji skin tones, configurable number row and new-line options, split keyboard, position modes, key sounds, live drag preview, show-on-input modes, optional hide on physical keyboard input, above-taskbar placement and 75 interface locales |
| Arabic writing styles | 13 `keyboard.arabic_style` values: off, dense/Quranic/light tashkeel, Arabizi digits/letters, tatweel elongation, ornate roses/stars/Quranic word frames and Egyptian/Gulf/Levantine dialect word maps. Style key cycled on the keyboard with active badge; character styles apply per key, word styles on space/punctuation/Enter; Backspace removes a styled tashkeel unit with all marks |
| Writing aids | Local English/Arabic prefix suggestions in a separate strip above the keyboard, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect with Backspace undo, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints, emoji suggestions and automatic space after accepted word suggestions |
| Gestures and devices | Swipe typing with trail, gesture navigation, clipboard delete swipe, optional feedbackd haptics, evdev gamepad navigation and key sounds through common audio players |
| Clipboard | `wlr-data-control`/XFixes watchers on Linux, Win32 polling on Windows and macOS pasteboard polling; classification, filters, pinned/unpinned history, one-hour expiry, persist/pause, manager window, 12-entry keyboard pages, long paste with clipboard restoration, encrypted store with owner-only files; password-marked clipboard offers skipped on Linux. Clipboard page scrolls without a footer bar by drag, wheel and arrow/PageUp/PageDown keys via a low-level hook active only while the page is open; editing uses a rounded card above the keyboard with Save/Cancel and movable cursor |
| Privacy | `kibo wipe [--yes]` removes local data and config roots safely; clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped on Linux; translation runs when requested and selecting its source language grants consent; no keystroke or translation log is written; runtime logs omit key labels, typed text, emoji/kaomoji glyphs, bubble and alternate text, suggestion and autocorrect text, layout-editor values, layout paths, server URLs, sensitive setting values and config paths. The host-free engine also implements a `Sensitive` policy gate; the desktop toolbar exposes configured buttons only |
| Translation | 12 keyless providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate); fixed `hello` availability probe; 75-language picker and local script detection; rounded two-pill translation bar with native language names, editable caret, click placement, cursor/Home/End/Delete editing, typing-target switch, preview on focus change, 30-second undo and sanitised output; provider-scoped LRU cache and HTTP 429 backoff; no local translation history file |
| Emoji and kaomoji | Unicode Emoji 18.0 set (3963 entries), categories, recents, favourites, grouped skin-tone emoji with pinned tone, wheel paging and English/Arabic search; bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) plus platform colour emoji font resolution on Windows and macOS; unsupported glyphs hidden; 200 built-in kaomoji and user kaomoji CLI; local sticker gallery in the emoji bottom bar |
| Voice, GIF and stickers | Toolbar microphone and live waveform; WinMM waveIn capture on Windows and `pw-record`/`parecord`/`arecord` on Linux; external `whisper-cli` transcription with `tiny`/`base`/`small` model selection, consent-gated model downloads and one-click official whisper.cpp install on Windows; recording continues across pages and live transcripts insert into the focused window. GIF tab with KLIPY, GIPHY, Tenor or custom endpoint, key and endpoint settings, localised search suggestions for 75 locales, asynchronous previews, original-GIF download with 10 MB/15 s/signature checks, Windows animated GIF plus link clipboard copy with fallback and one-day temp cleanup. Sticker gallery loads local PNG/GIF/WebP/JPEG/BMP files from picker, clipboard, drag-and-drop and `kibo/stickers` and pastes a chosen image |
| Configuration | Lenient per-field `config.json`, atomic save, unknown-field preservation, corrupt-file protection, warnings for rejected fields, CLI set/export/import/reset and per-application rules; typed setting parser drives config updates, reposition/always-on-top effects and log visibility; settings window covers Appearance, Typing, Keyboard, Voice and GIF with search, Undo, Reset, per-row reset, colour pickers and toolbar editor |
| Interface | 75 embedded interface locales with native names, RTL for Arabic-script languages and Hebrew, English fallback, plus System/Dark/Light themes following the desktop portal when available; dark Gboard palette (`#000000`, `#1e1e22`, `#3d5a63`, `#9ad9f7`) |
| Windows desktop | Native notification-area icon (`Shell_NotifyIconW`) with left-click show/hide, localized right-click menu, `TaskbarCreated` restore and startup retry; close-to-background while the tray is active; `--minimized` starts hidden; runtime GTK environment bootstrap; named mutex and local named pipe single-instance commands; always-on-top re-assert; work-area placement above the taskbar by default; periodic text-field detection for automatic show; optional close on physical keyboard input |
| Packaging | Linux tarball, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage and Flatpak (`org.gnome.Platform//51`) on x86_64/aarch64; Windows x86_64/arm64 portable ZIP and per-user Inno Setup 7 installer; macOS arm64/x86_64 `Kibo.app` in DMG and tar.gz; universal Android APK (minSdk 21, targetSdk 35) built with Android SDK tools without Gradle; one dark minimal icon set across SVG, `.ico`, `.icns` and Android vector drawable |

## Platform support

| Platform | Architecture | Status |
|---|---|---|
| Linux: Sway / wlroots Wayland | x86_64, aarch64 | Supported; virtual keyboard, layer-shell and `wlr-data-control`; covered by headless Sway suite |
| Linux: X11 | x86_64, aarch64 | Supported; XTest, X11 hints and XFixes; covered by Xvfb + Openbox sessions |
| Linux: Hyprland Wayland | x86_64, aarch64 | Supported; wlroots virtual keyboard, layer-shell and `hyprctl` layout switching |
| Linux: GNOME / KDE Wayland | x86_64, aarch64 | Injection unavailable without a supported virtual-keyboard protocol; reported as unsupported by `doctor` |
| Windows 10/11 | x86_64, arm64 | Win32 `SendInput`, clipboard polling, native tray, installer, voice capture, native single-instance commands and automatic text-field detection; GTK4 bundled |
| macOS 12+ | x86_64, arm64 | CoreGraphics `CGEvent` injection (Accessibility permission), pasteboard polling, floating `NSWindow`; GTK4 bundled |
| Android 5.0+ (API 21+) | Universal APK (all ABIs) | Launcher setup screen; Arabic/English IME with shared Gboard-style layout, six-icon toolbar, QWERTY/Arabic rows, number row, two symbol pages, emoji/kaomoji picker, clipboard manager, text-editing arrows, 8×2 long-press popup, language-labelled Space bar, translate and settings actions, and inset-aware edge-to-edge layout |

## Verification

Verified in this workspace (Windows x86_64, Rust 1.101.0, GTK4 MSYS2 UCRT64, 2026-12-31):

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` passed: 452 unit tests (domain 249, engine 23, platform 60, desktop 120).
- Windows release build and Inno Setup 7 installer build passed; the installer was installed silently and the app launched.
- Live checks on the installed app covered Arabic and dialect word styles on space, ornate word frames, dense and Quranic tashkeel Backspace unit removal, double-space period, clipboard hook key capture, automatic show on a text field (and not on a button), minimize/show position and size restoration, and settings persistence.
- Workflow YAML parses locally and release notes extraction from `CHANGELOG.md` was checked for the current version.

Earlier verification from the same workspace (Ubuntu 24.04 x86_64, Rust 1.101.0, GTK 4.14.5):

- `scripts/check-product.sh` passed (formatting, Clippy with warnings denied, unit tests and desktop debug build) and `scripts/test-translate.sh` passed 33/33 against the local mock.
- Headless Xvfb + Openbox checks verified emoji and suggestion insertion, translation round trip against the local mock, drag move/restore, D-Bus hide/show, live size/font settings and overlay focus preservation.
- Android universal APK built with JDK 17, platform 35 and build-tools 35.0.0; `aapt2` confirmed the launcher entry/icon, minSdk 21 and targetSdk 35, and `apksigner verify` passed; an API 30 x86_64 emulator verified the launcher, enabled/selected IME, English and Arabic keyboards, symbol pages, emoji page, popup selection and typing.
- Linux and Windows package builds, Wine tray/installer smoke tests and shell checks passed in the workspace; macOS, arm64 and Android package builds run in CI.
- GitHub Actions itself was not run from this local workspace. Physical Android devices, physical microphones, gamepads, haptics hardware and real macOS desktops were not exercised here.

## Known limitations

- GNOME and KDE Wayland have no injection path in Kibo; only X11, Sway/wlroots and Hyprland sessions provide full keyboard injection.
- Windows and macOS do not implement system layout switching; macOS does not implement the tray, haptics, evdev gamepad or Linux layout adapters.
- Online providers use free public endpoints that can change, rate-limit or block traffic; provider language coverage differs and DeepL supports a subset of the 75 locales.
- Voice input needs a downloaded Whisper model and `whisper-cli`; it returns one final transcript per recording when used through the CLI.
- GIF search requires a provider API key.
- Official Linux binaries target glibc 2.39+ with GTK 4.14+; Alpine packages are musl-specific and built on Alpine 3.25+.
- Android IME includes the on-screen keyboard, local clipboard history, text-editing arrows and emoji/kaomoji picker; desktop writing aids, tray, voice input and translation bar are not part of the APK.
- Headless sessions and emulators do not replace testing on every real desktop, touch screen or device.

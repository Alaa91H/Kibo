# Kibo

Kibo is a virtual keyboard, writing assistant, clipboard manager and online translator. The desktop application is written in Rust with GTK4 and runs on Linux (X11, Sway/wlroots and Hyprland), Windows 10/11 and macOS 12+. A standalone Android input method (IME) provides the keyboard on Android 5.0+.

The desktop and Android keyboards share one compact dark, Gboard-inspired design: black background, rounded dark keys, teal special keys, white labels, a wide Space bar labelled with the active language, pill-shaped outer bottom keys, a toolbar that mirrors in Arabic-script layouts, a permanent 1–0 number row, QWERTY/QWERTZ and Arabic rows, two symbol pages, and an 8×2 long-press symbol card with a round light-blue selection.

[![CI](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml/badge.svg)](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

The Rust workspace uses role-based crates: `crates/domain` (rules and data), `crates/engine` (host-free keyboard session), `crates/platform` (OS and desktop integration) and `crates/desktop` (GTK4 application and CLI). Product identifiers (`kibo` binary, app ID, packages and environment variables) are stable across releases. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the module map.

## Features

- **Unified keyboard design** — dark Gboard-style layout on desktop and Android, permanent 1–0 number row, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows with Backspace and no Shift (Shift appears only on layouts with cased letters), two symbol pages (`?123` and `=\<`), an 8×2 long-press punctuation card, language-labelled Space bar, double-tap Shift Caps Lock, and a top-left X button that closes every non-letter page. Android uses the six-icon toolbar (grid, clipboard, cursor, translate, emoji, settings); desktop shows eight configurable icons by default (grid, expand, clipboard, text edit, translate, voice, emoji, settings) plus a fixed close (X) button at the end that hides the keyboard, an optional writing-style button on every layout (`keyboard.arabic_style_button`, on by default), and a settings editor for toolbar order and visibility (`keyboard.toolbar_items`, with Fn, phone and the opt-in one-touch private-mode toggle `private` available; Private is off by default and highlighted while active).
- **Arabic writing styles** — 14 `keyboard.arabic_style` values: `off`; dense, Quranic and light tashkeel; Arabizi with digits or Latin letters; tatweel elongation; ornate word frames (roses, stars, Quranic brackets); `arabized_english` (الإنجليزي المعرب), which transliterates Latin words into Arabic letters (`hello` → `هيلو`) on any layout; and Egyptian, Gulf and Levantine dialect word maps. The style key (on every Arabic-script layout) and the optional toolbar button (on every layout) open a floating list above the keyboard with all styles, a check mark on the active style and each style name written in its own style in every interface language (non-Arabic names show a short Arabic sample in that style). Character styles apply on each key press (tashkeel alternates marks across the word), word styles apply on space, punctuation or Enter, and Backspace removes a styled letter unit as one character.
- **Layouts and input** — 76 writing layouts mapped to XKB on Linux and embedded key rows on Windows/macOS; layout switching through Sway/i3 IPC, Hyprland `hyprctl` or X11 XKB groups; configurable input-language cycle; letter arrangements (Auto, QWERTY, QWERTZ, AZERTY, Dvorak, Colemak, Arabic keyboard, Arabic alphabetical) applied to every Latin-script and Arabic-script keyboard while keeping extra letters; JSON layout editor with drag-and-drop editing, an 8×16 key limit and live reload. Western digits are the default; Arabic-Indic digits are an opt-in style on pure digit keys of Arabic-script layouts.
- **Keyboard options** — window width and height (default 461×350, unified 350 px minimum), key width scale and height (default 34 px), font size (default 22 px), shortcut-hint size and colour (default 13 px), changing the window, key or font size keeps the configured frame and clips oversized labels inside it, number row, optional new-line key (`↵`), extra Super/arrow row, split keyboard, RTL interface with left-to-right key rows, live drag preview, free/center/custom positions, margins, key spacing, corner radius, opacity, key text colour, key sounds, auto-open modes (`always`, `text`, `touch`): `text` opens the keyboard when a text field is clicked or newly focused on Windows—including native edit controls, browsers/Electron, UWP/WinUI, Office document surfaces, and custom toolkits through UI Automation such as WPF and Qt—counts a click only when its point lies inside the focused text control, ignores clicks on Kibo's own windows (including X and toolbar buttons) and password or read-only edit controls, and stays closed after the X button until the field is clicked again (Settings → Keyboard → Open keyboard automatically, with a hint under the setting), optional close on physical keyboard input (`hide_on_physical_key`, off by default), a Space-swipe language switch (`space_swipe_language`, off by default; a long horizontal Space drag cycles physically right for the next and left for the previous language in `input_languages` only when switching is possible—two or more languages, or a system layout adapter without a configured list—and never with a custom layout; otherwise the drag still moves the cursor, and dragging never types spaces), and above-taskbar placement on Windows (default).
- **Shapes and gestures** — expand mode up to 40% of the screen height anchored at the bottom centre, triggered from the toolbar or by dragging the top corners; collapsing returns to the configured size and previous position. Swipe typing with a drawn trail, space-bar cursor drag, swipe Space right for the next or left for the previous input language when `space_swipe_language` is enabled and the configuration can switch, swipe Backspace to delete words, swipe down to hide, swipe left to delete clipboard entries, optional feedbackd haptics, Linux evdev gamepad navigation and key sounds through common audio players.
- **Desktop pages** — letters, two symbol pages, emoji/kaomoji/stickers/GIF, clipboard history, text editing and settings, plus translation source/target language pickers. Clipboard has header pills, pinned/recent two-column cards, a long-press menu (Paste, Pin/Unpin, Edit, Delete) and no bottom bar: drag, mouse wheel and arrow/PageUp/PageDown keys scroll the full page while it is open. Editing opens a rounded dark card above the keyboard with an underlined field, Save/Cancel and cursor movement. Emoji, kaomoji and GIF share a search bar, category tabs or chips, a paginated grid and a bottom bar with letters, kaomoji, stickers, emoji, GIF and Backspace keys. Non-letter pages use the top-left X close button.
- **Android IME** — Canvas-drawn keyboard with the shared layout, six-icon toolbar, symbol pages, menu grid, clipboard manager (local persistent history, pin, delete, long-press menu, pause and inline edit), text-editing arrow page, emoji picker with search, recents and categories, kaomoji categories, bottom tab bar, clipboard/cursor/translate/settings actions, edge-to-edge insets and Android 14+ enabled-keyboard checks. Email fields show an `@` key and URL fields show a `/` key in place of the comma key, and password or no-personalized-learning fields skip clipboard history capture. Shared `data/emoji.json` and `data/kaomoji.json` are bundled as assets.
- **Writing aids** — local English/Arabic suggestions in a separate strip above the toolbar, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect with Backspace undo, nearby-key and middle-slot correction, next-word prediction, double-space period, punctuation spacing, shortcuts, custom text snippets with `%date%`, `%time%` and `%datetime%` variables (managed from the Typing settings page snippet editor or with `kibo snippet`; the editor and hint are searchable), sentence capitalisation, grammar/tashkeel hints and emoji suggestions. Suggestions use Kibo key presses only and never read the target application.
- **Clipboard history** — focus-free watching through `wlr-data-control` on Wayland, XFixes on X11, Win32 clipboard polling on Windows and macOS pasteboard polling; classification (text, link, OTP, email, phone), filters, pinned items, one-hour expiry for unpinned entries, pause/persist controls, a focusable manager window, long-text paste with clipboard restoration, and encrypted at-rest storage (ChaCha20-Poly1305, owner-only key and data files). Password-marked clipboard offers are skipped on Linux, per-app `clipboard: false` rules pause capture, and the Android IME skips capture for password and no-personalized-learning fields.
- **Text-editing panel** — word jumps, arrows, Home/End, Select, All, Copy, Cut, Paste, Undo/Redo, Backspace/Delete, up/down and terminal mode (`Ctrl+Shift+C/X/V`).
- **Online translation** — twelve keyless providers (MyMemory, Google, Microsoft/Edge, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate). The rounded two-pill translation bar uses native language names, local script detection across 75 languages, swap, a circular send button, editable caret with click placement and cursor/Home/End/Delete keys, a typing-target switch, preview on focus change, 30-second undo, in-memory LRU cache and HTTP 429 backoff. Selecting the source language grants consent; responses are sanitised, redirects refused, remote endpoints require HTTPS and no translation history is stored. Arabic-script interfaces keep the bar right-to-left while Latin text stays left-to-right.
- **Emoji, kaomoji and stickers** — Unicode Emoji 18.0 set (3963 entries) with categories, recents, favourites, grouped skin-tone emoji with a pinned tone picker, wheel paging and English/Arabic search. The bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) renders colour emoji, with platform emoji fonts registered on Windows and macOS; unsupported glyphs are hidden. 200 built-in kaomoji and user-managed kaomoji are available. A local sticker gallery in the emoji bottom bar accepts PNG/GIF/WebP/JPEG/BMP images from a multi-select picker, pasted clipboard images or paths, dragged files and the `kibo/stickers` data folder; picking a sticker copies and pastes it. The sticker tab fills itself on open with trending online stickers from free keyless providers (GifSnap, then StickersAPI, skipping WebP) and searches stickers by keyword; picking an online sticker downloads the image and pastes it.
- **GIF search** — GIF tab inside the emoji page filled on open with the featured feed from the free keyless provider gifs.so (no API key), with GifSnap as an automatic keyless fallback; KLIPY, GIPHY and a custom endpoint stay available in settings with an API key (`kibo set gif_endpoint URL`; the configured provider runs first when it can, then gifs.so and GifSnap). Localised search suggestions in all 75 interface languages, asynchronous preview thumbnails (four workers, one shared HTTP agent; queued thumbnails of a superseded search are cancelled at once and an in-flight request ends at the preview timeout), and picking a GIF downloads the original file (20 MB cap, 20 s timeout, GIF signature check). All provider ids, labels, endpoints, key requirements and capabilities—including trending support, keyless fallback lists and GIF/sticker support—live in one registry (`domain::gif::PROVIDERS`), and one fallback runner is shared by the GIF tab, the sticker tab and `kibo gif search`. On Windows the animated GIF and its link are copied together with a localised «Copy GIF» status and link-only fallback; temporary GIFs are cleaned up after one day.
- **Voice input** — top-toolbar microphone button, real microphone capture (WinMM waveIn on Windows; `pw-record`, `parecord` or `arecord` on Linux), full-area live recording visualizer that hides the key rows below the top toolbar (orb, pulse rings, particles and a full-width equalizer driven by the real input level) while the top toolbar stays visible, live transcript insertion into the focused window, recording that continues across keyboard pages with a persistent status, and an in-app Voice settings section to select the primary `tiny`, `base` or `small` model, download any model and install the official whisper.cpp CLI with one click (Windows, SHA-256 verified, atomic folder swap). Transcription runs offline through `whisper-cli`.
- **Settings and configuration** — focusable topmost settings window with Appearance, Typing, Keyboard, Voice and GIF sections, search, modified-field markers, Undo, Reset and a per-row reset icon, colour pickers, letter layouts, auto-open modes, toolbar editor, snippet editor, and a per-application rule editor on the Typing page. Configuration is a lenient, atomic `config.json` with visible warnings for rejected values, unknown-field preservation and corrupt-file protection; `kibo set`, export/import/reset/path are available from the CLI. Language and theme default to the system, with System/Dark/Light themes and 75 embedded interface locales (native names, RTL for Arabic-script languages and Hebrew, English fallback).
- **Privacy and wipe** — runtime logs contain no keystrokes, translations, key labels, suggestions or sensitive setting values; suggestions use Kibo key presses only; per-app rules (managed in the Typing settings page or with `kibo app-rule`) can turn learning or clipboard capture off for chosen applications; clipboard history is encrypted at rest with owner-only files and password-marked offer skipping; model downloads require explicit consent; one-touch private mode is available as the opt-in `private` toolbar button (`keyboard.toolbar_items`) and clears the session, suggestions and pending network work while highlighted; `kibo wipe [--yes]` removes local Kibo data and configuration directories.
- **Backup and restore** — `kibo backup export FILE` writes a versioned JSON bundle of configuration, personal dictionary, usage counts, emoji favorites and user kaomoji with a SHA-256 checksum per file; `--clipboard` adds the encrypted clipboard store and its local key. `kibo backup import FILE` verifies every file before writing, stages all files, and refuses modified files whose SHA-256 checksum does not match or files with unknown names.
- **Desktop integration** — focus-free keyboard window on Wayland (layer-shell), X11, Windows and macOS; background injection workers; native single-instance commands; Windows notification-area tray with close-to-background and `--minimized` startup; per-machine Inno Setup 7 installer into `C:\Program Files\Kibo` (administrator approval) with optional sign-in startup and clean uninstall.

## Platform support

| Platform | Injection | No-focus window | Layout switch | Clipboard | Status |
|---|---|---|---|---|---|
| Linux: Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell `top`, `keyboard_mode=none` | Sway IPC | `wlr-data-control` | Supported; tested in headless Sway |
| Linux: X11 | XTest | X11 hints, first-map focus restore | XKB groups | XFixes | Supported; tested in Xvfb + Openbox |
| Linux: Hyprland Wayland | wlroots virtual keyboard | layer-shell | `hyprctl` | `wlr-data-control` | Supported; input switching implemented |
| Linux: GNOME / KDE Wayland | Not supported without portal/libei | — | — | partial | Injection unavailable; reported by `doctor` |
| Windows 10/11 x86_64, arm64 | Win32 `SendInput` (Unicode text) | Tool window with `WS_EX_NOACTIVATE`, optional topmost | Not implemented | Win32 clipboard polling | Portable ZIP and per-machine installer (`C:\Program Files\Kibo`); tray, close-to-background, `--minimized`, voice capture, above-taskbar placement and auto-show text-field detection |
| macOS 12+ arm64, x86_64 | CoreGraphics `CGEvent` (Accessibility permission) | Floating `NSWindow` (best-effort) | Not implemented | `pbcopy` / `pbpaste` polling | Built and packaged in CI; best-effort focus behaviour |
| Android 5.0+ (API 21+), all architectures | Android `InputMethodService` | System keyboard (IME) | English / Arabic toggle | Clipboard history and paste | Universal APK with launcher setup screen; unified Gboard-style layout, six-icon toolbar, two symbol pages, menu grid, clipboard manager, text-editing arrows, emoji/kaomoji picker with search, 8×2 popup, language-labelled Space bar, double-tap Caps Lock, translation and settings actions |

On macOS the system tray, Linux keyboard-layout adapters, haptics, evdev gamepad and D-Bus single-instance commands are not implemented; `kibo doctor` reports them as unsupported. On Windows the native tray, close-to-background, `--minimized` startup, voice capture and native single-instance commands are implemented; Linux layout adapters, haptics, evdev gamepad, feedback and D-Bus are not. Kibo uses no root, udev rules, `uinput` or kernel modules. Headless test sessions do not replace testing on every real desktop, touch screen or device.

## Install and packages

Release binaries target Linux x86_64/aarch64 (glibc 2.39+, GTK 4.14+), Windows x86_64/arm64, macOS x86_64/arm64 and a universal Android APK (API 21+). Alpine packages are built natively with musl on Alpine 3.25+.

| Format | Target |
|---|---|
| `.tar.gz` | Any supported Linux distribution; includes `scripts/install.sh` |
| `.deb` | Debian, Ubuntu, Linux Mint, Pop!_OS |
| `.rpm` | Fedora, RHEL-compatible distributions, openSUSE |
| `.pkg.tar.zst` | Arch Linux, Manjaro, EndeavourOS |
| `.apk` | Alpine Linux, postmarketOS |
| `.AppImage` | Portable glibc Linux |
| `.flatpak` | Flatpak hosts using `org.gnome.Platform//51` |
| Windows setup `.exe` | Windows 10/11 x86_64 or arm64; per-machine Inno Setup 7 installer into `C:\Program Files\Kibo` (administrator approval), Start Menu shortcut, optional desktop shortcut, startup-at-sign-in task, uninstaller that stops a running tray instance |
| Windows portable `.zip` | Windows 10/11; `kibo.exe` with GTK4 DLLs, loaders, schemas, icon, manifest and data |
| macOS `.dmg` and `.tar.gz` | `Kibo.app` with bundled dynamic libraries; ad-hoc signed arm64 and x86_64 builds |
| Android `.apk` | Universal APK; enable Kibo in Android Settings → System → Languages & input → On-screen keyboard |

Native Linux packages bundle `libgtk4-layer-shell.so.0` under an `$ORIGIN/../lib/kibo` runpath; Flatpak builds the library inside the sandbox. Windows and macOS bundles include the GTK4 runtime. Linux release assets follow `kibo-linux-<distribution>-<architecture>-<version>.<extension>`; each release publishes one `SHA256SUMS` file.

## Build from source

Requirements on Ubuntu 24.04: Rust stable, GTK 4.14 development files, `libxkbcommon`, Wayland/X11 development libraries and `gtk4-layer-shell` 1.3.0. The helper script installs missing build dependencies and builds `gtk4-layer-shell` from source when the distribution does not package it.

```bash
bash scripts/ci-install-deps.sh
bash scripts/check-product.sh          # fmt, clippy -D warnings, unit tests, debug build
bash scripts/build-release.sh          # release binary with private-library runpath
./target/release/kibo
```

Install for the current user (default prefix `~/.local`):

```bash
bash scripts/install.sh --binary target/release/kibo
# or, after scripts/build-release.sh
bash scripts/install.sh
```

Build distribution packages (all accept `--binary PATH` and derive the version from `VERSION`, an exact `v*` tag or `GITHUB_REF_NAME`, otherwise `0.0.0`):

```bash
bash scripts/build-tarball.sh
bash scripts/build-deb.sh
bash scripts/build-rpm.sh
bash scripts/build-arch.sh
bash scripts/build-apk.sh        # run on Alpine for a musl binary
bash scripts/build-appimage.sh
bash scripts/build-flatpak.sh    # needs flatpak-builder and cargo-sources.json
```

Cross-platform packages:

```bash
# Windows (MSYS2 UCRT64 for x86_64, CLANGARM64 for arm64):
# packages: mingw-w64-*-gtk4, rust, pkgconf, gcc/clang, llvm-tools, zip, unzip
bash scripts/build-windows.sh
# Native installer (Inno Setup 7; set ISCC to ISCC.exe if needed)
bash scripts/build-windows-installer.sh

# macOS arm64 or x86_64 (Homebrew gtk4 and pkgconf)
bash scripts/build-macos.sh

# Android (Android SDK platform 35+, build-tools 35.0.0+, JDK 17 and zip)
ANDROID_HOME="$HOME/Android/Sdk" bash scripts/build-android.sh
```

## Commands

| Command | Purpose |
|---|---|
| `kibo` / `show` / `hide` / `toggle` / `quit` | Show, hide, toggle or quit the running instance (D-Bus on Linux, native named pipe on Windows, GApplication on macOS) |
| `kibo --minimized` | Windows: start with the keyboard hidden in the notification area (falls back to a visible window if the tray cannot register) |
| `kibo doctor [--json]` | Report platform capabilities as `supported`, `partial` or `unsupported` with reasons |
| `kibo settings [--close]` / `--undo` / `--page NAME` / `--search QUERY` | Open, close or navigate the settings window, or undo the last change |
| `kibo set <key> <value>` | Validate, apply and save one setting |
| `kibo wipe [--yes]` | Delete all local Kibo personal data (`$XDG_DATA_HOME/kibo` and `$XDG_CONFIG_HOME/kibo`) |
| `kibo config export FILE` / `import FILE` / `reset` / `path` | Manage `$XDG_CONFIG_HOME/kibo/config.json` |
| `kibo translate [TEXT] [--to LANG] [--from LANG] [--provider ID] [--url URL] [--allow-network] [--json]` | Translate text through a selected provider |
| `kibo translate --list-providers` / `--check-provider [ID]` / `--search-languages QUERY` / `--favorite CODE` | List providers, probe with `hello`, search languages or toggle a favourite |
| `kibo dictionary list\|add\|remove\|import\|export\|reset\|path` | Manage the personal dictionary |
| `kibo snippet add TRIGGER TEXT` / `list [--json]` / `remove TRIGGER` | Manage custom text snippets from the terminal (`typing.snippets`; variables `%date%`, `%time%`, `%datetime%`); the Typing settings page has an add/remove editor |
| `kibo backup export FILE [--clipboard]` / `import FILE [--clipboard]` | Export or restore a SHA-256-checked bundle of config and local data |
| `kibo app-rule list [--json]` / `set APP [--layout NAME\|default] [--suggestions on\|off\|default] [--autocorrect on\|off\|default] [--learning on\|off\|default] [--clipboard on\|off\|default]` / `remove APP` | Manage per-application layout, typing and privacy rules; the Typing settings page has a rule editor too |
| `kibo clipboard list\|add\|pin\|unpin\|delete\|delete-many\|page\|clear-unpinned\|search\|export\|import\|expiry\|pause\|persist\|path` | Manage clipboard history |
| `kibo clipboard detect TEXT` / `kibo clipboard-window [--close]` | Classify text or open/close the clipboard manager window |
| `kibo emoji search\|kaomoji\|recent\|favorites\|favorite\|skin\|add-kaomoji\|edit-kaomoji\|remove-kaomoji\|my-kaomoji` | Search and manage emoji, kaomoji, favourites, recents and skin tones |
| `kibo voice status` / `fetch-engine` / `fetch-model` / `transcribe WAV` | Offline voice transcription through whisper.cpp (`whisper-cli`, installed by `fetch-engine` or found on PATH) |
| `kibo gif search [QUERY] [--limit N] [--consent]` | GIF search or featured feed through the configured provider (keyless by default) |
| `kibo --version` | Print the version derived from the git tag |

## Configuration and privacy

Configuration lives at `$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`) with `keyboard`, `typing`, `long_press`, `alternates`, `translation`, `gifs`, `voice` and `apps` sections. `typing.snippets` holds custom trigger/text pairs, and each `apps` rule can set `layout`, `suggestions`, `autocorrect`, `learning` and `clipboard`; both lists can be edited on the Typing settings page or with `kibo snippet` and `kibo app-rule`. Commands that edit the file offline (`kibo snippet`, `kibo app-rule`, `kibo config ...`) save it immediately, and a running Kibo instance checks `config.json` on its watcher tick and applies valid external edits live (snippets, per-app rules and other settings) without a restart. At startup invalid fields fall back to defaults while valid fields are kept; a live reload with invalid fields is refused with a `config reloaded=false` log line and keeps the running configuration. Applying a setting in the Settings window also re-reads the file before saving. Saves are atomic, unknown top-level fields are preserved and a corrupt file is never overwritten.

Kibo does not log keystrokes or translations. Runtime logs redact typed text, key labels, suggestions, alternate and layout values, sensitive setting values and configuration paths. Suggestions use Kibo key presses only, learned usage stores accepted words and counts only, clipboard history is local and encrypted at rest, network requests use HTTPS for remote endpoints (HTTP only for localhost) and redirects are refused, and model downloads require explicit consent. `kibo wipe [--yes]` deletes local Kibo data and configuration directories.

## CI and releases

`.github/workflows/ci.yml` is the single CI workflow. On pushes to `main`, pull requests and manual runs it checks formatting, Clippy, dependency policy, unit tests and the translation CLI suite, then builds and verifies the package matrix: Linux x86_64/aarch64 (tarball, `.deb`, `.rpm`, Arch package and AppImage), Alpine x86_64/aarch64, Flatpak x86_64/aarch64, Windows x86_64/arm64 portable ZIPs and Inno Setup 7 installers with a tray/background/uninstall smoke test, macOS x86_64/arm64 bundles, and the universal Android APK. A `v*` tag publishes a GitHub release with all artifacts, one `SHA256SUMS` file and release notes taken from the matching `CHANGELOG.md` section; per-asset `.sha256` sidecars are not published.

Release versions come only from `vMAJOR.MINOR.PATCH` tags. The workspace keeps `0.0.0` as a placeholder; `scripts/set-version.sh` derives the version from the tag and updates `Cargo.toml` and `Cargo.lock` for all four workspace crates. CI uses current action releases (`actions/checkout@v7.0.1`, `actions/cache@v6.1.0`, `actions/upload-artifact@v7.0.2`, `actions/download-artifact@v8.0.2`, `actions/setup-java@v6.3.0`, `Swatinem/rust-cache@v2.9.3`, `EmbarkStudios/cargo-deny-action@v2.1.5`, `msys2/setup-msys2@v2.35.0`) and Inno Setup 7.1.1.

The official dark minimal keyboard icon (`packaging/io.github.alaa91h.Kibo.svg`) is shared by Linux packages, the generated Windows `.ico` (also embedded in `kibo.exe`), macOS `.icns` and the Android vector drawable; `scripts/gen-windows-icon.py` regenerates the Windows and macOS files.

## Documentation

- [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) — capabilities, platform support, verification results and limitations
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — workspace crates, module layout and platform integration
- [docs/ROADMAP.md](docs/ROADMAP.md) — versioning, supported targets, package formats and release process
- [docs/DECISIONS.md](docs/DECISIONS.md) — design decisions
- [docs/SESSION_LOG.md](docs/SESSION_LOG.md) — engineering log
- [CHANGELOG.md](CHANGELOG.md) — release history
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — third-party data and license notices

## License

GPL-3.0-only. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

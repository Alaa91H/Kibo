# Kibo

Kibo is a virtual keyboard, writing aids, clipboard manager and online translator. The desktop application is written in Rust with GTK4 and runs on Linux (X11, Sway/wlroots and Hyprland), Windows 10/11 and macOS 12+. A standalone Android input method (IME) app provides the same keyboard experience on Android 5.0+.

The desktop and Android keyboards share one compact, dark, Gboard-inspired design: a black background, rounded dark keys, teal special keys, white labels, a wide Space bar labelled with the active language, pill-shaped outer bottom keys, a six-icon toolbar (grid, clipboard, cursor, translate, emoji, settings) that mirrors in Arabic, a permanent 1–0 number row on letter pages, QWERTY and Arabic rows (with German QWERTZ on desktop), two symbol pages, and an 8×2 long-press symbol card with a round light-blue selection.

[![CI](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml/badge.svg)](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

The Rust workspace uses role-based crates: `crates/domain` (pure rules, formats and data), `crates/engine` (host-free keyboard session state and contract), `crates/platform` (OS and desktop integration) and `crates/desktop` (GTK4 application and CLI). Product identifiers (`kibo` binary, app ID, packages and environment variables) are stable across releases. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the module map.

## Features

- **Unified keyboard layout** — dark design shared by desktop and Android, six-icon toolbar with Arabic mirroring, permanent number row, English QWERTY rows with Shift and Backspace on desktop and Android (German QWERTZ on desktop), Arabic 11/11/10 rows with Backspace on the last row, two symbol pages (`?123` and `=\<`), language-labelled Space bar (`English`, `Deutsch` and `العربية` on desktop; `English` and `العربية` on Android), and an 8×2 popup with 16 punctuation symbols on comma long-press on desktop (comma or period on Android). On Android the toolbar grid toggles letters/symbol page 1, emoji opens the emoji page, and clipboard, cursor-left, translate and settings send actions to the IME service.
- **Desktop keyboard pages** — letters, two symbol pages, emoji, clipboard history, text editing and settings, plus the translation bar with source/target language picker pages. Shift/Caps Lock, latched or locked Ctrl/Alt/Super modifiers, key repeat, long-press alternates, grouped Arabic letters and emoji skin tones share one popup above the held key.
- **Layouts and input** — 76 writing layouts mapped to XKB on Linux and embedded key rows on Windows/macOS; layout switching through Sway/i3 IPC, Hyprland `hyprctl` or X11 XKB groups; configurable input-language cycle; JSON layout editor with drag-and-drop editing, 8×16 key limit and live reload. Western digits are the default; Arabic-Indic digits are an opt-in style shown only on pure digit keys of Arabic-script layouts.
- **Keyboard options** — window width and height (default 461×212 content), key width scale and height (default 34 px), number row (on by default), extra Super/arrow row, optional new-line key (`↵`, off by default), emoji toolbar toggle, split keyboard, RTL interface with left-to-right key rows, live drag preview, free/center/custom positioning, margins, font size, key spacing, corner radius, opacity, text colour and key sounds. The toolbar contains six evenly spaced line icons.
- **Writing aids** — local English/Arabic suggestions in a separate strip above the toolbar, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect with Backspace undo, nearby-key and middle-slot correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints and emoji suggestions. Suggestions use Kibo key presses only and never read the target application.
- **Swipe and devices** — swipe typing with trail, space-bar cursor drag, swipe Backspace to delete words, swipe down to hide, swipe left to delete clipboard entries, optional feedbackd haptics, Linux evdev gamepad navigation and key sounds through common audio players.
- **Clipboard history** — focus-free watching through `wlr-data-control` on Wayland, XFixes on X11, Win32 clipboard polling on Windows and macOS pasteboard polling; classification (text, link, OTP, email, phone), filters, pinned items, one-hour expiry for unpinned entries, pause/persist controls, focusable manager window, 12-entry keyboard pages with wheel paging, long-text paste with clipboard restoration, and encrypted at-rest storage (ChaCha20-Poly1305, owner-only key and data files). Password-marked clipboard offers are skipped on Linux.
- **Text-editing panel** — word jumps, arrows, Home/End, Select, All, Copy, Cut, Paste, Undo/Redo, Backspace/Delete, up/down and terminal mode (`Ctrl+Shift+C/X/V`).
- **Privacy and wipe** — runtime logs contain no user text; suggestions use Kibo key presses only; clipboard history is encrypted at rest with owner-only files and password-marked clipboard offers are skipped; network requests require consent; `kibo wipe [--yes]` safely removes local Kibo data and configuration.
- **Online translation** — twelve keyless/free providers: MyMemory, Google, Microsoft (Edge Translate), DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate (custom server). The translation bar has source/target pickers over 75 languages with local script detection, swap, consent card, availability check with a fixed `hello` probe, in-memory LRU cache, HTTP 429 backoff, preview on focus change and 30-second undo. Its editable caret supports click placement and cursor/Home/End/Delete keys, and a typing-target button switches input between the translation box and the focused application without closing the bar. Responses are sanitised, redirects refused, and no translation history is stored.
- **Emoji and kaomoji** — Unicode Emoji 18.0 set (3963 fully-qualified entries) with categories, recents, favorites, grouped skin-tone emoji with a pinned tone picker, wheel paging and English/Arabic search. The bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) renders colour emoji without system fonts and unsupported glyphs are hidden; 200 built-in kaomoji plus user-managed kaomoji through the CLI.
- **Voice and GIF** — offline transcription through external `whisper-cli`, microphone capture through `pw-record`, `parecord` or `arecord`, explicit consent and HTTPS-only model download; optional KLIPY GIF search through the CLI, off by default and requiring enablement, consent and an API key.
- **Settings and configuration** — focusable settings window with Appearance, Typing, Keyboard and Layout pages, search, modified-field marker, Undo, Reset, per-application rules and a lenient, atomic `config.json` with visible warnings for rejected values. Config export/import/reset/path and `kibo set` are available from the CLI.
- **Interface languages** — 75 embedded interface locales with native names, RTL for Arabic-script languages and Hebrew, English fallback, plus System/Dark/Light themes following the desktop portal when available.
- **Desktop integration** — focus-free keyboard window on Wayland (layer-shell), X11, Windows and macOS; background injection workers; native single-instance commands; Windows notification-area tray with close-to-background and `--minimized` startup; per-user Inno Setup 7 installer with optional sign-in startup and clean uninstall.

## Platform support

| Platform | Injection | No-focus window | Layout switch | Clipboard | Status |
|---|---|---|---|---|---|
| Linux: Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell `top`, `keyboard_mode=none` | Sway IPC | `wlr-data-control` | Supported; tested in headless Sway |
| Linux: X11 | XTest | X11 hints, first-map focus restore | XKB groups | XFixes | Supported; tested in Xvfb + Openbox |
| Linux: Hyprland Wayland | wlroots virtual keyboard | layer-shell | `hyprctl` | `wlr-data-control` | Input switching implemented; full session not verified |
| Linux: GNOME / KDE Wayland | Not supported without portal/libei | — | — | partial | Injection unavailable; reported by `doctor` |
| Windows 10/11 x86_64, arm64 | Win32 `SendInput` (Unicode text) | Tool window with `WS_EX_NOACTIVATE`, optional topmost | Not implemented | Win32 clipboard polling | Portable ZIP and per-user installer; tray, close-to-background and `--minimized`; desktop behaviour depends on the foreground window |
| macOS 12+ arm64, x86_64 | CoreGraphics `CGEvent` (Accessibility permission) | Floating `NSWindow` (best-effort) | Not implemented | `pbcopy` / `pbpaste` polling | Built and packaged in CI; best-effort focus behaviour |
| Android 5.0+ (API 21+), all architectures | Android `InputMethodService` | System keyboard (IME) | English / Arabic toggle | Clipboard paste action | Universal APK with launcher setup screen; unified Gboard-style layout, six-icon toolbar, two symbol pages, emoji page, 8×2 popup, language-labelled Space bar, cursor-left, translation and settings actions |

The compact desktop bar shows the six icons listed above. The earlier private-mode, Fn, phone dial-pad, standalone language, hide and quick-paste toolbar buttons are not attached to the visible layout; hide remains available through `kibo hide`/`kibo toggle`, layout switching through the globe key on the bottom row, and language selection through the translation bar pickers.

On macOS the system tray, Linux keyboard-layout adapters, haptics, evdev gamepad and D-Bus single-instance commands are not implemented; `kibo doctor` reports them as unsupported. On Windows the native tray, close-to-background, `--minimized` startup and native single-instance commands are implemented; Linux layout adapters, haptics, evdev gamepad, feedback and D-Bus are not. Kibo uses no root, udev rules, `uinput` or kernel modules. Headless test sessions do not replace testing on every real desktop, touch screen or device.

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
| Windows setup `.exe` | Windows 10/11 x86_64 or arm64; per-user Inno Setup installer (no UAC), Start Menu shortcut, optional desktop shortcut, startup-at-sign-in task, uninstaller that stops a running tray instance |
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
| `kibo translate --list-providers` / `--check-provider [ID]` / `--search-languages QUERY` / `--favorite CODE` | List providers, probe with `hello`, search languages or toggle a favorite |
| `kibo dictionary list\|add\|remove\|import\|export\|reset\|path` | Manage the personal dictionary |
| `kibo clipboard list\|add\|pin\|unpin\|delete\|delete-many\|page\|clear-unpinned\|search\|export\|import\|expiry\|pause\|persist\|path` | Manage clipboard history |
| `kibo clipboard detect TEXT` / `kibo clipboard-window [--close]` | Classify text or open/close the clipboard manager window |
| `kibo emoji search\|kaomoji\|recent\|favorites\|favorite\|skin\|add-kaomoji\|edit-kaomoji\|remove-kaomoji\|my-kaomoji` | Search and manage emoji, kaomoji, favorites, recents and skin tones |
| `kibo voice status` / `fetch-model` / `transcribe WAV` | Offline voice transcription through external `whisper-cli` |
| `kibo gif search QUERY [--limit N] [--consent]` | Optional KLIPY GIF search |
| `kibo --version` | Print the version derived from the git tag |

## Configuration and privacy

Configuration lives at `$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`) with `keyboard`, `typing`, `long_press`, `alternates`, `translation`, `gifs`, `voice` and `apps` sections. Invalid fields fall back to defaults while valid fields are kept; warnings name rejected fields, saves are atomic, unknown top-level fields are preserved, and a corrupt file is never overwritten.

Kibo does not log keystrokes or translations. Runtime logs redact typed text, key labels, suggestions, alternate and layout values, sensitive setting values and configuration paths. Suggestions use Kibo key presses only, learned usage stores accepted words and counts only, clipboard history is local and encrypted at rest, network requests require consent, and HTTP redirects are refused with HTTPS required for remote endpoints except localhost. `kibo wipe [--yes]` deletes local Kibo data and configuration directories. The compact desktop toolbar does not include a private-mode button.

## CI and releases

`.github/workflows/ci.yml` is the single CI workflow. On pushes to `main`, pull requests and manual runs it checks formatting, Clippy, dependency policy, unit tests and the translation CLI suite, then builds and verifies the package matrix: Linux x86_64/aarch64 (tarball, `.deb`, `.rpm`, Arch package and AppImage), Alpine x86_64/aarch64, Flatpak x86_64/aarch64, Windows x86_64/arm64 portable ZIPs and Inno Setup 7 installers with a tray/background/uninstall smoke test, macOS x86_64/arm64 bundles, and the universal Android APK. A `v*` tag publishes a GitHub release with all artifacts and one `SHA256SUMS` file; per-asset `.sha256` sidecars are not published.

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

# Kibo

Kibo is a virtual keyboard, writing assistant and online translator. The desktop app is written in Rust with GTK4 and runs on Linux (Wayland wlroots layer-shell and X11), Windows and macOS; a standalone Android input method (IME) app with Arabic and English keyboards is included. Desktop builds follow the active system layout (including Arabic), type into the focused application, and keep the keyboard window out of the way.

The Rust workspace uses neutral role-based crates: `crates/domain` (pure rules, formats and data), `crates/engine` (host-free keyboard session state and contract), `crates/platform` (OS and desktop integration) and `crates/desktop` (GTK4 application and CLI). Large modules are facades with focused submodules in directories next to them (for example `desktop/src/app/`, `rows/`, `translator/`, `settings/`, `ui/`, `window/`); see `docs/ARCHITECTURE.md` for the map. Product-facing identifiers (`kibo` binary, app ID, packages and environment variables) stay stable for compatibility.

[![CI](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml/badge.svg)](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

## Features

- **Virtual keyboard** — GTK4 window built from the active layout, with a full-width draggable toolbar, Shift latch, Caps Lock, Ctrl/Alt/Super modifiers (latched or locked), Backspace/Enter, repeat for Space, Backspace, Delete and arrows. Single-instance commands (`show`, `hide`, `toggle`, `quit`) use D-Bus on Linux, a session-scoped named mutex and local named pipe on Windows, and GApplication on macOS; Windows also supports `--minimized` startup in the notification area.
- **Windows desktop integration** — native notification-area icon (`Shell_NotifyIconW`): left click shows or hides the keyboard, right click opens a localized menu, and the icon is restored after Explorer restarts. Closing the keyboard window keeps Kibo running in the background while the tray is active; `kibo.exe quit` or the tray menu exits.
- **No focus stealing** — Wayland layer-shell (`keyboard_mode=none`) on wlroots compositors; on X11, `WM_HINTS.input=False`, above/utility hints and restoration of the previously focused window after first map; on Windows, a no-activate tool window (`WS_EX_NOACTIVATE`, optional `HWND_TOPMOST`); on macOS, a floating `NSWindow` that joins all spaces (best-effort, depends on the frontmost app).
- **Text injection** — `zwp_virtual_keyboard_v1` on Wayland, XTest on X11, Win32 `SendInput` on Windows and CoreGraphics `CGEvent` on macOS, from a background worker so long text does not block the window. Injection stops when the keyboard hides or quits. Arabic lam-alef presentation forms are decomposed, diacritics are sent with Shift, and complex emoji fall back to clipboard paste with clipboard restoration. macOS requires Accessibility permission (System Settings → Privacy & Security → Accessibility).
- **Pages** — letters, numbers and symbols (`123`), emoji browser, clipboard history, function keys (`Fn`), text-editing panel, phone dial pad, settings and translation bar. Long-press opens one shared popup directly above the held key, with the key centered beneath it, for alternates, grouped similar Arabic letters, emoji skin tones and clipboard actions, with a clear highlight for the selected entry; the first alternate has a configurable hint.
- **Layouts and digits** — 76 writing layouts: XKB layout/variant pairs on Linux, and the same key rows from an embedded table on Windows and macOS. System-layout switching runs through Sway/i3 IPC, Hyprland `hyprctl` or X11 XKB groups on Linux (not implemented on Windows or macOS), with a custom input-language cycle list and a JSON layout editor with drag-and-drop key swapping, label/text editing, row/key limits (8 rows × 16 keys) and live apply. Western digits are the default; Arabic-Indic digits are an opt-in style shown only on Arabic-script layouts and pure digit keys. Internal text paths always use Latin digits.
- **Keyboard options** — number row, permanent Super/arrow row, new-line key directly beside Enter (on by default), language key beside Space (adds only that key), split keyboard, RTL interface with left-to-right key rows, fixed key positions with Shift on the left and Backspace/Enter on the right, live drag preview, free/center/custom position modes, margins, font size, key height/spacing, corner radius, opacity, key text color and key sounds.
- **Typing aids** — local English/Arabic suggestions from built-in lists, frequency lists, learned words and a personal dictionary, shown in a separate strip above the toolbar so the keyboard does not resize; accepting a word suggestion adds a space automatically. Arabic spelling folds; profanity filter; bundled Hunspell English/Arabic dictionaries; optional autocorrect with Backspace undo; nearby-key and middle-slot correction; opt-in next-word prediction; double-space period; punctuation spacing; text shortcuts; sentence capitalization; curated grammar/tashkeel hints; emoji suggestions. No keystroke log and no reading of the target application.
- **Swipe, gestures and input devices** — swipe typing over letter keys with a drawn trail; space-bar cursor drag, swipe Backspace to delete words, swipe down to hide and left swipe to delete clipboard entries; optional feedbackd haptics, Linux evdev gamepad navigation and key sounds through `canberra-gtk-play`, `paplay`, `pw-play`, `aplay` or macOS `afplay`.
- **Clipboard history** — focus-free watching through `wlr-data-control` on Wayland, XFixes on X11, Win32 clipboard polling on Windows or the macOS pasteboard through `pbpaste`/`pbcopy`, classification (text, link, OTP, email, phone), filters, pinned items, one-hour expiry for unpinned items, pause/persist controls, quick-paste chip, a focusable manager window with paging and multi-select delete, 12-entry keyboard pages with mouse-wheel paging, long-text paste with clipboard restoration, and encrypted on-disk storage (ChaCha20-Poly1305, owner-only keys and files). Offers marked as passwords are skipped on Linux.
- **Text-editing panel** — word jumps, arrows, Home/End, Select, All, Copy, Cut, Paste, Undo/Redo, Backspace/Delete, up/down and terminal mode (`Ctrl+Shift+C/X/V`).
- **Private mode and wipe** — one-touch toolbar private mode backed by the engine privacy policy (no learning, suggestions, clipboard capture, network, sounds or key preview; visible active state; clears transient session text and pending provider probes, drains queued worker events, cancels or drops active voice recording/transcription and ignores late translation results), no user text in runtime logs, and `kibo wipe [--yes]` to delete all local personal data.
- **Online translation** — twelve selectable keyless/free providers: MyMemory (default), Google, Microsoft (Edge Translate), DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate (custom server). The translation bar has source/target pickers over 75 languages with local script detection, swap, consent card, availability check with a fixed `hello` probe, in-memory LRU cache, HTTP 429 backoff, preview when focus changes, and 30-second undo. User text needs explicit consent; responses are sanitised, redirects refused, and no translation history is stored on disk.
- **Emoji and kaomoji** — Unicode Emoji 18.0 set (3963 fully-qualified entries) with categories, recents, favorites, grouped skin-tone emoji with a pinned tone picker, mouse-wheel paging and English/Arabic search; a bundled `Color Emoji Font` font (Noto Color Emoji 2.055, OFL 1.1) renders color emoji on keys, tabs, toolbar chips, popups and emoji suggestions even without system emoji fonts, and unsupported glyphs are hidden instead of shown as symbols; 200 built-in kaomoji and user kaomoji managed by CLI.
- **Voice input** — offline transcription through an external `whisper-cli`: microphone capture with `pw-record`, `parecord` or `arecord`, explicit consent and HTTPS-only model download, and Latin-digit cleaned transcripts. No model is bundled.
- **GIF search** — optional KLIPY search through the CLI, off by default and requiring enablement, consent and an API key.
- **Settings and configuration** — focusable settings window with Appearance, Typing, Keyboard and Layout pages, search, modified-field marker, Undo, Reset, per-application rules and a lenient, atomic `config.json` with visible warnings for rejected values. Config export/import/reset/path and `kibo set` are available from the CLI.
- **Interface languages** — 75 embedded interface locales with native names, RTL for Arabic-script languages and Hebrew, English fallback, plus System/Dark/Light theme following the desktop portal when available.

## Platform support

| Platform | Injection | No-focus window | Layout switch | Clipboard | Status |
|---|---|---|---|---|---|
| Linux: Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell `top`, `keyboard_mode=none` | Sway IPC | `wlr-data-control` | Supported; tested in headless Sway |
| Linux: X11 | XTest | X11 hints, first-map focus restore | XKB groups | XFixes | Supported; tested in Xvfb + Openbox |
| Linux: Hyprland Wayland | wlroots virtual keyboard | layer-shell | `hyprctl` | `wlr-data-control` | Input switching implemented; full session not verified |
| Linux: GNOME / KDE Wayland | Not supported without portal/libei | — | — | partial | KWin supports layer-shell, but neither GNOME nor KDE exposes a virtual-keyboard protocol Kibo uses; injection is unavailable |
| Windows 10/11 x86_64, arm64 | Win32 `SendInput` (Unicode text) | Tool window with `WS_EX_NOACTIVATE`, optional topmost | Not implemented | Win32 clipboard polling | Native installer and portable ZIP; tray icon, close-to-background and `--minimized` startup; real-desktop behavior depends on the foreground window |
| macOS 12+ arm64, x86_64 | CoreGraphics `CGEvent` (needs Accessibility permission) | Floating `NSWindow` (best-effort) | Not implemented | `pbcopy` / `pbpaste` polling | Built and packaged in CI; best-effort focus behavior |
| Android 5.0+ (API 21+), all architectures | Android InputMethodService | System keyboard (IME) | Arabic / English toggle | Not included | Universal APK; standalone IME with letters, numbers, symbols, Shift, Backspace, Space and Enter |

On macOS the system tray, Linux keyboard-layout adapters, haptics, evdev gamepad, feedback and D-Bus single-instance commands are not implemented; `kibo doctor` reports these as `unsupported`. Discovery of the active focused app on macOS is not implemented. On Windows the native tray icon, close-to-background, `--minimized` startup and native single-instance commands are implemented; Linux layout adapters, haptics, evdev gamepad, feedback and D-Bus are not. These desktop limitations are reported by `doctor` instead of being hidden.

Kibo is a Linux desktop application: no root, udev rules, `uinput` or kernel modules are used. Headless test sessions and simulated input are not a substitute for every real desktop, physical touch screen, microphone, gamepad, tray host or compositor.

## Install and packages

Release binaries target Linux x86_64 and aarch64, Windows x86_64 and arm64, macOS x86_64 and arm64, and a universal Android APK (API 21+). Linux binaries require glibc 2.39+ and GTK 4.14+ (Ubuntu 24.04 or equivalent, Debian 13+, Fedora 40+, Arch, openSUSE Tumbleweed). Alpine packages are built natively with musl on Alpine 3.25+.

| Format | Target |
|---|---|
| `.tar.gz` | Any supported Linux distribution; includes `scripts/install.sh` |
| `.deb` | Debian, Ubuntu, Linux Mint, Pop!_OS |
| `.rpm` | Fedora, RHEL-compatible distributions, openSUSE |
| `.pkg.tar.zst` | Arch Linux, Manjaro, EndeavourOS |
| `.apk` | Alpine Linux, postmarketOS |
| `.AppImage` | Portable glibc Linux |
| `.flatpak` | Flatpak hosts using `org.gnome.Platform//51` |
| Windows setup `.exe` | Windows 10/11 x86_64 or arm64; per-user Inno Setup installer (no UAC), Start Menu shortcut, optional desktop shortcut, startup-at-sign-in task, uninstaller that stops a running tray instance and waits for its process to exit before removing files |
| Windows portable `.zip` | Windows 10/11; `kibo.exe` with GTK4 DLLs, loaders, schemas, icon, manifest and data |
| macOS `.dmg` and `.tar.gz` | `Kibo.app` with bundled dynamic libraries; ad-hoc signed, arm64 and x86_64 builds |
| Android `.apk` | Universal APK; enable Kibo in Android Settings → System → Languages & input → On-screen keyboard |

Private copies of `libgtk4-layer-shell.so.0` are bundled in native Linux packages and loaded through an `$ORIGIN/../lib/kibo` runpath. Flatpak builds the library from source inside the sandbox. Flatpak bundles support Wayland layer-shell and virtual-keyboard; sandbox permissions limit direct access to some compositor features. Windows and macOS bundles include the GTK4 runtime, so a separate GTK installation is not required.

## Build from source

Requirements on Ubuntu 24.04: Rust stable, GTK 4.14 development files, `libxkbcommon`, Wayland/X11 development libraries and `gtk4-layer-shell` 1.3.0. The helper script installs build dependencies and builds `gtk4-layer-shell` from source when the distribution does not package it.

```bash
sudo bash scripts/ci-install-deps.sh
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

Build distribution packages (all accept `--binary PATH` and read the version from `VERSION`, an exact `v*` tag or `GITHUB_REF_NAME`, otherwise `0.0.0`):

```bash
bash scripts/build-deb.sh
bash scripts/build-rpm.sh
bash scripts/build-arch.sh
bash scripts/build-apk.sh        # run on Alpine for a musl binary
bash scripts/build-appimage.sh
bash scripts/build-flatpak.sh    # needs flatpak-builder and cargo-sources.json
```

Build the Windows, macOS and Android packages:

```bash
# Windows: run inside MSYS2 (UCRT64 for x86_64, CLANGARM64 for arm64)
# Packages: mingw-w64-ucrt-x86_64-{gtk4,rust,pkgconf,gcc} zip
bash scripts/build-windows.sh
# Native installer (needs Inno Setup 6 or 7; set ISCC to ISCC.exe if not in the default path)
bash scripts/build-windows-installer.sh

# macOS arm64: needs Homebrew gtk4 and pkgconf
brew install gtk4 pkgconf
bash scripts/build-macos.sh

# macOS x86_64 on an Apple Silicon Mac: cross-compile with an x86_64 GTK4 prefix
# (for example conda-forge gtk4, librsvg, zlib, expat, freetype and libintl-devel; Rosetta 2 is needed for post-link scripts)
rustup target add x86_64-apple-darwin
KIBO_TARGET=x86_64-apple-darwin KIBO_GTK_PREFIX=/path/to/gtk-x86_64 bash scripts/build-macos.sh

# Android: needs Android SDK platform 35+, build-tools, JDK 17 and zip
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
| `kibo wipe [--yes]` | Delete all local Kibo personal data (`$XDG_DATA_HOME/kibo` and `$XDG_CONFIG_HOME/kibo`, with HOME fallbacks); asks for confirmation unless `--yes` is given |
| `kibo config export FILE` / `import FILE` / `reset` / `path` | Manage `$XDG_CONFIG_HOME/kibo/config.json` |
| `kibo translate [TEXT] [--to LANG] [--from LANG] [--provider ID] [--url URL] [--allow-network] [--json]` | Translate text through a selected provider |
| `kibo translate --list-providers` / `--check-provider [ID]` / `--search-languages QUERY` / `--favorite CODE` | List providers, probe availability with `hello`, search languages or toggle a favorite |
| `kibo dictionary list\|add\|remove\|import\|export\|reset\|path` | Manage the personal dictionary |
| `kibo clipboard list\|add\|pin\|unpin\|delete\|delete-many\|page\|clear-unpinned\|search\|export\|import\|expiry\|pause\|persist\|path` | Manage clipboard history |
| `kibo clipboard detect TEXT` / `kibo clipboard-window [--close]` | Classify text or open/close the clipboard manager window |
| `kibo emoji search\|kaomoji\|recent\|favorites\|favorite\|skin\|add-kaomoji\|edit-kaomoji\|remove-kaomoji\|my-kaomoji` | Search and manage emoji, kaomoji, favorites, recents and skin tones |
| `kibo voice status` / `fetch-model` / `transcribe WAV` | Offline voice transcription through external `whisper-cli` |
| `kibo gif search QUERY [--limit N] [--consent]` | Optional KLIPY GIF search |
| `kibo --version` | Print the version derived from the git tag |

## Configuration and privacy

Configuration lives at `$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`) with `keyboard`, `typing`, `long_press`, `alternates`, `translation`, `gifs`, `voice` and `apps` sections. Invalid fields fall back to defaults while valid fields are kept; warnings name rejected fields, saves are atomic, unknown top-level fields are preserved, and a corrupt file is never overwritten.

The official dark minimal keyboard icon (`packaging/io.github.alaa91h.Kibo.svg`) is shared by Linux packages, the generated Windows `.ico` (also embedded in `kibo.exe` by the build script), macOS `.icns`, and the Android vector drawable; `scripts/gen-windows-icon.py` regenerates the Windows and macOS files.

Kibo does not log keystrokes or translations, and normal runtime logs omit typed text, key labels, emoji pick/favorite glyphs, bubble key/option text, suggestion words, autocorrect/shortcut text, layout-editor label/name/text/path values, custom-layout paths, alternate key/values, sensitive setting values (layout paths and server URLs), and config-directory paths in error messages (the hidden `--test-io` geometry harness still prints layout key labels, and explicit CLI commands print their requested output). The toolbar private-mode button applies a one-touch `Sensitive` policy: no learning, suggestions, clipboard capture, network requests, key sounds, haptics, the long-press key preview bubble or grammar hints, and it clears the tracked word, undo, quick-paste chip, transient session text (translator input/preview/memory cache, emoji search, raw clipboard memory) and pending provider probes, clears the translation target window, drains queued translator/probe/voice events, invalidates in-flight translation replies, blocks new voice input, and cancels or drops active voice recording/transcription results. Suggestions use Kibo key presses only, learned usage stores accepted words and counts only, clipboard history is local and encrypted at rest, network requests require consent, and HTTP redirects are refused with HTTPS required for remote endpoints except localhost. `kibo wipe [--yes]` deletes all local Kibo data and configuration directories.

## Continuous integration and releases

`.github/workflows/ci.yml` is the single CI workflow. On pushes, pull requests and manual runs it checks formatting, Clippy, unit tests, dependency policy and a debug build, then builds and verifies the package matrix: Linux x86_64 and aarch64 (tarball, `.deb`, `.rpm`, Arch package and AppImage), Alpine x86_64 and aarch64, Flatpak x86_64 and aarch64, Windows x86_64 and arm64 portable ZIPs and setup installers with a tray/background/uninstall smoke test, macOS x86_64 and arm64 bundles, and the universal Android APK. Linux release assets use the `<name>-<os>-<distribution>-<architecture>-<version>.<extension>` naming pattern, for example `kibo-linux-deb-x86_64-0.3.0.deb`. A `v*` tag publishes a GitHub release with all artifacts and a single `SHA256SUMS` file; per-asset `.sha256` sidecars are not published.

Release versions come only from `vMAJOR.MINOR.PATCH` tags. The workspace keeps `0.0.0` as a placeholder; CI and the packaging scripts derive the version from the tag and verify `kibo --version` before publishing.

## Documentation

- [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) — capabilities, platform support, verification results and limitations
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — workspace crates, data flow and platform integration
- [docs/ROADMAP.md](docs/ROADMAP.md) — versioning, supported targets, package formats and CI release process
- [docs/DECISIONS.md](docs/DECISIONS.md) — design decisions
- [docs/SESSION_LOG.md](docs/SESSION_LOG.md) — engineering log
- [CHANGELOG.md](CHANGELOG.md) — changelog
- [AGENTS.md](AGENTS.md) — repository guidelines

## License

GPL-3.0-only. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

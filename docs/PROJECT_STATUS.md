# Project Status

Updated: 2026-12-29.

Kibo is a virtual keyboard, writing assistant, clipboard manager and online translator written in Rust with GTK4 for Linux, Windows and macOS, plus a standalone Java Android IME app. Release versions come only from git tags; the workspace version is the `0.0.0` placeholder until CI sets it from a tag.

## Capabilities

| Area | Current behavior |
|---|---|
| Workspace | Neutral four-crate workspace (`domain`, `engine`, `platform`, `desktop`) with facade files and focused submodule directories; inline tests live in sibling `tests.rs` modules; every Rust source file is under 500 lines |
| Engine | Host-free `engine` crate depends only on `domain`: session state, word buffer, next-word context, page and modifier state, suggestions, autocorrect undo, typed contract events, revision handling, privacy policy, one-touch private mode and a deterministic `TestHost`; the desktop uses it for keyboard session state while GTK, injection, storage and network stay in the host |
| Window and focus | GTK4 keyboard on Wayland layer-shell (`top`, `keyboard_mode=none`, wlroots), X11 hints with first-map focus restoration, Windows no-activate tool window and macOS floating window; single instance over D-Bus (Linux), native named mutex and named pipe (Windows) or GApplication (macOS); Windows close hides to tray while the tray is active; focusable settings, clipboard manager and layout editor windows |
| Injection | Persistent Wayland `zwp_virtual_keyboard_v1` or X11 XTest worker; direct layout key codes plus temporary remap fallback; logical Arabic lam-alef decomposition; complex emoji paste fallback; cancellation on hide or quit |
| Layouts | 76 writing layouts mapped to XKB specs; Sway/i3 IPC, Hyprland `hyprctl` and X11 XKB group switching; optional fixed input-language cycle; custom JSON layouts (8×16 keys) with drag-and-drop editor and live reload; Western digits by default with opt-in Arabic-Indic digits on Arabic-script layouts and pure digit keys; all internal text uses Latin digits |
| Keyboard | Letters, symbols, phone, emoji, clipboard, function and edit pages; Shift/Caps Lock and latched or locked Ctrl/Alt/Super modifiers; key repeat; long-press alternates, similar Arabic letter groups and emoji skin tones in one popup above the held key; configurable hints, number row, extra keys, new-line key beside Enter, language key beside Space, split keyboard, position modes, key sounds, live drag preview, RTL UI and 75 interface locales; Shift first and Backspace/Enter rightmost in every row |
| Writing aids | Local English/Arabic prefix suggestions in a separate strip window above the toolbar, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect with Backspace undo, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints, emoji suggestions and automatic space after accepting a word suggestion |
| Gestures and devices | Swipe typing over letter keys with trail; gesture navigation and clipboard delete; optional feedbackd haptics; evdev gamepad navigation; key sounds through common audio players |
| Clipboard | `wlr-data-control` or XFixes watcher on Linux, Win32 clipboard polling on Windows and pasteboard polling on macOS; classification, filters, pinned/unpinned history, one-hour expiry, persist/pause, quick-paste chip, manager window, 12-entry keyboard pages with wheel paging, long paste with clipboard restore, encrypted store with owner-only files; password-marked offers skipped on Linux |
| Privacy | One-touch private mode in the engine applies an effective `Sensitive` policy for learning, suggestions, clipboard capture, network, sound and key preview, with a visible localized toolbar button; desktop gates cover suggestions/autocorrect, learning, usage reads, clipboard capture, translation requests and provider probes, key sounds, haptics, long-press preview and grammar hints; enabling private mode clears tracked word state, undo, quick-paste chip, transient session text, provider probes, queued translator/probe/voice events, translation target window, and cancels or drops active voice recording/transcription; `kibo wipe [--yes]` removes the resolved XDG/HOME Kibo data and config roots with safe-path checks; runtime logs omit key labels, typed text, emoji pick/favorite glyphs, bubble key/option text, suggestion words, autocorrect/shortcut text, layout-editor text and paths, custom-layout paths, alternate key/values, sensitive setting values and config-directory paths |
| Translation | 12 keyless/free providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate); consent-gated user text; fixed `hello` availability probe; 75-language picker and local script detection; translation bar; provider-scoped LRU cache and HTTP 429 backoff; focus-change preview; 30-second undo; sanitised output; no local engine or history file |
| Emoji and kaomoji | Unicode Emoji 18.0 set (3963 entries), categories, recents, favorites, grouped skin-tone emoji with pinned tone selection, mouse-wheel page turns, English/Arabic search; bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) registered at startup so keys, tabs, toolbar chips, popup choices, emoji suggestions and clipboard badges render in color; unsupported glyphs are hidden; 200 built-in kaomoji and user kaomoji CLI |
| Voice and GIF | External `whisper-cli` transcription with `pw-record`, `parecord` or `arecord`; consent-gated HTTPS model fetch; optional KLIPY GIF search through the CLI |
| Configuration | Lenient per-field `config.json`, atomic save, unknown-field preservation, corrupt-file protection, warnings for rejected fields, CLI set/export/import/reset and per-application rules; typed setting parser drives config updates, reposition/always-on-top effects and log visibility |
| Interface | 75 embedded interface locales with native names, RTL for Arabic-script languages and Hebrew, English fallback, plus System/Dark/Light theme following the desktop portal when available |
| Windows desktop | Native notification-area icon (`Shell_NotifyIconW`) with left-click show/hide, localized right-click menu, `TaskbarCreated` restore and startup retry while Explorer loads; close hides to tray while active; `--minimized` starts hidden in the tray; runtime env bootstrap for bundled GTK, schemas, fonts, loaders and data; native named mutex and local named pipe single-instance commands |
| Packaging | Linux tarball, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage and Flatpak (`org.gnome.Platform//51`) on x86_64 and aarch64; Windows x86_64/arm64 portable ZIP and per-user Inno Setup installer; macOS arm64/x86_64 `Kibo.app` in DMG and tar.gz; universal Android APK (minSdk 21, targetSdk 35) built with Android SDK tools without Gradle; one official dark minimal icon set across SVG, `.ico`, `.icns` and Android vector drawable |

## Platform support

| Platform | Architecture | Status |
|---|---|---|
| Linux: Sway / wlroots Wayland | x86_64, aarch64 | Supported; virtual keyboard, layer-shell and `wlr-data-control`; covered by headless Sway suite |
| Linux: X11 | x86_64, aarch64 | Supported; XTest, X11 hints and XFixes; covered by Xvfb + Openbox suite |
| Linux: Hyprland Wayland | x86_64, aarch64 | wlroots virtual keyboard, layer-shell and `hyprctl` layout switching |
| Linux: GNOME / KDE Wayland | x86_64, aarch64 | Injection unavailable without a supported virtual-keyboard protocol; reported as unsupported by `doctor` |
| Windows 10/11 | x86_64, arm64 | Win32 `SendInput`, clipboard polling, native tray, installer and native single-instance commands; GTK4 bundled |
| macOS 12+ | x86_64, arm64 | CoreGraphics `CGEvent` injection (Accessibility permission), pasteboard polling, floating `NSWindow`; GTK4 bundled |
| Android 5.0+ (API 21+) | Universal APK (all ABIs) | Standalone Arabic/English IME with letters, numbers, symbols, Shift, Backspace, Space and Enter |

## Verification

Current evidence (2026-12-29, Ubuntu 24.04 x86_64 workspace with Rust 1.101.0 and GTK 4.14.5):

- `scripts/check-product.sh` passed (exit 0): `cargo fmt --check`, Clippy with warnings denied, **466 unit tests** (domain 249, engine 23, platform 89, desktop 105) and the desktop debug build passed.
- `scripts/test-translate.sh` passed 33/33 checks against the local mock server.
- Headless Sway/X11 scripts pass `bash -n`; they were not run in this workspace because Sway, Xvfb, Openbox, xdotool, xclip and a session bus are unavailable.
- The single workflow file `.github/workflows/ci.yml` parses as YAML locally; GitHub Actions itself was not run from this workspace. CI jobs build the full Linux, Alpine, Flatpak, Windows, macOS and Android matrix and publish checksummed artifacts on `v*` tags.
- Live GUI/private-mode interaction, real microphone/gamepad/haptics hardware, real Windows/macOS desktops and Android devices are not available in this workspace.

## Known limitations

- Online providers use free public endpoints that can change, rate-limit or block traffic; provider language coverage differs and DeepL supports a subset of the 75 locales.
- GNOME and KDE Wayland have no injection path in Kibo; only X11, Sway/wlroots and Hyprland sessions provide full keyboard injection today.
- `kibo doctor` reports translation as partial because it is online-only.
- Voice input needs an external `whisper-cli` and a downloaded model; it returns one final transcript per recording.
- GIF search is CLI-only, off by default and requires a KLIPY API key.
- Official Linux binaries target glibc 2.39+ with GTK 4.14+; Alpine packages are musl-specific and built on Alpine 3.25+.
- Android IME includes the on-screen keyboard only; desktop translation, clipboard history, writing aids, tray and voice features are not part of the APK.
- macOS system layout switching, tray and Linux-only adapters are unavailable; Windows layout switching is unavailable.

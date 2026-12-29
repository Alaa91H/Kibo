# Project Status

Updated: 2026-12-29.

Kibo is a virtual keyboard, writing aids, clipboard manager and online translator. The desktop application is written in Rust with GTK4 for Linux, Windows and macOS; Android is a standalone Java IME app. Release versions come only from git tags; the workspace version stays `0.0.0` until CI sets it from a tag.

## Capabilities

| Area | Current behavior |
|---|---|
| Workspace | Four-crate Rust workspace (`domain`, `engine`, `platform`, `desktop`) with facade modules, focused submodules and sibling `tests.rs` modules; Rust and Android source files stay under 500 lines |
| Engine | Host-free `engine` crate depends only on `domain`: session state, word buffer, next-word context, page and modifier state, suggestions, autocorrect undo, typed contract events, revisions, privacy policy gate and deterministic `TestHost`; desktop uses it for keyboard session state |
| Window and focus | GTK4 keyboard with no-focus behavior: Wayland layer-shell `top`/`keyboard_mode=none` on wlroots, X11 input/above hints with first-map focus restore, Windows no-activate tool window and macOS floating window; single-instance commands over D-Bus, native named mutex/named pipe or GApplication; Windows close hides to tray and `--minimized` starts hidden |
| Injection | Persistent Wayland virtual-keyboard or X11 XTest worker; direct layout key codes plus temporary remap fallback; logical Arabic lam-alef decomposition; complex emoji paste fallback; cancellation on hide or quit |
| Layouts | 76 writing layouts mapped to XKB on Linux and embedded key rows on Windows/macOS; Sway/i3 IPC, Hyprland `hyprctl` and X11 XKB group switching; optional fixed input-language cycle; custom JSON layouts (8×16 keys) with drag-and-drop editor and live reload; Western digits by default with opt-in Arabic-Indic digits on Arabic-script layouts and pure digit keys; internal text uses Latin digits |
| Keyboard | Unified Gboard-inspired dark design on desktop and Android: black background, rounded dark keys, teal special keys, white labels, language-labelled wide Space bar, pill bottom-row keys, six-icon toolbar (2×2 grid, clipboard, cursor, translate, emoji, settings; mirrored in Arabic-script layouts), permanent 1–0 number row on letter pages, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows with Backspace on the last row, two symbol pages (`?123` and `=\<`), and a dark 8×2 long-press symbol card with round light-blue selection. Desktop pages are letters, two symbol pages, emoji, clipboard history, text editing and settings, plus the translation bar's source/target language picker pages. The letter-page bottom row has `?123`, emoji/comma, a globe layout-switch key, Space, period and Enter. Shift/Caps Lock, latched/locked modifiers, key repeat, grouped Arabic letters, emoji skin tones, configurable number row and new-line options, split keyboard, position modes, key sounds, live drag preview and 75 interface locales are available |
| Writing aids | Local English/Arabic prefix suggestions in a separate strip above the keyboard, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect with Backspace undo, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints, emoji suggestions and automatic space after accepted word suggestions |
| Gestures and devices | Swipe typing with trail, gesture navigation, clipboard delete swipe, optional feedbackd haptics, evdev gamepad navigation and key sounds through common audio players |
| Clipboard | `wlr-data-control`/XFixes watchers on Linux, Win32 polling on Windows and macOS pasteboard polling; classification, filters, pinned/unpinned history, one-hour expiry, persist/pause, manager window (CLI), 12-entry keyboard pages with wheel paging, long paste with clipboard restoration, encrypted store with owner-only files; password-marked clipboard offers skipped on Linux |
| Privacy | `kibo wipe [--yes]` removes local data and config roots safely; clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped on Linux; translation network use requires consent; no keystroke or translation log is written; runtime logs omit key labels, typed text, emoji/kaomoji glyphs, bubble and alternate text, suggestion and autocorrect text, layout-editor values, layout paths, server URLs, sensitive setting values and config paths. The host-free engine also implements a `Sensitive` policy gate (disabling learning, suggestions, clipboard capture, network, sound, key preview and grammar hints and clearing transient state) used by unit tests; the compact desktop toolbar does not expose a private-mode button |
| Translation | 12 keyless/free providers (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi, DuckDuckGo, Reverso, Libre and LibreTranslate); consent-gated user text; fixed `hello` availability probe; 75-language picker and local script detection; translation bar with editable caret, click placement, cursor/Home/End/Delete editing, typing-target switch, preview on focus change, 30-second undo and sanitised output; provider-scoped LRU cache and HTTP 429 backoff; no local engine or translation history file |
| Emoji and kaomoji | Unicode Emoji 18.0 set (3963 entries), categories, recents, favorites, grouped skin-tone emoji with pinned tone, wheel paging and English/Arabic search; bundled `Color Emoji Font` (Noto Color Emoji 2.055, OFL 1.1) renders colour emoji on keys, tabs, chips, popups and suggestions; unsupported glyphs are hidden; 200 built-in kaomoji and user kaomoji CLI |
| Voice and GIF | External `whisper-cli` transcription with `pw-record`, `parecord` or `arecord`; consent-gated HTTPS model fetch; optional KLIPY GIF search through the CLI, off by default and requiring an API key |
| Configuration | Lenient per-field `config.json`, atomic save, unknown-field preservation, corrupt-file protection, warnings for rejected fields, CLI set/export/import/reset and per-application rules; typed setting parser drives config updates, reposition/always-on-top effects and log visibility |
| Interface | 75 embedded interface locales with native names, RTL for Arabic-script languages and Hebrew, English fallback, plus System/Dark/Light themes following the desktop portal when available; dark Gboard palette (`#000000`, `#1e1e22`, `#3d5a63`, `#9ad9f7`) is the default |
| Windows desktop | Native notification-area icon (`Shell_NotifyIconW`) with left-click show/hide, localized right-click menu, `TaskbarCreated` restore and startup retry; close-to-background while the tray is active; `--minimized` starts hidden; runtime GTK environment bootstrap; named mutex and local named pipe single-instance commands; always-on-top re-assert for keyboard and overlays |
| Packaging | Linux tarball, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage and Flatpak (`org.gnome.Platform//51`) on x86_64/aarch64; Windows x86_64/arm64 portable ZIP and per-user Inno Setup 7 installer; macOS arm64/x86_64 `Kibo.app` in DMG and tar.gz; universal Android APK (minSdk 21, targetSdk 35) built with Android SDK tools without Gradle; one dark minimal icon set across SVG, `.ico`, `.icns` and Android vector drawable |

## Platform support

| Platform | Architecture | Status |
|---|---|---|
| Linux: Sway / wlroots Wayland | x86_64, aarch64 | Supported; virtual keyboard, layer-shell and `wlr-data-control`; covered by headless Sway suite |
| Linux: X11 | x86_64, aarch64 | Supported; XTest, X11 hints and XFixes; covered by Xvfb + Openbox sessions |
| Linux: Hyprland Wayland | x86_64, aarch64 | wlroots virtual keyboard, layer-shell and `hyprctl` layout switching |
| Linux: GNOME / KDE Wayland | x86_64, aarch64 | Injection unavailable without a supported virtual-keyboard protocol; reported as unsupported by `doctor` |
| Windows 10/11 | x86_64, arm64 | Win32 `SendInput`, clipboard polling, native tray, installer and native single-instance commands; GTK4 bundled |
| macOS 12+ | x86_64, arm64 | CoreGraphics `CGEvent` injection (Accessibility permission), pasteboard polling, floating `NSWindow`; GTK4 bundled |
| Android 5.0+ (API 21+) | Universal APK (all ABIs) | Launcher setup screen; Arabic/English IME with unified Gboard-style layout: six-icon toolbar (mirrored in Arabic), QWERTY/Arabic rows (Arabic 11/11/10 plus Backspace, no Shift), number row, two symbol pages, emoji page, 8×2 long-press symbol popup with blue selection, language-labelled Space bar, clipboard paste, cursor-left, translate and settings actions, and inset-aware edge-to-edge layout |

## Verification

Current evidence (2026-12-29, Ubuntu 24.04 x86_64 workspace with Rust 1.101.0 and GTK 4.14.5):

- `scripts/check-product.sh` passed (exit 0): `cargo fmt --check`, Clippy with warnings denied, 471 unit tests (domain 249, engine 23, platform 89, desktop 110) and the desktop debug build passed.
- `scripts/test-translate.sh` passed 33/33 checks against the local mock server.
- Headless scripts pass `bash -n`. A live rootless Xvfb :99 + Openbox 3.6.1 + xev session verified emoji and suggestion insertion, translation round trip against the local mock (bar open/close/reopen, target picker, result typed into the focused app), drag move/restore, D-Bus `hide`/`show`, live size/font settings and overlay focus preservation.
- Desktop live Xvfb verification after the Gboard-style redesign showed the dark Arabic keyboard (11-key last row, mirrored toolbar with Settings left and Grid right), the German QWERTZ layout with Shift/Backspace, the `Deutsch` Space bar and `ü/ö/ä/ß` alternates, both symbol pages, the six-icon toolbar, the 8×2 popup and its round light-blue selection.
- Android universal APK built with JDK 17, platform 35 and build-tools 35.0.0; `aapt2` confirmed the `MainActivity` launcher entry/icon, minSdk 21 and targetSdk 35; `apksigner verify` passed v1/v2/v3. On an API 30 x86_64 emulator (Android 11, 320×640, software TCG), screenshots verified `MainActivity`, the enabled/selected Kibo IME, English and Arabic keyboards (mirrored Arabic toolbar, 11-key Arabic bottom row), both symbol pages, the emoji page, the 8×2 popup with round blue selection, typing of `q`, `ض`, `؟` and `😀`, cursor-left via the toolbar, Backspace deletion and page toggles. A key-release bug found during testing (fresh `Key` objects broke identity checks) was fixed by comparing the pressed row and column and the APK was rebuilt and re-verified. Shift, Enter, clipboard paste, translate and settings actions and physical-device behaviour were not exercised individually.
- The single workflow file `.github/workflows/ci.yml` parses as YAML locally; GitHub Actions itself was not run from this workspace. CI jobs cover formatting, Clippy, dependency policy, unit tests, translation checks, builds for Linux, Alpine, Flatpak, Windows, macOS and Android, and tag-gated releases with checksums.
- Private mode is not exposed in the compact desktop toolbar; real microphone/gamepad/haptics hardware, real Windows/macOS desktops and physical Android devices were not exercised in this workspace.

## Known limitations

- The desktop keyboard bar shows six icons only; private mode, Fn pages, phone dial pad, a standalone language button, a hide button and the quick-paste chip are not exposed in the visible layout. Layout switching is available through the globe key, hide through `kibo hide`/`kibo toggle`, and language selection through the translation bar pickers.
- Online providers use free public endpoints that can change, rate-limit or block traffic; provider language coverage differs and DeepL supports a subset of the 75 locales.
- GNOME and KDE Wayland have no injection path in Kibo; only X11, Sway/wlroots and Hyprland sessions provide full keyboard injection.
- `kibo doctor` reports translation as partial because it is online-only.
- Voice input needs an external `whisper-cli` and a downloaded model; it returns one final transcript per recording.
- GIF search is CLI-only, off by default and requires a KLIPY API key.
- Official Linux binaries target glibc 2.39+ with GTK 4.14+; Alpine packages are musl-specific and built on Alpine 3.25+.
- Android IME includes the on-screen keyboard only; desktop writing aids, clipboard history, tray, voice and translation layout are not part of the APK.
- macOS system layout switching, tray and Linux-only adapters are unavailable; Windows layout switching is unavailable.

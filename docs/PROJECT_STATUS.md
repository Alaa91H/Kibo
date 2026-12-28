# Project Status

Updated: 2026-12-28.

Kibo is a virtual keyboard, writing assistant, clipboard manager and online translator written in Rust with GTK4 for Linux, Windows and macOS, plus a standalone Java Android IME app. Release versions are derived only from git tags; the workspace version is the `0.0.0` placeholder until CI sets it from a tag.

## Capabilities

| Area | Current behavior |
|---|---|
| Window and focus | GTK4 keyboard on Wayland layer-shell (`top`, `keyboard_mode=none`, wlroots), X11 hints with first-map focus restoration, Windows no-activate tool window and macOS floating window; single instance over D-Bus (Linux), native named mutex and named pipe (Windows) or GApplication (macOS); Windows close hides to tray while the tray is active; focusable settings, clipboard manager and layout editor windows |
| Injection | Persistent Wayland `zwp_virtual_keyboard_v1` or X11 XTest worker; direct layout key codes plus temporary remap fallback; logical Arabic lam-alef decomposition; complex emoji paste fallback; cancellation on hide/quit |
| Layouts | 76 writing layouts mapped to XKB specs; Sway/i3 IPC, Hyprland `hyprctl` and X11 XKB group switching; optional fixed input-language cycle; custom JSON layouts (8×16 keys) with drag-and-drop editor and live reload |
| Keyboard | Letters, symbols, phone, emoji, clipboard, function and edit pages; Shift/Caps Ctrl/Alt/Super latched or locked; key repeat; long-press alternates; configurable hints, number row, extra keys, new-line key, language-beside-Space row, split keyboard, position modes, key sounds, RTL UI and 75 interface locales |
| Writing aids | Local English/Arabic prefix suggestions, frequency ranking, learned usage, personal dictionary, profanity filter, bundled Hunspell dictionaries, optional autocorrect, nearby-key and middle correction, next-word prediction, double-space period, punctuation spacing, shortcuts, sentence capitalization, grammar/tashkeel hints and emoji suggestions |
| Gestures and devices | Swipe typing over letter keys with trail; gesture navigation and clipboard delete; optional feedbackd haptics; evdev gamepad navigation; key sounds through common audio players |
| Clipboard | `wlr-data-control` or XFixes watcher; classification, filters, pinned/unpinned history, one-hour expiry, persist/pause, quick-paste chip, manager window, long paste with clipboard restore, encrypted store with owner-only files; password-marked offers skipped |
| Translation | 12 keyless/free providers; consent-gated user text; fixed `hello` availability probe; 75-language picker and local script detection; translation bar; LRU cache; 429 backoff; focus-change preview; 30-second undo; sanitised output; no local engine or history file |
| Emoji and kaomoji | Unicode Emoji 18.0 data set (3963 entries), categories, recents, favorites, skin tones, English/Arabic search; 200 built-in kaomoji and user kaomoji CLI; glyph coverage filtering |
| Voice and GIF | External `whisper-cli` transcription with `pw-record`/`parecord`/`arecord`; consent-gated HTTPS model fetch; optional KLIPY GIF CLI |
| Configuration | Lenient per-field `config.json`, atomic save, unknown-field preservation, corrupt-file protection, warnings for rejected fields, CLI set/export/import/reset and per-application rules |
| Windows desktop | Native notification-area icon (`Shell_NotifyIconW`) with left-click show/hide, localized right-click menu, `TaskbarCreated` restore and startup retry while Explorer is still loading; closing the keyboard window hides it while the tray is active (Windows only); `--minimized` starts hidden in the tray on Windows; runtime env bootstrap for bundled GTK, schemas, fonts, loaders and data; native single-instance election with a session-scoped mutex and local named pipe, running GtkApplication as non-unique without bundling or spawning a D-Bus helper |
| Packaging | Linux: tarball, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage and Flatpak (`org.gnome.Platform//51`); Windows: native Inno Setup `.exe` installer (x86_64/arm64, per-user, shortcuts, startup task, uninstaller) and portable ZIP with GTK4 DLLs; macOS: arm64/x86_64 `Kibo.app` in DMG and tar.gz; Android: universal APK (minSdk 21, targetSdk 35) built with Android SDK tools without Gradle |

## Verification

Verified in the Ubuntu 24.04 x86_64 workspace with Rust 1.101.0:

- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test --workspace --locked`: **409 unit tests** pass (kibo-core 242, kibo-platform 87, kibo-app 80).
- Debug and release builds pass; release profile uses thin LTO, one codegen unit, aborting panic and stripped symbols.
- `scripts/test-translate.sh`: 33 checks pass against a local mock server, covering the provider list, provider normalization and availability probes.
- Live X11/Xvfb preview checks during development covered layout switching, Arabic-Indic digits, new-line key, position modes, layout editor save/apply, settings pages, translation bar, provider picker and probe results, emoji skin popover, clipboard quick-paste chip, swipe trail and paste handling.
- Live provider checks reported MyMemory, Google, Microsoft, Yandex, Apertium, Mozhi, DuckDuckGo, Reverso and Libre available; DeepL rate-limited (HTTP 429), Lingva blocked by an HTML challenge, and LibreTranslate unavailable without a server URL.
- Local package checks on Ubuntu 24.04 x86_64: Debian package build and extraction, tarball install and run, Arch package assembly with `.PKGINFO`, user install script, and AppImage build with `--version` in extract-and-run mode all succeeded; the release binary carries the `$ORIGIN/../lib/kibo` runpath and finds its bundled layer-shell library after extraction or installation.

Platform work added for Windows, macOS and Android:

- `kibo-platform`: non-Linux static key-row table, Win32 `SendInput` injection and clipboard/foreground-window helpers, macOS CoreGraphics `CGEvent` injection and pasteboard polling, honest `doctor` reports for unimplemented tray/input-source features.
- `kibo-app`: cfg-gated Linux layer-shell/X11 paths, native Windows/macOS window style and placement helpers, config/data fallbacks to `%USERPROFILE%` on Windows.
- `android/`: pure Java `InputMethodService` with Arabic and English layouts, numbers/symbols, Shift, Backspace, Space and Enter.
- Windows native tray, `--minimized` startup, close-to-background, runtime environment bootstrap, native named-mutex/named-pipe single-instance forwarding, application manifest and generated multi-size `.ico`; `scripts/build-windows-installer.sh` and `packaging/windows/kibo.iss` build the per-user Inno Setup installer with startup task (`HKCU\...\Run` with `--minimized`), Start Menu/desktop shortcuts and uninstall that stops a running tray instance and waits for its process and tray window to exit before deleting files.
- `scripts/build-windows.sh`, `scripts/build-windows-installer.sh`, `scripts/build-macos.sh`, `scripts/bundle-macos-dylibs.sh`, `scripts/build-android.sh`; CI jobs for Windows (UCRT64 x86_64, CLANGARM64 arm64), macOS (x86_64 and cross-compiled arm64 from conda-forge GTK4 prefixes on one Intel runner) and Android.

Windows work in this workspace was verified with a real cross-compiled x86_64 Windows debug build (`cargo build --locked -p kibo-app --target x86_64-pc-windows-gnu`, Zig C compiler and MSYS2 UCRT64 GTK4 runtime) run under portable Wine 12 with Xvfb, and with Inno Setup 6.7.4 compiling `packaging/windows/kibo.iss` for the full staged app (no dummy executable and no architecture overrides):

- Native `kibo.exe --version` and `--help` run; `--minimized` prints `tray=registered`, stays hidden and keeps only the `Kibo.TrayWindow` window while the `Kibo` keyboard window is created lazily.
- Win32 `PostMessage` tests on the tray window: `WM_CLOSE` on the keyboard hides it while the process and tray stay alive; tray left-click and menu toggle show/hide the keyboard; CLI `show`/`hide`/`toggle`/`quit` forward over the named pipe and return their status (including exit code 1 for an invalid settings page); `clipboard-window` opens and closes; concurrent `show` commands all return 0; CLI `quit` and tray menu quit exit, remove both windows and leave no `kibo.exe` or `gdbus.exe` process.
- The compiled setup installed silently with `/TASKS=startup`: 1120 files (no `gdbus.exe`), Start Menu `Kibo.lnk`, and `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `"C:\...\Kibo\kibo.exe" --minimized`. The installed app started from another working directory registered the tray and stayed hidden; tray click showed the keyboard, close hid it, menu toggle hid it, and CLI `show` showed it. Silent uninstall while the running app was visible stopped Kibo, removed the whole install directory within 2 s (uninstaller under 1 s), and removed the shortcut, Run value and uninstall registration without a reboot.
- Root-cause fixes found by these tests: removing clap's color feature stopped a duplicate raw-dylib `kernel32` import descriptor that crashed GNU-built `kibo.exe` on `CloseHandle`; replacing Windows GApplication D-Bus single-instance with a private named-pipe protocol removed the shared `gdbus.exe` helper, and the installer now waits for the tray process PID to exit instead of a fixed 3.5 s delay; local `--close`/`--undo` flags and forwarded `close`/`undo` words are both accepted.

Real Windows desktop execution of the tray icon in Explorer, autostart at sign-in, close-to-background on a real desktop and the arm64 build/installer was not run in this Linux workspace: Wine emulation does not prove them. The CI Windows job builds x86_64 and arm64 packages and smoke-tests install, tray show/hide, close-to-background, `show`/`quit` commands, uninstaller cleanup and uninstall while the tray instance is running on Windows runners.

Not verified in this environment:

- Real Wayland desktops with physical touch screens, tray hosts, multi-monitor layouts and every compositor; Sway/X11 end-to-end suites were not re-run after the latest UI and data changes.
- GNOME/KDE Wayland injection (requires portal/libei), AT-SPI password-field protection, clipboard thumbnails and an in-keyboard GIF picker.
- Real microphone, `whisper-cli` models, `fbcli`, gamepad hardware, `hyprctl` switching and every provider/language pair under rate limits.
- Real Windows desktop execution of the tray icon in Explorer, autostart at sign-in, close-to-background on a real desktop and the arm64 installer; Wine exercised the real x86_64 app, GTK windowing, tray window messages and installer, but not real Windows Explorer or arm64.
- RPM, Alpine APK, Flatpak, Windows ZIP/setup, macOS app and Android APK installation on real devices outside CI; Windows/macOS focus behavior, macOS Accessibility permission flow, Windows/macOS layout switching and macOS tray/input-source adapters.
- Android IME on a real device or emulator (the CI build verifies the APK structure, manifest, minSdk/targetSdk and signature only).

## Known limitations

- Online providers use free public endpoints that can change, rate-limit or block traffic; provider language coverage differs and DeepL supports a subset of the 75 locales.
- GNOME and KDE Wayland have neither layer-shell nor a virtual-keyboard protocol; only the X11 session path or Flatpak/AppImage on supported compositors works for full injection.
- `kibo doctor` reports translation as partial because it is online-only.
- Voice input needs an external `whisper-cli` and a downloaded model; it returns one final transcript per recording.
- GIF search is CLI-only, off by default and requires a KLIPY API key.
- Official binaries target glibc 2.39+ with GTK 4.14+; Alpine packages are musl-specific and built on Alpine 3.25+.
- CI runs the full packaging matrix; local verification covered native `.deb`, tarball, Arch package assembly and AppImage, while `.rpm`, Alpine `.apk` and Flatpak are produced by CI jobs.

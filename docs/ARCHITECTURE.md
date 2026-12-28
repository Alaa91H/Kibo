# Architecture

Kibo is a Cargo workspace with three crates, a GTK4 desktop binary for Linux/Windows/macOS, and a standalone Java Android IME under `android/`. Pure logic stays testable without a display; platform integration sits behind cfg-gated modules in `kibo-platform`; `kibo-app` owns windows, state and CLI entry points.

## Crate map

| Crate | Main modules | Role |
|---|---|---|
| `kibo-core` | `config`, `layout`, `input_layouts`, `layout_json`, `keys`, `pages`, `digits`, `placement`, `alternates`, `clipboard_store`, `clipboard_crypto`, `clipboard_detect`, `clipboard_chip`, `translate*`, `suggest`, `freq`, `worddata`, `dictionary`, `usage`, `profanity`, `arabic`, `typing`, `autocorrect`, `grammar`, `hunspell`, `swipe`, `gesture`, `emoji`, `emoji_ext`, `voice`, `gif`, `gamepad`, `app_rules`, `history`, `settings_view`, `settings_history` | Pure rules, parsing, validation, ranking, storage formats and platform-independent helpers |
| `kibo-platform` | `probe`, `doctor`, `inject` (`inject_windows`, `inject_macos`), `vkbd`, `xtest`, `keymap_text`, `input_source`, `active_window` (`active_window_windows`), `clipboard` (`clipboard_windows`, `clipboard_other`), `translate*`, `voice`, `voice_capture`, `haptics`, `gamepad`, `tray`; Linux-only `protocol` | Runtime capability detection, injection, platform integration, clipboard watching, network clients and desktop services |
| `kibo-app` | `main`, `app`, `ui`, `rows`, `compact_row`, `specs`, `window`, `desktop` (Windows/macOS native windows), `x11` (Linux), `translator`, `translate_cli`, `clipboard`, `clipboard_cli`, `clipboard_window`, `settings*`, `layout_editor*`, `emoji_ui`, `emoji_cli`, `swipe_ui`, `voice_ui`, `voice_cli`, `gif_cli`, `dictionary_cli`, `config_cli`, `assist`, `edit`, `sound`, `i18n*`, `watch`, `ui_events` | GTK4 windows, key grids, popups, settings, editor, D-Bus commands, workers and CLI subcommands |

## Startup and single instance

`kibo` parses CLI subcommands. Without a command, or with `show`/`hide`/`toggle`/`quit`, it sends a D-Bus action to an existing instance and exits; otherwise it starts the GTK application and claims the well-known name. Runtime probes select the injection backend (Wayland virtual keyboard or X11 XTest) from the actual session type and protocol support, not from the desktop name.

On Linux the main window builds key rows from the active XKB layout through `xkbcommon`; on Windows and macOS the same rows come from an embedded table generated from the layout data, so no XKB runtime is needed. A custom JSON layout still takes precedence. Data files are read from `$KIBO_DATA_DIR`, a `data` folder next to the binary, or `<prefix>/share/kibo/data` when they pass strict size/format validation; otherwise compiled-in copies are used. Frequency tables warm lazily on a worker thread for the active script.

## Input and UI flow

- Key presses become `InjectAction` values sent to a persistent injection worker thread. On Wayland the worker keeps one virtual-keyboard object and keymap; on X11 it uses XTest and a spare keycode remap for characters outside the active layout.
- Async completion, translation replies and voice results return to GTK through `ui_events`, using a weak app handle and an idle callback instead of polling loops.
- The main keyboard window is built to avoid focus: Wayland uses layer-shell with `keyboard_mode=none`; X11 applies input/above/utility hints and restores the previously focused window after first map; Windows sets `WS_EX_NOACTIVATE`/`WS_EX_TOOLWINDOW` with optional topmost and shows without activation; macOS sets a floating `NSWindow` level and collection behavior and orders the window front. Secondary windows (settings, clipboard manager, layout editor) are normal focusable windows.
- Long-press alternates, emoji skin tones and clipboard actions share one popover implementation anchored above the held key. The root overlay keeps a drawing layer for the swipe trail and correction flash.
- Layout switching uses Sway/i3 IPC, Hyprland `hyprctl`, or X11 XKB group APIs. A configured `input_languages` list cycles locally and pauses the background layout watcher. Per-application rules react to focused-app changes from Sway/i3/X11 without reading window titles.
- Digits follow the active layout: pure digit keys may show and type Arabic-Indic digits only when the explicit style is enabled and the layout is Arabic-script. All internal text paths normalize to Latin digits.

## Writing pipeline

The word tracker consumes Kibo key presses only, never the target application. A suggestion refresh combines personal dictionary words, built-in lists (`data/en_words.txt`, `data/ar_words.txt`), frequency tables (`data/dictionaries/*.freq`, `*.ngram`), learned usage counts (`usage.txt`, 0600, enabled by `keyboard.learning`) and optional emoji suggestions. Ranking prefers personal non-built-in words, accepted usage count, corpus frequency, length and alphabetical order; Arabic matching folds hamza forms, alef maqsura, teh marbuta, harakat and tatweel.

Typing aids operate on completed words: autocorrect table entries, frequency-ranked nearby-key/transposition correction, middle-slot proposals, shortcut expansion, double-space period, sentence capitalization, punctuation spacing, next-word prediction and curated grammar hints. Bundled Hunspell dictionaries (`data/hunspell/en_US.*`, `ar.*`) parse affixes at startup and protect real words from correction. Every replacement that changes typed text records a short one-step Backspace undo.

## Clipboard and privacy

On Linux clipboard watchers block on compositor or X11 events; Windows polls the Win32 clipboard and macOS polls `pbpaste` on a worker thread. Entries are classified as text, link, OTP, email or phone, kept newest-first, and pinned entries persist. Unpinned entries stay in memory for one hour unless persistence is enabled. The store at `$XDG_DATA_HOME/kibo/clipboard.json` is encrypted with ChaCha20-Poly1305; the random key lives beside it in `clipboard.key` with owner-only permissions, and legacy plaintext stores are rewritten encrypted on load. Passwords offered as secrets are skipped. Long text and complex emoji paste via the system clipboard and restore the previous clipboard contents.

## Translation

`kibo-core::translate` owns language metadata (75 languages), local script detection, provider metadata generated from one table, response cleaning, chunking and cache keys. `kibo-platform` implements HTTP clients for MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, Mozhi (five engines), DuckDuckGo, Reverso, Libre and LibreTranslate using shared HTTP helpers with timeouts, no redirects, HTTPS enforcement for remote hosts and response-size limits.

User text is sent only with persistent config consent or per-call `--allow-network`; the explicit availability probe sends the fixed word `hello` en→es. The translation bar runs requests on a worker thread, keys cache entries and 429 backoff by provider and configured URL, cancels stale replies, keeps results as previews when focus changes, and types cleaned output without touching the clipboard. Undo restores the input within 30 seconds.

## Emoji, voice, devices and settings

Emoji data (`data/emoji-test.txt`, `data/emoji.json`) covers Unicode Emoji 18.0; complex sequences use paste fallback. Favorites, recents and tones persist in `emoji-user.json` (0600). Voice recording uses `pw-record`, `parecord` or `arecord` into a temporary WAV and transcribes with external `whisper-cli`; models are fetched only with consent over HTTPS. Haptics call `fbcli`; gamepad input reads Linux evdev joystick events; key sounds play `data/sounds/click.wav` through an available audio player.

Settings changes are validated per field, applied live, re-read before saving so manual edits survive, written atomically, and undoable through `kibo settings --undo`. Interface catalogs in `data/i18n/` are embedded at build time (75 locales, 235 keys each) with native names, RTL flags and English fallback.

## Packaging and release

`scripts/build-release.sh` builds `kibo-app` with the runpath `$ORIGIN/../lib/kibo`. Native packages place `libgtk4-layer-shell.so.0` in `/usr/lib/kibo`, so Debian/Ubuntu, Fedora/openSUSE, Arch, Alpine and tarball installs do not depend on a separately packaged layer-shell library. Flatpak builds layer-shell from source into `/app`. `packaging/` holds the desktop entry, icon, AppStream metadata, man page and Flatpak manifest.

Windows packaging runs `scripts/build-windows.sh` inside MSYS2 (UCRT64 x86_64, CLANGARM64 arm64) and copies the DLL closure, gdk-pixbuf loaders, GIO modules, schemas, icons and data into a portable ZIP. macOS packaging runs `scripts/build-macos.sh`: native arm64 links Homebrew GTK4, while CI uses an Intel runner with conda-forge GTK4 prefixes for both x86_64 and cross-compiled arm64. `scripts/bundle-macos-dylibs.sh` copies non-system dylibs into `Contents/Frameworks`, rewrites their install names, and copies schemas, icons, GTK settings and fontconfig data. A launcher sets `XDG_DATA_DIRS`, `GSETTINGS_SCHEMA_DIR`, `GTK_DATA_PREFIX` and `FONTCONFIG_FILE`; the app is ad-hoc signed and packed as DMG and tar.gz. Android is a pure Java `InputMethodService` in `android/`; `scripts/build-android.sh` runs `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` and produces a universal APK (minSdk 21, targetSdk 35).

All package formats set their version from `VERSION`, an exact `v*` tag or `GITHUB_REF_NAME`; untagged builds use `0.0.0`. `scripts/set-version.sh` updates the workspace manifest and `Cargo.lock` together. One CI workflow runs checks, Linux packages for x86_64 and aarch64, native Alpine packages in an Alpine container, Flatpak bundles, Windows packages (x86_64 and arm64), macOS bundles (x86_64 and arm64), the Android APK, and publishes tagged artifacts with SHA-256 checksums.

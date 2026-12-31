# Engineering Log

Short record of delivered engineering work. Verification entries name the environment used.

## 2026-12-31 — Kibo 0.5.0: writing styles, voice, stickers, GIF and desktop polish

- Added 13 Arabic writing styles with a style key and badge: dense, Quranic and light tashkeel; Arabizi digits and letters; tatweel elongation; ornate roses, stars and Quranic word frames; Egyptian, Gulf and Levantine dialect word maps. Character styles apply on each key press, word styles on space, punctuation or Enter, and Backspace removes a styled tashkeel unit using the engine's raw word buffer. Word styles now suppress the double-space rule on the same key press.
- Added desktop voice input: WinMM waveIn capture on Windows and existing Linux recorders, live waveform and live transcript insertion, recording that continues across pages, Voice settings for `tiny`/`base`/`small` models, model downloads and one-click official whisper.cpp installation with SHA-256 verification. WinMM capture keeps recording past the first 0.6 s by clearing only `WHDR_DONE`, keeps `WHDR_PREPARED`, rejects failed requeues and rejects silent recordings.
- Added the local sticker gallery in the emoji bottom bar with image picker, clipboard image/path paste, dragged files (including Windows `CF_HDROP`), `kibo/stickers` folder support and clipboard paste; added the clipboard edit card and full-page clipboard scrolling (drag, wheel, arrow/page keys) with the clipboard page footer removed.
- Expanded GIF support: KLIPY, GIPHY, Tenor and custom endpoint, settings endpoint field and `kibo set gif_endpoint`, localised search suggestions for all 75 locales, asynchronous previews, original-GIF download with size/time/signature checks, Windows animated GIF plus link copy with localised statuses and fallback, and one-day temp cleanup.
- Rebuilt the translation bar as two rounded pills with native language names, circular send, editable caret, target switch, automatic consent on source selection and correct RTL/LTR alignment. Added the desktop toolbar editor (`keyboard.toolbar_items`), letter-layout choices across every layout, show-on-input (`always`, `text`, `touch`) with Windows foreground text-field polling, optional `hide_on_physical_key`, above-taskbar placement, expanded mode anchored bottom centre and compact-size restoration on hide/show/collapse.
- Updated desktop pages and settings: eight-icon default toolbar, topmost settings window with Voice/GIF sections and per-row reset, colour pickers, clipboard context menu above the keyboard, RTL page labels, double-tap Shift Caps Lock, colour emoji fonts on Windows/macOS, Windows key sounds. Updated Android: local persistent clipboard history, emoji/kaomoji asset data and search, text-editing arrows, clipboard manager, localised labels, Android 14+ checks and edge-to-edge insets.
- Release tooling and documentation: one `.github/workflows/ci.yml` with current action releases and Inno Setup 7.1.1, tag-only version derivation, release notes extracted from `CHANGELOG.md`, and rewritten README, project status, architecture, release/distribution, decisions and changelog. Made the whisper CLI test fixture portable so the workspace test suite runs on Windows as well as Linux.
- Verification (Windows x86_64, Rust 1.101.0, GTK4 MSYS2 UCRT64): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass; Windows release build and Inno Setup installer build pass. Live tests on the installed Windows app verified Arabic and dialect word styles on space, ornate frames, tashkeel Backspace unit removal for dense and Quranic marks, double-space period, clipboard hook capture, auto-show text-field detection, minimize/show position restore, installer installation and launch, and settings persistence.
- Verification (Ubuntu 24.04 x86_64, Rust 1.101.0, GTK 4.14.5): `scripts/check-product.sh` passed with 471 unit tests at that time; `scripts/test-translate.sh` passes 33/33 against the local mock; headless Xvfb + Openbox checks cover overlay focus preservation, translation round trips and live settings; workflow YAML parses locally and scripts pass `bash -n`.

## 2026-12-29 — Unified keyboard layout, release tooling and documentation

- Desktop and Android keyboards share one compact dark layout: black background, dark rounded keys, teal special keys, white labels, language-labelled Space bar, pill bottom-row keys, six-icon toolbar with Arabic mirroring, permanent 1–0 number row, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows plus Shift and Backspace, two symbol pages and an 8×2 long-press symbol card with a round light-blue selection.
- Desktop added symbol/letters page keys, reference toolbar icons, popup grid, compact defaults and dead-parameter cleanup. Android replaced Canvas rows with `KiboKeyboardView`, `KiboLayouts` (cached rows), `KiboRenderer`, `KiboIcons`, `KiboPopup` and updated `KiboImeService`; fixed Android key taps by comparing pressed row/column.
- Release tooling: one `.github/workflows/ci.yml`, Windows installer smoke test moved into `scripts/test-windows-installer.ps1`, current action releases, Inno Setup 7.1.1 and refreshed `Cargo.lock` (zbus 6.11.0).

## 2026-12-29 — Android launcher, sizing and translation input

- Android added `MainActivity` setup screen and launcher entry, Arabic resources, edge-to-edge IME layout with inset-aware key grid, Android 14+ enabled/selected keyboard checks in `ImeStatus`, persistent local debug signing key and localised bottom-row labels.
- Desktop added `window_width`, `window_height` and `key_width` settings; shared window/root sizing in `window_metrics`; compact default geometry; custom Cairo toolbar icons; selectable new-line key; translation input replaced with a non-focusable Cairo caret widget with click placement, cursor/Home/End/Delete editing and a typing-target switch; Windows always-on-top re-assert.

## 2026-12-29 — State encapsulation and typed settings

- Made all `TransientState` and `SessionText` fields private and routed editing, provider probes, translation requests, channels and voice state through focused methods; moved the 1000-character input cap and digit conversion into `SessionText`.
- Replaced raw setting-key checks with typed `SettingValue` groups; exhaustive dispatch updates config and derives UI effects and log visibility; added tests covering every setting key and config-path redaction.

## 2026-12-29 — X11 overlay focus and live desktop verification

- Fixed X11 focus theft by the suggestion strip and translation bar: both overlays are created as DOCK windows with no-focus hints before first map, placed on every open and never rewrite WM_HINTS after mapping. Suggestion clicks and translation Enter inject into the previously focused application.
- Added keyboard-relative geometry for translation bar buttons for automation and verified live emoji insertion, Shift/Backspace/Enter, suggestion acceptance, translation round trips, drag move/restore, D-Bus hide/show and live sizing settings on Xvfb + Openbox.

## 2026-12-28 — Cross-platform packaging and Android IME

- Added Windows native tray icon, close-to-background, `--minimized` startup, runtime GTK environment bootstrap, named-mutex/named-pipe single-instance commands, application manifest, generated `.ico` icon and per-user Inno Setup installer with startup task and uninstall.
- Added macOS `Kibo.app` bundling with dependency rewriting, DMG/tar.gz output and x86_64/arm64 packaging; added standalone Android IME Java sources and universal APK build with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner`.
- Verified Linux and Windows x86_64 builds, Wine tray/installer smoke tests and shell checks; macOS, arm64 and Android package builds run in CI.

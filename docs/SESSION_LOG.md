# Engineering Log

Short record of delivered engineering work. Verification entries name the environment used.

## 2026-12-29 — Unified keyboard layout, release tooling and documentation

- Desktop and Android keyboards now share one compact dark layout: black background, dark rounded keys, teal special keys, white labels, language-labelled Space bar, pill bottom-row keys, six-icon toolbar with Arabic mirroring, permanent 1–0 number row, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows plus Backspace (no Shift), two symbol pages and an 8×2 long-press symbol card with a round light-blue selection.
- Desktop: added `KeyKind::SymbolsPage`/`LettersPage`, `GBOARD_SYMBOLS_PAGE1/2`, reference toolbar icons, popup grid, new defaults (`theme = dark`, `number_row = true`, `newline_key = false`, `window_height = 212`, `key_height = 34`) and dead-parameter cleanup in specs. Android: replaced the Canvas rows with `KiboKeyboardView`, `KiboLayouts` (cached rows), `KiboRenderer` (outlined emoji/comma key), `KiboIcons`, `KiboPopup` and updated `KiboImeService` toolbar actions, launcher colors and string resources. Fixed Android key taps by comparing pressed row/column instead of object identity.
- Removed merged development branches so `main` is the only branch; rewrote README, project status, architecture, release policy, decisions, changelog and this log around the current feature set, documenting that private mode, Fn, phone, hide and quick-paste controls are not shown in the compact desktop toolbar.
- Release tooling: kept one `.github/workflows/ci.yml`, moved the Windows installer smoke test into `scripts/test-windows-installer.ps1`, updated action versions to latest releases (`checkout` 7.0.1, `cache` 6.1.0, `upload-artifact` 7.0.2, `download-artifact` 8.0.2, `setup-java` 6.3.0, `rust-cache` 2.9.3, `cargo-deny-action` 2.1.5, `setup-msys2` 2.35.0), updated Inno Setup to 7.1.1 and refreshed `Cargo.lock` (zbus 6.11.0 and related crates).
- Verification (Ubuntu 24.04 x86_64, Rust 1.101.0, GTK 4.14.5): `cargo fmt --all -- --check` and `scripts/check-product.sh` exit 0 (formatting, Clippy with warnings denied, 471 unit tests: domain 249, engine 23, platform 89, desktop 110; desktop debug build); `scripts/test-translate.sh` passes 33/33 against the local mock; workflow YAML parses locally and scripts pass `bash -n`. Desktop live Xvfb :99 + Openbox verified the Arabic and German layouts, symbol pages, six-icon toolbar and popup selection. Android APK built with JDK 17 and platform 35; an API 30 x86_64 emulator verified English and Arabic layouts, symbol pages, emoji page, popup selection, typing, cursor-left and Backspace. GitHub Actions, Windows/macOS installers and physical devices were not run in this workspace.

## 2026-12-29 — Android launcher, sizing and translation input

- Android: added `MainActivity` setup screen and launcher entry, Arabic resources, edge-to-edge IME layout with inset-aware key grid, Android 14+ enabled/selected keyboard checks in `ImeStatus`, persistent local debug signing key and localized bottom-row labels.
- Desktop: added `window_width`, `window_height` and `key_width` settings; shared window/root sizing in `window_metrics`; compact default geometry; custom Cairo toolbar icons; selectable new-line key; translation input replaced with a non-focusable Cairo caret widget with click placement, cursor/Home/End/Delete editing and a typing-target switch; Windows always-on-top re-assert for keyboard and overlays.
- Verification: `scripts/check-product.sh` exit 0 (471 tests); translation CLI suite 33/33; Android APK built and installed on API 30 and API 35 emulators; live X11 desktop checks covered resizing and translation typing. Windows topmost and physical devices were not run here.

## 2026-12-29 — State encapsulation and typed settings

- Made all `TransientState` and `SessionText` fields private and routed editing, provider probes, translation requests, channels and voice state through focused methods; moved the 1000-character input cap and digit conversion into `SessionText`.
- Replaced raw setting-key checks with typed `SettingValue` groups; exhaustive dispatch updates config and derives UI effects and log visibility; added tests covering every setting key and config-path redaction.
- Verification (Ubuntu 24.04 x86_64, Rust 1.101.0, GTK 4.14.5): `scripts/check-product.sh` exit 0 (466 tests at that point), `scripts/test-translate.sh` 33/33, shell syntax and Markdown link checks clean.

## 2026-12-29 — X11 overlay focus and live desktop verification

- Fixed X11 focus theft by the suggestion strip and translation bar: both overlays are created as DOCK windows with no-focus hints before first map, placed on every open and never rewrite WM_HINTS after mapping (which crashes Openbox 3.6.1). Suggestion clicks and translation Enter inject into the previously focused application.
- Added keyboard-relative geometry for translation bar buttons (`tr_source`, `tr_target`, `tr_swap`, `tr_run`, `tr_close`) for automation.
- Verified live on Xvfb :99 with Openbox 3.6.1, xev and the local LibreTranslate mock: emoji insertion, Shift/Backspace/Enter, suggestion acceptance, translation bar open/close/reopen, target picker, translation typed into the focused app, drag move/restore, D-Bus `hide`/`show` and live sizing settings.

## 2026-12-28 — Cross-platform packaging and Android IME

- Added Windows native tray icon, close-to-background, `--minimized` startup, runtime GTK environment bootstrap, named-mutex/named-pipe single-instance commands, application manifest, generated `.ico` icon and per-user Inno Setup installer with startup task and uninstall.
- Added macOS `Kibo.app` bundling with dependency rewriting, DMG/tar.gz output and x86_64/arm64 packaging; added standalone Android IME Java sources and universal APK build with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner`.
- Verification: Linux and Windows x86_64 builds, Wine tray/installer smoke tests and shell checks passed in the workspace; macOS, arm64 and Android package builds run in CI; physical devices were not tested.

## 2026-12-28 — Writing, clipboard, emoji and translation features

- Added the 12-provider translation bar and CLI with 75 languages, consent, probes, cache, backoff, preview and undo; 75 interface locales with RTL support; Emoji 18.0 data, bundled color font, kaomoji CLI, grouped skin tones and similar Arabic letter groups; encrypted clipboard history with classification, filters, manager window, keyboard pages and encrypted storage; settings pages, layout editor and per-application rules; writing aids and swipe/gesture/gamepad/haptics integration.
- Updated all 75 locale catalogs and added tests for the new parsers, storage, typing rules and platform helpers.
- Verification: workspace unit tests, translation CLI suite and local package smoke checks passed; live compositor suites and external devices were limited by the available environment.

## 2026-12-28 — Workspace and module cleanup

- Renamed workspace crates to role-based names (`domain`, `engine`, `platform`, `desktop`), split oversized modules into facades with focused submodules, moved tests into sibling `tests.rs` files, renamed emoji assets to neutral names and refreshed compatible dependencies with committed `Cargo.lock`.
- Updated packaging, CI, scripts and documentation references; product identifiers stayed stable.
- Verification: workspace fmt, Clippy, unit tests and translation suite passed; shell scripts passed `bash -n`.

## 2026-12-26 — Desktop baseline and initial releases

- Established the GTK4 virtual keyboard on wlroots Wayland and X11 with focus-free windows, layout switching, single-instance D-Bus commands, `doctor`, tray icon, clipboard history, online translation CLI/panel, local English/Arabic suggestions, personal dictionary, configuration and packaging baseline; released `0.1.0` and `0.2.0` with navigation keys, dictionary CLI, source-language picker, configuration CLI and atomic settings.
- Verification: workspace tests, translation checks and local package builds passed in the development environment.

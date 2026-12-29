# Engineering Log

Short record of delivered engineering work. Verification entries name the environment used.

## 2026-12-29 — Release asset naming and changelog cleanup

- Standardized Linux package output names as `kibo-linux-<distribution>-<architecture>-<version>.<extension>` across the tarball, Debian, RPM, Arch, Alpine, AppImage and Flatpak build scripts.
- Removed per-package `.sha256` sidecar generation and excluded sidecars from release publishing; releases keep one `SHA256SUMS` file.
- Rewrote `CHANGELOG.md` in a clean, scannable Keep a Changelog format, updated release documentation and edited the published `v0.3.0` release assets and notes to match.
- Verification: shell syntax checks, package output dry runs with the tarball, Debian and Alpine scripts, YAML parse and `git diff --check`.

## 2026-12-29 — State encapsulation and typed settings

- Made all `TransientState` and `SessionText` fields private and routed session text, provider probe, translation request, channel, voice and translator editing operations through focused methods; `SessionText::MAX_INPUT_CHARS` owns the 1000-character input cap and Arabic-digit conversion.
- Replaced raw setting-key checks with typed `SettingValue` groups; `apply_to_config` dispatches exhaustively, typed methods derive reposition/always-on-top effects and log visibility, and one test parses, applies and classifies all 46 setting keys.
- `redact_config_error` takes the resolved `config.json` path; all settings save, reset and undo paths pass it explicitly.
- Added direct tests for translator text editing, translation cache, undo expiry, cleanup, translation finish/invalidation and config-path redaction.
- Verification (Ubuntu 24.04 x86_64, Rust 1.101.0, GTK 4.14.5): `scripts/check-product.sh` exit 0 (fmt/Clippy clean, 466 tests: domain 249, engine 23, platform 89, desktop 105; debug build), `scripts/test-translate.sh` 33/33, `bash -n` on Sway/X11 scripts, `git diff --check` and Markdown link/file-size checks clean. Live GUI and compositor suites were not run here.

## 2026-12-29 — Release consolidation and documentation

- Consolidated the working history on `main`, merged the remaining branch work, and replaced multiple overlapping CI files with one `.github/workflows/ci.yml` covering check and every package matrix.
- Updated CI actions to current releases, made release versions tag-only across all four workspace crates in `scripts/set-version.sh`, and refreshed the package matrix (Linux glibc/Alpine/Flatpak x86_64 and aarch64, Windows x86_64 and arm64, macOS x86_64 and arm64, universal Android APK).
- Rewrote README, repository guidelines, project status, architecture, release policy, decisions, changelog and this log around the current feature set; removed planning-only documents and stale references.
- Verification: the merged workflow parses as YAML; documentation links and file sizes checked; no runtime code changed in the documentation pass.

## 2026-12-29 — Host-free engine and privacy foundations

- Extracted session state into the neutral `engine` crate (depends only on `domain`): contract types, typed IDs, revisions, limits, word buffer, next-word context, page/modifier state, suggestions, autocorrect undo, privacy policy, one-touch private mode and deterministic `TestHost`; the desktop uses engine state for keyboard session behavior.
- Added desktop private-mode toolbar control and policy gates, GTK-free transient session cleanup, queued worker/voice event draining, late-reply rejection, `kibo wipe [--yes]` with safe-path checks, runtime log redaction and boundary tests for IPC, layout JSON, config JSON, GIF JSON, gamepad events, Hunspell fixtures, Hyprland JSON and endpoint validation.
- Verification: workspace fmt/Clippy/tests and translation CLI suite passed in the Ubuntu 24.04 workspace as recorded in project status; live compositor and cross-platform hardware checks remain outside this workspace.

## 2026-12-28 — Neutral workspace and module cleanup

- Renamed workspace crates and paths to neutral role-based names (`domain`, `engine`, `platform`, `desktop`), split oversized modules into facades with focused submodules, moved tests into sibling `tests.rs` files, renamed the emoji font asset to neutral `Color Emoji Font` naming, and refreshed compatible dependencies with committed `Cargo.lock`.
- Updated packaging, CI, scripts and documentation references; product-facing identifiers (`kibo` binary, app ID, D-Bus names, `KIBO_*` variables and XDG paths) stayed stable.
- Verification: workspace fmt, Clippy, unit tests and translation suite passed after the restructure; shell scripts passed `bash -n`.

## 2026-12-28 — Windows, macOS and Android packaging

- Added Windows native tray icon, close-to-background, `--minimized` startup, runtime GTK environment bootstrap, native named-mutex and named-pipe single-instance commands, application manifest, generated `.ico` icon and per-user Inno Setup installer with startup task and deterministic uninstall.
- Added macOS `Kibo.app` bundling with dependency rewriting, DMG/tar.gz output and x86_64/arm64 packaging; added standalone Android IME Java sources and universal APK build with `aapt2`/`javac`/`d8`/`zipalign`/`apksigner`.
- Verification: Linux and Windows x86_64 builds, Wine tray/installer smoke tests and shell script checks passed in the workspace; macOS, arm64 and Android package builds run in CI.

## 2026-12-28 — Writing, clipboard, emoji and translation features

- Added the 12-provider translation bar/CLI with 75 languages, consent, probes, cache, backoff, preview and undo; 75 interface locales with RTL support; Emoji 18.0 data, color font registration, kaomoji CLI, grouped skin tones and similar Arabic letter groups; encrypted clipboard history with classification, filters, manager window, keyboard pages and encrypted storage; settings pages, layout editor and per-application rules; writing aids and swipe/gesture/gamepad/haptics integration.
- Updated all 75 locale catalogs and added tests for the new parsers, storage, typing rules and platform helpers.
- Verification: workspace unit tests, translation CLI suite and local package smoke checks passed in the workspace; live compositor suites and external device tests were limited by the available environment.

## 2026-12-26 — Desktop baseline and initial releases

- Established the GTK4 virtual keyboard on wlroots Wayland and X11 with focus-free window behavior, layout switching, single-instance D-Bus commands, `doctor`, tray icon, clipboard history, translation CLI/panel, local suggestions, personal dictionary, configuration and packaging baseline; released `0.1.0` and `0.2.0` changes (navigation keys, dictionary CLI, source-language picker, configuration CLI and atomic settings).
- Verification: workspace tests, translation checks and local package builds passed in the development environment.

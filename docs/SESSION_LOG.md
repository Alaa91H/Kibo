# Engineering Log

Short record of delivered engineering work. Verification entries name the environment used.

## 2027-01-02 — 0.6.0: workspace restructure, dependency refresh and release

- Restructured internal names to neutral conventions: spike crates renamed to `probe`, `inject`, `overlay`, `sni`, `clip`, `inputsrc` and `atspi` (package/binary names, tray title, `SPIKE_*` environment variables, target directories); Android Java classes renamed to `ImeService`, `KeyboardView`, `KeyboardPages`, `ClipboardPage`, `EmojiPage`, `Hit`, `PanelDraw`, `Layouts`, `ClipboardStore`, `EmojiData`, `Icons`, `Popup`, `Renderer`, `Strings`, `InputModes`, `InputModesTest` with `ic_launcher.xml`; the Windows tray class is `Keyboard.TrayWindow`, the backup bundle field is `backup_version`, and test-harness field windows use neutral names; stable product identifiers and the Android package kept for compatibility.
- Split oversized modules into facade files with focused submodules: `domain::arabic_styles/*` (marks, dialects, tables, arabized, tests), `domain::gif/*` (providers, policy, urls, suggestions, parse), `desktop::rows::build/*` (finish, helpers, key_style, scroll, suggestion_strip), `rows/clipboard_actions`, `rows/toolbar_state`, `settings_ui/pages/*` (appearance, typing, keyboard), `toolbar_icons/glyphs`, `voice_ui/fx`, `emoji_ui/feed` and `platform::voice/engine`; the Android `KeyboardView` was split into `KeyboardView` (host/touch), `KeyboardPages` (key geometry and menu/edit/toolbar drawing), `ClipboardPage`, `EmojiPage`, `Hit` and `PanelDraw`.
- Dependency refresh: updated `anyhow 1.0.106`, `async-trait 0.1.96`, `bitflags 2.13.4`, `cc 1.17.0`, `find-msvc-tools 0.1.19`, `js-sys 0.3.109`, `ksni 0.4.1`, `serde_json 1.0.158`, `smallvec 1.16.8`, `syn 3.0.15`, `thiserror 2.0.32`, `uuid 1.30.1`, `wasm-bindgen 0.2.132`, `zbus 6.12.0`, `zbus_macros 6.12.0` and `zbus_utils 6.3.0`; removed the transitive `zruntime 0.2.5`; refreshed `spikes/Cargo.lock`; synced `packaging/flatpak/cargo-sources.json` with `Cargo.lock`; removed the obsolete `zruntime` skip from `deny.toml`.
- Rewrote `.github/workflows/ci.yml` as one workflow with a single version job that derives the tag version once and passes it to the package jobs; the release job extracts `CHANGELOG.md` notes and updates an existing release instead of failing. `build-windows.sh` and `build-macos.sh` now apply an exact `v*` tag through `scripts/set-version.sh` before compiling, and `build-android.sh` handles Windows classpath separators and paths. All action versions and Inno Setup 7.1.1 are current.
- Rewrote README, project status, architecture, release/distribution, decisions and session log in concise English; merged all data source notes into `THIRD_PARTY_NOTICES.md` and removed the separate markdown files under `data/`; added English keyboard and settings screenshots under `docs/screenshots/`; kept local development notes out of version control with Git's local exclude file.
- Verified in this workspace (Windows x86_64, Rust 1.101.0, GTK4 MSYS2 UCRT64, JDK 27, Android SDK 35): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (509 passed), `scripts/test-translate.sh` (28/28), Android `InputModesTest` (`ok`) and signed universal APK build with `KIBO_VERSION=0.6.0`, Flatpak source-list checks, workflow YAML parsing and real English keyboard and settings screenshots.

## 2027-01-02 — Provider registry, preview workers, private toolbar and Space-swipe language

- Unified provider metadata in `domain::gif::PROVIDERS` (gifs.so, GifSnap, KLIPY, GIPHY, Custom, StickersAPI) and one `run_fallback` loop shared by the GIF tab, sticker tab and CLI; added keyless gifs.so featured/search and sticker fallbacks with async preview workers and per-tab cancellation.
- Added the opt-in `private` toolbar item, `keyboard.space_swipe_language` with capability-aware language cycling, the floating writing-style list with `arabized_english`, localized style and toolbar labels, snippets, per-app learning/clipboard rules and editors, backup export/import, live config reload, Android clipboard privacy and input-field punctuation, and Android `InputModesTest`.
- Fixed drag re-entrancy guards, repeat/release handling after swipes, stale word tracking under writing styles, RTL window mirroring, editable-field text direction and suggestion-strip placement. Verified with workspace tests, live Windows UI checks and Android APK builds.

## 2026-12-31 — 0.5.0 features

- Added voice input with live visualizer and model management, sticker gallery, clipboard edit card and scrolling, richer GIF search and Windows GIF clipboard copy, toolbar editor, window/layout options, expanded mode, and a rebuilt translation bar.
- Added Android clipboard manager, text-editing arrows, emoji/kaomoji picker and localized strings. Verified on Windows and Android builds.

## 2026-12-31 — 0.4.0 unified design

- Introduced the shared dark Gboard-style layout, symbol pages, compact toolbar, key/window size settings and translation caret editing on desktop and Android; consolidated packaging into one CI workflow with Inno Setup 7.1.1.

## 2026-12-29 — 0.3.0 cross-platform baseline

- Consolidated the GTK4 desktop app (Linux, Windows, macOS), standalone Android IME, workspace crates, translation bar, clipboard encryption, emoji data, voice transcription interface, settings window, 75 locales and release tooling.

## 2026-12-26 — 0.1.0 and 0.2.0 foundations

- Initial virtual keyboard for wlroots Wayland and X11 with focus-free window behaviour, layout switching, single-instance commands, clipboard history, translation CLI/panel, suggestions, personal dictionary and desktop packaging.

# Repository Guidelines

This file describes how Kibo is organized, built, tested and released. Follow it for every change.

## Layout

| Path | Responsibility |
|---|---|
| `crates/domain` | Pure domain logic with no OS, GTK or network calls: keysyms, XKB layouts, config, pages, layout JSON, clipboard storage and crypto, translation text helpers, suggestions, dictionaries, Hunspell, swipe, voice and GIF helpers |
| `crates/engine` | Host-free synchronous keyboard engine: session state, word buffer, Shift/modifiers, pages, suggestions, undo, privacy policy, contract types and deterministic test host; depends only on `domain` |
| `crates/platform` | Linux integration: injection backends, capability probe and `doctor`, input sources, active window, clipboard watchers, network translation providers, voice capture, haptics, gamepad, tray |
| `crates/desktop` | The `kibo` binary: GTK4 window, pages, settings, layout editor, translation bar, clipboard manager, i18n, CLI |
| `packaging/` | Desktop entry, SVG icon, AppStream metadata, man page, Flatpak manifest |
| `scripts/` | Build, packaging, install, version and integration test entry scripts; `scripts/lib/m1-sway/` and `scripts/lib/m1-x11/` hold the ordered chunks sourced by the headless suites |
| `data/` | Runtime-loadable and embedded word lists, frequency/n-gram data, emoji/kaomoji data, Hunspell dictionaries, translation detection data, sounds and 75 interface catalogs |
| `docs/` | Project status, architecture, release policy, decisions and session log |
| `spikes/` | Feasibility prototypes kept outside the product workspace |

## Build and check

Run from the repository root on Linux:

```bash
bash scripts/ci-install-deps.sh   # Ubuntu 24.04 build dependencies and layer-shell when missing
bash scripts/check-product.sh     # cargo fmt --check, clippy -D warnings, unit tests, debug build
bash scripts/build-release.sh     # release binary with $ORIGIN/../lib/kibo runpath
bash scripts/test-translate.sh    # translation CLI suite against a local mock server
```

Headless integration suites are `scripts/test-m1-sway.sh` and `scripts/test-m1-x11.sh`. They need a prepared environment with Sway, grim, wl-clipboard, Xvfb, Openbox, xdotool and xclip. Logs go to `target/test-logs/`.

## Coding rules

- Use stable Rust (edition 2024) and the official crate APIs already in the workspace. Do not add a dependency without a clear reason.
- Keep `domain` free of OS, GTK and network calls; put platform code in `platform` and UI code in `desktop`.
- Keep `engine` host-free: it depends only on `domain`, has no OS, GTK, file, network, thread, clock or screen calls, and receives monotonic timestamps from its host.
- Do not use root, udev rules, `uinput`, kernel modules or system extensions. Kibo is a regular desktop application.
- Do not use `unwrap()` or `expect()` on fallible system paths: sessions, files, IPC and injection.
- Never fake success. `doctor` and logs must report `supported`, `partial` or `unsupported` with a reason when a capability or backend is missing.
- Translation stays online-only through free services; do not add a local translation engine or model download. Any network request of user text requires explicit consent; the fixed `hello` availability probe is the only pre-consent request.
- Digits rule: Western digits `0123456789` are the default (`keyboard.digit_style = "latin"`). `arabic` is an explicit opt-in that shows Arabic-Indic digits (٠–٩) on keyboard digit keys, number/symbol/phone rows, alternates and the `١٢٣` mode key only while the active layout is Arabic-script (`ara`, `fa`, `ur`, `ps`, `sd`, `ckb` or a custom layout with Arabic letters). Only pure digit keys are styled. Every internal text path calls `domain::digits::latin_digits`: translation input/output, clipboard save/paste, dictionary, suggestions, emoji/kaomoji text, voice input and user-added text.
- Privacy: no keystroke log and no translation log on disk. Clipboard history is local, stored under `$XDG_DATA_HOME/kibo/` with owner-only permissions (0600), encrypted at rest, never logged, and controllable through pause, expiry and persistence settings.
- Keep workspace crates, internal modules, assets and test files neutrally named and role-based (`domain`, `engine`, `platform`, `desktop`; descriptive submodules); do not put the product name or versions into internal file or directory names. Product-facing integration identifiers (the `kibo` binary, app ID, packaging files, D-Bus names, CLI/commands and `KIBO_*` environment variables) stay stable.
- Keep modules focused and files under 500 lines. Split a large module into a facade file plus a submodule directory grouped by responsibility (state/model, actions, persistence, UI builders), and keep unit tests in sibling `tests.rs` modules. Put long data tables in `data/` files with embedded fallback rather than long constant arrays.
- Interface text is available in 75 languages from embedded JSON catalogs (`data/i18n/<code>.json`, loaded by `desktop/src/i18n_catalog.rs` into `Strings` with English fallback and RTL for Arabic-script languages and Hebrew). Keep every user-visible string in the catalogs and in `Strings` instead of hard-coding it. Repository documents are in English.
- Secondary windows (settings, clipboard manager, layout editor) must be focusable and usable with the keyboard; the main keyboard window keeps working without focus.
- Every behavior change needs a test at the cheapest useful level: a unit test in `domain`, or an integration check in the Sway/X11 suites where those apply.
- Keep `Cargo.lock` committed and in sync.

## Documentation

Update the relevant files in the same change:

- `CHANGELOG.md` for user-visible additions, changes and fixes (English, Keep a Changelog style, newest first).
- `docs/PROJECT_STATUS.md` when capabilities, verification counts or limitations change.
- `docs/DECISIONS.md` for design decisions; `docs/ARCHITECTURE.md` for structural changes.
- `docs/ROADMAP.md` for versioning, supported targets, packaging formats and the CI release process.
- `docs/SESSION_LOG.md` with a short entry for each engineering session.
- `README.md` when user-facing commands, features, configuration or packaging change.

State only what was verified, and say which environment verified it.

## Commit and release conventions

- Write commit messages in the imperative mood with Conventional Commit prefixes (`feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`). Keep the subject short and explain the reason in the body.
- Keep commits focused: one logical change per commit.
- Work on `main`; do not leave stale branches behind.
- Release versions come only from git tags named `vMAJOR.MINOR.PATCH`. Never hardcode a release version: `Cargo.toml` carries the `0.0.0` placeholder, and the single CI workflow (`.github/workflows/ci.yml`) sets the workspace version and `Cargo.lock` for all four crates from the tag, verifies `kibo --version`, builds packages for Linux x86_64/aarch64, Windows x86_64/arm64, macOS x86_64/arm64 and Android, and publishes a GitHub release with checksums.
- Before tagging, update `CHANGELOG.md`, run `scripts/check-product.sh`, the integration suites available in the environment, and make sure the tree is clean.

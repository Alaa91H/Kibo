# Repository Guidelines

This file describes how Kibo is organised, built, tested and released. Follow it for every change.

## Layout

| Path | Responsibility |
|---|---|
| `crates/kibo-core` | Pure domain logic with no OS calls: keysyms, XKB layout rows, config, static pages, fixed digits conversion, clipboard history, translation text helpers, word suggestions, personal dictionary |
| `crates/kibo-platform` | Linux desktop integration: injection backends, capability probe and `doctor`, input source adapters, clipboard watchers, translation providers, tray icon |
| `crates/kibo-app` | The `kibo` binary: GTK4 window, pages, translation panel, suggestion bar, i18n, X11 window hints |
| `spikes/` | Phase 0 feasibility prototypes and their test harnesses; excluded from the product workspace |
| `packaging/` | Desktop entry and scalable SVG application icon |
| `scripts/` | Environment setup, checks, user install script and integration suites |
| `data/` | Planned data files loaded at runtime (dictionaries, frequency lists, emoji and kaomoji) instead of long constant arrays; introduced by Phases 5–6 |
| `docs/` | Project status, architecture, roadmap, decisions, session log |

## Build and check

Run from the repository root on Linux or WSL2 Ubuntu 24.04:

```bash
bash scripts/check-product.sh   # cargo fmt --check, clippy -D warnings, unit tests, debug build
bash scripts/check-spikes.sh    # Phase 0 spikes
```

Integration suites (need a prepared environment, see `scripts/wsl-provision.sh`):

```bash
bash scripts/test-m1-sway.sh
bash scripts/test-m1-x11.sh
bash scripts/test-translate.sh
```

They write logs under `target/test-logs/`, which is ignored by git.

## Coding rules

- Use stable Rust (edition 2024) and the official crate APIs already in the workspace. Do not add a dependency without a clear reason.
- Keep `kibo-core` free of OS, GTK and network calls; put platform code in `kibo-platform` and UI code in `kibo-app`.
- Do not use root, udev rules, `uinput`, kernel modules or system extensions. Kibo is a regular desktop application.
- Do not use `unwrap()` or `expect()` on fallible system paths (sessions, files, IPC, injection).
- Never fake success. `doctor` and logs must report `unsupported` or `partial` with a reason when a capability or backend is missing.
- Translation stays online-only through free services; do not add a local translation engine or model download. Any network request requires explicit consent.
- Digits rule: Kibo types and displays only the Latin digits `0123456789`. Never show or emit Arabic-Indic (U+0660–U+0669) or Extended Arabic-Indic/Persian (U+06F0–U+06F9) digits; there is no toggle. Pass every text path through `kibo_core::digits::latin_digits` (keys, alternates, suggestions, dictionary input, translation input and output, panel, clipboard on save and paste, emoji/kaomoji text, user-added text, voice input) and never build digit keys from the XKB layout.
- Privacy: no keystroke log and no translation log on disk. A local clipboard history on disk is allowed only as designed in ADR-0016: stored under `$XDG_DATA_HOME/kibo/` with owner-only permissions (0600), content never logged, clear hint in the window, pause switch, optional expiry and optional encryption.
- Keep modules focused; prefer files under about 500 lines. Put long data tables (dictionaries, frequency lists, emoji, kaomoji) in data files loaded at runtime instead of long constant arrays.
- Interface text is Arabic and English; repository documents are in English.
- Secondary windows (settings, clipboard editor) must be focusable and usable with the keyboard; the main keyboard window keeps working without focus.
- Every behaviour change needs a test at the cheapest useful level (unit test in `kibo-core`, or an end-to-end check in the Sway/X11 suites). Every phase in `docs/ROADMAP.md` adds its acceptance tests.
- Work through the completion plan one phase at a time: finish a phase, run its checks, commit, report (done, tested where, unverified, open issues), then wait for approval before the next phase.
- Keep `Cargo.lock` committed and in sync.

## Documentation

Update the relevant files in the same change:

- `CHANGELOG.md` for user-visible additions, changes and fixes (English, Keep a Changelog style, newest first).
- `docs/PROJECT_STATUS.md` when status, verification counts or limitations change.
- `docs/DECISIONS.md` for design decisions; `docs/ARCHITECTURE.md` for structural changes.
- `docs/ROADMAP.md` when planned work moves between planned and done.
- `docs/SESSION_LOG.md` with a short entry for each completed work session.
- `README.md` when user-facing commands, features or configuration change.

State only what was verified, and say which environment verified it.

## Commit and release conventions

- Write commit messages in the imperative mood with Conventional Commit prefixes (`feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`). Keep the subject short and explain the reason in the body.
- Keep commits focused: one logical change per commit.
- Work on `main`; do not leave stale branches behind.
- Release versions come only from git tags named `vMAJOR.MINOR.PATCH`. Never hardcode a release version: `Cargo.toml` carries the `0.0.0` placeholder, and the CI release job sets the workspace version from the tag, verifies `kibo --version`, packages the tarball with a checksum and publishes the GitHub release.
- Before tagging, update `CHANGELOG.md`, run `scripts/check-product.sh` and the integration suites, and make sure the tree is clean.

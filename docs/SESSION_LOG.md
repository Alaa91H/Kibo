# Engineering Log

## 2026-12-28 — Repository consolidation and release engineering

- Consolidated work onto `main`, removed obsolete branches and extra documentation, and kept only the requested documents plus legal attribution files (`LICENSE`, `THIRD_PARTY_NOTICES.md`, data source notices and sound attribution).
- Rewrote `README.md`, `AGENTS.md`, `docs/PROJECT_STATUS.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, `docs/DECISIONS.md`, `CHANGELOG.md` and this log in concise English describing the current feature set, architecture, limitations and distribution targets.
- Reworked packaging: shared staging, private `libgtk4-layer-shell.so.0` with runpath, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage, Flatpak with runtime 26.08, universal tarball, AppStream metadata, manual page and multi-architecture naming for x86_64 and aarch64.
- Replaced CI with a single workflow using current action versions, tag-only version derivation, x86_64/aarch64 package builds, native Alpine packaging, Flatpak verification and checksummed GitHub releases.
- Updated `scripts/set-version.sh` to keep `Cargo.lock` in sync with the tag-derived workspace version.
- Verification: formatting, Clippy with warnings denied, 403 unit tests, debug and release builds, translation CLI suite, local package assembly checks and workflow/script syntax checks.

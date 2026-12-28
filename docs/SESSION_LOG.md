# Engineering Log

## 2026-12-28 — Repository consolidation and release engineering

- Consolidated work onto `main`, removed obsolete branches and extra documentation, and kept only the requested documents plus legal attribution files (`LICENSE`, `THIRD_PARTY_NOTICES.md`, data source notices and sound attribution).
- Rewrote `README.md`, `AGENTS.md`, `docs/PROJECT_STATUS.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, `docs/DECISIONS.md`, `CHANGELOG.md` and this log in concise English describing the current feature set, architecture, limitations and distribution targets.
- Reworked packaging: shared staging, private `libgtk4-layer-shell.so.0` with runpath, `.deb`, `.rpm`, Arch `.pkg.tar.zst`, Alpine `.apk`, AppImage, Flatpak with runtime 26.08, universal tarball, AppStream metadata, manual page and multi-architecture naming for x86_64 and aarch64.
- Replaced CI with a single workflow using current action versions, tag-only version derivation, x86_64/aarch64 package builds, native Alpine packaging, Flatpak verification and checksummed GitHub releases.
- Updated `scripts/set-version.sh` to keep `Cargo.lock` in sync with the tag-derived workspace version.
- Verification: formatting, Clippy with warnings denied, 403 unit tests, debug and release builds, translation CLI suite, local package assembly checks and workflow/script syntax checks.

## 2026-12-28 — Native Windows installer, tray, startup and background mode

- Added native Win32 tray support (`tray_windows.rs`) with left-click toggle, localized right-click menu, Explorer-restart restore, sign-in retry while Explorer starts and shutdown cleanup; Windows close hides to the tray, `--minimized` starts hidden with fallback, the tray poller runs at 50 ms, and `doctor` reports Windows tray as supported. Other platforms keep their existing close and startup behavior.
- Added Windows runtime environment bootstrap for bundled GTK/schemas/fonts/loaders/data, bundled `gdbus.exe` for GApplication single-instance commands, generated multi-size `kibo.ico`, `kibo.exe.manifest`, `kibo.iss`, `scripts/build-windows-installer.sh` and CI installer build/smoke-test steps with timeouts and uninstall-while-running coverage.
- Installer and uninstaller stop a running tray instance, wait for `Kibo.TrayWindow` to disappear and allow the autolaunched D-Bus helper to exit before replacing or removing files; no `kibo.exe` is launched when no tray instance exists.
- Fixed gdk-pixbuf loader cache generation to query the MSYS2 prefix from the prefix so cached paths are relative to the application root and survive relocation.
- Verification: host `cargo fmt`, Clippy and 404 unit tests; Windows target `cargo check` for `kibo-platform` and `kibo-app` with Zig cross C compiler and stub pkg-config files; `kibo.iss` compiled with Inno Setup 6.7.4 under Wine; silent install/uninstall of a test build in a win32 Wine prefix verified files, Start Menu/desktop shortcuts, Run entry and uninstall cleanup. Real Windows tray/autostart/background execution, uninstall while running and the arm64 installer were not run in this Linux workspace; the CI Windows smoke test covers them on Windows runners.

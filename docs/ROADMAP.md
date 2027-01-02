# Release and Distribution

Kibo is released from `main` only. This document describes versioning, supported targets, package formats and the CI release process.

## Versioning

- Versions come only from git tags named `vMAJOR.MINOR.PATCH` (pre-release suffixes are allowed).
- `Cargo.toml` keeps `0.0.0` as a placeholder. `scripts/set-version.sh` derives the version from the tag and updates `[workspace.package].version` and all four workspace crate entries in `Cargo.lock`.
- Untagged builds package as `0.0.0`; CI derives the version once from a `v*` tag and passes it to every package job, and publishes only for tags.
- Release history is recorded in `CHANGELOG.md`. Each tagged release publishes release notes taken verbatim from the matching version section.

## Supported targets

| Target | Architecture | Requirements |
|---|---|---|
| Debian / Ubuntu | x86_64, aarch64 | glibc 2.39+, GTK 4.14+, X11 or wlroots Wayland session |
| Fedora / RHEL-compatible / openSUSE | x86_64, aarch64 | glibc 2.39+, GTK 4.14+, X11 or wlroots Wayland session |
| Arch Linux | x86_64, aarch64 | Current GTK 4 and glibc, X11 or wlroots Wayland session |
| Alpine Linux | x86_64, aarch64 | Alpine 3.25+, GTK 4.14+, X11 or wlroots Wayland session |
| Flatpak | x86_64, aarch64 | `org.gnome.Platform//51`, wlroots Wayland or X11 fallback |
| Generic Linux | x86_64, aarch64 | glibc 2.39+, GTK 4.14+ |
| Windows 10/11 | x86_64, arm64 | Portable ZIP or per-machine Inno Setup 7 installer into `C:\Program Files\Kibo`; GTK4 bundled; Win32 `SendInput`; tray, startup at sign-in, close-to-background, `--minimized`, voice capture and above-taskbar placement |
| macOS 12+ | x86_64, arm64 | `Kibo.app` with bundled GTK4 libraries; Accessibility permission for key injection |
| Android 5.0+ (API 21+) | Universal APK (all ABIs) | Standalone Arabic/English IME with shared Gboard-style layout, six-icon toolbar, symbol pages, clipboard manager, text-editing arrows, emoji/kaomoji picker, 8×2 popup and clipboard/cursor/translate/settings actions |

Linux desktop injection and focus-free windows require X11, Sway/wlroots or Hyprland; GNOME and KDE Wayland have no supported virtual-keyboard path and are reported as unsupported by `kibo doctor`. Windows and macOS provide native injection, clipboard integration, config/data fallbacks and single-instance commands; Linux-only adapters and devices are reported as unsupported. The Android app is an on-screen keyboard (IME); desktop translation bar, tray, voice input and full clipboard history are not part of the APK.

## Package formats

| Format | Script | Output |
|---|---|---|
| Universal Linux tarball | `scripts/build-tarball.sh` | `kibo-linux-generic-<arch>-<version>.tar.gz` with binary, private library, data, desktop files, docs and `install.sh` |
| Debian package | `scripts/build-deb.sh` | `kibo-linux-deb-<arch>-<version>.deb` |
| RPM package | `scripts/build-rpm.sh` | `kibo-linux-rpm-<arch>-<version>.rpm` built on any host with `rpmbuild` |
| Arch package | `scripts/build-arch.sh` | `kibo-linux-arch-<arch>-<version>.pkg.tar.zst` |
| Alpine package | `scripts/build-apk.sh` | `kibo-linux-alpine-<arch>-<version>.apk` built on Alpine |
| AppImage | `scripts/build-appimage.sh` | `kibo-linux-appimage-<arch>-<version>.AppImage` |
| Flatpak bundle | `scripts/build-flatpak.sh` | `kibo-linux-flatpak-<arch>-<version>.flatpak` |
| Windows setup `.exe` | `scripts/build-windows-installer.sh` | `kibo-windows-<arch>-<version>-setup.exe` with per-machine install into `C:\Program Files\Kibo`, shortcuts, startup task and uninstaller |
| Windows portable ZIP | `scripts/build-windows.sh` | `kibo-windows-<arch>-<version>-portable.zip` |
| macOS DMG and tar.gz | `scripts/build-macos.sh` | `kibo-macos-<arch>-<version>.dmg` and `.tar.gz` |
| Android universal APK | `scripts/build-android.sh` | `kibo-android-universal-<version>.apk` |

Linux artifacts follow the `<name>-<os>-<distribution>-<architecture>-<version>.<extension>` naming pattern, where `<distribution>` is `deb`, `rpm`, `arch`, `alpine`, `appimage`, `flatpak` or `generic` and `<architecture>` is `x86_64` or `aarch64`. Published releases include a single `SHA256SUMS` file and no per-asset `.sha256` sidecars.

All native Linux packages install the binary to `/usr/bin/kibo`, private libraries to `/usr/lib/kibo`, data (including the bundled `fonts/ColorEmojiFont-Regular.ttf` color emoji font and its OFL license) to `/usr/share/kibo/data`, desktop files to `/usr/share/applications`, the official dark minimal icon to `/usr/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg`, AppStream metadata to `/usr/share/metainfo`, the manual page to `/usr/share/man/man1` and documentation to `/usr/share/doc/kibo`. Windows packaging uses `packaging/windows/kibo.ico`, macOS uses `packaging/macos/Kibo.icns`, and Android uses `android/res/drawable/ic_launcher.xml`.

## CI and release process

`.github/workflows/ci.yml` is the single workflow file. It contains:

- `version`: derives the release version once from a `v*` tag (`0.0.0` otherwise) with `scripts/set-version.sh` and exposes it as a job output.
- `check`: formatting, Clippy with warnings denied, `cargo-deny` policy check, workspace unit tests, translation CLI suite and debug build.
- `linux-packages`: Ubuntu 24.04 x86_64 and aarch64 builds of the tarball, Debian package, RPM, Arch package and AppImage, with version verification and artifact upload.
- `alpine`: native Alpine 3.25 x86_64 and aarch64 builds of the Alpine package with simulated install check.
- `flatpak`: x86_64 and aarch64 Flatpak bundles using `org.gnome.Platform//51` and the Rust SDK extension.
- `windows`: x86_64 UCRT64 and arm64 CLANGARM64 portable ZIP and Inno Setup 7 installer builds, with a silent install/tray/background/command/uninstall smoke test on Windows runners.
- `macos`: x86_64 and arm64 bundles built against conda-forge GTK4, with dependency and signature verification.
- `android`: universal APK build with manifest, SDK level and `classes.dex` checks.
- `release`: tag-gated job that checks out the repository, downloads all artifacts, generates a single `SHA256SUMS` file, extracts the matching `CHANGELOG.md` section as release notes and publishes the GitHub release for a `v*` tag (an existing release for the tag is updated with the current assets and notes).

The workflow uses current action releases (`actions/checkout@v7.0.1`, `actions/cache@v6.1.0`, `actions/upload-artifact@v7.0.2`, `actions/download-artifact@v8.0.2`, `actions/setup-java@v6.3.0`, `Swatinem/rust-cache@v2.9.3`, `EmbarkStudios/cargo-deny-action@v2.1.5`, `msys2/setup-msys2@v2.35.0`) and Inno Setup 7.1.1.

## Publishing a release

1. Add the release section to `CHANGELOG.md` with the version and date and keep the tree clean.
2. Run `scripts/check-product.sh` and `scripts/test-translate.sh`.
3. Tag `vMAJOR.MINOR.PATCH` and push the tag; CI derives and verifies the version, builds every artifact and publishes the release with the changelog notes and checksums.

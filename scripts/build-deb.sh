#!/usr/bin/env bash
# Build a Debian/Ubuntu .deb package for Kibo.
# Usage: scripts/build-deb.sh [--binary PATH]
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-deb.sh [--binary PATH]
Builds dist/kibo-linux-deb-<arch>-<version>.deb, where <arch> is x86_64 or
aarch64. Set VERSION or create an exact v* tag to set the version; otherwise
0.0.0 is used. Needs dpkg-deb and a release binary built with
scripts/build-release.sh.
EOF
}

parse_binary_arg "$@"
require_binary
command -v dpkg-deb >/dev/null 2>&1 || die "dpkg-deb is required"
command -v gzip >/dev/null 2>&1 || die "gzip is required"

VERSION="$(resolve_version)"
DEB_VERSION="${VERSION//-/\~}"
# Package metadata keeps Debian architecture names; the release file uses
# the shared Linux architecture names (x86_64 and aarch64).
ARCH="$(resolve_arch)"
DEB_ARCH="$(deb_arch)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
PKG="$WORK/kibo_${DEB_VERSION}_${DEB_ARCH}"
stage_kibo_tree "$PKG"
install -m 0644 "$PKG_ROOT/LICENSE" "$PKG/usr/share/doc/kibo/copyright"
mkdir -p "$PKG/DEBIAN"
( cd "$PKG" && find usr -type f -print0 | sort -z | xargs -0 md5sum ) > "$PKG/DEBIAN/md5sums"
chmod 0644 "$PKG/DEBIAN/md5sums"

INSTALLED_SIZE="$(du -sk "$PKG/usr" | cut -f1)"
cat > "$PKG/DEBIAN/control" <<EOF
Package: kibo
Version: ${DEB_VERSION}
Section: utils
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_SIZE}
Depends: libgtk-4-1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Recommends: wl-clipboard, xclip, xdotool, xdg-desktop-portal
Maintainer: ${PKG_MAINTAINER}
Homepage: ${PKG_HOMEPAGE}
Description: Virtual keyboard, writing assistant and online translator
 Kibo types into the focused application without taking keyboard focus on
 wlroots Wayland and X11. It provides a GTK4 virtual keyboard built from the
 active layout, 76 writing layouts and a custom layout editor, English and
 Arabic typing aids with bundled Hunspell dictionaries, emoji and kaomoji
 browsers, encrypted clipboard history, 12 online translation providers,
 offline voice transcription through external whisper-cli, 75 interface
 languages and focusable settings, clipboard manager and layout editor.
EOF

OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
OUT="$OUT_DIR/$(linux_asset_name deb "$ARCH" "$VERSION" deb)"
dpkg-deb --root-owner-group -Zxz -b "$PKG" "$OUT" >/dev/null
echo "built $OUT"
dpkg-deb --info "$OUT" | sed -n '1,14p'

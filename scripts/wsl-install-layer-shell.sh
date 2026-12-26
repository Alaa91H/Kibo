#!/usr/bin/env bash
# Build and install gtk4-layer-shell from source in WSL Ubuntu 24.04.
# Ubuntu 24.04 has no libgtk4-layer-shell-dev package (prompt section 5).
# Run as root inside WSL:  wsl -d Ubuntu-24.04 -u root -- bash scripts/wsl-install-layer-shell.sh
set -euo pipefail

if pkg-config --exists gtk4-layer-shell-0 2>/dev/null; then
  echo "gtk4-layer-shell already installed: $(pkg-config --modversion gtk4-layer-shell-0)"
  exit 0
fi

export DEBIAN_FRONTEND=noninteractive
VERSION="1.3.0"
TARBALL="gtk4-layer-shell-${VERSION}.tar.gz"
URL="https://github.com/wmww/gtk4-layer-shell/archive/refs/tags/v${VERSION}.tar.gz"
WORK="/var/tmp/gtk4-layer-shell-build"

apt-get update -qq
apt-get install -y --no-install-recommends meson ninja-build gobject-introspection libgirepository1.0-dev python3-pil python3-pyqt5 qtwayland5 ca-certificates curl >/dev/null

rm -rf "$WORK"
mkdir -p "$WORK"
cd "$WORK"
curl -fsSL -o "$TARBALL" "$URL"
sha256sum "$TARBALL" | tee "$TARBALL.sha256"
mkdir src
tar -xzf "$TARBALL" -C src --strip-components=1
cd src
OPTS=(--prefix=/usr/local --buildtype=release -Dexamples=false -Ddocs=false -Dtests=false -Dsmoke-tests=false -Dvapi=false -Dintrospection=true)
meson setup build "${OPTS[@]}"
ninja -C build
ninja -C build install
ldconfig
pkg-config --modversion gtk4-layer-shell-0
echo "sha256 $(cut -d' ' -f1 "$WORK/$TARBALL.sha256")"

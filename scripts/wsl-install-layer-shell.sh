#!/usr/bin/env bash
# Build and install gtk4-layer-shell from source when the distribution does
# not package its development files (for example Ubuntu 24.04).
# Run as root: sudo bash scripts/wsl-install-layer-shell.sh
set -euo pipefail

if pkg-config --exists gtk4-layer-shell-0 2>/dev/null; then
  echo "gtk4-layer-shell already installed: $(pkg-config --modversion gtk4-layer-shell-0)"
  exit 0
fi

export DEBIAN_FRONTEND=noninteractive
VERSION="1.3.0"
SHA256="1ebb01ab14e98afd1727f68f64981c37bd23305b1f131f5667c02b94cf593192"
TARBALL="gtk4-layer-shell-${VERSION}.tar.gz"
URL="https://github.com/wmww/gtk4-layer-shell/archive/refs/tags/v${VERSION}.tar.gz"
WORK="/var/tmp/gtk4-layer-shell-build"

apt-get update -qq
apt-get install -y --no-install-recommends meson ninja-build ca-certificates curl >/dev/null

rm -rf "$WORK"
mkdir -p "$WORK"
cd "$WORK"
curl -fsSL -o "$TARBALL" "$URL"
echo "${SHA256}  ${TARBALL}" | sha256sum -c -
mkdir src
tar -xzf "$TARBALL" -C src --strip-components=1
cd src
OPTS=(--prefix=/usr/local --buildtype=release -Dexamples=false -Ddocs=false -Dtests=false -Dsmoke-tests=false -Dvapi=false -Dintrospection=false)
meson setup build "${OPTS[@]}"
ninja -C build
ninja -C build install
ldconfig
pkg-config --modversion gtk4-layer-shell-0
echo "sha256 $(sha256sum "$WORK/$TARBALL" | cut -d' ' -f1)"

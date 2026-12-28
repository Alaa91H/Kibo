#!/usr/bin/env bash
# Build an Arch Linux .pkg.tar.zst package for Kibo.
# Usage: scripts/build-arch.sh [--binary PATH]
# Needs tar with zstd support and zstd; runs as a normal user.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-arch.sh [--binary PATH]
Builds dist/kibo-<version>-1-<arch>.pkg.tar.zst. Set VERSION or create an exact
v* tag to set the version; otherwise 0.0.0 is used. Needs tar with zstd support,
zstd and a release binary built with scripts/build-release.sh.
EOF
}

parse_binary_arg "$@"
require_binary
command -v tar >/dev/null 2>&1 || die "tar is required"
command -v zstd >/dev/null 2>&1 || die "zstd is required"

VERSION="$(resolve_version)"
ARCH_VERSION="${VERSION//-/_}"
ARCH="$(resolve_arch)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/stage"
stage_kibo_tree "$STAGE"

SIZE="$(du -sb "$STAGE/usr" | cut -f1)"
BUILDDATE="$(date +%s)"
cat > "$STAGE/.PKGINFO" <<EOF
pkgname = kibo
pkgbase = kibo
pkgver = ${ARCH_VERSION}-1
pkgdesc = Virtual keyboard, writing assistant and online translator
url = ${PKG_HOMEPAGE}
builddate = ${BUILDDATE}
packager = ${PKG_MAINTAINER}
size = ${SIZE}
arch = ${ARCH}
license = GPL-3.0-only
depend = gtk4
depend = libxkbcommon
depend = wayland
provides = kibo
conflict = kibo
EOF

OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
OUT="$OUT_DIR/kibo-${ARCH_VERSION}-1-${ARCH}.pkg.tar.zst"
tar --zstd --owner=0 --group=0 --numeric-owner -C "$STAGE" -cf "$OUT" .PKGINFO usr
write_checksum "$OUT"
echo "built $OUT"
tar --zstd -tf "$OUT" | sed -n '1,8p'

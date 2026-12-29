#!/usr/bin/env bash
# Build the universal Linux tarball for Kibo.
# Usage: scripts/build-tarball.sh [--binary PATH]
# The archive contains bin/kibo, lib/kibo/libgtk4-layer-shell.so.0, share/ and a
# portable install.sh for the current user.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-tarball.sh [--binary PATH]
Builds dist/kibo-linux-generic-<arch>-<version>.tar.gz. Set VERSION or create
an exact v* tag to set the version; otherwise 0.0.0 is used. Needs tar, gzip
and a release binary built with scripts/build-release.sh.
EOF
}

parse_binary_arg "$@"
require_binary
command -v tar >/dev/null 2>&1 || die "tar is required"
command -v gzip >/dev/null 2>&1 || die "gzip is required"

VERSION="$(resolve_version)"
ARCH="$(resolve_arch)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/stage"
TOP="$WORK/kibo-linux-generic-${ARCH}-${VERSION}"
stage_kibo_tree "$STAGE"
mkdir -p "$TOP"
mv "$STAGE/usr/"* "$TOP/"
rmdir "$STAGE/usr"

cat > "$TOP/install.sh" <<'EOF'
#!/usr/bin/env bash
# Install this Kibo archive into a prefix for the current user.
# Usage: ./install.sh [--prefix PATH]   (default: ~/.local)
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
if [[ "${1:-}" == "--prefix" ]]; then
  [[ -n "${2:-}" ]] || { echo "install.sh: --prefix needs a path" >&2; exit 2; }
  PREFIX="$2"
  shift 2
fi
if (($# > 0)); then
  echo "usage: ./install.sh [--prefix PATH]" >&2
  exit 2
fi
install -Dm755 "$HERE/bin/kibo" "$PREFIX/bin/kibo"
install -Dm644 "$HERE/lib/kibo/libgtk4-layer-shell.so.0" \
  "$PREFIX/lib/kibo/libgtk4-layer-shell.so.0"
install -d "$PREFIX/share"
cp -a "$HERE/share/." "$PREFIX/share/"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi
echo "installed kibo to $PREFIX/bin/kibo"
EOF
chmod 0755 "$TOP/install.sh"

OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
OUT="$OUT_DIR/$(linux_asset_name generic "$ARCH" "$VERSION" tar.gz)"
tar -C "$WORK" -czf "$OUT" "$(basename "$TOP")"
echo "built $OUT"

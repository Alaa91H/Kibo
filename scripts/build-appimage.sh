#!/usr/bin/env bash
# Build an AppImage for Kibo (x86_64 or aarch64).
# Usage: scripts/build-appimage.sh [--binary PATH]
# Downloads linuxdeploy and appimagetool for the host architecture into
# $KIBO_APPIMAGE_TOOLS (default: ~/.cache/kibo-appimage-tools) when missing.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-appimage.sh [--binary PATH]
Builds dist/kibo-linux-appimage-<arch>-<version>.AppImage. Set VERSION or
create an exact v* tag to set the version; otherwise 0.0.0 is used. Needs
network access to fetch linuxdeploy and appimagetool on the first run, plus a
release binary built with scripts/build-release.sh.
EOF
}

parse_binary_arg "$@"
require_binary
command -v curl >/dev/null 2>&1 || die "curl is required"
command -v tar >/dev/null 2>&1 || die "tar is required"

VERSION="$(resolve_version)"
ARCH="$(resolve_arch)"
case "$ARCH" in
  x86_64|aarch64) ;;
  *) die "unsupported AppImage architecture $ARCH" ;;
esac

OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
TOOLS="${KIBO_APPIMAGE_TOOLS:-$HOME/.cache/kibo-appimage-tools}"
APPROOT="$OUT_DIR/Kibo.AppDir"
rm -rf "$APPROOT"
stage_kibo_tree "$APPROOT"
install -m 0644 "$PKG_ROOT/packaging/io.github.alaa91h.Kibo.desktop" "$APPROOT/kibo.desktop"
install -m 0644 "$PKG_ROOT/packaging/io.github.alaa91h.Kibo.svg" "$APPROOT/kibo.svg"
ln -sf usr/bin/kibo "$APPROOT/AppRun"
ln -sf kibo.svg "$APPROOT/.DirIcon"
info "AppDir assembled at $APPROOT"

mkdir -p "$TOOLS"
fetch() {
  local url="$1" dest="$2"
  if [[ ! -x "$dest" ]]; then
    curl -fsSL -o "$dest" "$url"
    chmod +x "$dest"
  fi
}
# Extract-only runner: AppImages fail to start when FUSE is unavailable.
run_tool() {
  local tool="$1"
  shift
  if "$tool" --version >/dev/null 2>&1; then
    "$tool" "$@"
    return
  fi
  local dir="${tool}.extracted"
  rm -rf "$dir"
  mkdir -p "$dir"
  ( cd "$dir" && "$tool" --appimage-extract >/dev/null 2>&1 )
  [[ -e "$dir/squashfs-root/AppRun" ]] || die "cannot run $tool (is FUSE absent and extraction unavailable?)"
  ( cd "$dir/squashfs-root" && ./AppRun "$@" )
}

LINUXDEPLOY="$TOOLS/linuxdeploy-${ARCH}.AppImage"
APPIMAGETOOL="$TOOLS/appimagetool-${ARCH}.AppImage"
fetch "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-${ARCH}.AppImage" "$LINUXDEPLOY"
fetch "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${ARCH}.AppImage" "$APPIMAGETOOL"

export LINUXDEPLOY_OUTPUT_VERSION="$VERSION"
export ARCH
run_tool "$LINUXDEPLOY" --appdir "$APPROOT" --executable "$APPROOT/usr/bin/kibo" \
  --desktop-file "$APPROOT/kibo.desktop" --icon-file "$APPROOT/kibo.svg"
OUT="$OUT_DIR/$(linux_asset_name appimage "$ARCH" "$VERSION" AppImage)"
run_tool "$APPIMAGETOOL" "$APPROOT" "$OUT"
echo "built $OUT"

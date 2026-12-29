#!/usr/bin/env bash
# Build a Flatpak bundle for Kibo using the manifest under packaging/flatpak/.
# Usage: scripts/build-flatpak.sh
# Needs flatpak, flatpak-builder and packaging/flatpak/cargo-sources.json.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-flatpak.sh
Builds dist/kibo-linux-flatpak-<arch>-<version>.flatpak. Needs flatpak,
flatpak-builder and packaging/flatpak/cargo-sources.json. Set VERSION or create
an exact v* tag to set the version; otherwise 0.0.0 is used.
EOF
}

while (($# > 0)); do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    *) die "unknown argument: $1 (try --help)" ;;
  esac
done

command -v flatpak >/dev/null 2>&1 || die "flatpak is required"
command -v flatpak-builder >/dev/null 2>&1 || die "flatpak-builder is required"
MANIFEST="$PKG_ROOT/packaging/flatpak/io.github.alaa91h.Kibo.yml"
SOURCES="$PKG_ROOT/packaging/flatpak/cargo-sources.json"
[[ -f "$MANIFEST" ]] || die "Flatpak manifest not found: $MANIFEST"
[[ -f "$SOURCES" ]] || die "cargo-sources.json not found; generate it from Cargo.lock with flatpak-cargo-generator"

# Tag builds must carry the tag version inside the manifest's source tree as well.
TAG=""
if [[ -n "${GITHUB_REF_NAME:-}" && "${GITHUB_REF_NAME}" == v* ]]; then
  TAG="$GITHUB_REF_NAME"
else
  TAG="$(git -C "$PKG_ROOT" describe --tags --exact-match --match 'v*' 2>/dev/null || true)"
fi
if [[ -n "$TAG" ]]; then
  bash "$PKG_ROOT/scripts/set-version.sh" "$TAG" >/dev/null
fi
VERSION="$(resolve_version)"
ARCH="$(resolve_arch)"

BUILD_DIR="${BUILD_DIR:-$PKG_ROOT/build-flatpak}"
REPO_DIR="${REPO_DIR:-$BUILD_DIR/repo}"
OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR"

flatpak-builder --repo="$REPO_DIR" --default-branch=main --force-clean \
  --disable-rofiles-fuse "$BUILD_DIR/build" "$MANIFEST"
OUT="$OUT_DIR/$(linux_asset_name flatpak "$ARCH" "$VERSION" flatpak)"
flatpak build-bundle --arch="$ARCH" "$REPO_DIR" "$OUT" io.github.alaa91h.Kibo main
echo "built $OUT"

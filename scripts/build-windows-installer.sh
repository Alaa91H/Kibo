#!/usr/bin/env bash
# Build the native Windows installer with Inno Setup 7 from the portable stage
# produced by scripts/build-windows.sh.
#
# Usage (MSYS2 bash): scripts/build-windows-installer.sh
# Set ISCC to the full path of ISCC.exe when Inno Setup is not in its default
# location.
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

case "${MSYSTEM:-}" in
  UCRT64) ARCH="x86_64" ;;
  CLANGARM64) ARCH="arm64" ;;
  MINGW64) ARCH="x86_64" ;;
  *) ARCH="${KIBO_ARCH:-x86_64}" ;;
esac
if [ -n "${KIBO_ARCH:-}" ]; then ARCH="$KIBO_ARCH"; fi

TAG=$(git describe --tags --exact-match 2>/dev/null || true)
VERSION="${KIBO_VERSION:-${TAG#v}}"
if [ -z "$VERSION" ]; then VERSION="0.0.0"; fi

STAGE="$ROOT/build/windows/Kibo-$VERSION-windows-$ARCH"
if [ ! -f "$STAGE/kibo.exe" ]; then
  echo "build-windows-installer: $STAGE/kibo.exe not found; run scripts/build-windows.sh first" >&2
  exit 1
fi

ISCC_BIN="${ISCC:-}"
if [ -z "$ISCC_BIN" ]; then
  for candidate in \
    "/c/Program Files (x86)/Inno Setup 7/ISCC.exe" \
    "/c/Program Files (x86)/Inno Setup 7/ISCC64.exe" \
    "/c/Program Files/Inno Setup 7/ISCC.exe" \
    "/c/Program Files/Inno Setup 7/ISCC64.exe" \
    "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" \
    "/c/Program Files (x86)/Inno Setup 6/ISCC64.exe" \
    "/c/Program Files/Inno Setup 6/ISCC.exe" \
    "/c/Program Files/Inno Setup 6/ISCC64.exe"; do
    if [ -f "$candidate" ]; then
      ISCC_BIN="$candidate"
      break
    fi
  done
fi
if [ -z "$ISCC_BIN" ] || [ ! -f "$ISCC_BIN" ]; then
  echo "build-windows-installer: Inno Setup 7 or 6 (ISCC.exe) not found; set ISCC" >&2
  exit 1
fi

mkdir -p "$ROOT/dist"
MSYS2_ARG_CONV_EXCL='*' "$ISCC_BIN" \
  "/DAppVersion=$VERSION" \
  "/DArch=$ARCH" \
  "/DStageDir=$(cygpath -w "$STAGE")" \
  "/DOutputDir=$(cygpath -w "$ROOT/dist")" \
  "$(cygpath -w "$ROOT/packaging/windows/kibo.iss")"

SETUP="$ROOT/dist/kibo-windows-$ARCH-$VERSION-setup.exe"
if [ ! -f "$SETUP" ]; then
  echo "build-windows-installer: expected output $SETUP was not produced" >&2
  exit 1
fi
echo "built $SETUP"

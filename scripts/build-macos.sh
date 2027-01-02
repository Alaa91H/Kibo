#!/usr/bin/env bash
# Build the Kibo macOS application bundle (Kibo.app) with GTK4.
# Produces a DMG and a tar.gz for arm64 (native) or x86_64 (cross build from
# an x86_64 GTK4 prefix such as conda-forge).
#
# Requirements: macOS, pkg-config, pkgconf, glib-compile-schemas, Xcode command
# line tools. Native arm64 uses Homebrew gtk4; x86_64 sets KIBO_TARGET and
# KIBO_GTK_PREFIX to an x86_64 GTK4 prefix (for example conda-forge).
# Environment: KIBO_VERSION overrides the version (default: git tag vX.Y.Z or
# 0.0.0), KIBO_TARGET is an optional Rust target triple, KIBO_GTK_PREFIX is an
# optional GTK4 prefix (defaults to Homebrew).
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
[ "$(uname -s)" = "Darwin" ] || { echo "build-macos: run this on macOS" >&2; exit 1; }

TARGET="${KIBO_TARGET:-}"
GTK_PREFIX="${KIBO_GTK_PREFIX:-}"
ARCH="$(uname -m)"
if [ -n "$TARGET" ]; then
  case "$TARGET" in
    x86_64-apple-darwin) ARCH="x86_64" ;;
    arm64-apple-darwin|aarch64-apple-darwin) ARCH="arm64" ;;
    *) echo "build-macos: unsupported KIBO_TARGET: $TARGET" >&2; exit 1 ;;
  esac
fi

if [ -z "$GTK_PREFIX" ]; then
  command -v brew >/dev/null 2>&1 || { echo "build-macos: Homebrew is required" >&2; exit 1; }
  GTK_PREFIX="$(brew --prefix)"
  export PATH="$GTK_PREFIX/bin:$PATH"
fi
GTK_PREFIX="${GTK_PREFIX%/}"
[ -d "$GTK_PREFIX/lib" ] || { echo "build-macos: GTK4 prefix not found: $GTK_PREFIX" >&2; exit 1; }

HOMEBREW_PREFIX="$(brew --prefix 2>/dev/null || true)"
if [ "$GTK_PREFIX" != "${HOMEBREW_PREFIX%/}" ]; then
  export PKG_CONFIG_LIBDIR="$GTK_PREFIX/lib/pkgconfig:$GTK_PREFIX/share/pkgconfig"
  export PKG_CONFIG_PATH=""
  export PKG_CONFIG_ALLOW_CROSS=1
else
  export PKG_CONFIG_PATH="$GTK_PREFIX/lib/pkgconfig:$GTK_PREFIX/share/pkgconfig:${PKG_CONFIG_PATH:-}"
fi
if [ -z "${PKG_CONFIG:-}" ]; then
  if command -v pkg-config >/dev/null 2>&1; then
    PKG_CONFIG="$(command -v pkg-config)"
  elif command -v pkgconf >/dev/null 2>&1; then
    PKG_CONFIG="$(command -v pkgconf)"
  else
    echo "build-macos: pkg-config or pkgconf is required" >&2
    exit 1
  fi
  export PKG_CONFIG
fi
"$PKG_CONFIG" --exists gtk4 || { echo "build-macos: GTK4 development files not found in $GTK_PREFIX" >&2; exit 1; }
echo "GTK4 $("$PKG_CONFIG" --modversion gtk4) · $ARCH${TARGET:+ (cross $TARGET)}"
echo "build-macos: link flags: $("$PKG_CONFIG" --libs gtk4)"

# Keep the bundled GTK prefix as the linker search path and reserve Mach-O
# header space for install_name_tool rewrites of longer @rpath names.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
export LIBRARY_PATH="$GTK_PREFIX/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
export RUSTFLAGS="${RUSTFLAGS:-} -Lnative=$GTK_PREFIX/lib -C link-arg=-Wl,-headerpad_max_install_names"

# When building from an exact v* tag, write that version into the workspace
# manifest and lockfile so the binary reports the release version.
VERSION_TAG="${GITHUB_REF_NAME:-}"
if [[ "$VERSION_TAG" != v* ]]; then
  VERSION_TAG=$(git -C "$ROOT" describe --tags --exact-match --match 'v*' 2>/dev/null || true)
fi
if [[ "$VERSION_TAG" == v* ]]; then
  bash "$ROOT/scripts/set-version.sh" "$VERSION_TAG" >/dev/null
fi

if [ -n "$TARGET" ]; then
  cargo build --release --locked --target "$TARGET" -p desktop
  BIN="$ROOT/target/$TARGET/release/kibo"
else
  cargo build --release --locked -p desktop
  BIN="$ROOT/target/release/kibo"
fi
[ -f "$BIN" ] || { echo "build-macos: $BIN was not produced" >&2; exit 1; }

TAG=$(git describe --tags --exact-match 2>/dev/null || true)
VERSION="${KIBO_VERSION:-${TAG#v}}"
if [ -z "$VERSION" ]; then VERSION="0.0.0"; fi
BUILD_NUMBER=$(printf '%s' "$VERSION" | sed -E 's/^v//; s/[^0-9.].*$//' | awk -F. '{printf "%d", ($1+0)*10000 + ($2+0)*100 + ($3+0)}')
[ -n "$BUILD_NUMBER" ] && [ "$BUILD_NUMBER" -gt 0 ] || BUILD_NUMBER=1

STAGE="$ROOT/build/macos"
APP="$STAGE/Kibo.app"
rm -rf "$STAGE"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks" "$ROOT/dist"

cp "$BIN" "$APP/Contents/MacOS/kibo-bin"
cp -R data "$APP/Contents/Resources/data"
cp "$ROOT/packaging/macos/Kibo.icns" "$APP/Contents/Resources/Kibo.icns"
[ -f LICENSE ] && cp LICENSE "$APP/Contents/Resources/LICENSE"
bash "$ROOT/scripts/bundle-macos-dylibs.sh" "$APP" "$APP/Contents/MacOS/kibo-bin" "$GTK_PREFIX"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Kibo</string>
  <key>CFBundleDisplayName</key><string>Kibo</string>
  <key>CFBundleIdentifier</key><string>io.github.alaa91h.Kibo</string>
  <key>CFBundleExecutable</key><string>kibo-launcher</string>
  <key>CFBundleIconFile</key><string>Kibo.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHumanReadableCopyright</key><string>Kibo — GPL-3.0-only</string>
</dict>
</plist>
PLIST

cat > "$APP/Contents/MacOS/kibo-launcher" <<'LAUNCHER'
#!/bin/sh
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
APP="$DIR/.."
RES="$APP/Resources"
export XDG_DATA_DIRS="$RES/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export KIBO_DATA_DIR="$RES/data"
export GSETTINGS_SCHEMA_DIR="$RES/share/glib-2.0/schemas"
export GTK_DATA_PREFIX="$RES"
export FONTCONFIG_FILE="$RES/etc/fonts/fonts.conf"
export DYLD_LIBRARY_PATH="$DIR/../Frameworks${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"
export DYLD_FALLBACK_LIBRARY_PATH="$DIR/../Frameworks${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
exec "$DIR/kibo-bin" "$@"
LAUNCHER
chmod +x "$APP/Contents/MacOS/kibo-launcher"

# Ad-hoc signature, inside-out: bundled libraries first, then the main
# executable and launcher, then the app seal.
find "$APP/Contents/Frameworks" -type f -exec codesign --force --sign - {} +
codesign --force --sign - "$APP/Contents/MacOS/kibo-bin"
codesign --force --sign - "$APP"
codesign --verify --deep --strict "$APP"

DMG="$ROOT/dist/kibo-macos-$ARCH-$VERSION.dmg"
TAR="$ROOT/dist/kibo-macos-$ARCH-$VERSION.tar.gz"
rm -f "$DMG" "$TAR"
hdiutil create -volname "Kibo" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
tar -C "$STAGE" -czf "$TAR" Kibo.app
echo "built $DMG"
echo "built $TAR"

#!/usr/bin/env bash
# Build the Kibo macOS application bundle (Kibo.app) with Homebrew GTK4.
# Produces a DMG and a tar.gz for the current architecture (arm64 or x86_64).
#
# Requirements: Homebrew gtk4, pkg-config, dylibbundler, Xcode command line tools.
# Environment: KIBO_VERSION overrides the version (default: git tag vX.Y.Z or 0.0.0).
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
[ "$(uname -s)" = "Darwin" ] || { echo "build-macos: run this on macOS" >&2; exit 1; }

BREW=$(brew --prefix)
export PKG_CONFIG_PATH="$BREW/lib/pkgconfig:$BREW/share/pkgconfig:${PKG_CONFIG_PATH:-}"
export PATH="$BREW/bin:$PATH"
pkg-config --exists gtk4 || { echo "build-macos: Homebrew gtk4 is required (brew install gtk4)" >&2; exit 1; }
command -v dylibbundler >/dev/null 2>&1 || { echo "build-macos: dylibbundler is required (brew install dylibbundler)" >&2; exit 1; }
echo "GTK4 $(pkg-config --modversion gtk4) · $(uname -m)"

cargo build --release --locked -p kibo-app
BIN="$ROOT/target/release/kibo"
[ -f "$BIN" ] || { echo "build-macos: $BIN was not produced" >&2; exit 1; }

TAG=$(git describe --tags --exact-match 2>/dev/null || true)
VERSION="${KIBO_VERSION:-${TAG#v}}"
if [ -z "$VERSION" ]; then VERSION="0.0.0"; fi
ARCH=$(uname -m)
BUILD_NUMBER=$(printf '%s' "$VERSION" | sed -E 's/^v//; s/[^0-9.].*$//' | awk -F. '{printf "%d", ($1+0)*10000 + ($2+0)*100 + ($3+0)}')
[ -n "$BUILD_NUMBER" ] && [ "$BUILD_NUMBER" -gt 0 ] || BUILD_NUMBER=1

STAGE="$ROOT/build/macos"
APP="$STAGE/Kibo.app"
rm -rf "$STAGE"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/share/glib-2.0" "$APP/Contents/Frameworks" "$ROOT/dist"

cp "$BIN" "$APP/Contents/MacOS/kibo-bin"
cp -R data "$APP/Contents/MacOS/data"
[ -f LICENSE ] && cp LICENSE "$APP/Contents/Resources/LICENSE"

# GTK settings, GSettings schemas and translations.
if [ -d "$BREW/share/glib-2.0/schemas" ]; then
  cp -R "$BREW/share/glib-2.0/schemas" "$APP/Contents/Resources/share/glib-2.0/"
  "$BREW/bin/glib-compile-schemas" "$APP/Contents/Resources/share/glib-2.0/schemas" || true
fi
if [ -d "$BREW/etc/gtk-4.0" ]; then
  mkdir -p "$APP/Contents/Resources/etc"
  cp -R "$BREW/etc/gtk-4.0" "$APP/Contents/Resources/etc/"
fi

# Bundle every non-system dynamic library into Contents/Frameworks.
dylibbundler -od -b -x "$APP/Contents/MacOS/kibo-bin" -d "$APP/Contents/Frameworks" -p "@executable_path/../Frameworks" >/dev/null
install_name_tool -add_rpath "@executable_path/../Frameworks" "$APP/Contents/MacOS/kibo-bin" 2>/dev/null || true

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Kibo</string>
  <key>CFBundleDisplayName</key><string>Kibo</string>
  <key>CFBundleIdentifier</key><string>io.github.alaa91h.Kibo</string>
  <key>CFBundleExecutable</key><string>kibo-launcher</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHumanReadableCopyright</key><string>Kibo — GPL-3.0-or-later</string>
</dict>
</plist>
PLIST

cat > "$APP/Contents/MacOS/kibo-launcher" <<'LAUNCHER'
#!/bin/sh
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
APP="$DIR/.."
RES="$APP/Resources"
export XDG_DATA_DIRS="$RES/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export GSETTINGS_SCHEMA_DIR="$RES/share/glib-2.0/schemas"
export GTK_DATA_PREFIX="$RES"
exec "$DIR/kibo-bin" "$@"
LAUNCHER
chmod +x "$APP/Contents/MacOS/kibo-launcher"

# Ad-hoc signature after bundling so Gatekeeper can report the unsigned app cleanly.
codesign --force --deep --sign - "$APP" >/dev/null

DMG="$ROOT/dist/kibo-macos-$ARCH-$VERSION.dmg"
TAR="$ROOT/dist/kibo-macos-$ARCH-$VERSION.tar.gz"
rm -f "$DMG" "$TAR"
hdiutil create -volname "Kibo" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
tar -C "$STAGE" -czf "$TAR" Kibo.app
echo "built $DMG"
echo "built $TAR"

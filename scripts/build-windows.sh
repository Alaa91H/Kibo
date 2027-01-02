#!/usr/bin/env bash
# Build the Kibo portable Windows package inside an MSYS2 environment
# (UCRT64 for x86_64, CLANGARM64 for arm64). The ZIP contains kibo.exe, the
# GTK4 runtime DLLs, gdk-pixbuf loaders, GIO modules, schemas,
# icons, data and the application manifest.
#
# Usage (MSYS2 bash): scripts/build-windows.sh
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

case "${MSYSTEM:-}" in
  UCRT64) ARCH="x86_64"; PREFIX="/ucrt64" ;;
  CLANGARM64) ARCH="arm64"; PREFIX="/clangarm64" ;;
  MINGW64) ARCH="x86_64"; PREFIX="/mingw64" ;;
  *) echo "build-windows: run this inside MSYS2 (MSYSTEM=UCRT64 or CLANGARM64)" >&2; exit 1 ;;
esac
if [ ! -d "$PREFIX" ]; then
  echo "build-windows: MSYS2 prefix $PREFIX not found" >&2
  exit 1
fi
export PATH="$PREFIX/bin:$PATH"

pkg-config --exists gtk4 || { echo "build-windows: GTK4 development files not found in $PREFIX" >&2; exit 1; }
echo "GTK4 $(pkg-config --modversion gtk4) · $MSYSTEM"

# When building from an exact v* tag, write that version into the workspace
# manifest and lockfile so the binary reports the release version.
VERSION_TAG="${GITHUB_REF_NAME:-}"
if [[ "$VERSION_TAG" != v* ]]; then
  VERSION_TAG=$(git -C "$ROOT" describe --tags --exact-match --match 'v*' 2>/dev/null || true)
fi
if [[ "$VERSION_TAG" == v* ]]; then
  bash "$ROOT/scripts/set-version.sh" "$VERSION_TAG" >/dev/null
fi

cargo build --release --locked -p desktop
EXE="$ROOT/target/release/kibo.exe"
[ -f "$EXE" ] || { echo "build-windows: $EXE was not produced" >&2; exit 1; }

TAG=$(git describe --tags --exact-match 2>/dev/null || true)
VERSION="${KIBO_VERSION:-${TAG#v}}"
if [ -z "$VERSION" ]; then VERSION="0.0.0"; fi
NAME="Kibo-$VERSION-windows-$ARCH"
STAGE="$ROOT/build/windows/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE/lib/gdk-pixbuf-2.0" "$STAGE/lib/gio/modules" "$STAGE/share/glib-2.0" \
  "$STAGE/share/icons" "$STAGE/etc/gtk-4.0" "$STAGE/data" "$ROOT/dist"

cp "$EXE" "$STAGE/kibo.exe"
cp -R data/. "$STAGE/data/"
cp "$ROOT/packaging/windows/kibo.ico" "$STAGE/share/icons/kibo.ico"
cp "$ROOT/packaging/windows/kibo.exe.manifest" "$STAGE/kibo.exe.manifest"
[ -f LICENSE ] && cp LICENSE "$STAGE/LICENSE"
[ -f THIRD_PARTY_NOTICES.md ] && cp THIRD_PARTY_NOTICES.md "$STAGE/"

# Copy the GTK4 runtime DLLs and GLib spawn helpers. Copying every DLL from
# the MSYS2 prefix avoids spawning ldd once per library, which is very slow
# under x64 emulation on the Windows ARM64 runner.
echo "copying GTK runtime DLLs"
shopt -s nullglob
binaries=("$PREFIX"/bin/*.dll "$PREFIX"/bin/gspawn-*-helper*.exe)
shopt -u nullglob
if [ "${#binaries[@]}" -gt 0 ]; then
  cp "${binaries[@]}" "$STAGE/"
fi
# gdk-pixbuf loaders and their cache.
echo "packaging gdk-pixbuf loaders"

if compgen -G "$PREFIX/lib/gdk-pixbuf-2.0/*/loaders" >/dev/null; then
  for dir in "$PREFIX"/lib/gdk-pixbuf-2.0/*/loaders; do
    rel="${dir#"$PREFIX"/}"
    mkdir -p "$STAGE/$rel"
    cp -n "$dir"/*.dll "$STAGE/$rel/" 2>/dev/null || true
    cache="$STAGE/${rel%/loaders}/loaders.cache"
    if [ -x "$PREFIX/bin/gdk-pixbuf-query-loaders.exe" ] && compgen -G "$PREFIX/$rel/*.dll" >/dev/null; then
      # Query the prefix loaders from the prefix so the cache stores paths
      # relative to the prefix. gdk-pixbuf resolves them against kibo.exe's
      # directory, so the package works from any install path and cwd.
      if (cd "$PREFIX" && PATH="$STAGE:$PREFIX/bin:$PATH" \
          "$PREFIX/bin/gdk-pixbuf-query-loaders.exe" "$rel"/*.dll) > "$cache" 2>/dev/null && [ -s "$cache" ]; then
        :
      else
        rm -f "$cache"
      fi
    fi
  done
fi

# GIO modules.
if compgen -G "$PREFIX/lib/gio/modules/*.dll" >/dev/null; then
  cp -n "$PREFIX"/lib/gio/modules/*.dll "$STAGE/lib/gio/modules/" 2>/dev/null || true
  [ -f "$PREFIX/lib/gio/modules/giomodule.cache" ] && cp "$PREFIX/lib/gio/modules/giomodule.cache" "$STAGE/lib/gio/modules/" || true
fi

# GTK settings, GSettings schemas and icon themes when present.
if [ -d "$PREFIX/share/glib-2.0/schemas" ]; then
  cp -R "$PREFIX/share/glib-2.0/schemas" "$STAGE/share/glib-2.0/"
  if [ -x "$PREFIX/bin/glib-compile-schemas.exe" ]; then
    "$PREFIX/bin/glib-compile-schemas.exe" "$STAGE/share/glib-2.0/schemas" || true
  fi
fi
for theme in Adwaita hicolor; do
  if [ -d "$PREFIX/share/icons/$theme" ]; then
    cp -R "$PREFIX/share/icons/$theme" "$STAGE/share/icons/"
  fi
done
if [ -d "$PREFIX/etc/gtk-4.0" ]; then
  cp -R "$PREFIX/etc/gtk-4.0/." "$STAGE/etc/gtk-4.0/" 2>/dev/null || true
fi
if [ -d "$PREFIX/etc/fonts" ]; then
  mkdir -p "$STAGE/etc/fonts"
  cp -R "$PREFIX/etc/fonts/." "$STAGE/etc/fonts/" 2>/dev/null || true
fi
echo "creating ZIP"

cat > "$STAGE/README.txt" <<TXT
Kibo $VERSION for Windows ($ARCH)
Run kibo.exe to start the virtual keyboard. Closing the keyboard window keeps
Kibo running in the notification area.
- Left-click the tray icon to show or hide the keyboard.
- Right-click the tray icon for the show/hide and quit menu.
- Run "kibo.exe --minimized" to start directly in the notification area, for
  example from a shortcut in the Startup folder.
Keyboard data is in data/ next to kibo.exe.
TXT

ZIP="$ROOT/dist/kibo-windows-$ARCH-$VERSION-portable.zip"
rm -f "$ZIP"
(cd "$ROOT/build/windows" && zip -qr "$ZIP" "$NAME")
echo "built $ZIP"

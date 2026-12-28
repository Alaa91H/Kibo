#!/usr/bin/env bash
# Build the Kibo portable Windows package inside an MSYS2 environment
# (UCRT64 for x86_64, CLANGARM64 for arm64). The ZIP contains kibo.exe, the
# GTK4 runtime DLLs, gdk-pixbuf loaders, GIO modules, schemas, icons and data.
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

cargo build --release --locked -p kibo-app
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
[ -f LICENSE ] && cp LICENSE "$STAGE/LICENSE"

# Copy the DLL closure of the executable and of dynamically loaded modules.
declare -A seen=()
queue=("$EXE")
shopt -s nullglob
for loader in "$PREFIX"/lib/gdk-pixbuf-2.0/*/loaders/*.dll; do queue+=("$loader"); done
for module in "$PREFIX"/lib/gio/modules/*.dll; do queue+=("$module"); done
shopt -u nullglob

while [ "${#queue[@]}" -gt 0 ]; do
  binary="${queue[0]}"
  queue=("${queue[@]:1}")
  while IFS= read -r dll; do
    [ -n "$dll" ] || continue
    case "$dll" in
      "$PREFIX"/*) ;;
      *) continue ;;
    esac
    base=$(basename "$dll")
    if [ -z "${seen[$base]:-}" ]; then
      seen[$base]=1
      cp -n "$dll" "$STAGE/$base"
      queue+=("$dll")
    fi
  done < <(ldd "$binary" 2>/dev/null | awk '{for (i = 1; i <= NF; i++) if ($i ~ /^\// || $i ~ /^[A-Za-z]:[\\\/]/) print $i}')
done

# gdk-pixbuf loaders and their cache.
if compgen -G "$PREFIX/lib/gdk-pixbuf-2.0/*/loaders" >/dev/null; then
  for dir in "$PREFIX"/lib/gdk-pixbuf-2.0/*/loaders; do
    rel="${dir#"$PREFIX"/}"
    mkdir -p "$STAGE/$rel"
    cp -n "$dir"/*.dll "$STAGE/$rel/" 2>/dev/null || true
    cache="$STAGE/${rel%/loaders}/loaders.cache"
    if [ -x "$PREFIX/bin/gdk-pixbuf-query-loaders.exe" ]; then
      if (cd "$STAGE" && PATH="$STAGE:$PATH" "$PREFIX/bin/gdk-pixbuf-query-loaders.exe" \
          $(cd "$STAGE" && ls "$rel"/*.dll 2>/dev/null | sed 's|/|\\\\|g')) > "$cache" 2>/dev/null; then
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

cat > "$STAGE/README.txt" <<TXT
Kibo $VERSION for Windows ($ARCH, portable)
Run kibo.exe to start the virtual keyboard.
Keyboard data is in data/ next to kibo.exe.
TXT

ZIP="$ROOT/dist/kibo-windows-$ARCH-$VERSION-portable.zip"
rm -f "$ZIP"
(cd "$ROOT/build/windows" && zip -qr "$ZIP" "$NAME")
echo "built $ZIP"

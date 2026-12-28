#!/usr/bin/env bash
# Bundle the GTK/GLib dynamic libraries and runtime data used by Kibo.app.
# Usage: scripts/bundle-macos-dylibs.sh <Kibo.app> <executable> <gtk-prefix>
#
# Libraries are copied flat into Contents/Frameworks and every non-system
# dependency is rewritten to @rpath/<name>, so the app does not depend on
# Homebrew or conda on the target Mac. Works for both native arm64 builds and
# x86_64 cross builds from a conda-forge prefix.
set -euo pipefail

APP="$1"
BIN="$2"
PREFIX="${3%/}"
FW="$APP/Contents/Frameworks"
RES="$APP/Contents/Resources"
BIN_DIR="$(dirname "$BIN")"
mkdir -p "$FW" "$RES/share/glib-2.0" "$RES/share/icons" "$RES/etc"

is_system_ref() {
  case "$1" in
    /usr/lib/*|/System/Library/*|/Library/Apple/*) return 0 ;;
    *) return 1 ;;
  esac
}

resolve_ref() {
  local ref="$1" origin="$2" base candidate
  case "$ref" in
    @rpath/*)
      base="${ref#@rpath/}"
      for candidate in "$origin" "$PREFIX/lib" "$FW"; do
        if [ -e "$candidate/$base" ]; then
          echo "$candidate/$base"
          return 0
        fi
      done
      return 1
      ;;
    @loader_path/*)
      candidate="$origin/${ref#@loader_path/}"
      [ -e "$candidate" ] || return 1
      echo "$candidate"
      ;;
    @executable_path/*)
      candidate="$BIN_DIR/${ref#@executable_path/}"
      [ -e "$candidate" ] || return 1
      echo "$candidate"
      ;;
    /*)
      [ -e "$ref" ] || return 1
      echo "$ref"
      ;;
    *)
      candidate="$PREFIX/lib/$ref"
      [ -e "$candidate" ] || return 1
      echo "$candidate"
      ;;
  esac
}

strip_build_rpaths() {
  local bin="$1" rpath
  while IFS= read -r rpath; do
    [ -n "$rpath" ] || continue
    case "$rpath" in
      "$PREFIX"/*|/opt/homebrew/*|/usr/local/*)
        install_name_tool -delete_rpath "$rpath" "$bin" 2>/dev/null || true
        ;;
    esac
  done < <(otool -l "$bin" | awk '
    /cmd LC_RPATH/ { in_rpath = 1; next }
    in_rpath && /^ *path / {
      sub(/^ *path /, "")
      sub(/ \(offset [0-9]+\)$/, "")
      print
      in_rpath = 0
    }')
}

has_loader_rpath() {
  otool -l "$1" | grep -q '^ *path @loader_path'
}

bundle_refs() {
  local bin="$1" origin="$2" ref base src dest
  local refs
  refs="$(otool -L "$bin" | awk 'NR > 1 && !seen[$1]++ { print $1 }')"
  while IFS= read -r ref; do
    [ -n "$ref" ] || continue
    if is_system_ref "$ref"; then
      continue
    fi
    base="$(basename "$ref")"
    if [ "$bin" != "$BIN" ] && [ "$base" = "$(basename "$bin")" ]; then
      continue
    fi
    if ! src="$(resolve_ref "$ref" "$origin")"; then
      echo "bundle-macos-dylibs: cannot resolve $ref (needed by $bin)" >&2
      exit 1
    fi
    dest="$FW/$base"
    if [ ! -e "$dest" ]; then
      cp -L "$src" "$dest"
      chmod u+w "$dest"
      install_name_tool -id "@rpath/$base" "$dest"
      strip_build_rpaths "$dest"
      if ! has_loader_rpath "$dest"; then
        install_name_tool -add_rpath "@loader_path" "$dest" 2>/dev/null || true
      fi
      bundle_refs "$dest" "$(dirname "$src")"
    fi
    if [ "$ref" != "@rpath/$base" ]; then
      install_name_tool -change "$ref" "@rpath/$base" "$bin"
    fi
  done <<< "$refs"
}

bundle_refs "$BIN" "$BIN_DIR"
strip_build_rpaths "$BIN"
if ! otool -l "$BIN" | grep -qF '@executable_path/../Frameworks'; then
  install_name_tool -add_rpath "@executable_path/../Frameworks" "$BIN"
fi

# GSettings schemas, icon themes, GTK settings and fontconfig.
if [ -d "$PREFIX/share/glib-2.0/schemas" ]; then
  rm -rf "$RES/share/glib-2.0/schemas"
  cp -RL "$PREFIX/share/glib-2.0/schemas" "$RES/share/glib-2.0/schemas"
  if [ -n "${GLIB_COMPILE_SCHEMAS:-}" ] && [ -x "$GLIB_COMPILE_SCHEMAS" ]; then
    "$GLIB_COMPILE_SCHEMAS" "$RES/share/glib-2.0/schemas" || true
  elif command -v glib-compile-schemas >/dev/null 2>&1; then
    glib-compile-schemas "$RES/share/glib-2.0/schemas" || true
  elif [ -x "$PREFIX/bin/glib-compile-schemas" ]; then
    "$PREFIX/bin/glib-compile-schemas" "$RES/share/glib-2.0/schemas" || true
  fi
fi
for theme in Adwaita hicolor; do
  if [ -d "$PREFIX/share/icons/$theme" ]; then
    rm -rf "$RES/share/icons/$theme"
    cp -RL "$PREFIX/share/icons/$theme" "$RES/share/icons/$theme"
  fi
done
if [ -d "$PREFIX/share/gtk-4.0" ]; then
  rm -rf "$RES/share/gtk-4.0"
  cp -RL "$PREFIX/share/gtk-4.0" "$RES/share/gtk-4.0"
fi
for dir in gtk-4.0 fonts; do
  if [ -d "$PREFIX/etc/$dir" ]; then
    rm -rf "$RES/etc/$dir"
    cp -RL "$PREFIX/etc/$dir" "$RES/etc/$dir"
  fi
done

echo "bundled $(find "$FW" -type f | wc -l | tr -d ' ') libraries into $FW"

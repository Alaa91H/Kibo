#!/usr/bin/env bash
# Install Kibo into a prefix for the current user (default: ~/.local).
# Usage: scripts/install.sh [--binary PATH]
# Set PREFIX to choose another install prefix (for example PREFIX=/usr/local).
# The binary must be built with scripts/build-release.sh so its private
# libgtk4-layer-shell.so.0 in $PREFIX/lib/kibo is found through the runpath.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_SRC="${KIBO_BIN:-$ROOT/target/release/kibo}"
case "${1:-}" in
  "")
    ;;
  --binary)
    if [ -z "${2:-}" ] || [ "$#" -gt 2 ]; then
      echo "install.sh: --binary needs exactly one path" >&2
      exit 2
    fi
    BIN_SRC="$2"
    ;;
  -h|--help)
    echo "usage: scripts/install.sh [--binary PATH]"
    exit 0
    ;;
  *)
    echo "usage: scripts/install.sh [--binary PATH]" >&2
    exit 2
    ;;
esac
if [ ! -x "$BIN_SRC" ]; then
  echo "install.sh: binary not found at $BIN_SRC (build with scripts/build-release.sh)" >&2
  exit 1
fi
if command -v readelf >/dev/null 2>&1 &&
  ! readelf -d "$BIN_SRC" 2>/dev/null | grep -Fq '$ORIGIN/../lib/kibo'; then
  echo "install.sh: binary lacks the \$ORIGIN/../lib/kibo runpath; build it with scripts/build-release.sh" >&2
  exit 1
fi

find_layer_shell_lib() {
  if [ -n "${KIBO_LAYER_SHELL_LIB:-}" ]; then
    printf '%s\n' "$KIBO_LAYER_SHELL_LIB"
    return
  fi
  local machine candidate
  machine="$(uname -m)"
  if command -v pkg-config >/dev/null 2>&1; then
    local libdir
    libdir="$(pkg-config --variable=libdir gtk4-layer-shell-0 2>/dev/null || true)"
    if [ -n "$libdir" ] && [ -f "$libdir/libgtk4-layer-shell.so.0" ]; then
      printf '%s\n' "$libdir/libgtk4-layer-shell.so.0"
      return
    fi
  fi
  if command -v ldconfig >/dev/null 2>&1; then
    candidate="$(ldconfig -p 2>/dev/null | awk '/libgtk4-layer-shell\.so\.0[[:space:]]/{print $NF; exit}')"
    if [ -n "$candidate" ] && [ -f "$candidate" ]; then
      printf '%s\n' "$candidate"
      return
    fi
  fi
  for candidate in \
    "${KIBO_SYSROOT:-}/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "$HOME/sysroot/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "/usr/lib64/libgtk4-layer-shell.so.0" \
    "/usr/lib/libgtk4-layer-shell.so.0" \
    "/usr/local/lib/libgtk4-layer-shell.so.0"; do
    if [ -n "$candidate" ] && [ -f "$candidate" ]; then
      printf '%s\n' "$candidate"
      return
    fi
  done
  return 1
}

LAYER_LIB="$(find_layer_shell_lib || true)"
if [ -z "$LAYER_LIB" ]; then
  echo "install.sh: libgtk4-layer-shell.so.0 not found; set KIBO_LAYER_SHELL_LIB or build the library with scripts/wsl-install-layer-shell.sh" >&2
  exit 1
fi

install -Dm755 "$BIN_SRC" "$PREFIX/bin/kibo"
install -Dm644 "$LAYER_LIB" "$PREFIX/lib/kibo/libgtk4-layer-shell.so.0"
install -Dm644 "$ROOT/packaging/io.github.alaa91h.Kibo.desktop" \
  "$PREFIX/share/applications/io.github.alaa91h.Kibo.desktop"
install -Dm644 "$ROOT/packaging/io.github.alaa91h.Kibo.svg" \
  "$PREFIX/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg"
install -Dm644 "$ROOT/packaging/io.github.alaa91h.Kibo.metainfo.xml" \
  "$PREFIX/share/metainfo/io.github.alaa91h.Kibo.metainfo.xml"
mkdir -p "$PREFIX/share/man/man1"
gzip -9n -c "$ROOT/packaging/kibo.1" > "$PREFIX/share/man/man1/kibo.1.gz"
chmod 0644 "$PREFIX/share/man/man1/kibo.1.gz"
for DATA_FILE in en_words.txt ar_words.txt emoji.json kaomoji.json; do
  install -Dm644 "$ROOT/data/$DATA_FILE" "$PREFIX/share/kibo/data/$DATA_FILE"
done
for DICT_FILE in en.freq en.ngram ar.freq ar.ngram; do
  install -Dm644 "$ROOT/data/dictionaries/$DICT_FILE" \
    "$PREFIX/share/kibo/data/dictionaries/$DICT_FILE"
done
for SOUND_FILE in click.wav README.md; do
  install -Dm644 "$ROOT/data/sounds/$SOUND_FILE" "$PREFIX/share/kibo/data/sounds/$SOUND_FILE"
done
for FONT_FILE in ColorEmojiFont-Regular.ttf OFL.txt; do
  install -Dm644 "$ROOT/data/fonts/$FONT_FILE" "$PREFIX/share/kibo/data/fonts/$FONT_FILE"
done
install -Dm644 "$ROOT/README.md" "$PREFIX/share/doc/kibo/README.md"
install -Dm644 "$ROOT/CHANGELOG.md" "$PREFIX/share/doc/kibo/CHANGELOG.md"
install -Dm644 "$ROOT/THIRD_PARTY_NOTICES.md" "$PREFIX/share/doc/kibo/THIRD_PARTY_NOTICES.md"
install -Dm644 "$ROOT/LICENSE" "$PREFIX/share/doc/kibo/LICENSE"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi
echo "installed kibo to $PREFIX/bin/kibo"
echo "private libraries: $PREFIX/lib/kibo"
echo "desktop entry: $PREFIX/share/applications/io.github.alaa91h.Kibo.desktop"
echo "icon: $PREFIX/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg"
echo "data files: $PREFIX/share/kibo/data"

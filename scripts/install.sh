#!/usr/bin/env bash
# Install Kibo into a prefix for the current user (default: ~/.local).
# Usage: scripts/install.sh [--binary PATH]
# Set PREFIX to choose another install prefix (for example PREFIX=/usr/local).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_SRC="${KIBO_BIN:-$ROOT/target/release/kibo}"
case "${1:-}" in
  "") ;;
  --binary)
    if [ -z "${2:-}" ] || [ "$#" -gt 2 ]; then
      echo "install.sh: --binary needs exactly one path" >&2
      exit 2
    fi
    BIN_SRC="$2"
    ;;
  *)
    echo "usage: scripts/install.sh [--binary PATH]" >&2
    exit 2
    ;;
esac
if [ ! -x "$BIN_SRC" ]; then
  echo "install.sh: binary not found at $BIN_SRC (build with: cargo build --release -p kibo-app)" >&2
  exit 1
fi
install -Dm755 "$BIN_SRC" "$PREFIX/bin/kibo"
install -Dm644 "$ROOT/packaging/io.github.alaa91h.Kibo.desktop" \
  "$PREFIX/share/applications/io.github.alaa91h.Kibo.desktop"
install -Dm644 "$ROOT/packaging/io.github.alaa91h.Kibo.svg" \
  "$PREFIX/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg"
for DATA_FILE in en_words.txt ar_words.txt emoji.json kaomoji.json; do
  install -Dm644 "$ROOT/data/$DATA_FILE" "$PREFIX/share/kibo/data/$DATA_FILE"
done
for DICT_FILE in en.freq en.ngram ar.freq ar.ngram; do
  install -Dm644 "$ROOT/data/dictionaries/$DICT_FILE" "$PREFIX/share/kibo/data/dictionaries/$DICT_FILE"
done
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi
echo "installed kibo to $PREFIX/bin/kibo"
echo "desktop entry: $PREFIX/share/applications/io.github.alaa91h.Kibo.desktop"
echo "icon: $PREFIX/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg"
echo "data files: $PREFIX/share/kibo/data"

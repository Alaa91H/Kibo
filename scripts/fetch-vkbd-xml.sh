#!/usr/bin/env bash
# Re-download the vendored virtual_keyboard_unstable_v1 protocol XML from
# wlroots 0.17.1 (wayland-protocols 0.32 no longer ships it).
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
DEST="$ROOT/spikes/kibo-inject/protocols/virtual-keyboard-unstable-v1.xml"
URL="https://gitlab.freedesktop.org/wlroots/wlroots/-/raw/0.17.1/protocol/virtual-keyboard-unstable-v1.xml"
mkdir -p "$(dirname "$DEST")"
curl -fsSL -o "$DEST" "$URL"
echo "saved $(wc -c < "$DEST") bytes to $DEST"
sha256sum "$DEST"

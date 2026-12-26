#!/usr/bin/env bash
# Kibo Phase 0 — run this on a REAL desktop session (GNOME Wayland, KDE Wayland,
# Sway/Hyprland, X11/Xfce/Cinnamon) to collect capability evidence.
# It builds the spikes, runs kibo-probe and the non-interactive checks that
# apply to the current session, and writes a report folder + tarball.
#
# Usage:  bash scripts/phase0-collect.sh
# Output: phase0-report/<host>-<date>/  and  phase0-report/<host>-<date>.tar.gz
set -u

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SPIKES="$ROOT/spikes"
TARGET_ROOT=${KIBO_TARGET_ROOT:-$HOME/kibo-phase0-target}
STAMP=$(date +%Y%m%d-%H%M%S)
HOST=$(hostname -s 2>/dev/null || echo host)
OUT="$ROOT/phase0-report/$HOST-$STAMP"
mkdir -p "$OUT" || exit 1
exec > >(tee "$OUT/report.txt") 2>&1

echo "=== Kibo Phase 0 evidence collection ==="
echo "date: $(date -u +%FT%TZ)"
echo "host: $HOST"
echo "kernel: $(uname -srm)"
for f in /etc/os-release; do [ -r "$f" ] && grep -E '^(PRETTY_NAME|VERSION_ID)=' "$f"; done
echo "session env: XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-} XDG_CURRENT_DESKTOP=${XDG_CURRENT_DESKTOP:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-} DISPLAY=${DISPLAY:-} SWAYSOCK=${SWAYSOCK:-} HYPRLAND_INSTANCE_SIGNATURE=${HYPRLAND_INSTANCE_SIGNATURE:-} XDG_SESSION_DESKTOP=${XDG_SESSION_DESKTOP:-}"
echo "tools:"
for t in sway hyprctl grim wl-copy xdotool xclip xprop qdbus6 qdbus busctl setxkbmap localectl chromium chromium-browser google-chrome firefox; do
  p=$(command -v "$t" 2>/dev/null) && echo "  $t: $p"
done
for p in gtk4 libadwaita-1 gtk4-layer-shell-0 wayland-client xkbcommon; do
  v=$(pkg-config --modversion "$p" 2>/dev/null) && echo "  pkg $p: $v" || echo "  pkg $p: absent"
done
echo "gtk4-layer-shell note: if absent on Ubuntu/Debian build from source, see scripts/wsl-install-layer-shell.sh"

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
echo ""
echo "=== build spikes ==="
BUILD_FAIL=0
for crate in kibo-probe kibo-inject kibo-overlay kibo-sni kibo-clip kibo-inputsrc kibo-atspi; do
  target="$TARGET_ROOT/${crate#kibo-}"
  if CARGO_TARGET_DIR="$target" cargo build --manifest-path "$SPIKES/Cargo.toml" -p "$crate" >"$OUT/build-$crate.log" 2>&1; then
    echo "built $crate"
  else
    echo "BUILD FAILED $crate (see build-$crate.log)"; BUILD_FAIL=1
  fi
done
bin() { echo "$TARGET_ROOT/${1#kibo-}/debug/$1"; }
PROBE=$(bin kibo-probe); SNI=$(bin kibo-sni); INPUTSRC=$(bin kibo-inputsrc); CLIP=$(bin kibo-clip); ATSPI=$(bin kibo-atspi); INJECT=$(bin kibo-inject)

echo ""
echo "=== kibo-probe (text) ==="
"$PROBE" 2>&1
echo ""
echo "=== kibo-probe (json) ==="
"$PROBE" --json > "$OUT/probe.json" 2>&1 && cat "$OUT/probe.json"

echo ""
echo "=== session checks ==="
if [ -n "${SWAYSOCK:-}" ] && [ -x "$INPUTSRC" ]; then
  echo "--- kibo-inputsrc sway --check ---"; "$INPUTSRC" sway --check 2>&1; echo "exit=$?"
fi
if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
  echo "--- Hyprland present: layout adapter NOT implemented/verified in Phase 0 ---"
fi
if [ -x "$SNI" ]; then
  echo "--- kibo-sni --check ---"; "$SNI" --check 2>&1; echo "exit=$?"
fi
case "${XDG_SESSION_TYPE:-}${WAYLAND_DISPLAY:-}" in
  *wayland*)
    if [ -x "$INPUTSRC" ] && [ -z "${SWAYSOCK:-}" ]; then
      echo "--- kibo-inputsrc detect ---"; "$INPUTSRC" detect 2>&1
    fi
    ;;
esac
if [ "${XDG_SESSION_TYPE:-}" = "x11" ] || { [ -z "${WAYLAND_DISPLAY:-}" ] && [ -n "${DISPLAY:-}" ]; }; then
  if [ -x "$INPUTSRC" ]; then
    echo "--- kibo-inputsrc x11 --check ---"; "$INPUTSRC" x11 --check 2>&1; echo "exit=$?"
  fi
  if [ -x "$CLIP" ]; then
    echo "--- kibo-clip x11-watch (5s; copy something now to see an event) ---"
    "$CLIP" x11-watch --seconds 5 2>&1; echo "exit=$?"
  fi
  if [ -x "$ATSPI" ]; then
    echo "--- kibo-atspi (watch 6s; focus an entry and a password entry during this window) ---"
    "$ATSPI" --watch --seconds 6 2>&1; echo "exit=$?"
  fi
fi
if [ -x "$INJECT" ]; then
  echo "--- kibo-inject info (layout us key a) ---"; "$INJECT" info --layout us --keysym a 2>&1
  echo "--- kibo-inject info (layout ara key UFEFB) ---"; "$INJECT" info --layout ara --keysym UFEFB 2>&1
fi
echo ""
echo "=== clipboard contents were NOT read; no input was injected by this script ==="
echo "next: run the interactive checks in docs/external-phase0.md (S1/S2/S3 on GTK, Qt, Chromium; overlay clicks; tray) and add screenshots/logs to $OUT"

cp "$0" "$OUT/phase0-collect.sh"
tar -czf "$ROOT/phase0-report/$HOST-$STAMP.tar.gz" -C "$ROOT/phase0-report" "$HOST-$STAMP"
echo "report folder: $OUT"
echo "send back:     $ROOT/phase0-report/$HOST-$STAMP.tar.gz"
[ "$BUILD_FAIL" -eq 0 ]

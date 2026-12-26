#!/usr/bin/env bash
# Kibo Phase 0 — capability probe in three environments:
#   1) headless Sway (wlroots globals, no tray host)
#   2) Xvfb + openbox (X11 extensions)
#   3) Sway + session bus with the mock StatusNotifierWatcher (tray supported)
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
PROBE="$HOME/kibo-target-probe/debug/kibo-probe"
SNI="$HOME/kibo-target-sni/debug/kibo-sni"
OUT=$ROOT/docs/verification
mkdir -p "$OUT/wsl-sway" "$OUT/xvfb"

echo "=== probe 1+3: headless Sway ==="
{
  echo "=== Kibo Phase 0: capability probe on headless Sway ==="
  echo "date: $(date -u +%FT%TZ)"
  echo "sway: $(sway --version 2>&1 | head -1)"
  RT=$(mktemp -d /tmp/kibo-rt-probe.XXXXXX); chmod 700 "$RT"
  printf 'xwayland disable\n' > "$RT/sway.conf"
  env -u WAYLAND_DISPLAY -u DISPLAY -u WAYLAND_SOCKET XDG_RUNTIME_DIR="$RT" \
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c "$RT/sway.conf" >"$RT/sway.log" 2>&1 &
  SP=$!
  WD=""
  for _ in $(seq 1 60); do WD=$(basename "$(ls "$RT"/wayland-* 2>/dev/null | grep -v lock | head -1)" 2>/dev/null); [ -n "$WD" ] && break; sleep 0.1; done
  export XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WD"
  unset DISPLAY
  export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock | head -1)
  sleep 0.4
  echo "--- text ---"
  "$PROBE"
  echo "--- json ---"
  "$PROBE" --json
  echo "--- with session D-Bus + mock StatusNotifierWatcher ---"
  dbus-run-session -- bash -c "printf 'xwayland disable\ninput type:keyboard xkb_layout us,ara\n' >/dev/null; \"$SNI\" --mock-watcher --run-for 6 >/tmp/kibo-mock-sni.log 2>&1 & sleep 1.0; \"$PROBE\" | grep -E 'tray|bus:'; \"$PROBE\" --json | grep -E '\"tray\"|\"connected\"'"
  kill $SP 2>/dev/null; sleep 0.2; rm -rf "$RT"
} 2>&1 | tee "$OUT/wsl-sway/probe.log"

echo "=== probe 2: Xvfb + openbox ==="
{
  echo "=== Kibo Phase 0: capability probe on Xvfb + openbox ==="
  echo "date: $(date -u +%FT%TZ)"
  RT=$(mktemp -d /tmp/kibo-rt-probex.XXXXXX); chmod 700 "$RT"
  export DISPLAY=127.0.0.1:91
  Xvfb :91 -screen 0 1280x800x24 -listen tcp -ac -noreset > "$RT/xvfb.log" 2>&1 &
  XP=$!
  for _ in $(seq 1 50); do xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 && break; sleep 0.1; done
  openbox > "$RT/ob.log" 2>&1 &
  OP=$!
  sleep 0.5
  unset WAYLAND_DISPLAY SWAYSOCK XDG_SESSION_TYPE
  echo "--- text ---"
  "$PROBE"
  echo "--- json ---"
  "$PROBE" --json
  kill $OP $XP 2>/dev/null; sleep 0.2; rm -rf "$RT"
} 2>&1 | tee "$OUT/xvfb/probe.log"

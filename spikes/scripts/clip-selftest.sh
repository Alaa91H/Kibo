#!/usr/bin/env bash
# S6 self-test: watch clipboard changes without focus.
#   Wayland: headless Sway 1.9 (wlroots 0.17.1) + zwlr_data_control_manager_v1
#   X11:     Xvfb + openbox + XFixes
# Evidence logs:
#   target/test-logs/wsl-sway/clip-selftest.log
#   target/test-logs/xvfb/clip-selftest.log
set -u

PROJECT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
BIN="${SPIKE_CLIP_BIN:-$HOME/spike-target-clip/debug/clip}"
LOG_DIR_SWAY="$PROJECT/target/test-logs/wsl-sway"
LOG_DIR_X11="$PROJECT/target/test-logs/xvfb"
mkdir -p "$LOG_DIR_SWAY" "$LOG_DIR_X11"
SWAY_LOG="$LOG_DIR_SWAY/clip-selftest.log"
X11_LOG="$LOG_DIR_X11/clip-selftest.log"
: > "$SWAY_LOG"
: > "$X11_LOG"

if [ ! -x "$BIN" ]; then
  echo "missing binary: $BIN (build with: cargo build -p clip)" | tee -a "$SWAY_LOG" "$X11_LOG"
  exit 1
fi

now() { date -u +"%Y-%m-%dT%H:%M:%SZ"; }

########################################
# Part 1: Wayland (headless Sway)
########################################
SWAY_PASS=0
WAYLAND_SOCK=""
SWAY_PID=""
RT=/tmp/spike-rt-clip-sway
run_sway() {
  {
    echo "===== S6 clipboard spike — Wayland (headless Sway) ====="
    echo "date: $(now)"
    echo "kernel: $(uname -srm)"
    echo "binary: $BIN"
    echo "sway: $(sway --version 2>&1 | head -1)"
    echo "wlroots: $(dpkg-query -W -f='${Version}' libwlroots12t64 2>/dev/null || echo unknown)"
    echo "wl-clipboard: $(wl-copy --version 2>&1 | head -1)"
  } >> "$SWAY_LOG"

  rm -rf "$RT"; mkdir -p "$RT"; chmod 700 "$RT"
  export XDG_RUNTIME_DIR="$RT"
  unset WAYLAND_DISPLAY WAYLAND_SOCKET
  CONF="$RT/sway.conf"
  printf 'xwayland disable\n' > "$CONF"

  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
    sway -d -c "$CONF" >"$RT/sway.log" 2>&1 &
  SWAY_PID=$!
  for _ in $(seq 1 50); do
    WAYLAND_SOCK=$(ls "$RT"/wayland-* 2>/dev/null | grep -v '\.lock' | head -1)
    [ -n "$WAYLAND_SOCK" ] && break
    sleep 0.1
  done
  if [ -z "$WAYLAND_SOCK" ]; then
    echo "FAIL: sway did not start" >> "$SWAY_LOG"
    tail -5 "$RT/sway.log" >> "$SWAY_LOG"
    return
  fi
  export WAYLAND_DISPLAY="$(basename "$WAYLAND_SOCK")"
  export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock 2>/dev/null | head -1)
  echo "sway: WAYLAND_DISPLAY=$WAYLAND_DISPLAY SWAYSOCK=$SWAYSOCK" >> "$SWAY_LOG"

  echo "--- data-control globals advertised by sway ---" >> "$SWAY_LOG"
  wayland-info 2>/dev/null | grep -iE "data_control|ext_data_control|data_device_manager" >> "$SWAY_LOG"

  echo "--- start watcher (no surface, no keyboard focus) ---" >> "$SWAY_LOG"
  "$BIN" watch --seconds 6 >"$RT/watch.out" 2>&1 &
  WATCH_PID=$!
  sleep 0.8

  printf 'hello from sway' | wl-copy >>"$SWAY_LOG" 2>&1 || echo "wl-copy #1 failed" >> "$SWAY_LOG"
  sleep 1.0
  printf 'مرحباً 👩🏽‍💻' | wl-copy >>"$SWAY_LOG" 2>&1 || echo "wl-copy #2 failed" >> "$SWAY_LOG"

  wait "$WATCH_PID"
  WATCH_RC=$?
  echo "watcher exit code: $WATCH_RC" >> "$SWAY_LOG"
  echo "--- watcher output ---" >> "$SWAY_LOG"
  cat "$RT/watch.out" >> "$SWAY_LOG"

  if [ "$WATCH_RC" -eq 0 ] \
    && grep -q "^backend: wlr-data-control$" "$RT/watch.out" \
    && grep -q 'hello from sway' "$RT/watch.out" \
    && grep -q 'مرحباً 👩🏽‍💻' "$RT/watch.out" \
    && grep -q '^clipboard-watch: supported (wlr-data-control)$' "$RT/watch.out" \
    && grep -qE 'watcher-summary: selections=2 ' "$RT/watch.out"; then
    SWAY_PASS=1
    echo "RESULT: PASS — watcher received 2 selections made by wl-copy without focus" >> "$SWAY_LOG"
  else
    echo "RESULT: FAIL" >> "$SWAY_LOG"
  fi
  pkill -x wl-copy 2>/dev/null || true
}

cleanup_sway() {
  [ -n "$SWAY_PID" ] && kill "$SWAY_PID" 2>/dev/null
  [ -n "$SWAY_PID" ] && wait "$SWAY_PID" 2>/dev/null
  rm -rf "$RT" /tmp/spike-clip-wlcopy.log
}

run_sway
cleanup_sway
echo "S6 wayland: $([ "$SWAY_PASS" -eq 1 ] && echo PASS || echo FAIL)"

########################################
# Part 2: X11 (Xvfb + openbox)
########################################
X11_PASS=0
XDISPLAY="${SPIKE_CLIP_XDISPLAY:-:91}"
XHOST="127.0.0.1${XDISPLAY}"
XVFB_PID=""
OB_PID=""

run_x11() {
  {
    echo "===== S6 clipboard spike — X11 (Xvfb + openbox + XFixes) ====="
    echo "date: $(now)"
    echo "binary: $BIN"
    echo "xclip: $(dpkg-query -W -f='${Version}' xclip 2>/dev/null || echo unknown)"
    echo "xvfb: $(dpkg-query -W -f='${Version}' xvfb 2>/dev/null || echo unknown)"
    echo "openbox: $(openbox --version 2>&1 | head -1)"
  } >> "$X11_LOG"

  if [ -e "/tmp/.X${XDISPLAY#:}-lock" ]; then
    echo "display $XDISPLAY already has a lock file; refusing to touch it" >> "$X11_LOG"
    return
  fi
  # WSL's /tmp/.X11-unix is read-only here: libxcb clients connect through the
  # abstract socket, but x11rb's RustConnection needs the TCP listener.
  echo "note: Xvfb started with -listen tcp; client DISPLAY=$XHOST (WSL .X11-unix is read-only)" >> "$X11_LOG"
  Xvfb "$XDISPLAY" -screen 0 1280x800x24 -listen tcp >/tmp/spike-clip-xvfb.log 2>&1 &
  XVFB_PID=$!
  for _ in $(seq 1 40); do
    if (exec 3<>/dev/tcp/127.0.0.1/$((6000 + ${XDISPLAY#:}))) 2>/dev/null; then exec 3>&- 3<&-; break; fi
    sleep 0.1
  done
  DISPLAY="$XHOST" openbox >/tmp/spike-clip-openbox.log 2>&1 &
  OB_PID=$!
  sleep 0.6
  export DISPLAY="$XHOST"

  echo "--- X server extensions ---" >> "$X11_LOG"
  xdpyinfo 2>/dev/null | grep -iE "XFIXES|number of extensions" >> "$X11_LOG"

  echo "--- start watcher ---" >> "$X11_LOG"
  "$BIN" x11-watch --seconds 6 >/tmp/spike-clip-x11-watch.out 2>&1 &
  WATCH_PID=$!
  sleep 0.8

  printf 'hello from x11' | xclip -selection clipboard -loops 3 >>"$X11_LOG" 2>&1 || echo "xclip #1 failed" >> "$X11_LOG"
  sleep 1.0
  printf 'مرحباً 👩🏽‍💻' | xclip -selection clipboard -loops 3 >>"$X11_LOG" 2>&1 || echo "xclip #2 failed" >> "$X11_LOG"

  wait "$WATCH_PID"
  WATCH_RC=$?
  echo "watcher exit code: $WATCH_RC" >> "$X11_LOG"
  echo "--- watcher output ---" >> "$X11_LOG"
  cat /tmp/spike-clip-x11-watch.out >> "$X11_LOG"

  if [ "$WATCH_RC" -eq 0 ] \
    && grep -q "^backend: x11-xfixes$" /tmp/spike-clip-x11-watch.out \
    && grep -q 'hello from x11' /tmp/spike-clip-x11-watch.out \
    && grep -q 'مرحباً 👩🏽‍💻' /tmp/spike-clip-x11-watch.out \
    && grep -q '^clipboard-watch: supported (x11-xfixes)$' /tmp/spike-clip-x11-watch.out \
    && grep -qE 'watcher-summary: selections=2 ' /tmp/spike-clip-x11-watch.out; then
    X11_PASS=1
    echo "RESULT: PASS — XFixes watcher received 2 CLIPBOARD selections from xclip" >> "$X11_LOG"
  else
    echo "RESULT: FAIL" >> "$X11_LOG"
  fi
}

cleanup_x11() {
  pkill -x xclip 2>/dev/null || true
  [ -n "$OB_PID" ] && kill "$OB_PID" 2>/dev/null
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  [ -n "$OB_PID" ] && wait "$OB_PID" 2>/dev/null
  [ -n "$XVFB_PID" ] && wait "$XVFB_PID" 2>/dev/null
  rm -f /tmp/spike-clip-x11-watch.out /tmp/spike-clip-xvfb.log /tmp/spike-clip-openbox.log
  rm -f "/tmp/.X${XDISPLAY#:}-lock" 2>/dev/null || true
  pkill -x wl-copy 2>/dev/null || true
}

run_x11
cleanup_x11
echo "S6 x11:     $([ "$X11_PASS" -eq 1 ] && echo PASS || echo FAIL)"

if [ "$SWAY_PASS" -eq 1 ] && [ "$X11_PASS" -eq 1 ]; then
  exit 0
else
  exit 1
fi

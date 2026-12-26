#!/usr/bin/env bash
# Kibo Phase 0, test S5 (input source) self-test.
# Runs kibo-inputsrc against headless Sway (wlroots 0.17) and Xvfb + Openbox/XKB.
# Evidence logs: docs/verification/wsl-sway/inputsrc-selftest.log
#                docs/verification/xvfb/inputsrc-selftest.log
set -u

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
BIN="${KIBO_INPUTSRC_BIN:-$HOME/kibo-target-inputsrc/debug/kibo-inputsrc}"
SWAY_DIR="$ROOT/docs/verification/wsl-sway"
X11_DIR="$ROOT/docs/verification/xvfb"
mkdir -p "$SWAY_DIR" "$X11_DIR"
SWAY_LOG="$SWAY_DIR/inputsrc-selftest.log"
X11_LOG="$X11_DIR/inputsrc-selftest.log"

DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
UNAME=$(uname -srm)
PASS=0
FAIL=0
SKIP=0

pass() { PASS=$((PASS + 1)); echo "PASS: $*"; }
fail() { FAIL=$((FAIL + 1)); echo "FAIL: $*"; }
skip() { SKIP=$((SKIP + 1)); echo "SKIP: $*"; }

cleanup() {
  [ -n "${SWAY_PID:-}" ] && kill "$SWAY_PID" 2>/dev/null
  [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
}
trap cleanup EXIT

if [ ! -x "$BIN" ]; then
  echo "FAIL: binary not found: $BIN (run inputsrc-build.sh first)"
  exit 1
fi

# ---------------------------------------------------------------------------
# A. Sway IPC adapter in headless Sway
# ---------------------------------------------------------------------------
{
  echo "=== Kibo Phase 0 S5 input-source selftest: Sway adapter ==="
  echo "# harness: WSL2 Ubuntu 24.04, headless Sway (WLR_BACKENDS=headless, pixman renderer)"
  echo "# note: no physical keyboard is attached to this headless compositor"
  echo "# date: $DATE"
  echo "# uname: $UNAME"
  echo "# sway: $(sway --version 2>&1 | head -1)"
  echo "# binary: $BIN"
  echo
} >"$SWAY_LOG"

echo "=== A. Sway IPC adapter (headless Sway) ==="

RT=/tmp/kibo-rt-inputsrc
rm -rf "$RT"
mkdir -p "$RT"
chmod 700 "$RT"
CONF=/tmp/kibo-inputsrc-sway.conf
printf 'xwayland disable\n' >"$CONF"
SWAY_STDERR=/tmp/kibo-inputsrc-sway-stderr.log
env -u WAYLAND_DISPLAY XDG_RUNTIME_DIR="$RT" WLR_BACKENDS=headless WLR_RENDERER=pixman \
  WLR_LIBINPUT_NO_DEVICES=1 sway -c "$CONF" >"$SWAY_STDERR" 2>&1 &
SWAY_PID=$!

SWAYSOCK=""
for _ in $(seq 1 60); do
  SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock 2>/dev/null | head -1)
  [ -n "$SWAYSOCK" ] && break
  sleep 0.1
done

if [ -z "$SWAYSOCK" ]; then
  fail "headless Sway did not start"
  echo "FAIL: headless Sway did not start; see $SWAY_STDERR" >>"$SWAY_LOG"
else
  export XDG_RUNTIME_DIR="$RT"
  export SWAYSOCK
  unset WAYLAND_DISPLAY I3SOCK
  echo "# sway socket: $SWAYSOCK" >>"$SWAY_LOG"
  echo >>"$SWAY_LOG"

  OUT=$("$BIN" detect 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc detect"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$SWAY_LOG"
  if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "adapter=sway status=supported"; then
    pass "A1 detect selects the Sway adapter"
  else
    fail "A1 detect did not select the Sway adapter (exit=$RC)"
  fi

  OUT=$("$BIN" sway --check 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc sway --check"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$SWAY_LOG"
  if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "status=supported"; then
    pass "A2 sway --check reads keyboards from Sway IPC (exit=0)"
  else
    fail "A2 sway --check failed (exit=$RC)"
  fi
  KEYBOARD_COUNT=$(echo "$OUT" | grep -oE 'keyboards=[0-9]+' | head -1 | cut -d= -f2)
  KEYBOARD_COUNT=${KEYBOARD_COUNT:-0}

  OUT=$("$BIN" sway --next --identifier "kibo-no-such-keyboard" 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc sway --next --identifier kibo-no-such-keyboard"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$SWAY_LOG"
  if [ "$RC" -eq 2 ] && echo "$OUT" | grep -q "status=unavailable"; then
    pass "A3 unknown keyboard identifier -> honest unavailable (exit=2)"
  else
    fail "A3 unknown identifier handling (exit=$RC, expected 2)"
  fi

  if [ "$KEYBOARD_COUNT" -gt 0 ]; then
    OUT=$("$BIN" sway --next 2>&1)
    RC=$?
    {
      echo "\$ kibo-inputsrc sway --next"
      echo "$OUT"
      echo "(exit=$RC)"
      echo
    } >>"$SWAY_LOG"
    if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "changed=true"; then
      pass "A4 sway --next switched the keyboard layout (verified by get_inputs)"
    else
      fail "A4 sway --next failed (exit=$RC)"
    fi

    {
      echo "\$ kibo-inputsrc sway --watch --seconds 3   (trigger: second process runs --next after 0.8s)"
      (sleep 0.8 && "$BIN" sway --next) &
      "$BIN" sway --watch --seconds 3 2>&1
      wait
      echo
    } >>"$SWAY_LOG" 2>&1
    if grep -q "event change=xkb_layout" "$SWAY_LOG"; then
      pass "A5 sway --watch received an external layout-change event"
    else
      fail "A5 sway --watch did not receive an xkb_layout event"
    fi
  else
    OUT=$("$BIN" sway --next 2>&1)
    RC=$?
    {
      echo "\$ kibo-inputsrc sway --next"
      echo "$OUT"
      echo "(exit=$RC)"
      echo
    } >>"$SWAY_LOG"
    if [ "$RC" -eq 2 ] && echo "$OUT" | grep -q "no keyboard device"; then
      skip "A4/A5 sway switch + layout event: no keyboard device exists in headless Sway (exit 2, honest unavailable); needs a real keyboard/session"
    else
      fail "A4 sway --next without keyboard gave exit=$RC (expected 2 unavailable)"
    fi

    OUT=$("$BIN" sway --watch --seconds 1 2>&1)
    RC=$?
    {
      echo "\$ kibo-inputsrc sway --watch --seconds 1"
      echo "$OUT"
      echo "(exit=$RC)"
      echo
    } >>"$SWAY_LOG"
    if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "status=watching adapter=sway" && echo "$OUT" | grep -q "status=watch-finished"; then
      pass "A5 sway --watch subscribes to IPC input events and exits cleanly (no events without a keyboard)"
    else
      fail "A5 sway --watch subscription failed (exit=$RC)"
    fi
  fi

  kill "$SWAY_PID" 2>/dev/null
  wait "$SWAY_PID" 2>/dev/null
  SWAY_PID=""
fi

# ---------------------------------------------------------------------------
# B. X11 XKB adapter under Xvfb
# ---------------------------------------------------------------------------
{
  echo "=== Kibo Phase 0 S5 input-source selftest: X11 XKB adapter ==="
  echo "# harness: WSL2 Ubuntu 24.04, Xvfb :92 (1280x800x24 -noreset) + XKB keymap us,ara"
  echo "# date: $DATE"
  echo "# uname: $UNAME"
  echo "# binary: $BIN"
  echo "# setxkbmap: $(setxkbmap -version 2>&1 | head -1)"
  echo
} >"$X11_LOG"

echo "=== B. X11 XKB adapter (Xvfb :92) ==="

DISP=:92
rm -f /tmp/.X92-lock /tmp/.X11-unix/X92
# -noreset keeps the XKB keymap across client disconnects (each CLI run is a
# separate X client; without -noreset Xvfb resets to the default keymap).
Xvfb "$DISP" -screen 0 1280x800x24 -nolisten tcp -noreset >/tmp/kibo-inputsrc-xvfb.log 2>&1 &
XVFB_PID=$!
for _ in $(seq 1 60); do
  if DISPLAY="$DISP" xdpyinfo >/dev/null 2>&1; then break; fi
  sleep 0.1
done

if ! DISPLAY="$DISP" xdpyinfo >/dev/null 2>&1; then
  fail "Xvfb did not start on $DISP"
  echo "FAIL: Xvfb did not start; see /tmp/kibo-inputsrc-xvfb.log" >>"$X11_LOG"
else
  DISPLAY="$DISP" setxkbmap -layout us,ara >/tmp/kibo-inputsrc-setxkbmap.log 2>&1
  export DISPLAY="$DISP"
  export XDG_SESSION_TYPE=x11
  unset WAYLAND_DISPLAY SWAYSOCK I3SOCK

  {
    echo "\$ DISPLAY=$DISP setxkbmap -layout us,ara && setxkbmap -query"
    DISPLAY="$DISP" setxkbmap -query 2>&1
    echo
  } >>"$X11_LOG"

  OUT=$("$BIN" detect 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc detect"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$X11_LOG"
  if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "adapter=x11 status=supported"; then
    pass "B1 detect selects the X11 adapter"
  else
    fail "B1 detect did not select the X11 adapter (exit=$RC)"
  fi

  OUT=$("$BIN" x11 --check 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc x11 --check"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$X11_LOG"
  if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "num_groups=2" && echo "$OUT" | grep -q "group=0"; then
    pass "B2 x11 --check reads group=0, num_groups=2 and group names"
  else
    fail "B2 x11 --check failed (exit=$RC)"
  fi

  OUT=$("$BIN" x11 --next 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc x11 --next"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$X11_LOG"
  if [ "$RC" -eq 0 ] && echo "$OUT" | grep -q "changed=true" && echo "$OUT" | grep -q "after=1"; then
    pass "B3 x11 --next switched group 0 -> 1 (Arabic), verified by XkbGetState"
  else
    fail "B3 x11 --next did not switch the group (exit=$RC)"
  fi

  OUT=$("$BIN" x11 --check 2>&1)
  RC=$?
  {
    echo "\$ kibo-inputsrc x11 --check   (separate process re-read)"
    echo "$OUT"
    echo "(exit=$RC)"
    echo
  } >>"$X11_LOG"
  if echo "$OUT" | grep -q "group=1" && echo "$OUT" | grep -q "layout=\"Arabic\""; then
    pass "B4 separate process reads group=1 layout=Arabic (system state is the source of truth)"
  else
    fail "B4 separate process did not see group=1"
  fi

  # Watch: start watching (initial group=1), then trigger an external change.
  # External client: xdotool sends the ISO_Next_Group keysym (XKB group action).
  WATCH_OUT=/tmp/kibo-inputsrc-x11-watch.log
  : >"$WATCH_OUT"
  "$BIN" x11 --watch --seconds 3 >"$WATCH_OUT" 2>&1 &
  WATCH_PID=$!
  sleep 0.9
  DISPLAY="$DISP" xdotool key ISO_Next_Group >/tmp/kibo-inputsrc-xdotool.log 2>&1
  wait "$WATCH_PID" 2>/dev/null
  TRIGGER="xdotool key ISO_Next_Group (separate X client)"
  if ! grep -q "^event group=" "$WATCH_OUT"; then
    # Fallback external client: a second kibo-inputsrc process (same public XKB API).
    "$BIN" x11 --next >/dev/null 2>&1
    WATCH2_OUT=/tmp/kibo-inputsrc-x11-watch2.log
    : >"$WATCH2_OUT"
    CURRENT_GROUP=$("$BIN" x11 --check 2>&1 | grep -oE 'group=[0-9]+' | head -1 | cut -d= -f2)
    "$BIN" x11 --watch --seconds 3 >"$WATCH2_OUT" 2>&1 &
    WATCH_PID=$!
    sleep 0.9
    "$BIN" x11 --next >/dev/null 2>&1
    wait "$WATCH_PID" 2>/dev/null
    # Only keep the second watch log if it captured an event.
    if grep -q "^event group=" "$WATCH2_OUT"; then
      cp "$WATCH2_OUT" "$WATCH_OUT"
      TRIGGER="second kibo-inputsrc process (xdotool ISO_Next_Group produced no StateNotify on Xvfb; watch started at group=${CURRENT_GROUP:-?})"
    fi
  fi
  {
    echo "\$ kibo-inputsrc x11 --watch --seconds 3   (external trigger: $TRIGGER)"
    cat "$WATCH_OUT"
    echo
  } >>"$X11_LOG"
  if grep -qE "^event group=[0-9]+ previous=[0-9]+ layout=" "$WATCH_OUT"; then
    pass "B5 x11 --watch received StateNotify group-change events ($TRIGGER)"
  else
    fail "B5 x11 --watch did not receive a StateNotify group-change event"
  fi

  kill "$XVFB_PID" 2>/dev/null
  wait "$XVFB_PID" 2>/dev/null
  XVFB_PID=""
fi

echo
echo "SUMMARY: pass=$PASS fail=$FAIL skip=$SKIP"
{
  echo "=== summary: pass=$PASS fail=$FAIL skip=$SKIP ==="
} >>"$SWAY_LOG"
{
  echo "=== summary: pass=$PASS fail=$FAIL skip=$SKIP ==="
} >>"$X11_LOG"

[ "$FAIL" -eq 0 ]

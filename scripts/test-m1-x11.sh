#!/usr/bin/env bash
# Kibo M1 — X11 session (Xvfb + openbox, 1280x800) end-to-end test of `kibo`.
# Verifies: x11-xtest backend, X11 window hints (no focus, above, utility),
# placement, 20 pointer clicks delivering 'a' with focus kept, Shift latch,
# Backspace/Enter, language switch through XKB groups -> Arabic rows, lam-alef
# codepoints, harakat shift, drag, hide/show/quit remote commands,
# 123/symbols page, emoji picker and clipboard history (xclip).
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SPIKES=$ROOT/spikes
KIBO="$HOME/kibo-target-product/debug/kibo"
OUT=$ROOT/target/test-logs/x11
LOG=$OUT/m1-x11.log
mkdir -p "$OUT"

if [ -z "${KIBO_IN_DBUS:-}" ]; then
  export KIBO_IN_DBUS=1
  exec dbus-run-session -- bash "$0" "$@"
fi

exec > >(tee "$LOG") 2>&1

PASS=0; FAIL=0
pass() { echo "PASS $*"; PASS=$((PASS+1)); }
fail() { echo "FAIL $*"; FAIL=$((FAIL+1)); }
expect_near() {
  local diff=$(( $2 > $3 ? $2 - $3 : $3 - $2 ))
  if [ "$diff" -le "$4" ]; then pass "$1 ($3 ~ $2)"; else fail "$1 expected≈$2 got=$3 (tol $4)"; fi
}

echo "=== Kibo M1: X11 end-to-end (Xvfb + openbox, product binary kibo) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "xvfb: $(Xvfb -version 2>&1 | grep -m1 'X.Org X Server' | tr -d '\n')"
echo "openbox: $(openbox --version 2>&1 | head -1)"
echo "gtk: $(pkg-config --modversion gtk4)"

RT=$(mktemp -d /tmp/kibo-rt-m1x11.XXXXXX); chmod 700 "$RT"
XVFB_PID=""; OB_PID=""; FIELD_PID=""; KIBO_PID=""; TR_PID=""
cleanup() {
  pkill -x xclip 2>/dev/null || true
  [ -n "$TR_PID" ] && kill "$TR_PID" 2>/dev/null
  [ -n "$KIBO_PID" ] && kill "$KIBO_PID" 2>/dev/null
  [ -n "$FIELD_PID" ] && kill "$FIELD_PID" 2>/dev/null
  [ -n "$OB_PID" ] && kill "$OB_PID" 2>/dev/null
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  sleep 0.2
  [ -n "${OUT:-}" ] && [ -f "$RT/kibo.log" ] && cp "$RT/kibo.log" "$OUT/kibo-last.log" 2>/dev/null
  rm -rf "$RT"
}
trap cleanup EXIT

export DISPLAY=127.0.0.1:91
unset WAYLAND_DISPLAY WAYLAND_SOCKET
Xvfb :91 -screen 0 1280x800x24 -listen tcp -ac -noreset > "$RT/xvfb.log" 2>&1 &
XVFB_PID=$!
for _ in $(seq 1 50); do xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 && break; sleep 0.1; done
xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 || { echo "Xvfb did not start"; cat "$RT/xvfb.log"; exit 1; }
openbox > "$RT/openbox.log" 2>&1 &
OB_PID=$!
sleep 0.6
setxkbmap -layout us,ara
echo "display=$DISPLAY xkb: $(setxkbmap -query 2>/dev/null | tr '\n' ' ')"
echo "xdpyinfo: $(xdpyinfo -display "$DISPLAY" | grep -E 'dimensions|XTEST' | tr '\n' ' ')"

export XDG_CONFIG_HOME="$RT/config"
export XDG_DATA_HOME="$RT/data"
export XDG_SESSION_TYPE=x11

# Mock free online translation service + config for the in-window panel.
mkdir -p "$RT/config/kibo"
python3 "$ROOT/scripts/mock-libretranslate.py" "$RT/tr_requests.jsonl" "$RT/tr_port" &
TR_PID=$!
for _ in $(seq 1 50); do [ -s "$RT/tr_port" ] && break; sleep 0.1; done
TR_PORT=$(cat "$RT/tr_port" 2>/dev/null)
if [ -z "$TR_PORT" ]; then echo "translate mock did not start"; exit 1; fi
cat > "$RT/config/kibo/config.json" <<JSON
{
  "translation": {
    "provider": "libretranslate",
    "libretranslate_url": "http://127.0.0.1:$TR_PORT",
    "source": "auto",
    "target": "arabic",
    "network_consent": true
  }
}
JSON

# ---------- CLI: doctor with the X11 session ----------
echo "--- CLI: doctor --json ---"
"$KIBO" doctor --json > "$RT/doctor.json" 2>"$RT/doctor.err"
echo "doctor json: $(tr '\n' ' ' < "$RT/doctor.json" | head -c 600)"
if python3 - "$RT/doctor.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding="utf-8"))
assert d["session"]=="x11", d
assert d["x11"]["xtest"] is True, d
assert d["x11"]["xkb"] is True, d
PY
then pass "doctor --json: session=x11, xtest=true, xkb=true"; else fail "doctor --json contents unexpected"; fi
"$KIBO" doctor > "$RT/doctor.txt" 2>&1
if grep -q "key injection" "$RT/doctor.txt" && grep -q "XTest" "$RT/doctor.txt" && grep -q "X11 XKB" "$RT/doctor.txt"; then
  pass "doctor text: key injection supported (XTest), input source X11 XKB"
else
  fail "doctor text unexpected: $(tr '\n' '|' < "$RT/doctor.txt")"
fi


# The test body is split into ordered chunks under scripts/lib/m1-x11/ and sourced into this shell.
for part in "$ROOT"/scripts/lib/m1-x11/part-*.sh; do
  # shellcheck source=/dev/null
  source "$part"
done

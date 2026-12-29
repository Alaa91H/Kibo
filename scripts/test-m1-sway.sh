#!/usr/bin/env bash
# Kibo M1 — headless Sway (1280x720) end-to-end test of the product binary `kibo`.
# Phase A (layout us): backend detection, dynamic rows, pointer clicks, Shift
# latch, Backspace/Enter, focus kept in the app, drag on layer-shell,
# hide/show/quit remote commands, CLI doctor/translate.
# Phase B (fresh instance, switched to Arabic): language button switches the
# system layout via Sway IPC, rows rebuild, lam-alef codepoints, harakat shift.
# Phase C: tray icon registration against the mock StatusNotifierWatcher.
# Phase D: 123/symbols page, emoji picker and clipboard history (wl-copy).
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SPIKES=$ROOT/spikes
KIBO="$HOME/kibo-target-product/debug/kibo"
INJECT="$HOME/kibo-target-inject/debug/kibo-inject"
OUT=$ROOT/target/test-logs/sway
LOG=$OUT/m1-sway.log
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

echo "=== Kibo M1: Sway end-to-end (product binary kibo) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "sway: $(sway --version 2>&1 | head -1)"
echo "gtk: $(pkg-config --modversion gtk4)"

# ---------- CLI: translate stays honest (no GUI needed) ----------
echo "--- CLI: default provider is the free online service MyMemory, consent first ---"
TRANS_OUT=$(XDG_CONFIG_HOME=/tmp/kibo-empty-config "$KIBO" translate "hello" --to ar 2>&1); TRANS_RC=$?
echo "translate rc=$TRANS_RC out=$TRANS_OUT"
if [ "$TRANS_RC" = "2" ] && echo "$TRANS_OUT" | grep -q "mymemory" && echo "$TRANS_OUT" | grep -q -- "--allow-network"; then
  pass "translate: default MyMemory needs consent, exits 2 without any request"
else
  fail "translate: expected rc=2 with consent message, got rc=$TRANS_RC"
fi

RT=$(mktemp -d /tmp/kibo-rt-m1sway.XXXXXX)
chmod 700 "$RT"
SWAY_PID=""; FIELD_PID=""; KIBO_PID=""; SNI_PID=""; TR_PID=""
cleanup() {
  pkill -x wl-copy 2>/dev/null || true
  [ -n "$TR_PID" ] && kill "$TR_PID" 2>/dev/null
  [ -n "$SNI_PID" ] && kill "$SNI_PID" 2>/dev/null
  [ -n "$KIBO_PID" ] && kill "$KIBO_PID" 2>/dev/null
  [ -n "$FIELD_PID" ] && kill "$FIELD_PID" 2>/dev/null
  [ -n "$SWAY_PID" ] && kill "$SWAY_PID" 2>/dev/null
  sleep 0.2
  [ -n "${ROOT:-}" ] && [ -f "$RT/kibo.log" ] && cp "$RT/kibo.log" "$ROOT/target/test-logs/sway/kibo-last.log" 2>/dev/null
  rm -rf "$RT"
}
trap cleanup EXIT

cat > "$RT/sway.conf" <<'EOF'
xwayland disable
output * resolution 1280x720 position 0,0
input type:keyboard xkb_layout us,ara
EOF
env -u WAYLAND_DISPLAY -u DISPLAY -u WAYLAND_SOCKET XDG_RUNTIME_DIR="$RT" \
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$RT/sway.conf" >"$RT/sway.log" 2>&1 &
SWAY_PID=$!
WD=""
for _ in $(seq 1 60); do
  WD=$(basename "$(ls "$RT"/wayland-* 2>/dev/null | grep -v '\.lock$' | head -1)" 2>/dev/null)
  [ -n "$WD" ] && break
  sleep 0.1
done
if [ -z "$WD" ]; then echo "sway did not start"; cat "$RT/sway.log"; exit 1; fi
export XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WD" XDG_CONFIG_HOME="$RT/config" XDG_DATA_HOME="$RT/data"
unset DISPLAY WAYLAND_SOCKET
export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock | head -1)
sleep 0.3
echo "wayland_display=$WAYLAND_DISPLAY"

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
    "target": "ar",
    "network_consent": true
  }
}
JSON

# The test body is split into ordered chunks under scripts/lib/m1-sway/ and sourced into this shell.
for part in "$ROOT"/scripts/lib/m1-sway/part-*.sh; do
  # shellcheck source=/dev/null
  source "$part"
done

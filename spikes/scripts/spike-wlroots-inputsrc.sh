#!/usr/bin/env bash
# Kibo Phase 0 — S5 on Sway (headless): read, switch and watch the input source.
# Headless Sway has no physical keyboard, so the test keeps one virtual keyboard
# device alive (kibo-inject vkbd-serve) and configures two layouts (us,ara).
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SPIKES=$ROOT/spikes
INJECT="$HOME/kibo-target-inject/debug/kibo-inject"
INPUTSRC="$HOME/kibo-target-inputsrc/debug/kibo-inputsrc"
OUT=$ROOT/docs/verification/wsl-sway
LOG=$OUT/inputsrc-sway-vkbd.log
mkdir -p "$OUT"
exec > >(tee "$LOG") 2>&1

PASS=0; FAIL=0
pass() { echo "PASS $*"; PASS=$((PASS+1)); }
fail() { echo "FAIL $*"; FAIL=$((FAIL+1)); }

echo "=== Kibo Phase 0: S5 input source on Sway IPC (headless + virtual keyboard device) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "sway: $(sway --version 2>&1 | head -1)"

RT=$(mktemp -d /tmp/kibo-rt-s5.XXXXXX); chmod 700 "$RT"
printf 'xwayland disable\ninput type:keyboard xkb_layout us,ara\n' > "$RT/sway.conf"
env -u WAYLAND_DISPLAY -u DISPLAY -u WAYLAND_SOCKET XDG_RUNTIME_DIR="$RT" \
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c "$RT/sway.conf" >"$RT/sway.log" 2>&1 &
SP=$!
cleanup() { exec 3>&- 2>/dev/null; kill $SP 2>/dev/null; sleep 0.2; rm -rf "$RT"; }
trap cleanup EXIT
WD=""
for _ in $(seq 1 60); do WD=$(basename "$(ls "$RT"/wayland-* 2>/dev/null | grep -v lock | head -1)" 2>/dev/null); [ -n "$WD" ] && break; sleep 0.1; done
export XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WD"
unset DISPLAY WAYLAND_SOCKET
export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock | head -1)
sleep 0.3
mkfifo "$RT/in"
"$INJECT" vkbd-serve < "$RT/in" > "$RT/serve.log" 2>&1 &
exec 3>"$RT/in"
sleep 0.7
ID=$(swaymsg -t get_inputs -r 2>/dev/null | python3 -c "import json,sys; d=json.load(sys.stdin); ks=[i for i in d if i.get('type')=='keyboard']; print(ks[0]['identifier'] if ks else '')")
echo "keyboard device: $ID"
if [ -z "$ID" ]; then fail "no keyboard device in headless Sway"; exit 1; fi

echo "--- read (initial) ---"
CHECK=$("$INPUTSRC" sway --check 2>&1)
echo "$CHECK"
case "$CHECK" in *'status=supported'*'active_layout="English (US)"'*'layouts="English (US)|Arabic"'*) pass "S5 sway read: layouts English (US)|Arabic, active English (US)";; *) fail "S5 sway read unexpected";; esac

echo "--- switch next ---"
NEXT=$("$INPUTSRC" sway --next --identifier "$ID" 2>&1)
echo "$NEXT"
case "$NEXT" in *'before=0 after=1 changed=true'*'active_layout="Arabic"'*) pass "S5 sway switch: group 0 -> 1 (Arabic)";; *) fail "S5 sway switch failed";; esac
ACTIVE=$(swaymsg -t get_inputs -r 2>/dev/null | python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('xkb_active_layout_name'))")
if [ "$ACTIVE" = "Arabic" ]; then pass "S5 system state confirms active layout Arabic"; else fail "S5 system state active layout is \"$ACTIVE\""; fi

echo "--- watch external change ---"
"$INPUTSRC" sway --watch --seconds 6 > "$RT/watch.log" 2>&1 &
WPID=$!
sleep 1.0
# External change: switch back to group 0 with a raw swaymsg (not via Kibo).
swaymsg -q "input \"$ID\" xkb_switch_layout prev" >/dev/null 2>&1
sleep 1.5
# A second external change.
swaymsg -q "input \"$ID\" xkb_switch_layout next" >/dev/null 2>&1
wait $WPID 2>/dev/null
echo "watch output:"
cat "$RT/watch.log"
if grep -qE 'xkb_layout|layout' "$RT/watch.log" && grep -qE 'English|Arabic|index' "$RT/watch.log"; then
  pass "S5 sway watch: external layout changes observed as events"
else
  fail "S5 sway watch: no layout-change events observed"
fi
AFTER=$(swaymsg -t get_inputs -r 2>/dev/null | python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('xkb_active_layout_name'))")
echo "active layout after external switches: $AFTER"

echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

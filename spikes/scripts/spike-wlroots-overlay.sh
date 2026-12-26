#!/usr/bin/env bash
# Kibo Phase 0 — S1 (click without focus steal) and S4 (stays above, moves, drags)
# on wlroots (headless Sway, 1280x720) with the GTK4 + gtk4-layer-shell overlay.
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SPIKES=$ROOT/spikes
INJECT="$HOME/kibo-target-inject/debug/kibo-inject"
OVERLAY="$HOME/kibo-target-overlay/debug/kibo-overlay"
OUT=$ROOT/docs/verification/wsl-sway
LOG=$OUT/overlay-sway.log
mkdir -p "$OUT"

if [ -z "${KIBO_IN_DBUS:-}" ]; then
  export KIBO_IN_DBUS=1
  exec dbus-run-session -- bash "$0" "$@"
fi

exec > >(tee "$LOG") 2>&1

PASS=0; FAIL=0
pass() { echo "PASS $*"; PASS=$((PASS+1)); }
fail() { echo "FAIL $*"; FAIL=$((FAIL+1)); }
expect_near() { # name expected got tolerance
  local diff=$(( $2 > $3 ? $2 - $3 : $3 - $2 ))
  if [ "$diff" -le "$4" ]; then pass "$1 ($3 ~ $2)"; else fail "$1 expected≈$2 got=$3 (tol $4)"; fi
}

echo "=== Kibo Phase 0: wlroots overlay spike (S1 click + S4 above/move/drag) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "sway: $(sway --version 2>&1 | head -1)"
echo "gtk: $(pkg-config --modversion gtk4)"
echo "gtk4-layer-shell: $(pkg-config --modversion gtk4-layer-shell-0)"

RT=$(mktemp -d /tmp/kibo-rt-ovl.XXXXXX)
chmod 700 "$RT"
SWAY_PID=""; FIELD_PID=""; OV_PID=""
cleanup() {
  exec 4>&- 2>/dev/null
  [ -n "$FIELD_PID" ] && kill "$FIELD_PID" 2>/dev/null
  [ -n "$OV_PID" ] && kill "$OV_PID" 2>/dev/null
  [ -n "$SWAY_PID" ] && kill "$SWAY_PID" 2>/dev/null
  sleep 0.2
  rm -rf "$RT"
}
trap cleanup EXIT

cat > "$RT/sway.conf" <<'EOF'
xwayland disable
output * resolution 1280x720 position 0,0
EOF
env -u WAYLAND_DISPLAY -u DISPLAY -u WAYLAND_SOCKET XDG_RUNTIME_DIR="$RT" \
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$RT/sway.conf" >"$RT/sway.log" 2>&1 &
SWAY_PID=$!
WDISPLAY=""
for _ in $(seq 1 60); do
  WDISPLAY=$(basename "$(ls "$RT"/wayland-* 2>/dev/null | grep -v '\.lock$' | head -1)" 2>/dev/null)
  [ -n "$WDISPLAY" ] && break
  sleep 0.1
done
if [ -z "$WDISPLAY" ]; then echo "sway did not start"; cat "$RT/sway.log"; exit 1; fi
export XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WDISPLAY"
unset DISPLAY WAYLAND_SOCKET
export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock | head -1)
sleep 0.3
echo "wayland_display=$WAYLAND_DISPLAY"
OUTPUT_INFO=$(swaymsg -t get_outputs -r 2>/dev/null | tr '\n' ' ')
echo "sway_output: $(echo "$OUTPUT_INFO" | grep -oE '"(name|width|height)": *("?[A-Za-z0-9-]+"?)' | tr '\n' ' ')"
W=1280; H=720

bbox() { python3 "$SPIKES/harness/python/overlay_bbox.py" "$1"; }
bbox_field() { python3 - "$1" "$2" <<'PY'
import json,sys
d=json.loads(sys.argv[1])
if not d.get("found"): print(-1)
else: print(d.get(sys.argv[2],-1))
PY
}

# ---------- Start overlay ----------
mkfifo "$RT/ov.in"
XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WDISPLAY" GDK_BACKEND=wayland GTK_USE_PORTAL=0 \
  "$OVERLAY" --backend wayland --width 780 --height 300 --margin-bottom 24 --margin-side 24 \
  < "$RT/ov.in" > "$RT/ov.log" 2>&1 &
OV_PID=$!
exec 4>"$RT/ov.in"
for _ in $(seq 1 80); do grep -q "^OVERLAY ready" "$RT/ov.log" 2>/dev/null && break; sleep 0.1; done
echo "overlay log: $(grep -E '^OVERLAY (ready|unsupported|hints)' "$RT/ov.log" | head -2 | tr '\n' '|')"
if grep -q "^OVERLAY ready backend=layer-shell layer=top keyboard_mode=none" "$RT/ov.log"; then
  pass "S4 overlay created on wlr layer-shell (layer=top, keyboard_mode=none)"
else
  fail "S4 overlay did not start on layer-shell"; cat "$RT/ov.log"; exit 1
fi

# ---------- S4: initial position and size ----------
INIT=""
for _ in $(seq 1 40); do
  sleep 0.25
  grim "$RT/shot_initial.png" 2>"$RT/grim.err" || grim -o HEADLESS-1 "$RT/shot_initial.png" 2>>"$RT/grim.err"
  INIT=$(bbox "$RT/shot_initial.png" 2>/dev/null)
  case "$INIT" in *'"found": true'*) break;; esac
done
if [ ! -s "$RT/shot_initial.png" ]; then fail "S4 screenshot failed: $(cat "$RT/grim.err")"; fi
echo "screenshot initial: $INIT"
expect_near "S4 overlay x (left margin)" 24 "$(bbox_field "$INIT" x)" 3
expect_near "S4 overlay y (720-24-300)" 396 "$(bbox_field "$INIT" y)" 3
expect_near "S4 overlay width" 780 "$(bbox_field "$INIT" w)" 3
expect_near "S4 overlay height" 300 "$(bbox_field "$INIT" h)" 3

# ---------- Start field app and focus it ----------
rm -f "$RT/field.json"
XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WDISPLAY" GDK_BACKEND=wayland GTK_USE_PORTAL=0 \
  python3 "$SPIKES/harness/python/field_gtk.py" --out "$RT/field.json" --title "KiboField" \
  >"$RT/field.log" 2>&1 &
FIELD_PID=$!
for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
sleep 0.3
swaymsg -q '[title="KiboField"] focus' 2>/dev/null
for _ in $(seq 1 30); do
  [ "$(python3 -c "import json;print(json.load(open('$RT/field.json',encoding='utf-8'))['active'])")" = "True" ] && break
  sleep 0.1
done
field_state() { python3 - "$RT/field.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding='utf-8'))
print(json.dumps({"text":d.get("text",""),"active":d.get("active"),"focus_cycles":d.get("focus_cycles")},ensure_ascii=False))
PY
}
field_get() { python3 - "$RT/field.json" "$1" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding='utf-8')).get(sys.argv[2],""))
PY
}
echo "field ready: $(field_state)"

# ---------- S4: overlay stays above the focused app window ----------
sleep 0.3
grim "$RT/shot_above.png" 2>/dev/null
ABOVE=$(bbox "$RT/shot_above.png")
echo "screenshot with app window open: $ABOVE"
expect_near "S4 overlay still visible above the app window (y)" 396 "$(bbox_field "$ABOVE" y)" 3
if [ "$(field_get active)" = "True" ]; then pass "S4 app window keeps focus while overlay is visible"; else fail "S4 app window lost focus"; fi

# ---------- S1: 20 real pointer clicks on the overlay "A" key ----------
CLICK_X=$(( $(bbox_field "$ABOVE" x) + 502 ))
CLICK_Y=$(( $(bbox_field "$ABOVE" y) + 230 ))
echo "--- S1: 20 pointer clicks at ($CLICK_X,$CLICK_Y) on overlay key A ---"
CLICKS_OK=1
for i in $(seq 1 20); do
  "$INJECT" pointer-click --x "$CLICK_X" --y "$CLICK_Y" --screen-width $W --screen-height $H >/dev/null 2>>"$RT/click.err" || { CLICKS_OK=0; break; }
  sleep 0.15
done
[ "$CLICKS_OK" = "1" ] && pass "S1 20 pointer clicks sent" || { fail "S1 pointer click failed: $(tail -2 "$RT/click.err")"; }
sleep 0.5
EXPECTED=$(python3 -c "print('a'*20,end='')")
GOT=$(field_get text)
if [ "$GOT" = "$EXPECTED" ]; then pass "S1 20 clicks delivered 20x 'a' to the focused app"; else fail "S1 expected 20x 'a' got \"$GOT\" (count=$(printf '%s' "$GOT" | wc -c))"; fi
echo "S1 field state after clicks: $(field_state)"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "S1 keyboard focus stayed in the app for all 20 clicks (active=true, focus_cycles=1)"
else
  fail "S1 keyboard focus changed: $(field_state)"
fi

# ---------- S4: move with margins ----------
echo "move 60 40" >&4
for _ in $(seq 1 30); do grep -q "^OVERLAY moved mode=layer-shell side_margin=84 bottom_margin=64" "$RT/ov.log" && break; sleep 0.1; done
sleep 0.3
grim "$RT/shot_moved.png" 2>/dev/null
MOVED=$(bbox "$RT/shot_moved.png")
echo "screenshot after move 60 40: $MOVED"
expect_near "S4 moved x (+60)" 84 "$(bbox_field "$MOVED" x)" 3
expect_near "S4 moved y (720-64-300)" 356 "$(bbox_field "$MOVED" y)" 3

# ---------- S4: drag with the pointer ----------
DRAG_X=$(( $(bbox_field "$MOVED" x) + 400 ))
DRAG_Y=$(( $(bbox_field "$MOVED" y) + 275 ))
echo "--- S4: pointer drag from ($DRAG_X,$DRAG_Y) by (+40,-30), committed on release ---"
"$INJECT" pointer-drag --x1 "$DRAG_X" --y1 "$DRAG_Y" --x2 $((DRAG_X+40)) --y2 $((DRAG_Y-30)) --screen-width $W --screen-height $H 2>&1
sleep 0.6
grim "$RT/shot_dragged.png" 2>/dev/null
DRAGGED=$(bbox "$RT/shot_dragged.png")
echo "screenshot after drag: $DRAGGED"
echo "overlay drag log: $(grep -E '^OVERLAY (drag|moved)' "$RT/ov.log" | tail -6 | tr '\n' '|')"
expect_near "S4 dragged x (84+40)" 124 "$(bbox_field "$DRAGGED" x)" 4
expect_near "S4 dragged y (356-30)" 326 "$(bbox_field "$DRAGGED" y)" 4
echo "field state after drag: $(field_state)"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "S1/S4 focus stayed in the app through move and drag"
else
  fail "focus changed after move/drag: $(field_state)"
fi

echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

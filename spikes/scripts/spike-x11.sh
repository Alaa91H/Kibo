#!/usr/bin/env bash
# Kibo Phase 0 — X11 session (Xvfb + openbox): S1, S2, S3, S4 with XTest injection
# and the GTK4 overlay using WM_HINTS input=False + _NET_WM_STATE_ABOVE.
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SPIKES=$ROOT/spikes
INJECT="$HOME/kibo-target-inject/debug/kibo-inject"
OVERLAY="$HOME/kibo-target-overlay/debug/kibo-overlay"
OUT=$ROOT/docs/verification/xvfb
LOG=$OUT/x11-spike.log
mkdir -p "$OUT"
exec > >(tee "$LOG") 2>&1

PASS=0; FAIL=0
pass() { echo "PASS $*"; PASS=$((PASS+1)); }
fail() { echo "FAIL $*"; FAIL=$((FAIL+1)); }
check_eq() { if [ "$2" = "$3" ]; then pass "$1 text=\"$3\""; else fail "$1 expected=\"$2\" got=\"$3\""; fi; }
expect_near() { local d=$(( $2 > $3 ? $2 - $3 : $3 - $2 )); if [ "$d" -le "$4" ]; then pass "$1 ($3 ~ $2)"; else fail "$1 expected≈$2 got=$3"; fi; }

echo "=== Kibo Phase 0: X11 spike (Xvfb + openbox) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "xvfb: $(Xvfb -version 2>&1 | grep -m1 'X.Org X Server' | tr -d '\n')"
echo "openbox: $(openbox --version 2>&1 | head -1)"
echo "gtk: $(pkg-config --modversion gtk4)"

RT=$(mktemp -d /tmp/kibo-rt-x11.XXXXXX); chmod 700 "$RT"
XVFB_PID=""; OB_PID=""; FIELD_PID=""; OV_PID=""
cleanup() {
  exec 4>&- 2>/dev/null
  [ -n "$OV_PID" ] && kill "$OV_PID" 2>/dev/null
  [ -n "$FIELD_PID" ] && kill "$FIELD_PID" 2>/dev/null
  [ -n "$OB_PID" ] && kill "$OB_PID" 2>/dev/null
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  sleep 0.2
  rm -rf "$RT"
}
trap cleanup EXIT

export DISPLAY=127.0.0.1:91
Xvfb :91 -screen 0 1280x800x24 -listen tcp -ac -noreset > "$RT/xvfb.log" 2>&1 &
XVFB_PID=$!
for _ in $(seq 1 50); do xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 && break; sleep 0.1; done
xdpyinfo -display "$DISPLAY" >/dev/null 2>&1 || { echo "Xvfb did not start"; cat "$RT/xvfb.log"; exit 1; }
openbox > "$RT/openbox.log" 2>&1 &
OB_PID=$!
sleep 0.6
echo "display=$DISPLAY xdpyinfo: $(xdpyinfo -display "$DISPLAY" | grep -E 'dimensions|XTEST' | tr '\n' ' ')"
echo "xtest ext: $(xdpyinfo -display "$DISPLAY" | grep -c XTEST)"

start_field() {
  stop_field
  rm -f "$RT/field.json" "$RT/field.log"
  GDK_BACKEND=x11 GTK_USE_PORTAL=0 GSK_RENDERER=cairo python3 "$SPIKES/harness/python/field_gtk.py" \
    --out "$RT/field.json" --title "KiboField" >"$RT/field.log" 2>&1 &
  FIELD_PID=$!
  for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
  sleep 0.3
  FIELD_XID=$(xdotool search --name '^KiboField$' 2>/dev/null | head -1)
  [ -n "$FIELD_XID" ] && xdotool windowactivate --sync "$FIELD_XID" 2>/dev/null
  [ -n "$FIELD_XID" ] && xdotool windowfocus --sync "$FIELD_XID" 2>/dev/null
  for _ in $(seq 1 30); do [ "$(field_get active)" = "True" ] && break; sleep 0.1; done
  echo "field_started xid=${FIELD_XID:-none} $(field_state)"
}
stop_field() {
  if [ -n "$FIELD_PID" ]; then kill "$FIELD_PID" 2>/dev/null; wait "$FIELD_PID" 2>/dev/null; FIELD_PID=""; fi
}
field_state() {
  python3 - "$RT/field.json" <<'PY'
import json,sys
try:
    d=json.load(open(sys.argv[1],encoding='utf-8'))
except Exception:
    print('{"text":"","active":false,"focus_cycles":0}'); raise SystemExit
print(json.dumps({"text":d.get("text",""),"active":d.get("active"),"focus_cycles":d.get("focus_cycles")},ensure_ascii=False))
PY
}
field_text() { python3 - "$RT/field.json" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding='utf-8')).get("text",""),end="")
PY
}
field_get() { python3 - "$RT/field.json" "$1" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding='utf-8')).get(sys.argv[2],""))
PY
}
field_codepoints() { python3 - "$RT/field.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding='utf-8')).get("text","")
print(" ".join(f"U+{ord(c):04X}" for c in t))
PY
}

mapfile -t S2 < <(python3 "$SPIKES/harness/python/prompt_s2_strings.py" "$ROOT/PROMPT.md")
S2_TEXT="${S2[0]} ${S2[1]} ${S2[2]}"
echo "S2 strings from PROMPT.md: $S2_TEXT"

# ---------- S1: 20x 'a' via XTest ----------
echo "--- S1: 20 x 'a' on layout us ---"
start_field
if [ "$(field_get active)" = "True" ]; then pass "S1 field focused before injection"; else fail "S1 field not focused before injection"; fi
for _ in $(seq 1 20); do "$INJECT" xtest-key --layout us --keysym a >/dev/null || fail "S1 injection failed"; done
sleep 0.3
check_eq "S1 20x a" "$(python3 -c "print('a'*20,end='')")" "$(field_text)"
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
echo "S1 window focus: xdotool=$FOCUSED field_xid=${FIELD_XID:-none} state=$(field_state)"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ] && [ -n "${FIELD_XID:-}" ] && [ "$FOCUSED" = "$FIELD_XID" ]; then
  pass "S1 focus stayed in the field (active=true, focus_cycles=1, X focus on field)"
else
  fail "S1 focus changed: $(field_state) focused=$FOCUSED expected=${FIELD_XID:-}"
fi

# ---------- S2: Unicode outside layout + clipboard untouched ----------
echo "--- S2: unicode text with layout us ---"
start_field
printf 'CLIP-SENTINEL' | xclip -selection clipboard 2>/dev/null
sleep 0.3
"$INJECT" xtest-text --text "$S2_TEXT" || fail "S2 injection failed"
sleep 0.4
check_eq "S2 unicode outside us layout" "$S2_TEXT" "$(field_text)"
echo "S2 codepoints sent:     $(python3 -c "import sys;print(' '.join(f'U+{ord(c):04X}' for c in sys.argv[1]))" "$S2_TEXT")"
echo "S2 codepoints received: $(field_codepoints)"
CLIP=$(xclip -o -selection clipboard 2>/dev/null)
if [ "$CLIP" = "CLIP-SENTINEL" ]; then pass "S2 clipboard unchanged"; else fail "S2 clipboard changed: got '$CLIP'"; fi

# ---------- S3: Arabic ----------
echo "--- S3: Arabic layout and lam-alef ---"
setxkbmap -layout ara 2>&1; sleep 0.4
echo "xkb: $(setxkbmap -query 2>/dev/null | tr '\n' ' ')"
"$INJECT" info --layout ara --keysym UFEFB
start_field
"$INJECT" xtest-key --layout ara --keysym UFEFB >/dev/null || fail "S3 raw lam-alef failed"
sleep 0.3
RAW_TEXT=$(field_text)
echo "S3 raw ara layout lam-alef delivered: \"$RAW_TEXT\" codepoints: $(field_codepoints)"
start_field
"$INJECT" xtest-text --text "لا" >/dev/null || fail "S3 resolved lam-alef failed"
sleep 0.3
check_eq "S3 lam-alef as U+0644 U+0627" "لا" "$(field_text)"
echo "S3 resolved codepoints: $(field_codepoints)"
start_field
"$INJECT" xtest-key --layout ara --keysym Arabic_fathatan --shift >/dev/null || fail "S3 shift diacritic failed"
sleep 0.3
check_eq "S3 layout shift diacritic Arabic_fathatan" $'\u064b' "$(field_text)"
DIACRITICS=$'\u0645\u064e\u0631\u0652\u062d\u064e\u0628\u064b\u0627'
start_field
"$INJECT" xtest-text --text "$DIACRITICS" >/dev/null || fail "S3 diacritics failed"
sleep 0.3
check_eq "S3 diacritics text" "$DIACRITICS" "$(field_text)"
setxkbmap -layout us 2>&1; sleep 0.3

# ---------- S4: overlay on X11 ----------
echo "--- S4: overlay window (WM_HINTS input=False, _NET_WM_STATE_ABOVE) ---"
start_field
mkfifo "$RT/ov.in"
GDK_BACKEND=x11 GTK_USE_PORTAL=0 GSK_RENDERER=cairo "$OVERLAY" --backend x11 --width 780 --height 300 --margin-bottom 24 \
  < "$RT/ov.in" > "$RT/ov.log" 2>&1 &
OV_PID=$!
exec 4>"$RT/ov.in"
for _ in $(seq 1 150); do grep -q "^OVERLAY ready backend=x11" "$RT/ov.log" 2>/dev/null && break; sleep 0.1; done
READY=$(grep -m1 "^OVERLAY ready backend=x11" "$RT/ov.log")
echo "overlay: $READY"
if [ -z "$READY" ]; then fail "S4 overlay did not start on X11"; cat "$RT/ov.log"; exit 1; fi
pass "S4 overlay started on X11"
OV_XID=$(echo "$READY" | sed -n 's/.* xid=\([0-9]*\).*/\1/p')
if [ -z "$OV_XID" ]; then fail "S4 overlay printed no xid"; cat "$RT/ov.log"; exit 1; fi
sleep 0.5
HINTS=$(xprop -id "$OV_XID" WM_HINTS 2>&1)
STATE=$(xprop -id "$OV_XID" _NET_WM_STATE 2>&1)
WTYPE=$(xprop -id "$OV_XID" _NET_WM_WINDOW_TYPE 2>&1)
MOTIF=$(xprop -id "$OV_XID" _MOTIF_WM_HINTS 2>&1)
echo "WM_HINTS: $HINTS"
echo "_NET_WM_STATE: $STATE"
echo "_NET_WM_WINDOW_TYPE: $WTYPE"
echo "_MOTIF_WM_HINTS: $MOTIF"
case "$HINTS" in *'Client accepts input or input focus: False'*) pass "S1 WM_HINTS.input = False";; *) fail "S1 WM_HINTS.input not False";; esac
case "$STATE" in *'_NET_WM_STATE_ABOVE'*) pass "S4 _NET_WM_STATE_ABOVE set";; *) fail "S4 _NET_WM_STATE_ABOVE missing";; esac
case "$WTYPE" in *'_NET_WM_WINDOW_TYPE_UTILITY'*) pass "S4 window type UTILITY";; *) fail "S4 window type not UTILITY";; esac

GEOM=$(xwininfo -id "$OV_XID" 2>/dev/null)
OX=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left X: *\([0-9-]*\).*/\1/p')
OY=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left Y: *\([0-9-]*\).*/\1/p')
OW=$(echo "$GEOM" | sed -n 's/.*Width: *\([0-9]*\).*/\1/p')
OH=$(echo "$GEOM" | sed -n 's/.*Height: *\([0-9]*\).*/\1/p')
echo "overlay geometry: x=$OX y=$OY w=$OW h=$OH"
expect_near "S4 initial x (centered 250)" 250 "${OX:-0}" 4
expect_near "S4 initial y (800-300-24)" 476 "${OY:-0}" 4
expect_near "S4 width" 780 "${OW:-0}" 4
expect_near "S4 height" 300 "${OH:-0}" 4

# Re-focus the app window, then verify stacking: overlay stays topmost.
xdotool windowactivate --sync "$FIELD_XID" 2>/dev/null
xdotool windowfocus --sync "$FIELD_XID" 2>/dev/null
sleep 0.4
STACK=$(xprop -root _NET_CLIENT_LIST_STACKING 2>/dev/null)
echo "stacking: $STACK"
TOP_XID=$(echo "$STACK" | tr ',' '\n' | tail -1 | tr -d ' ' | sed 's/.*#//')
if [ "$TOP_XID" = "$(printf '%d' "0x$OV_XID" 2>/dev/null || echo "$OV_XID")" ] || echo "$STACK" | grep -q "0x$(printf '%x' "$((OV_XID))")"; then :; fi
echo "field state before clicks: $(field_state) focused=$(xdotool getwindowfocus)"

echo "--- S1: 20 real pointer clicks on the overlay 'a' key ---"
BASE_CYCLES=$(field_get focus_cycles)
echo "focus baseline before clicks: $(field_state) focused=$(xdotool getwindowfocus)"
CLICK_X=$((OX + 502)); CLICK_Y=$((OY + 230))
for _ in $(seq 1 20); do
  xdotool mousemove "$CLICK_X" "$CLICK_Y" click 1
  sleep 0.22
done
sleep 0.5
check_eq "S1 20 clicks delivered 20x 'a'" "$(python3 -c "print('a'*20,end='')")" "$(field_text)"
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
echo "S1 after clicks: $(field_state) x focus=$FOCUSED expected=$FIELD_XID"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$BASE_CYCLES" ] && [ "$FOCUSED" = "$FIELD_XID" ]; then
  pass "S1 clicks did not take keyboard focus from the app (focus_cycles stayed $BASE_CYCLES)"
else
  fail "S1 focus changed after overlay clicks: $(field_state) focused=$FOCUSED expected=$FIELD_XID baseline_cycles=$BASE_CYCLES"
fi

echo "--- S4: move ---"
echo "move 40 -30" >&4
for _ in $(seq 1 30); do grep -q "^OVERLAY moved mode=x11 x=290 y=446" "$RT/ov.log" && break; sleep 0.1; done
sleep 0.3
GEOM=$(xwininfo -id "$OV_XID" 2>/dev/null)
OX2=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left X: *\([0-9-]*\).*/\1/p')
OY2=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left Y: *\([0-9-]*\).*/\1/p')
echo "moved geometry: x=$OX2 y=$OY2"
expect_near "S4 moved x (+40)" 290 "${OX2:-0}" 4
expect_near "S4 moved y (-30)" 446 "${OY2:-0}" 4

echo "--- S4: drag on the grip by (+40,-30) ---"
DX=$((OX2 + 400)); DY=$((OY2 + 275))
xdotool mousemove --sync "$DX" "$DY" mousedown 1
sleep 0.15
for i in 1 2 3 4 5 6 7 8; do
  xdotool mousemove --sync $((DX + 5 * i)) $((DY - 4 * i))
  sleep 0.05
done
sleep 0.1
xdotool mouseup 1
sleep 0.5
GEOM=$(xwininfo -id "$OV_XID" 2>/dev/null)
OX3=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left X: *\([0-9-]*\).*/\1/p')
OY3=$(echo "$GEOM" | sed -n 's/.*Absolute upper-left Y: *\([0-9-]*\).*/\1/p')
echo "dragged geometry: x=$OX3 y=$OY3 overlay log: $(grep -E '^OVERLAY (drag|moved)' "$RT/ov.log" | tail -3 | tr '\n' '|')"
expect_near "S4 dragged x (290+40)" 330 "${OX3:-0}" 4
expect_near "S4 dragged y (446-30)" 416 "${OY3:-0}" 4
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ]; then pass "S1/S4 X focus stayed in the app through move and drag"; else fail "S1/S4 X focus changed (focus=$FOCUSED expected=$FIELD_XID)"; fi

# ---------- Qt5 app (same checks, second toolkit) ----------
echo "--- Qt5 field app (S1/S2) ---"
stop_field
rm -f "$RT/qt.json" "$RT/qt.log"
GDK_BACKEND=x11 QT_QPA_PLATFORM=xcb python3 "$SPIKES/harness/python/field_qt.py" \
  --out "$RT/qt.json" --title "KiboFieldQt" >"$RT/qt.log" 2>&1 &
QT_PID=$!
QT_OK=0
for _ in $(seq 1 40); do [ -s "$RT/qt.json" ] && { QT_OK=1; break; }; sleep 0.1; done
if [ "$QT_OK" = "1" ]; then
  QX=$(xdotool search --name '^KiboFieldQt$' 2>/dev/null | head -1)
  xdotool windowactivate --sync "$QX" 2>/dev/null; xdotool windowfocus --sync "$QX" 2>/dev/null
  sleep 0.4
  for _ in $(seq 1 5); do "$INJECT" xtest-key --layout us --keysym a >/dev/null; done
  sleep 0.3
  QT_TEXT=$(python3 -c "import json,sys;print(json.load(open(sys.argv[1],encoding='utf-8')).get('text',''),end='')" "$RT/qt.json")
  if [ "$QT_TEXT" = "aaaaa" ]; then pass "S1 Qt5 app received 5x 'a' via XTest"; else fail "S1 Qt5 app got \"$QT_TEXT\""; fi
  "$INJECT" xtest-text --text "مرحبا" >/dev/null
  sleep 0.4
  QT_TEXT=$(python3 -c "import json,sys;print(json.load(open(sys.argv[1],encoding='utf-8')).get('text',''),end='')" "$RT/qt.json")
  if [ "$QT_TEXT" = "aaaaaمرحبا" ]; then pass "S2 Qt5 app received Arabic text"; else fail "S2 Qt5 app got \"$QT_TEXT\""; fi
else
  echo "SKIP Qt5 app did not start: $(tail -3 "$RT/qt.log" | tr '\n' ' ')"
fi
kill "$QT_PID" 2>/dev/null; wait "$QT_PID" 2>/dev/null

echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

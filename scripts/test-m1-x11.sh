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

# ---------- helpers ----------
wait_keys() { # before_count -> echoes new count (or the old count on failure)
  local before=${1:-0}
  for _ in $(seq 1 150); do
    local now=$(grep -c '^KIBO keys_end' "$RT/kibo.log" 2>/dev/null || true)
    if [ "${now:-0}" -gt "$before" ]; then echo "$now"; return 0; fi
    sleep 0.1
  done
  echo "$before"
  return 1
}
geom() { python3 "$ROOT/scripts/m1-geom.py" "$RT/kibo.log" "$@"; }
meta_shift() { geom meta | cut -d'|' -f3; }
wait_log() { # pattern [tries] -> 0 when the log contains a matching line
  local pat=$1 tries=${2:-60}
  for _ in $(seq 1 "$tries"); do
    grep -q "$pat" "$RT/kibo.log" 2>/dev/null && return 0
    sleep 0.1
  done
  return 1
}
field_get() { python3 - "$RT/field.json" "$1" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding="utf-8")).get(sys.argv[2],""))
PY
}
field_len() { python3 - "$RT/field.json" <<'PY'
import json,sys
print(len(json.load(open(sys.argv[1],encoding="utf-8")).get("text","")))
PY
}
wait_field() { # expected -> 0 when the field text equals expected
  local want=$1
  for _ in $(seq 1 80); do
    [ "$(field_get text)" = "$want" ] && return 0
    sleep 0.1
  done
  return 1
}
refresh_origin() { # re-read the window top-left; Openbox can move the window when it grows
  local ax ay
  ax=$(xwininfo -id "$OV_XID" 2>/dev/null | awk '/Absolute upper-left X:/ {print $4; exit}')
  ay=$(xwininfo -id "$OV_XID" 2>/dev/null | awk '/Absolute upper-left Y:/ {print $4; exit}')
  [ -n "$ax" ] && OX=$ax
  [ -n "$ay" ] && OY=$ay
  return 0
}
click_key() { # row col
  local line x y
  line=$(geom key "$1" "$2") || { fail "no geometry for key $1,$2"; return 1; }
  x=$(echo "$line" | cut -d'|' -f2); y=$(echo "$line" | cut -d'|' -f3)
  refresh_origin
  xdotool mousemove $((OX + x)) $((OY + y)) click 1
}
click_button() { # name
  local line x y
  line=$(geom button "$1") || { fail "no geometry for button $1"; return 1; }
  x=$(echo "$line" | cut -d'|' -f1); y=$(echo "$line" | cut -d'|' -f2)
  refresh_origin
  xdotool mousemove $((OX + x)) $((OY + y)) click 1
}
click_label() { # label -> clicks the key with that label
  local line row col
  line=$(geom find "$1") || { fail "no geometry for key label $1"; return 1; }
  row=$(echo "$line" | cut -d'|' -f1); col=$(echo "$line" | cut -d'|' -f2)
  click_key "$row" "$col"
}
win_geometry() { # xid -> sets GX0 GY0 GW GH
  local g
  g=$(xwininfo -id "$1" 2>/dev/null)
  GX0=$(echo "$g" | sed -n 's/.*Absolute upper-left X: *\([0-9-]*\).*/\1/p')
  GY0=$(echo "$g" | sed -n 's/.*Absolute upper-left Y: *\([0-9-]*\).*/\1/p')
  GW=$(echo "$g" | sed -n 's/.*Width: *\([0-9]*\).*/\1/p')
  GH=$(echo "$g" | sed -n 's/.*Height: *\([0-9]*\).*/\1/p')
}

# ---------- Field app ----------
echo "--- start field app ---"
GDK_BACKEND=x11 GTK_USE_PORTAL=0 GSK_RENDERER=cairo python3 "$SPIKES/harness/python/field_gtk.py" \
  --out "$RT/field.json" --title "KiboField" >"$RT/field.log" 2>&1 &
FIELD_PID=$!
for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
sleep 0.3
FIELD_XID=$(xdotool search --name '^KiboField$' 2>/dev/null | head -1)
[ -n "$FIELD_XID" ] && xdotool windowactivate --sync "$FIELD_XID" 2>/dev/null
[ -n "$FIELD_XID" ] && xdotool windowfocus --sync "$FIELD_XID" 2>/dev/null
for _ in $(seq 1 30); do [ "$(field_get active)" = "True" ] && break; sleep 0.1; done
echo "field: xid=${FIELD_XID:-none} active=$(field_get active) cycles=$(field_get focus_cycles)"
[ "$(field_get active)" = "True" ] && pass "field app focused before keyboard starts" || fail "field app not focused"

# ---------- Launch kibo (X11) ----------
echo "--- start kibo --test-io (X11) ---"
GDK_BACKEND=x11 GTK_USE_PORTAL=0 GSK_RENDERER=cairo "$KIBO" --test-io < /dev/null > "$RT/kibo.log" 2>&1 &
KIBO_PID=$!
for _ in $(seq 1 150); do grep -q '^KIBO x11 xid=' "$RT/kibo.log" 2>/dev/null && break; sleep 0.1; done
READY=$(grep -m1 '^KIBO ready' "$RT/kibo.log" 2>/dev/null)
echo "kibo: $READY"
if echo "$READY" | grep -q '^KIBO ready backend=x11-xtest layout=us layout_name="English (US)"' && echo "$READY" | grep -q 'input_source="X11 XKB"'; then
  pass "ready: backend=x11-xtest, layout=us (English (US)), input_source=X11 XKB"
else
  fail "ready line unexpected"; sed -n '1,20p' "$RT/kibo.log"
fi
if echo "$READY" | grep -q 'clipboard=x11-xfixes'; then
  pass "ready: clipboard watcher active (clipboard=x11-xfixes)"
else
  fail "ready line missing clipboard=x11-xfixes: $READY"
fi
if wait_log '^KIBO config warnings=1 fields=translation.target$' 40; then
  pass "config: invalid value translation.target=arabic reported (warnings=1 fields=translation.target)"
else
  fail "config warning line missing: $(grep '^KIBO config' "$RT/kibo.log" | head -2)"
fi
X11LINE=$(grep -m1 '^KIBO x11 xid=' "$RT/kibo.log")
echo "x11 line: $X11LINE"
OV_XID=$(echo "$X11LINE" | sed -n 's/.* xid=\([0-9]*\).*/\1/p')
LOG_X=$(echo "$X11LINE" | sed -n 's/.* x=\([0-9-]*\) y=.*/\1/p')
LOG_Y=$(echo "$X11LINE" | sed -n 's/.* y=\([0-9-]*\) size=.*/\1/p')
LOG_SIZE=$(echo "$X11LINE" | sed -n 's/.* size=\([0-9]*x[0-9]*\).*/\1/p')
if [ -z "$OV_XID" ]; then fail "no xid in KIBO x11 line"; sed -n '1,30p' "$RT/kibo.log"; exit 1; fi
for _ in $(seq 1 100); do
  N=$(grep -c '^KIBO keys_end' "$RT/kibo.log" 2>/dev/null || true)
  [ "${N:-0}" -ge 1 ] && break
  sleep 0.1
done
sleep 0.5
win_geometry "$OV_XID"
OX=$GX0; OY=$GY0
echo "window geometry: x=$OX y=$OY w=$GW h=$GH (logged x=$LOG_X y=$LOG_Y size=$LOG_SIZE)"
expect_near "window x matches placement log" "$LOG_X" "$OX" 4
expect_near "window y matches placement log" "$LOG_Y" "$OY" 4
[ "${GW}x${GH}" = "${LOG_X:+$LOG_SIZE}" ] && pass "window size matches geometry log ($LOG_SIZE)" || fail "window size ${GW}x${GH} != logged $LOG_SIZE"
META=$(geom meta); echo "meta0: $META"
IFS='|' read -r M_LAYOUT M_NAME M_SHIFT M_W M_H <<< "$META"
if [ "$M_LAYOUT" = "us" ] && [ "$M_NAME" = "English (US)" ] && [ "$M_SHIFT" = "0" ]; then
  pass "initial rows: layout=us name=\"English (US)\" shift=0"
else
  fail "initial meta unexpected: $META"
fi
[ "$(geom key 1 0 | cut -d'|' -f1)" = "a" ] && pass "us row1 col0 = a" || fail "us row1 col0 label: $(geom key 1 0)"

# ---------- X11 hints ----------
echo "--- X11 hints ---"
HINTS=$(xprop -id "$OV_XID" WM_HINTS 2>&1)
STATE=$(xprop -id "$OV_XID" _NET_WM_STATE 2>&1)
WTYPE=$(xprop -id "$OV_XID" _NET_WM_WINDOW_TYPE 2>&1)
echo "WM_HINTS: $HINTS"
echo "_NET_WM_STATE: $STATE"
echo "_NET_WM_WINDOW_TYPE: $WTYPE"
case "$HINTS" in *'Client accepts input or input focus: False'*) pass "WM_HINTS.input = False";; *) fail "WM_HINTS.input not False";; esac
case "$STATE" in *'_NET_WM_STATE_ABOVE'*) pass "_NET_WM_STATE_ABOVE set";; *) fail "_NET_WM_STATE_ABOVE missing";; esac
case "$WTYPE" in *'_NET_WM_WINDOW_TYPE_UTILITY'*) pass "window type UTILITY";; *) fail "window type not UTILITY";; esac

# ---------- Focus restoration after the keyboard maps ----------
echo "--- focus restored automatically after keyboard map ---"
RESTORED=0
for _ in $(seq 1 40); do
  [ "$(xdotool getwindowfocus 2>/dev/null)" = "$FIELD_XID" ] && { RESTORED=1; break; }
  sleep 0.1
done
sleep 0.3
if grep -q '^KIBO x11 focus_restored window=' "$RT/kibo.log"; then pass "Kibo requested the previous window back ($(grep -m1 '^KIBO x11 focus_restored' "$RT/kibo.log"))"; else fail "no KIBO x11 focus_restored log"; fi
if [ "$RESTORED" = "1" ] && [ "$(field_get active)" = "True" ]; then pass "first map focus went back to the app automatically (no manual refocus)"; else fail "focus not restored automatically: xfocus=$(xdotool getwindowfocus) active=$(field_get active)"; fi
BASE_CYCLES=$(field_get focus_cycles)
echo "focus baseline after restore: active=$(field_get active) cycles=$BASE_CYCLES xfocus=$(xdotool getwindowfocus 2>/dev/null) expected=$FIELD_XID"

# ---------- 20 pointer clicks on 'a' ----------
echo "--- 20 real pointer clicks on 'a' (row1 col0) ---"
for _ in $(seq 1 20); do click_key 1 0; sleep 0.22; done
sleep 0.5
EXP=$(python3 -c 'print("a"*20,end="")')
if wait_field "$EXP"; then pass "20 real pointer clicks typed 20x 'a' into the focused app"; else fail "expected 20x a got \"$(field_get text)\" (len $(field_get text | wc -c))"; fi
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$BASE_CYCLES" ] && [ "$FOCUSED" = "$FIELD_XID" ]; then
  pass "clicks did not take keyboard focus from the app (focus_cycles stayed $BASE_CYCLES, X focus on field)"
else
  fail "focus changed after clicks: $(field_get active) cycles=$(field_get focus_cycles)/$BASE_CYCLES xfocus=$FOCUSED expected=$FIELD_XID"
fi

echo "--- Shift latch -> A ---"
click_key 2 0
N=$(wait_keys "$N") || fail "no geometry block after Shift"
echo "meta shift: $(geom meta)"
if [ "$(meta_shift)" = "1" ]; then pass "Shift click latches shift (geometry shift=1)"; else fail "shift not latched: $(geom meta)"; fi
[ "$(geom key 1 0 | cut -d'|' -f1)" = "A" ] && pass "row1 col0 label is A at shift level" || fail "shift label row1 col0: $(geom key 1 0)"
click_key 1 0
N=$(wait_keys "$N") || fail "no geometry block after shifted key"
if [ "$(meta_shift)" = "0" ]; then pass "shift resets after one shifted key"; else fail "shift did not reset: $(geom meta)"; fi
EXP=$(python3 -c 'print("a"*20 + "A", end="")')
if wait_field "$EXP"; then pass "shifted key typed 'A'"; else fail "expected 20a+A got \"$(field_get text)\""; fi

echo "--- Backspace and Enter ---"
click_key 2 12
EXP=$(python3 -c 'print("a"*20,end="")')
if wait_field "$EXP"; then pass "Backspace removed the last character"; else fail "after backspace expected 20a got \"$(field_get text)\""; fi
wait_log '^KIBO key control=backspace injected=true' && pass "Backspace sent as key event (control=backspace)" || fail "no backspace control log"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
click_key 3 3
ACT_OK=0
for _ in $(seq 1 40); do
  ACT=$(field_get activations)
  if [ "${ACT:-0}" -gt "$ACT0" ]; then ACT_OK=1; break; fi
  sleep 0.1
done
[ "$ACT_OK" = "1" ] && pass "Enter was delivered as Return to the GTK app (Entry activate fired: $ACT0 -> $ACT)" || fail "Enter not delivered (activations stayed $ACT0)"
wait_log '^KIBO key control=enter injected=true' && pass "Enter sent as key event (control=enter)" || fail "no enter control log"

echo "--- Left, Right and Delete on plain Latin text ---"
L=$(geom find "←") || fail "Left arrow key not in geometry"
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
wait_log '^KIBO key control=left injected=true' && pass "Left sent as key event (control=left)" || fail "no left control log"
R=$(geom find "→") || fail "Right arrow key not in geometry"
click_key "$(echo "$R" | cut -d'|' -f1)" "$(echo "$R" | cut -d'|' -f2)"
wait_log '^KIBO key control=right injected=true' && pass "Right sent as key event (control=right)" || fail "no right control log"
click_key 0 0
EXP_R=$(python3 -c 'print("a"*20 + "q", end="")')
if wait_field "$EXP_R"; then pass "Left then Right left the cursor at the end (the next key was appended after the 20 letters)"; else fail "Left/Right on plain text failed: got \"$(field_get text)\""; fi
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
DELK=$(geom find "⌦") || fail "Delete key not in geometry"
click_key "$(echo "$DELK" | cut -d'|' -f1)" "$(echo "$DELK" | cut -d'|' -f2)"
EXP=$(python3 -c 'print("a"*20, end="")')
if wait_field "$EXP"; then pass "Left then Delete removed the last character"; else fail "Left/Delete on plain text failed: got \"$(field_get text)\""; fi
wait_log '^KIBO key control=delete injected=true' && pass "Delete sent as key event (control=delete)" || fail "no delete control log"

echo "--- drag grip by (+40,-30) ---"
G=$(geom button grip); GX=$(echo "$G" | cut -d'|' -f1); GY=$(echo "$G" | cut -d'|' -f2)
DX=$((OX + GX)); DY=$((OY + GY))
xdotool mousemove --sync "$DX" "$DY" mousedown 1
sleep 0.15
for i in 1 2 3 4 5 6 7 8; do
  xdotool mousemove --sync $((DX + 5 * i)) $((DY - 4 * i))
  sleep 0.05
done
sleep 0.1
xdotool mouseup 1
sleep 0.6
MV=$(grep -m1 '^KIBO moved' "$RT/kibo.log"); echo "move log: $MV"
if [ -n "$MV" ]; then pass "grip drag moved the X11 window ($MV)"; else fail "no KIBO moved log after drag"; fi
win_geometry "$OV_XID"
expect_near "dragged window x (+40)" $((OX + 40)) "$GX0" 4
expect_near "dragged window y (-30)" $((OY - 30)) "$GY0" 4
OX=$GX0; OY=$GY0
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ]; then pass "X focus stayed in the app through drag"; else fail "X focus changed after drag: $FOCUSED expected=$FIELD_XID"; fi

echo "--- layout switch ends the tracked word (suggestions) ---"
click_label "."
sleep 0.15
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
TXT_L=$(field_get text)
ACCEPTS0=$(grep -c '^KIBO suggest accept' "$RT/kibo.log" || true)
click_button lang
for _ in $(seq 1 60); do grep -q '^KIBO layout switched' "$RT/kibo.log" && break; sleep 0.1; done
SW=$(grep -m1 '^KIBO layout switched' "$RT/kibo.log"); echo "switch log: $SW"
if echo "$SW" | grep -q 'name="Arabic" xkb=ara via="X11 XKB"'; then pass "language button switched the XKB group via X11 (name=Arabic, xkb=ara)"; else fail "layout switch log unexpected: $SW"; fi
N=$(wait_keys "$N") || fail "no geometry block after layout switch"
META=$(geom meta); echo "meta ara: $META"
if [ "$(echo "$META" | cut -d'|' -f1)" = "ara" ] && [ "$(meta_shift)" = "0" ]; then pass "rows rebuilt from the Arabic layout (layout=ara shift=0)"; else fail "Arabic meta unexpected: $META"; fi
[ "$(geom key 0 0 | cut -d'|' -f1)" = "ض" ] && pass "ara row0 col0 = ض" || fail "ara row0 col0 label: $(geom key 0 0)"
[ "$(geom key 1 0 | cut -d'|' -f1)" = "ش" ] && pass "ara row1 col0 = ش" || fail "ara row1 col0 label: $(geom key 1 0)"
click_button sugg0
sleep 0.4
ACCEPTS1=$(grep -c '^KIBO suggest accept' "$RT/kibo.log" || true)
if [ "$(field_get text)" = "$TXT_L" ] && [ "$ACCEPTS1" = "$ACCEPTS0" ]; then pass "X11: switching the layout ended the tracked word (stale English suggestion injected nothing)"; else fail "X11 stale suggestion after layout switch: field=\"$(field_get text)\" expected \"$TXT_L\"; accepts $ACCEPTS0->$ACCEPTS1"; fi
# Clear the four typed characters (. h e l) so the Arabic checks start from the same field text.
for _ in 1 2 3 4; do click_label "⌫"; sleep 0.12; done

echo "--- lam-alef key ---"
LA=$(geom find "لا") || { fail "lam-alef key not found in geometry"; LA="0|0"; }
LA_ROW=$(echo "$LA" | cut -d'|' -f1); LA_COL=$(echo "$LA" | cut -d'|' -f2)
echo "lam-alef at row=$LA_ROW col=$LA_COL"
click_key "$LA_ROW" "$LA_COL"
EXP=$(python3 -c 'print("a"*20 + "\u0644\u0627", end="")')
if wait_field "$EXP"; then pass "lam-alef key typed U+0644 U+0627 (not U+FEFB)"; else fail "expected 20a+lam-alef got \"$(field_get text)\""; fi
wait_log '^KIBO key label="لا" text="لا" codepoints=U+0644,U+0627 injected=true' && pass "key log confirms codepoints=U+0644,U+0627" || fail "lam-alef key log missing"

echo "--- Arabic Shift -> fatha ---"
click_key 2 0
N=$(wait_keys "$N") || fail "no geometry block after Arabic Shift"
SH=$(geom key 0 0 | cut -d'|' -f1)
echo "ara shift row0 col0 label=$SH meta=$(geom meta)"
if [ "$(meta_shift)" = "1" ] && [ "$SH" = "◌َ" ]; then pass "Arabic shift level shows fatha with dotted circle (◌َ)"; else fail "Arabic shift key label unexpected: $SH"; fi
click_key 0 0
N=$(wait_keys "$N") || fail "no geometry block after fatha key"
EXP=$(python3 -c 'print("a"*20 + "\u0644\u0627\u064e", end="")')
if wait_field "$EXP"; then pass "shifted Arabic key typed fatha U+064E"; else fail "expected 20a+[0644,0627,064E], got \"$(field_get text)\""; fi
wait_log 'codepoints=U+064E injected=true' && pass "key log confirms fatha codepoint U+064E" || fail "fatha key log missing"
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$(field_get active)" = "True" ] && [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get focus_cycles)" = "$BASE_CYCLES" ]; then
  pass "focus stayed in the app through Arabic typing (focus_cycles=$BASE_CYCLES, X focus on field)"
else
  fail "focus changed: $(field_get active) cycles=$(field_get focus_cycles)/$BASE_CYCLES xfocus=$FOCUSED"
fi

echo "--- remote commands hide, show, quit ---"
"$KIBO" hide > "$RT/hide.out" 2>&1
sleep 0.8
MAP=$(xwininfo -id "$OV_XID" 2>/dev/null | sed -n 's/.*Map State: *//p')
echo "map state after hide: $MAP"
[ "$MAP" = "IsUnMapped" ] && pass "remote 'kibo hide' unmapped the keyboard window" || fail "map state after hide: $MAP"
"$KIBO" show > "$RT/show.out" 2>&1
VIEW=""
for _ in $(seq 1 60); do
  VIEW=$(xwininfo -id "$OV_XID" 2>/dev/null | sed -n 's/.*Map State: *//p')
  [ "$VIEW" = "IsViewable" ] && break
  sleep 0.1
done
sleep 0.6
[ "$VIEW" = "IsViewable" ] && pass "remote 'kibo show' mapped the keyboard window again (single instance)" || fail "map state after show: $VIEW"
win_geometry "$OV_XID"
if [ "$GX0" = "$OX" ] && [ "$GY0" = "$OY" ] && [ "$GW" = "$M_W" ]; then
  pass "hide/show kept the dragged window position ($OX,$OY) and size (${GW}x${GH})"
else
  fail "hide/show lost the dragged position: got ($GX0,$GY0) expected ($OX,$OY)"
fi
XF=$(xdotool getwindowfocus 2>/dev/null)
if [ "$XF" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ]; then
  pass "after hide/show the app still has focus (restored automatically)"
else
  fail "focus after hide/show: xfocus=$XF expected=$FIELD_XID active=$(field_get active)"
fi
# No focus steal after re-map: clicking a key must type into the app and keep its focus.
post_show_cycles=$(field_get focus_cycles)
before_text=$(field_get text)
click_key 0 0
EXP_POST=$(python3 -c 'import sys; print(sys.argv[1] + "\u0636", end="")' "$before_text")
if wait_field "$EXP_POST"; then pass "after hide/show a key click typed ض into the app"; else fail "after hide/show typing failed: got \"$(field_get text)\" expected \"$EXP_POST\""; fi
XF=$(xdotool getwindowfocus 2>/dev/null)
if [ "$XF" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$post_show_cycles" ]; then
  pass "after hide/show clicks do not take focus (focus_cycles stayed $post_show_cycles)"
else
  fail "focus changed after hide/show click: xfocus=$XF active=$(field_get active) cycles=$(field_get focus_cycles)/$post_show_cycles"
fi
echo "--- translation panel (free online service, local mock) ---"
TR_CYCLES=$(field_get focus_cycles)
TXT0=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after translate button"
grep -q '^KIBO translate panel=open' "$RT/kibo.log" && pass "translate button opens the translation panel" || fail "no panel=open log"
for LAB in م ر ح ب ا; do click_label "$LAB"; sleep 0.15; done
click_label "⇧"
N=$(wait_keys "$N") || fail "no geometry block after Shift in panel"
SH_P=$(geom key 0 0 | cut -d'|' -f1)
if [ "$(meta_shift)" = "1" ] && [ "$SH_P" = "◌َ" ]; then pass "X11: Shift while the panel is open latches and shows the fatha key"; else fail "X11 Shift in panel failed: meta=$(geom meta) key00=$SH_P"; fi
click_key 0 0
N=$(wait_keys "$N") || fail "no geometry block after shifted panel key"
if [ "$(meta_shift)" = "0" ]; then pass "X11: Shift resets after one shifted panel key"; else fail "X11 shift did not reset in panel: $(geom meta)"; fi
if [ "$(field_get text)" = "$TXT0" ]; then pass "keys clicked while the panel is open type into the panel, not the app"; else fail "panel typing leaked into the app: got \"$(field_get text)\""; fi
ACT_P0=$(field_get activations); [ -n "$ACT_P0" ] || ACT_P0=0
ENT=$(geom find "⏎") || fail "Enter key not in geometry"
click_key "$(echo "$ENT" | cut -d'|' -f1)" "$(echo "$ENT" | cut -d'|' -f2)"
grep -q '^KIBO translate start provider=libretranslate chars=6' "$RT/kibo.log" && pass "Enter in the panel starts one translation request (provider=libretranslate, chars=6)" || fail "no translate start log: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
TR_OK=0
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=ar target=en chars=16 inserted=true' "$RT/kibo.log" && { TR_OK=1; break; }; sleep 0.1; done
[ "$TR_OK" = "1" ] && pass "mock service result (source=ar, target=en) was inserted into the focused app" || fail "translate did not finish: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
EXP_TR=$(python3 -c 'import sys; print(sys.argv[1] + "EN<\u0645\u0631\u062d\u0628\u0627\u064e>|en|ar", end="")' "$TXT0")
if wait_field "$EXP_TR"; then pass "translated text appeared in the focused app after the existing text"; else fail "field text after translate: got \"$(field_get text)\" expected \"$EXP_TR\""; fi
if [ "$(field_get activations)" = "$ACT_P0" ]; then pass "panel Enter did not send Return to the app (activations stayed $ACT_P0)"; else fail "panel Enter reached the app (activations $ACT_P0 -> $(field_get activations))"; fi
if python3 - "$RT/tr_requests.jsonl" <<'PY'
import json,sys
lines=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
last=lines[-1]
assert last["path"]=="/translate", last
body=last["body"]
assert body=={"q":"م\u0631\u062d\u0628\u0627\u064e","source":"ar","target":"en","format":"text"}, body
PY
then pass "translation request carried q=مرحبا with the shifted fatha, source=ar (auto-detected), target=en"; else fail "translation request unexpected: $(tail -1 "$RT/tr_requests.jsonl" 2>/dev/null)"; fi
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$TR_CYCLES" ]; then pass "window focus stayed in the app through the translation panel (focus_cycles=$TR_CYCLES)"; else fail "focus changed during translation: xfocus=$FOCUSED active=$(field_get active) cycles=$(field_get focus_cycles)/$TR_CYCLES"; fi
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing the panel"
grep -q '^KIBO translate panel=closed' "$RT/kibo.log" && pass "translate button closes the translation panel" || fail "no panel=closed log"
click_key 0 0
EXP_CLOSE=$(python3 -c 'import sys; print(sys.argv[1] + "\u0636", end="")' "$EXP_TR")
if wait_field "$EXP_CLOSE"; then pass "after closing the panel, key clicks inject into the app again"; else fail "injection after closing panel failed: got \"$(field_get text)\" expected \"$EXP_CLOSE\""; fi

echo "--- translation target picker and swap error (X11) ---"
TXT_TR=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after reopening panel for target"
click_button tr_target
N=$(wait_keys "$N") || fail "no geometry block after target button"
[ "$(geom page)" = "languages" ] && pass "X11: target button opens the language page" || fail "X11 page after target button: $(geom page)"
FR=$(geom find "French") || fail "X11 French language key not in geometry"
click_key "$(echo "$FR" | cut -d'|' -f1)" "$(echo "$FR" | cut -d'|' -f2)"
N=$(wait_keys "$N") || fail "no geometry block after picking French"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate target=fr saved=true' "$RT/kibo.log"; then pass "X11: picking French sets target=fr, saves it and returns to the key rows"; else fail "X11 target pick failed: page=$(geom page) log=$(grep '^KIBO translate target' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["target"]=="fr", t
assert t["provider"]=="libretranslate" and t["network_consent"] is True, t
PY
then pass "X11: target fr is persisted in config.json without losing provider settings"; else fail "X11 config.json after target pick: $(cat "$RT/config/kibo/config.json")"; fi
click_button tr_source
N=$(wait_keys "$N") || fail "no geometry block after source button"
[ "$(geom page)" = "languages" ] && geom find "Auto" > /dev/null && pass "X11: source button opens the language page with an Auto key" || fail "X11 source page unexpected: page=$(geom page)"
SP=$(geom find "Spanish") || fail "X11 Spanish language key not in geometry"
click_key "$(echo "$SP" | cut -d'|' -f1)" "$(echo "$SP" | cut -d'|' -f2)"
N=$(wait_keys "$N") || fail "no geometry block after picking Spanish source"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate source=es saved=true' "$RT/kibo.log"; then pass "X11: picking Spanish sets source=es, saves it and returns to the key rows"; else fail "X11 source pick failed: page=$(geom page) log=$(grep '^KIBO translate source' "$RT/kibo.log" | tail -1)"; fi
click_button tr_source
N=$(wait_keys "$N") || fail "no geometry block after source button (Auto)"
click_label "Auto"
N=$(wait_keys "$N") || fail "no geometry block after picking Auto source"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="auto" and t["target"]=="fr", t
PY
then pass "X11: picking Auto restores and persists source=auto"; else fail "X11 config.json after Auto pick: $(cat "$RT/config/kibo/config.json")"; fi
click_button tr_swap
grep -q '^KIBO translate swap_failed error="source unknown"' "$RT/kibo.log" && pass "X11: swapping with an empty buffer and auto source fails with a clear reason" || fail "X11 swap error log: $(grep '^KIBO translate swap' "$RT/kibo.log" | tail -2)"
if [ "$(field_get text)" = "$TXT_TR" ]; then pass "X11: failed swap injected nothing into the app"; else fail "X11 failed swap changed the field: got \"$(field_get text)\""; fi
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing panel (target test)"

echo "--- word suggestions (X11, Arabic layout) ---"
TXT_SUG=$(field_get text)
for LAB in م ر ح; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
EXP_SUG=$(python3 -c 'import sys; print(sys.argv[1] + "\u0645\u0631\u062d\u0628\u0627", end="")' "$TXT_SUG")
if wait_field "$EXP_SUG"; then pass "X11: accepting suggestion 0 completed 'مرح' -> 'مرحبا' in the app"; else fail "X11 suggestion accept failed: got \"$(field_get text)\" expected \"$EXP_SUG\""; fi
wait_log '^KIBO suggest accept word="مرحبا" chars=2 inserted=true' && pass "X11: Arabic suggestion acceptance is logged (word=مرحبا, 2 chars inserted)" || fail "X11 no suggest accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
echo "--- hamza-insensitive Arabic suggestion (X11) ---"
click_label "."
sleep 0.15
for LAB in ا ن; do click_label "$LAB"; sleep 0.15; done
TXT_HAMZA_BASE=$(field_get text)
for _ in $(seq 1 40); do
  TXT_HAMZA_BASE=$(field_get text)
  case "$TXT_HAMZA_BASE" in *"ان") break;; esac
  sleep 0.1
done
# Add a fatha (Shift + row0 col0) so the typed prefix is 3 characters long.
click_label "⇧"
N=$(wait_keys "$N") || fail "no geometry block after Shift (hamza test)"
click_key 0 0
N=$(wait_keys "$N") || fail "no geometry block after fatha (hamza test)"
TXT_HAMZA=$(python3 -c 'import sys; print(sys.argv[1] + "\u064e", end="")' "$TXT_HAMZA_BASE")
if ! wait_field "$TXT_HAMZA"; then fail "fatha not typed before the hamza accept: got \"$(field_get text)\""; fi
click_button sugg0
EXP_HAMZA=$(python3 -c 'import sys; print(sys.argv[1][:-2] + "\u0623\u0646\u0627", end="")' "$TXT_HAMZA_BASE")
if wait_field "$EXP_HAMZA"; then pass "X11: hamza-insensitive suggestion 'انَ' (fatha included) -> slot 0 'أنا' replaced all 3 typed characters"; else fail "X11 hamza suggestion failed: got \"$(field_get text)\" expected \"$EXP_HAMZA\""; fi
wait_log '^KIBO suggest accept word="أنا" chars=3 inserted=true' && pass "X11: 'أنا' accept logged (word=أنا, 3 chars replaced)" || fail "X11 no أنا accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"

echo "--- 123/symbols, emoji and clipboard pages ---"
PAGE_CYCLES=$(field_get focus_cycles)
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after clip button"
if [ "$(geom page)" = "clipboard" ]; then pass "clipboard button opens the history page (page=clipboard)"; else fail "page after clip click: $(geom page)"; fi
printf 'Xclip سلام' | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip failed: $(tail -1 "$RT/xclip.err")"
CLIP_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=10 entries=1' "$RT/kibo.log" && { CLIP_OK=1; break; }; sleep 0.1; done
[ "$CLIP_OK" = "1" ] && pass "clipboard watcher reported 'Xclip سلام' (chars=10 entries=1)" || fail "no clipboard text log: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
N=$(wait_keys "$N") || fail "no geometry block after clipboard text arrived"
CL=$(geom find "Xclip سلام") || fail "clipboard entry not found in geometry"
before_text=$(field_get text)
click_key "$(echo "$CL" | cut -d'|' -f1)" "$(echo "$CL" | cut -d'|' -f2)"
EXP_P=$(python3 -c 'import sys; print(sys.argv[1] + sys.argv[2], end="")' "$before_text" "Xclip سلام")
if wait_field "$EXP_P"; then pass "clicking the clipboard entry typed 'Xclip سلام' into the app"; else fail "clipboard entry paste failed: got \"$(field_get text)\""; fi
echo "--- clipboard errors (oversized, INCR) and recovery ---"
BIG=$(python3 -c 'print("y"*2500, end="")')
printf '%s' "$BIG" | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip big text failed"
BIG_ERR=0
for _ in $(seq 1 80); do grep -q '^KIBO clipboard error=.*too large.*2500' "$RT/kibo.log" && { BIG_ERR=1; break; }; sleep 0.1; done
[ "$BIG_ERR" = "1" ] && pass "oversized clipboard text (2500 chars) refused with an honest error (limit 2000)" || fail "no too-large error: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
python3 -c 'print("z"*1200000, end="")' | xclip -selection clipboard -loops 3 2>>"$RT/xclip.err" || fail "xclip 1.2 MB text failed"
INCR_OK=0
for _ in $(seq 1 80); do grep -q '^KIBO clipboard error=.*INCR' "$RT/kibo.log" && { INCR_OK=1; break; }; sleep 0.1; done
[ "$INCR_OK" = "1" ] && pass "large clipboard transfer (1.2 MB, INCR) refused with an explicit INCR error" || fail "no INCR error logged: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -3)"
# Stop the large xclip owner first; the watcher must recover on a clean copy.
pkill -x xclip 2>/dev/null || true
sleep 0.5
printf 'line1\nline2' | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip multi-line failed"
ML=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=11 entries=2' "$RT/kibo.log" && { ML=1; break; }; sleep 0.1; done
[ "$ML" = "1" ] && pass "watcher recovered after the errors: multi-line copy stored (entries=2)" || fail "multi-line copy not reported: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -3)"
N=$(wait_keys "$N") || fail "no geometry block after multi-line entry"
MLG=$(geom find "line1 line2") || fail "multi-line entry not in geometry"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
click_key "$(echo "$MLG" | cut -d'|' -f1)" "$(echo "$MLG" | cut -d'|' -f2)"
EXP_ML=$(python3 -c 'import sys; print(sys.argv[1] + "line1line2", end="")' "$EXP_P")
if wait_field "$EXP_ML"; then pass "multi-line entry typed both lines (line1, Enter, line2)"; else fail "multi-line typing failed: got \"$(field_get text)\""; fi
ACT1=0
for _ in $(seq 1 40); do ACT=$(field_get activations); [ "${ACT:-0}" -gt "$ACT0" ] && { ACT1=1; break; }; sleep 0.1; done
[ "$ACT1" = "1" ] && pass "multi-line entry sent Enter between the lines (activations $ACT0 -> $ACT)" || fail "no Enter activation for multi-line entry (stayed $ACT0)"
EXP_P="$EXP_ML"
echo "--- long clipboard entry (300 chars) is typed in the background ---"
LONG=$(python3 -c 'print("\u0645\u0631\u062d\u0628\u0627" * 60, end="")')
printf '%s' "$LONG" | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip long text failed"
LG=0
for _ in $(seq 1 80); do grep -q '^KIBO clipboard text chars=300 entries=3' "$RT/kibo.log" && { LG=1; break; }; sleep 0.1; done
[ "$LG" = "1" ] && pass "long clipboard entry stored (chars=300 entries=3)" || fail "long clipboard entry not reported: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
N=$(wait_keys "$N") || fail "no geometry block after long clipboard entry"
EXP_LONG=$(python3 -c 'import sys; print(sys.argv[1] + sys.argv[2], end="")' "$EXP_P" "$LONG")
LONG_T0=$(date +%s%N)
click_key 0 0
LONG_OK=0
for _ in $(seq 1 450); do [ "$(field_get text)" = "$EXP_LONG" ] && { LONG_OK=1; break; }; sleep 0.1; done
LONG_MS=$(( ($(date +%s%N) - LONG_T0) / 1000000 ))
echo "long entry typing: ${LONG_MS}ms"
if [ "$LONG_OK" = "1" ] && [ "$LONG_MS" -lt 5000 ]; then pass "clicking the 300-char clipboard entry typed it into the app in ${LONG_MS}ms (under 5s)"; else fail "long clipboard typing failed: ok=$LONG_OK ${LONG_MS}ms len=$(field_get text | wc -m) expected_len=$(printf '%s' "$EXP_LONG" | wc -m)"; fi
EXP_P="$EXP_LONG"
echo "--- 5000-char translation result: UI stays responsive while typing ---"
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after returning to the letters page (5000-char test)"
TXT5_BASE=$(field_get text)
TXT5_BASE_LEN=$(field_len)
TYP5_EXPECTED=$((TXT5_BASE_LEN + 5000))
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after opening the panel for the 5000-char test"
for LAB in ط و ي ل; do click_label "$LAB"; sleep 0.12; done
ENT5=$(geom find "⏎") || fail "Enter key not in geometry (5000-char test)"
click_key "$(echo "$ENT5" | cut -d'|' -f1)" "$(echo "$ENT5" | cut -d'|' -f2)"
wait_log '^KIBO translate start provider=libretranslate chars=4' 60 && pass "panel translation of 'طويل' started (mock replies with 5000 chars)" || fail "long translation did not start: $(grep '^KIBO translate' "$RT/kibo.log" | tail -2)"
TYP5_T0=$(date +%s%N)
MID5=0
for _ in $(seq 1 200); do
  L=$(field_len)
  if [ "$L" -gt "$TXT5_BASE_LEN" ] && [ "$L" -lt "$TYP5_EXPECTED" ]; then MID5=1; break; fi
  [ "$L" = "$TYP5_EXPECTED" ] && break
  sleep 0.03
done
RESP_T0=$(date +%s%N)
click_button mode
N=$(wait_keys "$N") || fail "no geometry block after page click during 5000-char typing"
RESP_MS=$(( ($(date +%s%N) - RESP_T0) / 1000000 ))
LEN_AT=$(field_len)
PAGE_AT=$(geom page)
if [ "$MID5" = "1" ] && [ "$LEN_AT" -lt "$TYP5_EXPECTED" ] && [ "$RESP_MS" -lt 1500 ] && [ "$PAGE_AT" = "symbols" ]; then
  pass "UI answered a page click in ${RESP_MS}ms while the text was still arriving (field $LEN_AT/$TYP5_EXPECTED chars, page=symbols)"
else
  fail "UI blocked or page wrong during typing: mid=$MID5 resp=${RESP_MS}ms len=$LEN_AT/$TYP5_EXPECTED page=$PAGE_AT"
fi
TYP5_OK=0
for _ in $(seq 1 200); do
  [ "$(field_len)" = "$TYP5_EXPECTED" ] && { TYP5_OK=1; break; }
  sleep 0.1
done
TYP5_MS=$(( ($(date +%s%N) - TYP5_T0) / 1000000 ))
FULL5=0
if python3 - "$RT/field.json" "$TXT5_BASE" <<'PY'
import json,sys
data=json.load(open(sys.argv[1],encoding="utf-8"))
expected=sys.argv[2] + "\u0645\u0631\u062d\u0628\u0627" * 1000
assert data.get("text","") == expected, (len(data.get("text","")), len(expected))
PY
then FULL5=1; fi
echo "5000-char translation insertion: ${TYP5_MS}ms total, UI response ${RESP_MS}ms"
if [ "$TYP5_OK" = "1" ] && [ "$FULL5" = "1" ] && [ "$TYP5_MS" -lt 20000 ]; then
  pass "worker typed the whole 5000-char translation result in ${TYP5_MS}ms"
else
  fail "5000-char translation insertion failed: ok=$TYP5_OK full=$FULL5 ${TYP5_MS}ms len=$(field_len) expected=$TYP5_EXPECTED"
fi
wait_log '^KIBO translate provider=libretranslate source=ar target=fr chars=5000 inserted=true' 40 && pass "5000-char translation insertion logged inserted=true" || fail "no inserted=true log for the 5000-char translation: $(grep '^KIBO translate provider' "$RT/kibo.log" | tail -2)"
EXP_P=$(python3 -c 'import sys; print(sys.argv[1] + "\u0645\u0631\u062d\u0628\u0627" * 1000, end="")' "$EXP_P")
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing the panel (5000-char test)"
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after reopening the clipboard page (5000-char test)"
echo "--- clipboard password-manager hint (X11 TARGETS) ---"
CLIP_COUNT0=$(grep -c '^KIBO clipboard text' "$RT/kibo.log" || true)
python3 "$ROOT/spikes/harness/python/clip_hint_owner.py" --text "hunter2-secret" --hint > "$RT/hint_owner.log" 2>&1 &
HINT_PID=$!
for _ in $(seq 1 40); do grep -q 'OWNER ready' "$RT/hint_owner.log" && break; sleep 0.1; done
sleep 1.5
CLIP_COUNT1=$(grep -c '^KIBO clipboard text' "$RT/kibo.log" || true)
if [ "$CLIP_COUNT1" = "$CLIP_COUNT0" ] && ! grep -q 'hunter2-secret' "$RT/kibo.log"; then pass "X11: offer with x-kde-passwordManagerHint is skipped (not stored or logged)"; else fail "password-hint clipboard offer was stored: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"; fi
kill "$HINT_PID" 2>/dev/null || true
sleep 0.5
python3 "$ROOT/spikes/harness/python/clip_hint_owner.py" --text "hint-control-ok" > "$RT/plain_owner.log" 2>&1 &
PLAIN_PID=$!
for _ in $(seq 1 40); do grep -q 'OWNER ready' "$RT/plain_owner.log" && break; sleep 0.1; done
PLAIN_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=15 entries=4' "$RT/kibo.log" && { PLAIN_OK=1; break; }; sleep 0.1; done
[ "$PLAIN_OK" = "1" ] && pass "X11: control offer without the hint is stored (chars=15 entries=4)" || fail "control clipboard offer not stored: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
kill "$PLAIN_PID" 2>/dev/null || true
sleep 0.5
N=$(wait_keys "$N") || fail "no geometry block after clipboard owner tests"
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after leaving clipboard page"
click_button emoji
N=$(wait_keys "$N") || fail "no geometry block after emoji button"
if [ "$(geom page)" = "emoji" ]; then pass "emoji button opens the emoji page (page=emoji)"; else fail "page after emoji click: $(geom page)"; fi
EM=$(geom find "😀") || fail "emoji 😀 not found in geometry"
click_key "$(echo "$EM" | cut -d'|' -f1)" "$(echo "$EM" | cut -d'|' -f2)"
EXP_E=$(python3 -c 'import sys; print(sys.argv[1] + "\U0001F600", end="")' "$EXP_P")
if wait_field "$EXP_E"; then pass "emoji page: clicking 😀 typed 😀 (U+1F600)"; else fail "emoji typing failed: got \"$(field_get text)\""; fi
click_button emoji
N=$(wait_keys "$N") || fail "no geometry block after leaving emoji page"
click_button mode
N=$(wait_keys "$N") || fail "no geometry block after 123 button"
if [ "$(geom page)" = "symbols" ]; then pass "mode button opens the numbers/symbols page (page=symbols)"; else fail "page after mode click: $(geom page)"; fi
BS_COUNT=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log" | grep -c 'label="⌫"')
if [ "$BS_COUNT" = "1" ]; then pass "symbols page has exactly one Backspace key (row 2)"; else fail "symbols page Backspace count=$BS_COUNT"; fi
D7=$(geom find "7") || fail "key '7' not on symbols page"
click_key "$(echo "$D7" | cut -d'|' -f1)" "$(echo "$D7" | cut -d'|' -f2)"
EXP_S=$(python3 -c 'import sys; print(sys.argv[1] + "7", end="")' "$EXP_E")
if wait_field "$EXP_S"; then pass "symbols page: clicking '7' typed 7"; else fail "symbols page typing failed: got \"$(field_get text)\""; fi
BS=$(geom find "⌫") || fail "Backspace key not found on symbols page"
click_key "$(echo "$BS" | cut -d'|' -f1)" "$(echo "$BS" | cut -d'|' -f2)"
if wait_field "$EXP_E"; then pass "symbols page: Backspace key removed the 7"; else fail "symbols Backspace failed: got \"$(field_get text)\""; fi
click_button mode
N=$(wait_keys "$N") || fail "no geometry block after abc button"
if [ "$(geom page)" = "letters" ]; then pass "mode button (abc) returns to the letters page"; else fail "page after second mode click: $(geom page)"; fi
PAGE_FOCUS=$(xdotool getwindowfocus 2>/dev/null)
if [ "$PAGE_FOCUS" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$PAGE_CYCLES" ]; then
  pass "focus stayed in the app through pages, emoji and clipboard clicks (focus_cycles=$PAGE_CYCLES)"
else
  fail "focus changed after page clicks: xfocus=$PAGE_FOCUS active=$(field_get active) cycles=$(field_get focus_cycles)/$PAGE_CYCLES"
fi
echo "--- navigation keys and Tab (mixed-direction text) ---"
CTRL_BASE=$(field_get text)
CTRL_CYCLES=$(field_get focus_cycles)
for pair in "Home:home" "PgUp:pageup" "PgDn:pagedown" "End:end"; do
  LABEL=${pair%%:*}; NAME=${pair##*:}
  K=$(geom find "$LABEL") || { fail "navigation key $LABEL not in geometry"; continue; }
  click_key "$(echo "$K" | cut -d'|' -f1)" "$(echo "$K" | cut -d'|' -f2)"
  OK=0
  for _ in $(seq 1 25); do grep -q "^KIBO key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "$LABEL sent as key event (control=$NAME)" || fail "navigation key $LABEL not logged"
done
if wait_field "$CTRL_BASE"; then pass "navigation keys (Home, End, PgUp, PgDn) left the field text unchanged"; else fail "navigation keys changed the field: got \"$(field_get text)\""; fi
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$CTRL_CYCLES" ]; then
  pass "window focus stayed in the app through Left/Delete/Right (focus_cycles=$CTRL_CYCLES)"
else
  fail "focus changed after control keys: xfocus=$FOCUSED active=$(field_get active) cycles=$(field_get focus_cycles)/$CTRL_CYCLES"
fi
FO0=$(field_get entry_focus_out); [ -n "$FO0" ] || FO0=0
TABK=$(geom find "⇥") || fail "Tab key not in geometry"
click_key "$(echo "$TABK" | cut -d'|' -f1)" "$(echo "$TABK" | cut -d'|' -f2)"
TAB_OK=0
for _ in $(seq 1 40); do FO=$(field_get entry_focus_out); [ "${FO:-0}" -gt "$FO0" ] && { TAB_OK=1; break; }; sleep 0.1; done
[ "$TAB_OK" = "1" ] && pass "Tab was delivered as a key event (Entry focus moved to the next widget: focus_out $FO0 -> $FO)" || fail "Tab not delivered (entry_focus_out stayed $FO0)"
wait_log '^KIBO key control=tab injected=true' && pass "Tab sent as key event (control=tab)" || fail "no tab control log"
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "$CTRL_CYCLES" ]; then
  pass "window focus stayed in the app through Tab (focus_cycles=$CTRL_CYCLES)"
else
  fail "focus changed after Tab: xfocus=$FOCUSED active=$(field_get active) cycles=$(field_get focus_cycles)/$CTRL_CYCLES"
fi
BEFORE_UD=$(field_get text)
for pair in "↑:up" "↓:down"; do
  LABEL=${pair%%:*}; NAME=${pair##*:}
  K=$(geom find "$LABEL") || { fail "navigation key $LABEL not in geometry"; continue; }
  click_key "$(echo "$K" | cut -d'|' -f1)" "$(echo "$K" | cut -d'|' -f2)"
  OK=0
  for _ in $(seq 1 25); do grep -q "^KIBO key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "$LABEL sent as key event (control=$NAME)" || fail "navigation key $LABEL not logged"
done
if [ "$(field_get text)" = "$BEFORE_UD" ]; then pass "Up/Down arrows left the field text unchanged"; else fail "Up/Down changed the field: got \"$(field_get text)\""; fi
echo "--- hide cancels long typing in progress ---"
# The Tab test above moved widget focus from the Entry to the next button.
# Shift+Tab moves widget focus back to the Entry (GTK selects all its text),
# then a single key makes a clean one-character baseline for the cancel check.
xdotool key shift+Tab
sleep 0.3
xdotool type --delay 20 z
sleep 0.3
TXT_C_LEN=$(field_len)
TXT_C_FULL=$((TXT_C_LEN + 5000))
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after opening the panel for the cancel test"
for LAB in ط و ي ل; do click_label "$LAB"; sleep 0.12; done
ENTC=$(geom find "⏎") || fail "Enter key not in geometry (cancel test)"
STARTS_BEFORE=$(grep -c '^KIBO translate start' "$RT/kibo.log" || true)
click_key "$(echo "$ENTC" | cut -d'|' -f1)" "$(echo "$ENTC" | cut -d'|' -f2)"
START_C=0
for _ in $(seq 1 60); do
  NOW_STARTS=$(grep -c '^KIBO translate start' "$RT/kibo.log" || true)
  [ "${NOW_STARTS:-0}" -gt "$STARTS_BEFORE" ] && { START_C=1; break; }
  sleep 0.05
done
GREW=0
for _ in $(seq 1 200); do L=$(field_len); [ "$L" -gt "$TXT_C_LEN" ] && { GREW=1; break; }; sleep 0.03; done
"$KIBO" hide > "$RT/hide-cancel.out" 2>&1
CANCEL_OK=0
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=ar target=fr chars=5000 inserted=false error="cancelled"' "$RT/kibo.log" && { CANCEL_OK=1; break; }; sleep 0.1; done
if [ "$START_C" = "1" ] && [ "$GREW" = "1" ] && [ "$CANCEL_OK" = "1" ]; then
  pass "hide cancelled the 5000-char translation typing in progress (worker reported cancelled)"
else
  fail "cancel not reported: started=$START_C grew=$GREW cancel_log=$CANCEL_OK log=$(grep '^KIBO translate provider' "$RT/kibo.log" | tail -1)"
fi
# Key events delivered before the cancel are still processed by the field app
# (which is slow at this size), so wait until its text stops changing.
sleep 0.3
LEN_C1=$(field_len)
STABLE=0
STATUS=""
for _ in $(seq 1 100); do
  sleep 0.25
  LEN_C2=$(field_len)
  if [ "$LEN_C2" = "$LEN_C1" ]; then
    STABLE=$((STABLE + 1))
    [ "$STABLE" -ge 2 ] && break
  else
    STABLE=0
  fi
  LEN_C1=$LEN_C2
done
STATUS=$(grep '^KIBO translate provider=libretranslate source=ar target=fr chars=5000' "$RT/kibo.log" | tail -1)
case "$STATUS" in *'inserted=false error="cancelled"'*) STOPPED=1;; *) STOPPED=0;; esac
if [ "$STOPPED" = "1" ] && [ "$STABLE" -ge 2 ] && [ "$LEN_C2" -lt "$TXT_C_FULL" ] && [ "$LEN_C2" -gt "$TXT_C_LEN" ]; then
  pass "typing stopped early: field settled at $LEN_C2 chars (start $TXT_C_LEN, a full run would be $TXT_C_FULL)"
else
  fail "typing did not stop early: stable=$STABLE len=$LEN_C2 (start $TXT_C_LEN, full $TXT_C_FULL) status=$STATUS"
fi
"$KIBO" show > "$RT/show-cancel.out" 2>&1
sleep 0.4
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing the panel (cancel test)"
echo "--- single layout: language button reports no switch ---"
setxkbmap -layout us
sleep 0.5
SW_BEFORE=$(grep -c '^KIBO layout switched' "$RT/kibo.log")
click_button lang
NOOP=0
for _ in $(seq 1 40); do
  grep -q '^KIBO layout switch_failed error="single layout"' "$RT/kibo.log" && { NOOP=1; break; }
  sleep 0.1
done
SW_AFTER=$(grep -c '^KIBO layout switched' "$RT/kibo.log")
if [ "$NOOP" = "1" ] && [ "$SW_AFTER" = "$SW_BEFORE" ]; then
  pass "single-layout session: no fake switch (switch_failed single layout, $SW_AFTER switched logs unchanged)"
else
  fail "single-layout session reported wrong result (noop=$NOOP switched $SW_BEFORE->$SW_AFTER)"
fi

"$KIBO" quit > "$RT/quit.out" 2>&1
QUIT_OK=0
for _ in $(seq 1 40); do
  if ! kill -0 "$KIBO_PID" 2>/dev/null; then QUIT_OK=1; break; fi
  sleep 0.1
done
if [ "$QUIT_OK" = "1" ]; then pass "remote 'kibo quit' terminated the running instance"; KIBO_PID=""; else fail "kibo process still running after 'kibo quit'"; fi

echo "kibo log errors (stderr lines):"
grep -vE '^(KIBO |$)' "$RT/kibo.log" | head -10
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

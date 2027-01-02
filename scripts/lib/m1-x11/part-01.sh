
# ---------- helpers ----------
wait_keys() { # before_count -> echoes new count (or the old count on failure)
  local before=${1:-0}
  for _ in $(seq 1 150); do
    local now=$(grep -c '^VKBD keys_end' "$RT/kibo.log" 2>/dev/null || true)
    if [ "${now:-0}" -gt "$before" ]; then echo "$now"; return 0; fi
    sleep 0.1
  done
  echo "$before"
  return 1
}
geom() { python3 "$ROOT/scripts/m1-geom.py" "$RT/kibo.log" "$@"; }
geom_ready() { # geom args -> wait until the latest geometry block has that entry
  for _ in $(seq 1 100); do
    geom "$@" >/dev/null 2>&1 && return 0
    sleep 0.1
  done
  return 1
}
meta_shift() { geom meta | cut -d'|' -f3; }
wait_log() { # pattern [tries] -> 0 when the log contains a matching line
  local pat=$1 tries=${2:-60}
  for _ in $(seq 1 "$tries"); do
    grep -q "$pat" "$RT/kibo.log" 2>/dev/null && return 0
    sleep 0.1
  done
  return 1
}
count_log() { grep -c "$1" "$RT/kibo.log" 2>/dev/null || true; }
wait_count() { # pattern before -> 0 when the matching line count grows
  local pat=$1 before=${2:-0} cur
  for _ in $(seq 1 80); do
    cur=$(grep -c "$pat" "$RT/kibo.log" 2>/dev/null || true)
    [ "${cur:-0}" -gt "$before" ] && return 0
    sleep 0.1
  done
  return 1
}
hold_label() { # label hold_seconds -> press and hold the left button on that key
  local line x y
  line=$(geom find "$1") || { fail "no geometry for key label $1 (hold)"; return 1; }
  x=$(echo "$line" | cut -d'|' -f3); y=$(echo "$line" | cut -d'|' -f4)
  refresh_origin
  xdotool mousemove $((OX + x)) $((OY + y))
  sleep 0.05
  xdotool mousedown 1
  sleep "$2"
  xdotool mouseup 1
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
OW=""; OH=""
refresh_origin() { # re-read the window top-left; Openbox can move the window when it grows
  # Wait until the X window has the size Kibo logged and its position and size
  # are the same in two reads 100 ms apart. This keeps clicks off a window that
  # is still being resized or moved; unchanged geometry stays fast.
  local meta expw exph info ax ay aw ah px py pw ph stable i
  meta=$(geom meta 2>/dev/null || true)
  expw=$(echo "$meta" | cut -d'|' -f4)
  exph=$(echo "$meta" | cut -d'|' -f5)
  info=$(xwininfo -id "$OV_XID" 2>/dev/null)
  ax=$(echo "$info" | awk '/Absolute upper-left X:/ {print $4; exit}')
  ay=$(echo "$info" | awk '/Absolute upper-left Y:/ {print $4; exit}')
  aw=$(echo "$info" | awk '/^  Width:/ {print $2; exit}')
  ah=$(echo "$info" | awk '/^  Height:/ {print $2; exit}')
  [ -z "$ax" ] && ax=$OX
  [ -z "$ay" ] && ay=$OY
  if [ "$ax" = "$OX" ] && [ "$ay" = "$OY" ] && [ "$aw" = "$OW" ] && [ "$ah" = "$OH" ] \
    && { [ -z "$expw" ] || { [ "$aw" = "$expw" ] && [ "$ah" = "$exph" ]; }; }; then
    return 0
  fi
  px=""; py=""; pw=""; ph=""; stable=0
  for i in $(seq 1 40); do
    sleep 0.1
    info=$(xwininfo -id "$OV_XID" 2>/dev/null)
    ax=$(echo "$info" | awk '/Absolute upper-left X:/ {print $4; exit}')
    ay=$(echo "$info" | awk '/Absolute upper-left Y:/ {print $4; exit}')
    aw=$(echo "$info" | awk '/^  Width:/ {print $2; exit}')
    ah=$(echo "$info" | awk '/^  Height:/ {print $2; exit}')
    [ -z "$ax" ] && ax=$OX
    [ -z "$ay" ] && ay=$OY
    if [ "$ax" = "$px" ] && [ "$ay" = "$py" ] && [ "$aw" = "$pw" ] && [ "$ah" = "$ph" ] \
      && { [ -z "$expw" ] || { [ "$aw" = "$expw" ] && [ "$ah" = "$exph" ]; }; }; then
      stable=$((stable + 1))
      if [ "$stable" -ge 8 ]; then
        OX=$ax; OY=$ay; OW=$aw; OH=$ah
        return 0
      fi
    else
      stable=0
    fi
    px=$ax; py=$ay; pw=$aw; ph=$ah
  done
  OX=$px; OY=$py; OW=$pw; OH=$ph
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
  --out "$RT/field.json" --title "FieldWindow" >"$RT/field.log" 2>&1 &
FIELD_PID=$!
for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
sleep 0.3
FIELD_XID=$(xdotool search --name '^FieldWindow$' 2>/dev/null | head -1)
[ -n "$FIELD_XID" ] && xdotool windowactivate --sync "$FIELD_XID" 2>/dev/null
[ -n "$FIELD_XID" ] && xdotool windowfocus --sync "$FIELD_XID" 2>/dev/null
for _ in $(seq 1 30); do [ "$(field_get active)" = "True" ] && break; sleep 0.1; done
echo "field: xid=${FIELD_XID:-none} active=$(field_get active) cycles=$(field_get focus_cycles)"
[ "$(field_get active)" = "True" ] && pass "field app focused before keyboard starts" || fail "field app not focused"

# ---------- Launch kibo (X11) ----------
echo "--- start kibo --test-io (X11) ---"
GDK_BACKEND=x11 GTK_USE_PORTAL=0 GSK_RENDERER=cairo "$KIBO" --test-io < /dev/null > "$RT/kibo.log" 2>&1 &
KIBO_PID=$!
for _ in $(seq 1 150); do grep -q '^VKBD x11 xid=' "$RT/kibo.log" 2>/dev/null && break; sleep 0.1; done
READY=$(grep -m1 '^VKBD ready' "$RT/kibo.log" 2>/dev/null)
echo "kibo: $READY"
if echo "$READY" | grep -q '^VKBD ready backend=x11-xtest layout=us layout_name="English (US)"' && echo "$READY" | grep -q 'input_source="X11 XKB"'; then
  pass "ready: backend=x11-xtest, layout=us (English (US)), input_source=X11 XKB"
else
  fail "ready line unexpected"; sed -n '1,20p' "$RT/kibo.log"
fi
if echo "$READY" | grep -q 'clipboard=x11-xfixes'; then
  pass "ready: clipboard watcher active (clipboard=x11-xfixes)"
else
  fail "ready line missing clipboard=x11-xfixes: $READY"
fi
if wait_log '^VKBD config warnings=1 fields=translation.target$' 40; then
  pass "config: invalid value translation.target=arabic reported (warnings=1 fields=translation.target)"
else
  fail "config warning line missing: $(grep '^VKBD config' "$RT/kibo.log" | head -2)"
fi
X11LINE=$(grep -m1 '^VKBD x11 xid=' "$RT/kibo.log")
echo "x11 line: $X11LINE"
OV_XID=$(echo "$X11LINE" | sed -n 's/.* xid=\([0-9]*\).*/\1/p')
LOG_X=$(echo "$X11LINE" | sed -n 's/.* x=\([0-9-]*\) y=.*/\1/p')
LOG_Y=$(echo "$X11LINE" | sed -n 's/.* y=\([0-9-]*\) size=.*/\1/p')
LOG_SIZE=$(echo "$X11LINE" | sed -n 's/.* size=\([0-9]*x[0-9]*\).*/\1/p')
if [ -z "$OV_XID" ]; then fail "no xid in VKBD x11 line"; sed -n '1,30p' "$RT/kibo.log"; exit 1; fi
for _ in $(seq 1 100); do
  N=$(grep -c '^VKBD keys_end' "$RT/kibo.log" 2>/dev/null || true)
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
if grep -q '^VKBD x11 focus_restored window=' "$RT/kibo.log"; then pass "Kibo requested the previous window back ($(grep -m1 '^VKBD x11 focus_restored' "$RT/kibo.log"))"; else fail "no VKBD x11 focus_restored log"; fi
if [ "$RESTORED" = "1" ] && [ "$(field_get active)" = "True" ]; then pass "first map focus went back to the app automatically (no manual refocus)"; else fail "focus not restored automatically: xfocus=$(xdotool getwindowfocus) active=$(field_get active)"; fi
BASE_CYCLES=$(field_get focus_cycles)
echo "focus baseline after restore: active=$(field_get active) cycles=$BASE_CYCLES xfocus=$(xdotool getwindowfocus 2>/dev/null) expected=$FIELD_XID"


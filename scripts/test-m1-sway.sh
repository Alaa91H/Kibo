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

# ---------- CLI: personal dictionary ----------
echo "--- CLI: dictionary ---"
DICT="$XDG_DATA_HOME/kibo/dictionary.txt"
"$KIBO" dictionary path > "$RT/dict_path.txt" 2>&1
[ "$(cat "$RT/dict_path.txt")" = "$DICT" ] && pass "dictionary path uses XDG_DATA_HOME (${DICT#$RT/})" || fail "dictionary path: $(cat "$RT/dict_path.txt" 2>/dev/null)"
OUT=$("$KIBO" dictionary add "Kiboword" 2>&1)
[ "$OUT" = "added: kiboword" ] && pass "dictionary add normalizes and stores a Latin word (kiboword)" || fail "dictionary add: $OUT"
OUT=$("$KIBO" dictionary add "KIBOWORD" 2>&1)
[ "$OUT" = "unchanged: kiboword" ] && pass "dictionary add is idempotent (unchanged: kiboword)" || fail "dictionary duplicate add: $OUT"
if "$KIBO" dictionary add "bad word" > "$RT/dict_bad.out" 2>&1; then
  fail "dictionary add accepted an invalid word"
else
  pass "dictionary add rejects a word with spaces with a non-zero exit"
fi
OUT=$("$KIBO" dictionary add "مرحبا" 2>&1)
[ "$OUT" = "added: مرحبا" ] && pass "dictionary add accepts Arabic words" || fail "dictionary Arabic add: $OUT"
printf '# exported words\nKiboword\nZebra\n' > "$RT/dict_import.txt"
OUT=$("$KIBO" dictionary import "$RT/dict_import.txt" 2>&1)
[ "$OUT" = "imported: 1 new words (total 3)" ] && pass "dictionary import merges a file and skips duplicates (total 3)" || fail "dictionary import: $OUT"
if "$KIBO" dictionary export "$RT/dict_export.txt" > "$RT/dict_export.out" 2>&1 \
  && [ "$(cat "$RT/dict_export.txt")" = "$(printf 'kiboword\nzebra\nمرحبا')" ]; then
  pass "dictionary export writes sorted words, one per line"
else
  fail "dictionary export content: $(cat "$RT/dict_export.txt" 2>/dev/null)"
fi
OUT=$("$KIBO" dictionary list | tr '\n' ',')
[ "$OUT" = "kiboword,zebra,مرحبا," ] && pass "dictionary list prints the stored words in order" || fail "dictionary list: $OUT"
OUT=$("$KIBO" dictionary remove "Zebra" 2>&1)
[ "$OUT" = "removed: zebra" ] && pass "dictionary remove deletes a word (removed: zebra)" || fail "dictionary remove: $OUT"
if "$KIBO" dictionary remove "zebra" > "$RT/dict_rm.out" 2>&1; then
  fail "dictionary remove of a missing word exited zero"
else
  pass "dictionary remove fails cleanly when the word is missing"
fi
OUT=$("$KIBO" dictionary reset 2>&1)
[ "$OUT" = "cleared: 2 words" ] && [ -z "$("$KIBO" dictionary list)" ] && pass "dictionary reset clears all words" || fail "dictionary reset: $OUT"
printf 'kiboword\n' > "$RT/dict_seed.txt"
"$KIBO" dictionary import "$RT/dict_seed.txt" > /dev/null 2>&1 || fail "dictionary seed import failed"

# ---------- CLI: doctor with the Sway session ----------
echo "--- CLI: doctor --json ---"
"$KIBO" doctor --json > "$RT/doctor.json" 2>"$RT/doctor.err"
echo "doctor json: $(tr '\n' ' ' < "$RT/doctor.json" | head -c 700)"
if python3 - "$RT/doctor.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding="utf-8"))
assert d["session"]=="wayland", d
assert d["sway_ipc"] is True, d
assert d["wayland"]["virtual_keyboard"] is True, d
assert d["wayland"]["layer_shell"] is True, d
PY
then pass "doctor --json: session=wayland, virtual_keyboard=true, layer_shell=true, sway_ipc=true"; else fail "doctor --json contents unexpected"; fi
"$KIBO" doctor > "$RT/doctor.txt" 2>&1
if grep -q "key injection" "$RT/doctor.txt" && grep -q "supported" "$RT/doctor.txt" && grep -q "input source" "$RT/doctor.txt"; then
  pass "doctor text: lists key injection, input source and supported/partial states"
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
bbox_take() {
  grim "$1" 2>"$RT/grim.err" || grim -o HEADLESS-1 "$1" 2>>"$RT/grim.err"
  python3 "$ROOT/scripts/m1-bbox.py" "$1" 2>/dev/null
}
bbox_field() {
  python3 -c 'import json,sys; d=json.loads(sys.argv[1]); print(d.get(sys.argv[2],-1) if d.get("found") else -1)' "$1" "$2"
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
  for _ in $(seq 1 60); do
    [ "$(field_get text)" = "$want" ] && return 0
    sleep 0.1
  done
  return 1
}
click_key() { # row col
  local line x y
  line=$(geom key "$1" "$2") || { fail "no geometry for key $1,$2"; return 1; }
  x=$(echo "$line" | cut -d'|' -f2); y=$(echo "$line" | cut -d'|' -f3)
  "$INJECT" pointer-click --x $((OX + x)) --y $((OY + y)) --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "pointer-click failed: $(tail -1 "$RT/click.err")"
}
click_button() { # name
  local line x y
  line=$(geom button "$1") || { fail "no geometry for button $1"; return 1; }
  x=$(echo "$line" | cut -d'|' -f1); y=$(echo "$line" | cut -d'|' -f2)
  "$INJECT" pointer-click --x $((OX + x)) --y $((OY + y)) --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "pointer-click failed: $(tail -1 "$RT/click.err")"
}
click_label() { # label -> clicks the key with that label
  local line row col
  line=$(geom find "$1") || { fail "no geometry for key label $1"; return 1; }
  row=$(echo "$line" | cut -d'|' -f1); col=$(echo "$line" | cut -d'|' -f2)
  click_key "$row" "$col"
}
start_field() {
  [ -n "$FIELD_PID" ] && { kill "$FIELD_PID" 2>/dev/null; wait "$FIELD_PID" 2>/dev/null; FIELD_PID=""; }
  rm -f "$RT/field.json" "$RT/field.log"
  python3 "$SPIKES/harness/python/field_gtk.py" --out "$RT/field.json" --title "KiboField" >"$RT/field.log" 2>&1 &
  FIELD_PID=$!
  for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
  sleep 0.3
  swaymsg -q '[title="KiboField"] focus' 2>/dev/null
  for _ in $(seq 1 30); do [ "$(field_get active)" = "True" ] && break; sleep 0.1; done
  echo "field ready: active=$(field_get active) cycles=$(field_get focus_cycles)"
}
start_kibo() {
  GDK_BACKEND=wayland GTK_USE_PORTAL=0 "$KIBO" --test-io < /dev/null > "$RT/kibo.log" 2>&1 &
  KIBO_PID=$!
  for _ in $(seq 1 100); do grep -q '^KIBO ready' "$RT/kibo.log" 2>/dev/null && break; sleep 0.1; done
  READY=$(grep -m1 '^KIBO ready' "$RT/kibo.log" 2>/dev/null)
  echo "kibo: $READY"
  for _ in $(seq 1 100); do
    N=$(grep -c '^KIBO keys_end' "$RT/kibo.log" 2>/dev/null || true)
    [ "${N:-0}" -ge 1 ] && break
    sleep 0.1
  done
}
take_bbox() { # wait for the keyboard window on screen; sets OX OY BW BH
  local shot="" f=""
  for _ in $(seq 1 40); do
    shot=$(bbox_take "$1")
    case "$shot" in *'"found": true'*) break;; esac
    sleep 0.2
  done
  echo "screenshot $2: $shot"
  OX=$(bbox_field "$shot" x); OY=$(bbox_field "$shot" y)
  BW=$(bbox_field "$shot" w); BH=$(bbox_field "$shot" h)
}

# =====================================================================
# Phase A — English layout
# =====================================================================
echo ""
echo "=== Phase A: English layout ==="
start_kibo
if echo "$READY" | grep -q '^KIBO ready backend=wayland-vkbd layout=us layout_name="English (US)"' && echo "$READY" | grep -q 'input_source="sway IPC"'; then
  pass "A ready: backend=wayland-vkbd, layout=us (English (US)), input_source=sway IPC"
else
  fail "A ready line unexpected"; sed -n '1,20p' "$RT/kibo.log"
fi
if echo "$READY" | grep -q 'clipboard=wlr-data-control'; then
  pass "A ready: clipboard watcher active (clipboard=wlr-data-control)"
else
  fail "A ready line missing clipboard=wlr-data-control: $READY"
fi
echo "tray state: $(echo "$READY" | grep -o 'tray=[a-z]*')"

META=$(geom meta); echo "meta0: $META"
IFS='|' read -r M_LAYOUT M_NAME M_SHIFT M_W M_H <<< "$META"
if [ "$M_LAYOUT" = "us" ] && [ "$M_NAME" = "English (US)" ] && [ "$M_SHIFT" = "0" ]; then
  pass "A initial rows: layout=us name=\"English (US)\" shift=0 size=${M_W}x${M_H}"
else
  fail "A initial meta unexpected: $META"
fi
K00=$(geom key 0 0); K11=$(geom key 1 1); ROW2_LAST=$(geom key 2 12); R33=$(geom key 3 3)
echo "us keys: row0col0=$K00 row1col1=$K11 row2col12=$ROW2_LAST row3col3=$R33"
[ "$(echo "$K00" | cut -d'|' -f1)" = "q" ] && pass "A us row0 col0 = q" || fail "A us row0 col0 label: $K00"
[ "$(echo "$K11" | cut -d'|' -f1)" = "s" ] && pass "A us row1 col1 = s" || fail "A us row1 col1 label: $K11"
[ "$(echo "$ROW2_LAST" | cut -d'|' -f1)" = "⌫" ] && pass "A home row ends with Backspace (row2 col12)" || fail "A row2 col12 label: $ROW2_LAST"
[ "$(echo "$R33" | cut -d'|' -f1)" = "⏎" ] && pass "A bottom row ends with Enter (row3 col3)" || fail "A row3 col3 label: $R33"

take_bbox "$RT/shot_initial.png" initial
if [ "$OX" -lt 0 ]; then fail "A keyboard window not found in screenshot"; exit 1; fi
expect_near "A window x (side margin 24)" 24 "$OX" 3
expect_near "A window y (720 - bottom_margin 24 - height)" $((720 - 24 - M_H)) "$OY" 3
expect_near "A window width matches geometry" "$M_W" "$BW" 3
expect_near "A window height matches geometry" "$M_H" "$BH" 3

start_field
[ "$(field_get active)" = "True" ] && pass "A field app focused before clicks" || fail "A field app not focused"

echo "--- A: click 's' (row1 col1) 3 times ---"
for _ in 1 2 3; do click_key 1 1; sleep 0.25; done
EXP=$(python3 -c 'print("sss",end="")')
if wait_field "$EXP"; then pass "A 3 real pointer clicks typed 'sss' into the focused app"; else fail "A expected \"$EXP\" got \"$(field_get text)\""; fi
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "A keyboard focus stayed in the app for all clicks (active=true, focus_cycles=1)"
else
  fail "A keyboard focus changed: active=$(field_get active) cycles=$(field_get focus_cycles)"
fi
echo "key log lines: $(grep -c '^KIBO key label=' "$RT/kibo.log")"

echo "--- A: Shift latch -> Q ---"
click_key 2 0
N=$(wait_keys "$N") || fail "A no geometry block after Shift"
echo "meta shift: $(geom meta)"
if [ "$(meta_shift)" = "1" ]; then pass "A Shift click latches shift (geometry shift=1)"; else fail "A shift not latched: $(geom meta)"; fi
Q=$(geom key 0 0 | cut -d'|' -f1)
[ "$Q" = "Q" ] && pass "A row0 col0 label is Q at shift level" || fail "A shift label row0 col0 = $Q"
click_key 0 0
N=$(wait_keys "$N") || fail "A no geometry block after shifted key"
if [ "$(meta_shift)" = "0" ]; then pass "A shift resets after one shifted key"; else fail "A shift did not reset: $(geom meta)"; fi
EXP=$(python3 -c 'print("sssQ",end="")')
if wait_field "$EXP"; then pass "A shifted key typed 'Q'"; else fail "A expected \"$EXP\" got \"$(field_get text)\""; fi

echo "--- A: Backspace and Enter ---"
click_key 2 12
EXP=$(python3 -c 'print("sss",end="")')
if wait_field "$EXP"; then pass "A Backspace removed the last character"; else fail "A after backspace expected \"$EXP\" got \"$(field_get text)\""; fi
wait_log '^KIBO key control=backspace injected=true' && pass "A Backspace sent as key event (control=backspace)" || fail "A no backspace control log"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
click_key 3 3
ACT_OK=0
for _ in $(seq 1 40); do
  ACT=$(field_get activations)
  if [ "${ACT:-0}" -gt "$ACT0" ]; then ACT_OK=1; break; fi
  sleep 0.1
done
[ "$ACT_OK" = "1" ] && pass "A Enter was delivered as Return to the GTK app (Entry activate fired: $ACT0 -> $ACT)" || fail "A Enter not delivered (activations stayed $ACT0)"
wait_log '^KIBO key control=enter injected=true' && pass "A Enter sent as key event (control=enter)" || fail "A no enter control log"
[ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ] && pass "A focus stayed in the app after Backspace/Enter" || fail "A focus changed after control keys"

echo "--- A: control row (Left, Delete, Right, Tab) ---"
L=$(geom find "←") || fail "A Left arrow key not in geometry"
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
DELK=$(geom find "⌦") || fail "A Delete key not in geometry"
click_key "$(echo "$DELK" | cut -d'|' -f1)" "$(echo "$DELK" | cut -d'|' -f2)"
if wait_field "ss"; then pass "A Left + Delete removed the character before the cursor ('sss' -> 'ss')"; else fail "A Left/Delete failed: got \"$(field_get text)\""; fi
wait_log '^KIBO key control=left injected=true' && pass "A Left arrow sent as key event (control=left)" || fail "A no left control log"
wait_log '^KIBO key control=delete injected=true' && pass "A Delete sent as key event (control=delete)" || fail "A no delete control log"
R=$(geom find "→") || fail "A Right arrow key not in geometry"
click_key "$(echo "$R" | cut -d'|' -f1)" "$(echo "$R" | cut -d'|' -f2)"
click_key 1 1
if wait_field "sss"; then pass "A Right arrow moved the cursor to the end (typing 's' appended -> 'sss')"; else fail "A Right arrow failed: got \"$(field_get text)\""; fi
wait_log '^KIBO key control=right injected=true' && pass "A Right arrow sent as key event (control=right)" || fail "A no right control log"

echo "--- A: navigation keys (Home, End, PgUp, PgDn) ---"
for pair in "Home:home" "PgUp:pageup" "PgDn:pagedown" "End:end"; do
  LABEL=${pair%%:*}; NAME=${pair##*:}
  K=$(geom find "$LABEL") || { fail "A navigation key $LABEL not in geometry"; continue; }
  click_key "$(echo "$K" | cut -d'|' -f1)" "$(echo "$K" | cut -d'|' -f2)"
  OK=0
  for _ in $(seq 1 25); do grep -q "^KIBO key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "A $LABEL sent as key event (control=$NAME)" || fail "A navigation key $LABEL not logged"
done
if wait_field "sss"; then pass "A navigation keys left the field text unchanged ('sss')"; else fail "A navigation keys changed the field: got \"$(field_get text)\""; fi

echo "--- A: translation panel (free online service, local mock) ---"
TXT0=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after translate button"
grep -q '^KIBO translate panel=open' "$RT/kibo.log" && pass "A translate button opens the translation panel" || fail "A no panel=open log"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
for LAB in h e l l o; do click_label "$LAB"; sleep 0.15; done
click_label "⇧"
N=$(wait_keys "$N") || fail "A no geometry block after Shift in panel"
if [ "$(meta_shift)" = "1" ] && geom find "H" > /dev/null; then pass "A Shift while the panel is open latches and shows shifted labels"; else fail "A Shift in panel failed: meta=$(geom meta)"; fi
click_label "H"
N=$(wait_keys "$N") || fail "A no geometry block after shifted panel key"
if [ "$(meta_shift)" = "0" ]; then pass "A Shift resets after one shifted panel key"; else fail "A shift did not reset in panel: $(geom meta)"; fi
if [ "$(field_get text)" = "$TXT0" ]; then pass "A keys clicked while the panel is open type into the panel, not the app"; else fail "A panel typing leaked into the app: got \"$(field_get text)\""; fi
ACT_P0=$(field_get activations); [ -n "$ACT_P0" ] || ACT_P0=0
ENT=$(geom find "⏎") || fail "A Enter key not in geometry"
click_key "$(echo "$ENT" | cut -d'|' -f1)" "$(echo "$ENT" | cut -d'|' -f2)"
grep -q '^KIBO translate start provider=libretranslate chars=6' "$RT/kibo.log" && pass "A Enter in the panel starts one translation request (provider=libretranslate, chars=6)" || fail "A no translate start log: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
TR_OK=0
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=en target=ar chars=16 inserted=true' "$RT/kibo.log" && { TR_OK=1; break; }; sleep 0.1; done
[ "$TR_OK" = "1" ] && pass "A mock service result (source=en, target=ar) was inserted into the focused app" || fail "A translate did not finish: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
EXP_TR=$(python3 -c 'import sys; print(sys.argv[1] + "EN<helloH>|ar|en", end="")' "$TXT0")
if wait_field "$EXP_TR"; then pass "A translated text appeared in the focused app after the existing text"; else fail "A field text after translate: got \"$(field_get text)\" expected \"$EXP_TR\""; fi
if [ "$(field_get activations)" = "$ACT_P0" ]; then pass "A panel Enter did not send Return to the app (activations stayed $ACT_P0)"; else fail "A panel Enter reached the app (activations $ACT_P0 -> $(field_get activations))"; fi
if python3 - "$RT/tr_requests.jsonl" <<'PY'
import json,sys
lines=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
last=lines[-1]
assert last["path"]=="/translate", last
body=last["body"]
assert body=={"q":"helloH","source":"en","target":"ar","format":"text"}, body
PY
then pass "A translation request carried q=helloH (Shift in panel typed H), source=en (auto-detected), target=ar"; else fail "A translation request unexpected: $(tail -1 "$RT/tr_requests.jsonl" 2>/dev/null)"; fi
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then pass "A window focus stayed in the app through the translation panel (focus_cycles=1)"; else fail "A focus changed during translation: active=$(field_get active) cycles=$(field_get focus_cycles)"; fi
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after closing the panel"
grep -q '^KIBO translate panel=closed' "$RT/kibo.log" && pass "A translate button closes the translation panel" || fail "A no panel=closed log"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
click_key 1 1
if wait_field "${EXP_TR}s"; then pass "A after closing the panel, key clicks inject into the app again"; else fail "A injection after closing panel failed: got \"$(field_get text)\""; fi

echo "--- A: Shift latched before opening the panel ---"
TXT_SH0=$(field_get text)
click_label "⇧"
N=$(wait_keys "$N") || fail "A no geometry block after Shift before panel"
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after opening panel with Shift latched"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
if [ "$(meta_shift)" = "1" ] && geom find "H" > /dev/null; then pass "A Shift latched before the panel opened stays latched in the panel"; else fail "A Shift latch before panel: meta=$(geom meta)"; fi
click_label "H"
N=$(wait_keys "$N") || fail "A no geometry block after shifted key (Shift-before-panel test)"
click_label "h"
ENT2=$(geom find "⏎") || fail "A Enter key not in geometry (Shift-before-panel test)"
click_key "$(echo "$ENT2" | cut -d'|' -f1)" "$(echo "$ENT2" | cut -d'|' -f2)"
SH_TR=0
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=en target=ar chars=12 inserted=true' "$RT/kibo.log" && { SH_TR=1; break; }; sleep 0.1; done
[ "$SH_TR" = "1" ] && pass "A shifted key after the pre-latched Shift produced H in the panel (Hh translated)" || fail "A Shift-before-panel translation missing: $(grep '^KIBO translate' "$RT/kibo.log" | tail -2)"
EXP_SH=$(python3 -c 'import sys; print(sys.argv[1] + "EN<Hh>|ar|en", end="")' "$TXT_SH0")
if wait_field "$EXP_SH"; then pass "A Shift-before-panel result appeared in the app"; else fail "A Shift-before-panel result mismatch: got \"$(field_get text)\" expected \"$EXP_SH\""; fi
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after closing panel (Shift-before-panel test)"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))

echo "--- A: translation panel errors, edit-cancel and close button ---"
TXT1=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after reopening panel"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
for LAB in b o o m; do click_label "$LAB"; sleep 0.12; done
ACT_E0=$(field_get activations); [ -n "$ACT_E0" ] || ACT_E0=0
click_button tr_run
grep -q '^KIBO translate start provider=libretranslate chars=4' "$RT/kibo.log" && pass "A Translate button starts a request (chars=4)" || fail "A Translate button did not start: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
ERR_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO translate error="provider error (HTTP 400): bad input"' "$RT/kibo.log" && { ERR_OK=1; break; }; sleep 0.1; done
[ "$ERR_OK" = "1" ] && pass "A server error is reported as a clear translate error (HTTP 400: bad input)" || fail "A missing panel error log: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
if [ "$(field_get text)" = "$TXT1" ]; then pass "A failed translation inserted nothing into the app"; else fail "A failed translation changed the field: got \"$(field_get text)\""; fi
if [ "$(field_get activations)" = "$ACT_E0" ]; then pass "A failed panel request sent no Return to the app"; else fail "A activations changed on error"; fi
for _ in 1 2 3 4; do click_label "⌫"; sleep 0.12; done
for LAB in s l o w; do click_label "$LAB"; sleep 0.12; done
STARTS0=$(grep -c '^KIBO translate start ' "$RT/kibo.log")
click_button tr_run
for _ in $(seq 1 40); do [ "$(grep -c '^KIBO translate start ' "$RT/kibo.log")" -gt "$STARTS0" ] && break; sleep 0.1; done
click_label "⌫"
CANCEL_OK=0
for _ in $(seq 1 30); do grep -q '^KIBO translate cancelled=edit' "$RT/kibo.log" && { CANCEL_OK=1; break; }; sleep 0.1; done
[ "$CANCEL_OK" = "1" ] && pass "A editing the buffer cancels the in-flight request" || fail "A no cancelled=edit log"
sleep 0.9
if [ "$(field_get text)" = "$TXT1" ]; then pass "A cancelled request inserted nothing when its delayed reply arrived"; else fail "A stale reply changed the field: got \"$(field_get text)\""; fi
INSERTED=$(grep -c '^KIBO translate provider=.* inserted=true' "$RT/kibo.log")
[ "$INSERTED" = "2" ] && pass "A only the two earlier successful translations were inserted (inserted=true count=2)" || fail "A inserted=true count=$INSERTED"
click_button tr_close
N=$(wait_keys "$N") || fail "A no geometry block after close button"
grep -q '^KIBO translate panel=closed' "$RT/kibo.log" && pass "A close button (✕) closes the translation panel" || fail "A close button did not close the panel"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
click_key 1 1
if wait_field "${TXT1}s"; then pass "A after closing with ✕, key clicks inject into the app again"; else fail "A injection after ✕ failed: got \"$(field_get text)\""; fi

echo "--- A: word suggestions (local built-in word list) ---"
click_label "."
sleep 0.15
TXT3=$(field_get text)
for LAB in h e l l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT3}hello"; then pass "A accepting suggestion 0 completed 'hell' -> 'hello' in the app"; else fail "A suggestion accept failed: got \"$(field_get text)\" expected \"${TXT3}hello\""; fi
wait_log '^KIBO suggest accept word="hello" chars=1 inserted=true' && pass "A suggestion acceptance is logged (word=hello, 1 char inserted)" || fail "A no suggest accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
# Second slot: prefix 'hel' gives help, hello, helpful (shortest first); slot 1 is 'hello'.
click_label "."
sleep 0.15
TXT4=$(field_get text)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg1
if wait_field "${TXT4}hello"; then pass "A accepting suggestion slot 1 completed 'hel' -> 'hello'"; else fail "A slot-1 suggestion failed: got \"$(field_get text)\" expected \"${TXT4}hello\""; fi
wait_log '^KIBO suggest accept word="hello" chars=2 inserted=true' && pass "A slot-1 accept is logged (word=hello, 2 chars inserted)" || fail "A no slot-1 suggest accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
# Backspace refreshes the tracked word: 'hello' -> 'hell' -> slot 0 'hello'.
click_label "⌫"
sleep 0.2
BEFORE_BS=$(field_get text)
click_button sugg0
if wait_field "${BEFORE_BS}o"; then pass "A Backspace refreshed the suggestions ('hell' -> 'hello')"; else fail "A Backspace suggestion failed: got \"$(field_get text)\" expected \"${BEFORE_BS}o\""; fi
# A dot ends the word: no suggestion can fire after it.
click_label "."
sleep 0.15
TXT3=$(field_get text)
click_button sugg0
sleep 0.3
if [ "$(field_get text)" = "$TXT3" ]; then pass "A empty suggestion slot injects nothing after the word ended"; else fail "A empty suggestion slot changed the field: \"$(field_get text)\""; fi
# Shortest completion first: prefix 'th' suggests 'the' in slot 0.
TXT_TH=$(field_get text)
for LAB in t h; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_TH}the"; then pass "A prefix 'th' accepts 'the' in slot 0 (shortest completion first)"; else fail "A 'th' suggestion failed: got \"$(field_get text)\" expected \"${TXT_TH}the\""; fi
wait_log '^KIBO suggest accept word="the" chars=1 inserted=true' && pass "A 'th' accept logged (word=the, 1 char inserted)" || fail "A no 'the' accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
# End the word so the capitalized test starts from a clean tracker.
click_label "."
sleep 0.15
# Capitalized prefix: Shift+H, e, l -> typed "Hel"; accepting 'hello' types "lo" -> "Hello".
TXT5=$(field_get text)
click_label "⇧"
N=$(wait_keys "$N") || fail "A no geometry block after Shift (suggestion case test)"
click_label "H"
N=$(wait_keys "$N") || fail "A no geometry block after shifted H"
for LAB in e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg1
if wait_field "${TXT5}Hello"; then pass "A capitalized prefix 'Hel' + slot 1 (hello) completed to 'Hello'"; else fail "A capitalized suggestion failed: got \"$(field_get text)\" expected \"${TXT5}Hello\""; fi
wait_log '^KIBO suggest accept word="Hello" chars=2 inserted=true' && pass "A capitalized accept logged (word=Hello, 2 chars inserted)" || fail "A no capitalized accept log"
# Personal dictionary word added by the CLI before startup: 'kib' -> 'kiboword'.
click_label "."
sleep 0.15
TXT_D=$(field_get text)
for LAB in k i b; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_D}kiboword"; then pass "A personal dictionary word 'kiboword' completed from prefix 'kib'"; else fail "A personal dictionary suggestion failed: got \"$(field_get text)\" expected \"${TXT_D}kiboword\""; fi
DICT_OK=0
for _ in $(seq 1 25); do grep -q '^KIBO suggest accept word="kiboword" chars=5 inserted=true' "$RT/kibo.log" && { DICT_OK=1; break; }; sleep 0.1; done
[ "$DICT_OK" = "1" ] && pass "A personal dictionary accept logged (word=kiboword, 5 chars inserted)" || fail "A no personal dictionary accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"

echo "--- A: translation target picker, persistence and swap ---"
TXT2=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after reopening panel for target"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
click_button tr_target
N=$(wait_keys "$N") || fail "A no geometry block after target button"
if [ "$(geom page)" = "languages" ]; then pass "A target button opens the language page (page=languages)"; else fail "A page after target button: $(geom page)"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
FR=$(geom find "French") || fail "A French language key not in geometry"
click_key "$(echo "$FR" | cut -d'|' -f1)" "$(echo "$FR" | cut -d'|' -f2)"
N=$(wait_keys "$N") || fail "A no geometry block after picking French"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate target=fr saved=true' "$RT/kibo.log"; then pass "A picking French sets target=fr, saves it and returns to the key rows"; else fail "A target pick failed: page=$(geom page) log=$(grep '^KIBO translate target' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["target"]=="fr", t
assert t["provider"]=="libretranslate" and t["network_consent"] is True, t
PY
then pass "A last target is persisted in config.json without losing provider settings"; else fail "A config.json after target pick: $(cat "$RT/config/kibo/config.json")"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
echo "--- A: translation source picker ---"
click_button tr_source
N=$(wait_keys "$N") || fail "A no geometry block after source button"
if [ "$(geom page)" = "languages" ] && grep -q '^KIBO translate languages=open mode=source' "$RT/kibo.log"; then pass "A source button opens the language page in source mode"; else fail "A source picker did not open: page=$(geom page)"; fi
if geom find "Auto" > /dev/null; then pass "A source language page includes an Auto key"; else fail "A Auto key missing from source language page"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
ES=$(geom find "Spanish") || fail "A Spanish language key not in geometry"
click_key "$(echo "$ES" | cut -d'|' -f1)" "$(echo "$ES" | cut -d'|' -f2)"
N=$(wait_keys "$N") || fail "A no geometry block after picking Spanish source"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate source=es saved=true' "$RT/kibo.log"; then pass "A picking Spanish sets source=es, saves it and returns to the key rows"; else fail "A source pick failed: page=$(geom page) log=$(grep '^KIBO translate source' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="es" and t["target"]=="fr", t
PY
then pass "A explicit source is persisted (source=es, target=fr)"; else fail "A config.json after source pick: $(cat "$RT/config/kibo/config.json")"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
# The picked explicit source must be sent to the provider (TL-09).
click_button tr_run
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=es target=fr chars=13 inserted=true' "$RT/kibo.log" && break; sleep 0.1; done
grep -q '^KIBO translate provider=libretranslate source=es target=fr chars=13 inserted=true' "$RT/kibo.log" && pass "A explicit source pick sends source=es target=fr for the buffer" || fail "A explicit source request missing: $(grep '^KIBO translate' "$RT/kibo.log" | tail -3)"
if python3 - "$RT/tr_requests.jsonl" <<'PY'
import json,sys
lines=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
body=lines[-1]["body"]
assert body=={"q":"slo","source":"es","target":"fr","format":"text"}, body
PY
then pass "A translation request carried the picked explicit source (q=slo, source=es, target=fr)"; else fail "A explicit source request unexpected: $(tail -1 "$RT/tr_requests.jsonl" 2>/dev/null)"; fi
EXP_SRC="${TXT2}EN<slo>|fr|es"
if wait_field "$EXP_SRC"; then pass "A explicit-source result was typed into the focused app"; else fail "A explicit-source insertion: got \"$(field_get text)\" expected \"$EXP_SRC\""; fi
TXT2=$(field_get text)
# Choose Auto again so the following swap test sees the same auto source.
click_button tr_source
N=$(wait_keys "$N") || fail "A no geometry block after source button (Auto)"
click_label "Auto"
N=$(wait_keys "$N") || fail "A no geometry block after picking Auto source"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate source=auto saved=true' "$RT/kibo.log"; then pass "A picking Auto restores local source detection (source=auto)"; else fail "A Auto source pick failed: page=$(geom page) log=$(grep '^KIBO translate source' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="auto" and t["target"]=="fr", t
PY
then pass "A Auto source is persisted (source=auto, target=fr)"; else fail "A config.json after Auto pick: $(cat "$RT/config/kibo/config.json")"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
# The successful explicit-source request cleared the buffer: type hello.
for LAB in h e l l o; do click_label "$LAB"; sleep 0.12; done
click_button tr_swap
grep -q '^KIBO translate swap source=fr target=en saved=true' "$RT/kibo.log" && pass "A swap uses the typed text language: source=fr (old target), target=en (detected)" || fail "A swap log: $(grep '^KIBO translate swap' "$RT/kibo.log" | tail -2)"
if [ "$(field_get text)" = "$TXT2" ]; then pass "A swap cleared the panel buffer without injecting into the app"; else fail "A swap changed the field: got \"$(field_get text)\""; fi
click_button tr_swap
grep -q '^KIBO translate swap source=en target=fr saved=true' "$RT/kibo.log" && pass "A second swap uses the explicit source and swaps back" || fail "A second swap log: $(grep '^KIBO translate swap' "$RT/kibo.log" | tail -2)"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="en" and t["target"]=="fr", t
PY
then pass "A swapped languages are persisted (source=en, target=fr)"; else fail "A config.json after swap: $(cat "$RT/config/kibo/config.json")"; fi
# A slow request cancelled by swap must not inject into the app.
for LAB in s l o w; do click_label "$LAB"; sleep 0.12; done
INSERTED0=$(grep -c 'inserted=true' "$RT/kibo.log" || true)
click_label "⏎"
grep -q '^KIBO translate start provider=libretranslate chars=4' "$RT/kibo.log" || fail "A slow request (chars=4) did not start"
click_button tr_swap
grep -q '^KIBO translate swap source=fr target=en saved=true' "$RT/kibo.log" && pass "A swap while a request is running switches to source=fr target=en" || fail "A swap during request log: $(grep '^KIBO translate swap' "$RT/kibo.log" | tail -1)"
grep -q '^KIBO translate cancelled=edit' "$RT/kibo.log" && pass "A swap cancels the in-flight request (cancelled=edit)" || fail "A no cancelled=edit after swap during request"
sleep 1.2
INSERTED1=$(grep -c 'inserted=true' "$RT/kibo.log" || true)
if [ "$INSERTED1" = "$INSERTED0" ] && [ "$(field_get text)" = "$TXT2" ]; then pass "A the stale reply was dropped: nothing was injected into the app"; else fail "A stale reply after swap: inserted $INSERTED0->$INSERTED1 field=\"$(field_get text)\""; fi
# Closing the panel from the language page returns to the key rows.
click_button tr_target
N=$(wait_keys "$N") || fail "A no geometry block after target button (close test)"
[ "$(geom page)" = "languages" ] || fail "A page not languages before close test: $(geom page)"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after closing panel (languages test)"
if [ "$(geom page)" = "letters" ] && grep -q '^KIBO translate panel=closed' "$RT/kibo.log"; then pass "A closing the panel on the language page returns to the key rows"; else fail "A page after closing on languages: $(geom page)"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))

FO0=$(field_get entry_focus_out); [ -n "$FO0" ] || FO0=0
TABK=$(geom find "⇥") || fail "A Tab key not in geometry"
click_key "$(echo "$TABK" | cut -d'|' -f1)" "$(echo "$TABK" | cut -d'|' -f2)"
TAB_OK=0
for _ in $(seq 1 40); do FO=$(field_get entry_focus_out); [ "${FO:-0}" -gt "$FO0" ] && { TAB_OK=1; break; }; sleep 0.1; done
[ "$TAB_OK" = "1" ] && pass "A Tab was delivered as a key event (Entry focus moved to the next widget: focus_out $FO0 -> $FO)" || fail "A Tab not delivered (entry_focus_out stayed $FO0)"
wait_log '^KIBO key control=tab injected=true' && pass "A Tab sent as key event (control=tab)" || fail "A no tab control log"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "A window focus stayed in the app through control keys and Tab (focus_cycles=1)"
else
  fail "A focus changed after control keys: active=$(field_get active) cycles=$(field_get focus_cycles)"
fi

echo "--- A: vertical arrow keys (Up, Down) ---"
BEFORE_UD=$(field_get text)
for pair in "↑:up" "↓:down"; do
  LABEL=${pair%%:*}; NAME=${pair##*:}
  K=$(geom find "$LABEL") || { fail "A navigation key $LABEL not in geometry"; continue; }
  click_key "$(echo "$K" | cut -d'|' -f1)" "$(echo "$K" | cut -d'|' -f2)"
  OK=0
  for _ in $(seq 1 25); do grep -q "^KIBO key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "A $LABEL sent as key event (control=$NAME)" || fail "A navigation key $LABEL not logged"
done
if [ "$(field_get text)" = "$BEFORE_UD" ]; then pass "A Up/Down arrows left the field text unchanged"; else fail "A Up/Down changed the field: got \"$(field_get text)\""; fi

echo "--- A: drag grip by (+40,-30) ---"
G=$(geom button grip); GX=$(echo "$G" | cut -d'|' -f1); GY=$(echo "$G" | cut -d'|' -f2)
"$INJECT" pointer-drag --x1 $((OX + GX)) --y1 $((OY + GY)) --x2 $((OX + GX + 40)) --y2 $((OY + GY - 30)) --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "A pointer-drag failed: $(tail -1 "$RT/click.err")"
for _ in $(seq 1 30); do grep -q '^KIBO moved mode=layer-shell side_margin=64 bottom_margin=54' "$RT/kibo.log" && break; sleep 0.1; done
MV=$(grep -m1 '^KIBO moved' "$RT/kibo.log"); echo "move log: $MV"
if echo "$MV" | grep -q 'side_margin=64 bottom_margin=54'; then pass "A grip drag moved margins to side=64 bottom=54"; else fail "A drag move log unexpected: $MV"; fi
sleep 0.4
MOVED=$(bbox_take "$RT/shot_moved.png"); echo "screenshot moved: $MOVED"
expect_near "A dragged window x (64)" 64 "$(bbox_field "$MOVED" x)" 4
expect_near "A dragged window y (720-54-height)" $((720 - 54 - M_H)) "$(bbox_field "$MOVED" y)" 4

echo "--- A: remote commands hide, show, quit ---"
"$KIBO" hide > "$RT/hide.out" 2>&1
sleep 0.8
HIDDEN=$(bbox_take "$RT/shot_hidden.png"); echo "screenshot hidden: $HIDDEN"
if [ "$(bbox_field "$HIDDEN" found)" = "-1" ]; then pass "A remote 'kibo hide' hid the keyboard window"; else fail "A window still visible after hide: $HIDDEN"; fi
"$KIBO" show > "$RT/show.out" 2>&1
SHOWN=""
for _ in $(seq 1 40); do
  SHOWN=$(bbox_take "$RT/shot_shown.png")
  case "$SHOWN" in *'"found": true'*) break;; esac
  sleep 0.2
done
echo "screenshot shown: $SHOWN"
case "$SHOWN" in *'"found": true'*) pass "A remote 'kibo show' showed the keyboard again (single instance)";; *) fail "A window not shown after 'kibo show'";; esac
"$KIBO" quit > "$RT/quit.out" 2>&1
QUIT_OK=0
for _ in $(seq 1 40); do
  if ! kill -0 "$KIBO_PID" 2>/dev/null; then QUIT_OK=1; break; fi
  sleep 0.1
done
if [ "$QUIT_OK" = "1" ]; then pass "A remote 'kibo quit' terminated the running instance"; KIBO_PID=""; else fail "A kibo process still running after 'kibo quit'"; fi
sleep 0.5

# =====================================================================
# Phase B — fresh instance, switch to Arabic
# =====================================================================
echo ""
echo "=== Phase B: fresh instance, language switch -> Arabic ==="
start_kibo
if echo "$READY" | grep -q '^KIBO ready backend=wayland-vkbd layout=us'; then
  pass "B fresh instance started on us"
else
  fail "B ready line unexpected: $READY"
fi
take_bbox "$RT/shot_b_initial.png" "B initial"
[ "$OX" -lt 0 ] && { fail "B keyboard window not found"; exit 1; }
start_field

echo "--- B: language button switches the system layout to Arabic ---"
click_button lang
for _ in $(seq 1 40); do grep -q '^KIBO layout switched' "$RT/kibo.log" && break; sleep 0.1; done
SW=$(grep -m1 '^KIBO layout switched' "$RT/kibo.log"); echo "switch log: $SW"
if echo "$SW" | grep -q 'name="Arabic" xkb=ara via="sway IPC"'; then pass "B language button switched the system layout via sway IPC (name=Arabic, xkb=ara)"; else fail "B layout switch log unexpected: $SW"; fi
SYS=$(swaymsg -t get_inputs -r 2>/dev/null | python3 -c "import json,sys; d=json.load(sys.stdin); ks=[i for i in d if i.get('type')=='keyboard']; print(ks[0].get('xkb_active_layout_name') if ks else '')")
[ "$SYS" = "Arabic" ] && pass "B Sway system state confirms active layout Arabic" || fail "B Sway active layout is \"$SYS\""
N=$(wait_keys "$N") || fail "B no geometry block after layout switch"
META=$(geom meta); echo "meta ara: $META"
if [ "$(echo "$META" | cut -d'|' -f1)" = "ara" ] && [ "$(meta_shift)" = "0" ]; then pass "B rows rebuilt from the Arabic layout (layout=ara shift=0)"; else fail "B Arabic meta unexpected: $META"; fi
A00=$(geom key 0 0 | cut -d'|' -f1); A10=$(geom key 1 0 | cut -d'|' -f1)
echo "arabic keys: row0col0=$A00 row1col0=$A10"
[ "$A00" = "ض" ] && pass "B ara row0 col0 = ض" || fail "B ara row0 col0 label: $A00"
[ "$A10" = "ش" ] && pass "B ara row1 col0 = ش" || fail "B ara row1 col0 label: $A10"

echo "--- B: lam-alef key ---"
LA=$(geom find "لا") || { fail "B lam-alef key not found in geometry"; LA="0|0"; }
LA_ROW=$(echo "$LA" | cut -d'|' -f1); LA_COL=$(echo "$LA" | cut -d'|' -f2)
echo "lam-alef at row=$LA_ROW col=$LA_COL"
click_key "$LA_ROW" "$LA_COL"
EXP=$(python3 -c 'print("\u0644\u0627", end="")')
if wait_field "$EXP"; then pass "B lam-alef key typed U+0644 U+0627 (not U+FEFB)"; else fail "B expected lam-alef got \"$(field_get text)\""; fi
wait_log '^KIBO key label="لا" text="لا" codepoints=U+0644,U+0627 injected=true' && pass "B key log confirms codepoints=U+0644,U+0627" || fail "B lam-alef key log missing"

echo "--- B: Arabic letter ش ---"
click_key 1 0
EXP=$(python3 -c 'print("\u0644\u0627\u0634", end="")')
if wait_field "$EXP"; then pass "B Arabic letter key typed ش (U+0634)"; else fail "B expected لاش got \"$(field_get text)\""; fi

echo "--- B: Arabic Shift -> fatha ---"
click_key 2 0
N=$(wait_keys "$N") || fail "B no geometry block after Arabic Shift"
SH=$(geom key 0 0 | cut -d'|' -f1)
echo "ara shift row0 col0 label=$SH meta=$(geom meta)"
if [ "$(meta_shift)" = "1" ] && [ "$SH" = "◌َ" ]; then pass "B Arabic shift level shows fatha with dotted circle (◌َ)"; else fail "B Arabic shift key label unexpected: $SH"; fi
click_key 0 0
N=$(wait_keys "$N") || fail "B no geometry block after fatha key"
EXP=$(python3 -c 'print("\u0644\u0627\u0634\u064e", end="")')
if wait_field "$EXP"; then pass "B shifted Arabic key typed fatha U+064E"; else fail "B expected [0644,0627,0634,064E], got \"$(field_get text)\" codepoints $(python3 -c 'import json,sys; d=json.load(open(sys.argv[1],encoding="utf-8")); print(d.get("codepoints"))' "$RT/field.json")"; fi
wait_log 'codepoints=U+064E injected=true' && pass "B key log confirms fatha codepoint U+064E" || fail "B fatha key log missing"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "B focus stayed in the app through Arabic typing (active=true, focus_cycles=1)"
else
  fail "B focus changed: active=$(field_get active) cycles=$(field_get focus_cycles)"
fi

echo "--- B: Arabic word suggestion ---"
# A dot ends the current word (the fatha before it is a mark, not a break).
click_label "."
sleep 0.15
for LAB in م ر ح; do click_label "$LAB"; sleep 0.15; done
click_button sugg0
EXP_SUG=$(python3 -c 'print("\u0644\u0627\u0634\u064e.\u0645\u0631\u062d\u0628\u0627", end="")')
if wait_field "$EXP_SUG"; then pass "B accepting suggestion 0 completed 'مرح' -> 'مرحبا' in the app"; else fail "B Arabic suggestion failed: got \"$(field_get text)\" expected \"$EXP_SUG\""; fi
# Hamza-insensitive matching: typed 'ان' suggests 'أنا' first, and accepting
# replaces the typed prefix with the correctly spelled word.
click_label "."
sleep 0.15
for LAB in ا ن; do click_label "$LAB"; sleep 0.15; done
TXT_HAMZA=$(field_get text)
click_button sugg0
EXP_HAMZA=$(python3 -c 'import sys; print(sys.argv[1][:-2] + "\u0623\u0646\u0627", end="")' "$TXT_HAMZA")
if wait_field "$EXP_HAMZA"; then pass "B hamza-insensitive suggestion: 'ان' -> slot 0 'أنا' replaced the typed prefix"; else fail "B hamza suggestion failed: got \"$(field_get text)\" expected \"$EXP_HAMZA\""; fi
wait_log '^KIBO suggest accept word="أنا" chars=3 inserted=true' && pass "B 'أنا' accept logged (word=أنا, 3 chars replaced)" || fail "B no أنا accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
echo "--- B: hide cancels long typing in progress (Wayland vkbd) ---"
TY_C_LEN=$(field_len)
TY_C_FULL=$((TY_C_LEN + 5000))
click_button tr
N=$(wait_keys "$N") || fail "B no geometry block after opening panel (cancel test)"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
for LAB in ط و ي ل; do click_label "$LAB"; sleep 0.12; done
TY_STARTS_BEFORE=$(grep -c '^KIBO translate start' "$RT/kibo.log" || true)
click_label "⏎"
TY_STARTED=0
for _ in $(seq 1 60); do
  TY_NOW=$(grep -c '^KIBO translate start' "$RT/kibo.log" || true)
  [ "${TY_NOW:-0}" -gt "$TY_STARTS_BEFORE" ] && { TY_STARTED=1; break; }
  sleep 0.05
done
TY_GREW=0
for _ in $(seq 1 200); do TY_L=$(field_len); [ "$TY_L" -gt "$TY_C_LEN" ] && { TY_GREW=1; break; }; sleep 0.03; done
"$KIBO" hide > "$RT/hide_cancel.out" 2>&1
TY_CANCEL=0
for _ in $(seq 1 80); do grep -q '^KIBO translate provider=libretranslate source=.* target=.* chars=5000 inserted=false error="cancelled"' "$RT/kibo.log" && { TY_CANCEL=1; break; }; sleep 0.1; done
sleep 0.3
TY_L1=$(field_len)
sleep 0.6
TY_L2=$(field_len)
if [ "$TY_STARTED" = "1" ] && [ "$TY_GREW" = "1" ] && [ "$TY_CANCEL" = "1" ]; then
  pass "B hide cancelled the 5000-char translation typing in progress (worker reported cancelled)"
else
  fail "B cancel not reported: started=$TY_STARTED grew=$TY_GREW cancel=$TY_CANCEL log=$(grep '^KIBO translate provider' "$RT/kibo.log" | tail -1)"
fi
if [ "$TY_L1" = "$TY_L2" ] && [ "$TY_L2" -lt "$TY_C_FULL" ] && [ "$TY_L2" -gt "$TY_C_LEN" ]; then
  pass "B typing stopped after hide (field settled at $TY_L2 chars, start $TY_C_LEN, a full run would be $TY_C_FULL)"
else
  fail "B typing did not stop after hide: $TY_L1 -> $TY_L2 (start $TY_C_LEN, full $TY_C_FULL)"
fi
"$KIBO" quit > "$RT/quit_b.out" 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "B quit closed the second instance"; KIBO_PID=""; else fail "B second instance still running"; fi

# =====================================================================
# Phase B2 — suggestions disabled in config
# =====================================================================
echo ""
echo "=== Phase B2: suggestions disabled in config ==="
python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
p=sys.argv[1]
d=json.load(open(p,encoding="utf-8"))
d.setdefault("keyboard",{})["suggestions"]=False
json.dump(d,open(p,"w",encoding="utf-8"),ensure_ascii=False,indent=2)
PY
start_kibo
take_bbox "$RT/shot_b2_initial.png" "B2 initial"
start_field
ACCEPTS0=$(grep -c '^KIBO suggest accept' "$RT/kibo.log" || true)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
sleep 0.4
ACCEPTS1=$(grep -c '^KIBO suggest accept' "$RT/kibo.log" || true)
if [ "$(field_get text)" = "hel" ] && [ "$ACCEPTS1" = "$ACCEPTS0" ]; then pass "B2 suggestions=false: the bar stays empty and clicking a slot injects nothing"; else fail "B2 suggestions=false failed: field=\"$(field_get text)\" accepts $ACCEPTS0->$ACCEPTS1"; fi
"$KIBO" quit > "$RT/quit_b2.out" 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "B2 quit closed the suggestions-disabled instance"; KIBO_PID=""; else fail "B2 instance still running"; fi

# =====================================================================
# Phase C — tray icon registration with the Phase 0 mock watcher
# =====================================================================
echo ""
echo "=== Phase C: tray icon with mock StatusNotifierWatcher ==="
SNI="$HOME/kibo-target-sni/debug/kibo-sni"
if [ -x "$SNI" ]; then
  "$SNI" --mock-watcher --run-for 40 > "$RT/mock-sni.log" 2>&1 &
  SNI_PID=$!
  sleep 1.5
  echo "mock watcher: $(head -2 "$RT/mock-sni.log" | tr '\n' '|')"
  start_kibo
  if echo "$READY" | grep -q 'tray=registered'; then
    pass "C product tray registered against watcher + host (tray=registered)"
  else
    fail "C product tray not registered: $READY"
  fi
  "$KIBO" quit > "$RT/quit_c.out" 2>&1
  for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
  if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "C quit closed the tray session instance"; KIBO_PID=""; else fail "C tray session instance still running"; fi
  kill "$SNI_PID" 2>/dev/null; SNI_PID=""
else
  echo "SKIP Phase C: $SNI is not built"
fi

# =====================================================================
# Phase D — numbers/symbols page, emoji picker, clipboard history
# =====================================================================
echo ""
echo "=== Phase D: 123/symbols, emoji and clipboard pages ==="
start_field
start_kibo
if echo "$READY" | grep -q 'clipboard=wlr-data-control'; then
  pass "D ready: clipboard watcher active (clipboard=wlr-data-control)"
else
  fail "D ready line missing clipboard=wlr-data-control: $READY"
fi
sync_origin() {
  # Layer-shell keeps the left and bottom anchors: the top edge moves when a
  # page switch changes the window height.
  local meta h
  meta=$(geom meta) || return 1
  h=$(echo "$meta" | cut -d'|' -f5)
  OX=24
  OY=$((720 - 24 - h))
}
N=$(grep -c '^KIBO keys_end' "$RT/kibo.log")
take_bbox "$RT/shot_d_initial.png" "D initial"
[ "$OX" -lt 0 ] && { fail "D keyboard window not found"; exit 1; }

click_button mode
N=$(wait_keys "$N") || fail "D no geometry block after 123 button"; sync_origin
if [ "$(geom page)" = "symbols" ]; then pass "D mode button opens the numbers/symbols page (page=symbols)"; else fail "D page after mode click: $(geom page)"; fi
BS_COUNT=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log" | grep -c 'label="⌫"')
if [ "$BS_COUNT" = "1" ]; then pass "D symbols page has exactly one Backspace key (row 2)"; else fail "D symbols page Backspace count=$BS_COUNT"; fi
S7=$(geom find "7") || fail "D key '7' not on symbols page"
click_key "$(echo "$S7" | cut -d'|' -f1)" "$(echo "$S7" | cut -d'|' -f2)"
if wait_field "7"; then pass "D symbols page: clicking '7' typed 7"; else fail "D symbols page typing failed: got \"$(field_get text)\""; fi
BS=$(geom find "⌫") || fail "D symbols page has no Backspace key"
click_key "$(echo "$BS" | cut -d'|' -f1)" "$(echo "$BS" | cut -d'|' -f2)"
if wait_field ""; then pass "D symbols page: Backspace key removed the character"; else fail "D symbols Backspace failed: got \"$(field_get text)\""; fi
click_button mode
N=$(wait_keys "$N") || fail "D no geometry block after abc button"; sync_origin
if [ "$(geom page)" = "letters" ]; then pass "D mode button (abc) returns to the letters page"; else fail "D page after second mode click: $(geom page)"; fi

echo "--- D: emoji picker ---"
click_button emoji
N=$(wait_keys "$N") || fail "D no geometry block after emoji button"; sync_origin
if [ "$(geom page)" = "emoji" ]; then pass "D emoji button opens the emoji page (page=emoji)"; else fail "D page after emoji click: $(geom page)"; fi
E0=$(geom find "😀") || fail "D emoji 😀 not found in geometry"
click_key "$(echo "$E0" | cut -d'|' -f1)" "$(echo "$E0" | cut -d'|' -f2)"
if wait_field "😀"; then pass "D emoji page: clicking 😀 typed 😀 (U+1F600)"; else fail "D emoji typing failed: got \"$(field_get text)\""; fi
E1=$(geom find "❤") || fail "D emoji ❤ not found in geometry"
click_key "$(echo "$E1" | cut -d'|' -f1)" "$(echo "$E1" | cut -d'|' -f2)"
if wait_field "😀❤"; then pass "D emoji page: clicking ❤ typed ❤ (U+2764)"; else fail "D second emoji failed: got \"$(field_get text)\""; fi
wait_log 'codepoints=U+1F600 injected=true' && pass "D key log confirms emoji codepoint U+1F600" || fail "D emoji key log missing"

# =====================================================================
echo "--- D: clipboard history ---"
click_button clip
N=$(wait_keys "$N") || fail "D no geometry block after clip button"; sync_origin
if [ "$(geom page)" = "clipboard" ]; then pass "D clipboard button opens the history page (page=clipboard)"; else fail "D page after clip click: $(geom page)"; fi
if [ "$(geom key 0 0 | cut -d'|' -f1)" = "⌫" ]; then pass "D empty clipboard page still offers Backspace/space/Enter"; else fail "D empty clipboard page keys: $(geom key 0 0)"; fi
printf 'clip نص' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy failed: $(tail -1 "$RT/wl-copy.err")"
CLIP_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=7 entries=1' "$RT/kibo.log" && { CLIP_OK=1; break; }; sleep 0.1; done
[ "$CLIP_OK" = "1" ] && pass "D clipboard watcher reported 'clip نص' without focus (chars=7 entries=1)" || fail "D no clipboard text log: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
N=$(wait_keys "$N") || fail "D no geometry block after clipboard text arrived"; sync_origin
CL=$(geom find "clip نص") || fail "D clipboard entry not in geometry: $(geom key 0 0)"
click_key "$(echo "$CL" | cut -d'|' -f1)" "$(echo "$CL" | cut -d'|' -f2)"
if wait_field "😀❤clip نص"; then pass "D clicking the clipboard entry typed its text into the app"; else fail "D clipboard paste failed: got \"$(field_get text)\""; fi
printf 'second' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy #2 failed"
CLIP2=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=6 entries=2' "$RT/kibo.log" && { CLIP2=1; break; }; sleep 0.1; done
[ "$CLIP2" = "1" ] && pass "D second copy added a new history entry (entries=2)" || fail "D second clipboard text not reported"
N=$(wait_keys "$N") || fail "D no geometry block after second clipboard entry"; sync_origin
R_FIRST=$(geom find "second" | cut -d'|' -f1); R_OLD=$(geom find "clip نص" | cut -d'|' -f1)
if [ "$R_FIRST" = "0" ] && [ "$R_OLD" = "1" ]; then pass "D history is newest-first (second=row 0, clip نص=row 1)"; else fail "D history order wrong: second row=$R_FIRST clip row=$R_OLD"; fi
SEC=$(geom find "second")
click_key "$(echo "$SEC" | cut -d'|' -f1)" "$(echo "$SEC" | cut -d'|' -f2)"
if wait_field "😀❤clip نصsecond"; then pass "D clicking the newest entry typed 'second'"; else fail "D newest entry paste failed: got \"$(field_get text)\""; fi

# =====================================================================
echo "--- D: multi-line clipboard text and size limits ---"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
printf 'line1\nline2' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy multi-line failed"
ML=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=11 entries=3' "$RT/kibo.log" && { ML=1; break; }; sleep 0.1; done
[ "$ML" = "1" ] && pass "D multi-line copy stored in history (chars=11 entries=3)" || fail "D multi-line copy not reported: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
N=$(wait_keys "$N") || fail "D no geometry block after multi-line entry"; sync_origin
MLG=$(geom find "line1 line2") || fail "D multi-line entry label not summarized to one line: $(geom key 0 0)"
click_key "$(echo "$MLG" | cut -d'|' -f1)" "$(echo "$MLG" | cut -d'|' -f2)"
if wait_field "😀❤clip نصsecondline1line2"; then pass "D multi-line entry typed both lines (line1, Enter, line2)"; else fail "D multi-line typing failed: got \"$(field_get text)\""; fi
ACT1=0
for _ in $(seq 1 40); do ACT=$(field_get activations); [ "${ACT:-0}" -gt "$ACT0" ] && { ACT1=1; break; }; sleep 0.1; done
[ "$ACT1" = "1" ] && pass "D multi-line entry sent Enter between the lines (activations $ACT0 -> $ACT)" || fail "D no Enter activation for multi-line entry (stayed $ACT0)"
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then
  pass "D focus stayed in the app through pages, emoji and clipboard clicks (focus_cycles=1)"
else
  fail "D focus changed: active=$(field_get active) cycles=$(field_get focus_cycles)"
fi
click_button clip
N=$(wait_keys "$N") || fail "D no geometry block after leaving the clipboard page"; sync_origin
if [ "$(geom page)" = "letters" ]; then pass "D clipboard button again returns to the letters page"; else fail "D page after second clip click: $(geom page)"; fi
# Oversized text is checked on the letters page: the error is still logged, and
# the status line does not change the window height while clicking.
BIG=$(python3 -c 'print("x"*2500, end="")')
printf '%s' "$BIG" | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy big text failed"
BIG_ERR=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard error=.*too large.*2500' "$RT/kibo.log" && { BIG_ERR=1; break; }; sleep 0.1; done
[ "$BIG_ERR" = "1" ] && pass "D oversized clipboard text (2500 chars) refused with an honest error (limit 2000)" || fail "D no too-large error: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"

"$KIBO" quit > "$RT/quit_d.out" 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "D quit closed the pages instance"; KIBO_PID=""; else fail "D pages instance still running"; fi

echo "kibo log errors (stderr lines, phase D):"
grep -vE '^(KIBO |$)' "$RT/kibo.log" | head -10
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

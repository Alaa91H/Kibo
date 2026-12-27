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
if "$KIBO" dictionary add "fuck" > "$RT/dict_filtered.out" 2>&1 || grep -q "^fuck$" "$DICT"; then
  fail "dictionary add accepted a filtered English word"
else
  pass "dictionary add rejects a word on the profanity filter list"
fi
if "$KIBO" dictionary add "شرموطة" > "$RT/dict_filtered_ar.out" 2>&1 || grep -q "شرموطة" "$DICT"; then
  fail "dictionary add accepted a filtered Arabic word"
else
  pass "dictionary add rejects an Arabic word on the profanity filter list"
fi
if "$KIBO" dictionary add "fuckش" > "$RT/dict_mixed.out" 2>&1 || grep -q "fuckش" "$DICT"; then
  fail "dictionary add accepted a word that mixes Arabic and Latin letters"
else
  pass "dictionary add rejects a word that mixes Arabic and Latin letters"
fi
OUT=$("$KIBO" dictionary add "مرحبا" 2>&1)
[ "$OUT" = "added: مرحبا" ] && pass "dictionary add accepts Arabic words" || fail "dictionary Arabic add: $OUT"
printf '# exported words\nKiboword\nZebra\n' > "$RT/dict_import.txt"
OUT=$("$KIBO" dictionary import "$RT/dict_import.txt" 2>&1)
[ "$OUT" = "imported: 1 new words (total 3)" ] && pass "dictionary import merges a file and skips duplicates (total 3)" || fail "dictionary import: $OUT"
printf 'goodword\nfuck\n' > "$RT/dict_import_bad.txt"
if "$KIBO" dictionary import "$RT/dict_import_bad.txt" > "$RT/dict_import_bad.out" 2>&1 || "$KIBO" dictionary list | grep -q "^goodword$"; then
  fail "dictionary import accepted a file with a filtered word"
else
  pass "dictionary import rejects a file with a filtered word and adds nothing"
fi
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
K00=$(geom key 0 0); K11=$(geom key 1 1); ROW2_LAST=$(geom key 2 12); R33=$(geom key 3 6)
echo "us keys: row0col0=$K00 row1col1=$K11 row2col12=$ROW2_LAST row3col6=$R33"
[ "$(echo "$K00" | cut -d'|' -f1)" = "q" ] && pass "A us row0 col0 = q" || fail "A us row0 col0 label: $K00"
[ "$(echo "$K11" | cut -d'|' -f1)" = "s" ] && pass "A us row1 col1 = s" || fail "A us row1 col1 label: $K11"
[ "$(echo "$ROW2_LAST" | cut -d'|' -f1)" = "⌫" ] && pass "A home row ends with Backspace (row2 col12)" || fail "A row2 col12 label: $ROW2_LAST"
[ "$(echo "$R33" | cut -d'|' -f1)" = "⏎" ] && pass "A space row ends with Enter (row3 col6)" || fail "A row3 col6 label: $R33"
# KBoard port K0: Ctrl, Alt and Super share the space row; Esc joins the nav row.
ROW3=""
for C in 0 1 2 3 4 5 6; do ROW3="$ROW3$(geom key 3 "$C" 2>/dev/null | cut -d'|' -f1)|"; done
[ "$ROW3" = "Ctrl|Alt|Super|,|Space|.|⏎|" ] && pass "A space row holds Ctrl, Alt and Super with punctuation, space and Enter" || fail "A space row labels: $ROW3"
ROW4=""
for C in 0 1 2 3 4 5 6 7 8 9 10; do ROW4="$ROW4$(geom key 4 "$C" 2>/dev/null | cut -d'|' -f1)|"; done
[ "$ROW4" = "Esc|⇥|←|→|⌦|↑|↓|Home|End|PgUp|PgDn|" ] && pass "A navigation row merges Esc with Tab, arrows, Delete, Home/End and PageUp/PageDown" || fail "A nav row labels: $ROW4"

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
click_key 3 6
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
USAGE="$XDG_DATA_HOME/kibo/usage.txt"
wait_log '^KIBO usage recorded count=1' && pass "A accepted word usage is logged as a count only" || fail "A no usage recorded log: $(grep '^KIBO usage' "$RT/kibo.log" | tail -2)"
for _ in $(seq 1 30); do grep -q '^hello 1$' "$USAGE" 2>/dev/null && break; sleep 0.1; done
if grep -q '^hello 1$' "$USAGE" 2>/dev/null; then pass "A accepting 'hello' recorded one usage count (hello 1)"; else fail "A usage file missing 'hello 1': $(cat "$USAGE" 2>&1)"; fi
[ "$(stat -c %a "$USAGE" 2>/dev/null)" = "600" ] && pass "A usage file is owner-only (0600)" || fail "A usage file mode: $(stat -c %a "$USAGE" 2>&1)"
# Learned usage: the accepted word 'hello' now ranks first for 'hel' (ahead of shorter 'help').
click_label "."
sleep 0.15
TXT4=$(field_get text)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT4}hello"; then pass "A learned 'hello' ranks first for 'hel' and slot 0 completed it"; else fail "A learned ranking failed: got \"$(field_get text)\" expected \"${TXT4}hello\""; fi
wait_log '^KIBO suggest accept word="hello" chars=2 inserted=true' && pass "A second accept is logged (word=hello, 2 chars inserted)" || fail "A no second accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
for _ in $(seq 1 30); do grep -q '^hello 2$' "$USAGE" 2>/dev/null && break; sleep 0.1; done
if grep -q '^hello 2$' "$USAGE" 2>/dev/null; then pass "A second accept raised the usage count (hello 2)"; else fail "A usage count not raised: $(cat "$USAGE" 2>&1)"; fi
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
# End the word so the frequency test starts from a clean tracker.
click_label "."
sleep 0.15
# Frequency ranking: 'wo' suggests the common word 'would' ahead of shorter words.
TXT_WO=$(field_get text)
for LAB in w o; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_WO}would"; then pass "A frequency-ranked prefix 'wo' completed to 'would' ahead of shorter words"; else fail "A frequency completion failed: got \"$(field_get text)\" expected \"${TXT_WO}would\""; fi
wait_log '^KIBO suggest accept word="would" chars=3 inserted=true' && pass "A frequency-ranked completion acceptance is logged (word=would, 3 chars inserted)" || fail "A no would accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
click_label "."
sleep 0.15
# Capitalized prefix: Shift+H, e, l -> typed "Hel"; accepting 'hello' types "lo" -> "Hello".
TXT5=$(field_get text)
click_label "⇧"
N=$(wait_keys "$N") || fail "A no geometry block after Shift (suggestion case test)"
click_label "H"
N=$(wait_keys "$N") || fail "A no geometry block after shifted H"
for LAB in e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT5}Hello"; then pass "A capitalized prefix 'Hel' + slot 0 (learned hello) completed to 'Hello'"; else fail "A capitalized suggestion failed: got \"$(field_get text)\" expected \"${TXT5}Hello\""; fi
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
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "languages" ] && break; sleep 0.1; done
[ "$(geom page)" = "languages" ] || fail "A language page did not open for the Auto pick"
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
C=$(count_log '^KIBO translate source=auto saved=true')
click_label "Auto"
wait_count '^KIBO translate source=auto saved=true' "$C" || fail "A Auto source not logged"
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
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
# Same-length hamza spelling: typed 'انا' suggests 'أنا' first and accepting
# replaces the typed letters with the correct spelling.
click_label "."
sleep 0.15
for LAB in ا ن ا; do click_label "$LAB"; sleep 0.15; done
TXT_ANA=$(field_get text)
ANA0=$(grep -c '^KIBO suggest accept word="أنا" chars=3 inserted=true' "$RT/kibo.log" || true)
click_button sugg0
EXP_ANA=$(python3 -c 'import sys; print(sys.argv[1][:-3] + "\u0623\u0646\u0627", end="")' "$TXT_ANA")
if wait_field "$EXP_ANA"; then pass "B same-length hamza suggestion: 'انا' -> slot 0 'أنا' replaced the typed letters"; else fail "B same-length hamza suggestion failed: got \"$(field_get text)\" expected \"$EXP_ANA\""; fi
ANA1=$(grep -c '^KIBO suggest accept word="أنا" chars=3 inserted=true' "$RT/kibo.log" || true)
if [ "${ANA1:-0}" -gt "${ANA0:-0}" ]; then pass "B same-length 'أنا' accept logged (chars=3 inserted=true)"; else fail "B no new أنا accept log for the same-length correction"; fi
# Alef maqsura folding: typed 'علي' suggests 'على' first, and accepting
# replaces the typed letters with the correct spelling.
click_label "."
sleep 0.15
for LAB in ع ل ي; do click_label "$LAB"; sleep 0.15; done
TXT_ALI=$(field_get text)
click_button sugg0
EXP_ALI=$(python3 -c 'import sys; print(sys.argv[1][:-3] + "\u0639\u0644\u0649", end="")' "$TXT_ALI")
if wait_field "$EXP_ALI"; then pass "B alef-maqsura suggestion: 'علي' -> slot 0 'على' replaced the typed letters"; else fail "B alef-maqsura suggestion failed: got \"$(field_get text)\" expected \"$EXP_ALI\""; fi
wait_log '^KIBO suggest accept word="على" chars=3 inserted=true' && pass "B 'على' accept logged (word=على, 3 chars replaced)" || fail "B no على accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -1)"
# Pause timeout: after a few seconds without input the tracked word expires
# and the suggestion slots stop injecting.
click_label "."
sleep 0.15
for LAB in م ر ح; do click_label "$LAB"; sleep 0.12; done
TXT_TM=$(field_get text)
TM0=$(grep -c '^KIBO suggest cleared reason=timeout' "$RT/kibo.log" || true)
TM_OK=0
for _ in $(seq 1 90); do
  TM1=$(grep -c '^KIBO suggest cleared reason=timeout' "$RT/kibo.log" || true)
  [ "${TM1:-0}" -gt "$TM0" ] && { TM_OK=1; break; }
  sleep 0.1
done
if [ "$TM_OK" = "1" ]; then pass "B tracked word is cancelled after the timeout"; else fail "B no suggestion timeout log"; fi
click_button sugg0
sleep 0.4
if [ "$(field_get text)" = "$TXT_TM" ]; then pass "B suggestion slot is inactive after the timeout"; else fail "B timeout suggestion fired: got \"$(field_get text)\" expected \"$TXT_TM\""; fi
if [ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ]; then pass "B focus stayed in the app through the suggestion timeout"; else fail "B focus changed after timeout: active=$(field_get active) cycles=$(field_get focus_cycles)"; fi
echo "--- B: somethe: no suggestions from a word tail after a timeout ---"
for LAB in ع ل ي; do click_label "$LAB"; sleep 0.12; done
TXT_ST=$(field_get text)
click_button sugg0; sleep 0.4
if [ "$(field_get text)" = "$TXT_ST" ]; then pass "B after a timeout the word tail gets no suggestion until a space (somethe bug)"; else fail "B somethe tail suggestion fired: got \"$(field_get text)\" expected \"$TXT_ST\""; fi
click_label "Space"; sleep 0.5
for LAB in ع ل ي; do click_label "$LAB"; sleep 0.12; done
TXT_ST2=$(field_get text)
click_button sugg0; sleep 0.5
if [ "$(field_get text)" != "$TXT_ST2" ]; then pass "B a space ends the timeout silence and suggestions work again"; else fail "B no suggestions after a space: \"$(field_get text)\""; fi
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
# Phase B3 — learning disabled: usage counts ignored and nothing written
# =====================================================================
echo ""
echo "=== Phase B3: learning disabled ==="
python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
p=sys.argv[1]
d=json.load(open(p,encoding="utf-8"))
kb=d.setdefault("keyboard",{})
kb["suggestions"]=True
kb["learning"]=False
json.dump(d,open(p,"w",encoding="utf-8"),ensure_ascii=False,indent=2)
PY
USAGE_BEFORE_B3=$(md5sum "$USAGE" 2>/dev/null | cut -d' ' -f1)
start_kibo
take_bbox "$RT/shot_b3_initial.png" "B3 initial"
start_field
LOG_REC_BEFORE=$(grep -c '^KIBO usage recorded' "$RT/kibo.log" || true)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "help"; then pass "B3 learning=false: usage counts are ignored ('hel' ranks 'help' first and accepts 'help')"; else fail "B3 learning=false ranking failed: got \"$(field_get text)\" expected \"help\""; fi
sleep 0.3
USAGE_AFTER_B3=$(md5sum "$USAGE" 2>/dev/null | cut -d' ' -f1)
LOG_REC_AFTER=$(grep -c '^KIBO usage recorded' "$RT/kibo.log" || true)
if [ "$USAGE_AFTER_B3" = "$USAGE_BEFORE_B3" ] && [ "$LOG_REC_AFTER" = "$LOG_REC_BEFORE" ]; then pass "B3 learning=false: accepting wrote no usage count and left the file unchanged"; else fail "B3 learning=false still wrote usage (log $LOG_REC_BEFORE->$LOG_REC_AFTER)"; fi
# Autocorrect is off by default: 'teh' + '.' stays as typed.
click_label "."
sleep 0.15
TXT_AC0=$(field_get text)
for LAB in t e h; do click_label "$LAB"; sleep 0.12; done
click_label "."
sleep 0.3
if [ "$(field_get text)" = "${TXT_AC0}teh." ]; then pass "B3 autocorrect is off by default ('teh' + '.' stays as typed)"; else fail "B3 autocorrect default failed: got \"$(field_get text)\" expected \"${TXT_AC0}teh.\""; fi
"$KIBO" set autocorrect on >/dev/null 2>&1
wait_log '^KIBO settings changed key="autocorrect" value="on"' || fail "B3 autocorrect setting not logged"
TXT_AC1=$(field_get text)
for LAB in t e h; do click_label "$LAB"; sleep 0.12; done
click_label "."
if wait_field "${TXT_AC1}the."; then pass "B3 autocorrect on: 'teh' + '.' becomes 'the.'"; else fail "B3 autocorrect failed: got \"$(field_get text)\" expected \"${TXT_AC1}the.\""; fi
wait_log '^KIBO autocorrect from="teh" to="the" undo=false inserted=true' && pass "B3 autocorrect is logged (from=teh to=the undo=false)" || fail "B3 no autocorrect log: $(grep '^KIBO autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"
if wait_field "${TXT_AC1}teh"; then pass "B3 immediate Backspace undoes the autocorrect ('the.' -> 'teh')"; else fail "B3 autocorrect undo failed: got \"$(field_get text)\" expected \"${TXT_AC1}teh\""; fi
wait_log '^KIBO autocorrect from="the" to="teh" undo=true inserted=true' && pass "B3 autocorrect undo is logged (from=the to=teh undo=true)" || fail "B3 no autocorrect undo log: $(grep '^KIBO autocorrect' "$RT/kibo.log" | tail -2)"
# Hide clears the pending undo: after showing again, Backspace deletes one character.
click_label "."
sleep 0.3
"$KIBO" hide > /dev/null 2>&1
sleep 0.5
"$KIBO" show > /dev/null 2>&1
sleep 0.6
swaymsg -q '[title="KiboField"] focus' 2>/dev/null
sleep 0.2
click_label "⌫"
if wait_field "${TXT_AC1}the"; then pass "B3 hide clears the autocorrect undo (Backspace deletes one character, no old typo restored)"; else fail "B3 stale autocorrect undo after hide: got \"$(field_get text)\" expected \"${TXT_AC1}the\""; fi
"$KIBO" set autocorrect off >/dev/null 2>&1
"$KIBO" quit > "$RT/quit_b3.out" 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "B3 quit closed the learning-disabled instance"; KIBO_PID=""; else fail "B3 instance still running"; fi
python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
p=sys.argv[1]
d=json.load(open(p,encoding="utf-8"))
kb=d.setdefault("keyboard",{})
kb["suggestions"]=False
kb["learning"]=True
kb["autocorrect"]=False
json.dump(d,open(p,"w",encoding="utf-8"),ensure_ascii=False,indent=2)
PY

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
if geom find "⌫" >/dev/null && geom find "Clear unpinned" >/dev/null; then pass "D empty clipboard page still offers Backspace/space/Enter and the page controls"; else fail "D empty clipboard page keys: $(geom key 0 0)"; fi
printf 'clip نص' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy failed: $(tail -1 "$RT/wl-copy.err")"
CLIP_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=7 entries=1' "$RT/kibo.log" && { CLIP_OK=1; break; }; sleep 0.1; done
[ "$CLIP_OK" = "1" ] && pass "D clipboard watcher reported 'clip نص' without focus (chars=7 entries=1)" || fail "D no clipboard text log: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
if [ -f "$RT/data/kibo/clipboard.json" ] && ! grep -q "clip نص" "$RT/data/kibo/clipboard.json"; then pass "D clipboard store is encrypted at rest (copied text not in clipboard.json)"; else fail "D clipboard store missing or plaintext"; fi
KEYMODE=$(stat -c '%a' "$RT/data/kibo/clipboard.key" 2>/dev/null)
[ "$KEYMODE" = "600" ] && pass "D clipboard encryption key file is owner-only (0600)" || fail "D clipboard key mode: ${KEYMODE:-missing}"
if ! "$KIBO" clipboard list | grep -q 'clip'; then pass "D an unpinned copy stays in memory by default (not in kibo clipboard list)"; else fail "D unpinned copy was persisted by default: $("$KIBO" clipboard list)"; fi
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
# Long text is accepted whole (ADR-0016: no size limit) and logged on the
# letters page; the status line does not change the window height.
BIG=$(python3 -c 'print("x"*2500, end="")')
printf '%s' "$BIG" | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy big text failed"
BIG_OK=0
for _ in $(seq 1 60); do grep -q '^KIBO clipboard text chars=2500 entries=' "$RT/kibo.log" && { BIG_OK=1; break; }; sleep 0.1; done
[ "$BIG_OK" = "1" ] && pass "D long clipboard text (2500 chars) accepted whole (no size limit)" || fail "D no 2500-char text log: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
sync_origin
click_button clip
N=$(wait_keys "$N") || fail "D no geometry block after reopening the clipboard page"
sync_origin
[ "$(geom page)" = "clipboard" ] || fail "D clipboard page did not reopen: $(geom page)"
click_label "Pause"
if wait_log '^KIBO clipboard paused=1'; then pass "D clipboard page Pause stops watching"; else fail "D Pause click did not log paused=1"; fi
N=$(wait_keys "$N") || fail "D no geometry block after Pause"; sync_origin
[ "$(geom find "Resume" | cut -d'|' -f1)" != "" ] && pass "D Pause label changes to Resume after pausing" || fail "D Resume button not found after pause"
click_label "Resume"
if wait_log '^KIBO clipboard paused=0'; then pass "D Resume restarts clipboard watching"; else fail "D Resume click did not log paused=0"; fi
N=$(wait_keys "$N") || fail "D no geometry block after Resume"; sync_origin
click_label "Clear unpinned"
sleep 0.3
if [ "$(count_log '^KIBO clipboard cleared_unpinned=')" = "0" ]; then pass "D first Clear unpinned click only asks for confirmation"; else fail "D first Clear unpinned click deleted items without confirmation"; fi
click_label "clip نص"
sleep 0.6
click_label "Clear unpinned"
sleep 0.3
if [ "$(count_log '^KIBO clipboard cleared_unpinned=')" = "0" ]; then pass "D another key click cancels a pending Clear unpinned confirmation"; else fail "D stale Clear unpinned confirmation still deleted items"; fi
click_label "Clear unpinned"
if wait_log '^KIBO clipboard cleared_unpinned=4 entries=0'; then pass "D second Clear unpinned click (after a fresh confirmation) deleted all unpinned items"; else fail "D clear did not remove unpinned items: $(grep '^KIBO clipboard cleared' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "D no geometry block after Clear unpinned"; sync_origin
CLEARED_UI=0
for _ in $(seq 1 40); do
  if geom find "⌫" >/dev/null 2>&1 && ! geom find "clip نص" >/dev/null 2>&1; then CLEARED_UI=1; break; fi
  sleep 0.1
done
[ "$CLEARED_UI" = "1" ] && pass "D cleared clipboard page shows no entries" || fail "D entries still shown after Clear unpinned";
click_button clip
N=$(wait_keys "$N") || fail "D no geometry block after leaving the clipboard controls page"
sync_origin
[ "$(geom page)" = "letters" ] && pass "D clipboard button closes the controls page back to letters" || fail "D page after leaving clipboard controls: $(geom page)"

echo "--- D: completion plan Phase 1: settings window, number row, appearance ---"
FIELD_TXT_P1=$(field_get text)
"$KIBO" settings > "$RT/settings.out" 2>&1
if wait_log '^KIBO settings open'; then pass "D settings opens a separate window"; else fail "D settings window did not open: $(cat "$RT/settings.out")"; fi
"$KIBO" settings --close > "$RT/settings_close.out" 2>&1
if wait_log '^KIBO settings closed'; then pass "D settings window closes"; else fail "D settings window did not close"; fi
swaymsg -q '[title="KiboField"] focus' 2>/dev/null
sleep 0.3
"$KIBO" set theme light >/dev/null 2>&1
"$KIBO" set font_size 22 >/dev/null 2>&1
"$KIBO" set opacity 80 >/dev/null 2>&1
"$KIBO" set always_on_top off >/dev/null 2>&1
"$KIBO" set long_press off >/dev/null 2>&1
"$KIBO" set long_press_delay 300 >/dev/null 2>&1
wait_log '^KIBO settings changed key="long_press_delay" value="300"' || fail "D long_press_delay setting not logged"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
c=json.load(open(sys.argv[1],encoding="utf-8"))
kb=c["keyboard"]; lp=c["long_press"]; tr=c["translation"]
assert kb["theme"]=="light" and kb["font_size"]==22 and kb["opacity"]==80 and kb["always_on_top"] is False, kb
assert lp["enabled"] is False and lp["delay_ms"]==300, lp
assert tr["provider"]=="libretranslate" and tr["network_consent"] is True, tr
PY
then pass "D appearance and feature settings apply at once and save without losing the translation config"; else fail "D saved config unexpected: $(cat "$RT/config/kibo/config.json")"; fi
"$KIBO" set learning off >/dev/null 2>&1
wait_log '^KIBO settings changed key="learning" value="off"' || fail "D learning setting not logged"
LEARN_SAVED=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["keyboard"]["learning"])' "$RT/config/kibo/config.json" 2>/dev/null)
[ "$LEARN_SAVED" = "False" ] && pass "D learning=false is saved in config.json" || fail "D learning setting not saved: $LEARN_SAVED"
"$KIBO" set learning on >/dev/null 2>&1
"$KIBO" set font_size 99 >/dev/null 2>&1
if wait_log '^KIBO settings error key="font_size"'; then pass "D an invalid setting value is rejected with an error"; else fail "D invalid value had no error"; fi
FS_SAVED=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["keyboard"]["font_size"])' "$RT/config/kibo/config.json")
[ "$FS_SAVED" = "22" ] && pass "D rejected value leaves the saved setting unchanged (font_size=22)" || fail "D config changed after invalid value: $FS_SAVED"
"$KIBO" set number_row on >/dev/null 2>&1
for _ in $(seq 1 60); do [ "$(geom key 0 0 2>/dev/null | cut -d'|' -f1)" = "1" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
ROW0=""
for C in 0 1 2 3 4 5 6 7 8 9; do ROW0="$ROW0$(geom key 0 "$C" | cut -d'|' -f1)"; done
[ "$ROW0" = "1234567890" ] && pass "D number row shows 1 2 3 4 5 6 7 8 9 0 in the same order" || fail "D number row labels: $ROW0"
click_label "7"
if wait_field "${FIELD_TXT_P1}7"; then pass "D clicking the number row typed 7"; else fail "D number row key failed: got $(field_get text)"; fi
click_label "⌫"
if wait_field "$FIELD_TXT_P1"; then pass "D Backspace after the number row key restored the field"; else fail "D field not restored: got $(field_get text)"; fi
"$KIBO" set number_row off >/dev/null 2>&1
for _ in $(seq 1 60); do geom find "7" > /dev/null 2>&1 || break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
if geom find "7" > /dev/null 2>&1; then fail "D number row still present after disabling"; else pass "D disabling the number row removes the digit keys"; fi
# KBoard port K0: key_height option changes the keyboard height.
H0=$(geom meta | cut -d'|' -f5)
"$KIBO" set key_height 60 >/dev/null 2>&1
wait_log '^KIBO settings changed key="key_height" value="60"' || fail "D key_height setting not logged"
H1=0
for _ in $(seq 1 60); do H1=$(geom meta 2>/dev/null | cut -d'|' -f5); [ "${H1:-0}" -gt "$H0" ] && break; sleep 0.1; done
if [ "${H1:-0}" -gt "$H0" ]; then pass "D key_height raises the keyboard height ($H0 -> $H1)"; else fail "D key_height height: $H0 -> $H1"; fi
"$KIBO" set key_height 44 >/dev/null 2>&1
wait_log '^KIBO settings changed key="key_height" value="44"' || fail "D key_height restore not logged"
for _ in $(seq 1 60); do H2=$(geom meta 2>/dev/null | cut -d'|' -f5); [ "${H2:-0}" = "$H0" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin'); sync_origin
"$KIBO" set side_margin 30 >/dev/null 2>&1
"$KIBO" set bottom_margin 40 >/dev/null 2>&1
wait_log '^KIBO settings changed key="bottom_margin" value="40"' || fail "D bottom margin setting not logged"
H=$(geom meta | cut -d'|' -f5)
OX=30; OY=$((720 - 40 - H))
click_label "q"
if wait_field "${FIELD_TXT_P1}q"; then pass "D new side and bottom margins moved the window and clicks still land"; else fail "D click after margin change failed: got $(field_get text)"; fi
click_label "⌫"
wait_field "$FIELD_TXT_P1" || fail "D field not restored after the margin-change click"
# KBoard port K0: a manual edit of config.json while Kibo runs survives the next save.
python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
p=sys.argv[1]
c=json.load(open(p,encoding="utf-8"))
c["keyboard"]["font_size"]=21
json.dump(c,open(p,"w",encoding="utf-8"),indent=2)
PY
"$KIBO" set opacity 90 >/dev/null 2>&1
wait_log '^KIBO settings changed key="opacity" value="90"' || fail "D opacity 90 not logged"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
kb=json.load(open(sys.argv[1],encoding="utf-8"))["keyboard"]
assert kb["font_size"]==21 and kb["opacity"]==90, kb
PY
then pass "D a manual edit of config.json while Kibo runs survives the next save"; else fail "D manual config edit was erased: $(cat "$RT/config/kibo/config.json")"; fi
"$KIBO" set side_margin 24 >/dev/null 2>&1
"$KIBO" set bottom_margin 24 >/dev/null 2>&1
"$KIBO" set theme dark >/dev/null 2>&1
"$KIBO" set font_size 17 >/dev/null 2>&1
"$KIBO" set opacity 100 >/dev/null 2>&1
"$KIBO" set always_on_top on >/dev/null 2>&1
"$KIBO" set long_press on >/dev/null 2>&1
"$KIBO" set long_press_delay 400 >/dev/null 2>&1
wait_log '^KIBO settings changed key="long_press_delay" value="400"' || fail "D restoring the settings did not log"
sync_origin

echo "--- D: completion plan Phase 2: modifiers, Fn keys, long-press bubble, repeat ---"
TEXT_P2=$(field_get text)
LEN_P2=$(field_len)
if grep -q 'KIBO key_geom .*label="q".*hint="1"' "$RT/kibo.log"; then pass "D alternate hint marks the first alternate on q"; else fail "D alternate hint missing on q"; fi
# Fn page: F1 to F12
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "function" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(geom page)" = "function" ] && pass "D Fn button opens the function page (page=function)" || fail "D Fn page: $(geom page)"
if geom find "F1" > /dev/null && geom find "F12" > /dev/null; then pass "D function page has F1 to F12"; else fail "D F1/F12 missing on function page"; fi
C=$(count_log '^KIBO key control=f1 injected=true'); click_label "F1"
wait_count '^KIBO key control=f1 injected=true' "$C" && pass "D F1 sends a function key event" || fail "D F1 not logged"
C=$(count_log '^KIBO key control=f12 injected=true'); click_label "F12"
wait_count '^KIBO key control=f12 injected=true' "$C" && pass "D F12 sends a function key event" || fail "D F12 not logged"
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(field_len)" = "$LEN_P2" ] || fail "D function keys changed the field"
C=$(count_log '^KIBO key control=escape injected=true'); click_label "Esc"
wait_count '^KIBO key control=escape injected=true' "$C" && pass "D Esc sends the escape key" || fail "D Esc not logged"
if geom find "Alt" > /dev/null && geom find "Super" > /dev/null && geom find "Ctrl" > /dev/null; then pass "D modifier row has Ctrl, Alt and Super keys"; else fail "D modifier keys missing from the letters page"; fi
# Ctrl one-shot chord
C=$(count_log '^KIBO key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^KIBO key modifier name=ctrl state=once' "$C" && pass "D Ctrl latches one-shot" || fail "D Ctrl one-shot not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^KIBO key chord mods=ctrl key=c injected=true' "$C" && pass "D one-shot Ctrl + c sends a Ctrl+C chord" || fail "D Ctrl+C chord not logged: $(grep '^KIBO key' "$RT/kibo.log" | tail -2)"
sleep 0.3
[ "$(field_len)" = "$LEN_P2" ] && pass "D the chord did not type text into the field" || fail "D chord changed field len $(field_len)"
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_P2 + 1))" ] && pass "D the one-shot Ctrl was consumed (next c typed text)" || fail "D next c did not type: len=$(field_len)"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
# Double press locks Ctrl
C=$(count_log '^KIBO key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^KIBO key modifier name=ctrl state=once' "$C" || fail "D Ctrl press for lock not logged"
C=$(count_log '^KIBO key modifier name=ctrl state=locked'); click_label "Ctrl"
wait_count '^KIBO key modifier name=ctrl state=locked' "$C" && pass "D double press locks Ctrl" || fail "D Ctrl lock not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^KIBO key chord mods=ctrl key=c injected=true' "$C" && pass "D locked Ctrl sends Ctrl+C" || fail "D locked Ctrl chord not logged"
C=$(count_log '^KIBO key modifier name=ctrl state=off'); click_label "Ctrl"
wait_count '^KIBO key modifier name=ctrl state=off' "$C" && pass "D a third press turns Ctrl off" || fail "D Ctrl off not logged"
# Shift + Left chord
N=$(wait_keys "$N") || fail "D no geometry block after Ctrl off"
sync_origin
C=$(count_log '^KIBO key shift latched=1'); click_label "⇧"
wait_count '^KIBO key shift latched=1' "$C" || fail "D Shift latch not logged"
C=$(count_log '^KIBO key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^KIBO key chord mods=shift key=left injected=true' "$C" && pass "D Shift + Left arrow sends a Shift+Left chord" || fail "D Shift+Left not logged"
N=$(wait_keys "$N") || fail "D no geometry block after Shift+Left chord"
sync_origin
# Put the caret at the end again: Shift+Left selected the last character.
C=$(count_log '^KIBO key control=end injected=true'); click_label "End"
wait_count '^KIBO key control=end injected=true' "$C" || fail "D End before Caps Lock not logged"
sleep 0.2
# Double Shift within 400 ms = Caps Lock (KBoard port K0)
C=$(count_log '^KIBO key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^KIBO key shift locked=1' "$C" && pass "D double Shift within 400 ms locks Caps Lock" || fail "D Caps Lock lock not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "1" ] && geom find "H" > /dev/null 2>&1 && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(meta_shift)" = "1" ] && geom find "H" > /dev/null 2>&1 && pass "D Caps Lock keeps the shifted labels (H key shown)" || fail "D Caps Lock meta: $(geom meta)"
click_label "H"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
sleep 0.2
[ "$(meta_shift)" = "1" ] && [ "$(field_len)" = "$((LEN_P2 + 1))" ] && pass "D Caps Lock stays on and typed uppercase H" || fail "D Caps Lock dropped: $(geom meta) len=$(field_len) active=$(field_get active) cycles=$(field_get focus_cycles) tail=$(field_get text | tail -c 6)"
C=$(count_log '^KIBO key shift locked=0'); click_label "⇧"
wait_count '^KIBO key shift locked=0' "$C" && pass "D pressing Shift again clears Caps Lock" || fail "D Caps Lock clear not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "0" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(meta_shift)" = "0" ] && pass "D Shift labels return after clearing Caps Lock" || fail "D Shift meta after clear: $(geom meta)"
# A late second Shift tap (after 400 ms) cancels Shift instead of locking Caps Lock.
C=$(count_log '^KIBO key shift locked=1'); click_label "⇧"; sleep 0.55; click_label "⇧"
sleep 0.4
N=$(wait_keys "$N") || fail "D no geometry block after a late second Shift tap"
sync_origin
if [ "$(meta_shift)" = "0" ] && [ "$(count_log '^KIBO key shift locked=1')" = "$C" ]; then pass "D a late second Shift tap cancels Shift (no Caps Lock)"; else fail "D late Shift tap: meta=$(geom meta) locked=$(count_log '^KIBO key shift locked=1') base=$C"; fi
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
# Long-press bubble on '.'
sync_origin
DOT=$(geom find ".") || fail "D dot key missing"
DX=$(echo "$DOT" | cut -d'|' -f3); DY=$(echo "$DOT" | cut -d'|' -f4)
"$INJECT" pointer-hold --x $((OX + DX)) --y $((OY + DY)) --ms 700 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "D pointer-hold failed: $(tail -1 "$RT/click.err")"
BUB=0
for _ in $(seq 1 40); do grep -qF 'KIBO bubble key="." options=",|?|!"' "$RT/kibo.log" && { BUB=1; break; }; sleep 0.1; done
[ "$BUB" = "1" ] && pass "D long-press on '.' opens the alternate bubble (, ? !)" || fail "D no bubble log: $(grep '^KIBO bubble' "$RT/kibo.log" | tail -1)"
N=$(wait_keys "$N") || fail "D no geometry block after the bubble opened"
sync_origin
[ "$(field_len)" = "$LEN_P2" ] && pass "D opening the bubble did not type the base key" || fail "D bubble leaked text: len=$(field_len)"
click_button alt0
if wait_field "${TEXT_P2},"; then pass "D choosing the first alternate typed ',' into the field"; else fail "D alternate click failed: got \"$(field_get text)\""; fi
N=$(wait_keys "$N") || fail "D no geometry block after choosing an alternate"
sync_origin
click_label "⌫"
wait_field "$TEXT_P2" || fail "D field not restored after the alternate"
# Repeat on held space
LEN_R=$(field_len)
SP=$(geom key 3 4) || fail "D space key missing"
SX=$(echo "$SP" | cut -d'|' -f2); SY=$(echo "$SP" | cut -d'|' -f3)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 950 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "D pointer-hold on space failed"
REP=0
for _ in $(seq 1 40); do [ "$(field_len)" -ge "$((LEN_R + 2))" ] && { REP=1; break; }; sleep 0.1; done
[ "$REP" = "1" ] && pass "D holding space repeats (len $(field_len) from $LEN_R)" || fail "D space did not repeat: len=$(field_len) base=$LEN_R"
for _ in $(seq 1 12); do [ "$(field_len)" -le "$LEN_R" ] && break; click_label "⌫"; sleep 0.08; done
for _ in $(seq 1 20); do [ "$(field_len)" = "$LEN_R" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_R" ] || fail "D could not clear repeated spaces: len=$(field_len)"
# Hide clears modifiers and Caps Lock
C=$(count_log '^KIBO key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^KIBO key modifier name=ctrl state=once' "$C" || fail "D Ctrl latch before hide not logged"
C=$(count_log '^KIBO key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^KIBO key shift locked=1' "$C" || fail "D Caps Lock before hide not logged"
"$KIBO" hide > "$RT/hide-p2.out" 2>&1
sleep 0.4
"$KIBO" show > "$RT/show-p2.out" 2>&1
sleep 0.6
N=$(wait_keys "$N") || fail "D no geometry block after hide/show (Phase 2)"
sync_origin
[ "$(meta_shift)" = "0" ] && pass "D hide clears Caps Lock and Shift (meta_shift=0)" || fail "D Caps Lock survived hide: $(geom meta)"
CH0=$(count_log '^KIBO key chord')
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_R + 1))" ] && break; sleep 0.1; done
sleep 0.2
CH1=$(count_log '^KIBO key chord')
if [ "$(field_len)" = "$((LEN_R + 1))" ] && [ "$CH0" = "$CH1" ]; then pass "D hide clears a latched Ctrl (next c typed text, no chord)"; else fail "D Ctrl survived hide: len=$(field_len) chords $CH0->$CH1"; fi
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_R" ] && break; sleep 0.1; done

echo "--- D: completion plan Phase 3: text-editing panel ---"
sync_origin
LEN_P3=$(field_len)
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "edit" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(geom page)" = "edit" ] && pass "D edit button opens the text-editing panel (page=edit)" || fail "D edit page: $(geom page)"
MISS=0
for L in "⇤" "←" "→" "⇥" "Home" "End" "Select" "All" "Copy" "Cut" "Paste" "Undo" "Redo" "⌫" "⌦" "↑" "↓" "Term"; do
  geom find "$L" > /dev/null 2>&1 || { MISS=$((MISS + 1)); echo "missing edit key: $L"; }
done
[ "$MISS" = "0" ] && pass "D edit panel shows arrows, word jumps, select, all, copy, cut, paste, undo, redo, Home/End, Backspace/Delete, up/down and terminal" || fail "D edit panel is missing $MISS keys"
C=$(count_log '^KIBO key chord mods=ctrl key=a injected=true'); click_label "All"
wait_count '^KIBO key chord mods=ctrl key=a injected=true' "$C" && pass "D select all sends Ctrl+A" || fail "D Ctrl+A not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=left injected=true'); click_label "⇤"
wait_count '^KIBO key chord mods=ctrl key=left injected=true' "$C" && pass "D word-left sends Ctrl+Left" || fail "D Ctrl+Left not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=right injected=true'); click_label "⇥"
wait_count '^KIBO key chord mods=ctrl key=right injected=true' "$C" && pass "D word-right sends Ctrl+Right" || fail "D Ctrl+Right not logged"
C=$(count_log '^KIBO edit select=1'); click_label "Select"
wait_count '^KIBO edit select=1' "$C" && pass "D Select turns selection mode on" || fail "D select mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "1|0" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
[ "$(geom edit)" = "1|0" ] || fail "D geometry did not show selection mode: $(geom edit)"
C=$(count_log '^KIBO key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^KIBO key chord mods=shift key=left injected=true' "$C" && pass "D selection mode turns Left into Shift+Left" || fail "D Shift+Left in select mode not logged"
C=$(count_log '^KIBO edit select=0'); click_label "Select"
wait_count '^KIBO edit select=0' "$C" && pass "D Select again turns selection mode off" || fail "D select mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
C=$(count_log '^KIBO key control=left injected=true'); click_label "←"
wait_count '^KIBO key control=left injected=true' "$C" && pass "D plain mode turns Left back into a plain arrow key" || fail "D plain Left not logged"
C=$(count_log '^KIBO edit terminal=1'); click_label "Term"
wait_count '^KIBO edit terminal=1' "$C" && pass "D Term turns terminal mode on" || fail "D terminal mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|1" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
C=$(count_log '^KIBO key chord mods=ctrl+shift key=c injected=true'); click_label "Copy"
wait_count '^KIBO key chord mods=ctrl+shift key=c injected=true' "$C" && pass "D terminal mode Copy sends Ctrl+Shift+C" || fail "D terminal Copy not logged"
C=$(count_log '^KIBO key chord mods=ctrl+shift key=x injected=true'); click_label "Cut"
wait_count '^KIBO key chord mods=ctrl+shift key=x injected=true' "$C" && pass "D terminal mode Cut sends Ctrl+Shift+X" || fail "D terminal Cut not logged"
printf 'Z' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy Z failed"
C=$(count_log '^KIBO clipboard text chars=1 '); wait_count '^KIBO clipboard text chars=1 ' "$C" || fail "D clipboard Z not seen by Kibo"
click_label "End"
LEN_T=$(field_len)
C=$(count_log '^KIBO key chord mods=ctrl+shift key=v injected=true'); click_label "Paste"
wait_count '^KIBO key chord mods=ctrl+shift key=v injected=true' "$C" && pass "D terminal mode Paste sends Ctrl+Shift+V" || fail "D terminal Paste not logged"
sleep 0.3
# A plain GTK Entry does not bind Ctrl+Shift+V (terminal emulators do); the chord log is the check.
[ "$(field_len)" = "$LEN_T" ] && pass "D terminal paste chord sent without typing into a non-terminal field" || fail "D terminal paste changed field: len=$(field_len) base=$LEN_T"
C=$(count_log '^KIBO edit terminal=0'); click_label "Term"
wait_count '^KIBO edit terminal=0' "$C" && pass "D Term again turns terminal mode off" || fail "D terminal mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
LEN_B=$(field_len)
printf 'x١٢٣' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy digits failed"
C=$(count_log '^KIBO clipboard text chars=4 '); wait_count '^KIBO clipboard text chars=4 ' "$C" || fail "D clipboard digits text not seen by Kibo"
click_label "End"
C=$(count_log '^KIBO edit paste mods=ctrl digits_converted=1 chars=4'); click_label "Paste"
wait_count '^KIBO edit paste mods=ctrl digits_converted=1 chars=4' "$C" && pass "D Paste logs digits_converted=1 for clipboard digits" || fail "D digits paste log missing: $(grep '^KIBO edit paste' "$RT/kibo.log" | tail -2)"
for _ in $(seq 1 50); do [ "$(field_len)" = "$((LEN_B + 4))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B + 4))" ] && pass "D Paste typed four characters (digits converted before Ctrl+V)" || fail "D digits paste len=$(field_len) base=$LEN_B"
TXT_NOW=$(field_get text)
case "$TXT_NOW" in *x123) pass "D pasted text carries Latin digits x123";; *) fail "D pasted text unexpected: $(printf '%s' "$TXT_NOW" | tail -c 12)";; esac
RESTORED=0
for _ in $(seq 1 40); do [ "$(wl-paste --no-newline 2>/dev/null)" = "x١٢٣" ] && { RESTORED=1; break; }; sleep 0.1; done
[ "$RESTORED" = "1" ] && pass "D previous clipboard text was restored after the converted paste" || fail "D clipboard not restored: $(wl-paste --no-newline 2>/dev/null | head -c 30)"
for _ in $(seq 1 8); do [ "$(field_len)" -le "$LEN_B" ] && break; click_label "⌫"; sleep 0.1; done
for _ in $(seq 1 30); do [ "$(field_len)" = "$LEN_B" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_B" ] || fail "D could not clear pasted digits: len=$(field_len)"
printf 'ok' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy ok failed"
C=$(count_log '^KIBO clipboard text chars=2 '); wait_count '^KIBO clipboard text chars=2 ' "$C" || fail "D clipboard ok not seen by Kibo"
click_label "End"
C=$(count_log '^KIBO edit paste mods=ctrl digits_converted=0 chars=2'); click_label "Paste"
wait_count '^KIBO edit paste mods=ctrl digits_converted=0 chars=2' "$C" && pass "D Paste logs digits_converted=0 for clean clipboard text" || fail "D clean paste log missing"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B + 2))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B + 2))" ] && pass "D plain Paste inserted the clipboard text via Ctrl+V" || fail "D clean paste len=$(field_len) base=$LEN_B"
for _ in $(seq 1 4); do [ "$(field_len)" -le "$LEN_B" ] && break; click_label "⌫"; sleep 0.1; done
for _ in $(seq 1 30); do [ "$(field_len)" = "$LEN_B" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_B" ] && pass "D two edit Backspaces removed the pasted text" || fail "D cleanup backspaces len=$(field_len) base=$LEN_B"
# One more Backspace at the end of the line must delete the last character.
C=$(count_log '^KIBO key control=backspace injected=true'); click_label "⌫"
wait_count '^KIBO key control=backspace injected=true' "$C" && pass "D Backspace sends the Backspace key" || fail "D edit Backspace not logged"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B - 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B - 1))" ] && pass "D edit Backspace removed one character at the end of the line" || fail "D edit Backspace len=$(field_len) base=$((LEN_B - 1))"
LEN_E=$((LEN_B - 1))
C=$(count_log '^KIBO key control=end injected=true'); click_label "End"
wait_count '^KIBO key control=end injected=true' "$C" && pass "D End sends the End key" || fail "D End not logged"
sleep 0.2
C=$(count_log '^KIBO key control=delete injected=true'); click_label "⌦"
wait_count '^KIBO key control=delete injected=true' "$C" && pass "D Delete sends the Delete key" || fail "D Delete not logged"
sleep 0.3
[ "$(field_len)" = "$LEN_E" ] && pass "D Delete at the end of the line removed nothing" || fail "D Delete changed field: len=$(field_len)"
C=$(count_log '^KIBO key control=home injected=true'); click_label "Home"
wait_count '^KIBO key control=home injected=true' "$C" && pass "D Home sends the Home key" || fail "D Home not logged"
C=$(count_log '^KIBO key control=up injected=true'); click_label "↑"
wait_count '^KIBO key control=up injected=true' "$C" && pass "D Up sends the Up arrow" || fail "D Up not logged"
C=$(count_log '^KIBO key control=down injected=true'); click_label "↓"
wait_count '^KIBO key control=down injected=true' "$C" && pass "D Down sends the Down arrow" || fail "D Down not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=c injected=true'); click_label "Copy"
wait_count '^KIBO key chord mods=ctrl key=c injected=true' "$C" && pass "D Copy sends Ctrl+C" || fail "D Copy not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=x injected=true'); click_label "Cut"
wait_count '^KIBO key chord mods=ctrl key=x injected=true' "$C" && pass "D Cut sends Ctrl+X" || fail "D Cut not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=z injected=true'); click_label "Undo"
wait_count '^KIBO key chord mods=ctrl key=z injected=true' "$C" && pass "D Undo sends Ctrl+Z" || fail "D Undo not logged"
C=$(count_log '^KIBO key chord mods=ctrl key=y injected=true'); click_label "Redo"
wait_count '^KIBO key chord mods=ctrl key=y injected=true' "$C" && pass "D Redo sends Ctrl+Y" || fail "D Redo not logged"
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^KIBO keys_begin')
sync_origin
[ "$(geom page)" = "letters" ] && pass "D edit button again returns to the letter rows" || fail "D page after leaving edit: $(geom page)"
[ "$(geom edit)" = "0|0" ] && pass "D leaving the edit panel resets selection and terminal modes" || fail "D edit modes after leaving: $(geom edit)"

echo "--- D: completion plan Phase 4: persistent clipboard store ---"
"$KIBO" clipboard add "pin ٤" > "$RT/clip_add.out" 2>&1 || fail "D clipboard add failed: $(cat "$RT/clip_add.out")"
CL_OUT=$("$KIBO" clipboard list 2>&1)
if echo "$CL_OUT" | grep -q '\[pin\] pin 4'; then pass "D clipboard CLI shows the manual pinned item with Latin digits"; else fail "D clipboard list unexpected: $CL_OUT"; fi
"$KIBO" clipboard pause on > /dev/null 2>&1 || fail "D clipboard pause on failed"
C=$(count_log '^KIBO clipboard ignored=')
printf 'while paused' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy paused failed"
wait_count '^KIBO clipboard ignored=' "$C" && pass "D paused clipboard watcher ignores a new copy" || fail "D pause not applied: $(grep '^KIBO clipboard' "$RT/kibo.log" | tail -2)"
"$KIBO" clipboard pause off > /dev/null 2>&1 || fail "D clipboard pause off failed"
C=$(count_log '^KIBO clipboard text chars=4 ')
printf 'back' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy back failed"
wait_count '^KIBO clipboard text chars=4 ' "$C" || fail "D clipboard did not resume after pause off"
"$KIBO" clipboard clear-unpinned > "$RT/clip_clear.out" 2>&1 || fail "D clipboard clear-unpinned failed"
CL_OUT=$("$KIBO" clipboard list 2>&1)
if echo "$CL_OUT" | grep -q '\[pin\] pin 4' && ! echo "$CL_OUT" | grep -q 'back'; then pass "D clear-unpinned removed copied items and kept the pinned item"; else fail "D clear-unpinned result: $CL_OUT"; fi
"$KIBO" clipboard export "$RT/clip_export.json" > /dev/null 2>&1 || fail "D clipboard export failed"
"$KIBO" clipboard import "$RT/clip_export.json" > /dev/null 2>&1 || fail "D clipboard import failed"
if [ -f "$RT/data/kibo/clipboard.json" ] && grep -q '"pinned": true' "$RT/clip_export.json"; then pass "D clipboard export wrote a JSON store with the pinned flag"; else fail "D clipboard export content unexpected"; fi
"$KIBO" clipboard expiry 30 > "$RT/clip_expiry.out" 2>&1 || fail "D clipboard expiry failed: $(cat "$RT/clip_expiry.out")"
if grep -q 'KIBO clipboard expiry_days=30 expired=0' "$RT/clip_expiry.out" && "$KIBO" clipboard list | grep -q '(expiry 30 days)'; then pass "D clipboard expiry option saved (30 days) and shown by list"; else fail "D clipboard expiry not saved: $(cat "$RT/clip_expiry.out")"; fi
OUT=$("$KIBO" clipboard persist on 2>&1)
if echo "$OUT" | grep -q 'persist_unpinned=1'; then pass "D clipboard persist on is saved by the CLI"; else fail "D clipboard persist on: $OUT"; fi
C=$(count_log '^KIBO clipboard text chars=9 ')
printf 'persistme' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy persist test failed"
wait_count '^KIBO clipboard text chars=9 ' "$C" || fail "D clipboard persist copy not seen"
sleep 0.3
if "$KIBO" clipboard list | grep -q 'persistme'; then pass "D persist on keeps copied unpinned items on disk"; else fail "D persist on did not save: $("$KIBO" clipboard list)"; fi
"$KIBO" clipboard persist off > /dev/null 2>&1 || fail "D clipboard persist off failed"
if ! "$KIBO" clipboard list | grep -q 'persistme'; then pass "D persist off removes unpinned items from disk again"; else fail "D persist off kept unpinned on disk"; fi
"$KIBO" clipboard-window > "$RT/clip_win.out" 2>&1 || fail "D clipboard-window open failed: $(cat "$RT/clip_win.out")"
if wait_log '^KIBO clipboard window open entries='; then pass "D clipboard manager window opens as a separate focusable window"; else fail "D clipboard manager window did not open: $(cat "$RT/clip_win.out")"; fi
"$KIBO" clipboard-window --close > "$RT/clip_win_close.out" 2>&1 || fail "D clipboard-window close failed"
if wait_log '^KIBO clipboard window closed'; then pass "D clipboard manager window closes"; else fail "D clipboard manager window did not close"; fi

"$KIBO" quit > "$RT/quit_d.out" 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "D quit closed the pages instance"; KIBO_PID=""; else fail "D pages instance still running"; fi

# =====================================================================
# Phase E — KBoard port K2/K3/K5/K6/K7: typing aids, emoji, detect,
# config export/import/reset, design keys
# =====================================================================
echo ""
echo "=== Phase E: KBoard port K2/K3/K5/K6/K7 ==="
"$KIBO" emoji search joy --limit 24 > "$RT/emoji_search.out" 2>&1 || fail "E emoji search failed: $(cat "$RT/emoji_search.out")"
if grep -q "😂" "$RT/emoji_search.out" && grep -q 'KIBO emoji query="joy"' "$RT/emoji_search.out"; then pass "E emoji search finds 😂 for 'joy' in English"; else fail "E emoji English search: $(head -3 "$RT/emoji_search.out")"; fi
"$KIBO" emoji search قلب --limit 24 > "$RT/emoji_ar.out" 2>&1 || fail "E emoji Arabic search failed"
if grep -q "❤️" "$RT/emoji_ar.out"; then pass "E emoji search finds ❤️ for the Arabic word قلب"; else fail "E emoji Arabic search: $(head -3 "$RT/emoji_ar.out")"; fi
"$KIBO" emoji kaomoji shrug --limit 10 > "$RT/kaomoji.out" 2>&1 || fail "E kaomoji search failed"
if grep -q "ツ" "$RT/kaomoji.out"; then pass "E kaomoji search finds the shrug kaomoji"; else fail "E kaomoji search: $(head -3 "$RT/kaomoji.out")"; fi
"$KIBO" emoji favorite "😀" > "$RT/emoji_fav.out" 2>&1 || fail "E emoji favorite failed"
if "$KIBO" emoji favorites | grep -q "😀"; then pass "E emoji favorite is saved and listed"; else fail "E emoji favorite not listed: $(cat "$RT/emoji_fav.out")"; fi
"$KIBO" emoji skin "👍" 2 > "$RT/emoji_skin.out" 2>&1 || fail "E emoji skin failed: $(cat "$RT/emoji_skin.out")"
if grep -q "resolved=\"👍🏼\"" "$RT/emoji_skin.out"; then pass "E emoji skin tone 2 resolves 👍 to 👍🏼"; else fail "E emoji skin output: $(cat "$RT/emoji_skin.out")"; fi
if [ "$(stat -c %a "$RT/data/kibo/emoji-user.json" 2>/dev/null)" = "600" ]; then pass "E emoji favorites and skin tones file is owner-only (0600)"; else fail "E emoji prefs file mode: $(stat -c %a "$RT/data/kibo/emoji-user.json" 2>&1)"; fi
"$KIBO" clipboard detect "https://www.example.com/path" > "$RT/detect_link.out" 2>&1 || fail "E clipboard detect link failed"
if grep -q 'kind=link host="example.com"' "$RT/detect_link.out"; then pass "E clipboard detect classifies a link and extracts its host"; else fail "E detect link: $(cat "$RT/detect_link.out")"; fi
"$KIBO" clipboard detect "123456" > "$RT/detect_otp.out" 2>&1 || fail "E clipboard detect otp failed"
if grep -q 'kind=otp host="" digits="123456"' "$RT/detect_otp.out"; then pass "E clipboard detect classifies a 6-digit OTP"; else fail "E detect otp: $(cat "$RT/detect_otp.out")"; fi
"$KIBO" clipboard detect "١٢٣٤٥٦" > "$RT/detect_otp_ar.out" 2>&1 || fail "E clipboard detect Arabic-digit OTP failed"
if grep -q 'kind=otp host="" digits="123456"' "$RT/detect_otp_ar.out" && ! grep -q '١' "$RT/detect_otp_ar.out"; then pass "E clipboard detect converts Arabic-Indic digits to Latin (fixed digits rule)"; else fail "E detect Arabic digits: $(cat "$RT/detect_otp_ar.out")"; fi
"$KIBO" clipboard detect "hello world" > "$RT/detect_text.out" 2>&1 || fail "E clipboard detect text failed"
if grep -q 'kind=text' "$RT/detect_text.out"; then pass "E clipboard detect keeps plain text as text"; else fail "E detect text: $(cat "$RT/detect_text.out")"; fi
"$KIBO" config reset > "$RT/config_reset.out" 2>&1 || fail "E config reset failed: $(cat "$RT/config_reset.out")"
if grep -q '"font_size": 17' "$RT/config/kibo/config.json" && grep -q '"double_space_period": true' "$RT/config/kibo/config.json"; then pass "E config reset writes the default values"; else fail "E config reset output wrong"; fi
"$KIBO" config export "$RT/config_export.json" > "$RT/config_export.out" 2>&1 || fail "E config export failed"
python3 - "$RT/config_export.json" <<'PY'
import json, sys
p = sys.argv[1]
d = json.load(open(p, encoding="utf-8"))
d.setdefault("keyboard", {})["font_size"] = 23
d.setdefault("typing", {})["next_word"] = True
json.dump(d, open(p, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
PY
"$KIBO" config import "$RT/config_export.json" > "$RT/config_import.out" 2>&1 || fail "E config import failed"
if grep -q '"font_size": 23' "$RT/config/kibo/config.json" && grep -q '"next_word": true' "$RT/config/kibo/config.json"; then pass "E config export and import roundtrip keeps edited values"; else fail "E config import did not apply values"; fi
printf '{"keyboard":{"font_size":999,"theme":"neon"}}\n' > "$RT/config_bad.json"
if "$KIBO" config import "$RT/config_bad.json" > "$RT/config_bad.out" 2>&1; then fail "E config import accepted invalid fields"; else pass "E config import refuses invalid fields"; fi
if grep -q '"font_size": 23' "$RT/config/kibo/config.json"; then pass "E refused config import left the stored config unchanged"; else fail "E refused config import changed config"; fi
"$KIBO" config reset > /dev/null 2>&1 || fail "E config reset before UI checks failed"
python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
p = sys.argv[1]
d = json.load(open(p, encoding="utf-8"))
d.setdefault("keyboard", {})["layout_override"] = "us"
json.dump(d, open(p, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
PY
start_kibo
take_bbox "$RT/shot_phase_e.png" "E initial"
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.25
click_label "Space"; sleep 0.35
if wait_field "hi. "; then pass "E double space after a word becomes a period and a space (K2)"; else fail "E double space failed: got \"$(field_get text)\""; fi
wait_log '^KIBO typing double_space=true' && pass "E double-space replacement is logged" || fail "E no double_space log"
for LAB in o m w; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.4
if wait_field "hi. On my way! "; then pass "E shortcut 'omw' expands to 'On my way!' (K2)"; else fail "E shortcut failed: got \"$(field_get text)\""; fi
wait_log '^KIBO shortcut from="omw" to="On my way!" inserted=true' && pass "E shortcut expansion is logged" || fail "E no shortcut log"
"$KIBO" set next_word on > /dev/null 2>&1
wait_log '^KIBO settings changed key="next_word" value="on"' || fail "E next_word setting not logged"
for LAB in t h a n k; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.35
click_button sugg0; sleep 0.4
if wait_field "hi. On my way! thank you"; then pass "E next-word prediction suggested 'you' after 'thank' and typed it"; else fail "E next-word prediction failed: got \"$(field_get text)\""; fi
"$KIBO" set capitalize on > /dev/null 2>&1
wait_log '^KIBO settings changed key="capitalize" value="on"' || fail "E capitalize setting not logged"
click_label "."; sleep 0.25
click_label "h"; sleep 0.35
if wait_field "hi. On my way! thank you.H"; then pass "E sentence capitalization turns 'h' into 'H' after a period"; else fail "E capitalization failed: got \"$(field_get text)\""; fi
"$KIBO" set autocorrect on > /dev/null 2>&1
wait_log '^KIBO settings changed key="autocorrect" value="on"' || fail "E autocorrect setting not logged"
"$KIBO" set capitalize off > /dev/null 2>&1
wait_log '^KIBO settings changed key="capitalize" value="off"' || fail "E capitalize off not logged"
click_label "."; sleep 0.2
for LAB in w r o l d; do click_label "$LAB"; sleep 0.12; done
click_label "."; sleep 0.4
if wait_field "hi. On my way! thank you.H.world."; then pass "E nearby-key autocorrect turns 'wrold.' into 'world.'"; else fail "E nearby autocorrect failed: got \"$(field_get text)\""; fi
wait_log '^KIBO autocorrect from="wrold" to="world" undo=false inserted=true' && pass "E nearby-key correction is logged" || fail "E no nearby autocorrect log: $(grep '^KIBO autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"; sleep 0.35
if wait_field "hi. On my way! thank you.H.wrold"; then pass "E immediate Backspace undoes the nearby-key autocorrect"; else fail "E nearby undo failed: got \"$(field_get text)\""; fi
start_field
"$KIBO" hide > /dev/null 2>&1
sleep 0.3
"$KIBO" show > /dev/null 2>&1
sleep 0.4
swaymsg -q '[title="KiboField"] focus' 2>/dev/null
sleep 0.2
click_label "Space"; sleep 0.2
click_label "Space"; sleep 0.3
if wait_field "  "; then pass "E double space does not fire without a preceding word"; else fail "E leading double space failed: got \"$(field_get text)\""; fi
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.25
click_label "⌫"; sleep 0.25
click_label "Space"; sleep 0.3
if wait_field "hi "; then pass "E Space after Backspace stays a plain space (no period, no lost letter)"; else fail "E Space after Backspace failed: got \"$(field_get text)\""; fi
click_label "Space"; sleep 0.3
if wait_field "hi. "; then
  click_label "Space"; sleep 0.3
  if wait_field "hi.  "; then pass "E third space after the double-space period is a plain space"; else fail "E triple space failed: got \"$(field_get text)\""; fi
else fail "E second space did not make a period: got \"$(field_get text)\""; fi
start_field
for LAB in t h a n k; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.35
click_button sugg0; sleep 0.4
if wait_field "thank you"; then pass "E next-word suggestion types the whole word into an empty field"; else fail "E next-word accept failed: got \"$(field_get text)\""; fi
click_label "Space"; sleep 0.35
if wait_field "thank you "; then pass "E Space after an accepted next-word suggestion is a plain space"; else fail "E Space after next-word failed: got \"$(field_get text)\""; fi
"$KIBO" set corner_radius 16 > /dev/null 2>&1
wait_log '^KIBO settings changed key="corner_radius" value="16"' && pass "E corner_radius setting is accepted through kibo set" || fail "E corner_radius setting not logged"
if ! kill -0 "$KIBO_PID" 2>/dev/null; then fail "E instance died"; fi

echo "--- F: in-keyboard emoji browser and clipboard filter ---"
N=$(count_log '^KIBO keys_end')
click_button emoji
N=$(wait_keys "$N") || fail "F no geometry block after emoji button"; sync_origin
if [ "$(geom page)" = "emoji" ]; then pass "F emoji toolbar opens the emoji page"; else fail "F emoji page: $(geom page)"; fi
MISSING=""
for L in Top Cat "★" "🕘" "ツ" "🔍" Skin Fav "‹" "›"; do
  geom find "$L" >/dev/null || MISSING="$MISSING [$L]"
done
if [ -z "$MISSING" ]; then pass "F emoji page has Top/Category/Favorites/Recent/Kaomoji/Search/Skin/Favorite keys and page arrows"; else fail "F emoji controls missing:$MISSING"; fi
if geom find "😀" >/dev/null && geom find "❤" >/dev/null; then pass "F Top view keeps the 32-emoji curated grid (😀 and ❤ present)"; else fail "F Top view missing curated emoji"; fi

start_field
B=$(count_log '^KIBO keys_end')
click_label "★"
N=$(wait_keys "$B") || fail "F no geometry block after Favorites"; sync_origin
if wait_log '^KIBO emoji view=favorites items=1 page=1/1'; then pass "F Favorites view lists the saved favorite 😀"; else fail "F favorites view log: $(grep '^KIBO emoji view=' "$RT/kibo.log" | tail -2 | tr '\n' ' ')"; fi
if geom find "😀" >/dev/null; then pass "F Favorites view shows 😀 in the key grid"; else fail "F favorite 😀 not in Favorites geometry"; fi
click_label "😀"
if wait_field "😀"; then pass "F clicking a favorite emoji types it"; else fail "F favorite emoji typing failed: got \"$(field_get text)\""; fi
if wait_log '^KIBO emoji pick glyph="😀" resolved="😀" skin=0 kaomoji=0 saved=1'; then pass "F emoji pick is logged with prefs saved"; else fail "F emoji pick log missing"; fi

B=$(count_log '^KIBO keys_end')
click_label "🕘"
N=$(wait_keys "$B") || fail "F no geometry block after Recent"; sync_origin
if wait_log '^KIBO emoji view=recent items=[0-9][0-9]* page=1/1'; then pass "F Recent view shows the picked emoji"; else fail "F recent view log missing"; fi
if geom find "😀" >/dev/null; then pass "F Recent view shows 😀 in the key grid"; else fail "F recent 😀 not in geometry"; fi

B=$(count_log '^KIBO keys_end')
click_label "Top"
N=$(wait_keys "$B") || fail "F no geometry block after Top"; sync_origin
B=$(count_log '^KIBO keys_end')
click_label "Skin"
N=$(wait_keys "$B") || fail "F no geometry block after Skin"; sync_origin
if wait_log '^KIBO emoji skin=1 glyph="🏻"'; then pass "F Skin key cycles to tone 1 (🏻)"; else fail "F skin cycle log missing"; fi
if geom find "Skin 🏻" >/dev/null; then pass "F Skin key label shows the selected tone"; else fail "F Skin key label did not update"; fi
start_field
click_label "👍🏼"
if wait_field "👍🏻"; then pass "F picking 👍 with tone 1 stores and types the selected skin 👍🏻"; else fail "F skin tone pick failed: got \"$(field_get text)\""; fi
if wait_log '^KIBO emoji pick glyph="👍" resolved="👍🏻" skin=1 kaomoji=0 saved=1'; then pass "F skin pick is logged and saved"; else fail "F skin pick log missing"; fi

start_field
B=$(count_log '^KIBO keys_end')
click_label "Fav"
N=$(wait_keys "$B") || fail "F no geometry block after Fav"; sync_origin
if wait_log '^KIBO emoji favorite_mode=1' && geom find "Fav✓" >/dev/null; then pass "F Favorite mode toggles on and shows Fav✓"; else fail "F favorite mode on failed"; fi
B=$(count_log '^KIBO keys_end')
click_label "😀"
N=$(wait_keys "$B") || fail "F no geometry block after unfavorite"; sync_origin
if wait_log '^KIBO emoji favorite glyph="😀" favorited=0 entries=0 saved=1'; then pass "F Favorite mode removes 😀 from favorites without typing"; else fail "F favorite toggle off log missing"; fi
if wait_field ""; then pass "F Favorite mode does not type the picked emoji"; else fail "F favorite mode typed text: \"$(field_get text)\""; fi
B=$(count_log '^KIBO keys_end')
click_label "Fav✓"
N=$(wait_keys "$B") || fail "F no geometry block after leaving Fav"; sync_origin
wait_log '^KIBO emoji favorite_mode=0' || fail "F favorite mode off log missing"

B=$(count_log '^KIBO keys_end')
click_label "Cat"
N=$(wait_keys "$B") || fail "F no geometry block after Cat"; sync_origin
if wait_log '^KIBO emoji view=category items=[0-9][0-9]* page=1/.* group="smileys"'; then pass "F Category key opens the first category (smileys)"; else fail "F category log missing"; fi
if geom find "😀" >/dev/null; then pass "F Category view shows its emoji (😀 in smileys)"; else fail "F smileys category missing 😀"; fi
B=$(count_log '^KIBO keys_end')
click_label "Cat"
N=$(wait_keys "$B") || fail "F no geometry block after second Cat"; sync_origin
if wait_log '^KIBO emoji view=category items=[0-9][0-9]* page=1/.* group="people"'; then pass "F Category key cycles to the next category (people)"; else fail "F second category log missing"; fi
B=$(count_log '^KIBO keys_end')
click_label "›"
N=$(wait_keys "$B") || fail "F no geometry block after Next page"; sync_origin
if wait_log '^KIBO emoji view=category items=[0-9][0-9]* page=2/.* group="people"'; then pass "F Next arrow moves the category to page 2"; else fail "F category page 2 log missing"; fi

start_field
B=$(count_log '^KIBO keys_end')
click_label "🔍"
N=$(wait_keys "$B") || fail "F no geometry block after Search"; sync_origin
wait_log '^KIBO emoji search_start' || fail "F no search_start log"
if [ "$(geom page)" = "letters" ]; then pass "F Search switches to the letters page for the query"; else fail "F page during search: $(geom page)"; fi
for LAB in j o y; do click_label "$LAB"; sleep 0.12; done
if wait_field ""; then pass "F query letters are not typed into the app"; else fail "F query letters leaked: \"$(field_get text)\""; fi
B=$(count_log '^KIBO keys_end')
click_label "⏎"
N=$(wait_keys "$B") || fail "F no geometry block after search Enter"; sync_origin
if wait_log '^KIBO emoji search query_chars=3 results=[0-9][0-9]*'; then pass "F Enter runs the emoji search for the 3-character query"; else fail "F search result log missing"; fi
if wait_log '^KIBO emoji view=search items=[0-9][0-9]* page=1/.* query_chars=3'; then pass "F Search view opens with results"; else fail "F search view log missing"; fi
if geom find "😂" >/dev/null; then pass "F Search view shows 😂 for 'joy'"; else fail "F search geometry missing 😂"; fi
click_label "😂"
if wait_field "😂"; then pass "F clicking a search result types it"; else fail "F search result typing failed: got \"$(field_get text)\""; fi

start_field
B=$(count_log '^KIBO keys_end')
click_label "🔍"
N=$(wait_keys "$B") || fail "F no geometry block for hide-search check"; sync_origin
wait_log '^KIBO emoji search_start' || fail "F no search_start before hide"
click_label "q"
sleep 0.2
"$KIBO" hide > /dev/null 2>&1
sleep 0.3
"$KIBO" show > /dev/null 2>&1
sleep 0.4
swaymsg -q '[title="KiboField"] focus' 2>/dev/null
sleep 0.2
if [ "$(geom page)" = "letters" ]; then pass "F hide cancels an unfinished emoji search"; else fail "F page after hide during search: $(geom page)"; fi
click_label "a"
if wait_field "a"; then pass "F after hide, letter keys type normally instead of editing the canceled search"; else fail "F key after canceled search failed: got \"$(field_get text)\""; fi

start_field
B=$(count_log '^KIBO keys_end')
click_button emoji
N=$(wait_keys "$B") || fail "F no geometry block after returning to emoji"; sync_origin
B=$(count_log '^KIBO keys_end')
click_label "ツ"
N=$(wait_keys "$B") || fail "F no geometry block after Kaomoji"; sync_origin
if wait_log '^KIBO emoji view=kaomoji items=200 page=1/[0-9][0-9]*'; then pass "F Kaomoji view lists 200 kaomoji"; else fail "F kaomoji view log: $(grep '^KIBO emoji view=kaomoji' "$RT/kibo.log" | tail -1)"; fi
KW=$(geom meta | cut -d'|' -f4)
if [ "${KW:-9999}" -le 820 ]; then pass "F Kaomoji page keeps the keyboard width bounded ($KW)"; else fail "F Kaomoji page widened the keyboard to $KW"; fi
B=$(count_log '^KIBO keys_end')
click_label "›"
N=$(wait_keys "$B") || fail "F no geometry block after kaomoji next"; sync_origin
if wait_log '^KIBO emoji view=kaomoji items=200 page=2/[0-9][0-9]*'; then pass "F Kaomoji Next arrow moves to page 2"; else fail "F kaomoji page 2 log missing"; fi
click_key 1 0
if wait_log '^KIBO emoji pick glyph=".*" resolved=".*" skin=1 kaomoji=1 saved=1'; then pass "F clicking a kaomoji uses the kaomoji pick path"; else fail "F kaomoji pick log missing"; fi
sleep 0.3
if [ -n "$(field_get text)" ]; then pass "F clicking a kaomoji types text into the app"; else fail "F kaomoji click typed nothing"; fi

"$KIBO" clipboard add "hello filter" > /dev/null 2>&1 || fail "F clipboard add text failed"
"$KIBO" clipboard add "https://example.com/filter" > /dev/null 2>&1 || fail "F clipboard add link failed"
B=$(count_log '^KIBO keys_end')
click_button clip
N=$(wait_keys "$B") || fail "F no geometry block after clipboard page"; sync_origin
if geom find "Filter: all" >/dev/null; then pass "F clipboard page has a filter key starting at All"; else fail "F clipboard filter key missing"; fi
B=$(count_log '^KIBO keys_end')
click_label "Filter: all"
N=$(wait_keys "$B") || fail "F no geometry block after filter text"; sync_origin
wait_log '^KIBO clipboard filter=text entries=[0-9][0-9]*' || fail "F filter=text log missing"
BLOCK=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if ! echo "$BLOCK" | grep -q '🔗'; then pass "F Text filter hides link entries"; else fail "F Text filter still shows a link"; fi
B=$(count_log '^KIBO keys_end')
click_label "Filter: text"
N=$(wait_keys "$B") || fail "F no geometry block after filter links"; sync_origin
wait_log '^KIBO clipboard filter=links entries=[0-9][0-9]*' || fail "F filter=links log missing"
BLOCK=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔗 example.com'; then pass "F Links filter shows the link entry with its host badge"; else fail "F Links filter missing the link entry"; fi
if ! echo "$BLOCK" | grep -q 'hello filter'; then pass "F Links filter hides plain text entries"; else fail "F Links filter kept plain text"; fi
B=$(count_log '^KIBO keys_end')
click_label "Filter: links"
N=$(wait_keys "$B") || fail "F no geometry block after filter otp"; sync_origin
wait_log '^KIBO clipboard filter=otp entries=[0-9][0-9]*' || fail "F filter=otp log missing"
B=$(count_log '^KIBO keys_end')
click_label "Filter: otp"
N=$(wait_keys "$B") || fail "F no geometry block after filter all"; sync_origin
wait_log '^KIBO clipboard filter=all entries=[0-9][0-9]*' || fail "F filter=all log missing"
BLOCK=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔗 example.com' && echo "$BLOCK" | grep -q 'hello filter'; then pass "F All filter shows both the link and text entries again"; else fail "F All filter missing entries"; fi


echo "--- G: long-press forget, key spacing, settings undo ---"
start_field
B=$(count_log '^KIBO keys_end')
click_button clip
N=$(wait_keys "$B") || fail "G no geometry block after returning to letters page"; sync_origin
if [ "$(geom page)" = "letters" ]; then pass "G clipboard toolbar button returns to the letters page"; else fail "G page after leaving clipboard: $(geom page)"; fi
"$KIBO" set suggestions on > /dev/null 2>&1 || fail "G suggestions on failed"
wait_log '^KIBO settings changed key="suggestions" value="on"' || fail "G suggestions setting log missing"
"$KIBO" set learning on > /dev/null 2>&1 || fail "G learning on failed"
wait_log '^KIBO settings changed key="learning" value="on"' || fail "G learning setting log missing"

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "hello"; then pass "G baseline suggestion accept still types 'hello'"; else fail "G baseline accept failed: got \"$(field_get text)\""; fi
wait_log '^KIBO usage recorded count=[0-9][0-9]*' || fail "G baseline usage not recorded"
if grep -q '^hello ' "$USAGE" 2>/dev/null; then pass "G accepting 'hello' records its usage count"; else fail "G usage file has no hello entry: $(cat "$USAGE" 2>/dev/null)"; fi
click_label "Space"
sleep 0.2

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
sleep 0.25
SX=$(geom button sugg0 | cut -d'|' -f1); SY=$(geom button sugg0 | cut -d'|' -f2)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 750 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "G suggestion pointer-hold failed"
if wait_log '^KIBO suggest forgotten usage=[1-9][0-9]* dictionary=0'; then pass "G long-press suggestion forgets the learned usage count"; else fail "G forget usage log: $(grep '^KIBO suggest forgotten' "$RT/kibo.log" | tail -1)"; fi
if wait_field "hel"; then pass "G long-press forget does not accept or type the suggestion"; else fail "G field after long-press forget: got \"$(field_get text)\""; fi
if ! grep -q '^hello ' "$USAGE" 2>/dev/null; then pass "G usage file no longer has the forgotten word"; else fail "G usage file still has hello"; fi
click_label "Space"
sleep 0.2

"$KIBO" dictionary add qzxword > /dev/null 2>&1 || fail "G dictionary add failed"
start_field
for LAB in q z x; do click_label "$LAB"; sleep 0.12; done
sleep 0.25
SX=$(geom button sugg0 | cut -d'|' -f1); SY=$(geom button sugg0 | cut -d'|' -f2)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 750 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "G dictionary suggestion pointer-hold failed"
if wait_log '^KIBO suggest forgotten usage=0 dictionary=1'; then pass "G long-press removes a personal dictionary word"; else fail "G forget dictionary log: $(grep '^KIBO suggest forgotten' "$RT/kibo.log" | tail -1)"; fi
if ! "$KIBO" dictionary list | grep -q 'qzxword'; then pass "G personal dictionary no longer lists the forgotten word"; else fail "G dictionary still lists qzxword"; fi
if wait_field "qzx"; then pass "G dictionary long-press does not type the missing letters"; else fail "G field after dictionary forget: got \"$(field_get text)\""; fi
click_label "Space"
sleep 0.2

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
sleep 0.25
SX=$(geom button sugg0 | cut -d'|' -f1); SY=$(geom button sugg0 | cut -d'|' -f2)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 750 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "G unlearned suggestion pointer-hold failed"
if wait_log '^KIBO suggest forgotten usage=0 dictionary=0'; then pass "G long-press on an unlearned word changes nothing"; else fail "G unlearned forget log missing"; fi

start_field
W0=$(geom meta | cut -d'|' -f4)
B=$(count_log '^KIBO keys_end')
"$KIBO" set key_spacing 12 > /dev/null 2>&1 || fail "G key_spacing set failed"
wait_log '^KIBO settings changed key="key_spacing" value="12"' || fail "G key_spacing setting log missing"
N=$(wait_keys "$B") || fail "G no geometry block after key_spacing 12"; sync_origin
W1=$(geom meta | cut -d'|' -f4)
if [ "${W1:-0}" -gt "${W0:-0}" ]; then pass "G key_spacing 12 widens the key rows ($W0 -> $W1)"; else fail "G key_spacing width unchanged: $W0 -> $W1"; fi
click_label "k"
if wait_field "k"; then pass "G keys still type after key_spacing changes"; else fail "G key after spacing change failed: got \"$(field_get text)\""; fi
B=$(count_log '^KIBO keys_end')
"$KIBO" set key_spacing 4 > /dev/null 2>&1 || fail "G key_spacing restore failed"
wait_log '^KIBO settings changed key="key_spacing" value="4"' || fail "G key_spacing restore log missing"
N=$(wait_keys "$B") || fail "G no geometry block after key_spacing restore"; sync_origin
W2=$(geom meta | cut -d'|' -f4)
if [ "${W2:-0}" = "${W0:-0}" ]; then pass "G restoring key_spacing 4 restores the original width ($W2)"; else fail "G key_spacing restore width: $W0 vs $W2"; fi

B=$(count_log '^KIBO keys_end')
"$KIBO" set font_size 23 > /dev/null 2>&1 || fail "G font_size set failed"
wait_log '^KIBO settings changed key="font_size" value="23"' || fail "G font_size setting log missing"
if grep -q '"font_size": 23' "$RT/config/kibo/config.json"; then pass "G font_size 23 is saved before undo"; else fail "G font_size not saved"; fi
"$KIBO" settings --undo > "$RT/settings_undo.out" 2>&1 || fail "G settings --undo failed: $(cat "$RT/settings_undo.out")"
if wait_log '^KIBO settings undo applied=true'; then pass "G kibo settings --undo applies the previous config"; else fail "G settings undo log missing: $(cat "$RT/settings_undo.out")"; fi
if grep -q '"font_size": 17' "$RT/config/kibo/config.json"; then pass "G settings undo restores font_size 17 in config.json"; else fail "G config after undo: $(cat "$RT/config/kibo/config.json")"; fi
N=$(wait_keys "$B") || fail "G no geometry block after settings undo"; sync_origin
if geom find "a" >/dev/null; then pass "G letters page still renders after settings undo"; else fail "G letters missing after undo"; fi

OPEN_BEFORE=$(count_log '^KIBO settings open')
python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, encoding="utf-8") as handle:
    data = json.load(handle)
data["keyboard"]["corner_radius"] = 11
with open(path, "w", encoding="utf-8") as handle:
    json.dump(data, handle, indent=2)
PY
B=$(count_log '^KIBO keys_end')
"$KIBO" set font_size 22 > /dev/null 2>&1 || fail "G font_size 22 set failed"
wait_log '^KIBO settings changed key="font_size" value="22"' || fail "G font_size 22 setting log missing"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as handle:
    data = json.load(handle)
kb = data["keyboard"]
raise SystemExit(0 if kb["font_size"] == 22 and kb["corner_radius"] == 11 else 1)
PY
then pass "G a manual config edit made while running is merged before undo"; else fail "G manual edit lost before undo: $(cat "$RT/config/kibo/config.json")"; fi
U=$(count_log '^KIBO settings undo applied=true')
"$KIBO" settings --undo > "$RT/settings_undo2.out" 2>&1 || fail "G second settings --undo failed: $(cat "$RT/settings_undo2.out")"
UNDONE=0
for _ in $(seq 1 40); do [ "$(count_log '^KIBO settings undo applied=true')" -gt "$U" ] && { UNDONE=1; break; }; sleep 0.1; done
[ "$UNDONE" = "1" ] && pass "G second settings --undo applies the merged previous config" || fail "G second undo not logged"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as handle:
    data = json.load(handle)
kb = data["keyboard"]
raise SystemExit(0 if kb["font_size"] == 17 and kb["corner_radius"] == 11 else 1)
PY
then pass "G undo keeps the manual corner_radius 11 and restores font_size 17"; else fail "G config after merged undo: $(cat "$RT/config/kibo/config.json")"; fi
N=$(wait_keys "$B") || fail "G no geometry block after second settings undo"; sync_origin
if [ "$(count_log '^KIBO settings open')" = "$OPEN_BEFORE" ]; then pass "G undo with the settings window closed does not open it"; else fail "G settings undo opened a closed settings window"; fi

echo "--- H: punctuation spacing, quick-paste chip, OTP highlight, pause banner ---"
"$KIBO" set punctuation_spacing on > /dev/null 2>&1 || fail "H punctuation_spacing on failed"
wait_log '^KIBO settings changed key="punctuation_spacing" value="on"' || fail "H punctuation_spacing log missing"
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.2
click_label "."; sleep 0.35
if wait_field "hi. "; then pass "H punctuation spacing removes the space before '.' and keeps one after it"; else fail "H punctuation spacing failed: got \"$(field_get text)\""; fi
wait_log '^KIBO typing punctuation_spacing=true' && pass "H punctuation spacing replacement is logged" || fail "H no punctuation_spacing log"
"$KIBO" set punctuation_spacing off > /dev/null 2>&1 || fail "H punctuation_spacing off failed"
wait_log '^KIBO settings changed key="punctuation_spacing" value="off"' || fail "H punctuation_spacing off log missing"
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.2
click_label "."; sleep 0.3
if wait_field "hi ."; then pass "H punctuation spacing off leaves 'hi .' unchanged"; else fail "H punctuation spacing off failed: got \"$(field_get text)\""; fi
"$KIBO" set punctuation_spacing on > /dev/null 2>&1 || fail "H punctuation_spacing restore failed"
wait_log '^KIBO settings changed key="punctuation_spacing" value="on"' || fail "H punctuation_spacing restore log missing"

# Quick-paste chip for a fresh plain-text copy.
start_field
C=$(count_log '^KIBO clipboard quick_chip shown otp=0 chars=8')
C_TEXT=$(count_log '^KIBO clipboard text chars=8 entries=')
printf 'fresh 99' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy fresh text failed"
wait_count '^KIBO clipboard quick_chip shown otp=0 chars=8' "$C" || fail "H quick chip shown log missing"
wait_count '^KIBO clipboard text chars=8 entries=' "$C_TEXT" || fail "H fresh clipboard text log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after quick chip appeared"; sync_origin
if geom button quick >/dev/null; then pass "H fresh copy shows the quick-paste chip in the toolbar"; else fail "H quick chip button missing from geometry"; fi
if geom button quick_clear >/dev/null; then pass "H fresh copy shows the quick-paste dismiss button"; else fail "H quick dismiss button missing"; fi
C=$(count_log '^KIBO clipboard quick_paste otp=0 chars=8')
C_HIDE=$(count_log '^KIBO clipboard quick_chip hidden reason=pasted')
click_button quick
if wait_field "fresh 99"; then pass "H clicking the quick-paste chip types the fresh copy"; else fail "H quick paste typed wrong text: got \"$(field_get text)\""; fi
wait_count '^KIBO clipboard quick_paste otp=0 chars=8' "$C" && pass "H quick paste is logged without text content" || fail "H quick_paste log missing"
wait_count '^KIBO clipboard quick_chip hidden reason=pasted' "$C_HIDE" && pass "H quick-paste chip hides after pasting" || fail "H quick chip hidden log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after returning to letters"; sync_origin
if ! geom button quick >/dev/null; then pass "H quick-paste chip is gone after use"; else fail "H quick chip still present after paste"; fi

# Copying the same text again must bring the chip back (duplicates do not add a
# store entry but still refresh the quick-paste chip).
C=$(count_log '^KIBO clipboard quick_chip shown otp=0 chars=8')
printf 'fresh 99' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy duplicate text failed"
wait_count '^KIBO clipboard quick_chip shown otp=0 chars=8' "$C" && pass "H a repeat copy of the newest item refreshes the quick-paste chip" || fail "H duplicate copy did not refresh the quick chip"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after duplicate quick chip"; sync_origin
if geom button quick >/dev/null; then pass "H repeat-copy quick-paste chip is visible again"; else fail "H repeat-copy quick chip missing"; fi
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after duplicate chip check"; sync_origin

# Fresh OTP copy: chip shows the grouped code and pastes only digits.
start_field
C=$(count_log '^KIBO clipboard quick_chip shown otp=1 chars=6')
printf '654321' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy OTP failed"
wait_count '^KIBO clipboard quick_chip shown otp=1 chars=6' "$C" || fail "H OTP quick chip log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after OTP quick chip"; sync_origin
C=$(count_log '^KIBO clipboard quick_paste otp=1 chars=6')
click_button quick
if wait_field "654321"; then pass "H OTP quick-paste chip types the code digits"; else fail "H OTP quick paste failed: got \"$(field_get text)\""; fi
wait_count '^KIBO clipboard quick_paste otp=1 chars=6' "$C" && pass "H OTP quick paste is logged as otp=1" || fail "H OTP quick_paste log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after OTP paste"; sync_origin

# Dismiss the quick chip without typing anything.
start_field
C=$(count_log '^KIBO clipboard quick_chip shown otp=0 chars=7')
printf 'later 1' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy dismiss text failed"
wait_count '^KIBO clipboard quick_chip shown otp=0 chars=7' "$C" || fail "H dismiss quick chip show log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after dismiss chip showed"; sync_origin
C=$(count_log '^KIBO clipboard quick_chip hidden reason=dismissed')
click_button quick_clear
wait_count '^KIBO clipboard quick_chip hidden reason=dismissed' "$C" && pass "H quick-paste dismiss button hides the chip" || fail "H quick chip dismiss log missing"
B=$(count_log '^KIBO keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after dismiss"; sync_origin
if [ -z "$(field_get text)" ]; then pass "H dismissing the quick chip types nothing"; else fail "H dismiss typed text: \"$(field_get text)\""; fi
if ! geom button quick >/dev/null; then pass "H dismissed quick-paste chip is gone from the toolbar"; else fail "H quick chip still visible after dismiss"; fi

# Clipboard page: OTP label grouping and pause banner.
"$KIBO" clipboard add "482913" > /dev/null 2>&1 || fail "H clipboard add OTP failed"
B=$(count_log '^KIBO keys_end')
click_button clip
N=$(wait_keys "$B") || fail "H no geometry block after opening clipboard page"; sync_origin
BLOCK=$(awk '/KIBO keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔑 482 913'; then pass "H OTP clipboard entry shows the grouped code with the lock badge"; else fail "H OTP label not grouped: $(echo "$BLOCK" | grep '482' | tail -1)"; fi
B=$(count_log '^KIBO keys_end')
click_label "Pause"
if wait_log '^KIBO clipboard paused=1'; then pass "H clipboard Pause still stops watching"; else fail "H Pause failed"; fi
N=$(wait_keys "$B") || fail "H no geometry block after pause banner"; sync_origin
if geom find "⏸ New copies are not being saved" >/dev/null; then pass "H paused clipboard page shows the paused banner"; else fail "H paused banner missing"; fi
B=$(count_log '^KIBO keys_end')
click_label "⏸ New copies are not being saved"
if wait_log '^KIBO clipboard paused=0'; then pass "H clicking the paused banner resumes clipboard watching"; else fail "H banner click did not resume"; fi
N=$(wait_keys "$B") || fail "H no geometry block after resuming"; sync_origin
if ! geom find "⏸ New copies are not being saved" >/dev/null; then pass "H paused banner disappears after resuming"; else fail "H paused banner still visible after resume"; fi

echo "--- I: settings pages, search, live preview, modified marker ---"
MARK=$(count_log '^KIBO settings marker modified=1')
PREV=$(count_log '^KIBO settings preview font_size=17 corner_radius=11')
"$KIBO" settings > "$RT/settings_i.out" 2>&1 || fail "I settings open failed: $(cat "$RT/settings_i.out")"
wait_count '^KIBO settings marker modified=1' "$MARK" && pass "I settings window shows the modified marker for a changed config" || fail "I modified marker log missing: $(cat "$RT/settings_i.out")"
wait_count '^KIBO settings preview font_size=17 corner_radius=11' "$PREV" && pass "I live settings preview starts with the current font size and radius" || fail "I preview log missing: $(cat "$RT/settings_i.out")"
PAGE=$(count_log '^KIBO settings page name=typing')
"$KIBO" settings --page typing > "$RT/settings_page.out" 2>&1 || fail "I settings --page typing failed: $(cat "$RT/settings_page.out")"
wait_count '^KIBO settings page name=typing' "$PAGE" && pass "I kibo settings --page typing switches to the Typing page" || fail "I typing page log missing"
C_SEARCH=$(count_log '^KIBO settings search chars=11 matches=1 page=typing')
"$KIBO" settings --search punctuation > "$RT/settings_search.out" 2>&1 || fail "I settings --search failed: $(cat "$RT/settings_search.out")"
wait_count '^KIBO settings search chars=11 matches=1 page=typing' "$C_SEARCH" && pass "I settings search filters rows and jumps to the matching page" || fail "I search log missing: $(grep 'KIBO settings search' "$RT/kibo.log" | tail -2)"
C_NONE=$(count_log '^KIBO settings search chars=4 matches=0 page=appearance')
"$KIBO" settings --search zzzz > "$RT/settings_none.out" 2>&1 || fail "I settings --search zzzz failed"
wait_count '^KIBO settings search chars=4 matches=0 page=appearance' "$C_NONE" && pass "I settings search with no match reports zero matches" || fail "I no-result search log missing: $(grep 'KIBO settings search' "$RT/kibo.log" | tail -2)"
C_CLEAR=$(count_log '^KIBO settings search chars=0 matches=23 page=appearance')
"$KIBO" settings --search "" > "$RT/settings_clear.out" 2>&1 || fail "I settings --search clear failed: $(cat "$RT/settings_clear.out")"
wait_count '^KIBO settings search chars=0 matches=23 page=appearance' "$C_CLEAR" && pass "I clearing settings search restores all 23 rows" || fail "I clear search log missing: $(grep 'KIBO settings search' "$RT/kibo.log" | tail -2)"
PREV19=$(count_log '^KIBO settings preview font_size=19 corner_radius=11')
MARK19=$(count_log '^KIBO settings marker modified=1')
"$KIBO" set font_size 19 > /dev/null 2>&1 || fail "I set font_size 19 failed"
wait_count '^KIBO settings preview font_size=19 corner_radius=11' "$PREV19" && pass "I changing font_size updates the live settings preview" || fail "I preview update log missing: $(grep 'KIBO settings preview' "$RT/kibo.log" | tail -2)"
wait_count '^KIBO settings marker modified=1' "$MARK19" && pass "I changing a setting refreshes the modified marker" || fail "I marker update log missing"
PREV17B=$(count_log '^KIBO settings preview font_size=17 corner_radius=11')
"$KIBO" set font_size 17 > /dev/null 2>&1 || fail "I restore font_size 17 failed"
wait_count '^KIBO settings preview font_size=17 corner_radius=11' "$PREV17B" && pass "I restoring font_size updates the live preview back to 17" || fail "I preview restore log missing"
PAGE_ERR=$(count_log '^KIBO settings page_error')
if "$KIBO" settings --page nope > "$RT/settings_bad.out" 2>&1; then fail "I unknown settings page was accepted"; else pass "I unknown settings page is rejected with a non-zero exit"; fi
wait_count '^KIBO settings page_error' "$PAGE_ERR" && pass "I unknown settings page logs a page error" || fail "I page error log missing"
CLOSED=$(count_log '^KIBO settings closed')
"$KIBO" settings --close > /dev/null 2>&1 || fail "I settings close failed"
wait_count '^KIBO settings closed' "$CLOSED" && pass "I settings window closes" || fail "I settings close log missing"

echo "--- J: Arabic frequency list and n-gram next-word prediction (K2) ---"
"$KIBO" quit > /dev/null 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
KIBO_PID=""
python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
p = sys.argv[1]
d = json.load(open(p, encoding="utf-8"))
d.setdefault("keyboard", {})["layout_override"] = "ara"
d.setdefault("typing", {})["next_word"] = True
d.setdefault("typing", {})["autocorrect"] = True
json.dump(d, open(p, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
PY
start_kibo
take_bbox "$RT/shot_phase_j.png" "J initial"
start_field
for LAB in ش ك ر ا; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.45
click_button sugg0; sleep 0.45
if wait_field "شكرا على"; then pass "J Arabic next-word prediction suggested the corpus continuation 'على' after 'شكرا' and typed it"; else fail "J Arabic next-word prediction failed: got \"$(field_get text)\""; fi
wait_log '^KIBO suggest accept word="على" chars=3 inserted=true' && pass "J Arabic next-word acceptance is logged" || fail "J no Arabic suggestion accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"
click_label "."; sleep 0.3
start_field
for LAB in ا ل س ل م ا; do click_label "$LAB"; sleep 0.12; done
click_label "."; sleep 0.5
if wait_field "السلام."; then pass "J Arabic nearby-key autocorrect turns 'السلما.' into 'السلام.' using the frequency list"; else fail "J Arabic nearby autocorrect failed: got \"$(field_get text)\""; fi
wait_log '^KIBO autocorrect from="السلما" to="السلام" undo=false inserted=true' && pass "J Arabic nearby-key correction is logged" || fail "J no Arabic autocorrect log: $(grep '^KIBO autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"; sleep 0.35
if wait_field "السلما"; then pass "J immediate Backspace undoes the Arabic nearby-key autocorrect"; else fail "J Arabic nearby undo failed: got \"$(field_get text)\""; fi
click_label "."; sleep 0.3
TXT_SHK=$(field_get text)
for LAB in ش ك; do click_label "$LAB"; sleep 0.12; done
click_button sugg0; sleep 0.4
EXP_SHK=$(python3 -c 'import sys; print(sys.argv[1] + "شكرا", end="")' "$TXT_SHK")
if wait_field "$EXP_SHK"; then pass "J frequency list adds an Arabic completion outside the built-in list ('شك' -> 'شكرا' in slot 0)"; else fail "J frequency-ranked Arabic completion failed: got \"$(field_get text)\" expected \"$EXP_SHK\""; fi
wait_log '^KIBO suggest accept word="شكرا" chars=2 inserted=true' && pass "J frequency-ranked Arabic completion acceptance is logged (word=شكرا, 2 chars inserted)" || fail "J no شكرا accept log: $(grep '^KIBO suggest' "$RT/kibo.log" | tail -2)"

"$KIBO" quit > /dev/null 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "E quit closed the Phase E instance"; KIBO_PID=""; else fail "E instance still running"; fi

echo "kibo log errors (stderr lines, phase D):"
grep -vE '^(KIBO |$)' "$RT/kibo.log" | head -10
cp "$RT/kibo.log" "$ROOT/target/test-logs/sway/kibo-last.log" 2>/dev/null || true
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

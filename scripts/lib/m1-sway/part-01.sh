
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
    local now=$(grep -c '^VKBD keys_end' "$RT/kibo.log" 2>/dev/null || true)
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
  python3 "$SPIKES/harness/python/field_gtk.py" --out "$RT/field.json" --title "FieldWindow" >"$RT/field.log" 2>&1 &
  FIELD_PID=$!
  for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
  sleep 0.3
  swaymsg -q '[title="FieldWindow"] focus' 2>/dev/null
  for _ in $(seq 1 30); do [ "$(field_get active)" = "True" ] && break; sleep 0.1; done
  echo "field ready: active=$(field_get active) cycles=$(field_get focus_cycles)"
}
start_kibo() {
  GDK_BACKEND=wayland GTK_USE_PORTAL=0 "$KIBO" --test-io < /dev/null > "$RT/kibo.log" 2>&1 &
  KIBO_PID=$!
  for _ in $(seq 1 100); do grep -q '^VKBD ready' "$RT/kibo.log" 2>/dev/null && break; sleep 0.1; done
  READY=$(grep -m1 '^VKBD ready' "$RT/kibo.log" 2>/dev/null)
  echo "kibo: $READY"
  for _ in $(seq 1 100); do
    N=$(grep -c '^VKBD keys_end' "$RT/kibo.log" 2>/dev/null || true)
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


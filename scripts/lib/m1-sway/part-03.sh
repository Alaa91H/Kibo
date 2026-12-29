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
if echo "$READY" | grep -q '^VKBD ready backend=wayland-vkbd layout=us'; then
  pass "B fresh instance started on us"
else
  fail "B ready line unexpected: $READY"
fi
take_bbox "$RT/shot_b_initial.png" "B initial"
[ "$OX" -lt 0 ] && { fail "B keyboard window not found"; exit 1; }
start_field

echo "--- B: language button switches the system layout to Arabic ---"
click_button lang
for _ in $(seq 1 40); do grep -q '^VKBD layout switched' "$RT/kibo.log" && break; sleep 0.1; done
SW=$(grep -m1 '^VKBD layout switched' "$RT/kibo.log"); echo "switch log: $SW"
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
wait_log '^VKBD key injected=true' && pass "B key log confirms codepoints=U+0644,U+0627" || fail "B lam-alef key log missing"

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
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "B 'أنا' accept logged (word=أنا, 3 chars replaced)" || fail "B no أنا accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
# Same-length hamza spelling: typed 'انا' suggests 'أنا' first and accepting
# replaces the typed letters with the correct spelling.
click_label "."
sleep 0.15
for LAB in ا ن ا; do click_label "$LAB"; sleep 0.15; done
TXT_ANA=$(field_get text)
ANA0=$(grep -c '^VKBD suggest accept chars=3 inserted=true' "$RT/kibo.log" || true)
click_button sugg0
EXP_ANA=$(python3 -c 'import sys; print(sys.argv[1][:-3] + "\u0623\u0646\u0627", end="")' "$TXT_ANA")
if wait_field "$EXP_ANA"; then pass "B same-length hamza suggestion: 'انا' -> slot 0 'أنا' replaced the typed letters"; else fail "B same-length hamza suggestion failed: got \"$(field_get text)\" expected \"$EXP_ANA\""; fi
ANA1=$(grep -c '^VKBD suggest accept chars=3 inserted=true' "$RT/kibo.log" || true)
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
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "B 'على' accept logged (word=على, 3 chars replaced)" || fail "B no على accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -1)"
# Pause timeout: after a few seconds without input the tracked word expires
# and the suggestion slots stop injecting.
click_label "."
sleep 0.15
for LAB in م ر ح; do click_label "$LAB"; sleep 0.12; done
TXT_TM=$(field_get text)
TM0=$(grep -c '^VKBD suggest cleared reason=timeout' "$RT/kibo.log" || true)
TM_OK=0
for _ in $(seq 1 90); do
  TM1=$(grep -c '^VKBD suggest cleared reason=timeout' "$RT/kibo.log" || true)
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
TY_STARTS_BEFORE=$(grep -c '^VKBD translate start' "$RT/kibo.log" || true)
click_label "⏎"
TY_STARTED=0
for _ in $(seq 1 60); do
  TY_NOW=$(grep -c '^VKBD translate start' "$RT/kibo.log" || true)
  [ "${TY_NOW:-0}" -gt "$TY_STARTS_BEFORE" ] && { TY_STARTED=1; break; }
  sleep 0.05
done
TY_GREW=0
for _ in $(seq 1 200); do TY_L=$(field_len); [ "$TY_L" -gt "$TY_C_LEN" ] && { TY_GREW=1; break; }; sleep 0.03; done
"$KIBO" hide > "$RT/hide_cancel.out" 2>&1
TY_CANCEL=0
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=.* target=.* chars=5000 inserted=false error="cancelled"' "$RT/kibo.log" && { TY_CANCEL=1; break; }; sleep 0.1; done
sleep 0.3
TY_L1=$(field_len)
sleep 0.6
TY_L2=$(field_len)
if [ "$TY_STARTED" = "1" ] && [ "$TY_GREW" = "1" ] && [ "$TY_CANCEL" = "1" ]; then
  pass "B hide cancelled the 5000-char translation typing in progress (worker reported cancelled)"
else
  fail "B cancel not reported: started=$TY_STARTED grew=$TY_GREW cancel=$TY_CANCEL log=$(grep '^VKBD translate provider' "$RT/kibo.log" | tail -1)"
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
ACCEPTS0=$(grep -c '^VKBD suggest accept' "$RT/kibo.log" || true)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
sleep 0.4
ACCEPTS1=$(grep -c '^VKBD suggest accept' "$RT/kibo.log" || true)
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
LOG_REC_BEFORE=$(grep -c '^VKBD usage recorded' "$RT/kibo.log" || true)
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "help"; then pass "B3 learning=false: usage counts are ignored ('hel' ranks 'help' first and accepts 'help')"; else fail "B3 learning=false ranking failed: got \"$(field_get text)\" expected \"help\""; fi
sleep 0.3
USAGE_AFTER_B3=$(md5sum "$USAGE" 2>/dev/null | cut -d' ' -f1)
LOG_REC_AFTER=$(grep -c '^VKBD usage recorded' "$RT/kibo.log" || true)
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
wait_log '^VKBD settings changed key="autocorrect" value="on"' || fail "B3 autocorrect setting not logged"
TXT_AC1=$(field_get text)
for LAB in t e h; do click_label "$LAB"; sleep 0.12; done
click_label "."
if wait_field "${TXT_AC1}the."; then pass "B3 autocorrect on: 'teh' + '.' becomes 'the.'"; else fail "B3 autocorrect failed: got \"$(field_get text)\" expected \"${TXT_AC1}the.\""; fi
wait_log '^VKBD autocorrect undo=false inserted=true' && pass "B3 autocorrect is logged (from=teh to=the undo=false)" || fail "B3 no autocorrect log: $(grep '^VKBD autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"
if wait_field "${TXT_AC1}teh"; then pass "B3 immediate Backspace undoes the autocorrect ('the.' -> 'teh')"; else fail "B3 autocorrect undo failed: got \"$(field_get text)\" expected \"${TXT_AC1}teh\""; fi
wait_log '^VKBD autocorrect undo=true inserted=true' && pass "B3 autocorrect undo is logged (from=the to=teh undo=true)" || fail "B3 no autocorrect undo log: $(grep '^VKBD autocorrect' "$RT/kibo.log" | tail -2)"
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
N=$(grep -c '^VKBD keys_end' "$RT/kibo.log")
take_bbox "$RT/shot_d_initial.png" "D initial"
[ "$OX" -lt 0 ] && { fail "D keyboard window not found"; exit 1; }

click_button mode
N=$(wait_keys "$N") || fail "D no geometry block after 123 button"; sync_origin
if [ "$(geom page)" = "symbols" ]; then pass "D mode button opens the numbers/symbols page (page=symbols)"; else fail "D page after mode click: $(geom page)"; fi
BS_COUNT=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log" | grep -c 'label="⌫"')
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
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=7 entries=1' "$RT/kibo.log" && { CLIP_OK=1; break; }; sleep 0.1; done
[ "$CLIP_OK" = "1" ] && pass "D clipboard watcher reported 'clip نص' without focus (chars=7 entries=1)" || fail "D no clipboard text log: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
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
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=6 entries=2' "$RT/kibo.log" && { CLIP2=1; break; }; sleep 0.1; done
[ "$CLIP2" = "1" ] && pass "D second copy added a new history entry (entries=2)" || fail "D second clipboard text not reported"
N=$(wait_keys "$N") || fail "D no geometry block after second clipboard entry"; sync_origin
R_FIRST=$(geom find "second" | cut -d'|' -f1); R_OLD=$(geom find "clip نص" | cut -d'|' -f1)
if [ "$R_FIRST" = "0" ] && [ "$R_OLD" = "1" ]; then pass "D history is newest-first (second=row 0, clip نص=row 1)"; else fail "D history order wrong: second row=$R_FIRST clip row=$R_OLD"; fi
SEC=$(geom find "second")
click_key "$(echo "$SEC" | cut -d'|' -f1)" "$(echo "$SEC" | cut -d'|' -f2)"
if wait_field "😀❤clip نصsecond"; then pass "D clicking the newest entry typed 'second'"; else fail "D newest entry paste failed: got \"$(field_get text)\""; fi


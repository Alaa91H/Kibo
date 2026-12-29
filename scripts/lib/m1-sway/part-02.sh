# =====================================================================
# Phase A — English layout
# =====================================================================
echo ""
echo "=== Phase A: English layout ==="
start_kibo
if echo "$READY" | grep -q '^VKBD ready backend=wayland-vkbd layout=us layout_name="English (US)"' && echo "$READY" | grep -q 'input_source="sway IPC"'; then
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
echo "key log lines: $(grep -c '^VKBD key injected=true' "$RT/kibo.log")"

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
wait_log '^VKBD key control=backspace injected=true' && pass "A Backspace sent as key event (control=backspace)" || fail "A no backspace control log"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
click_key 3 6
ACT_OK=0
for _ in $(seq 1 40); do
  ACT=$(field_get activations)
  if [ "${ACT:-0}" -gt "$ACT0" ]; then ACT_OK=1; break; fi
  sleep 0.1
done
[ "$ACT_OK" = "1" ] && pass "A Enter was delivered as Return to the GTK app (Entry activate fired: $ACT0 -> $ACT)" || fail "A Enter not delivered (activations stayed $ACT0)"
wait_log '^VKBD key control=enter injected=true' && pass "A Enter sent as key event (control=enter)" || fail "A no enter control log"
[ "$(field_get active)" = "True" ] && [ "$(field_get focus_cycles)" = "1" ] && pass "A focus stayed in the app after Backspace/Enter" || fail "A focus changed after control keys"

echo "--- A: control row (Left, Delete, Right, Tab) ---"
L=$(geom find "←") || fail "A Left arrow key not in geometry"
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
DELK=$(geom find "⌦") || fail "A Delete key not in geometry"
click_key "$(echo "$DELK" | cut -d'|' -f1)" "$(echo "$DELK" | cut -d'|' -f2)"
if wait_field "ss"; then pass "A Left + Delete removed the character before the cursor ('sss' -> 'ss')"; else fail "A Left/Delete failed: got \"$(field_get text)\""; fi
wait_log '^VKBD key control=left injected=true' && pass "A Left arrow sent as key event (control=left)" || fail "A no left control log"
wait_log '^VKBD key control=delete injected=true' && pass "A Delete sent as key event (control=delete)" || fail "A no delete control log"
R=$(geom find "→") || fail "A Right arrow key not in geometry"
click_key "$(echo "$R" | cut -d'|' -f1)" "$(echo "$R" | cut -d'|' -f2)"
click_key 1 1
if wait_field "sss"; then pass "A Right arrow moved the cursor to the end (typing 's' appended -> 'sss')"; else fail "A Right arrow failed: got \"$(field_get text)\""; fi
wait_log '^VKBD key control=right injected=true' && pass "A Right arrow sent as key event (control=right)" || fail "A no right control log"

echo "--- A: navigation keys (Home, End, PgUp, PgDn) ---"
for pair in "Home:home" "PgUp:pageup" "PgDn:pagedown" "End:end"; do
  LABEL=${pair%%:*}; NAME=${pair##*:}
  K=$(geom find "$LABEL") || { fail "A navigation key $LABEL not in geometry"; continue; }
  click_key "$(echo "$K" | cut -d'|' -f1)" "$(echo "$K" | cut -d'|' -f2)"
  OK=0
  for _ in $(seq 1 25); do grep -q "^VKBD key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "A $LABEL sent as key event (control=$NAME)" || fail "A navigation key $LABEL not logged"
done
if wait_field "sss"; then pass "A navigation keys left the field text unchanged ('sss')"; else fail "A navigation keys changed the field: got \"$(field_get text)\""; fi

echo "--- A: translation panel (free online service, local mock) ---"
TXT0=$(field_get text)
click_button tr
N=$(wait_keys "$N") || fail "A no geometry block after translate button"
grep -q '^VKBD translate panel=open' "$RT/kibo.log" && pass "A translate button opens the translation panel" || fail "A no panel=open log"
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
grep -q '^VKBD translate start provider=libretranslate chars=6' "$RT/kibo.log" && pass "A Enter in the panel starts one translation request (provider=libretranslate, chars=6)" || fail "A no translate start log: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
TR_OK=0
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=en target=ar chars=16 inserted=true' "$RT/kibo.log" && { TR_OK=1; break; }; sleep 0.1; done
[ "$TR_OK" = "1" ] && pass "A mock service result (source=en, target=ar) was inserted into the focused app" || fail "A translate did not finish: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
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
grep -q '^VKBD translate panel=closed' "$RT/kibo.log" && pass "A translate button closes the translation panel" || fail "A no panel=closed log"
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
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=en target=ar chars=12 inserted=true' "$RT/kibo.log" && { SH_TR=1; break; }; sleep 0.1; done
[ "$SH_TR" = "1" ] && pass "A shifted key after the pre-latched Shift produced H in the panel (Hh translated)" || fail "A Shift-before-panel translation missing: $(grep '^VKBD translate' "$RT/kibo.log" | tail -2)"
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
grep -q '^VKBD translate start provider=libretranslate chars=4' "$RT/kibo.log" && pass "A Translate button starts a request (chars=4)" || fail "A Translate button did not start: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
ERR_OK=0
for _ in $(seq 1 60); do grep -q '^VKBD translate error="provider error (HTTP 400): bad input"' "$RT/kibo.log" && { ERR_OK=1; break; }; sleep 0.1; done
[ "$ERR_OK" = "1" ] && pass "A server error is reported as a clear translate error (HTTP 400: bad input)" || fail "A missing panel error log: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
if [ "$(field_get text)" = "$TXT1" ]; then pass "A failed translation inserted nothing into the app"; else fail "A failed translation changed the field: got \"$(field_get text)\""; fi
if [ "$(field_get activations)" = "$ACT_E0" ]; then pass "A failed panel request sent no Return to the app"; else fail "A activations changed on error"; fi
for _ in 1 2 3 4; do click_label "⌫"; sleep 0.12; done
for LAB in s l o w; do click_label "$LAB"; sleep 0.12; done
STARTS0=$(grep -c '^VKBD translate start ' "$RT/kibo.log")
click_button tr_run
for _ in $(seq 1 40); do [ "$(grep -c '^VKBD translate start ' "$RT/kibo.log")" -gt "$STARTS0" ] && break; sleep 0.1; done
click_label "⌫"
CANCEL_OK=0
for _ in $(seq 1 30); do grep -q '^VKBD translate cancelled=edit' "$RT/kibo.log" && { CANCEL_OK=1; break; }; sleep 0.1; done
[ "$CANCEL_OK" = "1" ] && pass "A editing the buffer cancels the in-flight request" || fail "A no cancelled=edit log"
sleep 0.9
if [ "$(field_get text)" = "$TXT1" ]; then pass "A cancelled request inserted nothing when its delayed reply arrived"; else fail "A stale reply changed the field: got \"$(field_get text)\""; fi
INSERTED=$(grep -c '^VKBD translate provider=.* inserted=true' "$RT/kibo.log")
[ "$INSERTED" = "2" ] && pass "A only the two earlier successful translations were inserted (inserted=true count=2)" || fail "A inserted=true count=$INSERTED"
click_button tr_close
N=$(wait_keys "$N") || fail "A no geometry block after close button"
grep -q '^VKBD translate panel=closed' "$RT/kibo.log" && pass "A close button (✕) closes the translation panel" || fail "A close button did not close the panel"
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
wait_log '^VKBD suggest accept chars=1 inserted=true' && pass "A suggestion acceptance is logged (word=hello, 1 char inserted)" || fail "A no suggest accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
USAGE="$XDG_DATA_HOME/kibo/usage.txt"
wait_log '^VKBD usage recorded count=1' && pass "A accepted word usage is logged as a count only" || fail "A no usage recorded log: $(grep '^VKBD usage' "$RT/kibo.log" | tail -2)"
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
wait_log '^VKBD suggest accept chars=2 inserted=true' && pass "A second accept is logged (word=hello, 2 chars inserted)" || fail "A no second accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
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
wait_log '^VKBD suggest accept chars=1 inserted=true' && pass "A 'th' accept logged (word=the, 1 char inserted)" || fail "A no 'the' accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
# End the word so the frequency test starts from a clean tracker.
click_label "."
sleep 0.15
# Frequency ranking: 'wo' suggests the common word 'would' ahead of shorter words.
TXT_WO=$(field_get text)
for LAB in w o; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_WO}would"; then pass "A frequency-ranked prefix 'wo' completed to 'would' ahead of shorter words"; else fail "A frequency completion failed: got \"$(field_get text)\" expected \"${TXT_WO}would\""; fi
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "A frequency-ranked completion acceptance is logged (word=would, 3 chars inserted)" || fail "A no would accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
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
wait_log '^VKBD suggest accept chars=2 inserted=true' && pass "A capitalized accept logged (word=Hello, 2 chars inserted)" || fail "A no capitalized accept log"
# Personal dictionary word added by the CLI before startup: 'kib' -> 'kiboword'.
click_label "."
sleep 0.15
TXT_D=$(field_get text)
for LAB in k i b; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_D}kiboword"; then pass "A personal dictionary word 'kiboword' completed from prefix 'kib'"; else fail "A personal dictionary suggestion failed: got \"$(field_get text)\" expected \"${TXT_D}kiboword\""; fi
DICT_OK=0
for _ in $(seq 1 25); do grep -q '^VKBD suggest accept chars=5 inserted=true' "$RT/kibo.log" && { DICT_OK=1; break; }; sleep 0.1; done
[ "$DICT_OK" = "1" ] && pass "A personal dictionary accept logged (word=kiboword, 5 chars inserted)" || fail "A no personal dictionary accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"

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
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate target=fr saved=true' "$RT/kibo.log"; then pass "A picking French sets target=fr, saves it and returns to the key rows"; else fail "A target pick failed: page=$(geom page) log=$(grep '^VKBD translate target' "$RT/kibo.log" | tail -1)"; fi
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
if [ "$(geom page)" = "languages" ] && grep -q '^VKBD translate languages=open mode=source' "$RT/kibo.log"; then pass "A source button opens the language page in source mode"; else fail "A source picker did not open: page=$(geom page)"; fi
if geom find "Auto" > /dev/null; then pass "A source language page includes an Auto key"; else fail "A Auto key missing from source language page"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
ES=$(geom find "Spanish") || fail "A Spanish language key not in geometry"
click_key "$(echo "$ES" | cut -d'|' -f1)" "$(echo "$ES" | cut -d'|' -f2)"
N=$(wait_keys "$N") || fail "A no geometry block after picking Spanish source"
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate source=es saved=true' "$RT/kibo.log"; then pass "A picking Spanish sets source=es, saves it and returns to the key rows"; else fail "A source pick failed: page=$(geom page) log=$(grep '^VKBD translate source' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="es" and t["target"]=="fr", t
PY
then pass "A explicit source is persisted (source=es, target=fr)"; else fail "A config.json after source pick: $(cat "$RT/config/kibo/config.json")"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
# The picked explicit source must be sent to the provider (TL-09).
click_button tr_run
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=es target=fr chars=13 inserted=true' "$RT/kibo.log" && break; sleep 0.1; done
grep -q '^VKBD translate provider=libretranslate source=es target=fr chars=13 inserted=true' "$RT/kibo.log" && pass "A explicit source pick sends source=es target=fr for the buffer" || fail "A explicit source request missing: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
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
C=$(count_log '^VKBD translate source=auto saved=true')
click_label "Auto"
wait_count '^VKBD translate source=auto saved=true' "$C" || fail "A Auto source not logged"
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate source=auto saved=true' "$RT/kibo.log"; then pass "A picking Auto restores local source detection (source=auto)"; else fail "A Auto source pick failed: page=$(geom page) log=$(grep '^VKBD translate source' "$RT/kibo.log" | tail -1)"; fi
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
grep -q '^VKBD translate swap source=fr target=en saved=true' "$RT/kibo.log" && pass "A swap uses the typed text language: source=fr (old target), target=en (detected)" || fail "A swap log: $(grep '^VKBD translate swap' "$RT/kibo.log" | tail -2)"
if [ "$(field_get text)" = "$TXT2" ]; then pass "A swap cleared the panel buffer without injecting into the app"; else fail "A swap changed the field: got \"$(field_get text)\""; fi
click_button tr_swap
grep -q '^VKBD translate swap source=en target=fr saved=true' "$RT/kibo.log" && pass "A second swap uses the explicit source and swaps back" || fail "A second swap log: $(grep '^VKBD translate swap' "$RT/kibo.log" | tail -2)"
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
grep -q '^VKBD translate start provider=libretranslate chars=4' "$RT/kibo.log" || fail "A slow request (chars=4) did not start"
click_button tr_swap
grep -q '^VKBD translate swap source=fr target=en saved=true' "$RT/kibo.log" && pass "A swap while a request is running switches to source=fr target=en" || fail "A swap during request log: $(grep '^VKBD translate swap' "$RT/kibo.log" | tail -1)"
grep -q '^VKBD translate cancelled=edit' "$RT/kibo.log" && pass "A swap cancels the in-flight request (cancelled=edit)" || fail "A no cancelled=edit after swap during request"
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
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate panel=closed' "$RT/kibo.log"; then pass "A closing the panel on the language page returns to the key rows"; else fail "A page after closing on languages: $(geom page)"; fi
META_P=$(geom meta); P_H=$(echo "$META_P" | cut -d'|' -f5); OX=24; OY=$((720 - 24 - P_H))

FO0=$(field_get entry_focus_out); [ -n "$FO0" ] || FO0=0
TABK=$(geom find "⇥") || fail "A Tab key not in geometry"
click_key "$(echo "$TABK" | cut -d'|' -f1)" "$(echo "$TABK" | cut -d'|' -f2)"
TAB_OK=0
for _ in $(seq 1 40); do FO=$(field_get entry_focus_out); [ "${FO:-0}" -gt "$FO0" ] && { TAB_OK=1; break; }; sleep 0.1; done
[ "$TAB_OK" = "1" ] && pass "A Tab was delivered as a key event (Entry focus moved to the next widget: focus_out $FO0 -> $FO)" || fail "A Tab not delivered (entry_focus_out stayed $FO0)"
wait_log '^VKBD key control=tab injected=true' && pass "A Tab sent as key event (control=tab)" || fail "A no tab control log"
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
  for _ in $(seq 1 25); do grep -q "^VKBD key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
  [ "$OK" = "1" ] && pass "A $LABEL sent as key event (control=$NAME)" || fail "A navigation key $LABEL not logged"
done
if [ "$(field_get text)" = "$BEFORE_UD" ]; then pass "A Up/Down arrows left the field text unchanged"; else fail "A Up/Down changed the field: got \"$(field_get text)\""; fi

echo "--- A: drag grip by (+40,-30) ---"
G=$(geom button grip); GX=$(echo "$G" | cut -d'|' -f1); GY=$(echo "$G" | cut -d'|' -f2)
"$INJECT" pointer-drag --x1 $((OX + GX)) --y1 $((OY + GY)) --x2 $((OX + GX + 40)) --y2 $((OY + GY - 30)) --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "A pointer-drag failed: $(tail -1 "$RT/click.err")"
for _ in $(seq 1 30); do grep -q '^VKBD moved mode=layer-shell side_margin=64 bottom_margin=54' "$RT/kibo.log" && break; sleep 0.1; done
MV=$(grep -m1 '^VKBD moved' "$RT/kibo.log"); echo "move log: $MV"
if echo "$MV" | grep -q 'side_margin=64 bottom_margin=54'; then pass "A grip drag moved margins to side=64 bottom=54"; else fail "A drag move log unexpected: $MV"; fi
sleep 0.4
MOVED=$(bbox_take "$RT/shot_moved.png"); echo "screenshot moved: $MOVED"
expect_near "A dragged window x (64)" 64 "$(bbox_field "$MOVED" x)" 4
expect_near "A dragged window y (720-54-height)" $((720 - 54 - M_H)) "$(bbox_field "$MOVED" y)" 4


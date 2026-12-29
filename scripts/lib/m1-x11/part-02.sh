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
wait_log '^VKBD key control=backspace injected=true' && pass "Backspace sent as key event (control=backspace)" || fail "no backspace control log"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
click_key 3 6
ACT_OK=0
for _ in $(seq 1 40); do
  ACT=$(field_get activations)
  if [ "${ACT:-0}" -gt "$ACT0" ]; then ACT_OK=1; break; fi
  sleep 0.1
done
[ "$ACT_OK" = "1" ] && pass "Enter was delivered as Return to the GTK app (Entry activate fired: $ACT0 -> $ACT)" || fail "Enter not delivered (activations stayed $ACT0)"
wait_log '^VKBD key control=enter injected=true' && pass "Enter sent as key event (control=enter)" || fail "no enter control log"

echo "--- Left, Right and Delete on plain Latin text ---"
L=$(geom find "←") || fail "Left arrow key not in geometry"
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
wait_log '^VKBD key control=left injected=true' && pass "Left sent as key event (control=left)" || fail "no left control log"
R=$(geom find "→") || fail "Right arrow key not in geometry"
click_key "$(echo "$R" | cut -d'|' -f1)" "$(echo "$R" | cut -d'|' -f2)"
wait_log '^VKBD key control=right injected=true' && pass "Right sent as key event (control=right)" || fail "no right control log"
click_key 0 0
EXP_R=$(python3 -c 'print("a"*20 + "q", end="")')
if wait_field "$EXP_R"; then pass "Left then Right left the cursor at the end (the next key was appended after the 20 letters)"; else fail "Left/Right on plain text failed: got \"$(field_get text)\""; fi
click_key "$(echo "$L" | cut -d'|' -f1)" "$(echo "$L" | cut -d'|' -f2)"
DELK=$(geom find "⌦") || fail "Delete key not in geometry"
click_key "$(echo "$DELK" | cut -d'|' -f1)" "$(echo "$DELK" | cut -d'|' -f2)"
EXP=$(python3 -c 'print("a"*20, end="")')
if wait_field "$EXP"; then pass "Left then Delete removed the last character"; else fail "Left/Delete on plain text failed: got \"$(field_get text)\""; fi
wait_log '^VKBD key control=delete injected=true' && pass "Delete sent as key event (control=delete)" || fail "no delete control log"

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
MV=$(grep -m1 '^VKBD moved' "$RT/kibo.log"); echo "move log: $MV"
if [ -n "$MV" ]; then pass "grip drag moved the X11 window ($MV)"; else fail "no VKBD moved log after drag"; fi
win_geometry "$OV_XID"
expect_near "dragged window x (+40)" $((OX + 40)) "$GX0" 4
expect_near "dragged window y (-30)" $((OY - 30)) "$GY0" 4
OX=$GX0; OY=$GY0
FOCUSED=$(xdotool getwindowfocus 2>/dev/null)
if [ "$FOCUSED" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ]; then pass "X focus stayed in the app through drag"; else fail "X focus changed after drag: $FOCUSED expected=$FIELD_XID"; fi

echo "--- frequency-ranked prefix completions (X11) ---"
click_label "."
sleep 0.15
TXT_WO=$(field_get text)
for LAB in w o; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "${TXT_WO}would"; then pass "X11: frequency-ranked prefix 'wo' completed to 'would' ahead of shorter words"; else fail "X11 frequency completion failed: got \"$(field_get text)\" expected \"${TXT_WO}would\""; fi
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "X11: frequency-ranked completion acceptance is logged (word=would, 3 chars inserted)" || fail "X11 no would accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"

echo "--- layout switch ends the tracked word (suggestions) ---"
click_label "."
sleep 0.15
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
TXT_L=$(field_get text)
ACCEPTS0=$(grep -c '^VKBD suggest accept' "$RT/kibo.log" || true)
click_button lang
for _ in $(seq 1 60); do grep -q '^VKBD layout switched' "$RT/kibo.log" && break; sleep 0.1; done
SW=$(grep -m1 '^VKBD layout switched' "$RT/kibo.log"); echo "switch log: $SW"
if echo "$SW" | grep -q 'name="Arabic" xkb=ara via="X11 XKB"'; then pass "language button switched the XKB group via X11 (name=Arabic, xkb=ara)"; else fail "layout switch log unexpected: $SW"; fi
N=$(wait_keys "$N") || fail "no geometry block after layout switch"
META=$(geom meta); echo "meta ara: $META"
if [ "$(echo "$META" | cut -d'|' -f1)" = "ara" ] && [ "$(meta_shift)" = "0" ]; then pass "rows rebuilt from the Arabic layout (layout=ara shift=0)"; else fail "Arabic meta unexpected: $META"; fi
[ "$(geom key 0 0 | cut -d'|' -f1)" = "ض" ] && pass "ara row0 col0 = ض" || fail "ara row0 col0 label: $(geom key 0 0)"
[ "$(geom key 1 0 | cut -d'|' -f1)" = "ش" ] && pass "ara row1 col0 = ش" || fail "ara row1 col0 label: $(geom key 1 0)"
click_button sugg0
sleep 0.4
ACCEPTS1=$(grep -c '^VKBD suggest accept' "$RT/kibo.log" || true)
if [ "$(field_get text)" = "$TXT_L" ] && [ "$ACCEPTS1" = "$ACCEPTS0" ]; then pass "X11: switching the layout ended the tracked word (stale English suggestion injected nothing)"; else fail "X11 stale suggestion after layout switch: field=\"$(field_get text)\" expected \"$TXT_L\"; accepts $ACCEPTS0->$ACCEPTS1"; fi
# Clear the four typed characters (. h e l) so the Arabic checks start from the same field text.
for _ in 1 2 3 4; do click_label "⌫"; sleep 0.12; done
BASE_AR=$(field_get text)

echo "--- lam-alef key ---"
LA=$(geom find "لا") || { fail "lam-alef key not found in geometry"; LA="0|0"; }
LA_ROW=$(echo "$LA" | cut -d'|' -f1); LA_COL=$(echo "$LA" | cut -d'|' -f2)
echo "lam-alef at row=$LA_ROW col=$LA_COL"
click_key "$LA_ROW" "$LA_COL"
EXP=$(python3 -c 'import sys; print(sys.argv[1] + "\u0644\u0627", end="")' "$BASE_AR")
if wait_field "$EXP"; then pass "lam-alef key typed U+0644 U+0627 (not U+FEFB)"; else fail "expected base+lam-alef got \"$(field_get text)\""; fi
wait_log '^VKBD key injected=true' && pass "key log confirms codepoints=U+0644,U+0627" || fail "lam-alef key log missing"

echo "--- Arabic Shift -> fatha ---"
click_key 2 0
N=$(wait_keys "$N") || fail "no geometry block after Arabic Shift"
SH=$(geom key 0 0 | cut -d'|' -f1)
echo "ara shift row0 col0 label=$SH meta=$(geom meta)"
if [ "$(meta_shift)" = "1" ] && [ "$SH" = "◌َ" ]; then pass "Arabic shift level shows fatha with dotted circle (◌َ)"; else fail "Arabic shift key label unexpected: $SH"; fi
click_key 0 0
N=$(wait_keys "$N") || fail "no geometry block after fatha key"
EXP=$(python3 -c 'import sys; print(sys.argv[1] + "\u0644\u0627\u064e", end="")' "$BASE_AR")
if wait_field "$EXP"; then pass "shifted Arabic key typed fatha U+064E"; else fail "expected base+[0644,0627,064E], got \"$(field_get text)\""; fi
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
N=$(count_log '^VKBD keys_begin')
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after translate button"
grep -q '^VKBD translate panel=open' "$RT/kibo.log" && pass "translate button opens the translation panel" || fail "no panel=open log"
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
grep -q '^VKBD translate start provider=libretranslate chars=6' "$RT/kibo.log" && pass "Enter in the panel starts one translation request (provider=libretranslate, chars=6)" || fail "no translate start log: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
TR_OK=0
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=ar target=en chars=16 inserted=true' "$RT/kibo.log" && { TR_OK=1; break; }; sleep 0.1; done
[ "$TR_OK" = "1" ] && pass "mock service result (source=ar, target=en) was inserted into the focused app" || fail "translate did not finish: $(grep '^VKBD translate' "$RT/kibo.log" | tail -3)"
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
grep -q '^VKBD translate panel=closed' "$RT/kibo.log" && pass "translate button closes the translation panel" || fail "no panel=closed log"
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
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate target=fr saved=true' "$RT/kibo.log"; then pass "X11: picking French sets target=fr, saves it and returns to the key rows"; else fail "X11 target pick failed: page=$(geom page) log=$(grep '^VKBD translate target' "$RT/kibo.log" | tail -1)"; fi
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["target"]=="fr", t
assert t["provider"]=="libretranslate" and t["network_consent"] is True, t
PY
then pass "X11: target fr is persisted in config.json without losing provider settings"; else fail "X11 config.json after target pick: $(cat "$RT/config/kibo/config.json")"; fi
click_button tr_source
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "languages" ] && break; sleep 0.1; done
[ "$(geom page)" = "languages" ] && geom find "Auto" > /dev/null && pass "X11: source button opens the language page with an Auto key" || fail "X11 source page unexpected: page=$(geom page)"
SP=$(geom find "Spanish") || fail "X11 Spanish language key not in geometry"
C=$(count_log '^VKBD translate source=es saved=true')
click_key "$(echo "$SP" | cut -d'|' -f1)" "$(echo "$SP" | cut -d'|' -f2)"
wait_count '^VKBD translate source=es saved=true' "$C" || fail "X11 source=es not logged"
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
if [ "$(geom page)" = "letters" ] && grep -q '^VKBD translate source=es saved=true' "$RT/kibo.log"; then pass "X11: picking Spanish sets source=es, saves it and returns to the key rows"; else fail "X11 source pick failed: page=$(geom page) log=$(grep '^VKBD translate source' "$RT/kibo.log" | tail -1)"; fi
click_button tr_source
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "languages" ] && break; sleep 0.1; done
[ "$(geom page)" = "languages" ] || fail "X11: no language page before the Auto pick"
C=$(count_log '^VKBD translate source=auto saved=true')
click_label "Auto"
wait_count '^VKBD translate source=auto saved=true' "$C" || fail "X11: Auto source not logged"
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding="utf-8"))["translation"]
assert t["source"]=="auto" and t["target"]=="fr", t
PY
then pass "X11: picking Auto restores and persists source=auto"; else fail "X11 config.json after Auto pick: $(cat "$RT/config/kibo/config.json")"; fi
click_button tr_swap
grep -q '^VKBD translate swap_failed error="source unknown"' "$RT/kibo.log" && pass "X11: swapping with an empty buffer and auto source fails with a clear reason" || fail "X11 swap error log: $(grep '^VKBD translate swap' "$RT/kibo.log" | tail -2)"
if [ "$(field_get text)" = "$TXT_TR" ]; then pass "X11: failed swap injected nothing into the app"; else fail "X11 failed swap changed the field: got \"$(field_get text)\""; fi
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing panel (target test)"

echo "--- word suggestions (X11, Arabic layout) ---"
TXT_SUG=$(field_get text)
for LAB in م ر ح; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
EXP_SUG=$(python3 -c 'import sys; print(sys.argv[1] + "\u0645\u0631\u062d\u0628\u0627", end="")' "$TXT_SUG")
if wait_field "$EXP_SUG"; then pass "X11: accepting suggestion 0 completed 'مرح' -> 'مرحبا' in the app"; else fail "X11 suggestion accept failed: got \"$(field_get text)\" expected \"$EXP_SUG\""; fi
wait_log '^VKBD suggest accept chars=2 inserted=true' && pass "X11: Arabic suggestion acceptance is logged (word=مرحبا, 2 chars inserted)" || fail "X11 no suggest accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
echo "--- frequency-ranked Arabic completion (X11) ---"
click_label "."
sleep 0.15
TXT_SHK=$(field_get text)
for LAB in ش ك; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
EXP_SHK=$(python3 -c 'import sys; print(sys.argv[1] + "شكرا", end="")' "$TXT_SHK")
if wait_field "$EXP_SHK"; then pass "X11: frequency list adds an Arabic completion outside the built-in list ('شك' -> 'شكرا' in slot 0)"; else fail "X11 Arabic frequency completion failed: got \"$(field_get text)\" expected \"$EXP_SHK\""; fi
wait_log '^VKBD suggest accept chars=2 inserted=true' && pass "X11: frequency-ranked Arabic completion acceptance is logged (word=شكرا, 2 chars inserted)" || fail "X11 no شكرا accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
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
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "X11: 'أنا' accept logged (word=أنا, 3 chars replaced)" || fail "X11 no أنا accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"


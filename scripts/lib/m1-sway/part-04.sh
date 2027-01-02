# =====================================================================
echo "--- D: multi-line clipboard text and size limits ---"
ACT0=$(field_get activations); [ -n "$ACT0" ] || ACT0=0
printf 'line1\nline2' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy multi-line failed"
ML=0
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=11 entries=3' "$RT/kibo.log" && { ML=1; break; }; sleep 0.1; done
[ "$ML" = "1" ] && pass "D multi-line copy stored in history (chars=11 entries=3)" || fail "D multi-line copy not reported: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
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
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=2500 entries=' "$RT/kibo.log" && { BIG_OK=1; break; }; sleep 0.1; done
[ "$BIG_OK" = "1" ] && pass "D long clipboard text (2500 chars) accepted whole (no size limit)" || fail "D no 2500-char text log: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
sync_origin
click_button clip
N=$(wait_keys "$N") || fail "D no geometry block after reopening the clipboard page"
sync_origin
[ "$(geom page)" = "clipboard" ] || fail "D clipboard page did not reopen: $(geom page)"
click_label "Pause"
if wait_log '^VKBD clipboard paused=1'; then pass "D clipboard page Pause stops watching"; else fail "D Pause click did not log paused=1"; fi
N=$(wait_keys "$N") || fail "D no geometry block after Pause"; sync_origin
[ "$(geom find "Resume" | cut -d'|' -f1)" != "" ] && pass "D Pause label changes to Resume after pausing" || fail "D Resume button not found after pause"
click_label "Resume"
if wait_log '^VKBD clipboard paused=0'; then pass "D Resume restarts clipboard watching"; else fail "D Resume click did not log paused=0"; fi
N=$(wait_keys "$N") || fail "D no geometry block after Resume"; sync_origin
click_label "Clear unpinned"
sleep 0.3
if [ "$(count_log '^VKBD clipboard cleared_unpinned=')" = "0" ]; then pass "D first Clear unpinned click only asks for confirmation"; else fail "D first Clear unpinned click deleted items without confirmation"; fi
click_label "clip نص"
sleep 0.6
click_label "Clear unpinned"
sleep 0.3
if [ "$(count_log '^VKBD clipboard cleared_unpinned=')" = "0" ]; then pass "D another key click cancels a pending Clear unpinned confirmation"; else fail "D stale Clear unpinned confirmation still deleted items"; fi
click_label "Clear unpinned"
if wait_log '^VKBD clipboard cleared_unpinned=4 entries=0'; then pass "D second Clear unpinned click (after a fresh confirmation) deleted all unpinned items"; else fail "D clear did not remove unpinned items: $(grep '^VKBD clipboard cleared' "$RT/kibo.log" | tail -1)"; fi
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
if wait_log '^VKBD settings open'; then pass "D settings opens a separate window"; else fail "D settings window did not open: $(cat "$RT/settings.out")"; fi
"$KIBO" settings --close > "$RT/settings_close.out" 2>&1
if wait_log '^VKBD settings closed'; then pass "D settings window closes"; else fail "D settings window did not close"; fi
swaymsg -q '[title="FieldWindow"] focus' 2>/dev/null
sleep 0.3
"$KIBO" set theme light >/dev/null 2>&1
"$KIBO" set font_size 22 >/dev/null 2>&1
"$KIBO" set opacity 80 >/dev/null 2>&1
"$KIBO" set always_on_top off >/dev/null 2>&1
"$KIBO" set long_press off >/dev/null 2>&1
"$KIBO" set long_press_delay 300 >/dev/null 2>&1
wait_log '^VKBD settings changed key="long_press_delay" value="300"' || fail "D long_press_delay setting not logged"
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
wait_log '^VKBD settings changed key="learning" value="off"' || fail "D learning setting not logged"
LEARN_SAVED=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["keyboard"]["learning"])' "$RT/config/kibo/config.json" 2>/dev/null)
[ "$LEARN_SAVED" = "False" ] && pass "D learning=false is saved in config.json" || fail "D learning setting not saved: $LEARN_SAVED"
"$KIBO" set learning on >/dev/null 2>&1
"$KIBO" set font_size 99 >/dev/null 2>&1
if wait_log '^VKBD settings error key="font_size"'; then pass "D an invalid setting value is rejected with an error"; else fail "D invalid value had no error"; fi
FS_SAVED=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["keyboard"]["font_size"])' "$RT/config/kibo/config.json")
[ "$FS_SAVED" = "22" ] && pass "D rejected value leaves the saved setting unchanged (font_size=22)" || fail "D config changed after invalid value: $FS_SAVED"
"$KIBO" set number_row on >/dev/null 2>&1
for _ in $(seq 1 60); do [ "$(geom key 0 0 2>/dev/null | cut -d'|' -f1)" = "1" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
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
N=$(count_log '^VKBD keys_begin')
sync_origin
if geom find "7" > /dev/null 2>&1; then fail "D number row still present after disabling"; else pass "D disabling the number row removes the digit keys"; fi
# KBoard port K0: key_height option changes the keyboard height.
H0=$(geom meta | cut -d'|' -f5)
"$KIBO" set key_height 60 >/dev/null 2>&1
wait_log '^VKBD settings changed key="key_height" value="60"' || fail "D key_height setting not logged"
H1=0
for _ in $(seq 1 60); do H1=$(geom meta 2>/dev/null | cut -d'|' -f5); [ "${H1:-0}" -gt "$H0" ] && break; sleep 0.1; done
if [ "${H1:-0}" -gt "$H0" ]; then pass "D key_height raises the keyboard height ($H0 -> $H1)"; else fail "D key_height height: $H0 -> $H1"; fi
"$KIBO" set key_height 44 >/dev/null 2>&1
wait_log '^VKBD settings changed key="key_height" value="44"' || fail "D key_height restore not logged"
for _ in $(seq 1 60); do H2=$(geom meta 2>/dev/null | cut -d'|' -f5); [ "${H2:-0}" = "$H0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin'); sync_origin
"$KIBO" set side_margin 30 >/dev/null 2>&1
"$KIBO" set bottom_margin 40 >/dev/null 2>&1
wait_log '^VKBD settings changed key="bottom_margin" value="40"' || fail "D bottom margin setting not logged"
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
wait_log '^VKBD settings changed key="opacity" value="90"' || fail "D opacity 90 not logged"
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
wait_log '^VKBD settings changed key="long_press_delay" value="400"' || fail "D restoring the settings did not log"
sync_origin

echo "--- D: completion plan Phase 2: modifiers, Fn keys, long-press bubble, repeat ---"
TEXT_P2=$(field_get text)
LEN_P2=$(field_len)
if grep -q 'VKBD key_geom .*label="q".*hint="1"' "$RT/kibo.log"; then pass "D alternate hint marks the first alternate on q"; else fail "D alternate hint missing on q"; fi
# Fn page: F1 to F12
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "function" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(geom page)" = "function" ] && pass "D Fn button opens the function page (page=function)" || fail "D Fn page: $(geom page)"
if geom find "F1" > /dev/null && geom find "F12" > /dev/null; then pass "D function page has F1 to F12"; else fail "D F1/F12 missing on function page"; fi
C=$(count_log '^VKBD key control=f1 injected=true'); click_label "F1"
wait_count '^VKBD key control=f1 injected=true' "$C" && pass "D F1 sends a function key event" || fail "D F1 not logged"
C=$(count_log '^VKBD key control=f12 injected=true'); click_label "F12"
wait_count '^VKBD key control=f12 injected=true' "$C" && pass "D F12 sends a function key event" || fail "D F12 not logged"
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(field_len)" = "$LEN_P2" ] || fail "D function keys changed the field"
C=$(count_log '^VKBD key control=escape injected=true'); click_label "Esc"
wait_count '^VKBD key control=escape injected=true' "$C" && pass "D Esc sends the escape key" || fail "D Esc not logged"
if geom find "Alt" > /dev/null && geom find "Super" > /dev/null && geom find "Ctrl" > /dev/null; then pass "D modifier row has Ctrl, Alt and Super keys"; else fail "D modifier keys missing from the letters page"; fi
# Ctrl one-shot chord
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" && pass "D Ctrl latches one-shot" || fail "D Ctrl one-shot not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "D one-shot Ctrl + c sends a Ctrl+C chord" || fail "D Ctrl+C chord not logged: $(grep '^VKBD key' "$RT/kibo.log" | tail -2)"
sleep 0.3
[ "$(field_len)" = "$LEN_P2" ] && pass "D the chord did not type text into the field" || fail "D chord changed field len $(field_len)"
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_P2 + 1))" ] && pass "D the one-shot Ctrl was consumed (next c typed text)" || fail "D next c did not type: len=$(field_len)"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
# Double press locks Ctrl
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" || fail "D Ctrl press for lock not logged"
C=$(count_log '^VKBD key modifier name=ctrl state=locked'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=locked' "$C" && pass "D double press locks Ctrl" || fail "D Ctrl lock not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "D locked Ctrl sends Ctrl+C" || fail "D locked Ctrl chord not logged"
C=$(count_log '^VKBD key modifier name=ctrl state=off'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=off' "$C" && pass "D a third press turns Ctrl off" || fail "D Ctrl off not logged"
# Shift + Left chord
N=$(wait_keys "$N") || fail "D no geometry block after Ctrl off"
sync_origin
C=$(count_log '^VKBD key shift latched=1'); click_label "⇧"
wait_count '^VKBD key shift latched=1' "$C" || fail "D Shift latch not logged"
C=$(count_log '^VKBD key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^VKBD key chord mods=shift key=left injected=true' "$C" && pass "D Shift + Left arrow sends a Shift+Left chord" || fail "D Shift+Left not logged"
N=$(wait_keys "$N") || fail "D no geometry block after Shift+Left chord"
sync_origin
# Put the caret at the end again: Shift+Left selected the last character.
C=$(count_log '^VKBD key control=end injected=true'); click_label "End"
wait_count '^VKBD key control=end injected=true' "$C" || fail "D End before Caps Lock not logged"
sleep 0.2
# Double Shift within 400 ms = Caps Lock (KBoard port K0)
C=$(count_log '^VKBD key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^VKBD key shift locked=1' "$C" && pass "D double Shift within 400 ms locks Caps Lock" || fail "D Caps Lock lock not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "1" ] && geom find "H" > /dev/null 2>&1 && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(meta_shift)" = "1" ] && geom find "H" > /dev/null 2>&1 && pass "D Caps Lock keeps the shifted labels (H key shown)" || fail "D Caps Lock meta: $(geom meta)"
click_label "H"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
sleep 0.2
[ "$(meta_shift)" = "1" ] && [ "$(field_len)" = "$((LEN_P2 + 1))" ] && pass "D Caps Lock stays on and typed uppercase H" || fail "D Caps Lock dropped: $(geom meta) len=$(field_len) active=$(field_get active) cycles=$(field_get focus_cycles) tail=$(field_get text | tail -c 6)"
C=$(count_log '^VKBD key shift locked=0'); click_label "⇧"
wait_count '^VKBD key shift locked=0' "$C" && pass "D pressing Shift again clears Caps Lock" || fail "D Caps Lock clear not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(meta_shift)" = "0" ] && pass "D Shift labels return after clearing Caps Lock" || fail "D Shift meta after clear: $(geom meta)"
# A late second Shift tap (after 400 ms) cancels Shift instead of locking Caps Lock.
C=$(count_log '^VKBD key shift locked=1'); click_label "⇧"; sleep 0.55; click_label "⇧"
sleep 0.4
N=$(wait_keys "$N") || fail "D no geometry block after a late second Shift tap"
sync_origin
if [ "$(meta_shift)" = "0" ] && [ "$(count_log '^VKBD key shift locked=1')" = "$C" ]; then pass "D a late second Shift tap cancels Shift (no Caps Lock)"; else fail "D late Shift tap: meta=$(geom meta) locked=$(count_log '^VKBD key shift locked=1') base=$C"; fi
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
# Long-press bubble on '.'
sync_origin
DOT=$(geom find ".") || fail "D dot key missing"
DX=$(echo "$DOT" | cut -d'|' -f3); DY=$(echo "$DOT" | cut -d'|' -f4)
"$INJECT" pointer-hold --x $((OX + DX)) --y $((OY + DY)) --ms 700 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "D pointer-hold failed: $(tail -1 "$RT/click.err")"
BUB=0
for _ in $(seq 1 40); do grep -qF 'VKBD bubble options=3 anchored=key' "$RT/kibo.log" && { BUB=1; break; }; sleep 0.1; done
[ "$BUB" = "1" ] && pass "D long-press on '.' opens the alternate bubble (, ? !)" || fail "D no bubble log: $(grep '^VKBD bubble' "$RT/kibo.log" | tail -1)"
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
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" || fail "D Ctrl latch before hide not logged"
C=$(count_log '^VKBD key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^VKBD key shift locked=1' "$C" || fail "D Caps Lock before hide not logged"
"$KIBO" hide > "$RT/hide-p2.out" 2>&1
sleep 0.4
"$KIBO" show > "$RT/show-p2.out" 2>&1
sleep 0.6
N=$(wait_keys "$N") || fail "D no geometry block after hide/show (Phase 2)"
sync_origin
[ "$(meta_shift)" = "0" ] && pass "D hide clears Caps Lock and Shift (meta_shift=0)" || fail "D Caps Lock survived hide: $(geom meta)"
CH0=$(count_log '^VKBD key chord')
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_R + 1))" ] && break; sleep 0.1; done
sleep 0.2
CH1=$(count_log '^VKBD key chord')
if [ "$(field_len)" = "$((LEN_R + 1))" ] && [ "$CH0" = "$CH1" ]; then pass "D hide clears a latched Ctrl (next c typed text, no chord)"; else fail "D Ctrl survived hide: len=$(field_len) chords $CH0->$CH1"; fi
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_R" ] && break; sleep 0.1; done

echo "--- D: completion plan Phase 3: text-editing panel ---"
sync_origin
LEN_P3=$(field_len)
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "edit" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(geom page)" = "edit" ] && pass "D edit button opens the text-editing panel (page=edit)" || fail "D edit page: $(geom page)"
MISS=0
for L in "⇤" "←" "→" "⇥" "Home" "End" "Select" "All" "Copy" "Cut" "Paste" "Undo" "Redo" "⌫" "⌦" "↑" "↓" "Term"; do
  geom find "$L" > /dev/null 2>&1 || { MISS=$((MISS + 1)); echo "missing edit key: $L"; }
done
[ "$MISS" = "0" ] && pass "D edit panel shows arrows, word jumps, select, all, copy, cut, paste, undo, redo, Home/End, Backspace/Delete, up/down and terminal" || fail "D edit panel is missing $MISS keys"
C=$(count_log '^VKBD key chord mods=ctrl key=a injected=true'); click_label "All"
wait_count '^VKBD key chord mods=ctrl key=a injected=true' "$C" && pass "D select all sends Ctrl+A" || fail "D Ctrl+A not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=left injected=true'); click_label "⇤"
wait_count '^VKBD key chord mods=ctrl key=left injected=true' "$C" && pass "D word-left sends Ctrl+Left" || fail "D Ctrl+Left not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=right injected=true'); click_label "⇥"
wait_count '^VKBD key chord mods=ctrl key=right injected=true' "$C" && pass "D word-right sends Ctrl+Right" || fail "D Ctrl+Right not logged"
C=$(count_log '^VKBD edit select=1'); click_label "Select"
wait_count '^VKBD edit select=1' "$C" && pass "D Select turns selection mode on" || fail "D select mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "1|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(geom edit)" = "1|0" ] || fail "D geometry did not show selection mode: $(geom edit)"
C=$(count_log '^VKBD key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^VKBD key chord mods=shift key=left injected=true' "$C" && pass "D selection mode turns Left into Shift+Left" || fail "D Shift+Left in select mode not logged"
C=$(count_log '^VKBD edit select=0'); click_label "Select"
wait_count '^VKBD edit select=0' "$C" && pass "D Select again turns selection mode off" || fail "D select mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
C=$(count_log '^VKBD key control=left injected=true'); click_label "←"
wait_count '^VKBD key control=left injected=true' "$C" && pass "D plain mode turns Left back into a plain arrow key" || fail "D plain Left not logged"
C=$(count_log '^VKBD edit terminal=1'); click_label "Term"
wait_count '^VKBD edit terminal=1' "$C" && pass "D Term turns terminal mode on" || fail "D terminal mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|1" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
C=$(count_log '^VKBD key chord mods=ctrl+shift key=c injected=true'); click_label "Copy"
wait_count '^VKBD key chord mods=ctrl+shift key=c injected=true' "$C" && pass "D terminal mode Copy sends Ctrl+Shift+C" || fail "D terminal Copy not logged"
C=$(count_log '^VKBD key chord mods=ctrl+shift key=x injected=true'); click_label "Cut"
wait_count '^VKBD key chord mods=ctrl+shift key=x injected=true' "$C" && pass "D terminal mode Cut sends Ctrl+Shift+X" || fail "D terminal Cut not logged"
printf 'Z' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy Z failed"
C=$(count_log '^VKBD clipboard text chars=1 '); wait_count '^VKBD clipboard text chars=1 ' "$C" || fail "D clipboard Z not seen by Kibo"
click_label "End"
LEN_T=$(field_len)
C=$(count_log '^VKBD key chord mods=ctrl+shift key=v injected=true'); click_label "Paste"
wait_count '^VKBD key chord mods=ctrl+shift key=v injected=true' "$C" && pass "D terminal mode Paste sends Ctrl+Shift+V" || fail "D terminal Paste not logged"
sleep 0.3
# A plain GTK Entry does not bind Ctrl+Shift+V (terminal emulators do); the chord log is the check.
[ "$(field_len)" = "$LEN_T" ] && pass "D terminal paste chord sent without typing into a non-terminal field" || fail "D terminal paste changed field: len=$(field_len) base=$LEN_T"
C=$(count_log '^VKBD edit terminal=0'); click_label "Term"
wait_count '^VKBD edit terminal=0' "$C" && pass "D Term again turns terminal mode off" || fail "D terminal mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
LEN_B=$(field_len)
printf 'x١٢٣' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy digits failed"
C=$(count_log '^VKBD clipboard text chars=4 '); wait_count '^VKBD clipboard text chars=4 ' "$C" || fail "D clipboard digits text not seen by Kibo"
click_label "End"
C=$(count_log '^VKBD edit paste mods=ctrl digits_converted=1 chars=4'); click_label "Paste"
wait_count '^VKBD edit paste mods=ctrl digits_converted=1 chars=4' "$C" && pass "D Paste logs digits_converted=1 for clipboard digits" || fail "D digits paste log missing: $(grep '^VKBD edit paste' "$RT/kibo.log" | tail -2)"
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
C=$(count_log '^VKBD clipboard text chars=2 '); wait_count '^VKBD clipboard text chars=2 ' "$C" || fail "D clipboard ok not seen by Kibo"
click_label "End"
C=$(count_log '^VKBD edit paste mods=ctrl digits_converted=0 chars=2'); click_label "Paste"
wait_count '^VKBD edit paste mods=ctrl digits_converted=0 chars=2' "$C" && pass "D Paste logs digits_converted=0 for clean clipboard text" || fail "D clean paste log missing"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B + 2))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B + 2))" ] && pass "D plain Paste inserted the clipboard text via Ctrl+V" || fail "D clean paste len=$(field_len) base=$LEN_B"
for _ in $(seq 1 4); do [ "$(field_len)" -le "$LEN_B" ] && break; click_label "⌫"; sleep 0.1; done
for _ in $(seq 1 30); do [ "$(field_len)" = "$LEN_B" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_B" ] && pass "D two edit Backspaces removed the pasted text" || fail "D cleanup backspaces len=$(field_len) base=$LEN_B"
# One more Backspace at the end of the line must delete the last character.
C=$(count_log '^VKBD key control=backspace injected=true'); click_label "⌫"
wait_count '^VKBD key control=backspace injected=true' "$C" && pass "D Backspace sends the Backspace key" || fail "D edit Backspace not logged"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B - 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B - 1))" ] && pass "D edit Backspace removed one character at the end of the line" || fail "D edit Backspace len=$(field_len) base=$((LEN_B - 1))"
LEN_E=$((LEN_B - 1))
C=$(count_log '^VKBD key control=end injected=true'); click_label "End"
wait_count '^VKBD key control=end injected=true' "$C" && pass "D End sends the End key" || fail "D End not logged"
sleep 0.2
C=$(count_log '^VKBD key control=delete injected=true'); click_label "⌦"
wait_count '^VKBD key control=delete injected=true' "$C" && pass "D Delete sends the Delete key" || fail "D Delete not logged"
sleep 0.3
[ "$(field_len)" = "$LEN_E" ] && pass "D Delete at the end of the line removed nothing" || fail "D Delete changed field: len=$(field_len)"
C=$(count_log '^VKBD key control=home injected=true'); click_label "Home"
wait_count '^VKBD key control=home injected=true' "$C" && pass "D Home sends the Home key" || fail "D Home not logged"
C=$(count_log '^VKBD key control=up injected=true'); click_label "↑"
wait_count '^VKBD key control=up injected=true' "$C" && pass "D Up sends the Up arrow" || fail "D Up not logged"
C=$(count_log '^VKBD key control=down injected=true'); click_label "↓"
wait_count '^VKBD key control=down injected=true' "$C" && pass "D Down sends the Down arrow" || fail "D Down not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "Copy"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "D Copy sends Ctrl+C" || fail "D Copy not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=x injected=true'); click_label "Cut"
wait_count '^VKBD key chord mods=ctrl key=x injected=true' "$C" && pass "D Cut sends Ctrl+X" || fail "D Cut not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=z injected=true'); click_label "Undo"
wait_count '^VKBD key chord mods=ctrl key=z injected=true' "$C" && pass "D Undo sends Ctrl+Z" || fail "D Undo not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=y injected=true'); click_label "Redo"
wait_count '^VKBD key chord mods=ctrl key=y injected=true' "$C" && pass "D Redo sends Ctrl+Y" || fail "D Redo not logged"
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
sync_origin
[ "$(geom page)" = "letters" ] && pass "D edit button again returns to the letter rows" || fail "D page after leaving edit: $(geom page)"
[ "$(geom edit)" = "0|0" ] && pass "D leaving the edit panel resets selection and terminal modes" || fail "D edit modes after leaving: $(geom edit)"

echo "--- D: completion plan Phase 4: persistent clipboard store ---"
"$KIBO" clipboard add "pin ٤" > "$RT/clip_add.out" 2>&1 || fail "D clipboard add failed: $(cat "$RT/clip_add.out")"
CL_OUT=$("$KIBO" clipboard list 2>&1)
if echo "$CL_OUT" | grep -q '\[pin\] pin 4'; then pass "D clipboard CLI shows the manual pinned item with Latin digits"; else fail "D clipboard list unexpected: $CL_OUT"; fi
"$KIBO" clipboard pause on > /dev/null 2>&1 || fail "D clipboard pause on failed"
C=$(count_log '^VKBD clipboard ignored=')
printf 'while paused' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy paused failed"
wait_count '^VKBD clipboard ignored=' "$C" && pass "D paused clipboard watcher ignores a new copy" || fail "D pause not applied: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
"$KIBO" clipboard pause off > /dev/null 2>&1 || fail "D clipboard pause off failed"
C=$(count_log '^VKBD clipboard text chars=4 ')
printf 'back' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy back failed"
wait_count '^VKBD clipboard text chars=4 ' "$C" || fail "D clipboard did not resume after pause off"
"$KIBO" clipboard clear-unpinned > "$RT/clip_clear.out" 2>&1 || fail "D clipboard clear-unpinned failed"
CL_OUT=$("$KIBO" clipboard list 2>&1)
if echo "$CL_OUT" | grep -q '\[pin\] pin 4' && ! echo "$CL_OUT" | grep -q 'back'; then pass "D clear-unpinned removed copied items and kept the pinned item"; else fail "D clear-unpinned result: $CL_OUT"; fi
"$KIBO" clipboard export "$RT/clip_export.json" > /dev/null 2>&1 || fail "D clipboard export failed"
"$KIBO" clipboard import "$RT/clip_export.json" > /dev/null 2>&1 || fail "D clipboard import failed"
if [ -f "$RT/data/kibo/clipboard.json" ] && grep -q '"pinned": true' "$RT/clip_export.json"; then pass "D clipboard export wrote a JSON store with the pinned flag"; else fail "D clipboard export content unexpected"; fi
"$KIBO" clipboard expiry 30 > "$RT/clip_expiry.out" 2>&1 || fail "D clipboard expiry failed: $(cat "$RT/clip_expiry.out")"
if grep -q 'VKBD clipboard expiry_days=30 expired=0' "$RT/clip_expiry.out" && "$KIBO" clipboard list | grep -q '(expiry 30 days)'; then pass "D clipboard expiry option saved (30 days) and shown by list"; else fail "D clipboard expiry not saved: $(cat "$RT/clip_expiry.out")"; fi
OUT=$("$KIBO" clipboard persist on 2>&1)
if echo "$OUT" | grep -q 'persist_unpinned=1'; then pass "D clipboard persist on is saved by the CLI"; else fail "D clipboard persist on: $OUT"; fi
C=$(count_log '^VKBD clipboard text chars=9 ')
printf 'persistme' | wl-copy 2>>"$RT/wl-copy.err" || fail "D wl-copy persist test failed"
wait_count '^VKBD clipboard text chars=9 ' "$C" || fail "D clipboard persist copy not seen"
sleep 0.3
if "$KIBO" clipboard list | grep -q 'persistme'; then pass "D persist on keeps copied unpinned items on disk"; else fail "D persist on did not save: $("$KIBO" clipboard list)"; fi
"$KIBO" clipboard persist off > /dev/null 2>&1 || fail "D clipboard persist off failed"
if ! "$KIBO" clipboard list | grep -q 'persistme'; then pass "D persist off removes unpinned items from disk again"; else fail "D persist off kept unpinned on disk"; fi
"$KIBO" clipboard-window > "$RT/clip_win.out" 2>&1 || fail "D clipboard-window open failed: $(cat "$RT/clip_win.out")"
if wait_log '^VKBD clipboard window open entries='; then pass "D clipboard manager window opens as a separate focusable window"; else fail "D clipboard manager window did not open: $(cat "$RT/clip_win.out")"; fi
"$KIBO" clipboard-window --close > "$RT/clip_win_close.out" 2>&1 || fail "D clipboard-window close failed"
if wait_log '^VKBD clipboard window closed'; then pass "D clipboard manager window closes"; else fail "D clipboard manager window did not close"; fi


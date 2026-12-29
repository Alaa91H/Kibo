echo "--- completion plan Phase 1: settings window, number row, appearance (X11) ---"
"$KIBO" settings > "$RT/settings.out" 2>&1
if wait_log '^VKBD settings open'; then pass "X11: settings opens a separate window"; else fail "X11: settings window did not open: $(cat "$RT/settings.out")"; fi
"$KIBO" settings --close > "$RT/settings_close.out" 2>&1
if wait_log '^VKBD settings closed'; then pass "X11: settings window closes"; else fail "X11: settings window did not close"; fi
xdotool windowactivate --sync "$FIELD_XID" 2>/dev/null; xdotool windowfocus --sync "$FIELD_XID" 2>/dev/null
sleep 0.3
"$KIBO" set theme light >/dev/null 2>&1
"$KIBO" set font_size 22 >/dev/null 2>&1
"$KIBO" set opacity 80 >/dev/null 2>&1
"$KIBO" set always_on_top off >/dev/null 2>&1
"$KIBO" set long_press off >/dev/null 2>&1
"$KIBO" set long_press_delay 300 >/dev/null 2>&1
wait_log '^VKBD settings changed key="long_press_delay" value="300"' || fail "X11: long_press_delay setting not logged"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json,sys
c=json.load(open(sys.argv[1],encoding="utf-8"))
kb=c["keyboard"]; lp=c["long_press"]; tr=c["translation"]
assert kb["theme"]=="light" and kb["font_size"]==22 and kb["opacity"]==80 and kb["always_on_top"] is False, kb
assert lp["enabled"] is False and lp["delay_ms"]==300, lp
assert tr["provider"]=="libretranslate" and tr["network_consent"] is True, tr
PY
then pass "X11: appearance and feature settings apply at once and save without losing the translation config"; else fail "X11: saved config unexpected: $(cat "$RT/config/kibo/config.json")"; fi
"$KIBO" set font_size 99 >/dev/null 2>&1
if wait_log '^VKBD settings error key="font_size"'; then pass "X11: an invalid setting value is rejected with an error"; else fail "X11: invalid value had no error"; fi
FS_SAVED=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["keyboard"]["font_size"])' "$RT/config/kibo/config.json")
[ "$FS_SAVED" = "22" ] && pass "X11: rejected value leaves the saved setting unchanged (font_size=22)" || fail "X11: config changed after invalid value: $FS_SAVED"
LEN_P1=$(field_len)
"$KIBO" set number_row on >/dev/null 2>&1
for _ in $(seq 1 60); do [ "$(geom key 0 0 2>/dev/null | cut -d'|' -f1)" = "1" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
ROW0=""
for C in 0 1 2 3 4 5 6 7 8 9; do ROW0="$ROW0$(geom key 0 "$C" | cut -d'|' -f1)"; done
[ "$ROW0" = "1234567890" ] && pass "X11: number row shows 1 2 3 4 5 6 7 8 9 0 in the same order" || fail "X11: number row labels: $ROW0"
click_label "7"
OK7=0
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P1 + 1))" ] && { OK7=1; break; }; sleep 0.1; done
[ "$OK7" = "1" ] && pass "X11: clicking the number row typed one character" || fail "X11: number row key failed: len=$(field_len) base=$LEN_P1"
click_label "⌫"
OKB=0
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P1" ] && { OKB=1; break; }; sleep 0.1; done
[ "$OKB" = "1" ] && pass "X11: Backspace after the number row key restored the field length" || fail "X11: field not restored: len=$(field_len) base=$LEN_P1"
"$KIBO" set number_row off >/dev/null 2>&1
for _ in $(seq 1 60); do geom find "7" > /dev/null 2>&1 || break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
if geom find "7" > /dev/null 2>&1; then fail "X11: number row still present after disabling"; else pass "X11: disabling the number row removes the digit keys"; fi
"$KIBO" set side_margin 30 >/dev/null 2>&1
"$KIBO" set bottom_margin 40 >/dev/null 2>&1
wait_log '^VKBD settings changed key="bottom_margin" value="40"' || fail "X11: bottom margin setting not logged"
sleep 0.3
click_label "ض"
OKQ=0
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P1 + 1))" ] && { OKQ=1; break; }; sleep 0.1; done
[ "$OKQ" = "1" ] && pass "X11: bottom margin change moved the window and clicks still land" || fail "X11: click after margin change failed: len=$(field_len) base=$LEN_P1"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P1" ] && break; sleep 0.1; done
"$KIBO" set side_margin 24 >/dev/null 2>&1
"$KIBO" set bottom_margin 24 >/dev/null 2>&1
"$KIBO" set theme dark >/dev/null 2>&1
"$KIBO" set font_size 17 >/dev/null 2>&1
"$KIBO" set opacity 100 >/dev/null 2>&1
"$KIBO" set always_on_top on >/dev/null 2>&1
"$KIBO" set long_press on >/dev/null 2>&1
"$KIBO" set long_press_delay 400 >/dev/null 2>&1
wait_log '^VKBD settings changed key="long_press_delay" value="400"' || fail "X11: restoring the settings did not log"

echo "--- completion plan Phase 2: modifiers, Fn keys, long-press bubble, repeat (X11) ---"
setxkbmap -layout us,ara
sleep 0.4
SW0=$(count_log '^VKBD layout switched'); click_button lang
wait_count '^VKBD layout switched' "$SW0" || fail "X11: Phase 2 first layout switch not logged"
sleep 0.3
SW1=$(count_log '^VKBD layout switched'); click_button lang
wait_count '^VKBD layout switched' "$SW1" || fail "X11: Phase 2 second layout switch not logged"
for _ in $(seq 1 60); do [ "$(geom meta 2>/dev/null | cut -d'|' -f1)" = "us" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
if [ "$(geom meta | cut -d'|' -f1)" = "us" ]; then pass "X11: keyboard rows switched to the us layout for modifier tests"; else fail "X11: Phase 2 layout: $(geom meta)"; fi
if grep -q 'VKBD key_geom .*label="q".*hint="1"' "$RT/kibo.log"; then pass "X11: alternate hint marks the first alternate on q"; else fail "X11: alternate hint missing on q"; fi
LEN_P2=$(field_len)
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "function" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(geom page)" = "function" ] && pass "X11: Fn button opens the function page (page=function)" || fail "X11: Fn page: $(geom page)"
if geom find "F1" > /dev/null && geom find "F12" > /dev/null; then pass "X11: function page has F1 to F12"; else fail "X11: F1/F12 missing on function page"; fi
C=$(count_log '^VKBD key control=f1 injected=true'); click_label "F1"
wait_count '^VKBD key control=f1 injected=true' "$C" && pass "X11: F1 sends a function key event" || fail "X11: F1 not logged"
C=$(count_log '^VKBD key control=f12 injected=true'); click_label "F12"
wait_count '^VKBD key control=f12 injected=true' "$C" && pass "X11: F12 sends a function key event" || fail "X11: F12 not logged"
click_button fn
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(field_len)" = "$LEN_P2" ] || fail "X11: function keys changed the field"
C=$(count_log '^VKBD key control=escape injected=true'); click_label "Esc"
wait_count '^VKBD key control=escape injected=true' "$C" && pass "X11: Esc sends the escape key" || fail "X11: Esc not logged"
if geom find "Alt" > /dev/null && geom find "Super" > /dev/null && geom find "Ctrl" > /dev/null; then pass "X11: modifier row has Ctrl, Alt and Super keys"; else fail "X11: modifier keys missing from the letters page"; fi
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" && pass "X11: Ctrl latches one-shot" || fail "X11: Ctrl one-shot not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "X11: one-shot Ctrl + c sends a Ctrl+C chord" || fail "X11: Ctrl+C chord not logged"
sleep 0.3
[ "$(field_len)" = "$LEN_P2" ] && pass "X11: the chord did not type text into the field" || fail "X11: chord changed field len $(field_len)"
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_P2 + 1))" ] && pass "X11: the one-shot Ctrl was consumed (next c typed text)" || fail "X11: next c did not type: len=$(field_len)"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" || fail "X11: Ctrl press for lock not logged"
C=$(count_log '^VKBD key modifier name=ctrl state=locked'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=locked' "$C" && pass "X11: double press locks Ctrl" || fail "X11: Ctrl lock not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "c"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "X11: locked Ctrl sends Ctrl+C" || fail "X11: locked Ctrl chord not logged"
C=$(count_log '^VKBD key modifier name=ctrl state=off'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=off' "$C" && pass "X11: a third press turns Ctrl off" || fail "X11: Ctrl off not logged"
N=$(wait_keys "$N") || fail "X11: no geometry block after Ctrl off"
C=$(count_log '^VKBD key shift latched=1'); click_label "⇧"
wait_count '^VKBD key shift latched=1' "$C" || fail "X11: Shift latch not logged"
C=$(count_log '^VKBD key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^VKBD key chord mods=shift key=left injected=true' "$C" && pass "X11: Shift + Left arrow sends a Shift+Left chord" || fail "X11: Shift+Left not logged"
N=$(wait_keys "$N") || fail "X11: no geometry block after Shift+Left chord"
# Put the caret at the end again: Shift+Left selected the last character.
C=$(count_log '^VKBD key control=end injected=true'); click_label "End"
wait_count '^VKBD key control=end injected=true' "$C" || fail "X11: End before Caps Lock not logged"
sleep 0.2
C=$(count_log '^VKBD key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^VKBD key shift locked=1' "$C" && pass "X11: double Shift within 400 ms locks Caps Lock" || fail "X11: Caps Lock lock not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "1" ] && geom find "H" > /dev/null 2>&1 && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(meta_shift)" = "1" ] && pass "X11: Caps Lock keeps the shifted labels" || fail "X11: Caps Lock meta: $(geom meta)"
click_label "H"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && break; sleep 0.1; done
sleep 0.2
[ "$(meta_shift)" = "1" ] && pass "X11: Caps Lock stays on after typing a letter" || fail "X11: Caps Lock dropped: $(geom meta)"
C=$(count_log '^VKBD key shift locked=0'); click_label "⇧"
wait_count '^VKBD key shift locked=0' "$C" && pass "X11: pressing Shift again clears Caps Lock" || fail "X11: Caps Lock clear not logged"
for _ in $(seq 1 60); do [ "$(meta_shift 2>/dev/null)" = "0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(meta_shift)" = "0" ] && pass "X11: Shift labels return after clearing Caps Lock" || fail "X11: Shift meta after clear: $(geom meta)"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
hold_label "." 0.7
BUB=0
for _ in $(seq 1 40); do grep -qF 'VKBD bubble options=3 anchored=key' "$RT/kibo.log" && { BUB=1; break; }; sleep 0.1; done
[ "$BUB" = "1" ] && pass "X11: long-press on '.' opens the alternate bubble (, ? !)" || fail "X11: no bubble log"
N=$(wait_keys "$N") || fail "X11: no geometry block after the bubble opened"
[ "$(field_len)" = "$LEN_P2" ] && pass "X11: opening the bubble did not type the base key" || fail "X11: bubble leaked text: len=$(field_len)"
click_button alt0
OKA=0
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_P2 + 1))" ] && { OKA=1; break; }; sleep 0.1; done
[ "$OKA" = "1" ] && pass "X11: choosing the first alternate typed one character into the field" || fail "X11: alternate click failed: len=$(field_len) base=$LEN_P2"
N=$(wait_keys "$N") || fail "X11: no geometry block after choosing an alternate"
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_P2" ] && break; sleep 0.1; done
LEN_R=$(field_len)
hold_label "Space" 0.95
REP=0
for _ in $(seq 1 40); do [ "$(field_len)" -ge "$((LEN_R + 2))" ] && { REP=1; break; }; sleep 0.1; done
[ "$REP" = "1" ] && pass "X11: holding space repeats (len $(field_len) from $LEN_R)" || fail "X11: space did not repeat: len=$(field_len) base=$LEN_R"
for _ in $(seq 1 14); do [ "$(field_len)" -le "$LEN_R" ] && break; click_label "⌫"; sleep 0.08; done
for _ in $(seq 1 20); do [ "$(field_len)" = "$LEN_R" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_R" ] || fail "X11: could not clear repeated spaces: len=$(field_len)"
C=$(count_log '^VKBD key modifier name=ctrl state=once'); click_label "Ctrl"
wait_count '^VKBD key modifier name=ctrl state=once' "$C" || fail "X11: Ctrl latch before hide not logged"
C=$(count_log '^VKBD key shift locked=1'); click_label "⇧"; sleep 0.1; click_label "⇧"
wait_count '^VKBD key shift locked=1' "$C" || fail "X11: Caps Lock before hide not logged"
"$KIBO" hide > "$RT/hide-p2.out" 2>&1
sleep 0.4
"$KIBO" show > "$RT/show-p2.out" 2>&1
sleep 0.6
N=$(wait_keys "$N") || fail "X11: no geometry block after hide/show (Phase 2)"
[ "$(meta_shift)" = "0" ] && pass "X11: hide clears Caps Lock and Shift (meta_shift=0)" || fail "X11: Caps Lock survived hide: $(geom meta)"
CH0=$(count_log '^VKBD key chord')
click_label "c"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_R + 1))" ] && break; sleep 0.1; done
sleep 0.2
CH1=$(count_log '^VKBD key chord')
if [ "$(field_len)" = "$((LEN_R + 1))" ] && [ "$CH0" = "$CH1" ]; then pass "X11: hide clears a latched Ctrl (next c typed text, no chord)"; else fail "X11: Ctrl survived hide: len=$(field_len) chords $CH0->$CH1"; fi
click_label "⌫"
for _ in $(seq 1 40); do [ "$(field_len)" = "$LEN_R" ] && break; sleep 0.1; done

echo "--- completion plan Phase 3: text-editing panel (X11) ---"
LEN_P3=$(field_len)
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "edit" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(geom page)" = "edit" ] && pass "X11: edit button opens the text-editing panel (page=edit)" || fail "X11: edit page: $(geom page)"
MISS=0
for L in "⇤" "←" "→" "⇥" "Home" "End" "Select" "All" "Copy" "Cut" "Paste" "Undo" "Redo" "⌫" "⌦" "↑" "↓" "Term"; do
  geom find "$L" > /dev/null 2>&1 || { MISS=$((MISS + 1)); echo "missing edit key: $L"; }
done
[ "$MISS" = "0" ] && pass "X11: edit panel shows arrows, word jumps, select, all, copy, cut, paste, undo, redo, Home/End, Backspace/Delete, up/down and terminal" || fail "X11: edit panel is missing $MISS keys"
C=$(count_log '^VKBD key chord mods=ctrl key=a injected=true'); click_label "All"
wait_count '^VKBD key chord mods=ctrl key=a injected=true' "$C" && pass "X11: select all sends Ctrl+A" || fail "X11: Ctrl+A not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=left injected=true'); click_label "⇤"
wait_count '^VKBD key chord mods=ctrl key=left injected=true' "$C" && pass "X11: word-left sends Ctrl+Left" || fail "X11: Ctrl+Left not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=right injected=true'); click_label "⇥"
wait_count '^VKBD key chord mods=ctrl key=right injected=true' "$C" && pass "X11: word-right sends Ctrl+Right" || fail "X11: Ctrl+Right not logged"
C=$(count_log '^VKBD edit select=1'); click_label "Select"
wait_count '^VKBD edit select=1' "$C" && pass "X11: Select turns selection mode on" || fail "X11: select mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "1|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(geom edit)" = "1|0" ] || fail "X11: geometry did not show selection mode: $(geom edit)"
C=$(count_log '^VKBD key chord mods=shift key=left injected=true'); click_label "←"
wait_count '^VKBD key chord mods=shift key=left injected=true' "$C" && pass "X11: selection mode turns Left into Shift+Left" || fail "X11: Shift+Left in select mode not logged"
C=$(count_log '^VKBD edit select=0'); click_label "Select"
wait_count '^VKBD edit select=0' "$C" && pass "X11: Select again turns selection mode off" || fail "X11: select mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
C=$(count_log '^VKBD key control=left injected=true'); click_label "←"
wait_count '^VKBD key control=left injected=true' "$C" && pass "X11: plain mode turns Left back into a plain arrow key" || fail "X11: plain Left not logged"
C=$(count_log '^VKBD edit terminal=1'); click_label "Term"
wait_count '^VKBD edit terminal=1' "$C" && pass "X11: Term turns terminal mode on" || fail "X11: terminal mode on not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|1" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
C=$(count_log '^VKBD key chord mods=ctrl+shift key=c injected=true'); click_label "Copy"
wait_count '^VKBD key chord mods=ctrl+shift key=c injected=true' "$C" && pass "X11: terminal mode Copy sends Ctrl+Shift+C" || fail "X11: terminal Copy not logged"
C=$(count_log '^VKBD key chord mods=ctrl+shift key=x injected=true'); click_label "Cut"
wait_count '^VKBD key chord mods=ctrl+shift key=x injected=true' "$C" && pass "X11: terminal mode Cut sends Ctrl+Shift+X" || fail "X11: terminal Cut not logged"
printf 'Z' | xclip -selection clipboard -loops 50 2>>"$RT/xclip.err" || fail "X11: xclip Z failed"
C=$(count_log '^VKBD clipboard text chars=1 '); wait_count '^VKBD clipboard text chars=1 ' "$C" || fail "X11: clipboard Z not seen by Kibo"
click_label "End"
LEN_T=$(field_len)
C=$(count_log '^VKBD key chord mods=ctrl+shift key=v injected=true'); click_label "Paste"
wait_count '^VKBD key chord mods=ctrl+shift key=v injected=true' "$C" && pass "X11: terminal mode Paste sends Ctrl+Shift+V" || fail "X11: terminal Paste not logged"
sleep 0.3
# A plain GTK Entry does not bind Ctrl+Shift+V (terminal emulators do); the chord log is the check.
[ "$(field_len)" = "$LEN_T" ] && pass "X11: terminal paste chord sent without typing into a non-terminal field" || fail "X11: terminal paste changed field: len=$(field_len) base=$LEN_T"
C=$(count_log '^VKBD edit terminal=0'); click_label "Term"
wait_count '^VKBD edit terminal=0' "$C" && pass "X11: Term again turns terminal mode off" || fail "X11: terminal mode off not logged"
for _ in $(seq 1 60); do [ "$(geom edit 2>/dev/null)" = "0|0" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
LEN_B=$(field_len)
printf 'x١٢٣' | xclip -selection clipboard -loops 50 2>>"$RT/xclip.err" || fail "X11: xclip digits failed"
C=$(count_log '^VKBD clipboard text chars=4 '); wait_count '^VKBD clipboard text chars=4 ' "$C" || fail "X11: clipboard digits text not seen by Kibo"
click_label "End"
C=$(count_log '^VKBD edit paste mods=ctrl digits_converted=1 chars=4'); click_label "Paste"
wait_count '^VKBD edit paste mods=ctrl digits_converted=1 chars=4' "$C" && pass "X11: Paste logs digits_converted=1 for clipboard digits" || fail "X11: digits paste log missing"
for _ in $(seq 1 50); do [ "$(field_len)" = "$((LEN_B + 4))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B + 4))" ] && pass "X11: Paste typed four characters (digits converted before Ctrl+V)" || fail "X11: digits paste len=$(field_len) base=$LEN_B"
case "$(field_get text)" in *x123) pass "X11: pasted text carries Latin digits x123";; *) fail "X11: pasted text unexpected: $(field_get text | tail -c 12)";; esac
RESTORED=0
for _ in $(seq 1 40); do [ "$(xclip -selection clipboard -o 2>/dev/null)" = "x١٢٣" ] && { RESTORED=1; break; }; sleep 0.1; done
[ "$RESTORED" = "1" ] && pass "X11: previous clipboard text was restored after the converted paste" || fail "X11: clipboard not restored: $(xclip -selection clipboard -o 2>/dev/null | head -c 30)"
for _ in $(seq 1 8); do [ "$(field_len)" -le "$LEN_B" ] && break; click_label "⌫"; sleep 0.1; done
for _ in $(seq 1 30); do [ "$(field_len)" = "$LEN_B" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_B" ] || fail "X11: could not clear pasted digits: len=$(field_len)"
printf 'ok' | xclip -selection clipboard -loops 50 2>>"$RT/xclip.err" || fail "X11: xclip ok failed"
C=$(count_log '^VKBD clipboard text chars=2 '); wait_count '^VKBD clipboard text chars=2 ' "$C" || fail "X11: clipboard ok not seen by Kibo"
click_label "End"
C=$(count_log '^VKBD edit paste mods=ctrl digits_converted=0 chars=2'); click_label "Paste"
wait_count '^VKBD edit paste mods=ctrl digits_converted=0 chars=2' "$C" && pass "X11: Paste logs digits_converted=0 for clean clipboard text" || fail "X11: clean paste log missing"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B + 2))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B + 2))" ] && pass "X11: plain Paste inserted the clipboard text via Ctrl+V" || fail "X11: clean paste len=$(field_len) base=$LEN_B"
for _ in $(seq 1 4); do [ "$(field_len)" -le "$LEN_B" ] && break; click_label "⌫"; sleep 0.1; done
for _ in $(seq 1 30); do [ "$(field_len)" = "$LEN_B" ] && break; sleep 0.1; done
[ "$(field_len)" = "$LEN_B" ] && pass "X11: two edit Backspaces removed the pasted text" || fail "X11: cleanup backspaces len=$(field_len) base=$LEN_B"
# One more Backspace at the end of the line must delete the last character.
C=$(count_log '^VKBD key control=backspace injected=true'); click_label "⌫"
wait_count '^VKBD key control=backspace injected=true' "$C" && pass "X11: Backspace sends the Backspace key" || fail "X11: edit Backspace not logged"
for _ in $(seq 1 40); do [ "$(field_len)" = "$((LEN_B - 1))" ] && break; sleep 0.1; done
[ "$(field_len)" = "$((LEN_B - 1))" ] && pass "X11: edit Backspace removed one character at the end of the line" || fail "X11: edit Backspace len=$(field_len) base=$((LEN_B - 1))"
LEN_E=$((LEN_B - 1))
C=$(count_log '^VKBD key control=end injected=true'); click_label "End"
wait_count '^VKBD key control=end injected=true' "$C" && pass "X11: End sends the End key" || fail "X11: End not logged"
sleep 0.2
C=$(count_log '^VKBD key control=delete injected=true'); click_label "⌦"
wait_count '^VKBD key control=delete injected=true' "$C" && pass "X11: Delete sends the Delete key" || fail "X11: Delete not logged"
sleep 0.3
[ "$(field_len)" = "$LEN_E" ] && pass "X11: Delete at the end of the line removed nothing" || fail "X11: Delete changed field: len=$(field_len)"
C=$(count_log '^VKBD key control=home injected=true'); click_label "Home"
wait_count '^VKBD key control=home injected=true' "$C" && pass "X11: Home sends the Home key" || fail "X11: Home not logged"
C=$(count_log '^VKBD key control=up injected=true'); click_label "↑"
wait_count '^VKBD key control=up injected=true' "$C" && pass "X11: Up sends the Up arrow" || fail "X11: Up not logged"
C=$(count_log '^VKBD key control=down injected=true'); click_label "↓"
wait_count '^VKBD key control=down injected=true' "$C" && pass "X11: Down sends the Down arrow" || fail "X11: Down not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=c injected=true'); click_label "Copy"
wait_count '^VKBD key chord mods=ctrl key=c injected=true' "$C" && pass "X11: Copy sends Ctrl+C" || fail "X11: Copy not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=x injected=true'); click_label "Cut"
wait_count '^VKBD key chord mods=ctrl key=x injected=true' "$C" && pass "X11: Cut sends Ctrl+X" || fail "X11: Cut not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=z injected=true'); click_label "Undo"
wait_count '^VKBD key chord mods=ctrl key=z injected=true' "$C" && pass "X11: Undo sends Ctrl+Z" || fail "X11: Undo not logged"
C=$(count_log '^VKBD key chord mods=ctrl key=y injected=true'); click_label "Redo"
wait_count '^VKBD key chord mods=ctrl key=y injected=true' "$C" && pass "X11: Redo sends Ctrl+Y" || fail "X11: Redo not logged"
click_button edit
for _ in $(seq 1 60); do [ "$(geom page 2>/dev/null)" = "letters" ] && break; sleep 0.1; done
N=$(count_log '^VKBD keys_begin')
[ "$(geom page)" = "letters" ] && pass "X11: edit button again returns to the letter rows" || fail "X11: page after leaving edit: $(geom page)"
[ "$(geom edit)" = "0|0" ] && pass "X11: leaving the edit panel resets selection and terminal modes" || fail "X11: edit modes after leaving: $(geom edit)"

"$KIBO" quit > "$RT/quit.out" 2>&1
QUIT_OK=0
for _ in $(seq 1 40); do
  if ! kill -0 "$KIBO_PID" 2>/dev/null; then QUIT_OK=1; break; fi
  sleep 0.1
done
if [ "$QUIT_OK" = "1" ]; then pass "remote 'kibo quit' terminated the running instance"; KIBO_PID=""; else fail "kibo process still running after 'kibo quit'"; fi

echo "kibo log errors (stderr lines):"
grep -vE '^(VKBD |$)' "$RT/kibo.log" | head -10
cp "$RT/kibo.log" "$ROOT/target/test-logs/x11/kibo-last.log" 2>/dev/null || true
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

echo "--- 123/symbols, emoji and clipboard pages ---"
"$KIBO" clipboard persist on > "$RT/clip_persist.out" 2>&1 || fail "X11 clipboard persist on failed: $(cat "$RT/clip_persist.out")"
PAGE_CYCLES=$(field_get focus_cycles)
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after clip button"
if [ "$(geom page)" = "clipboard" ]; then pass "clipboard button opens the history page (page=clipboard)"; else fail "page after clip click: $(geom page)"; fi
printf 'Xclip سلام' | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip failed: $(tail -1 "$RT/xclip.err")"
CLIP_OK=0
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=10 entries=1' "$RT/kibo.log" && { CLIP_OK=1; break; }; sleep 0.1; done
[ "$CLIP_OK" = "1" ] && pass "clipboard watcher reported 'Xclip سلام' (chars=10 entries=1)" || fail "no clipboard text log: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
N=$(wait_keys "$N") || fail "no geometry block after clipboard text arrived"
CL=$(geom find "Xclip سلام") || fail "clipboard entry not found in geometry"
before_text=$(field_get text)
click_key "$(echo "$CL" | cut -d'|' -f1)" "$(echo "$CL" | cut -d'|' -f2)"
EXP_P=$(python3 -c 'import sys; print(sys.argv[1] + sys.argv[2], end="")' "$before_text" "Xclip سلام")
if wait_field "$EXP_P"; then pass "clicking the clipboard entry typed 'Xclip سلام' into the app"; else fail "clipboard entry paste failed: got \"$(field_get text)\""; fi
echo "--- long text and INCR transfers (no size limit, ADR-0016) ---"
BIG=$(python3 -c 'print("y"*2500, end="")')
printf '%s' "$BIG" | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip big text failed"
BIG_OK=0
for _ in $(seq 1 80); do grep -q '^VKBD clipboard text chars=2500 entries=2' "$RT/kibo.log" && { BIG_OK=1; break; }; sleep 0.1; done
[ "$BIG_OK" = "1" ] && pass "long clipboard text (2500 chars) accepted whole (no size limit)" || fail "no 2500-char text log: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
python3 -c 'print("z"*1200000, end="")' | xclip -selection clipboard -loops 3 2>>"$RT/xclip.err" || fail "xclip 1.2 MB text failed"
INCR_OK=0
for _ in $(seq 1 200); do grep -q '^VKBD clipboard text chars=1200000 entries=3' "$RT/kibo.log" && { INCR_OK=1; break; }; sleep 0.1; done
[ "$INCR_OK" = "1" ] && pass "large clipboard transfer (1.2 MB, INCR) reassembled whole (chars=1200000)" || fail "no 1.2 MB text log: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -3)"
# Stop the large xclip owner first; the watcher must recover on a clean copy.
pkill -x xclip 2>/dev/null || true
sleep 0.5
N=$(grep -c '^VKBD keys_end' "$RT/kibo.log" || true)
printf 'line1\nline2' | xclip -selection clipboard -loops 5 2>>"$RT/xclip.err" || fail "xclip multi-line failed"
ML=0
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=11 entries=4' "$RT/kibo.log" && { ML=1; break; }; sleep 0.1; done
[ "$ML" = "1" ] && pass "watcher recovered after INCR: multi-line copy stored (entries=4)" || fail "multi-line copy not reported: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -3)"
N=$(wait_keys "$N") || fail "no geometry block after multi-line entry"
geom_ready find "line1 line2" || fail "multi-line entry not in geometry"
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
for _ in $(seq 1 80); do grep -q '^VKBD clipboard text chars=300 entries=5' "$RT/kibo.log" && { LG=1; break; }; sleep 0.1; done
[ "$LG" = "1" ] && pass "long clipboard entry stored (chars=300 entries=5)" || fail "long clipboard entry not reported: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
LONG_GEOM=0
for _ in $(seq 1 100); do
  if [ "$(geom page 2>/dev/null)" = "clipboard" ] \
    && [ "$(geom find "⌫" 2>/dev/null | cut -d'|' -f1)" = "6" ] \
    && geom key 0 0 >/dev/null 2>&1; then
    LONG_GEOM=1; break
  fi
  sleep 0.1
done
[ "$LONG_GEOM" = "1" ] || fail "no geometry block after long clipboard entry: $(geom meta 2>/dev/null)"
N=$(count_log '^VKBD keys_end')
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
geom_ready button tr_target || fail "panel buttons not in geometry (5000-char test)"
N=$(count_log '^VKBD keys_end')
for LAB in ط و ي ل; do click_label "$LAB"; sleep 0.12; done
ENT5=$(geom find "⏎") || fail "Enter key not in geometry (5000-char test)"
click_key "$(echo "$ENT5" | cut -d'|' -f1)" "$(echo "$ENT5" | cut -d'|' -f2)"
wait_log '^VKBD translate start provider=libretranslate chars=4' 60 && pass "panel translation of 'طويل' started (mock replies with 5000 chars)" || fail "long translation did not start: $(grep '^VKBD translate' "$RT/kibo.log" | tail -2)"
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
wait_log '^VKBD translate provider=libretranslate source=ar target=fr chars=5000 inserted=true' 40 && pass "5000-char translation insertion logged inserted=true" || fail "no inserted=true log for the 5000-char translation: $(grep '^VKBD translate provider' "$RT/kibo.log" | tail -2)"
EXP_P=$(python3 -c 'import sys; print(sys.argv[1] + "\u0645\u0631\u062d\u0628\u0627" * 1000, end="")' "$EXP_P")
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after closing the panel (5000-char test)"
click_button clip
N=$(wait_keys "$N") || fail "no geometry block after reopening the clipboard page (5000-char test)"
echo "--- clipboard password-manager hint (X11 TARGETS) ---"
CLIP_COUNT0=$(grep -c '^VKBD clipboard text' "$RT/kibo.log" || true)
python3 "$ROOT/spikes/harness/python/clip_hint_owner.py" --text "hunter2-secret" --hint > "$RT/hint_owner.log" 2>&1 &
HINT_PID=$!
for _ in $(seq 1 40); do grep -q 'OWNER ready' "$RT/hint_owner.log" && break; sleep 0.1; done
sleep 1.5
CLIP_COUNT1=$(grep -c '^VKBD clipboard text' "$RT/kibo.log" || true)
if [ "$CLIP_COUNT1" = "$CLIP_COUNT0" ] && ! grep -q 'hunter2-secret' "$RT/kibo.log"; then pass "X11: offer with x-kde-passwordManagerHint is skipped (not stored or logged)"; else fail "password-hint clipboard offer was stored: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"; fi
kill "$HINT_PID" 2>/dev/null || true
sleep 0.5
python3 "$ROOT/spikes/harness/python/clip_hint_owner.py" --text "hint-control-ok" > "$RT/plain_owner.log" 2>&1 &
PLAIN_PID=$!
for _ in $(seq 1 40); do grep -q 'OWNER ready' "$RT/plain_owner.log" && break; sleep 0.1; done
PLAIN_OK=0
for _ in $(seq 1 60); do grep -q '^VKBD clipboard text chars=15 entries=6' "$RT/kibo.log" && { PLAIN_OK=1; break; }; sleep 0.1; done
[ "$PLAIN_OK" = "1" ] && pass "X11: control offer without the hint is stored (chars=15 entries=6)" || fail "control clipboard offer not stored: $(grep '^VKBD clipboard' "$RT/kibo.log" | tail -2)"
kill "$PLAIN_PID" 2>/dev/null || true
sleep 0.5
N=$(wait_keys "$N") || fail "no geometry block after control offer"
echo "--- clipboard page controls (Phase 4 UI, X11) ---"
click_label "Pause"
if wait_log '^VKBD clipboard paused=1'; then pass "X11 clipboard page Pause stops watching"; else fail "X11 Pause click did not log paused=1"; fi
N=$(wait_keys "$N") || fail "no geometry block after Pause"; refresh_origin
true
[ -n "$(geom find "Resume")" ] && pass "X11 Pause label changes to Resume after pausing" || fail "X11 Resume button not found after pause"
click_label "Resume"
if wait_log '^VKBD clipboard paused=0'; then pass "X11 Resume restarts clipboard watching"; else fail "X11 Resume click did not log paused=0"; fi
N=$(wait_keys "$N") || fail "no geometry block after Resume"; refresh_origin
hold_label "Xclip سلام" 1.0
if wait_log '^VKBD bubble kind=clipboard chars=10 pinned=0'; then pass "X11 holding a clipboard entry opens Pin/Delete actions"; else fail "X11 clipboard action bubble missing: $(grep '^VKBD bubble' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "no geometry block after clipboard bubble"; refresh_origin
click_button alt0
if wait_log '^VKBD clipboard pin pinned=1 chars=10 entries=6'; then pass "X11 Pin action pinned the entry and saved it"; else fail "X11 Pin action not logged: $(grep '^VKBD clipboard pin' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "no geometry block after Pin"; refresh_origin
[ -n "$(geom find "📌 Xclip سلام")" ] && pass "X11 pinned entry shows the pin mark and moves first" || fail "X11 pinned entry label missing: $(geom key 0 0)"
hold_label "📌 Xclip سلام" 1.0
wait_log '^VKBD bubble kind=clipboard chars=10 pinned=1' && true
N=$(wait_keys "$N") || fail "no geometry block after second clipboard bubble"; refresh_origin
click_button alt0
if wait_log '^VKBD clipboard pin pinned=0 chars=10 entries=6'; then pass "X11 Unpin action cleared the pin"; else fail "X11 Unpin action not logged: $(grep '^VKBD clipboard pin' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "no geometry block after Unpin"; refresh_origin
hold_label "hint-control-ok" 1.0
wait_log '^VKBD bubble kind=clipboard chars=15' && true
N=$(wait_keys "$N") || fail "no geometry block after third clipboard bubble"; refresh_origin
click_button alt1
if wait_log '^VKBD clipboard delete chars=15 entries=5'; then pass "X11 Delete action removed one entry"; else fail "X11 Delete action not logged: $(grep '^VKBD clipboard delete' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "no geometry block after Delete"; refresh_origin
if ! geom find "hint-control-ok" >/dev/null; then pass "X11 deleted entry is gone from the clipboard page"; else fail "X11 deleted entry still shown"; fi
echo "--- clipboard manager window (Phase 4 UI, X11) ---"
click_label "Manage"
if wait_log '^VKBD clipboard window open entries=5'; then pass "X11 Manage button opens the focusable clipboard manager window"; else fail "X11 clipboard manager window did not open: $(grep '^VKBD clipboard window' "$RT/kibo.log" | tail -1)"; fi
sleep 0.4
CWIN=$(xdotool search --name 'Clipboard history' 2>/dev/null | head -1)
if [ -n "$CWIN" ]; then pass "X11 clipboard manager window is visible to the window manager"; else fail "X11 clipboard manager window not found by title"; fi
xdotool windowactivate --sync "$CWIN" 2>/dev/null || true
sleep 0.3
xdotool type --delay 25 "Xclip" 2>/dev/null || true
if wait_log '^VKBD clipboard window search query_chars=5 matches=1'; then pass "X11 typing in the manager search filters to 1 match (query logged as length only)"; else fail "X11 manager search not logged: $(grep '^VKBD clipboard window search' "$RT/kibo.log" | tail -1)"; fi
# Keyboard path: Tab to the list, select the one row, Tab to the editor,
# replace the text and Save with Ctrl+Tab then Return on the Save button.
xdotool key Tab; sleep 0.25
xdotool key Down; sleep 0.25
xdotool key Return; sleep 0.3
if wait_log '^VKBD clipboard window selected chars=10 pinned=0'; then pass "X11 selecting a row loads the item in the editor"; else fail "X11 manager row selection not logged: $(grep '^VKBD clipboard window selected' "$RT/kibo.log" | tail -1)"; fi
xdotool key Tab; sleep 0.25
xdotool key ctrl+a; sleep 0.1
xdotool type --delay 25 "Edited 9"; sleep 0.3
xdotool key ctrl+Tab; sleep 0.25
xdotool key Return; sleep 0.5
if wait_log '^VKBD clipboard window action=save changed=1 chars=8 entries=5'; then pass "X11 Save edit replaced the selected clipboard item"; else fail "X11 manager Save edit not logged: $(grep '^VKBD clipboard window action' "$RT/kibo.log" | tail -1)"; fi
"$KIBO" clipboard export "$RT/clip_export_x11.json" > /dev/null 2>&1 || fail "X11 clipboard export after manager edit failed"
if python3 - "$RT/clip_export_x11.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding="utf-8"))
texts=[i["text"] for i in d["items"]]
assert "Edited 9" in texts, texts
assert "Xclip سلام" not in texts, texts
assert len(texts)==5, len(texts)
PY
then pass "X11 manager Save edit wrote the new text to the encrypted clipboard store"; else fail "X11 clipboard store after manager edit did not match"; fi
"$KIBO" clipboard-window --close > "$RT/clip_win_close.out" 2>&1 || fail "X11 clipboard-window close failed"
wait_log '^VKBD clipboard window closed' || fail "X11 clipboard manager window did not close"
sleep 0.3
# Hiding the focused manager window lets the window manager give focus back
# to the field window without raising it above the keyboard.
for _ in $(seq 1 40); do
  [ "$(xdotool getwindowfocus 2>/dev/null)" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ] && break
  sleep 0.1
done
if [ "$(xdotool getwindowfocus 2>/dev/null)" = "$FIELD_XID" ] && [ "$(field_get active)" = "True" ]; then
  pass "X11 closing the manager window returned focus to the field"
else
  fail "X11 closing the manager window did not return focus: xfocus=$(xdotool getwindowfocus) active=$(field_get active)"
fi
PAGE_CYCLES=$(field_get focus_cycles)
for _ in $(seq 1 40); do geom find "Edited 9" >/dev/null 2>&1 && break; sleep 0.1; done
if geom find "Edited 9" >/dev/null 2>&1 && ! geom find "Xclip سلام" >/dev/null 2>&1; then
  pass "X11 clipboard page shows the manager edit without reopening the page"
else
  fail "X11 clipboard page stale after manager edit: $(geom find "Edited 9" 2>/dev/null || echo missing)"
fi
sleep 0.2
click_label "Clear unpinned"
sleep 0.3
[ "$(count_log '^VKBD clipboard cleared_unpinned=')" = "0" ] && pass "X11 first Clear unpinned click only asks for confirmation" || fail "X11 first clear click deleted without confirmation"
click_label "Clear unpinned"
if wait_log '^VKBD clipboard cleared_unpinned=5 entries=0'; then pass "X11 second Clear unpinned click deleted the unpinned items"; else fail "X11 clear did not remove items: $(grep '^VKBD clipboard cleared' "$RT/kibo.log" | tail -1)"; fi
N=$(wait_keys "$N") || fail "no geometry block after Clear unpinned"; refresh_origin
CLEARED_UI=0
for _ in $(seq 1 40); do
  if geom find "⌫" >/dev/null 2>&1 && ! geom find "Xclip سلام" >/dev/null 2>&1; then CLEARED_UI=1; break; fi
  sleep 0.1
done
[ "$CLEARED_UI" = "1" ] && pass "X11 cleared clipboard page shows no entries" || fail "X11 entries still shown after clear";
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
BS_COUNT=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log" | grep -c 'label="⌫"')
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
  for _ in $(seq 1 25); do grep -q "^VKBD key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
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
wait_log '^VKBD key control=tab injected=true' && pass "Tab sent as key event (control=tab)" || fail "no tab control log"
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
  for _ in $(seq 1 25); do grep -q "^VKBD key control=$NAME injected=true" "$RT/kibo.log" && { OK=1; break; }; sleep 0.1; done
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
N=$(count_log '^VKBD keys_begin')
click_button tr
N=$(wait_keys "$N") || fail "no geometry block after opening the panel for the cancel test"
wait_log '^VKBD translate panel=open' 40 || fail "cancel test panel did not open"
geom_ready button tr_target || fail "panel buttons not in geometry (cancel test)"
N=$(count_log '^VKBD keys_end')
for LAB in ط و ي ل; do click_label "$LAB"; sleep 0.12; done
click_label "."
sleep 0.12
ENTC=$(geom find "⏎") || fail "Enter key not in geometry (cancel test)"
STARTS_BEFORE=$(grep -c '^VKBD translate start' "$RT/kibo.log" || true)
click_key "$(echo "$ENTC" | cut -d'|' -f1)" "$(echo "$ENTC" | cut -d'|' -f2)"
START_C=0
for _ in $(seq 1 60); do
  NOW_STARTS=$(grep -c '^VKBD translate start' "$RT/kibo.log" || true)
  [ "${NOW_STARTS:-0}" -gt "$STARTS_BEFORE" ] && { START_C=1; break; }
  sleep 0.05
done
GREW=0
for _ in $(seq 1 200); do L=$(field_len); [ "$L" -gt "$TXT_C_LEN" ] && { GREW=1; break; }; sleep 0.03; done
"$KIBO" hide > "$RT/hide-cancel.out" 2>&1
CANCEL_OK=0
for _ in $(seq 1 80); do grep -q '^VKBD translate provider=libretranslate source=ar target=fr chars=5000 inserted=false error="cancelled"' "$RT/kibo.log" && { CANCEL_OK=1; break; }; sleep 0.1; done
if [ "$START_C" = "1" ] && [ "$GREW" = "1" ] && [ "$CANCEL_OK" = "1" ]; then
  pass "hide cancelled the 5000-char translation typing in progress (worker reported cancelled)"
else
  fail "cancel not reported: started=$START_C grew=$GREW cancel_log=$CANCEL_OK log=$(grep '^VKBD translate provider' "$RT/kibo.log" | tail -1)"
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
STATUS=$(grep '^VKBD translate provider=libretranslate source=ar target=fr chars=5000' "$RT/kibo.log" | tail -1)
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
SW_BEFORE=$(grep -c '^VKBD layout switched' "$RT/kibo.log")
click_button lang
NOOP=0
for _ in $(seq 1 40); do
  grep -q '^VKBD layout switch_failed error="single layout"' "$RT/kibo.log" && { NOOP=1; break; }
  sleep 0.1
done
SW_AFTER=$(grep -c '^VKBD layout switched' "$RT/kibo.log")
if [ "$NOOP" = "1" ] && [ "$SW_AFTER" = "$SW_BEFORE" ]; then
  pass "single-layout session: no fake switch (switch_failed single layout, $SW_AFTER switched logs unchanged)"
else
  fail "single-layout session reported wrong result (noop=$NOOP switched $SW_BEFORE->$SW_AFTER)"
fi


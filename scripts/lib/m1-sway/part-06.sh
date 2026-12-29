# Copying the same text again must bring the chip back (duplicates do not add a
# store entry but still refresh the quick-paste chip).
C=$(count_log '^VKBD clipboard quick_chip shown otp=0 chars=8')
printf 'fresh 99' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy duplicate text failed"
wait_count '^VKBD clipboard quick_chip shown otp=0 chars=8' "$C" && pass "H a repeat copy of the newest item refreshes the quick-paste chip" || fail "H duplicate copy did not refresh the quick chip"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after duplicate quick chip"; sync_origin
if geom button quick >/dev/null; then pass "H repeat-copy quick-paste chip is visible again"; else fail "H repeat-copy quick chip missing"; fi
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after duplicate chip check"; sync_origin

# Fresh OTP copy: chip shows the grouped code and pastes only digits.
start_field
C=$(count_log '^VKBD clipboard quick_chip shown otp=1 chars=6')
printf '654321' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy OTP failed"
wait_count '^VKBD clipboard quick_chip shown otp=1 chars=6' "$C" || fail "H OTP quick chip log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after OTP quick chip"; sync_origin
C=$(count_log '^VKBD clipboard quick_paste otp=1 chars=6')
click_button quick
if wait_field "654321"; then pass "H OTP quick-paste chip types the code digits"; else fail "H OTP quick paste failed: got \"$(field_get text)\""; fi
wait_count '^VKBD clipboard quick_paste otp=1 chars=6' "$C" && pass "H OTP quick paste is logged as otp=1" || fail "H OTP quick_paste log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after OTP paste"; sync_origin

# Dismiss the quick chip without typing anything.
start_field
C=$(count_log '^VKBD clipboard quick_chip shown otp=0 chars=7')
printf 'later 1' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy dismiss text failed"
wait_count '^VKBD clipboard quick_chip shown otp=0 chars=7' "$C" || fail "H dismiss quick chip show log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after dismiss chip showed"; sync_origin
C=$(count_log '^VKBD clipboard quick_chip hidden reason=dismissed')
click_button quick_clear
wait_count '^VKBD clipboard quick_chip hidden reason=dismissed' "$C" && pass "H quick-paste dismiss button hides the chip" || fail "H quick chip dismiss log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after dismiss"; sync_origin
if [ -z "$(field_get text)" ]; then pass "H dismissing the quick chip types nothing"; else fail "H dismiss typed text: \"$(field_get text)\""; fi
if ! geom button quick >/dev/null; then pass "H dismissed quick-paste chip is gone from the toolbar"; else fail "H quick chip still visible after dismiss"; fi

# Clipboard page: OTP label grouping and pause banner.
"$KIBO" clipboard add "482913" > /dev/null 2>&1 || fail "H clipboard add OTP failed"
B=$(count_log '^VKBD keys_end')
click_button clip
N=$(wait_keys "$B") || fail "H no geometry block after opening clipboard page"; sync_origin
BLOCK=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔑 482 913'; then pass "H OTP clipboard entry shows the grouped code with the lock badge"; else fail "H OTP label not grouped: $(echo "$BLOCK" | grep '482' | tail -1)"; fi
B=$(count_log '^VKBD keys_end')
click_label "Pause"
if wait_log '^VKBD clipboard paused=1'; then pass "H clipboard Pause still stops watching"; else fail "H Pause failed"; fi
N=$(wait_keys "$B") || fail "H no geometry block after pause banner"; sync_origin
if geom find "⏸ New copies are not being saved" >/dev/null; then pass "H paused clipboard page shows the paused banner"; else fail "H paused banner missing"; fi
B=$(count_log '^VKBD keys_end')
click_label "⏸ New copies are not being saved"
if wait_log '^VKBD clipboard paused=0'; then pass "H clicking the paused banner resumes clipboard watching"; else fail "H banner click did not resume"; fi
N=$(wait_keys "$B") || fail "H no geometry block after resuming"; sync_origin
if ! geom find "⏸ New copies are not being saved" >/dev/null; then pass "H paused banner disappears after resuming"; else fail "H paused banner still visible after resume"; fi

echo "--- I: settings pages, search, live preview, modified marker ---"
MARK=$(count_log '^VKBD settings marker modified=1')
PREV=$(count_log '^VKBD settings preview font_size=17 corner_radius=11')
"$KIBO" settings > "$RT/settings_i.out" 2>&1 || fail "I settings open failed: $(cat "$RT/settings_i.out")"
wait_count '^VKBD settings marker modified=1' "$MARK" && pass "I settings window shows the modified marker for a changed config" || fail "I modified marker log missing: $(cat "$RT/settings_i.out")"
wait_count '^VKBD settings preview font_size=17 corner_radius=11' "$PREV" && pass "I live settings preview starts with the current font size and radius" || fail "I preview log missing: $(cat "$RT/settings_i.out")"
PAGE=$(count_log '^VKBD settings page name=typing')
"$KIBO" settings --page typing > "$RT/settings_page.out" 2>&1 || fail "I settings --page typing failed: $(cat "$RT/settings_page.out")"
wait_count '^VKBD settings page name=typing' "$PAGE" && pass "I kibo settings --page typing switches to the Typing page" || fail "I typing page log missing"
C_SEARCH=$(count_log '^VKBD settings search chars=11 matches=1 page=typing')
"$KIBO" settings --search punctuation > "$RT/settings_search.out" 2>&1 || fail "I settings --search failed: $(cat "$RT/settings_search.out")"
wait_count '^VKBD settings search chars=11 matches=1 page=typing' "$C_SEARCH" && pass "I settings search filters rows and jumps to the matching page" || fail "I search log missing: $(grep 'VKBD settings search' "$RT/kibo.log" | tail -2)"
C_NONE=$(count_log '^VKBD settings search chars=4 matches=0 page=appearance')
"$KIBO" settings --search zzzz > "$RT/settings_none.out" 2>&1 || fail "I settings --search zzzz failed"
wait_count '^VKBD settings search chars=4 matches=0 page=appearance' "$C_NONE" && pass "I settings search with no match reports zero matches" || fail "I no-result search log missing: $(grep 'VKBD settings search' "$RT/kibo.log" | tail -2)"
C_CLEAR=$(count_log '^VKBD settings search chars=0 matches=23 page=appearance')
"$KIBO" settings --search "" > "$RT/settings_clear.out" 2>&1 || fail "I settings --search clear failed: $(cat "$RT/settings_clear.out")"
wait_count '^VKBD settings search chars=0 matches=23 page=appearance' "$C_CLEAR" && pass "I clearing settings search restores all 23 rows" || fail "I clear search log missing: $(grep 'VKBD settings search' "$RT/kibo.log" | tail -2)"
PREV19=$(count_log '^VKBD settings preview font_size=19 corner_radius=11')
MARK19=$(count_log '^VKBD settings marker modified=1')
"$KIBO" set font_size 19 > /dev/null 2>&1 || fail "I set font_size 19 failed"
wait_count '^VKBD settings preview font_size=19 corner_radius=11' "$PREV19" && pass "I changing font_size updates the live settings preview" || fail "I preview update log missing: $(grep 'VKBD settings preview' "$RT/kibo.log" | tail -2)"
wait_count '^VKBD settings marker modified=1' "$MARK19" && pass "I changing a setting refreshes the modified marker" || fail "I marker update log missing"
PREV17B=$(count_log '^VKBD settings preview font_size=17 corner_radius=11')
"$KIBO" set font_size 17 > /dev/null 2>&1 || fail "I restore font_size 17 failed"
wait_count '^VKBD settings preview font_size=17 corner_radius=11' "$PREV17B" && pass "I restoring font_size updates the live preview back to 17" || fail "I preview restore log missing"
PAGE_ERR=$(count_log '^VKBD settings page_error')
if "$KIBO" settings --page nope > "$RT/settings_bad.out" 2>&1; then fail "I unknown settings page was accepted"; else pass "I unknown settings page is rejected with a non-zero exit"; fi
wait_count '^VKBD settings page_error' "$PAGE_ERR" && pass "I unknown settings page logs a page error" || fail "I page error log missing"
CLOSED=$(count_log '^VKBD settings closed')
"$KIBO" settings --close > /dev/null 2>&1 || fail "I settings close failed"
wait_count '^VKBD settings closed' "$CLOSED" && pass "I settings window closes" || fail "I settings close log missing"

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
wait_log '^VKBD suggest accept chars=3 inserted=true' && pass "J Arabic next-word acceptance is logged" || fail "J no Arabic suggestion accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"
click_label "."; sleep 0.3
start_field
for LAB in ا ل س ل م ا; do click_label "$LAB"; sleep 0.12; done
click_label "."; sleep 0.5
if wait_field "السلام."; then pass "J Arabic nearby-key autocorrect turns 'السلما.' into 'السلام.' using the frequency list"; else fail "J Arabic nearby autocorrect failed: got \"$(field_get text)\""; fi
wait_log '^VKBD autocorrect undo=false inserted=true' && pass "J Arabic nearby-key correction is logged" || fail "J no Arabic autocorrect log: $(grep '^VKBD autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"; sleep 0.35
if wait_field "السلما"; then pass "J immediate Backspace undoes the Arabic nearby-key autocorrect"; else fail "J Arabic nearby undo failed: got \"$(field_get text)\""; fi
click_label "."; sleep 0.3
TXT_SHK=$(field_get text)
for LAB in ش ك; do click_label "$LAB"; sleep 0.12; done
click_button sugg0; sleep 0.4
EXP_SHK=$(python3 -c 'import sys; print(sys.argv[1] + "شكرا", end="")' "$TXT_SHK")
if wait_field "$EXP_SHK"; then pass "J frequency list adds an Arabic completion outside the built-in list ('شك' -> 'شكرا' in slot 0)"; else fail "J frequency-ranked Arabic completion failed: got \"$(field_get text)\" expected \"$EXP_SHK\""; fi
wait_log '^VKBD suggest accept chars=2 inserted=true' && pass "J frequency-ranked Arabic completion acceptance is logged (word=شكرا, 2 chars inserted)" || fail "J no شكرا accept log: $(grep '^VKBD suggest' "$RT/kibo.log" | tail -2)"

"$KIBO" quit > /dev/null 2>&1
for _ in $(seq 1 40); do kill -0 "$KIBO_PID" 2>/dev/null || break; sleep 0.1; done
if ! kill -0 "$KIBO_PID" 2>/dev/null; then pass "E quit closed the Phase E instance"; KIBO_PID=""; else fail "E instance still running"; fi

echo "kibo log errors (stderr lines, phase D):"
grep -vE '^(VKBD |$)' "$RT/kibo.log" | head -10
cp "$RT/kibo.log" "$ROOT/target/test-logs/sway/kibo-last.log" 2>/dev/null || true
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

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
if grep -q "😂" "$RT/emoji_search.out" && grep -q 'VKBD emoji query="joy"' "$RT/emoji_search.out"; then pass "E emoji search finds 😂 for 'joy' in English"; else fail "E emoji English search: $(head -3 "$RT/emoji_search.out")"; fi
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
wait_log '^VKBD typing double_space=true' && pass "E double-space replacement is logged" || fail "E no double_space log"
for LAB in o m w; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.4
if wait_field "hi. On my way! "; then pass "E shortcut 'omw' expands to 'On my way!' (K2)"; else fail "E shortcut failed: got \"$(field_get text)\""; fi
wait_log '^VKBD shortcut inserted=true' && pass "E shortcut expansion is logged" || fail "E no shortcut log"
"$KIBO" set next_word on > /dev/null 2>&1
wait_log '^VKBD settings changed key="next_word" value="on"' || fail "E next_word setting not logged"
for LAB in t h a n k; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.35
click_button sugg0; sleep 0.4
if wait_field "hi. On my way! thank you"; then pass "E next-word prediction suggested 'you' after 'thank' and typed it"; else fail "E next-word prediction failed: got \"$(field_get text)\""; fi
"$KIBO" set capitalize on > /dev/null 2>&1
wait_log '^VKBD settings changed key="capitalize" value="on"' || fail "E capitalize setting not logged"
click_label "."; sleep 0.25
click_label "h"; sleep 0.35
if wait_field "hi. On my way! thank you.H"; then pass "E sentence capitalization turns 'h' into 'H' after a period"; else fail "E capitalization failed: got \"$(field_get text)\""; fi
"$KIBO" set autocorrect on > /dev/null 2>&1
wait_log '^VKBD settings changed key="autocorrect" value="on"' || fail "E autocorrect setting not logged"
"$KIBO" set capitalize off > /dev/null 2>&1
wait_log '^VKBD settings changed key="capitalize" value="off"' || fail "E capitalize off not logged"
click_label "."; sleep 0.2
for LAB in w r o l d; do click_label "$LAB"; sleep 0.12; done
click_label "."; sleep 0.4
if wait_field "hi. On my way! thank you.H.world."; then pass "E nearby-key autocorrect turns 'wrold.' into 'world.'"; else fail "E nearby autocorrect failed: got \"$(field_get text)\""; fi
wait_log '^VKBD autocorrect undo=false inserted=true' && pass "E nearby-key correction is logged" || fail "E no nearby autocorrect log: $(grep '^VKBD autocorrect' "$RT/kibo.log" | tail -2)"
click_label "⌫"; sleep 0.35
if wait_field "hi. On my way! thank you.H.wrold"; then pass "E immediate Backspace undoes the nearby-key autocorrect"; else fail "E nearby undo failed: got \"$(field_get text)\""; fi
start_field
"$KIBO" hide > /dev/null 2>&1
sleep 0.3
"$KIBO" show > /dev/null 2>&1
sleep 0.4
swaymsg -q '[title="FieldWindow"] focus' 2>/dev/null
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
wait_log '^VKBD settings changed key="corner_radius" value="16"' && pass "E corner_radius setting is accepted through kibo set" || fail "E corner_radius setting not logged"
if ! kill -0 "$KIBO_PID" 2>/dev/null; then fail "E instance died"; fi

echo "--- F: in-keyboard emoji browser and clipboard filter ---"
N=$(count_log '^VKBD keys_end')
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
B=$(count_log '^VKBD keys_end')
click_label "★"
N=$(wait_keys "$B") || fail "F no geometry block after Favorites"; sync_origin
if wait_log '^VKBD emoji view=favorites items=1 page=1/1'; then pass "F Favorites view lists the saved favorite 😀"; else fail "F favorites view log: $(grep '^VKBD emoji view=' "$RT/kibo.log" | tail -2 | tr '\n' ' ')"; fi
if geom find "😀" >/dev/null; then pass "F Favorites view shows 😀 in the key grid"; else fail "F favorite 😀 not in Favorites geometry"; fi
click_label "😀"
if wait_field "😀"; then pass "F clicking a favorite emoji types it"; else fail "F favorite emoji typing failed: got \"$(field_get text)\""; fi
if wait_log '^VKBD emoji pick chars=1 skin=0 kaomoji=0 saved=1'; then pass "F emoji pick is logged with prefs saved"; else fail "F emoji pick log missing"; fi

B=$(count_log '^VKBD keys_end')
click_label "🕘"
N=$(wait_keys "$B") || fail "F no geometry block after Recent"; sync_origin
if wait_log '^VKBD emoji view=recent items=[0-9][0-9]* page=1/1'; then pass "F Recent view shows the picked emoji"; else fail "F recent view log missing"; fi
if geom find "😀" >/dev/null; then pass "F Recent view shows 😀 in the key grid"; else fail "F recent 😀 not in geometry"; fi

B=$(count_log '^VKBD keys_end')
click_label "Top"
N=$(wait_keys "$B") || fail "F no geometry block after Top"; sync_origin
B=$(count_log '^VKBD keys_end')
click_label "Skin"
N=$(wait_keys "$B") || fail "F no geometry block after Skin"; sync_origin
if wait_log '^VKBD emoji skin=1 glyph="🏻"'; then pass "F Skin key cycles to tone 1 (🏻)"; else fail "F skin cycle log missing"; fi
if geom find "Skin 🏻" >/dev/null; then pass "F Skin key label shows the selected tone"; else fail "F Skin key label did not update"; fi
start_field
click_label "👍🏼"
if wait_field "👍🏻"; then pass "F picking 👍 with tone 1 stores and types the selected skin 👍🏻"; else fail "F skin tone pick failed: got \"$(field_get text)\""; fi
if wait_log '^VKBD emoji pick chars=2 skin=1 kaomoji=0 saved=1'; then pass "F skin pick is logged and saved"; else fail "F skin pick log missing"; fi

start_field
B=$(count_log '^VKBD keys_end')
click_label "Fav"
N=$(wait_keys "$B") || fail "F no geometry block after Fav"; sync_origin
if wait_log '^VKBD emoji favorite_mode=1' && geom find "Fav✓" >/dev/null; then pass "F Favorite mode toggles on and shows Fav✓"; else fail "F favorite mode on failed"; fi
B=$(count_log '^VKBD keys_end')
click_label "😀"
N=$(wait_keys "$B") || fail "F no geometry block after unfavorite"; sync_origin
if wait_log '^VKBD emoji favorite favorited=0 entries=0 saved=1'; then pass "F Favorite mode removes 😀 from favorites without typing"; else fail "F favorite toggle off log missing"; fi
if wait_field ""; then pass "F Favorite mode does not type the picked emoji"; else fail "F favorite mode typed text: \"$(field_get text)\""; fi
B=$(count_log '^VKBD keys_end')
click_label "Fav✓"
N=$(wait_keys "$B") || fail "F no geometry block after leaving Fav"; sync_origin
wait_log '^VKBD emoji favorite_mode=0' || fail "F favorite mode off log missing"

B=$(count_log '^VKBD keys_end')
click_label "Cat"
N=$(wait_keys "$B") || fail "F no geometry block after Cat"; sync_origin
if wait_log '^VKBD emoji view=category items=[0-9][0-9]* page=1/.* group="smileys"'; then pass "F Category key opens the first category (smileys)"; else fail "F category log missing"; fi
if geom find "😀" >/dev/null; then pass "F Category view shows its emoji (😀 in smileys)"; else fail "F smileys category missing 😀"; fi
B=$(count_log '^VKBD keys_end')
click_label "Cat"
N=$(wait_keys "$B") || fail "F no geometry block after second Cat"; sync_origin
if wait_log '^VKBD emoji view=category items=[0-9][0-9]* page=1/.* group="people"'; then pass "F Category key cycles to the next category (people)"; else fail "F second category log missing"; fi
B=$(count_log '^VKBD keys_end')
click_label "›"
N=$(wait_keys "$B") || fail "F no geometry block after Next page"; sync_origin
if wait_log '^VKBD emoji view=category items=[0-9][0-9]* page=2/.* group="people"'; then pass "F Next arrow moves the category to page 2"; else fail "F category page 2 log missing"; fi

start_field
B=$(count_log '^VKBD keys_end')
click_label "🔍"
N=$(wait_keys "$B") || fail "F no geometry block after Search"; sync_origin
wait_log '^VKBD emoji search_start' || fail "F no search_start log"
if [ "$(geom page)" = "letters" ]; then pass "F Search switches to the letters page for the query"; else fail "F page during search: $(geom page)"; fi
for LAB in j o y; do click_label "$LAB"; sleep 0.12; done
if wait_field ""; then pass "F query letters are not typed into the app"; else fail "F query letters leaked: \"$(field_get text)\""; fi
B=$(count_log '^VKBD keys_end')
click_label "⏎"
N=$(wait_keys "$B") || fail "F no geometry block after search Enter"; sync_origin
if wait_log '^VKBD emoji search query_chars=3 results=[0-9][0-9]*'; then pass "F Enter runs the emoji search for the 3-character query"; else fail "F search result log missing"; fi
if wait_log '^VKBD emoji view=search items=[0-9][0-9]* page=1/.* query_chars=3'; then pass "F Search view opens with results"; else fail "F search view log missing"; fi
if geom find "😂" >/dev/null; then pass "F Search view shows 😂 for 'joy'"; else fail "F search geometry missing 😂"; fi
click_label "😂"
if wait_field "😂"; then pass "F clicking a search result types it"; else fail "F search result typing failed: got \"$(field_get text)\""; fi

start_field
B=$(count_log '^VKBD keys_end')
click_label "🔍"
N=$(wait_keys "$B") || fail "F no geometry block for hide-search check"; sync_origin
wait_log '^VKBD emoji search_start' || fail "F no search_start before hide"
click_label "q"
sleep 0.2
"$KIBO" hide > /dev/null 2>&1
sleep 0.3
"$KIBO" show > /dev/null 2>&1
sleep 0.4
swaymsg -q '[title="FieldWindow"] focus' 2>/dev/null
sleep 0.2
if [ "$(geom page)" = "letters" ]; then pass "F hide cancels an unfinished emoji search"; else fail "F page after hide during search: $(geom page)"; fi
click_label "a"
if wait_field "a"; then pass "F after hide, letter keys type normally instead of editing the canceled search"; else fail "F key after canceled search failed: got \"$(field_get text)\""; fi

start_field
B=$(count_log '^VKBD keys_end')
click_button emoji
N=$(wait_keys "$B") || fail "F no geometry block after returning to emoji"; sync_origin
B=$(count_log '^VKBD keys_end')
click_label "ツ"
N=$(wait_keys "$B") || fail "F no geometry block after Kaomoji"; sync_origin
if wait_log '^VKBD emoji view=kaomoji items=200 page=1/[0-9][0-9]*'; then pass "F Kaomoji view lists 200 kaomoji"; else fail "F kaomoji view log: $(grep '^VKBD emoji view=kaomoji' "$RT/kibo.log" | tail -1)"; fi
KW=$(geom meta | cut -d'|' -f4)
if [ "${KW:-9999}" -le 820 ]; then pass "F Kaomoji page keeps the keyboard width bounded ($KW)"; else fail "F Kaomoji page widened the keyboard to $KW"; fi
B=$(count_log '^VKBD keys_end')
click_label "›"
N=$(wait_keys "$B") || fail "F no geometry block after kaomoji next"; sync_origin
if wait_log '^VKBD emoji view=kaomoji items=200 page=2/[0-9][0-9]*'; then pass "F Kaomoji Next arrow moves to page 2"; else fail "F kaomoji page 2 log missing"; fi
click_key 1 0
if wait_log '^VKBD emoji pick chars=[0-9][0-9]* skin=1 kaomoji=1 saved=1'; then pass "F clicking a kaomoji uses the kaomoji pick path"; else fail "F kaomoji pick log missing"; fi
sleep 0.3
if [ -n "$(field_get text)" ]; then pass "F clicking a kaomoji types text into the app"; else fail "F kaomoji click typed nothing"; fi

"$KIBO" clipboard add "hello filter" > /dev/null 2>&1 || fail "F clipboard add text failed"
"$KIBO" clipboard add "https://example.com/filter" > /dev/null 2>&1 || fail "F clipboard add link failed"
B=$(count_log '^VKBD keys_end')
click_button clip
N=$(wait_keys "$B") || fail "F no geometry block after clipboard page"; sync_origin
if geom find "Filter: all" >/dev/null; then pass "F clipboard page has a filter key starting at All"; else fail "F clipboard filter key missing"; fi
B=$(count_log '^VKBD keys_end')
click_label "Filter: all"
N=$(wait_keys "$B") || fail "F no geometry block after filter text"; sync_origin
wait_log '^VKBD clipboard filter=text entries=[0-9][0-9]*' || fail "F filter=text log missing"
BLOCK=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if ! echo "$BLOCK" | grep -q '🔗'; then pass "F Text filter hides link entries"; else fail "F Text filter still shows a link"; fi
B=$(count_log '^VKBD keys_end')
click_label "Filter: text"
N=$(wait_keys "$B") || fail "F no geometry block after filter links"; sync_origin
wait_log '^VKBD clipboard filter=links entries=[0-9][0-9]*' || fail "F filter=links log missing"
BLOCK=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔗 example.com'; then pass "F Links filter shows the link entry with its host badge"; else fail "F Links filter missing the link entry"; fi
if ! echo "$BLOCK" | grep -q 'hello filter'; then pass "F Links filter hides plain text entries"; else fail "F Links filter kept plain text"; fi
B=$(count_log '^VKBD keys_end')
click_label "Filter: links"
N=$(wait_keys "$B") || fail "F no geometry block after filter otp"; sync_origin
wait_log '^VKBD clipboard filter=otp entries=[0-9][0-9]*' || fail "F filter=otp log missing"
B=$(count_log '^VKBD keys_end')
click_label "Filter: otp"
N=$(wait_keys "$B") || fail "F no geometry block after filter all"; sync_origin
wait_log '^VKBD clipboard filter=all entries=[0-9][0-9]*' || fail "F filter=all log missing"
BLOCK=$(awk '/VKBD keys_begin/{b=""} {b=b"\n"$0} END{print b}' "$RT/kibo.log")
if echo "$BLOCK" | grep -q '🔗 example.com' && echo "$BLOCK" | grep -q 'hello filter'; then pass "F All filter shows both the link and text entries again"; else fail "F All filter missing entries"; fi


echo "--- G: long-press forget, key spacing, settings undo ---"
start_field
B=$(count_log '^VKBD keys_end')
click_button clip
N=$(wait_keys "$B") || fail "G no geometry block after returning to letters page"; sync_origin
if [ "$(geom page)" = "letters" ]; then pass "G clipboard toolbar button returns to the letters page"; else fail "G page after leaving clipboard: $(geom page)"; fi
"$KIBO" set suggestions on > /dev/null 2>&1 || fail "G suggestions on failed"
wait_log '^VKBD settings changed key="suggestions" value="on"' || fail "G suggestions setting log missing"
"$KIBO" set learning on > /dev/null 2>&1 || fail "G learning on failed"
wait_log '^VKBD settings changed key="learning" value="on"' || fail "G learning setting log missing"

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
click_button sugg0
if wait_field "hello"; then pass "G baseline suggestion accept still types 'hello'"; else fail "G baseline accept failed: got \"$(field_get text)\""; fi
wait_log '^VKBD usage recorded count=[0-9][0-9]*' || fail "G baseline usage not recorded"
if grep -q '^hello ' "$USAGE" 2>/dev/null; then pass "G accepting 'hello' records its usage count"; else fail "G usage file has no hello entry: $(cat "$USAGE" 2>/dev/null)"; fi
click_label "Space"
sleep 0.2

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
sleep 0.25
SX=$(geom button sugg0 | cut -d'|' -f1); SY=$(geom button sugg0 | cut -d'|' -f2)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 750 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "G suggestion pointer-hold failed"
if wait_log '^VKBD suggest forgotten usage=[1-9][0-9]* dictionary=0'; then pass "G long-press suggestion forgets the learned usage count"; else fail "G forget usage log: $(grep '^VKBD suggest forgotten' "$RT/kibo.log" | tail -1)"; fi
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
if wait_log '^VKBD suggest forgotten usage=0 dictionary=1'; then pass "G long-press removes a personal dictionary word"; else fail "G forget dictionary log: $(grep '^VKBD suggest forgotten' "$RT/kibo.log" | tail -1)"; fi
if ! "$KIBO" dictionary list | grep -q 'qzxword'; then pass "G personal dictionary no longer lists the forgotten word"; else fail "G dictionary still lists qzxword"; fi
if wait_field "qzx"; then pass "G dictionary long-press does not type the missing letters"; else fail "G field after dictionary forget: got \"$(field_get text)\""; fi
click_label "Space"
sleep 0.2

start_field
for LAB in h e l; do click_label "$LAB"; sleep 0.12; done
sleep 0.25
SX=$(geom button sugg0 | cut -d'|' -f1); SY=$(geom button sugg0 | cut -d'|' -f2)
"$INJECT" pointer-hold --x $((OX + SX)) --y $((OY + SY)) --ms 750 --screen-width 1280 --screen-height 720 >/dev/null 2>>"$RT/click.err" || fail "G unlearned suggestion pointer-hold failed"
if wait_log '^VKBD suggest forgotten usage=0 dictionary=0'; then pass "G long-press on an unlearned word changes nothing"; else fail "G unlearned forget log missing"; fi

start_field
W0=$(geom meta | cut -d'|' -f4)
B=$(count_log '^VKBD keys_end')
"$KIBO" set key_spacing 12 > /dev/null 2>&1 || fail "G key_spacing set failed"
wait_log '^VKBD settings changed key="key_spacing" value="12"' || fail "G key_spacing setting log missing"
N=$(wait_keys "$B") || fail "G no geometry block after key_spacing 12"; sync_origin
W1=$(geom meta | cut -d'|' -f4)
if [ "${W1:-0}" -gt "${W0:-0}" ]; then pass "G key_spacing 12 widens the key rows ($W0 -> $W1)"; else fail "G key_spacing width unchanged: $W0 -> $W1"; fi
click_label "k"
if wait_field "k"; then pass "G keys still type after key_spacing changes"; else fail "G key after spacing change failed: got \"$(field_get text)\""; fi
B=$(count_log '^VKBD keys_end')
"$KIBO" set key_spacing 4 > /dev/null 2>&1 || fail "G key_spacing restore failed"
wait_log '^VKBD settings changed key="key_spacing" value="4"' || fail "G key_spacing restore log missing"
N=$(wait_keys "$B") || fail "G no geometry block after key_spacing restore"; sync_origin
W2=$(geom meta | cut -d'|' -f4)
if [ "${W2:-0}" = "${W0:-0}" ]; then pass "G restoring key_spacing 4 restores the original width ($W2)"; else fail "G key_spacing restore width: $W0 vs $W2"; fi

B=$(count_log '^VKBD keys_end')
"$KIBO" set font_size 23 > /dev/null 2>&1 || fail "G font_size set failed"
wait_log '^VKBD settings changed key="font_size" value="23"' || fail "G font_size setting log missing"
if grep -q '"font_size": 23' "$RT/config/kibo/config.json"; then pass "G font_size 23 is saved before undo"; else fail "G font_size not saved"; fi
"$KIBO" settings --undo > "$RT/settings_undo.out" 2>&1 || fail "G settings --undo failed: $(cat "$RT/settings_undo.out")"
if wait_log '^VKBD settings undo applied=true'; then pass "G kibo settings --undo applies the previous config"; else fail "G settings undo log missing: $(cat "$RT/settings_undo.out")"; fi
if grep -q '"font_size": 17' "$RT/config/kibo/config.json"; then pass "G settings undo restores font_size 17 in config.json"; else fail "G config after undo: $(cat "$RT/config/kibo/config.json")"; fi
N=$(wait_keys "$B") || fail "G no geometry block after settings undo"; sync_origin
if geom find "a" >/dev/null; then pass "G letters page still renders after settings undo"; else fail "G letters missing after undo"; fi

OPEN_BEFORE=$(count_log '^VKBD settings open')
python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, encoding="utf-8") as handle:
    data = json.load(handle)
data["keyboard"]["corner_radius"] = 11
with open(path, "w", encoding="utf-8") as handle:
    json.dump(data, handle, indent=2)
PY
B=$(count_log '^VKBD keys_end')
"$KIBO" set font_size 22 > /dev/null 2>&1 || fail "G font_size 22 set failed"
wait_log '^VKBD settings changed key="font_size" value="22"' || fail "G font_size 22 setting log missing"
if python3 - "$RT/config/kibo/config.json" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as handle:
    data = json.load(handle)
kb = data["keyboard"]
raise SystemExit(0 if kb["font_size"] == 22 and kb["corner_radius"] == 11 else 1)
PY
then pass "G a manual config edit made while running is merged before undo"; else fail "G manual edit lost before undo: $(cat "$RT/config/kibo/config.json")"; fi
U=$(count_log '^VKBD settings undo applied=true')
"$KIBO" settings --undo > "$RT/settings_undo2.out" 2>&1 || fail "G second settings --undo failed: $(cat "$RT/settings_undo2.out")"
UNDONE=0
for _ in $(seq 1 40); do [ "$(count_log '^VKBD settings undo applied=true')" -gt "$U" ] && { UNDONE=1; break; }; sleep 0.1; done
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
if [ "$(count_log '^VKBD settings open')" = "$OPEN_BEFORE" ]; then pass "G undo with the settings window closed does not open it"; else fail "G settings undo opened a closed settings window"; fi

echo "--- H: punctuation spacing, quick-paste chip, OTP highlight, pause banner ---"
"$KIBO" set punctuation_spacing on > /dev/null 2>&1 || fail "H punctuation_spacing on failed"
wait_log '^VKBD settings changed key="punctuation_spacing" value="on"' || fail "H punctuation_spacing log missing"
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.2
click_label "."; sleep 0.35
if wait_field "hi. "; then pass "H punctuation spacing removes the space before '.' and keeps one after it"; else fail "H punctuation spacing failed: got \"$(field_get text)\""; fi
wait_log '^VKBD typing punctuation_spacing=true' && pass "H punctuation spacing replacement is logged" || fail "H no punctuation_spacing log"
"$KIBO" set punctuation_spacing off > /dev/null 2>&1 || fail "H punctuation_spacing off failed"
wait_log '^VKBD settings changed key="punctuation_spacing" value="off"' || fail "H punctuation_spacing off log missing"
start_field
for LAB in h i; do click_label "$LAB"; sleep 0.12; done
click_label "Space"; sleep 0.2
click_label "."; sleep 0.3
if wait_field "hi ."; then pass "H punctuation spacing off leaves 'hi .' unchanged"; else fail "H punctuation spacing off failed: got \"$(field_get text)\""; fi
"$KIBO" set punctuation_spacing on > /dev/null 2>&1 || fail "H punctuation_spacing restore failed"
wait_log '^VKBD settings changed key="punctuation_spacing" value="on"' || fail "H punctuation_spacing restore log missing"

# Quick-paste chip for a fresh plain-text copy.
start_field
C=$(count_log '^VKBD clipboard quick_chip shown otp=0 chars=8')
C_TEXT=$(count_log '^VKBD clipboard text chars=8 entries=')
printf 'fresh 99' | wl-copy 2>>"$RT/wl-copy.err" || fail "H wl-copy fresh text failed"
wait_count '^VKBD clipboard quick_chip shown otp=0 chars=8' "$C" || fail "H quick chip shown log missing"
wait_count '^VKBD clipboard text chars=8 entries=' "$C_TEXT" || fail "H fresh clipboard text log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after quick chip appeared"; sync_origin
if geom button quick >/dev/null; then pass "H fresh copy shows the quick-paste chip in the toolbar"; else fail "H quick chip button missing from geometry"; fi
if geom button quick_clear >/dev/null; then pass "H fresh copy shows the quick-paste dismiss button"; else fail "H quick dismiss button missing"; fi
C=$(count_log '^VKBD clipboard quick_paste otp=0 chars=8')
C_HIDE=$(count_log '^VKBD clipboard quick_chip hidden reason=pasted')
click_button quick
if wait_field "fresh 99"; then pass "H clicking the quick-paste chip types the fresh copy"; else fail "H quick paste typed wrong text: got \"$(field_get text)\""; fi
wait_count '^VKBD clipboard quick_paste otp=0 chars=8' "$C" && pass "H quick paste is logged without text content" || fail "H quick_paste log missing"
wait_count '^VKBD clipboard quick_chip hidden reason=pasted' "$C_HIDE" && pass "H quick-paste chip hides after pasting" || fail "H quick chip hidden log missing"
B=$(count_log '^VKBD keys_end')
click_button mode
N=$(wait_keys "$B") || fail "H no geometry block after returning to letters"; sync_origin
if ! geom button quick >/dev/null; then pass "H quick-paste chip is gone after use"; else fail "H quick chip still present after paste"; fi


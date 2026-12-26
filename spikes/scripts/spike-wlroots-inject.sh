#!/usr/bin/env bash
# Kibo Phase 0 — S1/S2/S3 on wlroots (headless Sway in WSL) using zwp_virtual_keyboard_v1.
# Injects into a focused GTK4 text field through one persistent virtual keyboard
# and asserts the exact text that arrives.
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SPIKES=$ROOT/spikes
BIN="$HOME/kibo-target-inject/debug/kibo-inject"
OUT=$ROOT/docs/verification/wsl-sway
LOG=$OUT/inject-sway.log
mkdir -p "$OUT"

if [ -z "${KIBO_IN_DBUS:-}" ]; then
  export KIBO_IN_DBUS=1
  exec dbus-run-session -- bash "$0" "$@"
fi

exec > >(tee "$LOG") 2>&1

PASS=0; FAIL=0
pass() { echo "PASS $*"; PASS=$((PASS+1)); }
fail() { echo "FAIL $*"; FAIL=$((FAIL+1)); }
check_eq() { # name expected got
  if [ "$2" = "$3" ]; then pass "$1 text=\"$3\""; else fail "$1 expected=\"$2\" got=\"$3\""; fi
}

echo "=== Kibo Phase 0: wlroots injection spike (S1/S2/S3) ==="
echo "date: $(date -u +%FT%TZ)"
echo "kernel: $(uname -sr)"
echo "sway: $(sway --version 2>&1 | head -1)"
echo "wlroots: $(dpkg-query -W -f='${Version}' libwlroots12t64 2>/dev/null)"
echo "gtk: $(pkg-config --modversion gtk4)"
echo "xkbcommon: $(pkg-config --modversion xkbcommon)"

RT=$(mktemp -d /tmp/kibo-rt-wlroots.XXXXXX)
chmod 700 "$RT"
SWAY_PID=""; FIELD_PID=""; SERVE_PID=""
cleanup() {
  exec 3>&- 2>/dev/null
  [ -n "$FIELD_PID" ] && kill "$FIELD_PID" 2>/dev/null
  [ -n "$SERVE_PID" ] && kill "$SERVE_PID" 2>/dev/null
  [ -n "$SWAY_PID" ] && kill "$SWAY_PID" 2>/dev/null
  sleep 0.2
  rm -rf "$RT"
}
trap cleanup EXIT

cat > "$RT/sway.conf" <<'EOF'
xwayland disable
EOF
env -u WAYLAND_DISPLAY -u DISPLAY -u WAYLAND_SOCKET XDG_RUNTIME_DIR="$RT" \
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$RT/sway.conf" >"$RT/sway.log" 2>&1 &
SWAY_PID=$!
WDISPLAY=""
for _ in $(seq 1 60); do
  WDISPLAY=$(basename "$(ls "$RT"/wayland-* 2>/dev/null | grep -v '\.lock$' | head -1)" 2>/dev/null)
  [ -n "$WDISPLAY" ] && break
  sleep 0.1
done
if [ -z "$WDISPLAY" ]; then echo "sway did not start"; cat "$RT/sway.log"; exit 1; fi
export XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WDISPLAY"
unset DISPLAY WAYLAND_SOCKET
export SWAYSOCK=$(ls "$RT"/sway-ipc.*.sock | head -1)
sleep 0.3
echo "wayland_display=$WAYLAND_DISPLAY SWAYSOCK=$SWAYSOCK"
echo "sway_version: $(swaymsg -t get_version 2>/dev/null | tr '\n' ' ')"
echo "globals:"
wayland-info 2>/dev/null | grep -E "wl_seat|virtual_keyboard|layer_shell|data_control" | sed 's/,.*//'
echo "sway_commands_with_cursor: $(swaymsg -t get_commands 2>/dev/null | grep -oE '"identifier": "[a-z]+"' | sort -u | tr '\n' ' ')"

# One persistent virtual keyboard for the whole session.
mkfifo "$RT/serve.in"
"$BIN" vkbd-serve < "$RT/serve.in" > "$RT/serve.log" 2>&1 &
SERVE_PID=$!
exec 3>"$RT/serve.in"
for _ in $(seq 1 60); do grep -q "^serve ready" "$RT/serve.log" 2>/dev/null && break; sleep 0.1; done
echo "serve: $(head -1 "$RT/serve.log")"
serve_seq=0
serve_cmd() { # send one command, wait for its ack; prints the ack line
  serve_seq=$((serve_seq+1))
  printf '%s\n' "$1" >&3
  local line=""
  for _ in $(seq 1 120); do
    line=$(grep -m1 "^serve \(ok\|error\) $serve_seq " "$RT/serve.log" 2>/dev/null)
    [ -n "$line" ] && break
    sleep 0.05
  done
  if [ -z "$line" ]; then echo "serve timeout for: $1"; return 1; fi
  echo "$line"
  case "$line" in serve\ ok*) return 0;; *) return 1;; esac
}
echo "seats_after_vkbd: $(swaymsg -t get_seats -r 2>/dev/null | tr '\n' ' ')"

start_field() {
  stop_field
  rm -f "$RT/field.json" "$RT/field.log"
  XDG_RUNTIME_DIR="$RT" WAYLAND_DISPLAY="$WDISPLAY" GDK_BACKEND=wayland GTK_USE_PORTAL=0 \
    python3 "$SPIKES/harness/python/field_gtk.py" --out "$RT/field.json" --title "KiboField" \
    >"$RT/field.log" 2>&1 &
  FIELD_PID=$!
  for _ in $(seq 1 80); do [ -s "$RT/field.json" ] && break; sleep 0.1; done
  sleep 0.2
  swaymsg -q '[title="KiboField"] focus' 2>/dev/null
  for _ in $(seq 1 30); do
    [ "$(field_field active)" = "True" ] && break
    sleep 0.1
  done
  echo "field_started $(field_state)"
}
stop_field() {
  if [ -n "$FIELD_PID" ]; then kill "$FIELD_PID" 2>/dev/null; wait "$FIELD_PID" 2>/dev/null; FIELD_PID=""; fi
}
field_state() {
  python3 - "$RT/field.json" <<'PY'
import json,sys
try:
    d=json.load(open(sys.argv[1],encoding='utf-8'))
except Exception:
    print('{"text":"","active":false,"focus_cycles":0}')
    raise SystemExit
print(json.dumps({"text":d.get("text",""),"active":d.get("active"),"focus_cycles":d.get("focus_cycles"),"pid":d.get("pid")},ensure_ascii=False))
PY
}
field_text() { python3 - "$RT/field.json" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding='utf-8')).get("text",""),end="")
PY
}
field_field() { python3 - "$RT/field.json" "$1" <<'PY'
import json,sys
print(json.load(open(sys.argv[1],encoding='utf-8')).get(sys.argv[2]))
PY
}
field_codepoints() { python3 - "$RT/field.json" <<'PY'
import json,sys
t=json.load(open(sys.argv[1],encoding='utf-8')).get("text","")
print(" ".join(f"U+{ord(c):04X}" for c in t))
PY
}

# Exact strings required by PROMPT.md test S2.
mapfile -t S2 < <(python3 "$SPIKES/harness/python/prompt_s2_strings.py" "$ROOT/PROMPT.md")
S2_AR=${S2[0]:-}; S2_EMOJI=${S2[1]:-}; S2_SS=${S2[2]:-}
echo "S2 strings from PROMPT.md: ar=$S2_AR emoji=$S2_EMOJI ss=$S2_SS"

# ---------- S1: repeated 'a' presses, focus must stay in the field ----------
echo "--- S1: 20 x 'a' on layout us, focus must not move ---"
start_field
if [ "$(field_field active)" = "True" ]; then pass "S1 field focused before injection"; else fail "S1 field not focused before injection"; fi
S1_OK=1
for i in $(seq 1 20); do
  serve_cmd "raw us a" >/dev/null || { S1_OK=0; fail "S1 injection $i failed"; }
done
sleep 0.3
if [ "$S1_OK" = "1" ]; then pass "S1 20 commands acknowledged"; fi
EXPECTED=$(python3 -c "print('a'*20,end='')")
check_eq "S1 20x a" "$EXPECTED" "$(field_text)"
echo "S1 field state: $(field_state)"
if [ "$(field_field active)" = "True" ] && [ "$(field_field focus_cycles)" = "1" ]; then
  pass "S1 focus stayed in field (active=true, focus_cycles=1)"
else
  fail "S1 focus changed: $(field_state)"
fi

# ---------- S2: Unicode outside the active layout, clipboard untouched ----------
echo "--- S2: unicode text with layout us, clipboard untouched ---"
start_field
printf 'CLIP-SENTINEL' | wl-copy 2>/dev/null
sleep 0.2
S2_TEXT="$S2_AR $S2_EMOJI $S2_SS"
serve_cmd "text $S2_TEXT" || fail "S2 injection command failed"
sleep 0.4
check_eq "S2 unicode outside us layout" "$S2_TEXT" "$(field_text)"
echo "S2 codepoints sent:     $(python3 -c "import sys;print(' '.join(f'U+{ord(c):04X}' for c in sys.argv[1]))" "$S2_TEXT")"
echo "S2 codepoints received: $(field_codepoints)"
CLIP=$(wl-paste --no-newline 2>/dev/null)
if [ "$CLIP" = "CLIP-SENTINEL" ]; then pass "S2 clipboard unchanged"; else fail "S2 clipboard changed: got '$CLIP'"; fi
if [ "$(field_field active)" = "True" ]; then pass "S2 field still active"; else fail "S2 field lost focus"; fi

# ---------- S3: Arabic layout, lam-alef and diacritics ----------
echo "--- S3: Arabic layout key lam-alef ---"
"$BIN" info --layout ara --keysym UFEFB
start_field
serve_cmd "raw ara UFEFB" || fail "S3 raw lam-alef injection failed"
sleep 0.3
RAW_TEXT=$(field_text)
echo "S3 raw layout key delivered: \"$RAW_TEXT\" codepoints: $(field_codepoints)"
RAW_HAS_FEFB=$(python3 -c "import sys;print('1' if '\ufefb' in sys.argv[1] else '0')" "$RAW_TEXT")

start_field
serve_cmd "key ara UFEFB" || fail "S3 resolved lam-alef injection failed"
sleep 0.3
check_eq "S3 lam-alef as U+0644 U+0627" "لا" "$(field_text)"
echo "S3 resolved codepoints: $(field_codepoints)"
if [ "$RAW_HAS_FEFB" = "1" ]; then
  echo "FINDING raw ara layout lam-alef key inserts U+FEFB (presentation form); Kibo must resolve it to U+0644 U+0627"
fi

echo "--- S3b: Arabic diacritics (harakat) attach correctly ---"
start_field
DIACRITICS=$'\u0645\u064e\u0631\u0652\u062d\u064e\u0628\u064b\u0627'
serve_cmd "text $DIACRITICS" || fail "S3b diacritics injection failed"
sleep 0.3
check_eq "S3 diacritics text" "$DIACRITICS" "$(field_text)"
echo "S3b codepoints: $(field_codepoints)"

echo "--- S3c: layout shift level (Arabic_fathatan) through modifiers ---"
start_field
serve_cmd "raw ara Arabic_fathatan shift" || fail "S3c shift-level injection failed"
sleep 0.3
check_eq "S3c Arabic_fathatan" $'\u064b' "$(field_text)"
echo "S3c codepoints: $(field_codepoints)"

echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

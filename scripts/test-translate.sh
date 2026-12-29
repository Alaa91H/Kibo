#!/usr/bin/env bash
# Kibo `translate` CLI end-to-end test against a local mock LibreTranslate
# server (no internet, no API key). Log: target/test-logs/translate/translate.log
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
OUT=$ROOT/target/test-logs/translate
mkdir -p "$OUT"
LOG=$OUT/translate.log
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/kibo-target-product}"
BIN="$CARGO_TARGET_DIR/debug/kibo"
RT=$(mktemp -d /tmp/kibo-translate.XXXXXX)
chmod 700 "$RT"
PASS=0
FAIL=0
MOCK_PID=""

exec > >(tee "$LOG") 2>&1

pass() { PASS=$((PASS + 1)); echo "PASS $1"; }
fail() { FAIL=$((FAIL + 1)); echo "FAIL $1"; }
cleanup() {
  [ -n "$MOCK_PID" ] && kill "$MOCK_PID" 2>/dev/null
  rm -rf "$RT"
}
trap cleanup EXIT

echo "=== kibo translate CLI test ($(date -u +%Y-%m-%dT%H:%M:%SZ)) ==="
if [ ! -x "$BIN" ]; then
  echo "missing binary: $BIN (run scripts/check-product.sh first)"
  exit 1
fi

python3 "$ROOT/scripts/mock-libretranslate.py" "$RT/requests.jsonl" "$RT/port" &
MOCK_PID=$!
for _ in $(seq 1 50); do [ -s "$RT/port" ] && break; sleep 0.1; done
PORT=$(cat "$RT/port" 2>/dev/null)
if [ -z "$PORT" ]; then
  echo "mock server did not start"
  exit 1
fi
URL="http://127.0.0.1:$PORT"
export XDG_CONFIG_HOME="$RT/config"

run() { # translate args... -> RC, OUT, ERR
  OUT=$("$BIN" translate "$@" 2>"$RT/err")
  RC=$?
  ERR=$(cat "$RT/err")
}
count_req() {
  if [ -f "$RT/requests.jsonl" ]; then
    wc -l <"$RT/requests.jsonl" | tr -d ' '
  else
    echo 0
  fi
}

echo "--- default provider: free online service MyMemory, consent required ---"
run --to en "مرحبا"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "mymemory" && echo "$ERR" | grep -q -- "--allow-network" && pass "default provider is MyMemory (free online service) and asks for consent first" || fail "default provider: rc=$RC err=$ERR"
[ "$(count_req)" = "0" ] && pass "default provider sends no request before consent" || fail "unexpected request"

echo "--- no provider configured (provider=null) ---"
mkdir -p "$RT/noprov/kibo"
printf '{"translation":{"provider":null,"network_consent":false}}\n' > "$RT/noprov/kibo/config.json"
OUT=$(XDG_CONFIG_HOME="$RT/noprov" "$BIN" translate --to en "مرحبا" 2>"$RT/err")
RC=$?
ERR=$(cat "$RT/err")
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "no translation provider configured" && pass "provider=null -> clear error naming --provider options" || fail "missing provider error: rc=$RC err=$ERR"
[ "$(count_req)" = "0" ] && pass "no request sent without a provider" || fail "unexpected request"
# Without a provider the command must fail before waiting for stdin.
sleep 5 | XDG_CONFIG_HOME="$RT/noprov" timeout 3 "$BIN" translate >/dev/null 2>"$RT/err"
HANG_RC=$?
[ "$HANG_RC" = "2" ] && grep -q "no translation provider configured" "$RT/err" && pass "missing provider fails at once without waiting for stdin" || fail "missing provider with open stdin: rc=$HANG_RC err=$(cat "$RT/err")"

echo "--- network consent (TL-17) ---"
run --provider libretranslate --url "$URL" --to en "مرحبا"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q -- "--allow-network" && pass "network provider refuses without consent and names --allow-network" || fail "consent refusal missing: rc=$RC err=$ERR"
[ "$(count_req)" = "0" ] && pass "no request is sent before consent" || fail "request sent without consent"
run --provider mymemory --to ar "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "needs your consent" && echo "$ERR" | grep -q "mymemory" && pass "MyMemory also requires consent and names the provider" || fail "mymemory consent: rc=$RC err=$ERR"

echo "--- LibreTranslate via --provider/--url/--allow-network ---"
run --provider libretranslate --url "$URL" --allow-network --to en "مرحبا"
[ "$RC" -eq 0 ] && [ "$OUT" = "EN<مرحبا>|en|ar" ] && pass "translates with auto-detected Arabic source: stdout '$OUT'" || fail "auto translate: rc=$RC out=$OUT err=$ERR"
if [ "$(count_req)" = "1" ] && python3 - "$RT/requests.jsonl" <<'PY'
import json, sys
line = open(sys.argv[1], encoding="utf-8").readline()
req = json.loads(line)
body = req["body"]
assert req["content_type"] == "application/json", req["content_type"]
assert body == {"q": "مرحبا", "source": "ar", "target": "en", "format": "text"}, body
PY
then
  pass "request is POST /translate JSON with q, source=ar, target=en, format=text"
else
  fail "request body mismatch: $(cat "$RT/requests.jsonl" 2>/dev/null)"
fi

echo "--- explicit source/target and swap direction ---"
run --provider libretranslate --url "$URL" --allow-network --from en --to ar "hello"
[ "$RC" -eq 0 ] && [ "$OUT" = "EN<hello>|ar|en" ] && pass "explicit --from en --to ar overrides auto detection" || fail "explicit direction: rc=$RC out=$OUT err=$ERR"

echo "--- input validation ---"
BEFORE=$(count_req)
run --provider libretranslate --url "$URL" --allow-network --from en --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "both 'en'" && pass "same source and target is refused with a clear message" || fail "same language: rc=$RC err=$ERR"
run --provider libretranslate --url "$URL" --allow-network --to xx "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "unsupported language 'xx'" && pass "unknown target language is refused" || fail "unknown target: rc=$RC err=$ERR"
run --provider libretranslate --url "$URL" --allow-network --from xx --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "unsupported language 'xx'" && pass "unknown source language is refused" || fail "unknown source: rc=$RC err=$ERR"
run --provider libretranslate --url "$URL" --allow-network --to en "12345 !!!"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "could not detect" && pass "text without Arabic/Latin letters needs --from (no guessing)" || fail "undetected: rc=$RC err=$ERR"
run --provider libretranslate --url "$URL" --allow-network --to en "   "
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "no text to translate" && pass "blank input is refused" || fail "blank: rc=$RC err=$ERR"
[ "$(count_req)" = "$BEFORE" ] && pass "validation errors send no request" || fail "validation error reached the server"

echo "--- endpoint rules (TL-18) ---"
run --provider libretranslate --url "http://example.com" --allow-network --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "localhost" && pass "plain http:// to a remote host is refused (https only)" || fail "remote http: rc=$RC err=$ERR"
BEFORE=$(count_req)
run --provider libretranslate --url "$URL/redir" --allow-network --from ar --to en "مرحبا"
if [ "$RC" -ne 0 ] && echo "$ERR" | grep -q "HTTP 302"; then
  pass "redirects are not followed: 302 is reported as a provider error"
else
  fail "redirect handling: rc=$RC err=$ERR"
fi
if [ "$(count_req)" = "$((BEFORE + 1))" ] && tail -1 "$RT/requests.jsonl" | grep -q '"path": "/redir/translate"'; then
  pass "redirect target never received a request"
else
  fail "redirect request log unexpected: $(tail -1 "$RT/requests.jsonl" 2>/dev/null)"
fi
run --provider libretranslate --url "https://user:pass@translate.example" --allow-network --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "server URL" && pass "URL with credentials is refused" || fail "credential url: rc=$RC err=$ERR"
run --provider libretranslate --allow-network --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "libretranslate_url" && pass "libretranslate without URL reports the missing setting" || fail "missing url: rc=$RC err=$ERR"
run --provider notaprovider --to en "hello"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "unknown translation provider 'notaprovider'" && pass "unknown provider id is refused" || fail "unknown provider: rc=$RC err=$ERR"

echo "--- provider list and availability checks ---"
run --list-providers
LIST_OK=1
for ROW in $'mymemory\tMyMemory\tkeyless' $'google\tGoogle\tkeyless' $'microsoft\tMicrosoft\tkeyless' $'deepl\tDeepL\tkeyless' $'yandex\tYandex\tkeyless' $'apertium\tApertium\tkeyless' $'lingva\tLingva\tkeyless' $'mozhi\tMozhi\tkeyless' $'duckduckgo\tDuckDuckGo\tkeyless' $'reverso\tReverso\tkeyless' $'libre\tLibre\tkeyless' $'libretranslate\tLibreTranslate\tneeds-url'; do
  echo "$OUT" | grep -qxF "$ROW" || LIST_OK=0
done
[ "$RC" -eq 0 ] && [ "$LIST_OK" = "1" ] && echo "$OUT" | grep -q "^VKBD translate providers count=12$" && pass "--list-providers lists all 12 free/keyless providers (LibreTranslate needs a URL)" || fail "list providers: rc=$RC out=$OUT err=$ERR"
run --provider GOOGLE --from ar --to en "مرحبا"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q -- "--allow-network" && pass "--provider is trimmed/lowercased (GOOGLE matches google)" || fail "provider case: rc=$RC err=$ERR"
run --check-provider --provider libretranslate --url "$URL"
[ "$RC" -eq 0 ] && echo "$OUT" | grep -q $'^libretranslate\tavailable$' && echo "$OUT" | grep -q "^VKBD translate check providers=1 available=1 unavailable=0$" && pass "--check-provider probes the configured provider URL and reports availability" || fail "check libretranslate: rc=$RC out=$OUT err=$ERR"
run --check-provider --provider libretranslate
[ "$RC" -ne 0 ] && echo "$OUT" | grep -q $'^libretranslate\tunavailable\t' && echo "$OUT" | grep -q "libretranslate_url" && pass "a provider missing its server URL is reported unavailable with the reason" || fail "check missing url: rc=$RC out=$OUT err=$ERR"
run --check-provider --provider notaprovider
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "unknown translation provider 'notaprovider'" && pass "--check-provider refuses an unknown provider id" || fail "check unknown: rc=$RC out=$OUT err=$ERR"

echo "--- provider errors (TL-15/TL-19) ---"
run --provider libretranslate --url "$URL" --allow-network --from ar --to en "boom"
[ "$RC" -ne 0 ] && echo "$ERR" | grep -q "HTTP 400" && echo "$ERR" | grep -q "bad input" && pass "server error status and message are shown" || fail "server error: rc=$RC err=$ERR"

echo "--- stdin input and JSON output ---"
OUT=$(printf 'نص من لوحة' | "$BIN" translate --provider libretranslate --url "$URL" --allow-network --to en 2>"$RT/err")
RC=$?
[ "$RC" -eq 0 ] && [ "$OUT" = "EN<نص من لوحة>|en|ar" ] && pass "reads the text from stdin when no argument is given" || fail "stdin: rc=$RC out=$OUT err=$(cat "$RT/err")"
run --provider libretranslate --url "$URL" --allow-network --to en --json "مرحبا"
if [ "$RC" -eq 0 ] && python3 - "$OUT" <<'PY'
import json, sys
obj = json.loads(sys.argv[1])
assert obj == {"text": "EN<مرحبا>|en|ar", "source": "ar", "target": "en", "provider": "libretranslate"}, obj
PY
then
  pass "--json prints text, source, target and provider"
else
  fail "--json output: rc=$RC out=$OUT err=$ERR"
fi

echo "--- config file flow (provider, URL, consent, target) ---"
mkdir -p "$RT/config/kibo"
cat >"$RT/config/kibo/config.json" <<JSON
{
  "translation": {
    "provider": "libretranslate",
    "libretranslate_url": "$URL",
    "source": "auto",
    "target": "ar",
    "network_consent": true
  }
}
JSON
OUT=$("$BIN" translate "hello" 2>"$RT/err")
RC=$?
[ "$RC" -eq 0 ] && [ "$OUT" = "EN<hello>|ar|en" ] && pass "config.json selects provider, URL, target and persistent consent" || fail "config flow: rc=$RC out=$OUT err=$(cat "$RT/err")"
rm -f "$RT/config/kibo/config.json"

echo "--- doctor reports translation honestly ---"
DOCTOR=$("$BIN" doctor 2>/dev/null)
echo "$DOCTOR" | grep -q "^translation .* partial .*no local engine" && pass "doctor shows translation partial: CLI server providers, no local engine or panel" || fail "doctor translation line: $(echo "$DOCTOR" | grep translation)"

echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
[ "$FAIL" = "0" ]

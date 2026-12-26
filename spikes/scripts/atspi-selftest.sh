#!/usr/bin/env bash
# Kibo Phase 0 spike S7 self-test: AT-SPI focus events and password detection.
# Runs inside the WSL Ubuntu session. Uses a private D-Bus session, a private
# XDG_RUNTIME_DIR and Xvfb display :93.
set -u

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SPIKE_DIR="$ROOT/spikes"
LOG_DIR="$ROOT/docs/verification/xvfb"
mkdir -p "$LOG_DIR"
MAIN_LOG="$LOG_DIR/atspi-selftest.log"
BIN="${KIBO_ATSPI_BIN:-$HOME/kibo-target-atspi/debug/kibo-atspi}"
WATCH_SECONDS="${KIBO_ATSPI_SECONDS:-8}"
DISPLAY_NUM=93

if [ -z "${KIBO_ATSPI_IN_SESSION:-}" ]; then
  export KIBO_ATSPI_IN_SESSION=1
  exec dbus-run-session -- bash "$0" "$@"
fi

WORK=$(mktemp -d /tmp/kibo-atspi.XXXXXX)
export XDG_RUNTIME_DIR=/tmp/kibo-rt-atspi
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"

PIDS=()
cleanup() {
  for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; done
  sleep 0.3
  for p in "${PIDS[@]:-}"; do kill -9 "$p" 2>/dev/null; done
  pkill -f "$XDG_RUNTIME_DIR/at-spi/bus" 2>/dev/null
  rm -rf "$WORK"
}
trap cleanup EXIT

{
  echo "=== Kibo Phase 0 S7 AT-SPI self-test ==="
  echo "date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "uname: $(uname -srm)"
  echo "gtk: $(pkg-config --modversion gtk4 2>/dev/null || echo unknown)"
  echo "at-spi2-core: $(dpkg-query -W -f='${Version}' at-spi2-core 2>/dev/null || echo unknown)"
  echo "binary: $BIN"
  echo "session bus: $DBUS_SESSION_BUS_ADDRESS"

  if [ ! -x "$BIN" ]; then
    echo "RESULT: FAIL (binary missing: $BIN)"
    exit 2
  fi

  Xvfb ":$DISPLAY_NUM" -screen 0 1024x768x24 -nolisten tcp >"$WORK/xvfb.log" 2>&1 &
  PIDS+=($!)
  sleep 1
  export DISPLAY=":$DISPLAY_NUM"
  export NO_AT_BRIDGE=0

  openbox >"$WORK/openbox.log" 2>&1 &
  PIDS+=($!)
  sleep 0.5

  /usr/libexec/at-spi-bus-launcher --launch-immediately >"$WORK/atspi-launcher.log" 2>&1 &
  PIDS+=($!)
  sleep 1

  echo "--- enabling org.a11y.Status ---"
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled "<true>" 2>&1
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status ScreenReaderEnabled "<true>" 2>&1
  echo "a11y bus: $(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.a11y.Bus.GetAddress 2>&1)"
  echo "IsEnabled: $(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Get org.a11y.Status IsEnabled 2>&1)"

  echo "--- starting watcher ---"
  "$BIN" --watch --seconds "$WATCH_SECONDS" --debug >"$WORK/watcher.out" 2>&1 &
  WATCHER_PID=$!
  PIDS+=($WATCHER_PID)
  sleep 1

  echo "--- starting GTK4 test form ---"
  GTK_A11Y=atspi timeout 20 python3 "$SPIKE_DIR/harness/python/atspi_form.py" >"$WORK/form.out" 2>&1 &
  FORM_PID=$!
  PIDS+=($FORM_PID)
  wait "$FORM_PID" 2>/dev/null
  echo "form exit: $?"
  echo "--- form markers ---"
  cat "$WORK/form.out"

  echo "--- waiting for watcher ---"
  wait "$WATCHER_PID" 2>/dev/null
  echo "watcher exit: $?"

  echo "--- watcher output ---"
  cat "$WORK/watcher.out"

  SUMMARY=$(grep '^SUMMARY ' "$WORK/watcher.out" | tail -1)
  FOCUS_LINES=$(grep -c 'FOCUS role=' "$WORK/watcher.out")
  # GTK4 exposes GtkEntry with the "text" role and GtkPasswordEntry with "password text".
  NORMAL_FOCUS=$(grep -c 'FOCUS role=text editable=true password=false' "$WORK/watcher.out")
  PASSWORD_FOCUS=$(grep -c 'FOCUS role=password text editable=true password=true' "$WORK/watcher.out")
  # Privacy check: the watcher output must never contain widget labels or text content.
  LEAKED=$(grep -c 'Normal entry\|Password entry\|Plain button' "$WORK/watcher.out")
  echo "checks: focus_lines=$FOCUS_LINES normal_entry_focus=$NORMAL_FOCUS password_focus=$PASSWORD_FOCUS leaked_names=$LEAKED"
  echo "summary: $SUMMARY"

  OK=1
  [ "$FOCUS_LINES" -ge 2 ] || { echo "FAIL: expected focus events for normal and password entries"; OK=0; }
  [ "$NORMAL_FOCUS" -ge 1 ] || { echo "FAIL: no focus event on the normal entry (role=text editable=true password=false)"; OK=0; }
  [ "$PASSWORD_FOCUS" -ge 1 ] || { echo "FAIL: no focus event detected on password field (role=password text)"; OK=0; }
  [ "$LEAKED" -eq 0 ] || { echo "FAIL: watcher output contains accessible names/labels"; OK=0; }

  if [ "$OK" = 1 ]; then
    echo "RESULT: PASS"
  else
    echo "RESULT: FAIL"
    echo "--- at-spi launcher log ---"
    cat "$WORK/atspi-launcher.log" 2>/dev/null | tail -20
  fi
} 2>&1 | tee "$MAIN_LOG"
status=${PIPESTATUS[0]}
exit "$status"

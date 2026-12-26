#!/usr/bin/env bash
# S8 tray spike self-test. Runs on a private session bus (dbus-run-session) so
# the host desktop's real StatusNotifierWatcher cannot interfere.
# Usage (inside WSL): bash spikes/scripts/sni-selftest.sh
set -u
source "$HOME/.cargo/env" 2>/dev/null || true

REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/kibo-target-sni}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
cd "$REPO/spikes" || exit 1

echo "=== building kibo-sni (debug) ==="
cargo build -p kibo-sni 2>&1 || exit 1

BIN="$CARGO_TARGET_DIR/debug/kibo-sni"
OUT="$REPO/docs/verification/wsl-sway/sni-selftest.log"
mkdir -p "$(dirname "$OUT")"
{
  echo "# S8 tray spike self-test — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# env: $(uname -sr) | $(. /etc/os-release; echo "$PRETTY_NAME") | dbus-daemon $(dbus-daemon --version | head -1 | awk '{print $3}') | ksni 0.4.0 | zbus 6"
  echo "# note: the watcher in this test is a MOCK host served in-process, not a real desktop panel."
  echo "# command: dbus-run-session -- $BIN --self-test"
  dbus-run-session -- "$BIN" --self-test
  echo "# exit code: $?"
} 2>&1 | tee "$OUT"
grep -q "S8 self-test: PASS" "$OUT"

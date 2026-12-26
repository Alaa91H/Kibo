#!/usr/bin/env bash
# Build, unit-test and lint the S8 tray spike, then run the self-test.
set -u
source "$HOME/.cargo/env" 2>/dev/null || true
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/kibo-target-sni}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
cd "$REPO/spikes" || exit 1
echo "=== cargo test -p kibo-sni ==="
cargo test -p kibo-sni 2>&1 | tail -20
echo "=== cargo clippy -p kibo-sni ==="
cargo clippy -p kibo-sni --all-targets -- -D warnings 2>&1 | tail -25
echo "=== self-test ==="
bash "$REPO/spikes/scripts/sni-selftest.sh"

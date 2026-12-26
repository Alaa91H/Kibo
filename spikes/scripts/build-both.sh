#!/usr/bin/env bash
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_BUILD_JOBS=4
echo "=== build kibo-inject ==="
CARGO_TARGET_DIR="$HOME/kibo-target-inject" cargo build -p kibo-inject 2>&1 | grep -E "^(error|warning)" -A6 | head -40
echo "=== build kibo-overlay ==="
CARGO_TARGET_DIR="$HOME/kibo-target-overlay" cargo build -p kibo-overlay 2>&1 | grep -E "^(error|warning)" -A8 | head -60
echo "=== build done ==="
ls -la "$HOME/kibo-target-inject/debug/kibo-inject" "$HOME/kibo-target-overlay/debug/kibo-overlay" 2>&1

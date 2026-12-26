#!/usr/bin/env bash
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_BUILD_JOBS=4
CARGO_TARGET_DIR="$HOME/kibo-target-overlay" cargo build -p kibo-overlay 2>&1 | grep -E "^(error|warning)" -A6 | head -30
bash "./spike-wlroots-overlay.sh"

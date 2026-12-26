#!/usr/bin/env bash
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_TARGET_DIR="$HOME/kibo-target-overlay"
export CARGO_BUILD_JOBS=4
cargo build -p kibo-overlay "$@" 2>&1 | grep -E "^(error|warning)" -A18 | head -80

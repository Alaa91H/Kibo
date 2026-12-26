#!/usr/bin/env bash
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_TARGET_DIR="$HOME/kibo-target-inject"
export CARGO_BUILD_JOBS=4
cargo build -p kibo-inject "$@" 2>&1 | grep -E "^(error|warning: unused|  -->|help: |note: )" -A0 | head -80

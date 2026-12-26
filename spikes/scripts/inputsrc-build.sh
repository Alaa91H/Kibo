#!/usr/bin/env bash
# Build + lint kibo-inputsrc in WSL. Binary: $HOME/kibo-target-inputsrc/debug/kibo-inputsrc
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_TARGET_DIR="$HOME/kibo-target-inputsrc"
export CARGO_BUILD_JOBS=2
cargo build -p kibo-inputsrc 2>&1 | tail -3
cargo clippy -p kibo-inputsrc --all-targets 2>&1 | tail -3

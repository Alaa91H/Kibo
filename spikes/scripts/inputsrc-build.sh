#!/usr/bin/env bash
# Build + lint inputsrc in WSL. Binary: $HOME/spike-target-inputsrc/debug/inputsrc
source "$HOME/.cargo/env" 2>/dev/null || true
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
export CARGO_TARGET_DIR="$HOME/spike-target-inputsrc"
export CARGO_BUILD_JOBS=2
cargo build -p inputsrc 2>&1 | tail -3
cargo clippy -p inputsrc --all-targets 2>&1 | tail -3

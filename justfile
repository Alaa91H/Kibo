# Kibo development commands (Linux / WSL2, run from the repository root)

# List available recipes
default:
    @just --list

# Format the Phase 0 spikes and the product workspace
fmt:
    cargo fmt --manifest-path spikes/Cargo.toml --all
    cargo fmt --all

# Full check: formatting, Clippy with warnings denied, unit tests (spikes + product)
check:
    bash scripts/check-spikes.sh
    bash scripts/check-product.sh

# End-to-end suites (need the prepared WSL2 environment: Sway, Xvfb, Openbox, helpers)
test-m1-sway:
    bash scripts/test-m1-sway.sh

test-m1-x11:
    bash scripts/test-m1-x11.sh

test-translate:
    bash scripts/test-translate.sh

# Build selected spike crates (each crate uses its own target directory)
build *crates:
    #!/usr/bin/env bash
    set -euo pipefail
    get() { echo "$HOME/kibo-target-${1#kibo-}"; }
    list="{{crates}}"; [ -z "$list" ] && list="kibo-probe kibo-inject kibo-overlay kibo-sni kibo-clip kibo-inputsrc kibo-atspi"
    for c in $list; do
      echo "== build $c =="
      CARGO_TARGET_DIR="$(get "$c")" cargo build --manifest-path spikes/Cargo.toml -p "$c"
    done

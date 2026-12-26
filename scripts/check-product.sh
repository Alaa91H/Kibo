#!/usr/bin/env bash
# Kibo product workspace — format, lint and test (run inside WSL Ubuntu).
set -u
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/kibo-target-product}"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
cd "$ROOT" || exit 1

echo "=== rustc / cargo ==="
rustc --version
cargo --version

echo "=== cargo fmt --check ==="
cargo fmt --all -- --check
FMT=$?
echo "fmt exit: $FMT"

FAIL=0
echo ""
echo "=== clippy: kibo workspace ==="
cargo clippy --workspace --all-targets -- -D warnings 2>&1 | tail -25
RC=${PIPESTATUS[0]}
echo "clippy exit: $RC"
[ "$RC" -ne 0 ] && FAIL=1

echo "=== test: kibo workspace ==="
TEST_LOG=$(mktemp)
cargo test --workspace 2>&1 | tee "$TEST_LOG" | tail -45
RC=${PIPESTATUS[0]}
echo "--- test result lines ---"
grep 'test result' "$TEST_LOG"
rm -f "$TEST_LOG"
echo "test exit: $RC"
[ "$RC" -ne 0 ] && FAIL=1

echo "=== build: kibo-app ==="
cargo build -p kibo-app 2>&1 | tail -5
RC=${PIPESTATUS[0]}
echo "build exit: $RC"
[ "$RC" -ne 0 ] && FAIL=1

echo ""
echo "=== SUMMARY: fmt=$FMT clippy+test+build_fail=$FAIL ==="
[ "$FMT" -eq 0 ] && [ "$FAIL" -eq 0 ]

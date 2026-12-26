#!/usr/bin/env bash
# Kibo Phase 0 — format, lint and test every spike crate (run inside WSL Ubuntu).
set -u
SPIKES=$(cd "$(dirname "${BASH_SOURCE[0]}")/../spikes" && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
cd "$SPIKES" || exit 1

echo "=== rustc / cargo ==="
rustc --version
cargo --version

echo "=== cargo fmt --check ==="
cargo fmt --all -- --check
FMT=$?
echo "fmt exit: $FMT"

FAIL=0
for crate in kibo-probe kibo-inject kibo-overlay kibo-sni kibo-clip kibo-inputsrc kibo-atspi; do
  TARGET="$HOME/kibo-target-${crate#kibo-}"
  echo ""
  echo "=== clippy: $crate ==="
  CARGO_TARGET_DIR="$TARGET" cargo clippy -p "$crate" --all-targets -- -D warnings 2>&1 | tail -25
  RC=${PIPESTATUS[0]}
  echo "clippy $crate exit: $RC"
  [ "$RC" -ne 0 ] && FAIL=1
  echo "=== test: $crate ==="
  CARGO_TARGET_DIR="$TARGET" cargo test -p "$crate" 2>&1 | tail -20
  RC=${PIPESTATUS[0]}
  echo "test $crate exit: $RC"
  [ "$RC" -ne 0 ] && FAIL=1
done

echo ""
echo "=== SUMMARY: fmt=$FMT clippy+test_fail=$FAIL ==="
[ "$FMT" -eq 0 ] && [ "$FAIL" -eq 0 ]

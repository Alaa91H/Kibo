#!/usr/bin/env bash
# Build the Kibo release binary with the private-library runpath used by all
# native packages and the user install script.
#
# Versioning is tag-only: when GITHUB_REF_NAME is a v* tag (CI) or HEAD has an
# exact v* tag, scripts/set-version.sh updates Cargo.toml and Cargo.lock first.
# Untagged builds keep the 0.0.0 placeholder. Prints the derived version.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG=""
if [[ -n "${GITHUB_REF_NAME:-}" && "${GITHUB_REF_NAME}" == v* ]]; then
  TAG="$GITHUB_REF_NAME"
else
  TAG="$(git -C "$ROOT" describe --tags --exact-match --match 'v*' 2>/dev/null || true)"
fi

if [[ -n "$TAG" ]]; then
  VERSION="$(bash "$ROOT/scripts/set-version.sh" "$TAG")"
else
  VERSION="0.0.0"
fi

export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-Wl,-rpath,\$ORIGIN/../lib/kibo"
cargo build --manifest-path "$ROOT/Cargo.toml" --release --locked -p kibo-app
printf '%s\n' "$VERSION"

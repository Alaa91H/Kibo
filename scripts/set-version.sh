#!/usr/bin/env bash
# Set the workspace package version from a release tag (vMAJOR.MINOR.PATCH).
# Usage: scripts/set-version.sh TAG [CARGO_TOML]
# Prints the derived version (without the leading v) on success.
# Updates [workspace.package].version in Cargo.toml and all workspace crate
# entries in the sibling Cargo.lock so locked builds stay consistent.
set -euo pipefail

TAG="${1:?usage: $0 TAG [CARGO_TOML]}"
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
MANIFEST="${2:-$ROOT/Cargo.toml}"
LOCK="${KIBO_CARGO_LOCK:-$(dirname "$MANIFEST")/Cargo.lock}"

VERSION="${TAG#v}"
if [ "$TAG" = "$VERSION" ]; then
  echo "tag must start with 'v': $TAG" >&2
  exit 1
fi
if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$ ]]; then
  echo "tag must look like vMAJOR.MINOR.PATCH: $TAG" >&2
  exit 1
fi

TMP_MANIFEST="${MANIFEST}.tmp.$$"
TMP_LOCK="${LOCK}.tmp.$$"
cleanup() {
  rm -f "$TMP_MANIFEST" "$TMP_LOCK"
}
trap cleanup EXIT

awk -v version="$VERSION" '
  /^\[/ { in_section = ($0 ~ /^\[workspace\.package\][[:space:]]*$/) }
  in_section && !changed && /^version = "/ {
    sub(/^version = "[^"]*"/, "version = \"" version "\"")
    changed = 1
  }
  { print }
  END {
    if (!changed) {
      print "workspace.package version field not found" > "/dev/stderr"
      exit 1
    }
  }
' "$MANIFEST" > "$TMP_MANIFEST" || exit 1

if [ -f "$LOCK" ]; then
  awk -v version="$VERSION" '
    function emit(   i, is_ws, got) {
      if (n > 0) {
        is_ws = 0
        for (i = 1; i <= n; i++) {
          if (lines[i] == "name = \"desktop\"" || lines[i] == "name = \"domain\"" ||
              lines[i] == "name = \"engine\"" || lines[i] == "name = \"platform\"") {
            is_ws = 1
          }
        }
        if (is_ws) {
          got = 0
          for (i = 1; i <= n; i++) {
            if (!got && lines[i] ~ /^version = "/) {
              sub(/^version = "[^"]*"/, "version = \"" version "\"", lines[i])
              got = 1
              changed++
            }
          }
        }
        for (i = 1; i <= n; i++) print lines[i]
      }
      n = 0
    }
    $0 == "[[package]]" { emit(); lines[++n] = $0; next }
    { lines[++n] = $0 }
    END {
      emit()
      if (changed == 0) {
        print "workspace package entries not found in Cargo.lock" > "/dev/stderr"
        exit 1
      }
    }
  ' "$LOCK" > "$TMP_LOCK" || exit 1
fi

mv "$TMP_MANIFEST" "$MANIFEST"
if [ -f "$LOCK" ]; then
  mv "$TMP_LOCK" "$LOCK"
fi
trap - EXIT
echo "$VERSION"

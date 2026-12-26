#!/usr/bin/env bash
# Set the workspace package version from a release tag (vMAJOR.MINOR.PATCH).
# Usage: scripts/set-version.sh TAG [CARGO_TOML]
# Prints the derived version (without the leading v) on success.
set -euo pipefail

TAG="${1:?usage: $0 TAG [CARGO_TOML]}"
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
MANIFEST="${2:-$ROOT/Cargo.toml}"

VERSION="${TAG#v}"
if [ "$TAG" = "$VERSION" ]; then
  echo "tag must start with 'v': $TAG" >&2
  exit 1
fi
if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$ ]]; then
  echo "tag must look like vMAJOR.MINOR.PATCH: $TAG" >&2
  exit 1
fi

python3 - "$MANIFEST" "$VERSION" <<'PY'
import pathlib
import re
import sys

path = pathlib.Path(sys.argv[1])
version = sys.argv[2]
text = path.read_text(encoding="utf-8")
pattern = r'(?ms)(^\[workspace\.package\]\n(?:[^\[\n][^\n]*\n)*?version = ")[^"]*(")'
updated, count = re.subn(pattern, lambda m: m.group(1) + version + m.group(2), text, count=1)
if count != 1:
    sys.exit("workspace.package version field not found")
path.write_text(updated, encoding="utf-8")
PY

echo "$VERSION"

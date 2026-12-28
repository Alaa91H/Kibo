#!/usr/bin/env bash
# Set the workspace package version from a release tag (vMAJOR.MINOR.PATCH).
# Usage: scripts/set-version.sh TAG [CARGO_TOML]
# Prints the derived version (without the leading v) on success.
# Updates [workspace.package].version in Cargo.toml and the kibo-* package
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

python3 - "$MANIFEST" "$LOCK" "$VERSION" <<'PY'
import pathlib
import re
import sys

manifest_path = pathlib.Path(sys.argv[1])
lock_path = pathlib.Path(sys.argv[2])
version = sys.argv[3]

text = manifest_path.read_text(encoding="utf-8")
pattern = r'(?ms)(^\[workspace\.package\]\n(?:[^\[\n][^\n]*\n)*?version = ")[^"]*(")'
updated, count = re.subn(pattern, lambda m: m.group(1) + version + m.group(2), text, count=1)
if count != 1:
    sys.exit("workspace.package version field not found")
manifest_path.write_text(updated, encoding="utf-8")

if lock_path.is_file():
    lock = lock_path.read_text(encoding="utf-8")
    blocks = re.split(r'(?m)(?=^\[\[package\]\]\s*$)', lock)
    changed = 0
    for i, block in enumerate(blocks):
        if re.search(r'(?m)^name = "(kibo-app|kibo-core|kibo-platform)"$', block):
            new_block, n = re.subn(
                r'(?m)^version = "[^"]*"$',
                f'version = "{version}"',
                block,
                count=1,
            )
            if n == 1:
                blocks[i] = new_block
                changed += 1
    if changed == 0:
        sys.exit("kibo workspace package entries not found in Cargo.lock")
    lock_path.write_text("".join(blocks), encoding="utf-8")
PY

echo "$VERSION"

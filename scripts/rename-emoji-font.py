#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Build the bundled color emoji font from upstream Noto Color Emoji.

The only change is the family and PostScript name inside the TrueType `name`
table ("Noto Color Emoji" -> "Color Emoji Font", same byte length), so the
bundled font has a neutral family name and cannot collide with an older system
Noto Color Emoji.

Usage:
    scripts/rename-emoji-font.py NotoColorEmoji-Regular.ttf \
        data/fonts/ColorEmojiFont-Regular.ttf

Upstream Noto Color Emoji 2.055 COLRv1/SVG file:
https://github.com/googlefonts/noto-emoji (SIL OFL 1.1; see data/fonts/OFL.txt).
"""

import hashlib
import struct
import sys
from pathlib import Path

RENAMES = (
    ("Noto Color Emoji", "Color Emoji Font"),
    ("NotoColorEmoji", "ColorEmojiFont"),
)


def name_table(data: bytes) -> tuple[int, int]:
    count = struct.unpack(">H", data[4:6])[0]
    for index in range(count):
        entry = 12 + index * 16
        tag = data[entry : entry + 4]
        if tag == b"name":
            _checksum, offset, length = struct.unpack(">III", data[entry + 8 : entry + 20])
            return offset, length
    raise SystemExit("input font has no name table")


def main() -> int:
    if len(sys.argv) != 3:
        raise SystemExit(f"usage: {sys.argv[0]} INPUT.ttf OUTPUT.ttf")
    source = Path(sys.argv[1])
    target = Path(sys.argv[2])
    data = bytearray(source.read_bytes())
    if not (data.startswith(b"\x00\x01\x00\x00") or data.startswith(b"true")):
        raise SystemExit(f"{source} is not a TrueType font")
    offset, length = name_table(data)
    region = bytes(data[offset : offset + length])
    for old, new in RENAMES:
        old_bytes = old.encode("utf-16-be")
        new_bytes = new.encode("utf-16-be")
        if len(old_bytes) != len(new_bytes):
            raise SystemExit("replacement must keep the same byte length")
        occurrences = region.count(old_bytes)
        if occurrences == 0:
            raise SystemExit(f"name table does not contain {old!r}")
        region = region.replace(old_bytes, new_bytes)
    data[offset : offset + length] = region
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()
    print(f"wrote {target} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

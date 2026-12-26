#!/usr/bin/env python3
"""Print the three S2 test strings exactly as written in PROMPT.md (one per line)."""
import re
import sys

path = sys.argv[1]
text = open(path, encoding="utf-8").read()
lines = [line for line in text.splitlines() if line.startswith("| S2 |")]
if not lines:
    raise SystemExit("S2 row not found in prompt")
codes = re.findall(r"`([^`]+)`", lines[0])
for item in codes[:3]:
    sys.stdout.buffer.write(item.encode("utf-8") + b"\n")

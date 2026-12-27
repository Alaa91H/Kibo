#!/usr/bin/env python3
"""Read the last KIBO geometry block from a kibo --test-io log.

Modes:
  meta                 -> xkb|layout_name|shift|width|height
  page                 -> letters|symbols|emoji|clipboard|...
  edit                 -> select|terminal (text-editing panel modes)
  key <row> <col>      -> label|x|y
  find <label>         -> row|col|x|y  (first key with that label)
  button <name>        -> x|y
Exit code 1 when the requested entry is not in the last block.
"""
import re
import sys


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    log_path, mode = sys.argv[1], sys.argv[2]
    with open(log_path, encoding="utf-8", errors="replace") as handle:
        log = handle.read()
    parts = log.split("KIBO keys_begin")
    if len(parts) < 2:
        return 1
    block = "KIBO keys_begin" + parts[-1]
    meta = re.search(
        r'KIBO keys_begin layout=(\S+) layout_name="([^"]*)" shift=(\d) size=(\d+)x(\d+)',
        block,
    )
    keys = [
        (int(m.group(1)), int(m.group(2)), m.group(3), int(m.group(4)), int(m.group(5)))
        for m in re.finditer(
            r'KIBO key_geom row=(\d+) col=(\d+) label="((?:[^"\\]|\\.)*)" x=(-?\d+) y=(-?\d+)',
            block,
        )
    ]
    buttons = {
        m.group(1): (int(m.group(2)), int(m.group(3)))
        for m in re.finditer(r"KIBO button name=(\S+) x=(-?\d+) y=(-?\d+)", block)
    }

    page = re.search(r"KIBO page name=(\S+)", block)
    edit = re.search(r"KIBO edit mode select=(\d) terminal=(\d)", block)

    if mode == "meta":
        if not meta:
            return 1
        print("|".join(meta.groups()))
        return 0
    if mode == "page":
        if not page:
            return 1
        print(page.group(1))
        return 0
    if mode == "edit":
        if not edit:
            return 1
        print("|".join(edit.groups()))
        return 0
    if mode == "key" and len(sys.argv) >= 5:
        row, col = int(sys.argv[3]), int(sys.argv[4])
        for k_row, k_col, label, x, y in keys:
            if k_row == row and k_col == col:
                print(f"{label}|{x}|{y}")
                return 0
        return 1
    if mode == "find" and len(sys.argv) >= 4:
        want = sys.argv[3]
        for k_row, k_col, label, x, y in keys:
            if label == want:
                print(f"{k_row}|{k_col}|{x}|{y}")
                return 0
        return 1
    if mode == "button" and len(sys.argv) >= 4:
        xy = buttons.get(sys.argv[3])
        if not xy:
            return 1
        print(f"{xy[0]}|{xy[1]}")
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(main())

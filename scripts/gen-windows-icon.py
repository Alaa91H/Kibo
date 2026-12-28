#!/usr/bin/env python3
"""Generate packaging/windows/kibo.ico from the Kibo logo geometry (pure Python)."""

import math
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "packaging" / "windows" / "kibo.ico"
SIZES = [16, 24, 32, 48, 64, 128, 256]

WHITE = (255, 255, 255)
ORANGE = (246, 173, 85)
DARK = (26, 54, 93)
BG0 = (43, 108, 176)
BG1 = (26, 54, 93)

KEYS = [
    (x, y, 14, 12, 3, 1.0)
    for y in (30, 46)
    for x in (21, 39, 57, 75, 93)
] + [
    (21, 62, 14, 12, 3, 1.0),
    (39, 62, 14, 12, 3, 1.0),
    (57, 62, 50, 12, 3, 1.0),
    (21, 78, 86, 12, 3, 0.75),
]
CHECK = [(91, 94), (96, 99), (105, 89)]


def in_round_rect(x, y, rx, ry, w, h, r):
    if x < rx or y < ry or x > rx + w or y > ry + h:
        return False
    cx = min(max(x, rx + r), rx + w - r)
    cy = min(max(y, ry + r), ry + h - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def seg_dist(px, py, ax, ay, bx, by):
    vx = bx - ax
    vy = by - ay
    wx = px - ax
    wy = py - ay
    length2 = vx * vx + vy * vy
    t = 0.0 if length2 == 0 else max(0.0, min(1.0, (wx * vx + wy * vy) / length2))
    dx = px - (ax + t * vx)
    dy = py - (ay + t * vy)
    return math.hypot(dx, dy)


def sample(x, y):
    """Return (r, g, b, a) in 0..1 for a point in the 128-unit design space."""
    if not in_round_rect(x, y, 4, 4, 120, 120, 24):
        return None
    t = max(0.0, min(1.0, ((x - 4) + (y - 4)) / 240.0))
    r = (BG0[0] + (BG1[0] - BG0[0]) * t) / 255.0
    g = (BG0[1] + (BG1[1] - BG0[1]) * t) / 255.0
    b = (BG0[2] + (BG1[2] - BG0[2]) * t) / 255.0
    for rx, ry, w, h, rad, op in KEYS:
        if in_round_rect(x, y, rx, ry, w, h, rad):
            r += (1.0 - r) * op
            g += (1.0 - g) * op
            b += (1.0 - b) * op
    if (x - 98) ** 2 + (y - 94) ** 2 <= 16 * 16:
        r, g, b = ORANGE[0] / 255.0, ORANGE[1] / 255.0, ORANGE[2] / 255.0
    for (ax, ay), (bx, by) in zip(CHECK, CHECK[1:]):
        if seg_dist(x, y, ax, ay, bx, by) <= 2.0:
            r, g, b = DARK[0] / 255.0, DARK[1] / 255.0, DARK[2] / 255.0
            break
    return r, g, b, 1.0


def render_rgba(size):
    ss = 4 if size <= 64 else 3 if size <= 128 else 2
    inv = 128.0 / (size * ss)
    pixels = bytearray()
    for py in range(size):
        for px in range(size):
            ar = ag = ab = aa = 0.0
            for sy in range(ss):
                y = (py * ss + sy + 0.5) * inv
                for sx in range(ss):
                    x = (px * ss + sx + 0.5) * inv
                    s = sample(x, y)
                    if s is not None:
                        r, g, b, a = s
                        ar += r * a
                        ag += g * a
                        ab += b * a
                        aa += a
            n = ss * ss
            a = aa / n
            if aa > 0:
                r, g, b = ar / aa, ag / aa, ab / aa
            else:
                r = g = b = 0.0
            pixels += bytes(
                (
                    round(r * 255),
                    round(g * 255),
                    round(b * 255),
                    round(a * 255),
                )
            )
    return bytes(pixels)


def png_encode(size, rgba):
    raw = bytearray()
    stride = size * 4
    for y in range(size):
        raw.append(0)
        raw += rgba[y * stride : (y + 1) * stride]

    def chunk(tag, data):
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def dib_encode(size, rgba):
    header = struct.pack(
        "<IiiHHIIiiII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        size * size * 4,
        0,
        0,
        0,
        0,
    )
    xor = bytearray()
    for y in range(size - 1, -1, -1):
        row = rgba[y * size * 4 : (y + 1) * size * 4]
        for x in range(size):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            xor += bytes((b, g, r, a))
    mask_stride = ((size + 31) // 32) * 4
    mask = bytes(mask_stride * size)
    return header + bytes(xor) + mask


def main():
    images = []
    for size in SIZES:
        rgba = render_rgba(size)
        data = png_encode(size, rgba) if size == 256 else dib_encode(size, rgba)
        images.append((size, data))
        if "--preview" in sys.argv:
            Path(f"/tmp/kibo-icon-{size}.png").write_bytes(png_encode(size, rgba))
    offset = 6 + 16 * len(images)
    directory = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    for size, data in images:
        directory += struct.pack(
            "<BBBBHHII",
            0 if size >= 256 else size,
            0 if size >= 256 else size,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(bytes(directory) + b"".join(data for _, data in images))
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()

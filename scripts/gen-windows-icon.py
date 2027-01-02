#!/usr/bin/env python3
"""Generate the official Kibo app icons from one dark minimal keyboard design.

Pure Python (no Pillow or SVG tools): renders an anti-aliased 128-unit design
space into multi-size Windows ICO and macOS ICNS files, and can write preview
PNGs (--preview). The same geometry is mirrored in packaging/io.github.alaa91h.Kibo.svg
(Linux, Flatpak, AppImage, deb, rpm) and android/res/drawable/ic_launcher.xml.
"""

import math
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICO_OUT = ROOT / "packaging" / "windows" / "kibo.ico"
ICNS_OUT = ROOT / "packaging" / "macos" / "Kibo.icns"
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
ICNS_SIZES = [16, 32, 64, 128, 256, 512, 1024]
ICNS_TYPES = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
]

TILE_TOP = (31, 41, 55)  # #1f2937
TILE_BOTTOM = (8, 13, 22)  # #080d16
BORDER = (51, 65, 85)  # #334155
KEY_LIGHT = (241, 245, 249)  # #f1f5f9
KEY_ACCENT = (245, 158, 11)  # #f59e0b

TILE = (4.0, 4.0, 120.0, 120.0, 27.0)
KEY = 13.4
GAP_X = [21.3, 39.3, 57.3, 75.3, 93.3]
ROWS_Y = [38.6, 57.3, 76.0]
# (x, y, w, h, radius, colour)
KEYS = []
for _y in ROWS_Y[:2]:
    for _x in GAP_X:
        KEYS.append((_x, _y, KEY, KEY, 4.0, KEY_LIGHT))
for _x in GAP_X[:2]:
    KEYS.append((_x, ROWS_Y[2], KEY, KEY, 4.0, KEY_LIGHT))
KEYS.append((GAP_X[2], ROWS_Y[2], 128.0 - GAP_X[2] - GAP_X[0], KEY, 4.0, KEY_ACCENT))


def rounded_box_sdf(x, y, rx, ry, w, h, r):
    """Signed distance to a rounded rectangle (negative inside)."""
    cx = rx + w / 2.0
    cy = ry + h / 2.0
    qx = abs(x - cx) - (w / 2.0 - r)
    qy = abs(y - cy) - (h / 2.0 - r)
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0))
    inside = min(max(qx, qy), 0.0)
    return outside + inside - r


def mix(a, b, t):
    return a + (b - a) * t


def sample(x, y):
    """Return (r, g, b, a) in 0..1 for a point in the 128-unit design space."""
    d = rounded_box_sdf(x, y, *TILE)
    if d > 0.0:
        return None
    t = max(0.0, min(1.0, ((x - 4.0) + (y - 4.0)) / 240.0))
    r = mix(TILE_TOP[0], TILE_BOTTOM[0], t) / 255.0
    g = mix(TILE_TOP[1], TILE_BOTTOM[1], t) / 255.0
    b = mix(TILE_TOP[2], TILE_BOTTOM[2], t) / 255.0
    # Subtle 1.5-unit inner edge line around the tile.
    edge = max(0.0, min(1.0, (d + 1.5) / 1.5))
    r = mix(r, BORDER[0] / 255.0, edge)
    g = mix(g, BORDER[1] / 255.0, edge)
    b = mix(b, BORDER[2] / 255.0, edge)
    for rx, ry, w, h, rad, colour in KEYS:
        if rounded_box_sdf(x, y, rx, ry, w, h, rad) <= 0.0:
            r, g, b = colour[0] / 255.0, colour[1] / 255.0, colour[2] / 255.0
            break
    return r, g, b, 1.0


def supersample(size):
    if size <= 64:
        return 4
    if size <= 256:
        return 3
    if size <= 512:
        return 2
    return 1


def render_rgba(size):
    ss = supersample(size)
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


def ico_bytes(images):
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
    return bytes(directory) + b"".join(data for _, data in images)


def icns_bytes(pngs):
    chunks = bytearray()
    for kind, size in ICNS_TYPES:
        data = pngs[size]
        chunks += kind + struct.pack(">I", len(data) + 8) + data
    return b"icns" + struct.pack(">I", len(chunks) + 8) + bytes(chunks)


def main():
    sizes = sorted(set(ICO_SIZES) | set(ICNS_SIZES))
    pngs = {}
    rgba_by_size = {}
    for size in sizes:
        rgba = render_rgba(size)
        rgba_by_size[size] = rgba
        pngs[size] = png_encode(size, rgba)
        if "--preview" in sys.argv:
            Path(f"/tmp/kibo-icon-{size}.png").write_bytes(pngs[size])
    ico_images = [
        (size, pngs[size] if size >= 256 else dib_encode(size, rgba_by_size[size]))
        for size in ICO_SIZES
    ]
    ICO_OUT.parent.mkdir(parents=True, exist_ok=True)
    ICO_OUT.write_bytes(ico_bytes(ico_images))
    ICNS_OUT.parent.mkdir(parents=True, exist_ok=True)
    ICNS_OUT.write_bytes(icns_bytes(pngs))
    print(f"wrote {ICO_OUT} ({ICO_OUT.stat().st_size} bytes)")
    print(f"wrote {ICNS_OUT} ({ICNS_OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()

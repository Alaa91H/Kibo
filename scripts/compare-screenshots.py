#!/usr/bin/env python3
"""Compare two PNG screenshots and report the changed pixel share (KBoard K3).

Usage:
    python3 scripts/compare-screenshots.py A.png B.png [--threshold N]
        [--max-diff PERCENT] [--diff OUT.png]

The comparison is done on 8-bit non-interlaced RGB/RGBA/grey PNG files with
the standard library only (zlib + struct). A pixel counts as changed when any
colour channel differs by more than `--threshold` (0-255, default 0). The
script prints the size, changed pixel count/percent and changed bounding box,
writes an optional diff image (changed pixels red, unchanged dimmed) and
exits non-zero when the changed share exceeds `--max-diff` percent.

Exit codes: 0 within limit, 1 over limit, 2 usage or decode error.
"""
import argparse
import struct
import sys
import zlib

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def read_png(path):
    data = open(path, "rb").read()
    if not data.startswith(PNG_SIGNATURE):
        raise ValueError(f"{path}: not a PNG file")
    pos = len(PNG_SIGNATURE)
    width = height = bit_depth = color_type = interlace = None
    palette = None
    idat = bytearray()
    while pos + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            palette = [tuple(body[i:i + 3]) for i in range(0, len(body), 3)]
        elif kind == b"IDAT":
            idat.extend(body)
        elif kind == b"IEND":
            break
    if width is None or height is None:
        raise ValueError(f"{path}: missing IHDR")
    if bit_depth != 8 or interlace != 0:
        raise ValueError(f"{path}: only 8-bit non-interlaced PNG is supported")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color_type)
    if channels is None:
        raise ValueError(f"{path}: unsupported colour type {color_type}")
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    rows = []
    prev = bytearray(stride)
    at = 0
    for _ in range(height):
        filter_type = raw[at]
        at += 1
        line = bytearray(raw[at:at + stride])
        at += stride
        if filter_type == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif filter_type == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif filter_type == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif filter_type == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 0xFF
        elif filter_type != 0:
            raise ValueError(f"{path}: unknown PNG filter {filter_type}")
        rows.append(line)
        prev = line

    def pixel(row, x):
        if color_type == 6:
            return tuple(row[x * 4:x * 4 + 3])
        if color_type == 2:
            return tuple(row[x * 3:x * 3 + 3])
        if color_type == 0:
            v = row[x]
            return (v, v, v)
        if color_type == 4:
            v = row[x * 2]
            return (v, v, v)
        return palette[row[x]] if palette else (0, 0, 0)

    return width, height, (lambda x, y: pixel(rows[y], x))


def write_png(path, width, height, pixels):
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            raw.extend(pixels(x, y))
    def chunk(kind, body):
        crc = zlib.crc32(kind + body) & 0xFFFFFFFF
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)
    out = PNG_SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    open(path, "wb").write(out)


def compare(a_path, b_path, threshold=0):
    aw, ah, apix = read_png(a_path)
    bw, bh, bpix = read_png(b_path)
    if (aw, ah) != (bw, bh):
        raise ValueError(f"size mismatch: {aw}x{ah} vs {bw}x{bh}")
    width, height = aw, ah
    changed = 0
    min_x, min_y, max_x, max_y = width, height, -1, -1
    for y in range(height):
        for x in range(width):
            pa, pb = apix(x, y), bpix(x, y)
            if any(abs(c1 - c2) > threshold for c1, c2 in zip(pa, pb)):
                changed += 1
                min_x, min_y = min(min_x, x), min(min_y, y)
                max_x, max_y = max(max_x, x), max(max_y, y)
    bbox = None if changed == 0 else (min_x, min_y, max_x, max_y)
    def diff_pixel(x, y):
        if any(abs(c1 - c2) > threshold for c1, c2 in zip(apix(x, y), bpix(x, y))):
            return (255, 0, 0)
        r, g, b = apix(x, y)
        return ((r + 255) // 2 // 2, (g + 255) // 2 // 2, (b + 255) // 2 // 2)
    return width, height, changed, bbox, diff_pixel


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("a")
    parser.add_argument("b")
    parser.add_argument("--threshold", type=int, default=0)
    parser.add_argument("--max-diff", type=float, default=0.0)
    parser.add_argument("--diff")
    args = parser.parse_args()
    try:
        width, height, changed, bbox, diff_pixel = compare(args.a, args.b, args.threshold)
    except (OSError, ValueError, zlib.error) as err:
        print(f"compare-screenshots: {err}", file=sys.stderr)
        return 2
    total = width * height
    percent = 100.0 * changed / total if total else 0.0
    print(f"size={width}x{height} pixels={total} changed={changed} percent={percent:.3f}")
    print(f"bbox={bbox if bbox else 'none'}")
    if args.diff:
        write_png(args.diff, width, height, diff_pixel)
        print(f"diff={args.diff}")
    if percent > args.max_diff + 1e-9:
        print(f"FAIL: changed {percent:.3f}% exceeds {args.max_diff}%")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

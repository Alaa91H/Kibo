#!/usr/bin/env python3
"""Find the Kibo overlay (#1d4e5f background) in a screenshot and print its bounding box as JSON."""
import json
import sys

from PIL import Image

TARGET = (0x1D, 0x4E, 0x5F)
TOLERANCE = 12

path = sys.argv[1]
img = Image.open(path).convert("RGB")
width, height = img.size
data = img.load()

min_x, min_y = width, height
max_x, max_y = -1, -1
count = 0
for y in range(height):
    for x in range(width):
        r, g, b = data[x, y]
        if abs(r - TARGET[0]) <= TOLERANCE and abs(g - TARGET[1]) <= TOLERANCE and abs(b - TARGET[2]) <= TOLERANCE:
            count += 1
            if x < min_x:
                min_x = x
            if x > max_x:
                max_x = x
            if y < min_y:
                min_y = y
            if y > max_y:
                max_y = y

if count == 0:
    print(json.dumps({"found": False, "screen_width": width, "screen_height": height}))
else:
    print(
        json.dumps(
            {
                "found": True,
                "screen_width": width,
                "screen_height": height,
                "x": min_x,
                "y": min_y,
                "w": max_x - min_x + 1,
                "h": max_y - min_y + 1,
                "pixels": count,
            }
        )
    )

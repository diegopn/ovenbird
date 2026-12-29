#!/usr/bin/env python3
"""Create native installer and macOS icons from the shared Ovenbird PNGs."""
import argparse
import json
import shutil
import struct
import subprocess
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONFIG = json.loads((ROOT / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))


def png(size):
    return ROOT / f"data/icons/{size}x{size}/{CONFIG['app_id']}.png"


def paeth(a, b, c):
    p = a + b - c
    distances = [abs(p - a), abs(p - b), abs(p - c)]
    return [a, b, c][distances.index(min(distances))]


def dib(path):
    """Convert an 8-bit RGBA PNG to a 32-bit Windows icon bitmap."""
    data = path.read_bytes()
    width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", data[16:29])
    if depth != 8 or color != 6 or interlace:
        raise ValueError("Expected a non-interlaced RGBA PNG: " + str(path))
    chunks = []
    pos = 8
    while pos < len(data):
        length = struct.unpack_from(">I", data, pos)[0]
        kind = data[pos + 4:pos + 8]
        if kind == b"IDAT":
            chunks.append(data[pos + 8:pos + 8 + length])
        pos += length + 12
    raw = zlib.decompress(b"".join(chunks))
    stride = width * 4
    rows, previous = [], bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        mode = raw[start]
        row = bytearray(raw[start + 1:start + 1 + stride])
        for x in range(stride):
            a = row[x - 4] if x >= 4 else 0
            b = previous[x]
            c = previous[x - 4] if x >= 4 else 0
            predict = (0, a, b, (a + b) // 2, paeth(a, b, c))[mode]
            row[x] = (row[x] + predict) & 255
        rows.append(row)
        previous = row
    pixels = bytearray()
    mask = bytearray()
    mask_stride = ((width + 31) // 32) * 4
    for row in reversed(rows):
        bits = bytearray(mask_stride)
        for x in range(width):
            r, g, b, a = row[x * 4:x * 4 + 4]
            pixels.extend((b, g, r, a))
            if a == 0:
                bits[x // 8] |= 1 << (7 - x % 8)
        mask.extend(bits)
    header = struct.pack("<IiiHHIIiiII", 40, width, height * 2, 1, 32, 0,
                         len(pixels) + len(mask), 0, 0, 0, 0)
    return header + pixels + mask


def ico(target):
    images = [(32, dib(png(32))), (48, dib(png(48))), (256, png(256).read_bytes())]
    offset = 6 + 16 * len(images)
    result = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    for size, data in images:
        result.extend(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset))
        offset += len(data)
    for _, data in images:
        result.extend(data)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(result)


def iconset(target):
    target.mkdir(parents=True, exist_ok=True)
    for logical in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            size = logical * scale
            dest = target / (f"icon_{logical}x{logical}" + ("@2x" if scale == 2 else "") + ".png")
            source_size = min(CONFIG["icon_sizes"], key=lambda n: abs(n - size))
            if source_size == size:
                shutil.copyfile(png(source_size), dest)
            else:
                subprocess.run(["sips", "-z", str(size), str(size), str(png(source_size)),
                                "--out", str(dest)], check=True, stdout=subprocess.DEVNULL)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("format", choices=["ico", "iconset"])
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    {"ico": ico, "iconset": iconset}[args.format](args.target)

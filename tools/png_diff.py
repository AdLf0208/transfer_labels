#!/usr/bin/env python3
"""Count the pixels two PNGs disagree on inside a crop.

Usage: png_diff.py A.png B.png [--left F] [--top F] [--right F] [--bottom F]
                              [--tolerance N]

Crops both images the same way (each bound a fraction of the image, 0..1),
compares 8-bit non-interlaced PNGs pixel by pixel, and prints one line:

    diff=<pixels> total=<pixels> bbox=<x0,y0,x1,y1>

`diff` counts the pixels whose red, green, blue or alpha differs by more than
`tolerance` (default 4) in any channel; `bbox` is their bounding box in
whole-image pixels (-1,-1,-1,-1 when none differ). The e2e reads `diff=` to
assert that a label's billboard changes the picture and that two unlabelled
frames agree.
"""
import struct
import sys
import zlib

CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}


def decode(path):
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit("%s: not a PNG" % path)
    pos = 8
    idat = b""
    width = height = depth = kind = interlace = None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos:pos + 4])
        name = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if name == b"IHDR":
            width, height, depth, kind, _, _, interlace = struct.unpack(
                ">IIBBBBB", chunk
            )
            if depth != 8 or interlace != 0 or kind not in CHANNELS:
                raise SystemExit(
                    "%s: unsupported PNG (depth %s, colour %s, interlace %s)"
                    % (path, depth, kind, interlace)
                )
        elif name == b"IDAT":
            idat += chunk
        elif name == b"IEND":
            break
    channels = CHANNELS[kind]
    raw = zlib.decompress(idat)
    stride = width * channels
    rows = []
    prev = bytearray(stride)
    pos = 0
    for _ in range(height):
        filt = raw[pos]
        pos += 1
        line = bytearray(raw[pos:pos + stride])
        pos += stride
        if filt == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 255
        elif filt == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 255
        elif filt == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 255
        elif filt == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                if pa <= pb and pa <= pc:
                    best = a
                elif pb <= pc:
                    best = b
                else:
                    best = c
                line[i] = (line[i] + best) & 255
        elif filt != 0:
            raise SystemExit("%s: bad filter %s" % (path, filt))
        rows.append(bytes(line))
        prev = line
    return width, height, channels, rows


def pixel(rows, channels, x, y):
    row = rows[y]
    base = x * channels
    if channels == 1:
        v = row[base]
        return (v, v, v, 255)
    if channels == 2:
        v, a = row[base], row[base + 1]
        return (v, v, v, a)
    if channels == 3:
        return (row[base], row[base + 1], row[base + 2], 255)
    return (row[base], row[base + 1], row[base + 2], row[base + 3])


def main(argv):
    if len(argv) < 3:
        raise SystemExit(__doc__)
    first, second = argv[1], argv[2]
    options = {"left": 0.0, "top": 0.0, "right": 1.0, "bottom": 1.0, "tolerance": 4}
    rest = argv[3:]
    index = 0
    while index < len(rest):
        key = rest[index].lstrip("-")
        if key not in options or index + 1 >= len(rest):
            raise SystemExit("png_diff: unknown option %s" % rest[index])
        value = rest[index + 1]
        options[key] = int(value) if key == "tolerance" else float(value)
        index += 2
    width, height, ca, ra = decode(first)
    wb, hb, cb, rb = decode(second)
    if (width, height) != (wb, hb):
        raise SystemExit("png_diff: the images are different sizes")
    x0 = max(0, min(width, int(options["left"] * width)))
    x1 = max(0, min(width, int(options["right"] * width)))
    y0 = max(0, min(height, int(options["top"] * height)))
    y1 = max(0, min(height, int(options["bottom"] * height)))
    tolerance = options["tolerance"]
    diff = 0
    bx0 = by0 = 1 << 30
    bx1 = by1 = -1
    for y in range(y0, y1):
        for x in range(x0, x1):
            pa = pixel(ra, ca, x, y)
            pb = pixel(rb, cb, x, y)
            if any(abs(pa[k] - pb[k]) > tolerance for k in range(4)):
                diff += 1
                bx0 = min(bx0, x)
                by0 = min(by0, y)
                bx1 = max(bx1, x)
                by1 = max(by1, y)
    total = max(0, x1 - x0) * max(0, y1 - y0)
    bbox = "%d,%d,%d,%d" % (bx0, by0, bx1, by1) if diff else "-1,-1,-1,-1"
    print("diff=%d total=%d bbox=%s" % (diff, total, bbox))


if __name__ == "__main__":
    main(sys.argv)

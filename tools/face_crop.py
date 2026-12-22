#!/usr/bin/env python3
"""The screen rectangle of one block face, from the camera pose.

Usage: face_crop.py STATUS_JSON|- SCREENSHOT BLOCK_X BLOCK_Y BLOCK_Z FACE

`STATUS_JSON` is a `horizon-ctl status` reply (or `-` to read it from stdin):
its `yaw`, `pitch` and `player.position` are the camera. The screenshot
supplies the picture's size. `FACE` is one of west, east, north, south, up,
down, the face of the block at the given position.

The projection is the port's own rule, `Camera`/`Billboard::screen_rect` in
src/runtime.rs, mirrored here because the harness is a shell script with no
Rust to call: vertical field of view 70 (the game's default FOV setting),
the eye 1.62 above the player's feet (the camera's eye height), yaw 0 south
and 90 west, pitch positive down.

Prints the face's rectangle as crop fractions for png_diff.py on stdout:

    left top right bottom

and the same rectangle in pixels on stderr:

    face: x0 y0 x1 y1 of WxH
"""
import json
import math
import struct
import sys

# The game's defaults the harness never changes (horizon-client-render
# settings.rs `fov: 70.0`; camera.rs adds the eye height to the player's
# position).
FOV = 70.0
EYE_HEIGHT = 1.62
# A couple of pixels of slack for the interpolation between two ticks.
PAD = 2.0
NEAR = 0.05


def png_size(path):
    """The width and height of a PNG, from its IHDR alone."""
    with open(path, "rb") as handle:
        head = handle.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit("%s: not a PNG" % path)
    return struct.unpack(">II", head[16:24])


def face_corners(x, y, z, face):
    """The four corners of one face of the block at (x, y, z)."""
    if face == "west":
        return [(x, y, z), (x, y + 1, z), (x, y, z + 1), (x, y + 1, z + 1)]
    if face == "east":
        return [(x + 1, y, z), (x + 1, y + 1, z), (x + 1, y, z + 1), (x + 1, y + 1, z + 1)]
    if face == "north":
        return [(x, y, z), (x + 1, y, z), (x, y + 1, z), (x + 1, y + 1, z)]
    if face == "south":
        return [(x, y, z + 1), (x + 1, y, z + 1), (x, y + 1, z + 1), (x + 1, y + 1, z + 1)]
    if face == "down":
        return [(x, y, z), (x + 1, y, z), (x, y, z + 1), (x + 1, y, z + 1)]
    if face == "up":
        return [(x, y + 1, z), (x + 1, y + 1, z), (x, y + 1, z + 1), (x + 1, y + 1, z + 1)]
    raise SystemExit("face_crop: unknown face %r" % face)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]


def project(eye, yaw, pitch, point, width, height):
    """Where a world point lands on the picture, pixels, or None behind it."""
    yaw_r, pitch_r = math.radians(yaw), math.radians(pitch)
    forward = [
        -math.sin(yaw_r) * math.cos(pitch_r),
        -math.sin(pitch_r),
        math.cos(yaw_r) * math.cos(pitch_r),
    ]
    right = [-math.cos(yaw_r), 0.0, -math.sin(yaw_r)]
    up = cross(right, forward)
    delta = [point[axis] - eye[axis] for axis in range(3)]
    depth = dot(delta, forward)
    if depth <= NEAR:
        return None
    tan_y = math.tan(math.radians(FOV) / 2.0)
    ndc_x = dot(delta, right) / depth / (tan_y * width / height)
    ndc_y = dot(delta, up) / depth / tan_y
    return [(ndc_x + 1.0) / 2.0 * width, (1.0 - ndc_y) / 2.0 * height]


def main(argv):
    if len(argv) != 7:
        raise SystemExit(__doc__)
    source, shot, x, y, z, face = argv[1:]
    if source == "-":
        status = json.load(sys.stdin)
    else:
        with open(source) as handle:
            status = json.load(handle)
    player = status.get("player")
    if not player:
        raise SystemExit("face_crop: the status reply names no player")
    eye = [
        player["position"][0],
        player["position"][1] + EYE_HEIGHT,
        player["position"][2],
    ]
    width, height = png_size(shot)
    xs, ys = [], []
    for corner in face_corners(int(x), int(y), int(z), face):
        point = project(eye, status["yaw"], status["pitch"], corner, width, height)
        if point is None:
            raise SystemExit("face_crop: a corner of the %s face is behind the camera" % face)
        xs.append(point[0])
        ys.append(point[1])
    x0 = max(0.0, min(xs) - PAD)
    y0 = max(0.0, min(ys) - PAD)
    x1 = min(float(width), max(xs) + PAD)
    y1 = min(float(height), max(ys) + PAD)
    if x1 <= x0 or y1 <= y0:
        raise SystemExit("face_crop: the %s face is off the picture" % face)
    print("%.6f %.6f %.6f %.6f" % (x0 / width, y0 / height, x1 / width, y1 / height))
    print(
        "face: %.0f %.0f %.0f %.0f of %dx%d" % (x0, y0, x1, y1, width, height),
        file=sys.stderr,
    )


if __name__ == "__main__":
    main(sys.argv)

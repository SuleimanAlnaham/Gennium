#!/usr/bin/env python3
"""Makes the icons of the Windows edition from mac/icon.png, which the test `ikon_aplikasi` in mac/src/gfx.rs draws.

    python3 tools/icons.py

Needs ImageMagick. Windows leaves no margin around icons, so the plate fills the picture.
"""
import os, struct, subprocess

os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def png(size):
    how = ["-crop", "832x832+96+96", "+repage", "-filter", "Lanczos", "-resize", f"{size}x{size}", "-strip", "-define", "png:compression-level=9", "png32:-"]
    return subprocess.run(["magick", "mac/icon.png", *how], check=True, stdout=subprocess.PIPE).stdout


open("assets/icon.png", "wb").write(png(512))
images, at = [png(s) for s in SIZES], 6 + 16 * len(SIZES)
out = struct.pack("<HHH", 0, 1, len(SIZES))
for size, data in zip(SIZES, images):
    out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
    at += len(data)
open("assets/gennium.ico", "wb").write(out + b"".join(images))

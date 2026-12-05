#!/usr/bin/env python3
"""Renders packaging/icon/device-center.svg to the committed PNGs and the Windows .ico.

Usage (from a virtual environment with `pip install resvg-py pillow`):
  python packaging/icon/render.py
Writes packaging/icon/png/device-center-<size>.png and packaging/windows/device-center.ico.
Run it again after changing the SVG and commit the results; the release workflow only copies them.
"""
import io
import os

import resvg_py
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SVG = os.path.join(HERE, "device-center.svg")
SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)


def render(size: int) -> Image.Image:
    png = resvg_py.svg_to_bytes(svg_path=SVG, width=size, height=size)
    return Image.open(io.BytesIO(bytes(png))).convert("RGBA")


def main() -> None:
    out = os.path.join(HERE, "png")
    os.makedirs(out, exist_ok=True)
    images = {}
    for size in SIZES:
        img = render(size)
        if img.size != (size, size):
            raise SystemExit(f"rendered {img.size} for {size}")
        img.save(os.path.join(out, f"device-center-{size}.png"), optimize=True)
        images[size] = img
    ico = os.path.join(HERE, "..", "windows", "device-center.ico")
    os.makedirs(os.path.dirname(ico), exist_ok=True)
    images[256].save(ico, format="ICO", sizes=[(s, s) for s in ICO_SIZES],
                     append_images=[images[s] for s in ICO_SIZES if s != 256])
    print("wrote", ", ".join(f"{s}px" for s in SIZES), "and", os.path.relpath(ico, HERE))


if __name__ == "__main__":
    main()

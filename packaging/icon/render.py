#!/usr/bin/env python3
"""Renders packaging/icon/device-center.svg to the committed PNGs, the Windows .ico and the logos of
the Windows app package.

Usage (from a virtual environment with `pip install resvg-py pillow`):
  python packaging/icon/render.py
Writes packaging/icon/png/device-center-<size>.png packaging/windows/device-center.ico and
packaging/windows/msix/logos/*.png.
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
# The logos AppxManifest.xml.in names: side at scale 100, and the icon's share of it (the Start
# tile has air around the icon). The sizes for the taskbar are the PNGs above (msix/package.py).
MSIX_LOGOS = {"StoreLogo": (50, 1), "Square44x44Logo": (44, 1), "Square150x150Logo": (150, 2 / 3)}
MSIX_SCALES = (100, 200, 400)
# The picture for the page in the Store, uploaded by hand (docs/publish-microsoft-store.md).
STORE_TILE = 300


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
    logos = os.path.join(HERE, "..", "windows", "msix", "logos")
    os.makedirs(logos, exist_ok=True)
    for name, (side, share) in MSIX_LOGOS.items():
        for scale in MSIX_SCALES:
            full = side * scale // 100
            icon = render(round(full * share))
            logo = Image.new("RGBA", (full, full))
            logo.paste(icon, ((full - icon.width) // 2, (full - icon.height) // 2))
            logo.save(os.path.join(logos, f"{name}.scale-{scale}.png"), optimize=True)
    store = os.path.join(HERE, "..", "windows", "msix", f"store-tile-{STORE_TILE}.png")
    render(STORE_TILE).save(store, optimize=True)
    print("wrote", ", ".join(f"{s}px" for s in SIZES), "and", os.path.relpath(ico, HERE), "and the app package's logos")


if __name__ == "__main__":
    main()

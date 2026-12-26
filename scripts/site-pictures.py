#!/usr/bin/env python3
"""Makes the pictures of the website from docs/images and packaging/icon. Needs Pillow 10 or later with WebP.

    python3 -B -I scripts/site-pictures.py

Run it when the pictures of the front page change. The pictures it makes are committed.
"""

import shutil
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
WIDTHS = {"home": (760, 1140, 2280), "headphones": (760, 1140), "mouse": (760, 1140)}
# The part of each picture that a phone shows, because the whole window is too small to read there.
PHONE = {"home": (612, 60, 1412, 860), "headphones": (690, 112, 2134, 1024), "mouse": (690, 112, 2134, 1296)}


def picture(name):
    return Image.open(ROOT / "docs/images" / f"{name}.png").convert("RGBA")


def card():
    """The picture that a link to the page shows: 1200 by 630, without any words of ours, so a new name needs no new one."""
    size = (1200, 630)
    # Drawn small and enlarged, which makes the colours run into each other.
    wall = Image.new("RGB", (120, 63), "#e9ebfb")
    draw = ImageDraw.Draw(wall)
    draw.ellipse((-40, -40, 60, 40), fill="#8d98ff")
    draw.ellipse((75, 25, 150, 100), fill="#c7a6f2")
    wall = wall.filter(ImageFilter.GaussianBlur(16)).resize(size, Image.Resampling.BICUBIC).convert("RGBA")
    app = picture("home-light")
    width = 1040
    app = app.resize((width, round(app.height * width / app.width)), Image.Resampling.LANCZOS)
    at = ((size[0] - width) // 2, (size[1] - app.height) // 2)
    shadow = Image.new("RGBA", size)
    shadow.paste((24, 28, 70, 90), (at[0], at[1] + 18), app.getchannel("A"))
    wall.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(26)))
    wall.alpha_composite(app, at)
    wall.convert("RGB").save(SITE / "pictures/card.jpg", quality=86, optimize=True, progressive=True)


def main():
    (SITE / "pictures").mkdir(parents=True, exist_ok=True)
    for what, widths in WIDTHS.items():
        for theme in ("light", "dark"):
            whole = picture(f"{what}-{theme}")
            for width in widths:
                small = whole if width == whole.width else whole.resize(
                    (width, round(whole.height * width / whole.width)), Image.Resampling.LANCZOS)
                small.save(SITE / f"pictures/{what}-{theme}-{width}.webp", quality=82, method=6)
            part = whole.crop(PHONE[what])
            if part.width > 1140:
                part = part.resize((1140, round(part.height * 1140 / part.width)), Image.Resampling.LANCZOS)
            part.convert("RGB").save(SITE / f"pictures/{what}-{theme}-phone.webp", quality=82, method=6)
    card()
    shutil.copyfile(ROOT / "packaging/icon/device-center.svg", SITE / "icon.svg")
    for size, name in ((32, "icon-32.png"), (256, "icon-256.png")):
        shutil.copyfile(ROOT / f"packaging/icon/png/device-center-{size}.png", SITE / name)


if __name__ == "__main__":
    main()

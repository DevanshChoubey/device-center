#!/usr/bin/env python3
"""Makes crates/dc-protocol/src/input/via/colours.txt: how many lights each Keychron and Lemokey keyboard has whose keys can have a colour each.

Only facts are taken: USB ids and the number of lights, from the build files of the maker's own firmware, and only where the effect that shows
these colours has one known number. From a checkout of it:

    python3 -I scripts/keychron-colours.py <Keychron/qmk_firmware> > crates/dc-protocol/src/input/via/colours.txt
"""

import json
import pathlib
import re
import subprocess
import sys

EFFECT = 23
HEAD = f"""\
# Made by scripts/keychron-colours.py. Do not edit. Facts from https://github.com/Keychron/qmk_firmware, commit
# {{commit}}, branch 2025q3: the keyboards that are built with KEYCHRON_RGB_ENABLE (keyboards/keychron/common/rgb), whose effect
# "Per Key RGB" has the number {EFFECT}: one colour, the {EFFECT - 2} animations that are on (keyboard.json), and then that one (quantum/rgb_matrix/rgb_matrix.h); where the file for
# the maker's web app (via_json) names it, with the same number. USB vendor and product id, the number of lights (RGB_MATRIX_LED_COUNT in
# config.h, or the places in keyboard.json), and the folder below keyboards/ that says so."""


def loads(text):
    """JSON as QMK takes it: with comments on lines of their own, and commas before a closing bracket."""
    text = re.sub(r"^\s*//.*$", "", text, flags=re.MULTILINE)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text))


def effects(root):
    """What the maker's files for the web app call "Per Key RGB", by USB ids."""
    found = {}
    for path in root.glob("keyboards/*/**/via_json/*.json"):
        text = path.read_text(encoding="utf-8-sig")
        try:
            about = loads(text)
            ids = int(about["vendorId"], 16), int(about["productId"], 16)
        except (KeyError, TypeError, ValueError):
            continue
        numbers = {int(n) for n in re.findall(r'"Per Key RGB",\s*(\d+)', text)}
        found.setdefault(ids, set()).add(frozenset(numbers))
    return found


def main():
    root = pathlib.Path(sys.argv[1])
    git = ["git", "-C", root, "rev-parse", "HEAD"]
    commit = subprocess.run(git, check=True, capture_output=True, text=True).stdout.strip()
    print(HEAD.format(commit=commit))
    named = effects(root)
    lines, left = {}, []
    for path in [*root.glob("keyboards/keychron/**/keyboard.json"), *root.glob("keyboards/lemokey/**/keyboard.json")]:
        board = path.parent
        folders = [board, *board.parents]
        folders = folders[: folders.index(root / "keyboards") - 1]
        folders.reverse()
        about, enabled, counts, animations = {}, False, set(), {}
        for folder in folders:
            for name in ("info.json", "keyboard.json"):
                if (folder / name).is_file():
                    here = loads((folder / name).read_text(encoding="utf-8"))
                    about.update({k: v for k, v in here.get("usb", {}).items() if k in ("vid", "pid")})
                    lights = here.get("rgb_matrix", {})
                    animations.update(lights.get("animations", {}))
                    counts |= {len(lights["layout"])} if "layout" in lights else set()
            if (folder / "rules.mk").is_file():
                text = re.sub(r"#.*", "", (folder / "rules.mk").read_text(encoding="utf-8"))
                enabled |= bool(re.search(r"^\s*KEYCHRON_RGB_ENABLE\s*[:?]?=\s*yes", text, re.MULTILINE))
            if (folder / "config.h").is_file():
                text = (folder / "config.h").read_text(encoding="utf-8")
                counts |= {int(n) for n in re.findall(r"^\s*#\s*define\s+RGB_MATRIX_LED_COUNT\s+(\d+)\s*$", text, re.MULTILINE)}
        if not enabled or "pid" not in about:
            continue
        ids = int(about["vid"], 16), int(about["pid"], 16)
        place = str(board.relative_to(root / "keyboards"))
        # One that is counted in two ways, or whose effect has another number, is left out.
        by_name = named.get(ids, set()) - {frozenset()}
        by_order = 2 + sum(1 for on in animations.values() if on)
        if len(counts) != 1 or by_order != EFFECT or by_name - {frozenset({EFFECT})}:
            left.append(place)
            continue
        old = lines.setdefault(ids, (*counts, place))
        if old[0] not in counts:
            sys.exit(f"{ids[0]:04x}:{ids[1]:04x} is built in two ways: {old} and {(counts, place)}")
    for (vendor, product), (count, place) in sorted(lines.items()):
        print(f"{vendor:04x} {product:04x} {count} {place}")
    print("left out:", *sorted(left), sep="\n  ", file=sys.stderr)


main()

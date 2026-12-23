#!/usr/bin/env python3
"""Makes crates/dc-protocol/src/input/via/boards.txt from a checkout of the-via/keyboards.

Only numbers are taken: USB ids, the size of the matrix, and which of its places have a key in some variant of the
layout. Boards with the same USB ids and different sizes are left out, and those with more than 256 places.

    python3 -I scripts/via-boards.py <checkout> > crates/dc-protocol/src/input/via/boards.txt
"""

import json
import pathlib
import re
import subprocess
import sys

HEAD = """\
# Made by scripts/via-boards.py from the definitions of https://github.com/the-via/keyboards, commit
# {commit}, which are under the GPL-3.0. Do not edit.
# USB vendor and product id, rows, columns, and which places have a key: four in each digit, the first in the lowest bit."""
PLACE = re.compile(r"\s*(\d+)\s*,\s*(\d+)\s*(\n|$)")


def places(layout):
    for row in layout:
        for cell in row if isinstance(row, list) else []:
            if not isinstance(cell, str):
                continue
            found = PLACE.match(cell)
            if found:
                yield int(found[1]), int(found[2])


def main():
    boards = {}
    root = pathlib.Path(sys.argv[1])
    for folder in ("src", "v3"):
        for path in sorted((root / folder).rglob("*.json")):
            board = json.loads(path.read_text(encoding="utf-8"))
            ids = int(board["vendorId"], 16), int(board["productId"], 16)
            size = board["matrix"]["rows"], board["matrix"]["cols"]
            used = boards.setdefault(ids, {}).setdefault(size, set())
            used.update(places(board["layouts"]["keymap"]))
    commit = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()
    print(HEAD.format(commit=commit))
    for (vendor, product), sizes in sorted(boards.items()):
        if len(sizes) != 1:
            continue
        ((rows, cols), used), = sizes.items()
        if not used or not 0 < rows * cols <= 256 or rows > 32 or cols > 32:
            continue
        if any(r >= rows or c >= cols for r, c in used):
            continue
        digits = [0] * ((rows * cols + 3) // 4)
        for r, c in used:
            place = r * cols + c
            digits[place // 4] |= 1 << place % 4
        print(f"{vendor:04x} {product:04x} {rows} {cols} {''.join(f'{d:x}' for d in digits)}")


main()

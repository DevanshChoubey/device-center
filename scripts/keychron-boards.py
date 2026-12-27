#!/usr/bin/env python3
"""Makes crates/dc-protocol/src/input/via/keychron.txt: the Keychron and Lemokey keyboards with magnetic keys.

Only numbers are taken: USB ids, the size of the matrix, which of its places have a key, and the depths the maker names. From two
checkouts: the maker's own firmware, and OpenMouse's reading of what the maker's web app has for each keyboard. Where both have a
keyboard they must agree, or this ends with an error. Boards that boards.txt has already are left out.

    python3 -I scripts/keychron-boards.py <Keychron/qmk_firmware> <OpenMouse-Project/keyboard-protocol> \
        crates/dc-protocol/src/input/via/boards.txt > crates/dc-protocol/src/input/via/keychron.txt
"""

import json
import pathlib
import re
import subprocess
import sys

HEAD = """\
# Made by scripts/keychron-boards.py. Do not edit. Facts from https://github.com/Keychron/qmk_firmware, commit
# {qmk}, and from https://github.com/OpenMouse-Project/keyboard-protocol, commit
# {openmouse}, src/keychron, which read them in launcher.keychron.com (static/device/*/json/v3.json).
# USB vendor and product id, rows, columns, which places have a key (as in boards.txt), and the least and the most depth in
# tenths of a millimetre; 0 where neither says."""
# What the maker's pages say of the first ones (keychron.com, the K2 HE and the Q1 HE, 2026-12-27): 0.2 to 3.8 mm.
DEPTHS = 2, 38
VENDOR = 0x3434
PRODUCT = re.compile(
    r"^  (0x[0-9a-f]{4}): \{ name: \"[^\"]*\", rows: (\d+), cols: (\d+), (?:travel: \{([^}]*)\}, )?launcherFlag",
    re.MULTILINE,
)


def firmware(root):
    for path in sorted((root / "keyboards").glob("*/*_he/**/keyboard.json")):
        board = json.loads(path.read_text(encoding="utf-8"))
        parent = json.loads((path.parents[1] / "info.json").read_text(encoding="utf-8"))
        ids = int(parent["usb"]["vid"], 16), int(board["usb"]["pid"], 16)
        used = {tuple(k["matrix"]) for l in board["layouts"].values() for k in l["layout"]}
        pins = parent["matrix_pins"]
        yield ids, (len(pins["rows"]), len(pins["cols"]), used, DEPTHS)


def app(root, shown):
    text = (root / "src/keychron/products.ts").read_text(encoding="utf-8")
    layouts = (root / "src/keychron/layouts.ts").read_text(encoding="utf-8")
    shapes = [
        {(k[0], k[1]) for k in json.loads(line.strip().rstrip(","))[2]}
        for line in layouts.splitlines()
        if line.startswith("  [")
    ]
    of = {int(p, 16): int(n) for p, n in re.findall(r"(0x[0-9a-f]{4}): (\d+)", layouts)}
    for found in PRODUCT.finditer(text):
        product, travel = int(found[1], 16), found[4]
        # Without a number, and without the firmware, no depth is set.
        depths = DEPTHS if product in shown else (0, 0)
        if travel:
            numbers = dict(re.findall(r"(\w+): ([\d.]+)", travel))
            # Never more than the maker names: 3.35 mm is 3.3.
            tenths = [round(float(numbers[n]) * 100) for n in ("min", "max")]
            depths = -(-tenths[0] // 10), tenths[1] // 10
        yield (VENDOR, product), (int(found[2]), int(found[3]), shapes[of[product]], depths)


def commit(root):
    return subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()


def main():
    qmk, openmouse, listed = map(pathlib.Path, sys.argv[1:])
    boards = dict(firmware(qmk))
    for ids, board in app(openmouse, {p for v, p in boards if v == VENDOR}):
        if ids in boards and boards[ids] != board:
            sys.exit(f"{ids[0]:04x} {ids[1]:04x}: the two disagree: {boards[ids]} {board}")
        boards[ids] = board
    known = {tuple(line.split(" ")[:2]) for line in listed.read_text().splitlines() if line[0] != "#"}
    print(HEAD.format(qmk=commit(qmk), openmouse=commit(openmouse)))
    for (vendor, product), (rows, cols, used, (least, most)) in sorted(boards.items()):
        if (f"{vendor:04x}", f"{product:04x}") in known:
            continue
        # One message has room for eight rows of 24.
        if rows > 8 or cols > 24 or any(r >= rows or c >= cols for r, c in used):
            continue
        digits = [0] * ((rows * cols + 3) // 4)
        for r, c in used:
            place = r * cols + c
            digits[place // 4] |= 1 << place % 4
        mask = "".join(f"{d:x}" for d in digits)
        print(f"{vendor:04x} {product:04x} {rows} {cols} {mask} {least} {most}")


main()

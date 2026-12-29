#!/usr/bin/env python3
"""Makes crates/dc-protocol/src/input/via/more.txt: which Keychron and Lemokey keyboards are built with a debounce, a time until they
sleep, a polling rate that a program can set, or pairs of keys of which one counts.

Only facts are taken: USB ids, and which parts of the maker's own firmware each keyboard is built with. From a checkout of it:

    python3 -I scripts/keychron-more.py <Keychron/qmk_firmware> > crates/dc-protocol/src/input/via/more.txt
"""

import json
import pathlib
import re
import subprocess
import sys

HEAD = """\
# Made by scripts/keychron-more.py. Do not edit. Facts from https://github.com/Keychron/qmk_firmware, commit
# {commit}, branch 2025q3: the keyboards that are built with keyboards/keychron/common/keychron_raw_hid.c.
# USB vendor and product id, what they are built with (d: common/debounce, s: common/wireless, r: common/usb_report_rate.c,
# c: common/snap_click, which only counts where the keys are not magnetic), h where the keys are magnetic (common/analog_matrix),
# and the folder below keyboards/ that says so."""
COMMON = "keyboards/keychron/common/"


def loads(text):
    """JSON as QMK takes it: with comments on lines of their own, and commas before a closing bracket."""
    text = re.sub(r"^\s*//.*$", "", text, flags=re.MULTILINE)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text))


def rules(root, path, seen):
    """The text of a rules file and of those it includes."""
    if path in seen or not path.is_file():
        return ""
    seen.add(path)
    text = re.sub(r"#.*", "", path.read_text(encoding="utf-8"))
    more = re.findall(r"^\s*-?include\s+(\S+)", text, re.MULTILINE)
    # What the common part includes under a condition is asked for by that condition below.
    if str(path.relative_to(root)).startswith(COMMON):
        more = []
    more = [m.replace("$(TOP_DIR)/", "") for m in more]
    return "\n".join([text, *(f"included {m}\n{rules(root, root / m, seen)}" for m in more)])


def main():
    root = pathlib.Path(sys.argv[1])
    git = ["git", "-C", root, "rev-parse", "HEAD"]
    commit = subprocess.run(git, check=True, capture_output=True, text=True).stdout.strip()
    print(HEAD.format(commit=commit))
    # Every keyboard here is built with the common part, and that with this.
    common = (root / COMMON / "keychron_common.mk").read_text(encoding="utf-8")
    pairs = re.search(r"^include \S+/snap_click/snap_click\.mk$", common, re.MULTILINE)
    lines = {}
    for path in [*root.glob("keyboards/keychron/**/keyboard.json"), *root.glob("keyboards/lemokey/**/keyboard.json")]:
        board = path.parent
        folders = [board, *board.parents]
        folders = folders[: folders.index(root / "keyboards") - 1]
        folders.reverse()
        about = {}
        text, seen = "", set()
        for folder in folders:
            for name in ("info.json", "keyboard.json"):
                if (folder / name).is_file():
                    here = loads((folder / name).read_text(encoding="utf-8"))
                    about.update({k: v for k, v in here.get("usb", {}).items() if k in ("vid", "pid")})
                    about.update({k: v for k, v in here.get("build", {}).items() if k == "debounce_type"})
            text += rules(root, folder / "rules.mk", seen)
        if f"included {COMMON}keychron_common.mk" not in text or "pid" not in about:
            continue
        kind = re.findall(r"^\s*DEBOUNCE_TYPE\s*[:?]?=\s*(\w+)", text, re.MULTILINE) or [about.get("debounce_type")]
        parts = {
            "d": kind[-1] == "custom",
            "s": re.search(rf"included {COMMON}wireless/(wireless|bluetooth)\.mk", text),
            "r": re.search(r"^\s*USB_REPORT_INTERVAL_ENABLE\s*=\s*yes", text, re.MULTILINE),
        }
        has = "".join(letter for letter, there in parts.items() if there)
        ids = int(about["vid"], 16), int(about["pid"], 16)
        # Magnetic keys are a fact about the keyboard, and no setting of these. They have pairs of their own, by place and not by letter.
        if f"included {COMMON}analog_matrix/analog_matrix.mk" in text:
            has += "h" if has else ""
        elif pairs:
            has += "c"
        if has:
            place = str(board.relative_to(root / "keyboards"))
            old = lines.setdefault(ids, (has, place))
            if old[0] != has:
                sys.exit(f"{ids[0]:04x}:{ids[1]:04x} is built in two ways: {old} and {(has, place)}")
    for (vendor, product), (has, place) in sorted(lines.items()):
        print(f"{vendor:04x} {product:04x} {has} {place}")


main()

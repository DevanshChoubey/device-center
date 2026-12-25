#!/usr/bin/env python3
"""Keeps the name, the addresses and the video of the website in one place.

    python3 -B -I scripts/site-page.py --name "New Name" --package new-name \\
        --repository https://github.com/owner/new-name --address https://example.org/
    python3 -B -I scripts/site-page.py            # after site/video.mp4 was added or removed
    python3 -B -I scripts/site-page.py --check    # change nothing, say what is wrong

The values in use are in site/site.json. A new one is put in the place of the old one everywhere in site/index.html. Give only
those that change. The name in the pictures is not touched: they show none.
"""

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# In this order: the repository's address has the package's name in it.
KEYS = ("repository", "address", "name", "package")
OFF = re.compile(r"<!-- video off: ([^\n]*)\n(.*?)\n  video off -->", re.S)
ON = re.compile(r"<!-- video on: ([^\n]*) -->\n(.*?)\n  <!-- video on -->", re.S)


def problems(root):
    values = json.loads((root / "site/site.json").read_text(encoding="utf-8"))
    page = (root / "site/index.html").read_text(encoding="utf-8")
    out = []
    if sorted(values) != sorted(KEYS):
        return [f"site/site.json: expected {', '.join(KEYS)}"]
    for key in KEYS:
        if values[key] not in page:
            out.append(f"site/index.html: the {key} '{values[key]}' of site/site.json is not in it")
    for link in sorted(set(re.findall(r'(?:https?:)?//[^\s"<>]+', page))):
        if link != values["repository"] and not link.startswith((values["address"], *(values["repository"] + c for c in "/#"))):
            out.append(f"site/index.html: an address that is not from site/site.json: {link}")
    there = (root / "site/video.mp4").exists()
    if len(OFF.findall(page)) + len(ON.findall(page)) != 1:
        out.append("site/index.html: the video block was not found")
    elif there != bool(ON.search(page)):
        out.append(f"site/index.html: the video block is {'off' if there else 'on'}. Run: python3 -B -I scripts/site-page.py")
    return out


def change(root, new):
    values_file, page_file = root / "site/site.json", root / "site/index.html"
    values = json.loads(values_file.read_text(encoding="utf-8"))
    page = page_file.read_text(encoding="utf-8")
    for n, key in enumerate(KEYS):
        page = page.replace(values[key], f"\0{n}\0")
    values.update({k: v for k, v in new.items() if v is not None})
    for n, key in enumerate(KEYS):
        page = page.replace(f"\0{n}\0", values[key])
    if (root / "site/video.mp4").exists():
        page = OFF.sub(r"<!-- video on: \1 -->\n\2\n  <!-- video on -->", page)
    else:
        page = ON.sub(r"<!-- video off: \1\n\2\n  video off -->", page)
    page_file.write_text(page, encoding="utf-8")
    values_file.write_text(json.dumps(values, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def main(argv=None, root=ROOT):
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--check", action="store_true")
    for key in KEYS:
        parser.add_argument(f"--{key}")
    args = parser.parse_args(argv)
    if not args.check:
        new = {key: getattr(args, key) for key in KEYS}
        for key, value in new.items():
            if value is not None and (not value.strip() or re.search(r'[<>&"\0\n]', value)):
                parser.error(f"--{key}: '{value}' cannot stand in the page as it is")
        if new["repository"] and not re.fullmatch(r"https://github\.com/[\w.-]+/[\w.-]+", new["repository"]):
            parser.error("--repository: expected https://github.com/owner/name")
        if new["address"] and not re.fullmatch(r"https://[\w.-]+/(?:[\w.-]+/)*", new["address"]):
            parser.error("--address: expected https://…/ with a slash at the end")
        change(root, new)
    found = problems(root)
    for line in found:
        print(f"site-page: {line}", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

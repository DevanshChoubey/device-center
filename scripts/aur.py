#!/usr/bin/env python3
"""Writes the version, checksums and .SRCINFO of the two Arch Linux (AUR) packages.

Usage: python3 -B -I scripts/aur.py <version> [<SHA256SUMS file>]

Without a file, SHA256SUMS of the published release v<version> is downloaded. Nothing else is
downloaded and nothing is published (docs/publish-aur.md). Needs bash, not makepkg.
A new version starts at pkgrel 1; the same version keeps its pkgrel.
"""

import re
import subprocess
import sys
import urllib.request
from pathlib import Path

RELEASES = "https://github.com/DevanshChoubey/device-center/releases/download"
# The release file behind each checksum of each PKGBUILD.
PACKAGES = {
    "packaging/aur/device-center-bin": {
        "sha256sums_x86_64": "device-center_{}_amd64.deb",
        "sha256sums_aarch64": "device-center_{}_arm64.deb",
    },
    "packaging/aur/device-center": {"sha256sums": "device-center-{}-vendor.tar.gz"},
}
# The fields of .SRCINFO, in the order of `makepkg --printsrcinfo`.
FIELDS = (
    "pkgdesc pkgver pkgrel epoch url install changelog arch groups license checkdepends "
    "makedepends depends optdepends provides conflicts replaces noextract options backup source "
    "sha256sums source_x86_64 sha256sums_x86_64 source_aarch64 sha256sums_aarch64"
).split()


def checksums(text):
    """The files of a SHA256SUMS and their sha256."""
    sums = {}
    for line in text.splitlines():
        m = re.fullmatch(r"([0-9a-f]{64}) [ *](\S+)", line)
        if not m or m[2] in sums:
            raise ValueError(f"SHA256SUMS: unexpected line {line!r}")
        sums[m[2]] = m[1]
    return sums


def replace(text, name, value):
    """`text` with the one assignment of `name` replaced."""
    text, count = re.subn(rf"(?m)^{name}=.*$", lambda _: f"{name}={value}", text)
    if count != 1:
        raise ValueError(f"PKGBUILD: {name} is set {count} times")
    return text


def pkgbuild(text, version, sums, files):
    """The PKGBUILD `text` for `version`."""
    if not re.search(rf"(?m)^pkgver={re.escape(version)}$", text):
        text = replace(replace(text, "pkgver", version), "pkgrel", "1")
    for name, file in files.items():
        file = file.format(version)
        if file not in sums:
            raise ValueError(f"SHA256SUMS has no {file}")
        text = replace(text, name, f"('{sums[file]}')")
    return text


def srcinfo(path):
    """What `makepkg --printsrcinfo` prints for the PKGBUILD at `path`."""
    script = 'source "$0" && for f in pkgname "$@"; do declare -n v=$f; '
    script += 'for x in "${v[@]}"; do printf "%s = %s\\n" "$f" "$x"; done; done'
    run = subprocess.run(
        ["bash", "--norc", "-euc", script, str(path), *FIELDS],
        env={"PATH": "/usr/bin:/bin"}, capture_output=True, text=True, check=True,
    )
    name, *fields = run.stdout.splitlines()
    name = name.removeprefix("pkgname = ")
    return "\n".join([f"pkgbase = {name}", *(f"\t{f}" for f in fields), "", f"pkgname = {name}", ""])


def update(root, version, sums):
    """Writes both packages under `root`. Nothing is written when a checksum is missing."""
    texts = {
        root / folder / "PKGBUILD": pkgbuild(
            (root / folder / "PKGBUILD").read_text(encoding="utf-8"), version, sums, files
        )
        for folder, files in PACKAGES.items()
    }
    for path, text in texts.items():
        path.write_text(text, encoding="utf-8")
        path.with_name(".SRCINFO").write_text(srcinfo(path), encoding="utf-8")
        print(path.relative_to(root), version)


def main(args):
    if len(args) not in (1, 2) or not re.fullmatch(r"\d+\.\d+\.\d+", args[0]):
        print(__doc__, file=sys.stderr)
        return 2
    version = args[0]
    if len(args) == 2:
        text = Path(args[1]).read_text(encoding="utf-8")
    else:
        with urllib.request.urlopen(f"{RELEASES}/v{version}/SHA256SUMS", timeout=30) as answer:
            text = answer.read().decode()
    update(Path(__file__).resolve().parent.parent, version, checksums(text))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

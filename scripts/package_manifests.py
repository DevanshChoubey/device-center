#!/usr/bin/env python3
"""Checks the package manifests against the published release they install.

The Flatpak, AUR and RPM manifests repackage the release's two .deb files. Their version and
checksums must be those of packaging/published/SHA256SUMS, a copy of the published file. The
manifests follow the last published release, so they may be older than the Cargo version.

After a release is published: copy its SHA256SUMS here, update PROVENANCE.txt next to it and the
four files below, then run this. Nothing is downloaded or submitted.

Usage: python3 -B -I scripts/package_manifests.py
"""

import re
import sys
from pathlib import Path

SUMS = "packaging/published/SHA256SUMS"
APP_ID = "io.github.DevanshChoubey.device_center"
FLATPAK = f"packaging/flatpak/{APP_ID}.yml"
METAINFO = f"packaging/flatpak/{APP_ID}.metainfo.xml"
AUR = "packaging/aur/PKGBUILD"
RPM = "packaging/rpm/device-center.spec"

# What each manifest says: its version(s), and the checksum it gives each .deb.
SHA = "([0-9a-f]{64})"
VERSION = {
    FLATPAK: r"/v([^/]+)/device-center_",
    AUR: r"(?m)^pkgver=(\S+)$",
    RPM: r"(?m)^Version:\s+(\S+)$",
    METAINFO: r'<release version="([^"]+)"',
}
CHECKSUM = {
    FLATPAK: {a: rf"device-center_[^_]+_{a}\.deb\s+sha256: {SHA}" for a in ("amd64", "arm64")},
    AUR: {
        "amd64": rf"sha256sums_x86_64=\('{SHA}'\)",
        "arm64": rf"sha256sums_aarch64=\('{SHA}'\)",
    },
    RPM: {
        "amd64": rf"%global sha256_amd64 {SHA}",
        "arm64": rf"%global sha256_arm64 {SHA}",
    },
}


def published(root):
    """The published files and their sha256."""
    lines = (root / SUMS).read_text(encoding="utf-8").splitlines()
    return {name: sha for sha, name in (line.split() for line in lines)}


def published_version(sums):
    """The one version of the published .deb files."""
    versions = {m[1] for name in sums if (m := re.fullmatch(r"device-center_(.+)_\w+\.deb", name))}
    if len(versions) != 1:
        raise ValueError(f"{SUMS}: expected .deb files of one version, found {sorted(versions)}")
    return versions.pop()


def problems(root):
    """Every difference between the manifests and the published release."""
    sums = published(root)
    version = published_version(sums)
    found = []
    for path, pattern in VERSION.items():
        text = (root / path).read_text(encoding="utf-8")
        said = re.findall(pattern, text)
        # The metainfo lists older releases after the newest one.
        said = said[:1] if path == METAINFO else said
        if set(said) != {version}:
            found.append(f"{path}: version {said or 'missing'}, published is {version}")
        # A file name in a URL carries the version a second time.
        for name in re.findall(r"device-center_\d[^_\s]*_\w+\.deb", text):
            if name not in sums:
                found.append(f"{path}: {name} is not a published file")
        for arch, checksum in CHECKSUM.get(path, {}).items():
            want = sums[f"device-center_{version}_{arch}.deb"]
            if re.findall(checksum, text) != [want]:
                found.append(f"{path}: the {arch} checksum is not the published {want}")
    return found


if __name__ == "__main__":
    errors = problems(Path(__file__).resolve().parent.parent)
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        sys.exit(1)
    print("package manifests match the published release")

#!/usr/bin/env python3
"""Builds the unsigned Windows app package (MSIX) from the staged release directory
(scripts/package-release.sh with a <stage-copy> argument).

Needs makepri.exe and makeappx.exe of the Windows SDK. Signs nothing and sends nothing: the
Microsoft Store signs a package after its review (docs/publish-microsoft-store.md).

The package's version is not the app's: the Store wants a first number that is not 0 and a last one
that is, so 0.1.27 is 1.1.27.0, and 1.0.0 will be 2.0.0.0.

Usage: python packaging/windows/msix/package.py --version 0.1.27 --stage <dir> --out dist
         --identity-name <name> --publisher <CN=...> --publisher-display-name <name>
"""
import argparse
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
ICONS = HERE.parent.parent / "icon" / "png"
SDK = Path(r"C:\Program Files (x86)\Windows Kits\10\bin")
# The taskbar's and the menus' logo, for each side in pixels: as it is, and with no plate behind it
# on a dark and on a light taskbar.
TARGET_SIZES = (16, 24, 32, 48, 256)
FORMS = ("", "_altform-unplated", "_altform-lightunplated")
NEEDED = ("device-center.exe", "dcx.exe", "LICENSE", "NOTICE", "SOURCE", "THIRD-PARTY-LICENSES.md")
# So a double click opens them, as in the setup program.
RENAMED = {"LICENSE": "LICENSE.txt", "NOTICE": "NOTICE.txt", "SOURCE": "SOURCE.txt"}


class Problem(Exception):
    """Why no package is made."""


def package_version(version):
    found = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)", version)
    if not found:
        raise Problem(f"{version!r} is not X.Y.Z")
    major, minor, patch = (int(n) for n in found.groups())
    if max(major + 1, minor, patch) > 65535:
        raise Problem(f"{version} has a number over 65535")
    return f"{major + 1}.{minor}.{patch}.0"


def manifest(template, version, identity_name, publisher, publisher_display_name, display_name):
    if not re.fullmatch(r"[A-Za-z0-9.-]{3,50}", identity_name):
        raise Problem(f"{identity_name!r} is not an identity name (Package/Identity/Name)")
    if not publisher.startswith("CN="):
        raise Problem(f"{publisher!r} does not start with CN= (Package/Identity/Publisher)")
    if not publisher_display_name.strip() or not display_name.strip():
        raise Problem("a name is empty")
    values = {
        "IDENTITY_NAME": identity_name,
        "PUBLISHER": publisher,
        "PUBLISHER_DISPLAY_NAME": publisher_display_name,
        "DISPLAY_NAME": display_name,
        "PACKAGE_VERSION": package_version(version),
    }

    def value(found):
        if found[1] not in values:
            raise Problem(f"AppxManifest.xml.in asks for an unknown {found[0]}")
        return escape(values[found[1]], {'"': "&quot;"})

    return re.sub(r"@([A-Z_]+)@", value, template)


def add_logos(assets):
    assets.mkdir(parents=True)
    for logo in sorted((HERE / "logos").glob("*.png")):
        shutil.copyfile(logo, assets / logo.name)
    for size in TARGET_SIZES:
        for form in FORMS:
            shutil.copyfile(
                ICONS / f"device-center-{size}.png",
                assets / f"Square44x44Logo.targetsize-{size}{form}.png",
            )


def sdk_tool(name, root=SDK):
    versions = [p for p in root.glob(f"10.*/x64/{name}") if p.is_file()]
    if not versions:
        raise Problem(f"no {name} under {root}: install the Windows SDK")
    return max(versions, key=lambda p: [int(n) for n in re.findall(r"\d+", p.parts[-3])])


def run(*command):
    code = subprocess.run([str(c) for c in command], check=False).returncode
    if code != 0:
        raise Problem(f"{Path(command[0]).name} ended with {code}")


def build(stage, out, text, name, makepri, makeappx):
    """Writes <out>/<name> from the staged directory and the filled-in manifest `text`."""
    for file in NEEDED:
        if not (stage / file).is_file():
            raise Problem(f"missing {file} in {stage}")
    out.mkdir(parents=True, exist_ok=True)
    package = (out / name).resolve()
    with tempfile.TemporaryDirectory() as temp:
        layout = Path(temp) / "layout"
        add_logos(layout / "Assets")
        (layout / "AppxManifest.xml").write_text(text, encoding="utf-8")
        # Before the programs and the licences are there: makepri lists every file it finds.
        run(makepri, "new", "/pr", layout, "/cf", HERE / "priconfig.xml",
            "/mn", layout / "AppxManifest.xml", "/of", layout / "resources.pri", "/o")
        shutil.copytree(stage, layout, dirs_exist_ok=True)
        for old, new in RENAMED.items():
            (layout / old).rename(layout / new)
        # Checks the manifest and that the files it names are there.
        run(makeappx, "pack", "/d", layout, "/p", package, "/o")
    if not package.is_file():
        raise Problem(f"makeappx wrote no {package}")
    return package


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", required=True)
    parser.add_argument("--stage", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--identity-name", required=True)
    parser.add_argument("--publisher", required=True)
    parser.add_argument("--publisher-display-name", required=True)
    parser.add_argument("--display-name", default="Device Center")
    args = parser.parse_args()
    try:
        text = manifest(
            (HERE / "AppxManifest.xml.in").read_text(encoding="utf-8"),
            args.version, args.identity_name, args.publisher, args.publisher_display_name,
            args.display_name,
        )
        name = f"device-center-{args.version.removeprefix('v')}-x64-unsigned.msix"
        package = build(args.stage, args.out, text, name,
                        sdk_tool("makepri.exe"), sdk_tool("makeappx.exe"))
    except Problem as problem:
        raise SystemExit(f"msix: {problem}") from None
    print(f"msix: wrote {package}")


if __name__ == "__main__":
    main()

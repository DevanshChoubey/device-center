#!/usr/bin/env python3
"""Tests for packaging/windows/msix. Run: python3 -B -I scripts/test_msix_package.py

makepri and makeappx run only on Windows, so stand-ins take their place here.
"""

import importlib.util
import re
import stat
import struct
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MSIX = ROOT / "packaging/windows/msix"
spec = importlib.util.spec_from_file_location("msix_package", MSIX / "package.py")
msix = importlib.util.module_from_spec(spec)
spec.loader.exec_module(msix)

TEMPLATE = (MSIX / "AppxManifest.xml.in").read_text(encoding="utf-8")
F = "{http://schemas.microsoft.com/appx/manifest/foundation/windows10}"
UAP10 = "{http://schemas.microsoft.com/appx/manifest/uap/windows10/10}"


def filled(version="0.1.27", name="12345Someone.DeviceCenter", publisher="CN=0A1B-2C3D",
           shown="Someone", display="Device Center"):
    return msix.manifest(TEMPLATE, version, name, publisher, shown, display)


def png_size(path):
    data = path.read_bytes()
    return struct.unpack(">II", data[16:24])


class Version(unittest.TestCase):
    def test_the_first_number_is_never_0_and_the_last_always_is(self):
        self.assertEqual(msix.package_version("0.1.27"), "1.1.27.0")
        self.assertEqual(msix.package_version("v1.0.0"), "2.0.0.0")

    def test_other_versions_are_refused(self):
        for wrong in ("0.1", "0.1.27-rc1", "0.1.27.4", "", "0.1.65536", "65535.0.0"):
            with self.subTest(wrong), self.assertRaises(msix.Problem):
                msix.package_version(wrong)


class Manifest(unittest.TestCase):
    def test_every_placeholder_is_filled(self):
        text = filled()
        self.assertIsNone(re.search(r"@[A-Z_]+@", text))
        identity = ET.fromstring(text).find(F + "Identity")
        self.assertEqual(identity.get("Name"), "12345Someone.DeviceCenter")
        self.assertEqual(identity.get("Publisher"), "CN=0A1B-2C3D")
        self.assertEqual(identity.get("Version"), "1.1.27.0")

    def test_signs_of_xml_stay_text(self):
        publisher = 'CN="A & B, Inc", O=<x>'
        root = ET.fromstring(filled(publisher=publisher, shown="A & B <x>"))
        self.assertEqual(root.find(F + "Identity").get("Publisher"), publisher)
        shown = root.find(f"{F}Properties/{F}PublisherDisplayName")
        self.assertEqual(shown.text, "A & B <x>")

    def test_wrong_values_are_refused(self):
        for wrong in ({"name": "a b"}, {"name": ""}, {"publisher": "Someone"}, {"shown": " "}):
            with self.subTest(wrong), self.assertRaises(msix.Problem):
                filled(**wrong)

    def test_the_app_starts_in_the_tray_only_when_the_user_asked_windows(self):
        found = [e for e in ET.fromstring(filled()).iter()
                 if e.get("Category") == "windows.startupTask"]
        self.assertEqual(len(found), 1)
        self.assertEqual(found[0].get(UAP10 + "Parameters"), "--tray")
        self.assertEqual(found[0][0].get("Enabled"), "false")
        login = (ROOT / "crates/dc-desktop/src/login.rs").read_text(encoding="utf-8")
        self.assertIn('TRAY_ARG: &str = "--tray"', login)


class Logos(unittest.TestCase):
    def test_every_logo_the_manifest_names_is_there_in_its_size(self):
        with tempfile.TemporaryDirectory() as temp:
            assets = Path(temp) / "Assets"
            msix.add_logos(assets)
            sides = {"StoreLogo": 50, "Square44x44Logo": 44, "Square150x150Logo": 150}
            named = set(re.findall(r"Assets\\(\w+)\.png", TEMPLATE))
            self.assertEqual(named, set(sides))
            for name, side in sides.items():
                for scale in (100, 200, 400):
                    size = png_size(assets / f"{name}.scale-{scale}.png")
                    self.assertEqual(size, (side * scale // 100,) * 2)
            for size in msix.TARGET_SIZES:
                for form in msix.FORMS:
                    file = assets / f"Square44x44Logo.targetsize-{size}{form}.png"
                    self.assertEqual(png_size(file), (size, size))


class Tools(unittest.TestCase):
    def test_the_newest_sdk_is_taken_by_number(self):
        with tempfile.TemporaryDirectory() as temp:
            for version in ("10.0.9600.0", "10.0.26100.0", "10.0.22621.0"):
                tool = Path(temp) / version / "x64/makeappx.exe"
                tool.parent.mkdir(parents=True)
                tool.touch()
            newest = msix.sdk_tool("makeappx.exe", Path(temp))
            self.assertEqual(newest.parts[-3], "10.0.26100.0")
            with self.assertRaises(msix.Problem):
                msix.sdk_tool("makepri.exe", Path(temp))


@unittest.skipIf(sys.platform == "win32", "the stand-ins are scripts")
class Build(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dir = Path(temp.name)
        self.stage = self.dir / "stage"
        (self.stage / "licenses/third-party/a-1.0").mkdir(parents=True)
        (self.stage / "licenses/third-party/a-1.0/LICENSE").write_text("a")
        for file in msix.NEEDED:
            (self.stage / file).write_text(file)

    def tool(self, name, body):
        path = self.dir / name
        path.write_text(f"#!{sys.executable}\nimport os, pathlib, sys\na = sys.argv[1:]\n{body}\n")
        path.chmod(path.stat().st_mode | stat.S_IXUSR)
        return path

    # What each tool finds in the layout goes into the file it writes.
    LIST = ("p = pathlib.Path(a[a.index({from_!r}) + 1])\n"
            "names = sorted(str(f.relative_to(p)) for f in p.rglob('*') if f.is_file())\n"
            "pathlib.Path(a[a.index({to!r}) + 1]).write_text('\\n'.join(names))")

    def build(self, makepri=None, makeappx=None):
        makepri = makepri or self.LIST.format(from_="/pr", to="/of")
        makeappx = makeappx or self.LIST.format(from_="/d", to="/p")
        return msix.build(self.stage, self.dir / "out", filled(), "x.msix",
                          self.tool("makepri", makepri), self.tool("makeappx", makeappx))

    def test_the_package_holds_the_programs_the_licences_and_the_source_notice(self):
        packed = self.build().read_text().splitlines()
        for want in ("AppxManifest.xml", "resources.pri", "device-center.exe", "dcx.exe",
                     "LICENSE.txt", "NOTICE.txt", "SOURCE.txt", "THIRD-PARTY-LICENSES.md",
                     "licenses/third-party/a-1.0/LICENSE", "Assets/StoreLogo.scale-100.png"):
            self.assertIn(want, packed)
        self.assertNotIn("LICENSE", packed)
        self.assertTrue((self.stage / "LICENSE").is_file(), "the stage is only read")

    def test_makepri_sees_the_logos_and_no_program(self):
        seen = self.dir / "seen"
        extra = f"\npathlib.Path({str(seen)!r}).write_text('\\n'.join(names))"
        self.build(makepri=self.LIST.format(from_="/pr", to="/of") + extra)
        names = seen.read_text().splitlines()
        self.assertEqual([n for n in names if not n.startswith("Assets/")], ["AppxManifest.xml"])

    def test_a_tool_that_fails_or_writes_nothing_is_a_problem(self):
        with self.assertRaisesRegex(msix.Problem, "makeappx ended with 3"):
            self.build(makeappx="sys.exit(3)")
        with self.assertRaisesRegex(msix.Problem, "wrote no"):
            self.build(makeappx="pass")

    def test_a_missing_file_is_a_problem(self):
        (self.stage / "SOURCE").unlink()
        with self.assertRaisesRegex(msix.Problem, "missing SOURCE"):
            self.build()


if __name__ == "__main__":
    unittest.main()

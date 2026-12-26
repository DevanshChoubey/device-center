#!/usr/bin/env python3
"""Tests for scripts/aur.py. Run: python3 -B -I scripts/test_aur.py"""

import contextlib
import importlib.util
import io
import shutil
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("aur", HERE / "aur.py")
aur = importlib.util.module_from_spec(spec)
spec.loader.exec_module(aur)

NAMES = [name for files in aur.PACKAGES.values() for name in files.values()]
# Made up: a different checksum for each file.
SUMS = "".join(f"{str(i) * 64}  {name.format('9.8.7')}\n" for i, name in enumerate(NAMES, 1))


class Aur(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        shutil.copytree(HERE.parent / "packaging/aur", self.root / "packaging/aur")

    def update(self, version, text):
        with contextlib.redirect_stdout(io.StringIO()):
            aur.update(self.root, version, aur.checksums(text))

    def read(self, folder, name):
        return (self.root / folder / name).read_text(encoding="utf-8")

    def test_the_committed_srcinfo_is_the_one_of_its_pkgbuild(self):
        for folder in aur.PACKAGES:
            with self.subTest(folder=folder):
                self.assertEqual(
                    self.read(folder, ".SRCINFO"), aur.srcinfo(self.root / folder / "PKGBUILD")
                )

    def test_a_new_version_is_written_everywhere(self):
        for folder in aur.PACKAGES:
            path = self.root / folder / "PKGBUILD"
            path.write_text(aur.replace(path.read_text(encoding="utf-8"), "pkgrel", "4"))
        self.update("9.8.7", SUMS)
        sums = aur.checksums(SUMS)
        for folder, files in aur.PACKAGES.items():
            with self.subTest(folder=folder):
                build, info = self.read(folder, "PKGBUILD"), self.read(folder, ".SRCINFO")
                self.assertIn("\npkgver=9.8.7\npkgrel=1\n", build)
                self.assertIn("\tpkgver = 9.8.7\n\tpkgrel = 1\n", info)
                for name, file in files.items():
                    sha = sums[file.format("9.8.7")]
                    self.assertIn(f"\n{name}=('{sha}')\n", build)
                    self.assertIn(f"\t{name} = {sha}\n", info)
                    source = name.replace("sha256sums", "source")
                    url = f"{aur.RELEASES}/v9.8.7/{file.format('9.8.7')}"
                    self.assertIn(f"\t{source} = {url}\n", info)

    def test_the_same_version_keeps_its_pkgrel(self):
        self.update("9.8.7", SUMS)
        path = self.root / "packaging/aur/device-center/PKGBUILD"
        path.write_text(path.read_text(encoding="utf-8").replace("pkgrel=1", "pkgrel=2"))
        self.update("9.8.7", SUMS)
        self.assertIn("\npkgrel=2\n", path.read_text(encoding="utf-8"))

    def test_a_missing_file_changes_nothing(self):
        before = [self.read(folder, "PKGBUILD") for folder in aur.PACKAGES]
        with self.assertRaisesRegex(ValueError, "vendor"):
            self.update("9.8.7", "".join(SUMS.splitlines(keepends=True)[:-1]))
        self.assertEqual(before, [self.read(folder, "PKGBUILD") for folder in aur.PACKAGES])

    def test_a_broken_list_is_refused(self):
        for text in ("not a list\n", SUMS + SUMS, "abc  file\n"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                aur.checksums(text)


if __name__ == "__main__":
    unittest.main()

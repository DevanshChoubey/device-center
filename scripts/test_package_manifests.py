#!/usr/bin/env python3
"""Tests for scripts/package_manifests.py. Run: python3 -B -I scripts/test_package_manifests.py"""

import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("package_manifests", HERE / "package_manifests.py")
pm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pm)


class Manifests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        shutil.copytree(HERE.parent / "packaging", self.root / "packaging")

    def change(self, path, old, new):
        file = self.root / path
        text = file.read_text(encoding="utf-8")
        self.assertIn(old, text)
        file.write_text(text.replace(old, new, 1), encoding="utf-8")

    def test_the_manifests_match_the_published_release(self):
        self.assertEqual(pm.problems(self.root), [])

    def test_a_wrong_checksum_is_found_in_each_manifest(self):
        sums = pm.published(self.root)
        for path in (pm.FLATPAK, pm.AUR, pm.RPM):
            for arch in ("amd64", "arm64"):
                with self.subTest(path=path, arch=arch):
                    right = next(s for name, s in sums.items() if name.endswith(f"_{arch}.deb"))
                    self.change(path, right, "0" * 64)
                    found = pm.problems(self.root)
                    self.assertEqual(len(found), 1, found)
                    self.assertIn(path, found[0])
                    self.assertIn(arch, found[0])
                    self.change(path, "0" * 64, right)

    def test_swapped_architectures_are_found(self):
        sums = pm.published(self.root)
        amd64, arm64 = (
            next(s for name, s in sums.items() if name.endswith(f"_{arch}.deb"))
            for arch in ("amd64", "arm64")
        )
        for path in (pm.FLATPAK, pm.AUR, pm.RPM):
            with self.subTest(path=path):
                self.change(path, amd64, "swap")
                self.change(path, arm64, amd64)
                self.change(path, "swap", arm64)
                self.assertEqual(len([p for p in pm.problems(self.root) if path in p]), 2)

    def test_an_old_version_is_found_in_each_manifest(self):
        version = pm.published_version(pm.published(self.root))
        for path, text in (
            (pm.FLATPAK, "device-center_{}_amd64.deb"),
            (pm.AUR, "pkgver={}"),
            (pm.RPM, "Version:        {}"),
            (pm.METAINFO, '<release version="{}"'),
        ):
            with self.subTest(path=path):
                self.change(path, text.format(version), text.format("0.0.1"))
                self.assertTrue(any(path in p for p in pm.problems(self.root)))


class Dependencies(unittest.TestCase):
    def test_the_deb_depends_on_the_libraries_the_window_needs(self):
        # winit 0.30.13 opens these when it starts. On X11 a missing one stops the app:
        # x11/xdisplay.rs `XConnection::new` and common/xkb/mod.rs `from_x11_xkb`.
        control = (HERE.parent / "packaging/linux/control.in").read_text(encoding="utf-8")
        depends = next(l for l in control.splitlines() if l.startswith("Depends: "))
        packages = depends.removeprefix("Depends: ").split(", ")
        for package in ("libx11-6", "libx11-xcb1", "libxcursor1", "libxi6", "libxkbcommon-x11-0"):
            with self.subTest(package=package):
                self.assertIn(package, packages)


if __name__ == "__main__":
    unittest.main()

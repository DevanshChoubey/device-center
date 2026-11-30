#!/usr/bin/env python3
"""Tests for the pure rules of third-party-licenses.py. Run: python3 -B -I scripts/test_third_party_licenses.py"""
import importlib.util
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("tpl", os.path.join(HERE, "third-party-licenses.py"))
tpl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tpl)


class LicenceText(unittest.TestCase):
    def test_real_licence_files_count(self):
        for f in ("LICENSE", "LICENSE-MIT", "LICENCE.md", "COPYING", "COPYING.LESSER", "UNLICENSE",
                  "LICENSES/MIT.txt", "LICENSE/APACHE"):
            self.assertTrue(tpl.has_licence_text([f], None), f)

    def test_notice_authors_copyright_do_not_count(self):
        for files in (["AUTHORS"], ["COPYRIGHT"], ["NOTICE"], ["AUTHORS", "COPYRIGHT", "NOTICE"]):
            self.assertFalse(tpl.has_licence_text(files, None), files)

    def test_declared_license_file_counts(self):
        self.assertTrue(tpl.has_licence_text(["terms.txt"], "terms.txt"))

    def test_other_files_are_still_collected(self):
        with tempfile.TemporaryDirectory() as d:
            for f in ("AUTHORS", "NOTICE", "COPYRIGHT", "README.md"):
                open(os.path.join(d, f), "w").close()
            self.assertEqual(tpl.licence_files(d, None), ["AUTHORS", "COPYRIGHT", "NOTICE"])


class Election(unittest.TestCase):
    def test_plain_or_lists_offering_apache(self):
        for s in ("Apache-2.0", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT OR Zlib OR Apache-2.0"):
            self.assertTrue(tpl.offers_apache(s), s)

    def test_everything_else_is_refused(self):
        for s in ("", "MIT", "MIT AND Apache-2.0", "Apache-2.0 WITH LLVM-exception",
                  "Apache-2.0 WITH LLVM-exception OR MIT", "(MIT OR Apache-2.0)",
                  "MIT OR (Apache-2.0 AND BSD-2-Clause)", "MIT/Apache-2.0", "MIT OR Apache-2.0 AND X",
                  "Apache-2.0-or-later", "MIT OR Apache-2.0 WITH LLVM-exception"):
            self.assertFalse(tpl.offers_apache(s), s)


class StdNotice(unittest.TestCase):
    def test_missing_html_fails(self):
        with tempfile.TemporaryDirectory() as sysroot, tempfile.TemporaryDirectory() as out:
            with self.assertRaises(SystemExit):
                tpl.std_notice(sysroot, out)

    def test_present_html_is_copied_and_row_is_truthful(self):
        with tempfile.TemporaryDirectory() as sysroot, tempfile.TemporaryDirectory() as out:
            doc = os.path.join(sysroot, "share", "doc", "rust")
            os.makedirs(doc)
            with open(os.path.join(doc, "COPYRIGHT-library.html"), "w") as fh:
                fh.write("<html></html>")
            row = tpl.std_notice(sysroot, out)
            self.assertTrue(os.path.isfile(os.path.join(out, "licenses", "rust-std",
                                                        "COPYRIGHT-library.html")))
            self.assertIn("licenses/rust-std/COPYRIGHT-library.html", row)
            for needle in ("Apache-2.0 OR MIT", "memchr", "Unlicense OR MIT", "Unicode-3.0"):
                self.assertIn(needle, row)
            self.assertNotIn("used under Apache-2.0", row)


class MainPath(unittest.TestCase):
    """Runs main() on small fake crates, with `run` (cargo, rustc) replaced."""

    APACHE = "Apache License\nVersion 2.0, January 2004\n"

    def run_main(self, crates):
        """crates: {name: (spdx, {relative file: text})}; returns (exit code, THIRD-PARTY text)."""
        import json
        with tempfile.TemporaryDirectory() as d:
            packages = []
            for name, (spdx, files) in crates.items():
                cdir = os.path.join(d, "reg", f"{name}-1.0.0")
                os.makedirs(cdir)
                for rel, text in files.items():
                    os.makedirs(os.path.dirname(os.path.join(cdir, rel)), exist_ok=True)
                    with open(os.path.join(cdir, rel), "w") as fh:
                        fh.write(text)
                packages.append({"name": name, "version": "1.0.0", "source": "registry+x",
                                 "license": spdx, "license_file": None,
                                 "manifest_path": os.path.join(cdir, "Cargo.toml")})
            doc = os.path.join(d, "sysroot", "share", "doc", "rust")
            os.makedirs(doc)
            open(os.path.join(doc, "COPYRIGHT-library.html"), "w").close()
            tree = "".join(f"{n} v1.0.0\n" for n in crates)

            def fake(cmd):
                if cmd[:2] == ["cargo", "tree"]:
                    return tree
                if cmd[:2] == ["cargo", "metadata"]:
                    return json.dumps({"packages": packages})
                if cmd[0] == "rustc":
                    return os.path.join(d, "sysroot")
                return ""

            out = os.path.join(d, "out")
            old_run, old_argv = tpl.run, sys.argv
            tpl.run, sys.argv = fake, ["x", "x86_64-unknown-linux-gnu", out]
            try:
                code = tpl.main()
            finally:
                tpl.run, sys.argv = old_run, old_argv
            md = os.path.join(out, "THIRD-PARTY-LICENSES.md")
            return code, open(md).read() if os.path.isfile(md) else ""

    def test_authors_only_crate_with_no_election_fails(self):
        code, _ = self.run_main({"plain": ("MIT", {"AUTHORS": "someone"})})
        self.assertEqual(code, 1)

    def test_election_needs_a_plain_or_list(self):
        for spdx in ("MIT AND Apache-2.0", "Apache-2.0 WITH LLVM-exception"):
            code, _ = self.run_main({"egui": (spdx, {"AUTHORS": "x"}), "enum-map": (
                "Apache-2.0", {"LICENSES/Apache-2.0.txt": self.APACHE})})
            self.assertEqual(code, 1, spdx)

    def test_elected_crate_with_only_notice_passes(self):
        code, md = self.run_main({"egui": ("MIT OR Apache-2.0", {"NOTICE": "n"}), "enum-map": (
            "Apache-2.0", {"LICENSES/Apache-2.0.txt": self.APACHE})})
        self.assertEqual(code, 0)
        self.assertIn("elected from `MIT OR Apache-2.0`", md)


if __name__ == "__main__":
    unittest.main()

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


class PathDependency(unittest.TestCase):
    def test_workspace_paths_on_every_os(self):
        for where in ("/home/u/device-center/crates/dc-api", "C:\\a\\crates\\dc-api",
                      "D:/a/crates/dc-api", "\\\\server\\share\\dc-api"):
            self.assertTrue(tpl.is_path_dependency(where), where)

    def test_registry_markers_are_not_paths(self):
        for where in (None, "", "*", "proc-macro", "registry+https://x"):
            self.assertFalse(tpl.is_path_dependency(where), where)


class SystemRuntime(unittest.TestCase):
    def test_only_windows_builds_name_microsofts_c_runtime(self):
        self.assertIn("Microsoft C runtime", tpl.c_runtime_row("x86_64-pc-windows-msvc"))
        for triple in ("x86_64-unknown-linux-gnu", "aarch64-apple-darwin"):
            self.assertEqual(tpl.c_runtime_row(triple), "")

    def test_the_row_has_the_tables_four_columns(self):
        self.assertEqual(tpl.c_runtime_row("x86_64-pc-windows-msvc").count("|"), 5)


class Recorded(unittest.TestCase):
    """Licence texts recorded from upstream for crates that ship none (packaging/third-party)."""

    def make(self, root, label, files):
        os.makedirs(os.path.join(root, label))
        for f in files:
            open(os.path.join(root, label, f), "w").close()

    def test_no_directory_means_nothing_recorded(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertEqual(tpl.recorded_files(root, "x-1.0.0"), [])

    def test_recorded_text_and_provenance_are_returned(self):
        with tempfile.TemporaryDirectory() as root:
            self.make(root, "x-1.0.0", ["LICENSE.txt", "PROVENANCE.txt"])
            self.assertEqual(tpl.recorded_files(root, "x-1.0.0"), ["LICENSE.txt", "PROVENANCE.txt"])

    def test_recording_is_per_version(self):
        with tempfile.TemporaryDirectory() as root:
            self.make(root, "x-1.0.0", ["LICENSE.txt", "PROVENANCE.txt"])
            self.assertEqual(tpl.recorded_files(root, "x-1.0.1"), [])

    def test_missing_provenance_fails(self):
        with tempfile.TemporaryDirectory() as root:
            self.make(root, "x-1.0.0", ["LICENSE.txt"])
            with self.assertRaises(SystemExit):
                tpl.recorded_files(root, "x-1.0.0")

    def test_provenance_without_licence_text_fails(self):
        with tempfile.TemporaryDirectory() as root:
            self.make(root, "x-1.0.0", ["PROVENANCE.txt", "NOTICE"])
            with self.assertRaises(SystemExit):
                tpl.recorded_files(root, "x-1.0.0")

    def test_every_committed_recording_is_complete(self):
        root = os.path.join(HERE, "..", "packaging", "third-party")
        labels = sorted(os.listdir(root))
        self.assertTrue(labels)
        for label in labels:
            files = tpl.recorded_files(root, label)
            self.assertIn("PROVENANCE.txt", files, label)
            with open(os.path.join(root, label, "PROVENANCE.txt"), encoding="utf-8") as fh:
                text = fh.read()
            self.assertIn("https://github.com/", text, label)
            self.assertIn("Recorded ", text, label)


class Footer(unittest.TestCase):
    def test_libdbus_is_named_only_where_it_is_linked(self):
        self.assertIn("libdbus", tpl.footer("x86_64-unknown-linux-gnu"))
        for triple in ("x86_64-pc-windows-msvc", "aarch64-apple-darwin"):
            self.assertNotIn("libdbus", tpl.footer(triple), triple)
            self.assertIn("LICENSE", tpl.footer(triple), triple)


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

    def run_main(self, crates, recorded=None):
        """crates: {name: (spdx, {relative file: text})}; recorded: {label: {file: text}};
        returns (exit code, THIRD-PARTY text)."""
        import json
        with tempfile.TemporaryDirectory() as d:
            rec_root = os.path.join(d, "recorded")
            os.makedirs(rec_root)
            for label, files in (recorded or {}).items():
                os.makedirs(os.path.join(rec_root, label))
                for rel, text in files.items():
                    with open(os.path.join(rec_root, label, rel), "w") as fh:
                        fh.write(text)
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
            old_run, old_argv, old_root = tpl.run, sys.argv, tpl.RECORDED_ROOT
            tpl.run, sys.argv = fake, ["x", "x86_64-unknown-linux-gnu", out]
            tpl.RECORDED_ROOT = rec_root
            try:
                code = tpl.main()
            finally:
                tpl.run, sys.argv, tpl.RECORDED_ROOT = old_run, old_argv, old_root
            md = os.path.join(out, "THIRD-PARTY-LICENSES.md")
            shipped = os.path.join(out, "licenses", "third-party", "plain-1.0.0", "LICENSE.txt")
            self.recorded_shipped = os.path.isfile(shipped)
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

    def test_recorded_upstream_text_passes_and_is_shipped(self):
        code, md = self.run_main({"plain": ("MIT", {"README.md": "r"})}, recorded={
            "plain-1.0.0": {"LICENSE.txt": "MIT text", "PROVENANCE.txt": "from upstream"}})
        self.assertEqual(code, 0)
        self.assertTrue(self.recorded_shipped)
        self.assertIn("recorded from upstream", md)
        self.assertIn("licenses/third-party/plain-1.0.0/PROVENANCE.txt", md)

    def test_recording_for_another_version_does_not_count(self):
        code, _ = self.run_main({"plain": ("MIT", {"README.md": "r"})}, recorded={
            "plain-0.9.0": {"LICENSE.txt": "MIT text", "PROVENANCE.txt": "from upstream"}})
        self.assertEqual(code, 1)


if __name__ == "__main__":
    unittest.main()

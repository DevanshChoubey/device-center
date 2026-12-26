#!/usr/bin/env python3
"""Tests for scripts/site-models.py and scripts/site-page.py. Run: python3 -B -I scripts/test_site.py"""

import contextlib
import importlib.util
import io
import re
import shutil
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sm, sp = load("site-models"), load("site-page")
SOURCES = ["README.md", "docs/devices.md", "docs/confirmed.json", "docs/input-id-audit.md", "docs/popular-mice.md",
           "docs/research/input/rongyuan-models.md", "site", "crates/dc-protocol/src"]


class Copy(unittest.TestCase):
    """Works on a copy of the files, so a test can change them."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for source in SOURCES:
            here, there = HERE.parent / source, self.root / source
            there.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(here, there) if here.is_dir() else shutil.copyfile(here, there)

    def change(self, path, old, new):
        file = self.root / path
        text = file.read_text(encoding="utf-8")
        self.assertIn(old, text)
        file.write_text(text.replace(old, new, 1), encoding="utf-8")

    def run_main(self, module, *args):
        said = io.StringIO()
        with contextlib.redirect_stderr(said), contextlib.redirect_stdout(said):
            code = module.main(list(args), self.root)
        return code, said.getvalue()


class Models(Copy):
    def state(self, brand, model):
        return next(e[2] for e in sm.models(self.root) if e[:2] == [brand, model])

    def refused(self, says):
        with self.assertRaisesRegex(sm.Unreadable, says):
            sm.models(self.root)

    def test_every_source_can_be_read_and_each_state_is_there(self):
        # Made up here from the documents by hand, not copied from the script's output.
        for brand, model, state in [
            ("Sony", "WH-1000XM4", "tried"), ("Sony", "WH-1000XM5", "change"), ("Sony", "LinkBuds Clip", "shown"),
            ("Jabra", "Elite 85t", "change"), ("Jabra", "Elite 75t", "name"), ("Edifier", "XS3", "name"),
            ("Edifier", "X5 Pro", "change"), ("Apple", "AirPods Max 2", "change"),
            ("Apple", "AirPods 3rd Gen", "shown"), ("Beats", "Fit Pro", "change"),
            ("Redmi", "Buds 4 Active", "change"), ("Redmi", "Buds 3", "shown"), ("Redmi", "Buds 6 Play", "change"),
            ("Huawei", "FreeBuds SE", "change"), ("Huawei", "FreeBuds Studio", "shown"),
            ("Huawei", "FreeLace", "name"), ("CMF", "Clip Pro", "change"), ("Nothing", "Ear (open)", "change"),
            ("Razer", "Naga Epic Chroma", "shown"), ("Razer", "Basilisk V3 Pro", "tried"),
            ("SteelSeries", "Prime Wireless", "shown"), ("SteelSeries", "Rival Pro", "change"),
            ("Corsair", "Nightsword RGB", "change"), ("Corsair", "Harpoon RGB Wireless", "shown"),
            ("MonsGeek", "M5W", "shown"), ("Akko", "5075B Plus", "change"),
        ]:
            with self.subTest(brand=brand, model=model):
                self.assertEqual(self.state(brand, model), state)

    def test_only_what_an_owner_reported_is_tried(self):
        tried = [e for e in sm.models(self.root) if e[2] == "tried"]
        self.assertEqual(len(tried), sm.read(self.root, "docs/confirmed.json").count('"model":'))
        self.assertTrue(all(e[4] for e in tried))

    def test_check_says_when_the_list_is_old(self):
        self.assertEqual(self.run_main(sm)[0], 0)
        self.assertEqual(self.run_main(sm, "--check"), (0, ""))
        self.change("site/models.js", "WH-1000XM5", "WH-1000XM55")
        code, said = self.run_main(sm, "--check")
        self.assertEqual(code, 1)
        self.assertIn("not up to date", said)

    def test_an_error_leaves_the_list_as_it_was(self):
        before = (self.root / "site/models.js").read_bytes()
        self.change("docs/devices.md", "| Earbuds | Sony | WF-1000XM5 | 🟡", "| Earbuds | Sony | WF-1000XM5 | ?")
        code, said = self.run_main(sm)
        self.assertEqual(code, 2)
        self.assertIn("WF-1000XM5", said)
        self.assertEqual((self.root / "site/models.js").read_bytes(), before)

    def test_a_sentence_it_does_not_know_is_refused(self):
        self.change("docs/devices.md", "not tested on hardware; the app (G136) and `dcx` show some settings and change none", "it might do things")
        self.refused("no state fits")

    def test_a_sentence_that_says_two_things_is_refused(self):
        self.change("docs/devices.md", "not tested on hardware; the app (G136) and `dcx` show some settings and change none",
                    "settings in the app (G137) and `dcx`; show some settings and change none")
        self.refused("both fit")

    def test_a_wrong_number_of_other_models_is_refused(self):
        self.change("docs/devices.md", "the other 27 models", "the other 26 models")
        self.refused("27 names are left")

    def test_a_name_the_code_does_not_have_is_refused(self):
        self.change("docs/devices.md", "| Redmi Buds 4 Active |", "| Redmi Buds 4 Aktive |")
        self.refused("4 Aktive")

    def test_a_missing_cell_is_refused(self):
        self.change("docs/devices.md", "| Earbuds | Sony | WF-1000XM5 |", "| Sony | WF-1000XM5 |")
        self.refused("cells instead of")

    def test_a_mouse_without_a_name_or_with_a_new_kind_of_entry_is_refused(self):
        self.change("crates/dc-protocol/src/input/razer/has.rs", "Has::new(&[0x0064]", "Has::new(&[0x0F64]")
        self.refused("0F64")

    def test_a_tried_device_must_be_in_both_places(self):
        self.change("docs/confirmed.json", "MonsGeek M1 V5 TMR", "MonsGeek M1 V6 TMR")
        self.refused("M1 V6 TMR")

    def test_a_device_tried_on_another_system_needs_new_words_on_the_page(self):
        self.change("docs/confirmed.json", '["Linux"]', '["Linux", "Windows"]')
        self.refused("Linux only")


class Page(Copy):
    def page(self):
        return (self.root / "site/index.html").read_text(encoding="utf-8")

    def test_the_page_in_the_repository_is_right(self):
        self.assertEqual(self.run_main(sp, "--check"), (0, ""))

    def test_a_rename_is_one_command_and_can_be_undone(self):
        before = self.page()
        new = ("--name", "Sample Name", "--package", "sample", "--repository", "https://github.com/someone/sample",
               "--address", "https://sample.example/")
        self.assertEqual(self.run_main(sp, *new), (0, ""))
        for old in ("Device Center", "device-center", "DevanshChoubey", "github.io"):
            self.assertNotIn(old, self.page())
        self.assertIn("https://sample.example/pictures/card.jpg", self.page())
        old = ("--name", "Device Center", "--package", "device-center", "--repository",
               "https://github.com/DevanshChoubey/device-center", "--address", "https://devanshchoubey.github.io/device-center/")
        self.assertEqual(self.run_main(sp, *old), (0, ""))
        self.assertEqual(self.page(), before)

    def test_the_name_is_nowhere_else(self):
        for file in ("page.js", "style.css", "models.js"):
            self.assertNotIn("Device Center", (self.root / "site" / file).read_text(encoding="utf-8"))

    def test_an_address_of_someone_else_is_found(self):
        self.change("site/index.html", 'src="page.js"', 'src="https://cdn.example/page.js"')
        self.assertEqual(self.run_main(sp, "--check")[0], 1)

    def test_the_video_is_shown_only_when_it_is_there(self):
        without = re.sub(r"<!--.*?-->", "", self.page(), flags=re.S)
        self.assertNotIn("<video", without)
        (self.root / "site/video.mp4").write_bytes(b"")
        self.assertEqual(self.run_main(sp, "--check")[0], 1)
        self.assertEqual(self.run_main(sp)[0], 0)
        self.assertIn("<video", re.sub(r"<!--.*?-->", "", self.page(), flags=re.S))
        (self.root / "site/video.mp4").unlink()
        self.assertEqual(self.run_main(sp)[0], 0)
        self.assertNotIn("<video", re.sub(r"<!--.*?-->", "", self.page(), flags=re.S))

    def test_every_file_the_page_asks_for_is_there_and_small(self):
        wanted = re.findall(r'(?:src|href)="([\w./-]+\.\w+)"', self.page())
        wanted += [part.split()[0] for found in re.findall(r'srcset="([^"]+)"', self.page()) for part in found.split(",")]
        self.assertGreater(len(wanted), 15)
        for file in wanted:
            if file != "video.mp4":
                self.assertTrue((HERE.parent / "site" / file).is_file(), file)
        size = sum(f.stat().st_size for f in (HERE.parent / "site").rglob("*") if f.is_file() and f.name != "video.mp4")
        self.assertLess(size, 1_000_000)


if __name__ == "__main__":
    unittest.main()

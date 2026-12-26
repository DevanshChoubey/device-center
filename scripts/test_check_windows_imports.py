#!/usr/bin/env python3
"""Tests for check-windows-imports.py, on made-up programs.
Run: python3 -B -I scripts/test_check_windows_imports.py"""
import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("cwi", HERE / "check-windows-imports.py")
cwi = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cwi)

# The section's place in memory and in the file differ, as in real programs.
ADDRESS, RAW = 0x3000, 0x400


def program(imports=(), delayed=(), magic=0x20B):
    """A 64-bit Windows program (PE format, Microsoft Learn) with only headers and import tables."""
    tables = (len(imports) + 1) * 20 + (len(delayed) + 1) * 32
    names, places = b"", []
    for name in (*imports, *delayed):
        places.append(ADDRESS + tables + len(names))
        names += name.encode() + b"\0"
    now, later = places[:len(imports)], places[len(imports):]
    body = b"".join(struct.pack("<5I", 0, 0, 0, p, 0) for p in now) + bytes(20)
    delayed_at = ADDRESS + len(body)
    body += b"".join(struct.pack("<8I", 1, p, 0, 0, 0, 0, 0, 0) for p in later) + bytes(32) + names
    directories = [(0, 0)] * 16
    directories[1] = (ADDRESS, 1) if imports else (0, 0)
    directories[13] = (delayed_at, 1) if delayed else (0, 0)
    optional = struct.pack("<H", magic).ljust(108, b"\0") + struct.pack("<I", 16)
    optional += b"".join(struct.pack("<II", *d) for d in directories)
    header = b"MZ".ljust(0x3C, b"\0") + struct.pack("<I", 0x40)
    header += b"PE\0\0" + struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, len(optional), 0) + optional
    header += b".rdata\0\0" + struct.pack("<IIII", len(body), ADDRESS, len(body), RAW) + bytes(16)
    return header.ljust(RAW, b"\0") + body


class Imports(unittest.TestCase):
    def test_both_tables_are_read(self):
        data = program(["KERNEL32.dll", "ntdll.dll"], ["d3d12.dll"])
        self.assertEqual(cwi.imported(data), ["KERNEL32.dll", "ntdll.dll", "d3d12.dll"])
        self.assertEqual(cwi.imported(program([], ["a.dll"])), ["a.dll"])

    def test_other_files_and_cut_ones_are_unreadable(self):
        whole = program(["KERNEL32.dll"])
        for data in (b"", b"\x7fELF", b"MZ", program(["a.dll"], magic=0x10B),
                     whole[:0x60], whole[:RAW + 10], whole[:-4]):
            with self.subTest(len(data)), self.assertRaises(cwi.Unreadable):
                cwi.imported(data)


class Check(unittest.TestCase):
    def run_on(self, *programs):
        out, err = io.StringIO(), io.StringIO()
        with tempfile.TemporaryDirectory() as temp:
            paths = []
            for i, data in enumerate(programs):
                paths.append(str(Path(temp) / f"{i}.exe"))
                Path(paths[-1]).write_bytes(data)
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = cwi.main(paths)
        return code, err.getvalue()

    def test_windows_own_libraries_pass(self):
        names = ["KERNEL32.dll", "msvcrt.dll", "api-ms-win-core-synch-l1-2-0.dll", "bcrypt.dll"]
        self.assertEqual(self.run_on(program(names)), (0, ""))

    def test_each_runtime_library_fails_in_either_table(self):
        for name in ("VCRUNTIME140.dll", "vcruntime140_1.dll", "MSVCP140.dll", "MSVCR120.dll",
                     "api-ms-win-crt-heap-l1-1-0.dll", "ucrtbase.dll", "VCOMP140.DLL"):
            for data in (program(["KERNEL32.dll", name]), program(["KERNEL32.dll"], [name])):
                with self.subTest(name):
                    code, said = self.run_on(data)
                    self.assertEqual(code, 1)
                    self.assertIn(name, said)

    def test_one_bad_program_among_good_ones_fails(self):
        good, bad = program(["KERNEL32.dll"]), program(["VCRUNTIME140.dll"])
        self.assertEqual(self.run_on(good, bad)[0], 1)
        self.assertEqual(self.run_on(bad, good)[0], 1)

    def test_what_cannot_be_checked_fails(self):
        self.assertEqual(self.run_on(program())[0], 1)
        self.assertEqual(self.run_on(b"no program")[0], 1)
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(cwi.main(["/no/such/file.exe"]), 1)
            self.assertEqual(cwi.main([]), 2)


if __name__ == "__main__":
    unittest.main()

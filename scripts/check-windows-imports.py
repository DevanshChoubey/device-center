#!/usr/bin/env python3
"""Fails when a Windows program needs a runtime library that a clean Windows does not have.

VCRUNTIME*.dll, MSVCP*.dll and the like come with the "Visual C++ Redistributable", which our
setup does not install: without it Windows does not start the program at all. The build links the
C runtime into the programs (.cargo/config.toml), and this reads the import tables of the finished
files, so a build that lost the setting is seen even on a computer that has the libraries.

Usage: scripts/check-windows-imports.py <program.exe>...    (runs on every system)
"""
import re
import struct
import sys

# The C and C++ runtime. The Universal CRT (ucrtbase, api-ms-win-crt-*) is part of Windows 10, but
# a program that asks for it was built against the runtime's DLLs. msvcrt.dll is Windows' own.
RUNTIME = re.compile(
    r"(vcruntime|msvcp|msvcr\d|concrt|vccorlib|vcomp|ucrtbase|api-ms-win-crt-).*", re.IGNORECASE)
IMPORTS, DELAYED = 1, 13


class Unreadable(Exception):
    """The file is not a whole Windows program."""


def unpack(form, data, at):
    try:
        return struct.unpack_from("<" + form, data, at)
    except struct.error:
        raise Unreadable("the file ends too early") from None


def text(data, at):
    end = data.find(b"\0", at)
    if not 0 <= at < len(data) or end < 0:
        raise Unreadable("a library's name is outside the file")
    return data[at:end].decode("ascii", "replace")


def imported(data):
    """The names of the libraries the program loads, at its start or later."""
    if data[:2] != b"MZ":
        raise Unreadable("not a Windows program")
    (pe,) = unpack("I", data, 0x3C)
    if data[pe:pe + 4] != b"PE\0\0":
        raise Unreadable("not a Windows program")
    (count,) = unpack("H", data, pe + 6)
    (optional_size,) = unpack("H", data, pe + 20)
    optional = pe + 24
    (magic,) = unpack("H", data, optional)
    if magic != 0x20B:
        raise Unreadable("not a 64-bit Windows program")
    (directories,) = unpack("I", data, optional + 108)
    sections = [unpack("IIII", data, optional + optional_size + 40 * i + 8) for i in range(count)]

    def offset(address):
        for size, start, raw_size, raw in sections:
            if start <= address < start + max(size, raw_size):
                return raw + address - start
        raise Unreadable(f"address {address:#x} is in no section")

    names = []
    # An entry's size, and where in it the address of the library's name is.
    for directory, size, name_at in ((IMPORTS, 20, 12), (DELAYED, 32, 4)):
        if directory >= directories:
            continue
        (table,) = unpack("I", data, optional + 112 + 8 * directory)
        if table == 0:
            continue
        at = offset(table)
        while (name := unpack("I", data, at + name_at)[0]) != 0:
            names.append(text(data, offset(name)))
            at += size
    return names


def problem(path):
    """What is wrong with the program at `path`, or None."""
    try:
        with open(path, "rb") as file:
            names = imported(file.read())
    except (OSError, Unreadable) as error:
        return f"cannot be read: {error}"
    if not names:
        return "imports nothing, so its import table was not found"
    needed = sorted({n for n in names if RUNTIME.fullmatch(n)}, key=str.lower)
    if needed:
        return ("does not start on a Windows without the Visual C++ Redistributable, it needs "
                + ", ".join(needed) + " (is .cargo/config.toml used, and no RUSTFLAGS set?)")
    print(f"{path}: {len(names)} libraries, all part of Windows: "
          + ", ".join(sorted(names, key=str.lower)))
    return None


def main(paths):
    if not paths:
        print(__doc__, file=sys.stderr)
        return 2
    failed = False
    for path in paths:
        if found := problem(path):
            print(f"{path}: {found}", file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

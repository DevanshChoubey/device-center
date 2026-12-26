#!/usr/bin/env python3
"""Collects the licence texts of everything third-party that is linked into the release binaries.

Usage: scripts/third-party-licenses.py <target-triple> <out-dir>

The linked set is what `cargo tree -e normal,no-proc-macro --no-default-features --features update -p dc-app
-p dc-cli --target <triple>` prints: the real release build's normal dependencies, without dev
dependencies, build-script dependencies or proc-macro crates (which run at build time and are not
linked). `cargo metadata` is used only for each crate's directory and licence fields. Crates are
fetched first (`cargo fetch --locked`), so a cold registry works.

For every linked crate outside this workspace it:
  * copies the top-level LICENSE*, LICENCE*, COPYING*, NOTICE*, UNLICENSE*, COPYRIGHT* and
    AUTHORS* files, the files of a top-level LICENSES/ or LICENSE/ directory, and the file named by
    `license-file` (only when it stays inside the crate), into
    <out-dir>/licenses/third-party/<name>-<version>/. Only LICENSE*, LICENCE*, COPYING*,
    UNLICENSE*, a LICENSES/ file or the `license-file` count as licence text; AUTHORS, COPYRIGHT
    and NOTICE are shipped but do not satisfy the check;
  * lists name, version, SPDX expression and what was shipped in <out-dir>/THIRD-PARTY-LICENSES.md.

A crate that ships no licence text may be used under Apache-2.0 only if it is named in ELECTED
below and its SPDX expression is a plain `A OR B` list (or just `Apache-2.0`) with Apache-2.0 as
one alternative; `AND`, `WITH`, parentheses and `/` are refused. The one Apache-2.0 text shipped for them is
<out-dir>/licenses/Apache-2.0.txt, copied verbatim from a crate's own file (never retyped).
A crate that ships no licence text and offers no Apache-2.0 alternative (MIT-only crates on macOS,
for example) may instead have its upstream licence text recorded in
packaging/third-party/<name>-<version>/: the upstream files, unchanged, plus PROVENANCE.txt naming
where each came from (URL at a commit). The recording is per version, so a dependency update
fails the run until the new version is recorded.
A crate with no licence text, no recorded election and no recorded text fails the run. The Rust standard library
(std, core and alloc, not seen by cargo) gets its own row and the toolchain's
COPYRIGHT-library.html under licenses/rust-std/; the run fails when the sysroot lacks that file.
Windows builds also get a row for Microsoft's C runtime, which is linked in (.cargo/config.toml).
"""
import json
import os
import re
import shutil
import subprocess
import sys

# On Linux dc-app has dc-mouse-helper among its dependencies, so what that program links is listed too.
ROOTS = ("dc-app", "dc-cli")
PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT", "AUTHORS")
LICENCE_DIRS = ("LICENSES", "LICENSE", "LICENCES", "LICENCE")
# Crates that ship no licence text in their package and offer Apache-2.0 (alone or as one of
# two options). Used under Apache-2.0; checked against each crate's SPDX expression.
ELECTED = {
    "accesskit", "accesskit_atspi_common", "accesskit_consumer", "accesskit_unix",
    "accesskit_winit", "custom_debug", "ecolor", "eframe", "egui", "egui-wgpu", "egui-winit",
    "egui_extras", "emath", "epaint", "profiling", "spirv",
    # For typing through a Linux desktop. The packages of kbvm 0.2.0, debug-fn 1.0.0, isnt 0.2.0, linearize 0.1.8 and
    # secure-execution 0.1.0 say `MIT OR Apache-2.0` in their Cargo.toml and ship no text of their own (read 2026-12-25).
    "debug-fn", "isnt", "kbvm", "linearize", "secure-execution",
    # Windows and macOS builds only.
    "accesskit_windows", "accesskit_macos", "objc2-app-kit", "objc2-core-foundation",
    "objc2-core-graphics", "objc2-metal", "objc2-quartz-core",
}
APACHE_NAMES = ("Apache-2.0.txt", "LICENSE-APACHE", "LICENSE-APACHE.txt")
# Only these count as licence text (AUTHORS, COPYRIGHT and NOTICE are collected but do not).
TEXT_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "UNLICENSE")
APACHE_PREFERRED = "enum-map"
SPDX_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9.+-]*$")
RECORDED_ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packaging",
                             "third-party")
PROVENANCE = "PROVENANCE.txt"
WINDOWS_PATH = re.compile(r"^(?:[A-Za-z]:[\\/]|\\\\)")


def run(cmd: list[str]) -> str:
    return subprocess.check_output(cmd, text=True)


def inside(base: str, path: str) -> bool:
    base, path = os.path.realpath(base), os.path.realpath(path)
    return path == base or path.startswith(base + os.sep)


def licence_files(src: str, lic_file: str | None) -> list[str]:
    """Relative paths of the licence-bearing files of the package at `src`."""
    found = set()
    for entry in os.listdir(src):
        full = os.path.join(src, entry)
        if os.path.isfile(full) and entry.upper().startswith(PREFIXES):
            found.add(entry)
        elif os.path.isdir(full) and entry.upper() in LICENCE_DIRS:
            for root, _, files in os.walk(full):
                for f in files:
                    found.add(os.path.relpath(os.path.join(root, f), src))
    if lic_file:
        full = os.path.join(src, lic_file)
        if not inside(src, full):
            raise SystemExit(f"license-file {lic_file!r} of {src} leaves the package directory")
        if os.path.isfile(full):
            found.add(os.path.normpath(lic_file))
    return sorted(f for f in found if inside(src, os.path.join(src, f)))


def has_licence_text(files: list[str], lic_file: str | None) -> bool:
    """True when `files` holds a real licence text, not only AUTHORS, COPYRIGHT or NOTICE."""
    declared = os.path.normpath(lic_file) if lic_file else None
    for f in files:
        parts = f.split(os.sep)
        if f == declared or len(parts) > 1 or parts[0].upper().startswith(TEXT_PREFIXES):
            return True  # a file in LICENSES/ (the only subdirectories collected) also counts
    return False


def is_path_dependency(where: str | None) -> bool:
    """True when `cargo tree` printed a filesystem path after the version (a workspace crate),
    on Unix (`/...`) and on Windows (`C:\\...`, `C:/...`, `\\\\server\\...`)."""
    return bool(where) and (where.startswith("/") or bool(WINDOWS_PATH.match(where)))


def recorded_files(root: str, label: str) -> list[str]:
    """The files recorded from upstream for crate `label` (`<name>-<version>`), or [] if none.

    Exits when a recording exists but has no PROVENANCE.txt or no licence text.
    """
    src = os.path.join(root, label)
    if not os.path.isdir(src):
        return []
    files = sorted(f for f in os.listdir(src) if os.path.isfile(os.path.join(src, f)))
    if PROVENANCE not in files:
        raise SystemExit(f"{src} has no {PROVENANCE}: a recorded licence must say where it came from")
    if not has_licence_text([f for f in files if f != PROVENANCE], None):
        raise SystemExit(f"{src} holds no licence text (LICENSE*, LICENCE*, COPYING*, UNLICENSE*)")
    return files


def footer(triple: str) -> str:
    """The closing line of THIRD-PARTY-LICENSES.md; libdbus is linked only into Linux builds."""
    if "-linux-" in triple:
        return ("The licences of this project and of the vendored libdbus C code are in "
                "`LICENSE`, `LICENSING.md` and `NOTICE`; the Inter font's is in "
                "`licenses/Inter-OFL-1.1.txt`.\n")
    return ("The licences of this project are in `LICENSE`, `LICENSING.md` and `NOTICE`;"
            " the Inter font's is in `licenses/Inter-OFL-1.1.txt`.\n")


def c_runtime_row(triple: str) -> str:
    """The table's row for the C runtime linked into Windows builds (.cargo/config.toml), or ""."""
    if "-windows-msvc" not in triple:
        return ""
    return ("| Microsoft C runtime (libcmt, libvcruntime, libucrt) | of the compiler used | "
            "Microsoft's licence terms for Visual Studio and the Windows SDK; no free licence. A System "
            "Library in the sense of section 1 of the AGPL-3.0: its source is not part of ours | "
            "<https://visualstudio.microsoft.com/license-terms/> |\n")


def offers_apache(spdx: str) -> bool:
    """True for `Apache-2.0` or a plain `A OR B [OR ...]` list with Apache-2.0 as one item."""
    items = spdx.strip().split(" OR ")
    return all(SPDX_ID.match(i) for i in items) and "Apache-2.0" in items


def std_notice(sysroot: str, out: str) -> str:
    """Copies the toolchain's COPYRIGHT-library.html and returns the std row's licence text.

    Exits when the sysroot has no such file: the standard library's bundled components have
    their own licences and notices, and the row must point at them.
    """
    src = os.path.join(sysroot, "share", "doc", "rust", "COPYRIGHT-library.html")
    if not os.path.isfile(src):
        raise SystemExit(f"{src} is missing: the Rust standard library notice cannot be shipped")
    dest = os.path.join(out, "licenses", "rust-std")
    os.makedirs(dest, exist_ok=True)
    shutil.copyfile(src, os.path.join(dest, "COPYRIGHT-library.html"))
    return ("Apache-2.0 OR MIT for the Rust project's own code (parts Apache-2.0 WITH "
            "LLVM-exception); bundled components keep their own licences, for example memchr "
            "Unlicense OR MIT and the Unicode tables in core Unicode-3.0. Full list, texts and "
            "notices: `licenses/rust-std/COPYRIGHT-library.html`")


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    triple, out = sys.argv[1], sys.argv[2]

    run(["cargo", "fetch", "--locked", "--target", triple])
    tree = run([
        "cargo", "tree", "--locked", "-e", "normal,no-proc-macro", "--no-default-features", "--features", "update",
        "--target", triple, "--prefix", "none", "--format", "{p}",
        *[a for r in ROOTS for a in ("-p", r)],
    ])
    linked = set()
    for line in tree.splitlines():
        m = re.match(r"^(\S+) v(\S+)(?: \((.*?)\))?", line.strip())
        if not m:
            continue
        name, version, where = m.groups()
        if is_path_dependency(where):  # a path dependency: this workspace
            continue
        linked.add((name, version))
    if not linked:
        print("cargo tree listed no third-party crates", file=sys.stderr)
        return 1

    meta = json.loads(run([
        "cargo", "metadata", "--format-version", "1", "--locked", "--no-default-features", "--features", "update",
        "--filter-platform", triple,
    ]))
    pkgs = {(p["name"], p["version"]): p for p in meta["packages"] if p["source"]}
    missing = sorted(f"{n}-{v}" for n, v in linked if (n, v) not in pkgs)
    if missing:
        print("linked crates missing from cargo metadata: " + ", ".join(missing), file=sys.stderr)
        return 1

    dest_root = os.path.join(out, "licenses", "third-party")
    shutil.rmtree(dest_root, ignore_errors=True)
    rows, failures, elected, recorded = [], [], [], []
    apache_sources = []
    for name, version in sorted(linked):
        p = pkgs[(name, version)]
        src = os.path.dirname(p["manifest_path"])
        label = f"{name}-{version}"
        spdx = p.get("license") or ""
        files = licence_files(src, p.get("license_file"))
        if has_licence_text(files, p.get("license_file")):
            for f in files:
                dst = os.path.join(dest_root, label, f)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(os.path.join(src, f), dst)
                if os.path.basename(f) in APACHE_NAMES:
                    apache_sources.append((name != APACHE_PREFERRED, os.path.join(src, f)))
            rows.append((name, version, spdx or "(see licence file)", ", ".join(
                f"`licenses/third-party/{label}/{f}`" for f in files)))
        elif name in ELECTED and offers_apache(spdx):
            elected.append(label)
            rows.append((name, version, spdx,
                         f"none in the crate; used under Apache-2.0 (elected from `{spdx}`): "
                         "`licenses/Apache-2.0.txt`"))
        elif rec := recorded_files(RECORDED_ROOT, label):
            recorded.append(label)
            for f in rec:
                dst = os.path.join(dest_root, label, f)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(os.path.join(RECORDED_ROOT, label, f), dst)
            rows.append((name, version, spdx, "none in the crate; recorded from upstream: " + ", ".join(
                f"`licenses/third-party/{label}/{f}`" for f in rec)))
        else:
            failures.append(f"{label} (SPDX: {spdx or 'none'}; files: {', '.join(files) or 'none'})")
    if failures:
        print("no licence text and no recorded Apache-2.0 election: " + "; ".join(failures),
              file=sys.stderr)
        return 1

    # One verbatim Apache-2.0 text, taken from a crate's own file.
    apache_text = None
    for _, path in sorted(apache_sources):
        with open(path, encoding="utf-8", errors="strict") as fh:
            text = fh.read()
        if "Apache License" in text and "Version 2.0, January 2004" in text:
            apache_text = path
            break
    if elected and not apache_text:
        print("no crate ships a verbatim Apache-2.0 text to copy", file=sys.stderr)
        return 1
    os.makedirs(os.path.join(out, "licenses"), exist_ok=True)
    if apache_text:
        shutil.copyfile(apache_text, os.path.join(out, "licenses", "Apache-2.0.txt"))

    # The Rust standard library.
    std_note = std_notice(run(["rustc", "--print", "sysroot"]).strip(), out)

    with open(os.path.join(out, "THIRD-PARTY-LICENSES.md"), "w", encoding="utf-8") as md:
        md.write(f"# Third-party licences\n\nEverything third-party linked into the `{triple}` "
                 "binaries (release build, `--no-default-features` plus `update`): the crates that "
                 "`cargo tree -e normal,no-proc-macro` lists, and the Rust standard library. "
                 f"{len(rows)} crates.\n\n")
        md.write("| Crate | Version | Licence (SPDX) | Licence text |\n"
                 "| :--- | :--- | :--- | :--- |\n")
        md.write(f"| Rust standard library (std, core, alloc) | toolchain | {std_note} | "
                 "in the licence column |\n")
        md.write(c_runtime_row(triple))
        for name, ver, spdx, text in rows:
            md.write(f"| {name} | {ver} | {spdx.replace('|', '/')} | {text} |\n")
        md.write("\n" + footer(triple))
    print(f"third-party crates linked: {len(rows)}; with licence files: "
          f"{len(rows) - len(elected) - len(recorded)}; recorded from upstream: {len(recorded)}; "
          f"used under an elected Apache-2.0: {len(elected)}; "
          "rust std notice file: yes")
    for e in elected:
        print(f"  elected Apache-2.0, no file in crate: {e}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

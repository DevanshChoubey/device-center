#!/usr/bin/env python3
"""Collects the licence texts of every third-party crate linked into the release binaries.

Usage: scripts/third-party-licenses.py <target-triple> <out-dir>

Reads `cargo metadata --format-version 1 --filter-platform <triple> --locked --offline` for the
workspace with `--no-default-features` (the feature set of the release build), walks the resolved
dependency graph from the two shipped packages (dc-app, dc-cli) along normal dependencies only, so
dev dependencies and build scripts' dependencies are left out, and so are proc-macro crates (they
run at build time and are not linked). Then, for each package that does not live in this
workspace:

  * copies its top-level LICENSE*, LICENCE*, COPYING*, NOTICE* and UNLICENSE* files (and the file
    named by `license-file`) into <out-dir>/licenses/third-party/<name>-<version>/;
  * lists name, version, SPDX expression and files in <out-dir>/THIRD-PARTY-LICENSES.md.

It fails when a package has neither a licence file nor an SPDX expression. A package with an SPDX
expression and no file is listed, named on stderr and in the summary line; no text is invented.
"""
import json
import os
import shutil
import subprocess
import sys

ROOTS = ("dc-app", "dc-cli")
PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    triple, out = sys.argv[1], sys.argv[2]
    meta = json.loads(
        subprocess.check_output(
            [
                "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
                "--no-default-features", "--filter-platform", triple,
            ],
            text=True,
        )
    )
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    workspace = set(meta["workspace_members"])
    roots = [i for i in workspace if pkgs[i]["name"] in ROOTS]
    if len(roots) != len(ROOTS):
        print("dc-app and dc-cli not found in the workspace", file=sys.stderr)
        return 1

    def is_proc_macro(pkg) -> bool:
        return any("proc-macro" in t["kind"] for t in pkg["targets"])

    seen, stack = set(roots), list(roots)
    while stack:
        for dep in nodes[stack.pop()]["deps"]:
            # kind None is a normal dependency; "build" and "dev" are not linked.
            if not any(k["kind"] is None for k in dep["dep_kinds"]):
                continue
            pid = dep["pkg"]
            if pid in seen or is_proc_macro(pkgs[pid]):
                continue
            seen.add(pid)
            stack.append(pid)

    third = sorted(
        (pkgs[i] for i in seen if i not in workspace), key=lambda p: (p["name"], p["version"])
    )
    dest_root = os.path.join(out, "licenses", "third-party")
    shutil.rmtree(dest_root, ignore_errors=True)
    rows, no_file, failures = [], [], []
    for p in third:
        src = os.path.dirname(p["manifest_path"])
        names = {
            f for f in os.listdir(src)
            if f.upper().startswith(PREFIXES) and os.path.isfile(os.path.join(src, f))
        }
        lf = p.get("license_file")
        if lf and os.path.isfile(os.path.join(src, lf)):
            names.add(lf)
        spdx = p.get("license") or ""
        label = f'{p["name"]}-{p["version"]}'
        if not names and not spdx:
            failures.append(label)
        if not names:
            no_file.append(label)
        for f in sorted(names):
            d = os.path.join(dest_root, label, os.path.dirname(f))
            os.makedirs(d, exist_ok=True)
            shutil.copyfile(os.path.join(src, f), os.path.join(dest_root, label, f))
        rows.append((p["name"], p["version"], spdx or "(see licence file)", sorted(names)))
    if failures:
        print("no licence file and no SPDX expression: " + ", ".join(failures), file=sys.stderr)
        return 1

    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "THIRD-PARTY-LICENSES.md"), "w", encoding="utf-8") as md:
        md.write(f"# Third-party licences\n\nCrates linked into the `{triple}` binaries "
                 f"(`--no-default-features` release build), with the licence files copied from "
                 f"each crate. {len(rows)} crates.\n\n")
        md.write("| Crate | Version | Licence (SPDX) | Licence files |\n| :--- | :--- | :--- | :--- |\n")
        for name, ver, spdx, names in rows:
            files = ", ".join(f"`licenses/third-party/{name}-{ver}/{f}`" for f in names) or \
                "none shipped by the crate"
            md.write(f"| {name} | {ver} | {spdx.replace('|', '/')} | {files} |\n")
        md.write("\nThe licences of this project and of the vendored C code it links "
                 "are in `LICENSE`, `LICENSING.md` and `NOTICE`.\n")
    print(f"third-party crates: {len(rows)}; with licence files: {len(rows) - len(no_file)}; "
          f"SPDX only (no file): {len(no_file)}")
    for n in no_file:
        print(f"  SPDX only, no licence file: {n}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

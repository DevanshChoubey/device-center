#!/usr/bin/env bash
# Keeps `unsafe` confined to the src/sys/ of the platform FFI crates, dc-transport-linux,
# dc-transport-macos, dc-transport-windows, dc-desktop-macos and dc-desktop-windows (rule B1):
#  1. every other crate uses the workspace lint table;
#  2. each platform crate's [lints.*] tables equal the root [workspace.lints.*] ones, except the
#     four lines that tighten unsafe handling;
#  3. no unsafe fn/impl/trait/extern/block outside a platform crate's src/sys/;
#  4. `allow(unsafe_code ..)` / `expect(unsafe_code ..)` only in a platform crate's src/sys/mod.rs.
set -euo pipefail
cd "$(dirname "$0")/.."

fail=0
platform_crates="crates/dc-transport-linux crates/dc-transport-macos crates/dc-transport-windows crates/dc-desktop-macos crates/dc-desktop-windows"
is_platform() {
  for c in $platform_crates; do [ "$1" = "$c" ] && return 0; done
  return 1
}

for toml in crates/*/Cargo.toml; do
  is_platform "$(dirname "$toml")" && continue
  if ! awk '/^\[lints\]/{f=1;next} /^\[/{f=0} f && /^workspace[[:space:]]*=[[:space:]]*true/{ok=1} END{exit !ok}' "$toml"; then
    echo "$toml must contain [lints] workspace = true"
    fail=1
  fi
done

for macos in $platform_crates; do
  [ -d "$macos" ] || continue
  python3 -I - "$macos/Cargo.toml" Cargo.toml <<'PY' || fail=1
import re, sys

def section(path, name):
    """Non-comment, non-blank lines of the `[name]` table."""
    out, on = [], False
    for line in open(path, encoding="utf-8"):
        s = line.strip()
        if s.startswith("["):
            on = s == f"[{name}]"
            continue
        if on and s and not s.startswith("#"):
            out.append(s)
    return out

allowed = {
    "rust": {'unsafe_op_in_unsafe_fn = "deny"'},
    "clippy": {
        'undocumented_unsafe_blocks = "deny"',
        'multiple_unsafe_ops_per_block = "deny"',
    },
}
ok = True
for table in ("rust", "clippy"):
    crate = section(sys.argv[1], f"lints.{table}")
    root = section(sys.argv[2], f"workspace.lints.{table}")
    extra = [l for l in crate if l not in root]
    missing = [l for l in root if l not in crate]
    if table == "rust":
        # unsafe_code differs by design: "forbid" at the root, "deny" here.
        want_missing = ['unsafe_code = "forbid"']
        want_extra = ['unsafe_code = "deny"', *sorted(allowed["rust"])]
    else:
        want_missing, want_extra = [], sorted(allowed["clippy"])
    if sorted(missing) != sorted(want_missing) or sorted(extra) != sorted(want_extra):
        print(f"[lints.{table}] of {sys.argv[1]} differs from the workspace table:")
        print(f"  not in crate: {missing}\n  only in crate: {extra}")
        ok = False
sys.exit(0 if ok else 1)
PY

  hits=$(grep -rnE '^\s*(pub(\([a-z]+\))?\s+)?unsafe\s+(fn|impl|trait|extern)|unsafe\s*\{' \
    "$macos/src" --include='*.rs' | grep -v "^$macos/src/sys/" || true)
  if [ -n "$hits" ]; then
    echo "unsafe code outside $macos/src/sys/:"
    echo "$hits"
    fail=1
  fi
done

# Any crate, any file: the lint may be relaxed only in src/sys/mod.rs of a platform crate.
allows=$(grep -rnE '(allow|expect)\(\s*unsafe_code' crates --include='*.rs' \
  | grep -vE '^crates/dc-(transport|desktop)-(linux|macos|windows)/src/sys/mod\.rs:' || true)
if [ -n "$allows" ]; then
  echo "allow(unsafe_code) is only permitted in a platform crate's src/sys/mod.rs:"
  echo "$allows"
  fail=1
fi

exit "$fail"

#!/usr/bin/env bash
# Packages the two release binaries as
#   <out-dir>/device-center-<version>-<target>.tar.gz
# The archive holds one top-level directory, device-center-<version>-<target>/, filled by
# scripts/stage-release.sh (which documents each file and the asset licence check), with:
#   device-center, dc                       the binaries
#   LICENSE, LICENSING.md, NOTICE           our licence and the upstream notices
#   README.md, CHANGELOG.md
#   licenses/Inter-OFL-1.1.txt              licence of the embedded Inter font
#   SOURCE                                  where the corresponding source is (GPL-3.0 section 6)
#   licenses/Apache-2.0.txt                 verbatim Apache-2.0 text, for crates without their own
#   THIRD-PARTY-LICENSES.md                 every crate linked into the binaries, with its SPDX id
#   licenses/third-party/<crate>-<version>/ the crate's LICENSE*, LICENCE*, COPYING*, UNLICENSE*,
#                                           LICENSES/ files, plus any NOTICE*, COPYRIGHT*, AUTHORS*
#   licenses/rust-std/COPYRIGHT-library.html  the Rust standard library's licences and notices
# (these come from scripts/third-party-licenses.py, which fails the packaging when a crate has no
# real licence text and no recorded Apache-2.0 election, or when the std notice file is missing).
# Every file under assets/fonts and crates/dc-app/assets that the app embeds must be covered by a
# licence entry below; a new asset without one fails the build instead of shipping unlicensed.
#
# Usage: scripts/package-release.sh <version> <target> <bin-dir> <out-dir>
set -euo pipefail

version=${1:?usage: package-release.sh <version> <target> <bin-dir> <out-dir>}
target=${2:?missing target}
bin_dir=${3:?missing bin-dir}
out_dir=${4:?missing out-dir}

root=$(cd "$(dirname "$0")/.." && pwd)
name="device-center-${version}-${target}"
mkdir -p "$out_dir"
out_dir=$(cd "$out_dir" && pwd)
bin_dir=$(cd "$bin_dir" && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
dir="$stage/$name"
mkdir -p "$dir"
chmod 0755 "$dir"
"$root/scripts/stage-release.sh" "$version" "$target" "$bin_dir" "$dir"

# Reproducible archive: sorted names, fixed owner, mtime from the last commit (or SOURCE_DATE_EPOCH).
epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 0)}
tarball="$out_dir/$name.tar.gz"
(
  cd "$stage"
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -cf - "$name" \
    | gzip -n -9 > "$tarball"
)

# Check what was written (no `grep -q` here: it can SIGPIPE the printf under pipefail): everything promised is there, and the binaries are executable.
listing=$(tar -tvzf "$tarball")
for want in device-center dc LICENSE LICENSING.md NOTICE README.md CHANGELOG.md \
  licenses/Inter-OFL-1.1.txt THIRD-PARTY-LICENSES.md SOURCE licenses/Apache-2.0.txt; do
  if ! printf '%s\n' "$listing" | grep -E " ${name}/${want}\$" > /dev/null; then
    echo "archive is missing $want" >&2
    exit 1
  fi
done
if ! printf '%s\n' "$listing" | grep -E " ${name}/licenses/third-party/[^/]+/[^/]+\$" > /dev/null; then
  echo "archive has no third-party licence files" >&2
  exit 1
fi
echo "third-party licence files in the archive: $(printf '%s\n' "$listing" | grep -cE " ${name}/licenses/third-party/[^/]+/[^/]+\$")" >&2
for bin in device-center dc; do
  if ! printf '%s\n' "$listing" | grep -E " ${name}/${bin}\$" | grep '^-rwxr-xr-x' > /dev/null; then
    echo "$bin is not executable in the archive" >&2
    exit 1
  fi
done
echo "$tarball"

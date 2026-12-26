#!/usr/bin/env bash
# Packages the two release binaries as
#   <out-dir>/device-center-<version>-<target>.tar.gz   (Linux and macOS)
#   <out-dir>/device-center-<version>-<target>.zip      (Windows)
# The archive holds one top-level directory, device-center-<version>-<target>/, with:
#   device-center, dcx                       the binaries (device-center.exe, dcx.exe on Windows)
#   LICENSE, LICENSING.md, NOTICE           our licence and the upstream notices
#   README.md, CHANGELOG.md
#   licenses/Inter-OFL-1.1.txt              licence of the embedded Inter font
#   SOURCE                                  where the corresponding source is (AGPL-3.0 section 6)
#   licenses/Apache-2.0.txt                 verbatim Apache-2.0 text, for crates without their own
#   THIRD-PARTY-LICENSES.md                 every crate linked into the binaries, with its SPDX id
#   licenses/third-party/<crate>-<version>/ the crate's LICENSE*, LICENCE*, COPYING*, UNLICENSE*,
#                                           LICENSES/ files, plus any NOTICE*, COPYRIGHT*, AUTHORS*
#   licenses/rust-std/COPYRIGHT-library.html  the Rust standard library's licences and notices
# (these come from scripts/third-party-licenses.py, which fails the packaging when a crate has no
# real licence text and no recorded Apache-2.0 election, or when the std notice file is missing).
# The files are staged by scripts/stage-release.sh, which also checks that every embedded asset has
# a licence entry.
#
# With <stage-copy>, the staged directory is also copied there (it must not exist yet), so the
# installers (packaging/*/package.*) ship exactly the same files as the archive.
#
# Needs GNU tar (`gtar` on macOS), gzip, and python3 (or $PYTHON) on the PATH; on Windows (Git
# Bash) 7-Zip's `7z` and `cygpath`.
#
# Usage: scripts/package-release.sh <version> <target> <bin-dir> <out-dir> [<stage-copy>]
set -euo pipefail

version=${1:?usage: package-release.sh <version> <target> <bin-dir> <out-dir> [<stage-copy>]}
target=${2:?missing target}
bin_dir=${3:?missing bin-dir}
out_dir=${4:?missing out-dir}
stage_copy=${5:-}
if [ -n "$stage_copy" ] && [ -e "$stage_copy" ]; then
  echo "$stage_copy already exists" >&2
  exit 1
fi

case "$target" in
  *-windows-*) exe=.exe ;;
  *) exe= ;;
esac
# GNU tar for the reproducible archive (macOS's own tar is bsdtar).
tar_cmd=tar
command -v gtar > /dev/null && tar_cmd=gtar
if [ -z "$exe" ] && ! "$tar_cmd" --version | head -n 1 | grep GNU > /dev/null; then
  echo "$tar_cmd is not GNU tar; install it (macOS: gtar)" >&2
  exit 1
fi
# $PYTHON overrides (the Windows job sets it: there `python3` can be the Microsoft Store stub).
python_cmd=${PYTHON:-python3}
# Windows (Git Bash): native programs get native paths.
native() {
  if command -v cygpath > /dev/null; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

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

# Check what was staged: everything promised is there. The archive is checked again below.
for want in "device-center$exe" "dcx$exe" LICENSE LICENSING.md NOTICE README.md CHANGELOG.md \
  licenses/Inter-OFL-1.1.txt THIRD-PARTY-LICENSES.md SOURCE licenses/Apache-2.0.txt \
  licenses/rust-std/COPYRIGHT-library.html; do
  if [ ! -f "$dir/$want" ]; then
    echo "staged directory is missing $want" >&2
    exit 1
  fi
done
if [ -z "$(find "$dir/licenses/third-party" -mindepth 2 -type f | head -n 1)" ]; then
  echo "staged directory has no third-party licence files" >&2
  exit 1
fi
if [ -n "$stage_copy" ]; then
  mkdir -p "$(dirname "$stage_copy")"
  cp -R "$dir" "$stage_copy"
fi

if [ -n "$exe" ]; then
  zip="$out_dir/$name.zip"
  rm -f "$zip"
  (cd "$stage" && 7z a -tzip -bd "$(native "$zip")" "$name" > /dev/null)
  listing=$(7z l -ba "$(native "$zip")")
  for want in "device-center$exe" "dcx$exe" THIRD-PARTY-LICENSES.md SOURCE LICENSE; do
    # 7z lists Windows separators.
    if ! printf '%s\n' "$listing" | tr -d '\r' | tr '\\' / | grep -E " ${name}/${want}\$" > /dev/null; then
      echo "zip is missing $want" >&2
      exit 1
    fi
  done
  echo "$zip"
  exit 0
fi

# Reproducible archive: sorted names, fixed owner, mtime from the last commit (or SOURCE_DATE_EPOCH).
epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 0)}
tarball="$out_dir/$name.tar.gz"
(
  cd "$stage"
  "$tar_cmd" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -cf - "$name" \
    | gzip -n -9 > "$tarball"
)

# Check what was written (no `grep -q` here: it can SIGPIPE the printf under pipefail): everything promised is there, and the binaries are executable.
listing=$("$tar_cmd" -tvzf "$tarball")
bins=(device-center dcx)
case "$target" in *-linux-*) bins+=(mouse-helper) ;; esac
for want in "${bins[@]}" LICENSE LICENSING.md NOTICE README.md CHANGELOG.md \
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
for bin in "${bins[@]}"; do
  if ! printf '%s\n' "$listing" | grep -E " ${name}/${bin}\$" | grep '^-rwxr-xr-x' > /dev/null; then
    echo "$bin is not executable in the archive" >&2
    exit 1
  fi
done
echo "$tarball"

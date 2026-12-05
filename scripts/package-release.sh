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
# Every file under assets/fonts and crates/dc-app/assets that the app embeds must be covered by a
# licence entry below; a new asset without one fails the build instead of shipping unlicensed.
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

# Embedded third-party assets: <path under repo>:<destination in the archive>.
#   assets/fonts/InterVariable.ttf    Inter, SIL OFL 1.1 (assets/fonts/LICENSE.txt)
# The SVG icons and art under crates/dc-app/assets come from the design mock, which states
# (design/mock/NOTES.md) that its device drawings and icons are our own line art; they are covered
# by LICENSE and carry no third-party licence.
third_party_licences=(
  "assets/fonts/LICENSE.txt:licenses/Inter-OFL-1.1.txt"
)
covered_assets=(
  "assets/fonts/InterVariable.ttf"
  "assets/fonts/LICENSE.txt"
)

# Fail when an asset appears that no licence entry accounts for. `find` runs first, so a failure
# (a renamed directory) stops the script instead of passing an empty loop.
assets=$(cd "$root" && find assets crates/dc-app/assets -type f | LC_ALL=C sort)
while IFS= read -r asset; do
  case "$asset" in
    crates/dc-app/assets/icons/*.svg | crates/dc-app/assets/art/*.svg) continue ;;
  esac
  found=0
  for known in "${covered_assets[@]}"; do
    [ "$asset" = "$known" ] && found=1
  done
  if [ "$found" -eq 0 ]; then
    echo "asset $asset has no licence entry in scripts/package-release.sh" >&2
    exit 1
  fi
done <<< "$assets"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
dir="$stage/$name"
mkdir -p "$dir/licenses"
chmod 0755 "$dir" "$dir/licenses"

for bin in device-center dcx; do
  if [ ! -x "$bin_dir/$bin$exe" ]; then
    echo "missing executable $bin_dir/$bin$exe" >&2
    exit 1
  fi
  install -m 0755 "$bin_dir/$bin$exe" "$dir/$bin$exe"
done
for doc in LICENSE LICENSING.md NOTICE README.md CHANGELOG.md; do
  install -m 0644 "$root/$doc" "$dir/$doc"
done
for entry in "${third_party_licences[@]}"; do
  install -m 0644 "$root/${entry%%:*}" "$dir/${entry##*:}"
done

repo=$(sed -n 's/^repository = "\(.*\)"$/\1/p' "$root/Cargo.toml")
tag="v${version}"
case "$target" in
  *-linux-*)
    deps="    published on crates.io (https://crates.io/crates/<name>/<version>), including libdbus-sys,
    whose crate holds the C sources of the libdbus that is linked in (see NOTICE);" ;;
  *)
    deps="    published on crates.io (https://crates.io/crates/<name>/<version>);" ;;
esac
cat > "$dir/SOURCE" <<SRC
Corresponding source of device-center ${version}
================================================

device-center is free software under AGPL-3.0-or-later (see LICENSE). The complete corresponding
source of the binaries in this archive is:

  * this project, at tag ${tag}:
      ${repo}/tree/${tag}
      ${repo}/archive/refs/tags/${tag}.tar.gz
  * every dependency, at the exact version pinned in Cargo.lock of that tag. The versions are
${deps}
  * the Rust standard library of the Rust 1.100 toolchain named in rust-toolchain.toml.

The release page also carries device-center-${version}-vendor.tar.gz: this project's source at
${tag} together with all crate sources fetched by 'cargo vendor' (its dependencies
resolve offline after unpacking), so the source is available from the same place as the binaries.
Build command of the binaries:
  cargo build --release --locked --no-default-features --target ${target} -p dc-app -p dc-cli
SRC
(cd "$root" && "$python_cmd" scripts/third-party-licenses.py "$target" "$(native "$dir")")
find "$dir" -type d -exec chmod 0755 {} +
find "$dir" -type f ! -name "device-center$exe" ! -name "dcx$exe" -exec chmod 0644 {} +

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
for want in device-center dcx LICENSE LICENSING.md NOTICE README.md CHANGELOG.md \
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
for bin in device-center dcx; do
  if ! printf '%s\n' "$listing" | grep -E " ${name}/${bin}\$" | grep '^-rwxr-xr-x' > /dev/null; then
    echo "$bin is not executable in the archive" >&2
    exit 1
  fi
done
echo "$tarball"

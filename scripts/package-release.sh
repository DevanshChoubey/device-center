#!/usr/bin/env bash
# Packages the two release binaries as
#   <out-dir>/device-center-<version>-<target>.tar.gz
# The archive holds one top-level directory, device-center-<version>-<target>/, with:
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

for bin in device-center dc; do
  if [ ! -x "$bin_dir/$bin" ]; then
    echo "missing executable $bin_dir/$bin" >&2
    exit 1
  fi
  install -m 0755 "$bin_dir/$bin" "$dir/$bin"
done
for doc in LICENSE LICENSING.md NOTICE README.md CHANGELOG.md; do
  install -m 0644 "$root/$doc" "$dir/$doc"
done
for entry in "${third_party_licences[@]}"; do
  install -m 0644 "$root/${entry%%:*}" "$dir/${entry##*:}"
done

repo=$(sed -n 's/^repository = "\(.*\)"$/\1/p' "$root/Cargo.toml")
tag="v${version}"
cat > "$dir/SOURCE" <<SRC
Corresponding source of device-center ${version}
================================================

device-center is free software under GPL-3.0-or-later (see LICENSE). The complete corresponding
source of the binaries in this archive is:

  * this project, at tag ${tag}:
      ${repo}/tree/${tag}
      ${repo}/archive/refs/tags/${tag}.tar.gz
  * every dependency, at the exact version pinned in Cargo.lock of that tag. The versions are
    published on crates.io (https://crates.io/crates/<name>/<version>), including libdbus-sys,
    whose crate holds the C sources of the libdbus that is linked in (see NOTICE);
  * the Rust standard library of the Rust 1.100 toolchain named in rust-toolchain.toml.

The release page also carries device-center-${version}-vendor.tar.gz: this project's source at
${tag} together with all crate sources fetched by 'cargo vendor' (its dependencies
resolve offline after unpacking), so the source is available from the same place as the binaries.
Build command of the binaries:
  cargo build --release --locked --no-default-features -p dc-app -p dc-cli
SRC
(cd "$root" && python3 scripts/third-party-licenses.py "$target" "$dir")
find "$dir" -type d -exec chmod 0755 {} +
find "$dir" -type f ! -name device-center ! -name dc -exec chmod 0644 {} +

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

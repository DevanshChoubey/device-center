#!/usr/bin/env bash
# Fills <stage-dir> with everything a release package of device-center holds, whatever its
# format (tar.gz, MSI, dmg, ...):
#   device-center, dcx                      the binaries (device-center.exe, dcx.exe for Windows)
#   LICENSE, LICENSING.md, NOTICE           our licence and the upstream notices
#   README.md, CHANGELOG.md
#   60-device-center-headsets.rules         Linux: access to the listed headset dongles
#   60-device-center-input.rules            Linux: access to the listed mice and keyboards
#   licenses/Inter-OFL-1.1.txt              licence of the embedded Inter font
#   SOURCE                                  where the corresponding source is (AGPL-3.0 section 6)
#   licenses/Apache-2.0.txt                 verbatim Apache-2.0 text, for crates without their own
#   THIRD-PARTY-LICENSES.md                 every crate linked into the binaries, with its SPDX id
#   licenses/third-party/<crate>-<version>/ the crate's LICENSE*, LICENCE*, COPYING*, UNLICENSE*,
#                                           LICENSES/ files, plus any NOTICE*, COPYRIGHT*, AUTHORS*
#   licenses/rust-std/COPYRIGHT-library.html  the Rust standard library's licences and notices
# (the last four come from scripts/third-party-licenses.py, which fails the staging when a crate
# has no real licence text and no recorded Apache-2.0 election, or when the std notice file is
# missing).
# Every file under assets/fonts and crates/dc-app/assets that the app embeds must be covered by a
# licence entry below; a new asset without one fails the build instead of shipping unlicensed.
# SOURCE names libdbus-sys only for Linux targets (only Linux links libdbus). $PYTHON overrides
# python3 (the Windows job sets it: there `python3` can be the Microsoft Store stub); on Windows
# (Git Bash) `cygpath` gives the native path python needs.
#
# Test-only: STAGE_SKIP_THIRD_PARTY=1 skips scripts/third-party-licenses.py (so the stage then
# lacks THIRD-PARTY-LICENSES.md and the third-party licence files). Only
# scripts/test-stage-release.sh sets it; never set it when building a release.
#
# Prints nothing on stdout. Usage:
#   scripts/stage-release.sh <version> <target> <bin-dir> <stage-dir>
set -euo pipefail

version=${1:?usage: stage-release.sh <version> <target> <bin-dir> <stage-dir>}
target=${2:?missing target}
bin_dir=${3:?missing bin-dir}
dir=${4:?missing stage-dir}

root=$(cd "$(dirname "$0")/.." && pwd)
bin_dir=$(cd "$bin_dir" && pwd)
mkdir -p "$dir/licenses"
dir=$(cd "$dir" && pwd)

python_cmd=${PYTHON:-python3}
# Windows (Git Bash): native programs get native paths.
native() {
  if command -v cygpath > /dev/null; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

exe=""
case "$target" in *windows*) exe=".exe" ;; esac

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
    echo "asset $asset has no licence entry in scripts/stage-release.sh" >&2
    exit 1
  fi
done <<< "$assets"

mkdir -p "$dir/licenses"
chmod 0755 "$dir" "$dir/licenses"

bins=(device-center dcx)
case "$target" in *-linux-*) bins+=(mouse-helper) ;; esac
for bin in "${bins[@]}"; do
  if [ ! -x "$bin_dir/$bin$exe" ]; then
    echo "missing executable $bin_dir/$bin$exe" >&2
    exit 1
  fi
  install -m 0755 "$bin_dir/$bin$exe" "$dir/$bin$exe"
done
for doc in LICENSE LICENSING.md NOTICE README.md CHANGELOG.md; do
  install -m 0644 "$root/$doc" "$dir/$doc"
done
case "$target" in
  *-linux-*)
    # For whoever installs from the archive; the .deb installs it itself.
    install -m 0644 "$root/packaging/linux/60-device-center-headsets.rules" \
      "$root/packaging/linux/60-device-center-input.rules" \
      "$root/packaging/linux/io.github.DevanshChoubey.device-center.mouse-helper.policy" "$dir/" ;;
esac
for entry in "${third_party_licences[@]}"; do
  install -m 0644 "$root/${entry%%:*}" "$dir/${entry##*:}"
done

repo=$(sed -n 's/^repository = "\(.*\)"$/\1/p' "$root/Cargo.toml")
tag="v${version}"
helper_command=""
case "$target" in
  *-linux-*)
    helper_command="  cargo build --release --locked --target ${target} -p dc-mouse-helper"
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
  cargo build --release --locked --no-default-features --features update --target ${target} -p dc-app -p dc-cli
${helper_command}
SRC
if [ "${STAGE_SKIP_THIRD_PARTY:-0}" != 1 ]; then
  (cd "$root" && "$python_cmd" scripts/third-party-licenses.py "$target" "$(native "$dir")") >&2
fi
find "$dir" -type d -exec chmod 0755 {} +
find "$dir" -type f ! -name "device-center$exe" ! -name "dcx$exe" ! -name mouse-helper -exec chmod 0644 {} +

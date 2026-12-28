#!/usr/bin/env bash
# Builds the Linux .deb from the staged release directory (scripts/package-release.sh with a
# <stage-copy> argument), so the .deb ships the same binaries, licences and SOURCE as the tarball.
#
# Usage: packaging/linux/package.sh <version> <target> <stage-dir> <out-dir>
#   <version>    e.g. 0.1.1 (a leading v is removed)
#   <target>     x86_64-unknown-linux-gnu or aarch64-unknown-linux-gnu
#   <stage-dir>  the staged device-center-<version>-<target>/ directory
#   <out-dir>    where device-center_<version>_<arch>.deb is written
#
# Installs /usr/bin/device-center and /usr/bin/dcx, the .desktop file, the icon (hicolor PNGs and
# SVG), the udev rules for headset dongles and for mice and keyboards, and the licences, SOURCE and third-party licence texts under /usr/share/doc/device-center, and
# /usr/share/device-center/installed-from (the update check). Also /usr/libexec/device-center/mouse-helper and its policy
# file: the program that pkexec starts for mice of ATK, VXE, VGN, Lamzu, Pulsar, Redragon, MCHOSE, Rapoo, Ninjutso and AULA whose settings come, or may come, with
# their keys, and for the ROG Omni receiver of ASUS (crates/dc-mouse-helper).
# Needs dpkg-deb and objdump (both on Ubuntu runners). Nothing is downloaded.
set -euo pipefail

version="${1#v}"
target="${2:?missing target}"
stage="${3:?missing stage-dir}"
out="${4:?missing out-dir}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
epoch="${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}"

case "$target" in
  x86_64-unknown-linux-gnu) arch=amd64 ;;
  aarch64-unknown-linux-gnu) arch=arm64 ;;
  *) echo "package: no Debian architecture for $target" >&2; exit 2 ;;
esac
for bin in device-center dcx mouse-helper; do
  [[ -x "$stage/$bin" ]] || { echo "package: missing $stage/$bin" >&2; exit 2; }
done

# The libc6 floor is read from the binaries (the newest GLIBC_ symbol version), not guessed.
glibc=$(for bin in device-center dcx mouse-helper; do objdump -T "$stage/$bin"; done \
  | { grep -o 'GLIBC_[0-9.]*' || true; } | sed 's/^GLIBC_//' | sort -uV | tail -n 1)
if [[ -z "$glibc" ]]; then
  echo "package: no GLIBC_ symbols in the binaries; the libc6 floor cannot be set" >&2
  exit 1
fi

mkdir -p "$out"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
deb_root="$work/deb"
doc="$deb_root/usr/share/doc/device-center"
icons="$deb_root/usr/share/icons/hicolor"
rules=(60-device-center-headsets.rules 60-device-center-input.rules)
# The same place is in the policy file and in crates/dc-mouse-helper/src/lib.rs.
helper=/usr/libexec/device-center/mouse-helper
policy=/usr/share/polkit-1/actions/io.github.DevanshChoubey.device-center.mouse-helper.policy
mkdir -p "$deb_root/DEBIAN" "$deb_root/usr/lib/udev/rules.d" "$deb_root/usr/bin" "$deb_root/usr/share/applications" \
  "$icons/scalable/apps" "$doc" "$deb_root/usr/share/device-center" \
  "$deb_root${helper%/*}" "$deb_root${policy%/*}"
cp "$stage/device-center" "$stage/dcx" "$deb_root/usr/bin/"
cp "$stage/mouse-helper" "$deb_root$helper"
cp "$here/${policy##*/}" "$deb_root$policy"
cp "$here/device-center.desktop" "$deb_root/usr/share/applications/device-center.desktop"
for size in 16 24 32 48 64 128 256 512; do
  mkdir -p "$icons/${size}x${size}/apps"
  cp "$root/packaging/icon/png/device-center-${size}.png" "$icons/${size}x${size}/apps/device-center.png"
done
cp "$root/packaging/icon/device-center.svg" "$icons/scalable/apps/device-center.svg"
# Access to the listed headset dongles, mice and keyboards. udev reads new rules by itself; a device
# that is plugged in already gets them when it is plugged in again, which the app and dcx say.
for rule in "${rules[@]}"; do
  cp "$here/$rule" "$deb_root/usr/lib/udev/rules.d/$rule"
done
# Tells the update check that this copy came from the release's .deb, so it may install the next one
# (docs/updates.md). A distribution that repackages this .deb leaves the file out, or ships it
# without dpkg's own list of this package; either way the app never updates itself there.
printf 'github-release-deb\n' > "$deb_root/usr/share/device-center/installed-from"
cp "$stage/LICENSING.md" "$doc/copyright"
cp -R "$stage/licenses" "$doc/licenses"
for f in LICENSE LICENSING.md NOTICE README.md CHANGELOG.md SOURCE THIRD-PARTY-LICENSES.md; do
  cp "$stage/$f" "$doc/$f"
done
find "$deb_root" -type d -exec chmod 0755 {} +
find "$deb_root" -type f -exec chmod 0644 {} +
chmod 0755 "$deb_root/usr/bin/device-center" "$deb_root/usr/bin/dcx" "$deb_root$helper"
size_kb="$(du -sk "$deb_root" | cut -f1)"
sed -e "s/@VERSION@/$version/" -e "s/@ARCH@/$arch/" -e "s/@SIZE_KB@/$size_kb/" \
  -e "s/@GLIBC@/$glibc/" "$here/control.in" > "$deb_root/DEBIAN/control"
chmod 0644 "$deb_root/DEBIAN/control"
deb="$out/device-center_${version}_${arch}.deb"
SOURCE_DATE_EPOCH="$epoch" dpkg-deb --root-owner-group -Zxz --build "$deb_root" "$deb" > /dev/null

# Check what was written.
dpkg-deb --info "$deb" > /dev/null
contents=$(dpkg-deb --contents "$deb")
for want in ./usr/bin/device-center ./usr/bin/dcx ./usr/share/applications/device-center.desktop \
  ./usr/share/icons/hicolor/256x256/apps/device-center.png \
  ./usr/share/icons/hicolor/scalable/apps/device-center.svg \
  ./usr/share/doc/device-center/copyright ./usr/share/doc/device-center/SOURCE \
  ./usr/share/device-center/installed-from ".$helper" ".$policy" \
  "${rules[@]/#/./usr/lib/udev/rules.d/}" ./usr/share/doc/device-center/THIRD-PARTY-LICENSES.md; do
  if ! printf '%s\n' "$contents" | grep -E " ${want}\$" > /dev/null; then
    echo "package: the .deb is missing $want" >&2
    exit 1
  fi
done
# <mode> <path>: that mode, and root's. The helper runs with all rights, so nobody else may be able to change it.
has_mode() {
  if ! printf '%s\n' "$contents" | grep -E "^$1 root/root .* \.$2\$" > /dev/null; then
    echo "package: $2 is not $1 root/root in the .deb" >&2
    exit 1
  fi
}
for bin in /usr/bin/device-center /usr/bin/dcx "$helper"; do has_mode -rwxr-xr-x "$bin"; done
has_mode -rw-r--r-- "$policy"
for dir in "${helper%/*}" "${policy%/*}"; do has_mode drwxr-xr-x "$dir/"; done
echo "package: $(dpkg-deb --field "$deb" Package Version Architecture Depends | tr '\n' ' ')" >&2
echo "$deb"

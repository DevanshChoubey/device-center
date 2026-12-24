#!/usr/bin/env bash
# Builds the macOS .dmg from the staged release directory (scripts/package-release.sh with a
# <stage-copy> argument): "Device Center.app", the dcx command-line tool next to it, and the
# licences, SOURCE and third-party licence texts in a "Licences and source" folder.
#
# Usage: packaging/macos/package.sh <version> <target> <stage-dir> <out-dir>
#   <version>    e.g. 0.1.1 (a leading v is removed)
#   <target>     x86_64-apple-darwin or aarch64-apple-darwin
#   <stage-dir>  the staged device-center-<version>-<target>/ directory
#   <out-dir>    where device-center-<version>-<target>.dmg is written
#
# Needs hdiutil, iconutil, plutil, lipo and codesign, all on macOS runners. The icon comes from the
# committed PNGs in packaging/icon/png; nothing is downloaded. No certificate: the app is signed
# ad hoc and is not notarized.
set -euo pipefail

version="${1#v}"
target="${2:?missing target}"
stage="${3:?missing stage-dir}"
out="${4:?missing out-dir}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
png="$root/packaging/icon/png"
name="device-center-${version}-${target}"

case "$target" in
  x86_64-apple-darwin) want_arch=x86_64 ;;
  aarch64-apple-darwin) want_arch=arm64 ;;
  *) echo "package: not a macOS target: $target" >&2; exit 2 ;;
esac
for bin in device-center dcx; do
  [[ -x "$stage/$bin" ]] || { echo "package: missing $stage/$bin" >&2; exit 2; }
  arch=$(lipo -archs "$stage/$bin")
  [[ "$arch" == "$want_arch" ]] || { echo "package: $bin is $arch, not $want_arch" >&2; exit 1; }
done
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

app="$work/Device Center.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$stage/device-center" "$app/Contents/MacOS/device-center"
sed "s/__VERSION__/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"

# Icon: the rendered PNGs, named as iconutil expects, packed into an .icns.
iconset="$work/device-center.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  cp "$png/device-center-${size}.png" "$iconset/icon_${size}x${size}.png"
  cp "$png/device-center-$((size * 2)).png" "$iconset/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/device-center.icns"

# Ad hoc signature (no Apple Developer ID). With no bundle signature at all, macOS calls a
# downloaded app "damaged" and offers no way to open it; with an ad hoc one it says it cannot verify
# the developer, and System Settings > Privacy & Security > Open Anyway lets it run. The inner
# binary first, then the bundle, so the seal covers Info.plist and the icon.
codesign --force --sign - --timestamp=none "$app/Contents/MacOS/device-center"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

dmg_src="$work/dmg"
mkdir -p "$dmg_src/Licences and source"
cp -R "$app" "$dmg_src/"
cp "$stage/dcx" "$dmg_src/dcx"
# crates/dc-cli/build.rs embeds an Info.plist (Bluetooth usage string) in dcx; without that
# section macOS aborts a bare command-line tool on its first Bluetooth access. Signing keeps it.
plist_section=$(otool -s __TEXT __info_plist "$dmg_src/dcx")
[[ "$plist_section" == *"__info_plist"* && $(printf '%s\n' "$plist_section" | wc -l) -gt 2 ]] \
  || { echo "package: dcx has no __TEXT,__info_plist section" >&2; exit 1; }
codesign --force --sign - --timestamp=none "$dmg_src/dcx"
codesign --verify --strict --verbose=2 "$dmg_src/dcx"
# The bundle id is permanent (TCC keys the Bluetooth permission to it): read it back from the
# built binary, not from the source.
# Captured first: `grep -q` can exit early and SIGPIPE codesign, which fails under pipefail.
dcx_sig=$(codesign -dvv "$dmg_src/dcx" 2>&1)
grep -qx 'Identifier=me.devanshchoubey.device-center.dcx' <<<"$dcx_sig" \
  || { echo "package: dcx's code-signing Identifier is not me.devanshchoubey.device-center.dcx" >&2; exit 1; }
cp -R "$stage/licenses" "$dmg_src/Licences and source/licenses"
for f in LICENSE LICENSING.md NOTICE README.md CHANGELOG.md SOURCE THIRD-PARTY-LICENSES.md; do
  cp "$stage/$f" "$dmg_src/Licences and source/$f"
done
ln -s /Applications "$dmg_src/Applications"

mkdir -p "$out"
# hdiutil guesses the image size from -srcfolder and on CI runners sometimes guesses too small
# ("No space left on device"), so give it the folder's size plus room, and try once more if it
# still fails.
size_mb=$(( $(du -sm "$dmg_src" | cut -f1) + 32 ))
make_dmg() {
  hdiutil create -volname "Device Center $version" -srcfolder "$dmg_src" -size "${size_mb}m" -ov \
    -format UDZO "$out/$name.dmg" > /dev/null
}
make_dmg || { echo "package: hdiutil failed, trying once more" >&2; sleep 5; make_dmg; }
# Right after it was made the image can still be held by the system ("Resource temporarily unavailable").
# A damaged one fails every time.
verified=0
for wait in 0 5 15 30; do
  sleep "$wait"
  if hdiutil verify "$out/$name.dmg" > /dev/null; then
    verified=1
    break
  fi
  echo "package: hdiutil could not verify the .dmg" >&2
done
[[ $verified -eq 1 ]] || exit 1

# Check what was written: mount it read-only and look.
mnt="$work/mnt"
mkdir -p "$mnt"
hdiutil attach -readonly -nobrowse -mountpoint "$mnt" "$out/$name.dmg" > /dev/null
check() {
  for want in "Device Center.app/Contents/MacOS/device-center" "Device Center.app/Contents/Info.plist" \
    "Device Center.app/Contents/Resources/device-center.icns" dcx \
    "Licences and source/SOURCE" "Licences and source/THIRD-PARTY-LICENSES.md" \
    "Licences and source/LICENSE"; do
    [[ -e "$mnt/$want" ]] || { echo "package: the .dmg is missing $want" >&2; return 1; }
  done
  [[ -x "$mnt/dcx" ]] || { echo "package: dcx is not executable in the .dmg" >&2; return 1; }
  local plist="$mnt/Device Center.app/Contents/Info.plist"
  plutil -lint "$plist" > /dev/null
  [[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")" == me.devanshchoubey.device-center ]] \
    || { echo "package: wrong CFBundleIdentifier in the .dmg" >&2; return 1; }
  /usr/libexec/PlistBuddy -c 'Print :NSBluetoothAlwaysUsageDescription' "$plist" > /dev/null
  codesign --verify --strict "$mnt/dcx"
  codesign --verify --strict "$mnt/Device Center.app"
}
status=0
check || status=1
hdiutil detach "$mnt" > /dev/null || hdiutil detach -force "$mnt" > /dev/null
[[ $status -eq 0 ]] || exit 1
echo "$out/$name.dmg"

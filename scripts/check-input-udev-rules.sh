#!/usr/bin/env bash
# Checks packaging/linux/60-device-center-input.rules (or, with "headsets", 60-device-center-headsets.rules)
# against udev itself, on fake USB devices: for every line of the file that names an interface, the hidraw node of the listed interface gets "uaccess", and the node of
# another interface or of another USB id does not.
#
# Needs Linux, root, udevadm (with `verify`, systemd 254 or newer) and umockdev. Debian and Ubuntu:
#   apt-get install udev umockdev
# No device is needed or touched: the rules are put in a private mount that ends with the script.
#
# Usage: sudo scripts/check-input-udev-rules.sh [headsets]
set -euo pipefail

which=input
[ "${1:-}" = headsets ] && { which=headsets; shift; }
name=60-device-center-$which.rules
rules="$(cd "$(dirname "$0")/.." && pwd)/packaging/linux/$name"

for tool in udevadm umockdev-wrapper umockdev-run unshare; do
  command -v "$tool" > /dev/null || { echo "check-input-udev-rules: $tool is missing" >&2; exit 2; }
done
[ "$(id -u)" = 0 ] || { echo "check-input-udev-rules: run as root" >&2; exit 2; }
if [ "${1:-}" != --private ]; then
  udevadm verify "$rules"
  if [ "$which" = headsets ]; then set -- headsets; else set --; fi
  exec unshare --mount --propagation private "$0" "$@" --private
fi

mkdir -p /run/udev
mount -t tmpfs tmpfs /run/udev
mkdir /run/udev/rules.d
cp "$rules" "/run/udev/rules.d/$name"
# udev reads a file in /etc instead of the one of the same name in /run.
if [ -e "/etc/udev/rules.d/$name" ]; then
  echo "check-input-udev-rules: remove /etc/udev/rules.d/$name first, it would be read instead" >&2
  exit 2
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# 0 when a hidraw node of USB device <vendor>:<product>, interface <number>, gets the tag.
tagged() { # <vendor> <product> <interface, two hex digits>
  local usb=/devices/pci0000:00/0000:00:14.0/usb1/1-4
  local intf="$usb/1-4:1.$((16#$3))"
  local hid="$intf/0003:${1^^}:${2^^}.0001"
  cat > "$work/device" <<DEVICE
P: $usb
E: SUBSYSTEM=usb
E: DEVTYPE=usb_device
A: idVendor=$1
A: idProduct=$2

P: $intf
E: SUBSYSTEM=usb
E: DEVTYPE=usb_interface
A: bInterfaceNumber=$3

P: $hid
E: SUBSYSTEM=hid

P: $hid/hidraw/hidraw0
N: hidraw0
E: SUBSYSTEM=hidraw
E: MAJOR=240
E: MINOR=0
E: DEVNAME=/dev/hidraw0
DEVICE
  local out
  out=$(umockdev-run -d "$work/device" -- udevadm test --action=add "$hid/hidraw/hidraw0" 2>&1) \
    || { printf '%s\n' "$out" >&2; exit 1; }
  # The test must have read the file, or "no tag" would mean nothing.
  grep -F "Reading rules file: /run/udev/rules.d/$name" <<< "$out" > /dev/null \
    || { echo "check-input-udev-rules: udevadm did not read the rule file" >&2; exit 1; }
  grep -E '^TAGS=.*:uaccess:' <<< "$out" > /dev/null
}

lines=0
failed=0
while read -r vendor product interface; do
  lines=$((lines + 1))
  other=01
  [ "$interface" = 01 ] && other=02
  tagged "$vendor" "$product" "$interface" \
    || { echo "FAIL: $vendor:$product interface $interface is not opened" >&2; failed=1; }
  ! tagged "$vendor" "$product" "$other" \
    || { echo "FAIL: $vendor:$product interface $other is opened" >&2; failed=1; }
done < <(sed -n 's/.*=="\([0-9a-f]\{2\}\)", ATTRS{idVendor}=="\([0-9a-f]\{4\}\)", ATTRS{idProduct}=="\([0-9a-f]\{4\}\)".*/\2 \3 \1/p' "$rules")
[ "$lines" -gt 0 ] || { echo "check-input-udev-rules: no device line found" >&2; exit 1; }
# Not a listed device.
! tagged ffff ffff 00 || { echo "FAIL: an unlisted device is opened" >&2; failed=1; }
[ "$failed" = 0 ]
echo "check-input-udev-rules: ok ($lines ids)"

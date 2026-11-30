#!/usr/bin/env bash
# Writes SHA256SUMS for every release file in a directory (device-center-*.tar.gz, .zip, .dmg,
# *-setup.exe and device-center_*.deb), then checks it. Fails if there are not exactly the
# expected number of files, or if any other file is there (so nothing unchecked is attached).
# Usage: scripts/write-checksums.sh <dir> [expected-count]
set -euo pipefail

dir=${1:?usage: write-checksums.sh <dir> [expected-count]}
want=${2:-2}
cd "$dir"
shopt -s nullglob
files=(device-center-*.tar.gz device-center-*.zip device-center-*.dmg device-center-*-setup.exe
  device-center_*.deb)
shopt -u nullglob
others=$(find . -maxdepth 1 -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort \
  | grep -vxF -f <(printf '%s\n' "${files[@]}") || true)
if [ -n "$others" ]; then
  echo "unexpected files in $dir:" >&2
  printf '%s\n' "$others" >&2
  exit 1
fi
if [ "${#files[@]}" -ne "$want" ]; then
  echo "expected $want release files in $dir, found ${#files[@]}" >&2
  exit 1
fi
sha256sum -- "${files[@]}" > SHA256SUMS
sha256sum --check SHA256SUMS

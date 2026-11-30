#!/usr/bin/env bash
# Writes SHA256SUMS for every device-center-*.tar.gz in a directory, then checks it. Fails if there
# are not exactly the expected number of tarballs.
# Usage: scripts/write-checksums.sh <dir> [expected-count]
set -euo pipefail

dir=${1:?usage: write-checksums.sh <dir> [expected-count]}
want=${2:-2}
cd "$dir"
count=$(find . -maxdepth 1 -name 'device-center-*.tar.gz' | wc -l)
if [ "$count" -ne "$want" ]; then
  echo "expected $want tarballs in $dir, found $count" >&2
  exit 1
fi
sha256sum -- device-center-*.tar.gz > SHA256SUMS
sha256sum --check SHA256SUMS

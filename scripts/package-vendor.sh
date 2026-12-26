#!/usr/bin/env bash
# Builds device-center-<version>-vendor.tar.gz: this project's source at HEAD plus every crate
# source named in Cargo.lock (`cargo vendor`), with the cargo config that makes
# dependencies resolve offline (`cargo fetch --offline --locked`) from the unpacked archive. It is
# the source half of the AGPL-3.0 section 6 offer, kept next to the binaries on the release page.
#
# Usage: scripts/package-vendor.sh <version> <out-dir>
set -euo pipefail

version=${1:?usage: package-vendor.sh <version> <out-dir>}
out_dir=${2:?missing out-dir}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out_dir"
out_dir=$(cd "$out_dir" && pwd)
name="device-center-${version}"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
git -C "$root" archive --format=tar --prefix="$name/" HEAD | tar -x -C "$stage"
(
  cd "$stage/$name"
  mkdir -p .cargo
  # After the project's own settings, which the Windows build needs.
  sources=$(cargo vendor --locked vendor)
  printf '\n%s\n' "$sources" >> .cargo/config.toml
)
for want in 'replace-with = "vendored-sources"' 'target-feature=+crt-static'; do
  if ! grep -qF "$want" "$stage/$name/.cargo/config.toml"; then
    echo "the archive's .cargo/config.toml lacks $want" >&2
    exit 1
  fi
done

epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
tarball="$out_dir/${name}-vendor.tar.gz"
(
  cd "$stage"
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -cf - "$name" \
    | gzip -n -9 > "$tarball"
)
echo "$tarball ($(du -h "$tarball" | cut -f1))"

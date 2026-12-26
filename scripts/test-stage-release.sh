#!/usr/bin/env bash
# Checks scripts/stage-release.sh with fake executables (no build needed).
# Sets STAGE_SKIP_THIRD_PARTY=1, the test-only variable that skips third-party-licenses.py
# (the licence collection needs a full cargo metadata run and is covered by package-release.sh).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export STAGE_SKIP_THIRD_PARTY=1

mkdir "$tmp/bin"
for b in device-center dcx device-center.exe dcx.exe mouse-helper; do
  printf '#!/bin/sh\n' > "$tmp/bin/$b"
  chmod 0755 "$tmp/bin/$b"
done

fail() { echo "FAIL: $*" >&2; exit 1; }

stage() { # <target> <dir>
  mkdir "$2"
  out=$("$root/scripts/stage-release.sh" 0.1.0 "$1" "$tmp/bin" "$2")
  [ -z "$out" ] || fail "stage-release.sh printed on stdout for $1: $out"
}

stage x86_64-pc-windows-msvc "$tmp/win"
for f in device-center.exe dcx.exe LICENSE LICENSING.md NOTICE README.md CHANGELOG.md SOURCE \
  licenses/Inter-OFL-1.1.txt; do
  [ -f "$tmp/win/$f" ] || fail "windows stage lacks $f"
done
[ ! -e "$tmp/win/device-center" ] || fail "windows stage holds a bare device-center"
! grep -q libdbus "$tmp/win/SOURCE" || fail "windows SOURCE names libdbus"

stage aarch64-apple-darwin "$tmp/mac"
for f in device-center dcx SOURCE; do
  [ -f "$tmp/mac/$f" ] || fail "macOS stage lacks $f"
done
! grep -q libdbus "$tmp/mac/SOURCE" || fail "macOS SOURCE names libdbus"

stage x86_64-unknown-linux-gnu "$tmp/lin"
[ -f "$tmp/lin/device-center" ] && [ -f "$tmp/lin/dcx" ] || fail "linux stage lacks binaries"
for rules in 60-device-center-headsets.rules 60-device-center-input.rules mouse-helper \
  io.github.DevanshChoubey.device-center.mouse-helper.policy; do
  [ -f "$tmp/lin/$rules" ] || fail "linux stage lacks $rules"
  [ ! -e "$tmp/win/$rules" ] && [ ! -e "$tmp/mac/$rules" ] || fail "$rules is for Linux only"
done
[ -x "$tmp/lin/mouse-helper" ] || fail "the helper cannot be run"
grep -q -- "-p dc-mouse-helper" "$tmp/lin/SOURCE" || fail "linux SOURCE lacks the command for the helper"
! grep -q "dc-mouse-helper" "$tmp/win/SOURCE" "$tmp/mac/SOURCE" || fail "the helper is for Linux only"
grep -q libdbus-sys "$tmp/lin/SOURCE" || fail "linux SOURCE lacks libdbus-sys"

echo "stage-release: ok"

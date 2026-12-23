#!/usr/bin/env bash
# Checks that the three places that name the Bluetooth usage string and bundle ids agree:
# packaging/macos/Info.plist (the .app), crates/dc-cli/build.rs (embedded in dcx) and
# crates/dc-transport-macos/build.rs (the probe). Runs anywhere (no macOS tools needed).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
usage='device-center connects to the Bluetooth headphones you paired, to show their battery and change their settings. It does not scan for other devices, and nothing about them goes over the network.'
plist=$root/packaging/macos/Info.plist
cli=$root/crates/dc-cli/build.rs
probe=$root/crates/dc-transport-macos/build.rs
fail() { echo "test-info-plists: $*" >&2; exit 1; }
for f in "$plist" "$cli" "$probe"; do
  grep -F "$usage" "$f" > /dev/null || fail "$f lacks the exact usage string"
done
grep -F '<key>CFBundleIdentifier</key><string>me.devanshchoubey.device-center</string>' "$plist" > /dev/null \
  || fail "app bundle id is not me.devanshchoubey.device-center"
grep -F 'me.devanshchoubey.device-center.dcx</string>' "$cli" > /dev/null || fail "dcx bundle id wrong"
grep -F 'me.devanshchoubey.device-center.probe</string>' "$probe" > /dev/null || fail "probe bundle id wrong"
grep -F 'rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,' "$cli" > /dev/null || fail "dcx build.rs lacks sectcreate"
grep -F 'std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos")' "$cli" > /dev/null \
  || fail "dcx build.rs lacks the exact != Ok(\"macos\") guard"
if grep -F 'cargo:warning' "$cli" > /dev/null; then fail "dcx build.rs must fail, not warn"; fi
grep -F '#![cfg_attr(windows, windows_subsystem = "windows")]' "$root/crates/dc-app/src/main.rs" > /dev/null \
  || fail "dc-app main.rs lacks windows_subsystem"
if grep -F windows_subsystem "$root/crates/dc-cli/src/main.rs" > /dev/null; then fail "dcx must stay a console program"; fi
if command -v plutil > /dev/null; then plutil -lint "$plist"; fi
echo "test-info-plists: ok"

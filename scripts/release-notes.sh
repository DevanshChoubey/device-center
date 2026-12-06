#!/usr/bin/env bash
# Prints the notes of the draft release: the CHANGELOG.md section of the version, then how to
# install on each platform (and what does not work yet), the code signing notes, and where the
# source is (the AGPL-3.0 section 6 offer). The fourth argument is `windows-signed` when the
# release workflow signed the Windows files through SignPath (docs/code-signing-policy.md);
# without it the notes say nothing is signed.
# Usage: scripts/release-notes.sh <version> <tag> <owner/repo> [windows-signed]
set -euo pipefail

version=${1:?usage: release-notes.sh <version> <tag> <owner/repo>}
tag=${2:?missing tag}
repo=${3:?missing owner/repo}
signing=${4:-}
case "$signing" in
  "" | windows-signed) ;;
  *) echo "release-notes.sh: the fourth argument is windows-signed or nothing, not '$signing'" >&2; exit 2 ;;
esac
here=$(dirname "$0")

"$here/changelog-section.sh" "$version"
cat <<NOTES

### Install

**Linux** (x86_64 and aarch64). device-center reaches Bluetooth devices through BlueZ
(\`bluetoothd\`).

- Debian and Ubuntu: \`sudo apt install ./device-center_${version}_amd64.deb\` (or \`_arm64.deb\`).
  It installs \`device-center\` (the app, also in the applications menu) and \`dcx\` (the command
  line) in \`/usr/bin\`.
- Other distributions: \`device-center-${version}-x86_64-unknown-linux-gnu.tar.gz\` (or
  \`aarch64-unknown-linux-gnu\`); unpack it and run \`./device-center\` or \`./dcx\`.
- Before you start, stop any other app that holds the headphones' control channel, for example
  \`systemctl --user stop sonyd\`.

**macOS** (\`aarch64\` is Apple silicon, \`x86_64\` is Intel): open
\`device-center-${version}-<target>.dmg\` and drag Device Center to Applications. The \`dcx\`
command-line tool is next to it in the disk image; copy it somewhere on your \`PATH\`. The
\`.tar.gz\` holds the same two programs.

**Windows** (x86_64): \`device-center-${version}-x86_64-pc-windows-msvc-setup.exe\` installs for
the current user (no administrator rights needed) and adds Device Center to the Start menu;
\`dcx.exe\` is in the installation folder. The \`.zip\` holds the same programs.

> [!IMPORTANT]
> **Windows and macOS are unverified until tested on hardware.** device-center reaches paired
> devices on an RFCOMM link there (WinRT on Windows, IOBluetooth on macOS), but nothing on them
> has been checked on a real device yet. AirPods and Beats (L2CAP) and Edifier (Bluetooth LE)
> say why they cannot be read there. Adding a device is Linux only, Connect and Disconnect reach
> only Bluetooth audio devices on Windows, and macOS cannot forget a device from device-center
> (remove it in System Settings). On macOS, allow Device Center (and the terminal you run \`dcx\`
> from) to use Bluetooth when asked.

NOTES
if [ "$signing" = windows-signed ]; then
  cat <<NOTES
### Code signing

Free code signing provided by SignPath.io, certificate by SignPath Foundation
([code signing policy](https://github.com/${repo}/blob/${tag}/docs/code-signing-policy.md)).

- Windows: \`device-center.exe\`, \`dcx.exe\` and the setup \`.exe\` are signed; their Properties
  show a Digital Signatures tab naming SignPath Foundation. SmartScreen may still warn while the
  signature is new to it: choose "More info", then "Run anyway".
- macOS: the app is signed ad hoc only and not notarized, so Gatekeeper blocks the first launch.
  Choose Open Anyway in System Settings > Privacy & Security, or run
  \`xattr -d com.apple.quarantine "/Applications/Device Center.app"\`.
NOTES
else
  cat <<NOTES
### Unsigned binaries

Nothing here is code-signed with a certificate or notarized
([code signing policy](https://github.com/${repo}/blob/${tag}/docs/code-signing-policy.md)).

- macOS: the app is signed ad hoc only, so Gatekeeper blocks the first launch. Choose Open Anyway
  in System Settings > Privacy & Security, or run
  \`xattr -d com.apple.quarantine "/Applications/Device Center.app"\`.
- Windows: SmartScreen warns on the first run. Choose "More info", then "Run anyway".
NOTES
fi
cat <<NOTES
- Check every download with \`SHA256SUMS\` (\`sha256sum --check --ignore-missing SHA256SUMS\`). The
  checksum shows the file matches this release, not who built it; to be sure what you run, build
  it from source.

### Source

These binaries are AGPL-3.0-or-later. Their corresponding source is tag \`${tag}\`
(https://github.com/${repo}/tree/${tag}), with every dependency at the version pinned in its
\`Cargo.lock\` (crates.io; on Linux this includes \`libdbus-sys\`, which holds the libdbus C
sources). \`device-center-${version}-vendor.tar.gz\`, attached here, holds the project source and
all crate sources, so it resolves offline. Every archive and installer carries \`LICENSE\`,
\`SOURCE\`, \`THIRD-PARTY-LICENSES.md\` and the licence texts under \`licenses/\` (in the .deb:
\`/usr/share/doc/device-center\`; in the .dmg: the "Licences and source" folder).
NOTES

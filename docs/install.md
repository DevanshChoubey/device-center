# Installing Device Center

The downloads are on the [releases page](https://github.com/DevanshChoubey/device-center/releases/latest). What each release supports is
listed in [CHANGELOG.md](../CHANGELOG.md). The builds are **not signed** with a certificate, so Windows and macOS warn before the first
start: [Windows](#windows), [macOS](#macos), [why](#unsigned-builds).

## Check the download

`sha256sum --check --ignore-missing SHA256SUMS` (macOS: `shasum -a 256 --check --ignore-missing SHA256SUMS`) must print `OK` for your
file. `SHA256SUMS` is on the release page too.

## Debian and Ubuntu

For x86_64 (`_amd64.deb`) or aarch64 (`_arm64.deb`):

```bash
sudo apt install ./device-center_<version>_amd64.deb   # or _arm64.deb
device-center            # the desktop app (also in the applications menu)
dcx list                  # the command line
```

For a mouse or keyboard, unplug the device or its receiver once after the installation and plug it in again.

## Other Linux

Download `device-center-<version>-<target>.tar.gz` for your CPU
(`x86_64-unknown-linux-gnu` or `aarch64-unknown-linux-gnu`), then:

```bash
tar -xzf device-center-<version>-<target>.tar.gz
cd device-center-<version>-<target>
./device-center          # the desktop app
./dcx list                # the command line
```

Mice, keyboards and headsets on USB need the rule files (`60-device-center-*.rules`) from the same folder: [how](devices.md#on-linux).

## Linux: good to know

- The Linux builds reach Bluetooth devices through a running BlueZ (`bluetoothd`), the usual Linux Bluetooth service.
- Before you start, stop any other app that holds the headphones' control channel (RFCOMM), for
  example `systemctl --user stop sonyd`; only one program can hold it at a time.
- The window is drawn with wgpu and needs a working Vulkan or OpenGL driver.

## Windows

x86_64: run `device-center-<version>-x86_64-pc-windows-msvc-setup.exe`. It installs
for the current user, without administrator rights; `dcx.exe` is in the installation folder. A
`.zip` with the same programs is also attached.

The installer is not code-signed, so SmartScreen warns on the first run ("Windows
protected your PC"): choose **More info**, then **Run anyway**.

The Windows build reaches paired devices on an RFCOMM link through the system's own Bluetooth (WinRT). It is not yet tested on real hardware,
so reports are welcome.

## macOS

`aarch64-apple-darwin` is for Apple silicon, `x86_64-apple-darwin` for Intel. Open
`device-center-<version>-<target>.dmg` and drag Device Center to Applications; `dcx` is next to it in
the disk image. A version can come without the Intel files.

The app is signed ad hoc only, so the first launch is blocked: choose **Open Anyway**
in System Settings > Privacy & Security, then open it again.

Allow Device Center (and the terminal you run `dcx` from) to use Bluetooth when asked. Most mice and some keyboards also need a
[permission](devices.md#on-macos) that is off by default. The macOS build reaches paired devices on an RFCOMM link through the system's own
Bluetooth (IOBluetooth). It is not yet tested on real hardware, so reports are welcome.

## Unsigned builds

The checksum only shows that the file matches the one in the
release; it does not show who built it. To be sure what you run, [build it
yourself](building.md). Plans for signing on Windows: [code-signing-policy.md](code-signing-policy.md).

## Updates

The app tells you when there is a newer release, and where it was installed from the `.deb`, the setup `.exe` or the
`.dmg` it can install it for you. See [updates.md](updates.md),
also for `dcx update check` and for turning the check off.

## Licences and source

Every archive and installer holds `LICENSE`, `LICENSING.md` and `NOTICE`;
`THIRD-PARTY-LICENSES.md`, which lists every crate linked into the binaries and the Rust standard
library with the licence (SPDX expression) of each; the licence texts under `licenses/` (the Inter
font, each crate's own files (for a crate that ships none, its upstream licence files recorded in
`packaging/third-party/`), the Rust standard library's notice file in `licenses/rust-std/`, and
one shared `Apache-2.0.txt` for the crates that ship no text and are used under Apache-2.0, which
their row says); and `SOURCE`, which says where the corresponding source is (the `.deb` puts
them in `/usr/share/doc/device-center`, the `.dmg` in its "Licences and source" folder). The release page
also carries `device-center-<version>-vendor.tar.gz`, the project source with all crate sources.

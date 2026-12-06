# device-center (working name)

[![ci](https://github.com/DevanshChoubey/device-center/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/DevanshChoubey/device-center/actions/workflows/ci.yml)
[![licence: AGPL-3.0-or-later](https://img.shields.io/badge/licence-AGPL--3.0--or--later-blue.svg)](LICENSING.md)
[![rust 1.100](https://img.shields.io/badge/rust-1.100-orange.svg)](rust-toolchain.toml)

One open-source desktop app for your personal Bluetooth devices, on Linux, Windows and macOS:
headphones and earbuds first (battery levels, noise control, equalizer, settings), then watches,
fitness bands, rings and other gadgets, without each vendor's phone app.

For audio devices, device-center ports [BudsLink](https://github.com/maniacx/BudsLink) by maniacx, a Linux
(GTK) app that already speaks the protocols of many brands. device-center ports those device protocols
to Rust and adds a cross-platform app on top. Other device classes will come from other sources.

## Status

**Pre-alpha. Not ready for everyday use. Prebuilt binaries and installers are on the releases page; only the Linux builds reach Bluetooth devices so far. See [Install](#install).**

| Area | State |
| :--- | :--- |
| `dcx` command line | Works on Linux for Sony protocol v1 headphones and earbuds, runs Sony protocol v2 devices (untested on hardware), and supports the Samsung Galaxy Buds Pro (only noise control tried on hardware). `dcx scan` and `dcx pair` add a device (Linux only), `dcx connect` and `dcx disconnect` connect or disconnect one (on Windows, Bluetooth audio devices only), and `dcx shortcut` does what the app's global shortcuts do, for desktops that offer apps none |
| Desktop app | Home, headphones page (listening mode, Sound, Controls, Battery, About, Forget) and Settings for Sony protocol v1, and the Galaxy Buds Pro page with its Noise Control, Ambient Sound, Sound, Controls & Gestures and About pages (untested on hardware). A Sony protocol v2 device is listed with its battery and connection, but its settings are not in the app yet (use `dcx`); the other 12 Galaxy models are recognised but have no settings. Add device pairs a nearby device on Linux. See [CHANGELOG.md](CHANGELOG.md) |
| Samsung Galaxy Buds | Controls for the Buds Pro only, of which noise control was tried on hardware; the other 12 models are recognised and nothing more |
| Windows and macOS | Bluetooth backends written (WinRT, IOBluetooth) for devices on an RFCOMM link; **unverified until tested on hardware**. AirPods and Beats (L2CAP) and Edifier (Bluetooth LE) are Linux only. Adding devices from device-center is Linux only; connecting and disconnecting work on both, on Windows for Bluetooth audio devices only |
| Real hardware | WH-1000XM4 and Galaxy Buds Pro Verified on Linux; everything else Untested. See [docs/devices.md](docs/devices.md) |

Brands and roadmap: [docs/brands.md](docs/brands.md).

## Adding a device

Pairing from device-center works on Linux with BlueZ only. On Windows and macOS the Add device page
says adding devices is not available on this system yet; pair the device in the system Bluetooth
settings and it then appears in the sidebar.

In the app: put the device in pairing mode, open **Add device**, and pick it from the list. The
list shows a guess at the model from the name ("Likely Galaxy Buds Pro"), and by default only
devices that look like audio devices; "Show all nearby" lists the rest. The app then shows what it
is about to do (the device, the model guess, what controls it would get, and that it pairs the
device with this computer, marks it trusted and connects it) and pairs only after you confirm. If
the device needs a code, the app asks you to compare it, type it, or type the one shown on the
device. Pairing stops by itself after 60 seconds, and cancelling removes anything half-paired.
After pairing, the app checks the model the device reports; the guess from the name is never shown
as the model.

On the command line:

```bash
cargo run -p dc-cli -- scan                  # nearby devices: short id, name, model guess
cargo run -p dc-cli -- pair a1b2c3d4         # short id from `dcx scan`, or the exact name
```

`dcx pair` prints the same facts as the app and asks `[y/N]` before it pairs anything; it needs a
terminal. Controls for a newly paired device are the ones listed under [Status](#status).

## Principles

- Shows only what the device actually reported, with how fresh it is. Unknown is shown as
  unknown, and a disconnected device never looks connected.
- A setting counts as changed only when the device confirms it.
- Local only: no account, no cloud, no telemetry.

The full rules are in [docs/engineering-rules.md](docs/engineering-rules.md).

## Install

Prebuilt binaries are on the [releases page](https://github.com/DevanshChoubey/device-center/releases).
The Linux builds reach Bluetooth devices through a running BlueZ (`bluetoothd`), the usual Linux
Bluetooth service. The Windows and macOS builds reach paired devices on an RFCOMM link through the
system's own Bluetooth (WinRT, IOBluetooth); they are **unverified until tested on hardware**
(docs/devices.md). On macOS, allow device-center (and the terminal you run `dcx` from) to use
Bluetooth when asked. What each release supports is listed in [CHANGELOG.md](CHANGELOG.md).

Check any download first: `sha256sum --check --ignore-missing SHA256SUMS` (macOS:
`shasum -a 256 --check --ignore-missing SHA256SUMS`) must print `OK` for your file.

**Debian and Ubuntu** (x86_64 or aarch64):

```bash
sudo apt install ./device-center_<version>_amd64.deb   # or _arm64.deb
device-center            # the desktop app (also in the applications menu)
dcx list                  # the command line
```

**Other Linux**: download `device-center-<version>-<target>.tar.gz` for your CPU
(`x86_64-unknown-linux-gnu` or `aarch64-unknown-linux-gnu`), then:

```bash
tar -xzf device-center-<version>-<target>.tar.gz
cd device-center-<version>-<target>
./device-center          # the desktop app
./dcx list                # the command line
```

**macOS** (`aarch64-apple-darwin` for Apple silicon, `x86_64-apple-darwin` for Intel): open
`device-center-<version>-<target>.dmg` and drag Device Center to Applications; `dcx` is next to it in
the disk image. The app is signed ad hoc only, so the first launch is blocked: choose Open Anyway
in System Settings > Privacy & Security. Bluetooth on macOS is unverified until tested on
hardware.

**Windows** (x86_64): run `device-center-<version>-x86_64-pc-windows-msvc-setup.exe`. It installs
for the current user, without administrator rights; `dcx.exe` is in the installation folder. A
`.zip` with the same programs is also attached. SmartScreen warns on the first run ("More info",
then "Run anyway"). Bluetooth on Windows is unverified until tested on hardware.

On Linux, before you start, stop any other app that holds the headphones' control channel (RFCOMM), for
example `systemctl --user stop sonyd`; only one program can hold it at a time. The window is drawn
with wgpu and needs a working Vulkan or OpenGL driver.

The binaries are **unsigned**. The checksum only shows that the file matches the one in the
release; it does not show who built it. To be sure what you run, [build it
yourself](#building).

Licences and source: every archive and installer holds `LICENSE`, `LICENSING.md` and `NOTICE`;
`THIRD-PARTY-LICENSES.md`, which lists every crate linked into the binaries and the Rust standard
library with the licence (SPDX expression) of each; the licence texts under `licenses/` (the Inter
font, each crate's own files (for a crate that ships none, its upstream licence files recorded in
`packaging/third-party/`), the Rust standard library's notice file in `licenses/rust-std/`, and
one shared `Apache-2.0.txt` for the crates that ship no text and are used under Apache-2.0, which
their row says); and `SOURCE`, which says where the corresponding source is (the `.deb` puts
them in `/usr/share/doc/device-center`, the `.dmg` in its "Licences and source" folder). The release page
also carries `device-center-<version>-vendor.tar.gz`, the project source with all crate sources.

## Code signing policy

Windows releases are signed through SignPath Foundation's free code signing for open-source
projects once SignPath Foundation accepts device-center; until then they are unsigned. Free code
signing provided by SignPath.io, certificate by SignPath Foundation. Team roles, what is signed and
the privacy policy: [docs/code-signing-policy.md](docs/code-signing-policy.md).

## Building

Requires Rust 1.100 (pinned in `rust-toolchain.toml`; `rustup` installs it on first build). On
Linux the Bluetooth backend uses BlueZ over D-Bus, so BlueZ must be running.

```bash
git clone https://github.com/DevanshChoubey/device-center
cd device-center
cargo build --workspace
cargo test --workspace        # or: cargo nextest run --workspace
```

## How it is built

| Crate | Role |
| :--- | :--- |
| `dc-core` | Domain types: devices, values with freshness, typed errors |
| `dc-protocol` | Pure protocol code: bytes in, messages out, no I/O |
| `dc-transport` | The one seam to the OS Bluetooth stack, plus recorded-fixture replay |
| `dc-api` | The interface front ends use: sessions, supervision, events |
| `dc-cli` | The `dcx` command line |
| `dc-app` | The desktop app (egui), on the `m2-app` branch until it lands |

Front ends import only `dc-api` and `dc-core`. Tests run on recorded byte streams, so most of
the code is tested without a device.

## Using `dcx` (command line)

`dcx` is the command-line front end (`dcx.exe` on Windows; Windows and macOS are unverified until tested on hardware). While the desktop app runs, `dcx`
asks it instead of Bluetooth, except for `scan`, `pair`, `record`, `--trace-frames` and `--replay`; both
must be the same version. Stop any other program that holds the headphones' control channel first (for
example `systemctl --user stop sonyd`).

```bash
cargo run -p dc-cli -- list                          # short id, name, model, link
cargo run -p dc-cli -- status <id-or-name>           # every value with how fresh it is
cargo run -p dc-cli -- set <id-or-name> mode ambient --level 12 --voice on
cargo run -p dc-cli -- set <id-or-name> eq bass_boost
cargo run -p dc-cli -- set <id-or-name> eq-bands 0 2 3 0 -1 1
cargo run -p dc-cli -- set <id-or-name> speak-to-chat on             # or off
cargo run -p dc-cli -- set <id-or-name> speak-to-chat-config --sensitivity high --duration long
cargo run -p dc-cli -- set <id-or-name> dsee on                      # or off
cargo run -p dc-cli -- set <id-or-name> pause-when-taken-off off     # or on
cargo run -p dc-cli -- set <id-or-name> auto-power-off 30m           # off, on, 5m, 30m, 1h, 3h
cargo run -p dc-cli -- set <id-or-name> voice-notifications on       # or off
cargo run -p dc-cli -- watch <id-or-name>            # a line per change, until Ctrl-C
cargo run -p dc-cli -- record <id-or-name> --out capture.txt
```

A device is named by at least 4 characters of the id `dcx list` prints, or by its exact name.
`set` waits for the device to confirm the change and exits with 3 if it does not.
`speak-to-chat-config` needs `--sensitivity` (auto, high, low), `--duration` (short, standard,
long, off) or both; a part not given is kept from the value the device reported on this link, and
refused if there is none. `auto-power-off on` means "when taken off" (the XM4); the times work only
on models with timed power off. `--replay
<fixture>` runs any command on a recorded fixture instead of Bluetooth, and `--trace-frames`
prints every raw frame to stderr, tagged with the device's short id. `record` replaces the address
and name in the file's header with `02:00:00:00:00:01` and `Studio Cans`, and masks Bluetooth
addresses and paired-device names it finds inside Sony frames; anything it finds but cannot
mask is named in a `# warning:` line. Other personal data is not masked: fill in the firmware,
OS and date lines, and check every line before sharing a recording.

## Running `dc-app` (desktop app)

`dc-app` is the egui desktop app. It is in development on the `m2-app` branch.

```bash
cargo run -p dc-app
```

On Linux it talks to the headphones over BlueZ, so BlueZ must be running. If another app holds
the headphones' control channel, stop it first (for example `systemctl --user stop sonyd`) and
start it again afterwards (`systemctl --user start sonyd`). Closing the window is meant to release the
channel, so a phone can connect again (not yet checked on hardware).

To try it without a device, replay recorded sessions (dev builds only; a release is built with
`--no-default-features` and has no `--replay`):

```bash
cargo run -p dc-app -- --replay <FIXTURE>...
```

## Contributing

Bug reports, device reports and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first: it explains the rules every change follows and how to
share a capture without personal data. Everyone taking part follows the
[code of conduct](CODE_OF_CONDUCT.md).

To report a security problem, see [SECURITY.md](SECURITY.md). Do not open a public issue.

## Licence

AGPL-3.0-or-later. device-center ports BudsLink (GPL-3.0-or-later), and some of the Sony and Nothing
code it ported traces through BudsLink to AGPL-3.0 projects (Gadgetbridge, ear-web and earctl), so
the whole work is AGPL-3.0-or-later. Releases up to 0.1.6 were labelled GPL-3.0-or-later. The app has
no network interaction, so the AGPL's network clause has no practical effect. See
[LICENSING.md](LICENSING.md) and [NOTICE](NOTICE).

device-center is not affiliated with BudsLink or with any headphone manufacturer. Brand and product
names are trademarks of their owners and are used only to say what works with what.

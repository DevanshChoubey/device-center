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

**First full release, for Linux, Windows and macOS.** On Linux it is tested on real hardware: every
feature in the app works on the Sony WH-1000XM4 and the Samsung Galaxy Buds Pro. The Windows and
macOS builds are the same app and are ready to try, but nobody has tested them on real hardware
yet. If you try device-center on any system or device, please
[report what worked](https://github.com/DevanshChoubey/device-center/issues/new?template=device.yml):
that is how a model gets marked tested.

| Area | State |
| :--- | :--- |
| Desktop app | Home, Batteries (every wireless device, Linux; untested), Settings, the tray and low-battery alerts. **Sony** (protocol v1, such as the WH-1000XM4): listening mode, Sound, Controls, Battery, About, Connection and Forget. **Samsung Galaxy Buds Pro**: Noise Control, Ambient Sound, Sound, Controls & Gestures, Ear Detection, Connection and About; the other 12 Galaxy models get the same pages with what each model takes (untested). **OnePlus, OPPO and realme**: a settings page for every model, values only for the unconfirmed ones (untested). **Also with a settings page, untested**: Sony protocol v2 (such as the WH-1000XM5), Nothing and CMF, Soundcore, Pixel Buds, AirPods and Beats, Bose, Sennheiser, Xiaomi and Redmi, vivo, Huawei and Honor, Jabra, JBL (Linux only), Edifier, the Melomania A100 and Fast Pair devices. Also: the sound codec (Linux), the headset microphone, global shortcuts, Connect and Disconnect, and Add device (Linux). See [CHANGELOG.md](CHANGELOG.md) |
| `dcx` command line | Everything the app reads and changes. `dcx scan` and `dcx pair` add a device (Linux), `dcx connect` and `dcx disconnect` connect one, and `dcx shortcut` does what the app's shortcuts do, on desktops that offer apps none |
| Linux | Tested on real hardware (WH-1000XM4, Galaxy Buds Pro) on Ubuntu 26.04 with GNOME on Wayland |
| Windows and macOS | Ready to try, not yet tested on real hardware. Devices on an RFCOMM link work there (Sony, Galaxy Buds and most others); AirPods and Beats (L2CAP) and Edifier (Bluetooth LE) are Linux only. Adding a device is done in the system's Bluetooth settings, and on Windows Connect and Disconnect work for Bluetooth audio devices only |
| Per model | Tested models and what was checked: [docs/devices.md](docs/devices.md). Every other model is untested until someone reports it |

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

## Mice and keyboards on USB

device-center lists every mouse and keyboard on USB, and for the models in
[docs/input-id-audit.md](docs/input-id-audit.md) reads the battery and settings (DPI, polling rate, lights, keys), by their
own receiver or cable: Razer, Logitech, MonsGeek, Akko and related keyboards, VIA and Vial keyboards, and some by SteelSeries
and Corsair. A setting can be changed only on models where that is known to work. Two were tried by us, on Linux
([which](docs/devices.md#mice-and-keyboards-on-usb)); on Windows and macOS nobody has tried it yet. If the system denies access, see
[docs/devices.md](docs/devices.md#when-access-is-denied).

## When something does not work

Open the device's page and choose **Check my device** (or Settings, **Check my device**, when the device is not listed). It finds
out which step between this computer and the device fails, changes nothing, and shows a report you can read, save or copy. The
report has no names, addresses or serial numbers, and the app sends it to nobody; attach it when you report a problem. On the
command line, `dcx check <device>` prints it.

## Principles

- Shows only what the device actually reported, with how fresh it is. Unknown is shown as
  unknown, and a disconnected device never looks connected.
- A setting counts as changed only when the device confirms it.
- Local: no account, no cloud, no telemetry. The only use of the network is the
  [update check](docs/updates.md): it asks GitHub once a day for a newer version, sends nothing
  about you or your devices, and can be turned off in Settings.

The full rules are in [docs/engineering-rules.md](docs/engineering-rules.md).

## Install

Prebuilt binaries are on the [releases page](https://github.com/DevanshChoubey/device-center/releases).
The Linux builds reach Bluetooth devices through a running BlueZ (`bluetoothd`), the usual Linux
Bluetooth service. The Windows and macOS builds reach paired devices on an RFCOMM link through the
system's own Bluetooth (WinRT, IOBluetooth); they are not yet tested on real hardware, so
reports are welcome. On macOS, allow device-center (and the terminal you run `dcx` from) to use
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
in System Settings > Privacy & Security, then open it again. macOS is not yet tested on real
hardware.

**Windows** (x86_64): run `device-center-<version>-x86_64-pc-windows-msvc-setup.exe`. It installs
for the current user, without administrator rights; `dcx.exe` is in the installation folder. A
`.zip` with the same programs is also attached. The installer is not code-signed, so SmartScreen warns on the first run ("Windows
protected your PC"): choose "More info", then "Run anyway". Windows is not yet tested on real
hardware.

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

The app tells you when there is a newer release, and where it was installed from the `.deb`, the setup `.exe` or the
`.dmg` it can install it for you once releases are signed with the project's key. See [docs/updates.md](docs/updates.md),
also for `dcx update check` and for turning the check off.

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
| `dc-app` | The desktop app (egui) |

Front ends import only `dc-api` and `dc-core`. Tests run on recorded byte streams, so most of
the code is tested without a device.

## Using `dcx` (command line)

`dcx` is the command-line front end (`dcx.exe` on Windows). While the desktop app runs, `dcx`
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
cargo run -p dc-cli -- batteries                     # every wireless device, with --watch too
cargo run -p dc-cli -- record <id-or-name> --out capture.txt
```

A device is named by at least 4 characters of the id `dcx list` prints, or by its exact name.
`set` waits for the device to confirm the change and exits with 3 if it does not.
`speak-to-chat-config` needs `--sensitivity` (auto, high, low), `--duration` (short, standard,
long, off) or both; a part not given is kept from the value the device reported on this link, and
refused if there is none. `auto-power-off on` means "when taken off" (the XM4); the times work only
on models with timed power off. `--replay
<fixture>` runs any command on a recorded fixture instead of Bluetooth, and `--trace-frames`
prints every raw frame to stderr, tagged with the device's short id (an AirPods packet that may hold
microphone sound shows only its type, subtype and length). `record` replaces the address
and name in the file's header with `02:00:00:00:00:01` and `Studio Cans`, and masks Bluetooth
addresses and paired-device names it finds inside Sony frames; anything it finds but cannot
mask is named in a `# warning:` line. Other personal data is not masked: fill in the firmware,
OS and date lines, and check every line before sharing a recording.

## Desktop widgets (Linux)

Batteries on your desktop without opening the app: a KDE Plasma 6 widget, a Waybar module, and one plain
line for Polybar and other bars. All of them run `dcx`, show an unknown battery as a dash and never show an
old value as current. Install notes: [`docs/widgets.md`](docs/widgets.md). Not yet tried on a real desktop.

```bash
kpackagetool6 --type Plasma/Applet --install widgets/plasma/package     # KDE Plasma 6
dcx batteries --watch --passive --json | dcx waybar                                # Waybar
dcx batteries --watch --passive --json | dcx waybar --plain                        # Polybar and others
```

## Running `dc-app` (desktop app)

`dc-app` is the egui desktop app.

```bash
cargo run -p dc-app
```

On Linux it talks to the headphones over BlueZ, so BlueZ must be running. If another app holds
the headphones' control channel, stop it first (for example `systemctl --user stop sonyd`) and
start it again afterwards (`systemctl --user start sonyd`). Closing the window is meant to release the
channel, so a phone can connect again (not yet checked on hardware).

`--log <error|warn|info|debug>` writes diagnostics to stderr (off by default), as `dcx --log`
does: device-center's own messages and the renderer's, so a window that stops drawing says why
(for example `device-center --log debug 2> ~/dc-render.log`). Bluetooth addresses and device
names are never logged.

Every launch also writes the render-health lines to `render.log`, with or without `--log`: in
`$XDG_STATE_HOME/device-center` (or `~/.local/state/device-center`) on Linux,
`~/Library/Logs/device-center` on macOS and `%LOCALAPPDATA%\device-center` on Windows. The file
keeps only those lines and the renderer's warnings, and is capped at 1 MiB (the older half is
kept as `render.log.1`); it is for finding out why a window froze after the fact.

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
the whole work is AGPL-3.0-or-later. Releases up to 0.1.6 were labelled GPL-3.0-or-later. The app serves
nothing over a network, so the AGPL's network clause has no practical effect. See
[LICENSING.md](LICENSING.md) and [NOTICE](NOTICE).

device-center is not affiliated with BudsLink or with any headphone manufacturer. Brand and product
names are trademarks of their owners and are used only to say what works with what.

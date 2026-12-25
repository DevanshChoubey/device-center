# Device Center

**Your headphones, mouse and keyboard in one small desktop app, so you need the makers' apps less often. For Linux, Windows and macOS. No account, no telemetry.**

Free and open source. It reads the battery and changes the settings of [these devices](#does-it-work-with-mine). There is also a command line, `dcx`.

<!-- VIDEO: put a 20 to 30 second clip here, above the picture. Keep this comment until it exists. -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.png">
  <img src="docs/images/home-light.png" alt="The start page of Device Center: headphones at 72%, a mouse at 56% and a keyboard, all connected.">
</picture>

## Install

Get the file for your system from the **[latest release](https://github.com/DevanshChoubey/device-center/releases/latest)**:

- **Ubuntu, Debian:** the file that ends in `_amd64.deb`, then `sudo apt install ./device-center_*_amd64.deb`. For ARM take `_arm64.deb` in both places.
- **Windows:** the file that ends in `-setup.exe`. Run it. Windows warns: choose **More info**, then **Run anyway**.
- **macOS:** `aarch64-apple-darwin.dmg` for Apple silicon, `x86_64-apple-darwin.dmg` for Intel. Drag the app to Applications and open it. macOS blocks it the first time: choose **Open Anyway** in System Settings, Privacy & Security, then open it again.
- **Other Linux:** the file for your processor that ends in `-linux-gnu.tar.gz`. Unpack it and start `./device-center`.

Why the warning? The builds are not signed with a certificate. [How to check a download, and more about each system](docs/install.md).

On Linux, plug a mouse, a keyboard or a USB receiver in again after the installation.

## Does it work with mine?

**Tried by an owner with this app**, all on Linux:

| Device | What was tried |
| :--- | :--- |
| Sony WH-1000XM4 | Every feature the app had on 2026-12-07 |
| Samsung Galaxy Buds Pro | The same, but not "find my earbuds" |
| Razer Basilisk V3 Pro, by its receiver | Battery, settings, lights and profiles. Not what the buttons do |
| MonsGeek M1 V5 TMR | Its lights only |
| Logitech G502 X LIGHTSPEED, by its receiver | Its DPI and polling rate are shown. No change was tried |

**Everything else below is built and not tried yet with this app.** We build it from what other open projects and owners found out. A command is only sent when two sources agree on it, or when it was recorded from a real device ([the rule](docs/engineering-rules.md#h-wire-safety)). If you have one of these devices, [your report](#tell-us-if-it-works) is what we need most.

### Headphones and earbuds

The number is how many models the app knows. Some of them it only knows by name, and then it shows and changes nothing.

| Brand, models | Shows | Can change |
| :--- | :--- | :--- |
| Sony: 25 | Battery, noise control, equalizer, more | Most of these, on all but two models |
| Samsung Galaxy Buds: 13 | Battery, noise control, sound, touch | Noise cancelling or ambient sound on all, the equalizer on 8 |
| Apple AirPods, Beats: 31 | Linux only: battery, charging, on most earbuds also if they are worn | The noise control mode, where there is one |
| Bose: 21 | 17 models: battery and firmware, on 13 also settings | Settings on 11 |
| Nothing, CMF: 19 | Battery, noise control, equalizer, more | The same, but not every setting on every model |
| OnePlus, OPPO, realme: 135 | Battery, on most also settings | Settings on 52, noise control on a few more |
| Soundcore: 41 | 16 models: battery and settings | Settings on 8 |
| Xiaomi, Redmi: 38 | 36 models: battery; 24 models: settings | Settings on 8 |
| Google Pixel Buds Pro, Pro 2, 2a | Battery, settings | Noise control, equalizer; more on the Pro and Pro 2 |
| Sennheiser: 9 | Battery | Settings on 6 |
| Huawei, Honor: 45 | 24 models: battery | Settings on 16 |
| vivo, iQOO: 43 | 5 models: battery and settings | Settings on 5 |
| Jabra: 33 | 4 models: settings and battery (on 2 of them only the case's) | Noise control and equalizer on 2 |
| JBL: 4 | Linux only: battery, settings | Noise control on 3 |
| Edifier: 42 | 14 models: battery | Noise control on 11, on some also the equalizer |
| Cambridge Audio Melomania A100 | Battery | Noise control, mono sound |
| Others with Google Fast Pair | What the device reports | Noise control, if the device takes it |

### Mice, keyboards and gaming headsets

These work by their USB receiver or cable. Many Logitech office devices also work over Bluetooth on Linux and Windows.

| Brand | Shows | Can change |
| :--- | :--- | :--- |
| Razer: 77 mice, 41 keyboards and keypads | Battery, settings | DPI, polling rate, lights, buttons and keys, by model |
| Logitech G and MX | Battery, settings | DPI, polling rate and buttons on mice with profiles in their memory; wheel, pointer speed and key light on office devices. No settings at a Unifying receiver on Linux |
| SteelSeries: 18 mice and keyboards | Battery, if it has one | DPI, polling rate, buttons or lights on 9 |
| MonsGeek, Akko, Attack Shark and related keyboards | Settings. No battery by cable | Lights, keys and key travel, by cable |
| Attack Shark, AJAZZ and related mice | Battery, settings | DPI, polling rate, sleep time. Not the buttons |
| Keyboards with VIA or Vial | Settings | Keys on every layer, lights. On Linux you first [write a rule](docs/input-id-audit.md#access-on-linux) |
| Corsair | Battery and settings of 7 wireless models | Only the DPI steps of the Ironclaw RGB and Nightsword RGB |
| Headsets with a USB dongle: SteelSeries, Logitech, HyperX, Corsair Void Elite | Battery | Microphone sidetone and power-off time on many. Not on macOS |

Every model: [headphones and earbuds](docs/devices.md), [mice and keyboards](docs/input-id-audit.md), [gaming headsets](docs/headset-id-audit.md).
Your brand is missing? See [the plans](docs/brands.md) or [ask for it](https://github.com/DevanshChoubey/device-center/issues/new?template=device.yml).

## What it can do

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/headphones-dark.png">
    <img src="docs/images/headphones-light.png" width="49%" alt="The page of a pair of headphones: battery, listening mode with Noise Cancelling chosen and confirmed, and the switch Keep music quality.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/mouse-dark.png">
    <img src="docs/images/mouse-light.png" width="49%" alt="The page of a mouse: battery, the DPI now, four DPI stages, and what each button does.">
  </picture>
</p>

- **All batteries in one place.** In the app and in the tray, with a warning when one is low. On Linux also other wireless devices, such as game controllers.
- **Noise control and sound.** Noise cancelling, ambient sound, equalizer, and what a touch does, where the model has it.
- **Buttons and keys.** Choose what a button or key does. It is stored in the device, a copy is made first, and you can put it back.
- **DPI, polling rate and lights** of mice and keyboards.
- **One colour on all devices.** Pick a colour, or Off, for every connected mouse and keyboard whose lights the app can set. "Put back" returns the lights from before.
- **Actions.** A mouse button or a key opens a program, types a text, presses keys or puts a scene on. The app must be running.
- **Macros in the mouse.** Store a macro in a Logitech or Razer mouse that has memory for it. It works without the app. Some games forbid macros.
- **Scenes.** Keep how your devices are set under a name, and put it all back at once. Noise control can also follow the program in front, but not on GNOME with Wayland.
- **Keep music quality in calls.** When an app opens the microphone of a Bluetooth headset, music turns dull. One button gives the app another microphone (macOS, and Linux with WirePlumber 0.5 or later). [How it works](docs/music-quality.md).
- **On your desktop.** Global shortcuts, [widgets for Linux](docs/widgets.md), and [`dcx`](docs/command-line.md) for the terminal and scripts.

## What it cannot do

- **Firmware updates.** For these you still need the maker's app now and then.
- **Hearing tests, accounts, cloud copies, maps of lost earbuds.** Left out on purpose.
- **Lights that follow a game, the sound or the screen.** Not there.

The full list, brand by brand: [what the makers' apps do and ours does not](docs/vendor-parity.md).

## Good to know

- **A change counts when the device confirms it.** Until then the app does not show it as done, and when the device does not answer, it says so. An unknown battery is shown as unknown, never as 0%.
- **Linux is where it was tried.** Windows and macOS get the same app, but we know of no change tried there on a real device.
- **On Windows and macOS** you pair Bluetooth devices in the system's settings. On Linux you can also do it [in the app](docs/pairing.md). [What works on which system](docs/status.md).
- **No telemetry, no account, no cloud.** The app uses the network for one thing: once a day it asks GitHub for a newer version. It sends nothing about you or your devices, and you can turn it off. [Details](docs/updates.md).
- **Only one program at a time** can talk to most headphones. Close other apps for them first.

### Something does not work

Open the device's page and choose **Check my device** (or Settings, **Check my device**, when the device is not listed). It finds out which step fails, changes nothing on the device, and shows a report without names, addresses or serial numbers. The app sends it to nobody. Attach it when you [report the problem](https://github.com/DevanshChoubey/device-center/issues/new?template=bug.yml). In a terminal: `dcx check <device>`.

### Tell us if it works

On the device's page, the line that says how many owners confirmed your model opens **Report that it works**. You choose what works, read the text, and send it yourself in a form on GitHub. Or [open the empty form](https://github.com/DevanshChoubey/device-center/issues/new?template=device.yml). This is how a model moves to the list of tried ones.

## Thank you

Device Center would not exist without **[BudsLink](https://github.com/maniacx/BudsLink)** by maniacx, a Linux app for Bluetooth earbuds. Most of our headphone protocols are ported from it. Thank you also to [Gadgetbridge](https://codeberg.org/Freeyourgadget/Gadgetbridge), [ear-web](https://github.com/radiance-project/ear-web), [earctl](https://github.com/DaanHessen/earctl), [MagicPodsCore](https://github.com/steam3d/MagicPodsCore), [librepods](https://github.com/librepods-org/librepods), [OpenSCQ30](https://github.com/Oppzippy/OpenSCQ30), [PairFree](https://github.com/Omega-Destroyer/PairFree), [VIA](https://github.com/the-via/keyboards), [Solaar](https://github.com/pwr-Solaar/Solaar), [OpenRazer](https://github.com/openrazer/openrazer), [HeadsetControl](https://github.com/Sapd/HeadsetControl), and everyone who published what they found out about their own device. All credits are in [NOTICE](NOTICE) and in the audit files in [docs](docs).

## More

- [Build it yourself, and how it is built](docs/building.md)
- [Contributing](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md). Found a security problem? Please read [SECURITY.md](SECURITY.md) and do not open a public issue.
- [What changed in each version](CHANGELOG.md)

[![ci](https://github.com/DevanshChoubey/device-center/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/DevanshChoubey/device-center/actions/workflows/ci.yml)
[![licence: AGPL-3.0-or-later](https://img.shields.io/badge/licence-AGPL--3.0--or--later-blue.svg)](LICENSING.md)
[![rust 1.100](https://img.shields.io/badge/rust-1.100-orange.svg)](rust-toolchain.toml)

### Code signing policy

Windows releases are signed through SignPath Foundation's free code signing for open-source projects once SignPath Foundation accepts device-center; until then they are unsigned. Free code signing provided by SignPath.io, certificate by SignPath Foundation. Team roles, what is signed and the privacy policy: [docs/code-signing-policy.md](docs/code-signing-policy.md).

### Licence

[AGPL-3.0-or-later](LICENSE). device-center ports BudsLink (GPL-3.0-or-later), and some of the Sony, Xiaomi and Nothing code it ported traces through BudsLink to AGPL-3.0 projects (Gadgetbridge, ear-web and earctl), so the whole work is AGPL-3.0-or-later. Releases up to 0.1.6 were labelled GPL-3.0-or-later. The app serves nothing over a network, so the AGPL's network clause has no practical effect. See [LICENSING.md](LICENSING.md) and [NOTICE](NOTICE).

Device Center is not affiliated with, endorsed by or sponsored by BudsLink or any maker of these devices. Brand and product names are trademarks of their owners and are used only to say what works with what.

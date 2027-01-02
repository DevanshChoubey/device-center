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

**Everything else below is not tried yet with this app.** What the app may send to a device follows [strict rules](docs/engineering-rules.md#h-wire-safety). If you have one of these devices, [your report](#tell-us-if-it-works) is what we need most.

**Looking for your model?** Search for its name in [the list of headphones and earbuds](docs/devices.md), [of mice and keyboards](docs/input-id-audit.md) or [of gaming headsets](docs/headset-id-audit.md). Or start the app: the page of your device says at once what is known about it. In a terminal, `dcx status <device>` does the same for headphones, and `dcx input` for mice and keyboards.

### Headphones and earbuds

"By name only" means: the app says which model it is, and shows and changes nothing else.

| Brand | Models recognised | Settings can be changed on |
| :--- | :--- | :--- |
| Sony | 30 | 29: noise control, equalizer and more |
| Samsung Galaxy Buds | 15, of these 1 by name only | 14: noise cancelling or ambient sound, and more by model |
| Apple AirPods, Beats | 31. AirPods on Linux, and on macOS once chosen (never tried on a Mac); the battery of 11 Beats also on Windows and macOS | 19: noise control on 15; some also volume, conversation and press settings |
| Bose | 21, of these 4 by name only | 14 |
| Nothing, CMF | 21 | 21: noise control, equalizer and more, by model; the CMF Headphone Pro also its power-off timer |
| OnePlus | 32 | 18, and some settings on 13 more |
| OPPO | 58 | 13, and some settings on 37 more |
| realme | 45 | 23, and some settings on 11 more |
| Soundcore | 45, of these 3 by name only | 29 |
| Xiaomi, Redmi | 38 | 22 |
| Google Pixel Buds | 5 | 5: noise control on the Pro, Pro 2 and 2a, and more by model |
| Sennheiser | 19 | 19 |
| Huawei | 32, of these 1 by name only | 28 |
| Honor | 13, of these 2 by name only | 9: noise control; the Earbuds 3 Pro also AI awareness and gestures |
| vivo, iQOO | 43 | 43: by model; 38 of them only from the maker's own list |
| Jabra | 33 | 33: noise control, equalizer and more, by model |
| JBL | 76, of these 65 on Linux only | 76: noise control, equalizer presets and more, by model |
| Edifier | 42, of these 9 by name only | 12: noise control; on 19 more noise control, touch controls and a power-off timer, if the device says it has them |
| Cambridge Audio | 8, of these 2 by name only | 6 |
| 1MORE, Technics, Moondrop, Motorola, Baseus | 126 | 97: by model |
| Shokz, Skullcandy | 26 | 15: some Shokz models |
| SOUNDPEATS, TRUEFREE, EarFun | 86 | 78: by model |
| QCY, TOZO (Linux only, but for 9 of TOZO), Haylou | 206 | 154: by model |
| Others with Google Fast Pair | No list | Noise control, if the device takes it |

The app reads the battery of nearly all models that are not "by name only".

### Mice, keyboards and gaming headsets

These work by their USB receiver or cable. Many Logitech office devices also work over Bluetooth on Linux and Windows.

| Brand | Models recognised | Settings can be changed on |
| :--- | :--- | :--- |
| Razer mice | 77 | 74: DPI, polling rate, lights or buttons |
| Razer keyboards, keypads | 48 | 48: lights, polling rate or keys. Huntsman V3 Pro family (8) by cable: key travel, rapid trigger and one Snap Tap pair, until it is unplugged or kept in the keyboard. Huntsman V2 Analog and Mini Analog: key travel, until it is unplugged. On Linux six of the eight need a rule that the app shows |
| Logitech G and MX | Any that a Lightspeed or Bolt receiver reports, and more by cable | What the device says it has: DPI, polling rate, buttons, wheel, key light. None at a Unifying receiver on Linux |
| SteelSeries mice, keyboards | 29 | 16: DPI, polling rate, buttons, keys or brightness. Apex Pro keyboards by cable: key travel, rapid trigger, a second press and a guard against slips on the Apex Pro, Apex Pro TKL and Apex Pro Gen 3 with firmware 4.16. Some mice cannot confirm changes. [Two wired Apex keyboards](docs/input-id-audit.md#temporary-pictures-on-two-apex-screens) can show a temporary PNG |
| MonsGeek, Akko, Attack Shark and related | [This list](docs/research/input/rongyuan-models.md) | By model. Keyboards by cable: lights, keys, key travel, rapid trigger, second jobs. Mice by receiver: DPI, polling rate, sleep time |
| Keychron, Lemokey with magnetic keys (HE, TMR) | [List](docs/input-id-audit.md#magnetic-keys-of-keychron-and-lemokey) | By cable, key travel, rapid trigger and last key wins by model. The Q1 HE 8K offers per-key travel and rapid trigger alongside its profile default. On keyboards with a light for each key also the colour of each key. Linux needs a rule that the app shows |
| Wooting with firmware 2.10 or later | [List](docs/input-id-audit.md#magnetic-keys-of-wooting) | Key travel, rapid trigger, last key wins, tap and hold, colour of each key and brightness by cable. By depth on the 60HE+ with firmware 2.13.0, 2.14.1 or 2.14.2. On Linux the app shows the rule you need |
| MCHOSE Ace 68 II, Air II, Air III, V2 III and Mix 87 III | 5 | By cable: key travel, rapid trigger, what the keys do, second jobs, profile in use. On Linux with a rule that the app shows |
| Keyboards with VIA or Vial | Any with VIA protocol 9 to 13 | Keys, lights. On Linux with [a rule](docs/input-id-audit.md#access-on-linux) that you install yourself; for keyboards it knows the app shows it |
| ATK, VXE and VGN mice | 231 | Windows, and Linux with the `.deb`: DPI, polling rate, lift-off, sleep, buttons, by model. macOS: only the VXE R1 NK by its cable |
| MCHOSE mice | 48 | Most: DPI, polling rate, sleep, lift-off, buttons, by model. On Linux many need the `.deb` |
| ASUS ROG and TUF, Rapoo, Lamzu, WLmouse, Pulsar (first wireless ones), Ninjutso, Glorious, Redragon M933-ULT, AULA V9 and X9 mice | [Lists](docs/input-id-audit.md#asus-rog-and-tuf) | Most: DPI, polling rate, lift-off, sleep, buttons and more, by model. AULA: battery, DPI, report rate, sleep and more, and buttons by cable. The older wireless Glorious mice: battery only. On most models nobody is known to have tried the buttons. What works depends on the model and the system |
| Corsair mice, keyboards | 9 | 3: DPI steps on Ironclaw RGB and Nightsword RGB. Wired Ironclaw RGB Wireless offers brightness and the profile 1 DPI stage on Windows, and on macOS with a vendor-only HID collection |
| Headsets with a USB dongle by SteelSeries, Logitech, HyperX, Corsair, Audeze, Sony INZONE, Razer, Astro (not on macOS) | 66 | Sidetone, power-off time, noise control or equalizer by model. GameBuds and GameBuds X offer single and double presses. The Corsair Virtuoso XT also offers light brightness over receiver 0A64 |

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
- **Your own equalizer.** Set the bands yourself on many earbuds, now also by OnePlus, OPPO, realme, TOZO, 1MORE, Motorola, SOUNDPEATS and EarFun, by model. The old curve can be put back where the earbuds tell it. Most of these were not yet tried on real earbuds.
- **Buttons and keys.** Choose what a button or key does. It is stored in the device, a copy is made first, and you can put it back.
- **DPI, polling rate and lights** of mice and keyboards.
- **Magnetic keys.** How deep a key must go and rapid trigger, for one key, several, or all at once. On some models also last key wins (Snap Tap), another key on a tap, and a key that stays on. Some games forbid Snap Tap: check the rules of your game. Ready sets for games are starting points for a few keys in one step.
- **One colour on all devices.** Pick a colour, or Off, for every connected mouse and keyboard whose lights the app can set. "Put back" returns the lights from before.
- **Actions.** A mouse button or a key opens a program, types a text, presses keys or puts a scene on. The app must be running.
- **Gestures on Logitech mice.** Hold a button and move the mouse for an action, also a different one per program. Linux and Windows, while the app runs. Not yet tried on a real mouse.
- **Lights that follow.** The sound, the screen or colours of your own, on a few Razer mice, VIA keyboards and some Logitech devices. Sound needs Linux; the screen needs Windows or Linux with X11. Not yet tried on a real device.
- **Macros in the mouse.** Store a macro in a Logitech or Razer mouse that has memory for it. It works without the app. Some games forbid macros.
- **Try it.** A setting that is not certain on your model can be tried on your own device. The old value goes back unless you say that it worked. [For which models](docs/try-it.md).
- **Games.** Another DPI, light or noise control while a game runs, and the values from before when it ends. Works on GNOME with Wayland too. Only for what a device is known not to store, and not in the Flatpak.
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

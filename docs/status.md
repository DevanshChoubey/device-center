# What works, area by area

The short answer for your device is on the [front page](../README.md#does-it-work-with-mine). This page has the longer one. Per model:
[devices.md](devices.md). Per brand: [brands.md](brands.md). Per release: [CHANGELOG.md](../CHANGELOG.md).

On Linux it is tested on real hardware: every feature the app had at the time works on the Sony WH-1000XM4 and the Samsung Galaxy Buds Pro. The
Windows and macOS builds are the same app and are ready to try, but nobody has tested them on real hardware yet, apart from one user on macOS whose OnePlus
Nord Buds 4 showed their values ([devices.md](devices.md)); no change was tried there. If you try Device Center on
any system or device, please [report what worked](https://github.com/DevanshChoubey/device-center/issues/new?template=device.yml): that is
how a model gets marked tested.

| Area | State |
| :--- | :--- |
| Desktop app | Home, Batteries (every wireless device on Linux, game controllers also on Windows and macOS; untested), Settings, the tray and low-battery alerts |
| Sony, protocol v1 (such as the WH-1000XM4) | Listening mode, Sound, Controls, Battery, About, Connection and Forget |
| Samsung Galaxy Buds Pro | Noise Control, Ambient Sound, Sound, Controls & Gestures, Ear Detection, Connection and About. The other 12 Galaxy models get the same pages with what each model takes (untested) |
| OnePlus, OPPO and realme | A settings page for every model, values only for the unconfirmed ones (untested) |
| Also with a settings page, untested | Sony protocol v2 (such as the WH-1000XM5), Nothing and CMF, Soundcore, Pixel Buds, AirPods and Beats, Bose, Sennheiser, Xiaomi and Redmi, vivo, Huawei and Honor, Jabra, SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus (Bowie MH1), Haylou (S40), QCY and TOZO (Linux only), JBL (Linux only), Edifier, the Melomania A100 and Fast Pair devices |
| Mice and keyboards | Razer, Logitech, MonsGeek, Akko and related keyboards, VIA and Vial keyboards, and some by SteelSeries and Corsair, by their own receiver or cable: battery and settings (DPI, polling rate, lights, keys). [What was tried](devices.md#mice-and-keyboards-on-usb), [every model](input-id-audit.md) |
| Game controllers | The battery only. Linux: what the system knows (PlayStation, Nintendo, Xbox). Windows: Xbox, PlayStation, some 8BitDo and Flydigi. macOS: what macOS says. [Which ones](controller-id-audit.md) (untested) |
| Gaming headsets with a USB dongle | SteelSeries, Logitech, HyperX, Corsair, Audeze, Sony (INZONE), Razer and Astro, on Linux and Windows: [headset-id-audit.md](headset-id-audit.md) (untested) |
| Also | The sound codec (Linux), the headset microphone, global shortcuts, Connect and Disconnect, and Add device (Linux) |
| `dcx` command line | Reads and changes what the app does for a device. `dcx scan` and `dcx pair` add a device (Linux), `dcx connect` and `dcx disconnect` connect one, and `dcx shortcut` does what the app's shortcuts do, on desktops that offer apps none. [How to use it](command-line.md) |
| Linux | Tested on real hardware (WH-1000XM4, Galaxy Buds Pro) on Ubuntu 26.04 with GNOME on Wayland |
| Windows and macOS | Ready to try, not yet tested on real hardware. Bluetooth devices on an RFCOMM link work there (Sony, Galaxy Buds and most others); AirPods (L2CAP), the noise control of Beats and the Edifier models on Bluetooth LE are Linux only. Adding a device is done in the system's Bluetooth settings, and on Windows Connect and Disconnect work for Bluetooth audio devices only |
| Per model | Tested models and what was checked: [devices.md](devices.md). Every other model is untested until someone reports it |

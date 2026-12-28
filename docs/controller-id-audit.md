# Game controllers: ids and sources

Only the battery is read. There are no settings, and nothing that is pressed is looked at, kept or logged. Nobody has tried any of this
with Device Center on a real controller: every row is Untested.

## Where the level comes from

| System | First | Then |
| :--- | :--- | :--- |
| Linux | The system: UPower, or the kernel's list without it | Nothing. No controller is opened |
| Windows | The level Windows keeps for a Bluetooth device; the four words of `XInput` for Microsoft's own wireless ids | One report that the controller sends anyway (Sony, 8BitDo), or one question to the receiver (Flydigi) |
| macOS | Apple's `GameController` framework, macOS 11 and later | Nothing. No controller is opened |

- On USB only the models below are opened at all; on Bluetooth every HID device is looked at for the level that Windows keeps, without the right to read it.
- A report on Windows has the buttons and the battery in one piece, as Sony's driver shows, so there is no way to get only the battery. Of its bytes only
  the number, the battery and, on Bluetooth, the check sum are looked at (`listen.rs`), and the copy is overwritten at once. The controller is opened
  for that moment, without the right to write.
- No controller is switched to another report mode. DualShock 4, DualSense, and the older 8BitDo models tell their battery only after a program has
  read a certain report from them. Device Center never reads that report. The row then says why there is no level.
- A level is a percentage only where the source says how it is worked out. `XInput` gives words, so words are shown.

## What each controller tells

| Controller | Ids | Linux | Windows | macOS | Source for what we read ourselves | Tried on a real one |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Sony DualShock 4 | `054C:05C4`, `054C:09CC` | percentage in steps of 10 | the same: by cable; on Bluetooth only while a game or Steam uses its full reports | as macOS says | official: Sony's own Linux driver (torvalds/linux `ec4bfec8`, `drivers/hid/hid-playstation.c`) | by nobody with this app. Joule has reports of a cable and of Bluetooth |
| DualShock 4 on Sony's USB adapter | `054C:0BA0` | the same | the same | as macOS says | official: the same file, `dualshock4_dongle_parse_report` | not known |
| Sony DualSense, DualSense Edge | `054C:0CE6`, `054C:0DF2` | the same | as the DualShock 4 | as macOS says | official: the same file, `dualsense_parse_report` | by nobody with this app. Joule: one DualSense by cable |
| Xbox by the wireless adapter | `045E:0B12` and others | a word, with the xone driver | a word (`XInput`) | as macOS says | documented by Microsoft (`XINPUT_BATTERY_INFORMATION`) | by nobody with this app |
| Xbox on Bluetooth, newer firmware (Low Energy) | `045E:0B13`, `0B20`, `0B21`, `0B22` | percentage, from the Bluetooth service | percentage, the one in Windows' own settings; else a word | as macOS says | three separate projects read the same property (see `pads.rs` in `dc-transport-windows`) | by nobody with this app |
| Xbox on Bluetooth, older firmware | `045E:02E0`, `02FD`, `0B05` | a word with xpadneo; without it none (see below) | a word | as macOS says | as above | by nobody with this app |
| 8BitDo Ultimate 2 | `2DC8:6012`, `2DC8:6011` | not read | percentage, with firmware 1.03 or later, in the mode in which it has these ids | as macOS says | 8BitDo's own code in SDL (`d5392244`, `SDL_hidapi_8bitdo.c`; first brought by the account "8BitDo", commits `e18c6bd2`, `efa0e2d5`) | not known |
| 8BitDo Ultimate 3 | `2DC8:202F` | not read | percentage | as macOS says | the same | not known |
| 8BitDo SF30 Pro, SN30 Pro, Pro 2, Pro 3 | `2DC8:6000`, `6100`, `6001`, `6101`, `6003`, `6006`, `6009` | not read | only while a game uses their full reports | as macOS says | the same | not known |
| Flydigi Vader 5 Pro, Apex 5, Apex 6 | `37D7:2401`, `2501`, `2502` | not read | steps of 20%, on the Apex 6 of 10%, by one question | not read | SDL `d5392244`, `SDL_hidapi_flydigi.c`, to which people at Flydigi contribute; BatteryHub `7d0be89e` | not known |
| Nintendo Switch Pro Controller | `057E:2009` | a word (hid-nintendo) | not read: see below | as macOS says | | |

## The question

It is the only report that is sent to a controller, and only on Windows, on the control interface of the receiver (usage page `FFA0`), once
a minute. The guard (`crates/dc-protocol/src/controllers/ask.rs`) lets nothing else through.

| To | Report | Sources |
| :--- | :--- | :--- |
| Flydigi | `00` or, on the Apex 5, `03`, then `5A A5 01 02 00` | SDL sends it every 30 seconds while a game runs; BatteryHub `37D7-2401.json`, `37D7-2501.json`, `37D7-2502.json` |

Never sent: Flydigi's `5A A5 1C` (takes the controller), `11` (who uses it), `12` (shakes it).

BatteryHub counts as the second reading of Flydigi's, because it looks at things that SDL does not: how the controller is connected (byte 6, counted from `5A`)
and the highest step per model. That it is independent of SDL is **not proven**. An answer with a byte 6 other than 0, 1 or 2 gives no level.

No source says whether Flydigi's receiver still answers while the controller is off, so its row says "may be off".

## A wrong percentage on Linux, until this version

An Xbox controller with the older Bluetooth firmware sends its battery as a byte of flags (two bits of level, two for the kind of battery, one for charging, one
for being on), but declares it as a number from 0 to 255. The kernel's HID driver takes it for one, so full and empty batteries both came out near 52%, and
Device Center showed that. It is found by the ids, the bus, and the kernel's name of the entry, and is now "not reported", unless the Bluetooth service has the real level.
xpadneo and xone read the flags themselves and are not affected. Sources: xpadneo `b4af7636` (`docs/reports/xb1s_battery_event.md`,
`docs/descriptors/xb1s_linux.md`), torvalds/linux `ec4bfec8` (`drivers/hid/hid-input.c`). Worked out from the code, not seen on a real controller.

## What stays closed

| What | Why |
| :--- | :--- |
| Nintendo Switch Pro Controller and Joy-Con on Windows | 8BitDo's Pro 2 has the same ids in its Switch mode (SDL `SDL_hidapi_switch.c`), and an 8BitDo is known to say "medium" for ever. No second sign tells them apart. On Bluetooth it would also need a command that switches its reports |
| 8BitDo Ultimate 2C | It tells no battery without changed firmware, which is never used. Its receiver says "wired" and "full" to `XInput` at all times (Joule `0c6d1ffc`); that is never shown |
| What `XInput` says of other makers' controllers | Some always give the same level. The row says so |
| 8BitDo's own questions (`81 04 …`, BatteryHub) | One ordinary project, without a recording, and it lists the Ultimate 2C as working, which is known to be wrong |
| 8BitDo Ultimate 3C+ (`2DC8:2067`) | SDL reads it, but not how long its reports are, and nobody of 8BitDo wrote that part |
| GameSir Nova 2 (`3537:1098`) | One ordinary project sends its receiver `00 01 01` and reads a percentage (WWWyyy452/GamesirBatteryTray `bab189d2`, `GameSirDevice.cs`, compared with the maker's app on a real one). BatteryHub `7d0be89e` has the same bytes, perhaps from it, so that is one source, and a question needs two. **Missing:** a second reading that is not from the first, or a recording from a real one. Until then nothing is sent to it |
| GameSir Cyclone 2, G7 Pro 8K and others (`0F F2`) | The question starts a stream of reports, which is a change of mode |
| Flydigi's older models (`04B4:2412`) | SDL reads no battery there |
| GameSir and Flydigi receivers on Linux | They would need a udev rule that opens the receiver's control interface, on which settings are changed too |
| The level that Windows.Gaming.Input gives | It is the same four steps dressed up as energy (powerpeek `fb99df21`, `WinRtBatteryProvider.cpp`) |

## Projects read

Facts only; no code was taken. libsdl-org/SDL `d5392244` (Zlib), torvalds/linux `ec4bfec8` (GPL-2.0), atar-axis/xpadneo `b4af7636` (GPL-3.0-or-later),
dlundqvist/xone `b39587c` (GPL-2.0-or-later), DillanCidral/Joule `0c6d1ffc` (AGPL-3.0), BigTiger12688/BatteryHub `7d0be89e` (GPL-3.0), k0te1ch/powerpeek `fb99df21`
(GPL-3.0), WWWyyy452/GamesirBatteryTray `bab189d2` (MIT), and the bindings objc2-game-controller 0.3.2 for the texts of Apple's headers. Read 2026-12-28.

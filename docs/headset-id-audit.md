# Gaming headset audit

Every dongle, report and reading of the gaming headsets with a USB dongle, with its sources. Written 2026-12-22. The
lists are in `crates/dc-protocol/src/headsets/models.rs` (`MODELS`) and `headsets/guard.rs` (`SENT`, `NEVER_SENT`);
those files are the authority and their tests check them.

**Result.** Twelve models are read. Sidetone can be changed on seven, the power-off timer on four. The game and chat
balance is only read: it is a dial on the headset, and no source sets it. **Nothing here was tested on hardware by us**;
the owner has none of these headsets. They are read on Linux and Windows (not
tested there either); there is no access code for macOS yet. On Windows the Cloud III S is left out: input reports are
read there only from usage pages FF00 and up, and its page is 01C0.

## Sources

All read on 2026-12-22, for facts only; no code was copied and nothing from them was run.

| Short | Repository | Commit | Licence | Hardware |
| :--- | :--- | :--- | :--- | :--- |
| HC | Sapd/HeadsetControl | `daba7f2` | GPL-3.0-or-later | A widely used tool; owners added or changed most models (the Nova 7 Gen 2 sidetone read-back is an owner's, commit `3019ba3`), and `tests/` has some of their replies |
| K | torvalds/linux, `drivers/hid`: `hid-steelseries-arctis.c`, `hid-corsair-void.c`, `hid-logitech-hidpp.c`, `hid-logitech-headset.c` | `c912c0c` (7.4 development) | GPL-2.0-or-later | Written by owners |
| G | ashkitten/g933-utils, `notes/` | `cb79d38` | MIT | **USB captures of a real G933** with the maker's app |
| S | pwr-Solaar/Solaar, `docs/devices/` | `e7304c4` | GPL-2.0-or-later | **Dumps of real headsets**: G733, G933, G935, G535, PRO X Wireless |
| L | elegos/Linux-Arctis-Manager, `daemon/device-configs/` | `ce07325` | GPL-3.0 | SteelSeries' own device specification, retold; two owners' captures (Nova 7 `22A1`, Arctis 7P+ `2212`) |
| A | loteran/Arctis-Sound-Manager | `4da851b` | GPL-3.0-or-later | The same specification; owners' replies in `tests/` |
| H | LennardKittner/HyperHeadset | `4575766` | GPL-3.0-or-later | The author's Cloud II Wireless (HP); others' Cloud III S Wireless; the maker's app, read |
| O | jurkovic-nikola/OpenLinkHub, `voideliteW`, `voidelitedongle` | `c502697` | GPL-3.0 | Not said |

Independence: G, S, H, O and K's Corsair driver worked from their own devices. L and A retell one specification, so they
count as **one** source. K's SteelSeries and HID++ parts say that they build on HC, so K is a second source there only for
what its author saw on a headset. HC's Cloud II Wireless with Kingston's id says that it comes from H: one source. The
kernel's mailing list was not reachable, so its unmerged Arctis settings patches are not used.

## Models

| Model | Vendor:product | Battery | Sidetone | Power-off timer | Balance | Evidence from a real headset |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| SteelSeries Arctis Nova 7 Gen 2 | 1038:227E | read, % | **change**, 4 levels | **change** | read | HC: an owner read the sidetone back |
| SteelSeries Arctis Nova 7, 7X, newer firmware | 1038:22A1, 22A5, 22A9, 22AD, 229E | read, % | not offered: no read-back seen on these | not offered, same | read | L: capture of a `22A1` |
| SteelSeries Arctis Nova 7, 7X, first firmware | 1038:2202, 2206, 223A, 227A | read, 5 steps | not offered: cannot be read back (L) | not offered, same | read | HC and K |
| SteelSeries Arctis 7+ | 1038:220E, 2236 | read, 5 steps | not offered, same | not offered, same | read | HC; L: capture of the sibling `2212` |
| Logitech G733 | 046D:0AB5, 0AFE | read, words | **change**, 0 to 100 | **change** | – | S: two dumps with sidetone and timer |
| Logitech G933 | 046D:0A5B | read, words | **change** | **change** | – | G: captures; S: dump |
| Logitech G935 | 046D:0A87 | read, words | **change** | not offered: one source | – | S: dump with sidetone; K: battery |
| Logitech G535 | 046D:0AC4 | read, words | **change** | not offered: one source (HC) | – | S: dump; HC checks the echo |
| Logitech PRO X Wireless | 046D:0ABA | read, words | **change** | not offered: sources disagree | – | S: dump with sidetone |
| Corsair Void Elite Wireless | 1B1C:0A51, 0A55, 0A75 | read, % | not offered: sources disagree | not offered: no source | – | K, HC, O |
| HyperX Cloud II Wireless (HP) | 03F0:018B, 0696 | read, % | not offered: one source (H) | **change** | – | H and HC |
| HyperX Cloud III S Wireless | 03F0:02CC | read, % | **change**, on or off | not offered: one source for the read-back | – | HC and H, different owners |

Known disagreements, and what we do:

- **Corsair sidetone.** K and HC send `FF 0B 00 FF 04 0E FF 05 01 04 00 xx` with 200 to 255; O sends `01` in place of the
  second `FF`, another scale, and `CA 05` first. Nor can it be read back. Never sent.
- **PRO X Wireless timer.** HC sends it to feature index 7. S's dump of a real one ends at index 6. Not offered.
- **Cloud II Wireless "is it connected" (`01`).** H found that it resets the headset's state and can unmute the microphone.
  Never sent, so this headset can only be "no answer", not "off".

## Which interface is opened

A node is opened only if **all** of these fit, read from `sysfs` before opening it: USB bus, vendor, product, interface
number, a top-level collection with the usage page and usage, and an output report with the id. After opening and before
the first byte, the node's device number must be the one `sysfs` has for it, and everything is checked again.

| Family | Interface | Usage page:usage | Output report | Source |
| :--- | :--- | :--- | :--- | :--- |
| SteelSeries | 3 | FFC0:0001 | none numbered (0) | HC, K, L |
| Logitech (not G535) | 3 | FF43:0202 | 11 | HC, S |
| Logitech G535 | 3 | 000C:0001 | 11 | HC, S |
| Corsair | 3 | FFC5:0001 | C9 | HC, O |
| HyperX Cloud II | 0 | FF90:0303 | 06 | HC |
| HyperX Cloud III S | 3 | 01C0:0001 | 0C | HC |

No source prints a whole report descriptor for these, so whether each one declares the report under the listed page is
what an owner's check must show first. If it does not, the headset is simply not listed; nothing is sent.

## Frames

Hex, without the zero padding to the declared length. `->` is what we send, `<-` the answer. Both sources of every id are
beside it in `SENT`.

| Family | Request | Bytes | Answer |
| :--- | :--- | :--- | :--- |
| SteelSeries | status | `-> 00 B0` | `<- B0 connection battery charging game chat`: connection 3 on, 1 and 2 off; charging 1 yes, 2 plugged in, 3 on battery |
| | audio settings | `-> 00 20` | `<- 20 microphone sidetone limiter` |
| | power settings | `-> 00 A0` | `<- A0 minutes light` |
| | set sidetone, timer | `-> 00 39 0..3`, `-> 00 A3 minutes` | none; then `-> 00 09` (save), 1.6 s of silence, status, and the read above |
| Logitech | find a feature | `-> 11 FF 00 0D hi lo` | `<- 11 FF 00 0D index type version`; index 0: not there |
| | battery (`1F20`) | `-> 11 FF i 0D` | `<- 11 FF i 0D mV mV state`: 1 on battery, 3 charging, 7 full; all 0: off |
| | timer | `-> 11 FF i 1D`, `-> 11 FF i 2D minutes` | the same value back; only from feature version 2 |
| | sidetone (`8300`) | `-> 11 FF i 0D`, `-> 11 FF i 1D 0..100` | the same value back |
| | error | | `<- 11 FF FF i function code` |
| Corsair | status | `-> C9 64` | `<- 64 buttons level connection state`: connection 177 on; the level's top bit is the microphone arm |
| Cloud II | battery, charging, timer | `-> 06 FF BB 02`, `03`, `07` | `<- 06 FF BB 02 . . . level`; `<- 06 FF BB 03 state`; `<- 06 FF BB 07 minutes` |
| | set timer | `-> 06 FF BB 22 minutes` | an echo; then the read above |
| Cloud III S | connection, battery, charging | `-> 0C 02 03 01 00 02`, `06`, `48` | `<- 0C 02 03 01 00 c value`: 2 is on; battery `FF` is off |
| | set sidetone | `-> 0C 02 03 00 00 0D 0..1` | `<- 0D . . . 05 on`, which it sends by itself |

The low half of the function byte (`D`) is ours: the answer to another program's question has another one there and is
not taken for ours.

## What confirms a change

Rule A5. Only a value the headset gives after the change:

- SteelSeries and Cloud II: the value read back. The SteelSeries dongle repeats settings for a headset that is off (HC,
  `steelseries_arctis_nova_5.hpp`), so the headset must be on before and after, or nothing is sent and nothing confirmed.
- Logitech: the echo, and then the value read back.
- Cloud III S: the report it sends when the setting changes. Until it has sent one, its sidetone is "not reported". The two
  commands that would read its sidetone and timer (`16`, `4B`) have one source (H) and are not sent.

**Open point, Arctis Nova 7 Gen 2 timer.** The answer to `A0` was seen on two siblings (Nova 5 and Nova 3 Wireless, in A) and is in the maker's specification, but
no source shows it from a `227E`. No source says that a timer change (`A3`) was timed on a `227E` either. If it stays silent there, a timer change ends as
"not confirmed" with the last confirmed time still shown as that, and the next read shows no time at all; when nothing was ever read, the
timer cannot be changed. Decided 2026-12-22 by the coordinator: the timer stays, checklist item 6 settles it. Tests:
`a_timer_whose_read_back_stays_silent_is_not_confirmed` (dc-api) and `..._ends_as_not_confirmed` (dc-app).

## Battery words

A percentage is shown only where the headset sends one. The rest are words.

- **Five steps** (Nova 7 first firmware, Arctis 7+): 0 critical, 1 low, 2 normal, 3 high, 4 full. HC, K and L turn them
  into 0, 25, 50, 75 and 100 %; we do not.
- **Voltage** (Logitech): below 10 % critical, below 25 % low, below 60 % normal, else high, each by two curves, and
  the emptier word counts. "Full" only when the headset says so (state 7). The curves in mV at 10, 25 and 60 %:

| Model | Curve A | Curve B |
| :--- | :--- | :--- |
| G933, G935 | 3546, 3592, 3640 (K) | 3570, 3595, 3701 (G, `maps/0A5B/discharging.csv`) |
| G733 | 3500, 3675, 3850 (HC, `LOGITECH_G633`) | 3671, 3734, 3859 (S, one curve for all) |
| G535 | 3686, 3748, 3889 (HC) | S |
| PRO X Wireless | 3693, 3760, 3894 (HC) | S |

  HC and S give a few points; the values between them are ours, on a straight line.
- **While charging** the Logitech voltage is too high, and the Corsair level is about 54 too high (K). No level is shown
  then, only that it is charging.

## When Linux already has the level

Linux's own drivers report the battery of the Corsair Void family, the G935 and, in the newest versions, many Arctis
headsets. That level is used and the headset is not asked for it again. Four traps, all in K:

- the Arctis driver says **100** before its first reading and while the headset is off; only `status` then says "Unknown";
- it turns the five steps into percentages, and the Logitech driver works its percentage out from the voltage: both become
  words again;
- the Corsair driver passes on the level that is wrong while charging;
- the Arctis status also carries the balance, so on those the status is still asked for, for the balance.

## Not offered

| Headset | Why |
| :--- | :--- |
| HyperX Cloud Alpha Wireless (03F0:098D) | HC and H agree on its commands, but no source names the interface and usage page, and H contradicts itself on the sidetone command |
| HyperX Cloud II Wireless (0951:1718) | One source: HC took it from H |
| HyperX Cloud Flight, Cloud III Wireless, Cloud II Core | One source, or a voltage with two very different curves |
| Logitech PRO X 2 (046D:0AF7) | K and HC agree on the battery; its settings need Logitech's newer protocol. Next candidate |
| Logitech G533 | HC and G send different sidetone commands |
| SteelSeries Arctis Nova 5 | K and HC, L read the battery from different bytes |
| SteelSeries Arctis Nova 7X `2258`, `22A4`, WoW `22AB` | The sources disagree on which firmware these ids mean |
| SteelSeries Arctis 1, 7, 9, Pro Wireless | Battery is well proven (HC, K, L); no setting can be read back. Next candidates for reading |
| Corsair Virtuoso, HS80, HS70 | One source each for what we would send |

## Never sent

`NEVER_SENT` has each with its reason: factory reset, pairing mode, the volume limiter (hearing protection), firmware update
and device reset features, the Corsair alert sound, software mode and light chip registers, and microphone mute.

## Access on Linux

`packaging/linux/60-device-center-headsets.rules` gives the person at the computer (`uaccess`) access to the listed
dongles; a test compares it with `MODELS`. The .deb installs it, and the Linux archive carries it for a manual install. A
dongle that was plugged in before must be plugged in again. Without access the app says so and what to do
(`dc_api::headsets::NO_ACCESS`); a level Linux itself reports is still shown. A Flatpak cannot install the rule.

## Hardware checklist (Linux)

For each headset: model, `lsusb` ids, kernel version, headset firmware, date.

1. `dcx headset list` before the rule is installed says "no access" and what to do; after installing it and plugging the
   dongle in again, the headset is listed. If it is never listed, attach `report_descriptor` of the dongle's nodes.
2. The battery agrees with the headset's own voice or the maker's app, on battery and while charging.
3. Switch the headset off: within 15 s to a minute it is "off or out of reach" and its values are stale. On again: read again.
4. Pull the dongle out: "dongle unplugged".
5. Sidetone, where offered: change it, hear it change, switch the headset off and on, and look whether it was kept.
6. Power-off timer, where offered: set the shortest, leave the headset silent, and time it.
   On an Arctis Nova 7 Gen 2 also note whether the current time is shown at all, and whether a change ends as confirmed.
7. Balance: turn the dial, `dcx headset status` again.
8. Sound and microphone keep working while the headset is read and changed.
9. The app: the headset is in the sidebar and on Home, its page says the same as `dcx headset status`, and a change made on the page is
   heard on the headset.

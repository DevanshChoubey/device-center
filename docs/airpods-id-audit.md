# AirPods and Beats packet audit

Every packet the AirPods and Beats port sends or reads, checked against a second source. Written 2026-12-05. The
lists are in `crates/dc-protocol/src/airpods/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its
tests check it. Extended 2026-12-21 with more sources: ear detection, Beats 360, battery status `05`, the noise
control of the Powerbeats Pro 2, and what every other setting is missing. No packet was added to what is sent.

**Result.** Three packets are sent: the handshake, the request for reports and the noise control change (off, noise
cancelling, transparency). 31 models are recognised from the Apple product id in the modalias. The batteries and
charging are read on every model, and noise control on the models below; noise control is changed in
`dcx`. Conversational awareness is not shown: the device reports it only once, at connect. Where the
two earbuds are (in the ear, out of it, in the case) is read on true wireless models that report it. The link is an L2CAP channel, a new kind of link for this app, on Linux, and on
macOS only when chosen (see "Windows and macOS"). On Windows and macOS 11 Beats are read over the serial port instead ([earbuds-id-audit.md](earbuds-id-audit.md), "Beats"). The owner has
no AirPods or Beats, and nothing here has been tried on a real device.

## Sources

BudsLink credits two projects for its AirPods code (`airpodsSocket.js:17-22`): MagicPodsCore for the battery report
and noise control, and librepods for conversational awareness and the protocol definitions. BudsLink is therefore
not independent of them; they are the second sources, and every packet we send is in both.

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `airpods/` | `c7d169b` | GPL-3.0-or-later | MagicPodsCore and librepods (its credits) |
| steam3d/MagicPodsCore, `src/sdk/aap/` | `31714b4` | GPL-3.0 | Its own reverse engineering (its packet setters and enums) |
| librepods-org/librepods, `docs/AAP Definitions.md` | `89356c0` | GPL-3.0 | Captures of a real AirPods Pro 2, with packets copied verbatim |

Both were read on 2026-12-05. More were read on 2026-12-21:

| Source | Commit | Licence | Independence |
| :--- | :--- | :--- | :--- |
| d4rken-org/capod | `1c2bb94` | GPL-3.0 | Partly: names MagicPodsCore, librepods and apple-wireshark as sources of its opcodes, but its session tests are its own captures of an AirPods Pro, Pro 2nd Gen USB-C and Pro 3rd Gen. Its features per model are not a copy of MagicPodsCore's: the two lists differ |
| andrewkomkov/GreenPods, `docs/protocol-research.md` | `cd171e5` | MIT | Credits librepods, tyalie and CAPod (model ids); its ear detection captures of an AirPods Pro 3rd Gen are its own |
| Gumko/airpods-native-win | `390259d` | MIT | Its own captures and tests with an AirPods 5th Gen with Wireless Charging Case |
| pabloaul/apple-wireshark | `2e98222` | GPL | Yes: names taken from Apple's own Bluetooth stack |
| tyalie/AAP-Protocol-Defintion | `d8d016d` | read for facts only | Yes, the earliest; nothing here rests on it |

Only numbers, layouts and single packets were taken, no code.

## Link

AAP runs over L2CAP on PSM `0x1001` (4097), in BudsLink (`airpodsDevice.js:112`), MagicPodsCore and librepods. There
is no length field and no checksum: one L2CAP packet is one message. `dc-transport` opens a `SeqPacket` channel to
the device directly (`LinkProfile::L2cap`), only when BlueZ says it is paired and connected, with a 10 s deadline.
BudsLink tries the accessory service through the BlueZ profile manager first and falls back to the PSM; we connect
the PSM only, as MagicPodsCore and librepods do, because bluer's profile route (`rfcomm::profile`) hands the
connection over only as an RFCOMM `Stream`, which keeps no packet boundaries, and AAP packets have no length field.
The channel is handed over only once the kernel says it is up, and a connect still pending is never dropped
(`bluez/l2cap.rs`; see Seen on real devices). macOS has its own backend (see "Windows and macOS"); Windows has none.

The family is recognised by the accessory service `74ec2172-0bad-4d01-8f77-997b2be0722a`
(`airpodsDevice.js:21`) and the model by the product id in the modalias, `v004Cp<product>d` (Apple's vendor id
`004C`). A device with the service but a product id not in the table is left to the other families (a Beats device
with Fast Pair is handled here, before Fast Pair).

## Sent

| Packet | Id | BudsLink line (`airpodsConfig.js`) | librepods (`AAP Definitions.md`) | MagicPodsCore (`src/sdk/aap/`) |
| :--- | :--- | :--- | :--- | :--- |
| Handshake, `00 00 04 00 01 00 02 00` and eight `00` | `0x0001` | 133 | L9 | `setters/AapInit.cpp:15` |
| Ask for every report, `04 00 04 00 0F 00 FF FF FF FF` | `0x040F` | 142 | L41 | `setters/AapEnableNotifications.cpp:16` |
| Noise control, `04 00 04 00 09 00 0D mode 00 00 00`, mode `01` off, `02` noise cancelling, `03` transparency | `0x0409` | 176 | L196-L204 | `setters/AapSetAnc.cpp:19` |

The request for reports goes out once the handshake is answered, and no sooner than 250 ms after the handshake.
BudsLink sends it after the 250 ms alone (`airpodsSocket.js:54-73`), but earbuds that have only just connected take
longer to answer and drop what comes before (see Seen on real devices). With no answer for 3 s the request goes out
anyway, once, and once more if the answer comes later. With no report, every value is "no reply" 5 s after the last
request: 8 s after the handshake when nothing comes. librepods'
capture has `FE` as the third mask byte (L35) and says `FF FF FF FF` works too (L41). MagicPodsCore sends `EF`, then
`FF` (`device/AapDevice.cpp:205-206`); its enum says to always use `FF` and records an iPhone sending `FE`, then `FF`
(`enums/AapNotificationsMode.h:22-39`). Nobody knows what the mask bytes mean; we send `FF`, the one value both
sources send or say works. Mode `04` (adaptive) is refused by the guard.

**Settings reported when the link opens** (2026-12-30). `09 26` (personalized volume, `01` on, `02` off), `09 25`
(volume swipe, the same) and `09 23` (time between swipes, `00` default, `01` longer, `02` longest): librepods
`89356c0` `docs/control_commands.md` L134-L148 and MagicPodsCore `31714b4` `setters/AapSet*.cpp:18`. librepods' app
counts the swipe time from `01` (`AccessibilitySettingsScreen.kt`); its own document, MagicPodsCore, CAPod and a real
Pro 3 that reports `00` (LinuxPods `9b46bf0` `docs/protocol/aap/settings.md`) count from `00`, which is what we do.

| Setting | Models (both CAPod `60e5603` `PodModel.kt` and librepods `89356c0` `data/AirPods.kt`) |
| :--- | :--- |
| Personalized volume | AirPods 4th Gen with ANC, Pro 2nd Gen, Pro 2nd Gen USB-C, Pro 3rd Gen |
| Volume swipe and the time between swipes | AirPods 5th Gen with Wireless Charging Case, Pro 2nd Gen, Pro 2nd Gen USB-C, Pro 3rd Gen |

librepods also gives personalized volume to the two AirPods 5th Gen and CAPod does not, so they do not get it. zeffd/airpods
found that an AirPods 4 with ANC refuses volume swipe, which fits the table.

## Never sent

| Packet | Why |
| :--- | :--- |
| Specific features (`4D`) | It changes how the earbuds behave, and its bytes differ between the sources (`FF` in librepods, `0E` in MagicPodsCore, `D7` in CAPod) |
| Adaptive noise control (`09 0D 04`) | It works only after the specific features packet |
| Adaptive audio noise level (`09 2E`) | A change is not reported: MagicPodsCore `AapAdaptiveAudioNoiseCapability.cpp:61` |
| Press-and-hold time (`09 18`) | A change is not reported (MagicPodsCore `AapPressAndHoldDurationCapability.cpp:61`), and the sources disagree on what `01` is (Open) |
| Press-and-hold action (`09 16`) | Not reported (MagicPodsCore `AapPressAndHoldAirPodModeCapability.cpp:96`), and the sources disagree: `01` is Siri and `05` noise control in MagicPodsCore and apple-wireshark, the other way round in librepods |
| Allow off in the listening modes (`09 34`) | Not reported, so nothing could confirm it (MagicPodsCore `AapCmdSettings.h`) |
| Rename (`1A`) | Changes the device's name |
| Case sounds (`12`) | Playing sounds is not offered |
| Hearing and transparency tuning (`53`) | Hearing settings are health data |
| Head tracking (`17`) | Outside what this app offers |

The ids of the settings that are "not reported" are not in doubt. What is missing is a confirmation (rules A5 and H5).

## Allowed by the owner 2026-12-30

Five settings were on the list above and were **allowed by the owner 2026-12-30**. **Nobody is known to have tried our
exact way** (this app sending them from a computer and, for the first three, closing and opening the channel to read
them back). Every one is offered only on a model two projects name.

| Setting | Packet and values | Two sources for them | How it is shown |
| :--- | :--- | :--- | :--- |
| Conversational awareness | `09 28`: `01` on, `02` off | librepods `control_commands.md` L152; MagicPodsCore `AapSetConversationAwarenessStatus.cpp:18` | confirmed by a report or by the new link |
| Noise cancelling with one earbud | `09 1B`: `01` on, `02` off | librepods L111; MagicPodsCore `AapSetNoiseCancellationOneAirPod.cpp:18` | the same |
| Press speed | `09 17`: `00` default, `01` slower, `02` slowest | librepods L99; MagicPodsCore `AapSetPressSpeed.cpp:18` | the same |
| Press-and-hold cycle | `09 1A`: bits `01` off, `02` noise cancelling, `04` transparency, `08` adaptive; at least two | librepods L107; MagicPodsCore `AapSetPressAndHoldAirPodModeAnc.cpp:19`; capod `AapSetting.kt` gives the same bits | "Send" only, never confirmed |
| Automatic ear detection | `09 0A`: `01` on, `02` off | librepods L81; capod `DefaultAapDeviceProfile.kt:96` | "Send" only, never confirmed |

| Setting | Models | Which two projects |
| :--- | :--- | :--- |
| Conversational awareness | AirPods 4 with ANC, 5 (both), Pro 2 (both), Pro 3, Max 2 | those already used for the model's `conversational_awareness` flag |
| One earbud | Pro, Pro 2 (both), Pro 3, AirPods 4 with ANC | capod `hasNcOneAirpod`; omarchy-pods `70cbdee` `enums.h` `supportsOneBudANC` |
| Press speed | AirPods 3, 4, 4 with ANC, 5 (both), Pro, Pro 2 (both), Pro 3, Max, Max USB-C, Max 2 | capod `hasPressSpeed`; BudsLink `pressSpeedDurationSupported` |
| Press-and-hold cycle | AirPods 4 with ANC, 5 (both), Pro, Pro 2 (both), Pro 3, the three Max | capod `hasListeningModeCycle`; BudsLink `longPressCycleSupported` |
| Ear detection | AirPods 1, 2, 3, 4, 4 with ANC, Pro, Pro 2 (both), Pro 3 | capod `hasEarDetectionToggle`; librepods' supported AirPods (`data/AirPods.kt`, the switch is not limited by model) |

- The cycle holds only modes the model has: Off only where it is a mode of its own, Adaptive only on the models of
  `ADAPTIVE` (not the Max 2, where capod and BudsLink disagree). Two is the fewest, as in librepods
  `AirPodsViewModel.kt` and capod `NoiseControlCard.kt`.
- A setting of the first three that the earbuds did not report when the link opened has no row and is not sent.
- Automatic ear detection off: the page says before the choice that music won't pause when an earbud is taken out.
- Closed because the sources disagree: ear detection on Powerbeats Pro, Powerbeats Pro 2 and Beats Fit Pro. capod sends them `09 0A`;
  PairFree `67877f4` `data/apple/b2p_opcodes.json` L99 has another command for Beats, `014A` on their serial channel.
- Closed for want of a second source: ear detection on the three AirPods Max (capod only), Powerbeats Fit (PairFree
  only) and AirPods 5 (librepods has them, capod says no).

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| Handshake answer | Starts `01 00 04 00`, 18 bytes on real devices; the request for reports waits for it. A recording keeps it whole only at exactly 4 bytes | BudsLink `airpodsConfig.js:146-147`; captures in capod and LinuxPods (Seen on real devices) |
| Battery (`04`) | Count (1 to 3), then per part `component 01 level status 01`. Component `01` single, `02` right, `04` left, `08` case. Status `00` unknown, `01` charging, `02` not charging, `04` disconnected, `05` disputed: the level is shown and charging is unknown ("Seen on real devices") | librepods L50-L72; MagicPodsCore `AapBatteryType.h:12-13`; status `05`: CAPod `AapPodState.kt:113-117` (seen on the Pro 3rd Gen and Pro 2nd Gen USB-C), librepods `Packets.kt:45`, both "optimized charging"; against it LinuxPods `docs/protocol/aap/battery.md` |
| Ear detection (`06`) | Two bytes, the earbud in the primary role, then the other: `00` in the ear, `01` out of it, `02` in the case, `03` not connected (a closed case). Sent on every change | librepods L108-L121 (`00` to `02`); MagicPodsCore `AapEarDetectionState.h:13-19`; captures in CAPod `AirPodsPro2UsbcAapSessionTest.kt:207-247`, `AirPodsProAapSessionTest.kt:198-233` (with `03`) and GreenPods `protocol-research.md:1030-1090` |
| Noise control (`09`, setting `0D`) | `01` off, `02` noise cancelling, `03` transparency, `04` adaptive | librepods L98-L106; MagicPodsCore `AapAncMode.h:14-17` |
| Conversational awareness (`09`, setting `28`) | `01` on, `02` off; sent once after the request for reports, not on a change. Decoded, and not shown (below) | librepods L138-L156 |

A level of `FF` is "not reported", a level above 100 is invalid (unknown is never 0%). A part a report leaves out
keeps its value; a cell for a part the model does not have (a case on headphones) is ignored. librepods' own example
table names the first cell of its battery capture "left", against its component table and MagicPodsCore, which both
make `02` the right earbud; we follow the component tables. Component `01` (single) is from MagicPodsCore and BudsLink.

**Ear detection names no side.** GreenPods took each earbud out in turn: either one gives `01 00`, then, 0.9 s
later and untouched, `00 01`, as the primary role moves to the earbud still worn. So the two placements are shown
without left or right, the most worn first ("One in the ear, one in the case"), which also keeps the role change
from showing. A byte above `03` makes the reading invalid. No source shows a report straight after the request, so
until an earbud moves the reading is "not read yet", never "no reply". A recording keeps these packets whole: zeroed
they would say that both earbuds are worn.

Anything else (device information with the name and serial numbers, and the rest) is decoded as
`Other`. The scrubber keeps its first 6 bytes in a recording and zeroes the rest.

## Models

30 product ids are in MagicPodsCore `enums/AapModelIds.h:9-38` as well as BudsLink (`airpodsDevice.js:21-44`,
`deviceConfigs/*.js`). Beats 360 (`2038`) is in MagicPodsCore (`:39`) and CAPod (`Beats360.kt:66`), not in BudsLink.
Which models have noise control and conversational awareness comes from BudsLink, with two additions that both
MagicPodsCore and CAPod give:

- Powerbeats Pro 2 has noise control: CAPod `PodModel.kt:538-545`, MagicPodsCore
  `AapPressAndHoldAirPodModeAncCapability.cpp:123`. Nothing is sent to it before it reported a mode itself.
- AirPods Max 2 has conversational awareness: CAPod `PodModel.kt:381-388`, MagicPodsCore `AapInitExt.cpp:27`.

Which models report ear detection is from CAPod `PodModel.kt` (`hasEarDetection`). CAPod also gives it to the AirPods
Max; it is left out there, as no source says what the two bytes mean on headphones.

| Models | Batteries | Noise control | Conversational awareness |
| :--- | :--- | :--- | :--- |
| AirPods Pro (`200E`), Beats Fit Pro (`2012`), Beats Studio Buds Plus (`2016`), Powerbeats Fit (`202F`) | left, right, case | off, noise cancelling, transparency | no |
| Powerbeats Pro 2 (`201D`) | left, right, case | off, noise cancelling, transparency | no |
| AirPods 4th Gen with ANC (`201B`) | left, right, case | off, noise cancelling, transparency | has it; not shown |
| AirPods Pro 2nd Gen (`2014`), Pro 2nd Gen USB-C (`2024`), Pro 3rd Gen (`2027`), AirPods 5th Gen (`2036`), 5th Gen with Wireless Charging Case (`2030`) | left, right, case | noise cancelling, transparency (off is read, not set) | has it; not shown |
| AirPods Max (`200A`), Max USB-C (`201F`), Beats Studio Pro (`2017`) | one | off, noise cancelling, transparency | no |
| AirPods Max 2 (`202D`) | one | off, noise cancelling, transparency | has it; not shown |
| AirPods 1st, 2nd, 3rd, 4th Gen, Beats Solo Buds, Powerbeats Pro | left, right, case | none | no |
| Beats Studio Buds (`2011`) | left, right, case | has it; not read | no |
| Beats Solo 3, Solo 4 | one | none | no |
| Beats Solo Pro (`200C`), Studio 3 (`2009`), Beats 360 (`2038`) | one | has it; not read | no |
| Beats Flex, Beats X, Powerbeats 3, Powerbeats 4 | one | none | no |

On the second group of five, BudsLink offers off only while a listening mode setting (`09 34`) allows it
(`enableTurnOffListeningMode`, `airpodsDevice.js:147-148`). That setting is not reported, so this app cannot know,
and never sends off to them. Adaptive is read on every model with noise control and never set.

The front ends are told that a model has Adaptive (`AirpodsModel::has_adaptive`) only where BudsLink (`adaptiveSupported`, a7fce99)
and CAPod (`hasAdaptiveAnc`) both say so: AirPods 4th Gen with ANC and the group of five. CAPod gives it to the AirPods Max 2 and
BudsLink does not, so nothing is said there until the headphones report the mode.

**Noise control that is not read.** CAPod lists noise control on the Studio Buds, Solo Pro, Studio 3 and Beats 360.
BudsLink gives them none (it does not know Beats 360) and MagicPodsCore does not name them. One pair of Studio Buds was
seen reporting modes `02` and `03`, but its owner says that Transparency turns noise cancelling off and that Adaptive
does not work ([librepods #376](https://github.com/librepods-org/librepods/issues/376)). No capture shows one of the
others reporting a mode. The reading says that this is not confirmed instead of "has no noise control". A recording of
one of them that takes a change and reports it (`09 0D`) would settle it.

**Noise control that no owner has reported trying.** It is offered from feature lists, and only after the device has
reported a mode itself: AirPods 5th Gen (`2036`; the one with the Wireless Charging Case was seen), AirPods Max 2, Beats
Fit Pro, Studio Buds Plus, Studio Pro, Powerbeats Fit and Powerbeats Pro 2. The sources disagree on the Powerbeats Pro 2
(BudsLink gives it none), and only MagicPodsCore, which BudsLink credits, gives the id of the Powerbeats Fit. An AirPods Max 2 did
report mode `02`, and setting `34` with the value `01`
([PairFree #81](https://github.com/Omega-Destroyer/PairFree/issues/81)), so it may refuse off while that setting does not allow it.

**Ear detection** is read on every AirPods earbud model, Beats Fit Pro, Powerbeats Pro and Powerbeats Pro 2. No
source gives it to the Powerbeats Fit, Studio Buds, Studio Buds Plus or Solo Buds.

**Beats 360** is taken here before Fast Pair. No source has a capture of it, so its one battery is what MagicPodsCore
and CAPod say of its shape; if it reports left and right they are ignored and the battery is "no reply".

**No public source** gives a product id for any AirPods or Beats model not in the table.

## What confirms a write

The settings reported when the link opens are sent only after the earbuds reported the setting on this connection (so a
device that does not have it is never asked). They are always sent, also when the value is the one reported, as it may
have been changed on a phone since. A report of the value within 2 s confirms. Otherwise the accessory channel (L2CAP,
not the audio link) is closed, opened again after 0.5 s, and the value the earbuds report then decides; with none within
8 s the change is not confirmed. LinuxPods `9b46bf0` `docs/protocol/aap/session.md` shows the settings reported on each
new channel, also on a pair that was already connected (Pro 2 USB-C, #149), and zeffd/airpods `02845aa` `README.md`
says to reconnect and read. Nothing of this was tried by us, and no source shows our exact close and open.
Values are dated (`Snapshot`), as a later change elsewhere is not reported.

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
| Noise control | The device's report of the new mode, within 5 s (librepods L206, MagicPodsCore) | A report of another mode keeps the change waiting; after 5 s it is not confirmed and the reported mode is shown, unless it is the mode the change replaces: that report can be old news, so the change stays "not confirmed" (Seen on real devices). librepods L208: a model with adaptive answers with another mode when the specific features packet was not sent, which this rule turns into "not confirmed" |

A change is sent once and never retried. A change is refused unless the model has noise control and the device
reported a mode on this link. A change to the mode the device last reported is confirmed without sending anything.
The tests in `crates/dc-api/src/session/airpods/tests.rs` cover devices that echo, stay silent, report another mode,
report late and report a change nobody asked for.

## Seen on real devices

Read on 2026-12-21. Everything here was recorded by other people; this app itself is still untried on hardware.

| What happened | Models | Source |
| :--- | :--- | :--- |
| bluer reported the L2CAP connect done while the channel was still connecting in 13 of 19 connects; it was up 133 to 567 ms later. A pending socket that was dropped left the earbuds holding a second channel, which took the next link down | Pro 3, Pro 2 USB-C | mstroecker/LinuxPods `9b46bf0`, `docs/protocol/linux/l2cap.md`; [bluer #163](https://github.com/bluez/bluer/issues/163), open |
| Just after connecting, the handshake was answered after 1.0 to 1.2 s; requests sent 500 ms after it were never answered on that link | Pro 3 | LinuxPods `docs/protocol/aap/session.md`; the same in mhijazi1/librepods `ec93471`, `linux-rust/src/bluetooth/aacp.rs:26` (1 to 2 s, model not named) |
| The request for reports ending `FF FF FE FF` brought no battery in 70 s, `FF FF FF FF` brought it in under 1 s | Pro 2 (A2698) | [librepods #770](https://github.com/librepods-org/librepods/issues/770) |
| Three battery cells in each report. A part away has status `04` with level `00` or `FF`. The part in a closed case, and the case, are away too | Pro, Pro 2 USB-C, Pro 3 | d4rken-org/capod `1c2bb94` (`AirPods*AapSessionTest.kt`); LinuxPods `docs/protocol/aap/battery.md` |
| Status `04` with a real level: an owner says that `04` with 87 means "in the case, 87%" ([librepods #422](https://github.com/librepods-org/librepods/issues/422)), without the bytes. LinuxPods calls the level under `04` a placeholder and every capture has `00` or `FF`, so no level is shown under `04`. Captured bytes would settle it | Pro 2 (A2698) | the same |
| Battery status `05` for an earbud in the case. capod (`AapPodState.kt:113-117`) and librepods (`Packets.kt:45`) read it as optimized charging; LinuxPods (`docs/protocol/aap/battery.md`) saw the level fall from 99% to 96% under it. The sources disagree, so the level is shown and charging is unknown | Pro 3, Pro 2 USB-C | the same |
| A mode change is echoed about 1 s later, once after a report of the old mode | Pro 3 | LinuxPods `docs/protocol/aap/noise-control.md` |
| A mode change is heard but often not echoed, and can be followed by a report of the old mode. This app then says "not confirmed" | 4 with ANC | the same; zeffd/airpods `02845aa`, `README.md` |
| Off is refused with an error chime unless setting `34` allows it | Pro 3, Pro 2 USB-C | LinuxPods, the same |
| Off is accepted without that setting | 4 with ANC | LinuxPods, the same |
| One battery, and off, noise cancelling and transparency | Max (`200A`) | [BudsLink #156](https://github.com/maniacx/BudsLink/issues/156) |
| Left and right batteries, and modes `02` and `03` reported, over PSM `0x1001`. The table gives this model no noise control, as BudsLink does | Beats Studio Buds | [librepods #376](https://github.com/librepods-org/librepods/issues/376) |
| A direct connect to PSM `0x1001` and the handshake work, the BlueZ profile route does not | Beats Studio Buds Plus | [BudsLink #69](https://github.com/maniacx/BudsLink/issues/69) |

**Seen answering the handshake:** AirPods Pro, Pro 2nd Gen USB-C and Pro 3rd Gen (capod captures; Pro 3 also in
LinuxPods), and Beats Studio Buds Plus (BudsLink #69, 18 bytes). mhijazi1/librepods has the answer from 15 sessions
without naming the model. No answer was found recorded for any other model, which does not mean they stay silent; the
request after 3 s is for them.

## Left out

- **Ear detection per side.** The report names the earbuds by role, not left and right (Read). A separate report
  (`08`) tells which side has the role, but it comes after this one, so pairing the two could name the wrong ear.
- **Pausing playback on ear detection.** Not done; only the reading is there.
- **Other settings sent at connect** (adaptive level, press-and-hold time and the rest): not
  opened (Open).
- **Silence check.** None (rule H6): an idle device sends nothing.
- **Refresh.** Does nothing: every value is a report, and there is no question to ask again.
- **Device information** (name, serial numbers, firmware): it carries identifiers, and nothing here needs it.

## Windows and macOS

The accessory protocol needs an L2CAP channel (PSM `0x1001`).

**macOS: built 2026-12-30, never tried on a Mac.** `dc-transport-macos` opens the channel with
`openL2CAPChannelAsync(_:withPSM:delegate:)`
([Apple](https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/openl2capchannelasync(_:withpsm:delegate:)))
on the same run loop thread as RFCOMM, one packet per callback in and one `writeSync` per packet out; a packet over
the channel's outgoing MTU is an error. Only a paired device that is already connected is used: the call would open a
connection otherwise, so that is checked first, and only our own channel is ever closed. Beats with a serial port keep
that route. Because macOS talks to these earbuds itself and nobody knows what a second channel does, nothing is opened
until a person chooses it for that device (the button on its page, or `dcx airpods-link <device> on`); the choice is
kept in `apple-link.json`. A refused or closed channel is tried once more, then left until "Connect" is pressed again or
the earbuds reconnect.

What a Mac has to show:
- Whether macOS gives an app this channel while it uses the earbuds. One report has a helper of an AirPods Pro 3 app
  opening `0x1001` on macOS 26.7.3 (`channel opened`,
  [airpointer #11](https://github.com/oscarcreatess/airpointer/issues/11)); which call it used is not said, and it then
  failed for another reason. We found no project that changes settings from a Mac this way. The call's header also says
  it succeeds when a channel already exists, so whose channel is handed out is unknown.
- Whether the system reports the accessory service and the Device ID record (from which the model is known) for AirPods.
  Without the service they are not recognised; without the record they show as needing the model.
- Whether the channel's callbacks and MTU behave as built, and what closing our channel does to the sound.

**Windows.** Microsoft gives apps no L2CAP channel; a kernel driver does. Two things exist, both made by others:
- *MagicAAP* (`MagicAAP.sys`, by the author of MagicPodsCore), from Microsoft's Bluetooth echo sample. Its certificate is
  no longer trusted, so it loads only in Windows test mode with Secure Boot off
  ([nah1121/Pods](https://github.com/nah1121/Pods/blob/4b51e5831830ad7db987d258db08b105bba11fc8/docs/INSTALL-DRIVER.md#L43-L77));
  one program at a time can use it. MagicPods' own page about it could not be opened from our session.
- *A signed driver of others*: [Gumko/airpods-native-win](https://github.com/Gumko/airpods-native-win/tree/8f5479099df5cbfa9369e45c2d65225ba4e43bf8)
  takes over the whole Bluetooth USB radio with the WinUSB driver of Windows and hands it back through the signed
  `usbip-win2` driver, keeping Secure Boot on. It does not work with every radio and a fault there takes the computer's
  Bluetooth with it.

Neither is something to ship: the first asks the owner to lower the computer's security, the second takes over all of
Bluetooth. Recommendation: build nothing for Windows.

## Open

- **Mask bytes.** The request for reports differs between the sources in its third mask byte (above); `FF` is the
  value both have.
- **Hardware.** Nothing has been tried on a real device. The first test is whether BlueZ lets `dcx` open PSM `0x1001`
  while the audio profile is connected; other Linux clients do (above).
- **Audio after a reconnect.** [librepods #799](https://github.com/librepods-org/librepods/issues/799) (Pro 3) reports
  that when the accessory channel is up before the earbuds finish connecting, they do not bring up the audio profile.
  There the accessory connect itself brought the device up, which this app never does, but it opens the channel as soon
  as BlueZ says connected. usb/aacpd (AirPods 2) and giovannilentini/device-battery wait 2 s first. Check on hardware.
- **Rulings (2026-12-05).** The specific features packet (`4D`) stays out, as its bytes differ between the sources
  (rule H2), so adaptive is read only. Off stays out on the five models above. Conversational awareness is
  `Unsupported` (Left out).
- **Looked again on 2026-12-25; nothing opened.** Two sources are enough now, but a change must still be confirmed, and no recording shows
  the earbuds echoing any setting but the noise control mode. Owners say the opposite: d4rken's capod `1c2bb94` `AapSetting.kt` L97 (Pro 3, "no echo"),
  zeffd/airpods `02845aa` `README.md` L112 (AirPods 4 ANC, "reconnect and read"), Gumko `4fdc28d` `ble_watcher.rs` L277 (AirPods 5).
  What could open them: the values of `28`, `2E`, `1B`, `17` and `18` come again at connecting. Nobody has published such a reading before and after a change.
- **Adaptive.** `4D` with `FF` is from a Mac's traffic (librepods). With it a Pro 3 echoed `0D 04` (LinuxPods `9b46bf0`
  `docs/protocol/aap/noise-control.md` L221), and a Pro 2 did too (PodBridge issue 159). `D7` works as well on a Pro 3 (capod). The bytes differ, so the packet
  stays out until there is a recording (decided 2026-12-25).
- **Looked again on 2026-12-30.** The settings are reported on every new channel (LinuxPods `9b46bf0`,
  `docs/protocol/aap/session.md`, real Pro 3 and Pro 2 USB-C; CAPod `60e5603` captures of Pro, Pro 2 USB-C, Pro 3), and
  opening it again is how a change is checked. The five settings of "Allowed by the owner" were opened that day.
  **Adaptive level** (`09 2E`): the sources disagree which end is more noise (librepods `AAP Definitions.md` L258:
  `100` filters more; CAPod `DefaultAapDeviceProfile.kt` L91: `0` filters most). **Press-and-hold time** (`09 18`): `01`
  is "shorter" in MagicPodsCore and CAPod and "slower" in librepods. **Microphone side** (`09 01`): never reported, and
  only CAPod says which models have it.
- **Beats** (Studio Buds, Studio Pro, Solo Pro, Studio 3): one owner of the Studio Buds says that Transparency does nothing; for the others only a list of features.

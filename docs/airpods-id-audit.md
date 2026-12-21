# AirPods and Beats packet audit

Every packet the AirPods and Beats port sends or reads, checked against a second source. Written 2026-12-05. The
lists are in `crates/dc-protocol/src/airpods/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its
tests check it.

**Result.** Three packets are sent: the handshake, the request for reports and the noise control change (off, noise
cancelling, transparency). 30 models are recognised from the Apple product id in the modalias. The batteries and
charging are read on every model, and noise control on the models BudsLink gives it; noise control is changed in
`dcx`. Conversational awareness is not shown: the device reports it only once, at connect. The link is an L2CAP channel, a new kind of link for this app. The owner has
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

Both were read on 2026-12-05. Only numbers, layouts and single packets were taken, no code.

## Link

AAP runs over L2CAP on PSM `0x1001` (4097), in BudsLink (`airpodsDevice.js:112`), MagicPodsCore and librepods. There
is no length field and no checksum: one L2CAP packet is one message. `dc-transport` opens a `SeqPacket` channel to
the device directly (`LinkProfile::L2cap`), only when BlueZ says it is paired and connected, with a 10 s deadline.
BudsLink tries the accessory service through the BlueZ profile manager first and falls back to the PSM; we connect
the PSM only, as MagicPodsCore and librepods do, because bluer's profile route (`rfcomm::profile`) hands the
connection over only as an RFCOMM `Stream`, which keeps no packet boundaries, and AAP packets have no length field.
The channel is handed over only once the kernel says it is up, and a connect still pending is never dropped
(`bluez/l2cap.rs`; see Seen on real devices). Windows and macOS have no transport yet; when they get one, L2CAP
needs its own backend there.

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

## Never sent

| Packet | Why |
| :--- | :--- |
| Specific features (`4D`) | It changes how the earbuds behave, and its bytes differ between the sources (`FF` against `0E`) |
| Adaptive noise control (`09 0D 04`) | It works only after the specific features packet |
| Conversational awareness (`09 28`) | librepods says a change is not reported, so nothing could confirm it |
| Adaptive audio noise level (`09 2E`) | No source says the device confirms it |
| Listening mode and press-and-hold cycle (`09 34`, `09 1A`) | Not reported, so nothing could confirm them |
| Rename (`1A`) | Changes the device's name |
| Case sounds, hearing and transparency tuning, head tracking (`12`, `53`, `17`) | Outside what this app offers; hearing settings are health data |

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| Handshake answer | Starts `01 00 04 00`, 18 bytes on real devices; the request for reports waits for it. A recording keeps it whole only at exactly 4 bytes | BudsLink `airpodsConfig.js:146-147`; captures in capod and LinuxPods (Seen on real devices) |
| Battery (`04`) | Count (1 to 3), then per part `component 01 level status 01`. Component `01` single, `02` right, `04` left, `08` case. Status `00` unknown, `01` charging, `02` not charging, `04` disconnected | librepods L50-L72; MagicPodsCore `AapBatteryType.h:12-13` |
| Noise control (`09`, setting `0D`) | `01` off, `02` noise cancelling, `03` transparency, `04` adaptive | librepods L98-L106; MagicPodsCore `AapAncMode.h:14-17` |
| Conversational awareness (`09`, setting `28`) | `01` on, `02` off; sent once after the request for reports, not on a change. Decoded, and not shown (below) | librepods L138-L156 |

A level of `FF` is "not reported", a level above 100 is invalid (unknown is never 0%). A part a report leaves out
keeps its value; a cell for a part the model does not have (a case on headphones) is ignored. librepods' own example
table names the first cell of its battery capture "left", against its component table and MagicPodsCore, which both
make `02` the right earbud; we follow the component tables. Component `01` (single) is from MagicPodsCore and BudsLink.

Anything else (device information with the name and serial numbers, ear detection, and the rest) is decoded as
`Other`. The scrubber keeps its first 6 bytes in a recording and zeroes the rest.

## Models

All 30 product ids are in MagicPodsCore `enums/AapModelIds.h:9-38` as well as BudsLink (`airpodsDevice.js:21-44`,
`deviceConfigs/*.js`). Which models have noise control and conversational awareness comes from BudsLink only: no
second source lists features per model.

| Models | Batteries | Noise control | Conversational awareness |
| :--- | :--- | :--- | :--- |
| AirPods Pro (`200E`), Beats Fit Pro (`2012`), Beats Studio Buds Plus (`2016`), Powerbeats Fit (`202F`) | left, right, case | off, noise cancelling, transparency | no |
| AirPods 4th Gen with ANC (`201B`) | left, right, case | off, noise cancelling, transparency | has it; not shown |
| AirPods Pro 2nd Gen (`2014`), Pro 2nd Gen USB-C (`2024`), Pro 3rd Gen (`2027`), AirPods 5th Gen (`2036`), 5th Gen with Wireless Charging Case (`2030`) | left, right, case | noise cancelling, transparency (off is read, not set) | has it; not shown |
| AirPods Max (`200A`), Max USB-C (`201F`), Max 2 (`202D`), Beats Studio Pro (`2017`) | one | off, noise cancelling, transparency | no |
| AirPods 1st, 2nd, 3rd, 4th Gen, Beats Solo Buds, Studio Buds, Powerbeats Pro, Pro 2 | left, right, case | none | no |
| Beats Solo 3, Solo 4, Solo Pro, Studio 3 | one | none | no |
| Beats Flex, Beats X, Powerbeats 3, Powerbeats 4 | one | none | no |

On the second group of five, BudsLink offers off only while a listening mode setting (`09 34`) allows it
(`enableTurnOffListeningMode`, `airpodsDevice.js:147-148`). That setting is not reported, so this app cannot know,
and never sends off to them. Adaptive is read on every model with noise control and never set.

Beats 360 (`2038`) is in MagicPodsCore only and is left out: it is not recognised and falls through to the other
families.

## What confirms a write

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
| Battery status `05` for an earbud in the case. capod reads it as optimised charging; LinuxPods saw the level fall from 99% to 96% under it. The sources disagree, so the level is shown and charging is unknown | Pro 3, Pro 2 USB-C | the same |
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

- **Conversational awareness.** librepods (L138) says the device reports it once, after the request for reports,
  and not when it changes (on the phone, say). A value read at connect could then be shown as current after it
  changed (rule A1), so the reading is `Unsupported` with the reason "the earbuds report it only when they connect,
  not when it changes", as Cambridge Audio's noise control. No source shows a report on a change. It is never set.
- **Ear detection.** The sources name the earbuds primary and secondary, not left and right, so it cannot be shown
  per earbud.
- **Silence check.** None (rule H6): an idle device sends nothing.
- **Refresh.** Does nothing: every value is a report, and there is no question to ask again.
- **Device information** (name, serial numbers, firmware): it carries identifiers, and nothing here needs it.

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

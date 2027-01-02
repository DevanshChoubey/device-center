# Bose function id audit

Every function the Bose port sends, checked against a second source: the id, the operator and the bytes
after it. Written 2026-12-05, more models added 2026-12-21. The lists are in `crates/dc-protocol/src/bose/guard/lists.rs` (`SENT`,
`NEVER_SENT`, `OFF`, `NOT_READ`); that file is the authority and `bose/guard/tests.rs` checks it.

**Result.** 21 models are recognised and 17 are read. 26 functions are sent, all with a source besides BudsLink; some are off
or read-only on some models. Eight came on 2026-12-28, for what a device has when it answers for it. 15
functions or ranges are never sent, and any function or operator that is on no list is refused. No device of
ours has answered any of this: the owner has no Bose hardware.

The guard works in two steps: the function and operator lists for every frame (`frame::encode`), then the
list for the connected model (`messages::encode_request`, which the session uses for every frame). The plain
`SET` operator is never used: `SETGET` is answered with the value the device now holds, which is what confirms a
write.

## Sources

BudsLink is the first source: `boseBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were
read on 2026-12-05. Only names, values and captured frames were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| HellzYeahh/earshot `docs/bmap-from-bose-app-13.3.4.md`, `docs/bmap-tables/` | `2da98aa` | MIT | Yes: read from the vendor's app 13.3.4. That app does not support the QC35 family |
| kaledcorona/bose-rfcomm `docs/PROTOCOL.md` | `bb97860` | docs CC BY 4.0 | Yes: the author's own captures of a QC35, Sport Earbuds, QC Earbuds II and QC Ultra Headphones |
| Omega-Destroyer/PairFree `docs/bose/` | `46e760b` | GPL-3.0 | Yes: the vendor's app too |
| PairFree again, for the models: `docs/bose/PROTOCOL.md`, `data/bose/devices.json`, and the device reports `data/bose/reports/4075_1.0.6.txt` and `4082_10.12.14_usb.txt` | `0ebba78`, read 2026-12-21 | GPL-3.0 | Yes: the reports are real devices' answers |
| bosectl again: `NOTES.md`, `docs/quietcomfort-45-duran.md`, `docs/quietcomfort-headphones-prince.md`, `python/pybmap/devices/*.py` | `67386bf`, read 2026-12-21 | MIT | For ids, no (BudsLink credits it). Its bytes from its own 4024, 4039, 402F, 4062, 4068, 4075 and 4082 are observations of real devices, and count as such |
| libreqc again: `captures/` | `df25b2d`, read 2026-12-21 | MIT | As bosectl: its own 4075, on Android |
| BudsLink again: `deviceConfigs/QC2023Headphones.js` (4075) | `a7fce99`, read 2026-12-21 | GPL-3.0 | The first source for that model |
| xinutec/volume `docs/bose-read-surface.md`, `docs/bose-settings.md` | `db0bd5a`, read 2026-12-21 | none given: facts only | Yes: its own QC35 and QC45, and captures of the vendor's apps |
| mzbali/quietcontrol `docs/HARDWARE_CHECK.md` | `cc9abc7`, read 2026-12-21 | MIT | Ids no, observations yes: its own 4075, over Bluetooth LE |
| depau/bosectl-android `docs/PROTOCOL.md` | `1ece0cd`, read 2026-12-21 | GPL-3.0 | Ids no (it starts from bosectl), observations yes: its own 4062 |
| Published logs of a QC35, QC35 II, QC Ultra Earbuds and QuietComfort Headphones (4075), attached to BudsLink issues [36](https://github.com/maniacx/BudsLink/issues/36), [70](https://github.com/maniacx/BudsLink/issues/70) and [163](https://github.com/maniacx/BudsLink/issues/163) | | | Real devices' answers. BudsLink sent the requests, so they show what the devices accept, not what else they might |
| aaronsb/bosectl, Denton-L/based-connect, myNameArnav/libreqc | `d712d95`, `ef66145`, `df25b2d` | MIT, GPL-3.0, MIT | **No:** BudsLink credits all three. Used only to find contradictions |

Excerpts of the logs are committed in `crates/dc-protocol/src/bose/captures/`, limited to the functions this app
sends or reads. Each header says where it comes from and what was left out. `bose/captures.rs` reads them and
rebuilds the writes the QC35 II accepted.

## Sent

"Where" is the line in earshot's copy of the vendor's function table.

| Id | BudsLink name | Vendor's name | Where | Operators | Bytes after the header |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x0001` | `INIT` | BmapVersion | [L19](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L19) | GET | empty: captures. The QC35 family only, as upstream |
| `0x0005` | `FIRMWARE` | FirmwareVersion | [L23](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L23) | GET | empty: captures |
| `0x0103` | `VOICE_PROMPTS` | VoicePrompts | [L51](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L51) | GET, SETGET | on and language in one byte, then the battery announcement if the device reports one: captures of 23 languages (QC35 II), and the vendor's layout |
| `0x0104` | `AUTO_POWER_OFF_TIME` | StandbyTimer | [L52](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L52) | GET, SETGET | minutes, one byte: captures, all six values (QC35 II) |
| `0x0105` | `CNC` | Cnc | [L53](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L53) | GET, SETGET | step, on: bosectl's bytes from an NC 700 and the vendor's layout. The step counts down from the most cancelling. Written on two models only, see "Off" |
| `0x0106` | `ANR` | Anr | [L54](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L54) | GET, SETGET | one code, 0, 1 or 3: captures (QC35 II) |
| `0x0107` | `EQ` | RangeControl | [L55](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L55) | GET, SETGET | gain, band: bose-rfcomm's own capture (QC Ultra Headphones), and the vendor's layout |
| `0x010A` | `DUALCONNECTION` | Multipoint | [L58](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L58) | GET, SETGET | one byte, 0 or 1: the vendor's layout, and bose-rfcomm's capture |
| `0x010B` | `SIDETONE` | Sidetone | [L59](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L59) | GET, SETGET | 1, level: captures (QC35 II) |
| `0x0118` | `AUTO_PAUSE` | AutoPlayPause | [L68](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L68) | GET, SETGET | one byte, 0 or 1: the vendor's layout, and bose-rfcomm's capture |
| `0x011B` | `AUTO_ANSWER` | AutoAnswer | [L70](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L70) | GET, SETGET | one byte, 0 or 1: the vendor's layout, and bose-rfcomm's capture |
| `0x011D` | `AUTO_TRANSP` | AutoAwareMode | [L72](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L72) | GET, SETGET | one byte, 0 or 1: BudsLink, and the owner of a pair who reports that it works |
| `0x0202` | `BATTERY` | BatteryLevel | [L90](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L90) | GET | empty: captures |
| `0x0205` | `CHARGING_STATE` | ChargerDetect | [L93](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L93) | GET | empty: captures |
| `0x0209` | `INEAR_STATE` | InEar | [L97](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L97) | GET | empty: captures |
| `0x050F` | `SPATIAL_AUDIO` | SpatialAudioMode | [L178](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L178) | GET, SETGET | one byte, 0 to 2: BudsLink, and the owner of a pair who reports that it works |
| `0x0902` | `NOTIFICATION_BY_BLOCK` | ByFblock | [L221](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L221) | SETGET | 1, then the four-byte list of blocks: captures (4075), and the vendor's layout |
| `0x1F03` | `AUDIOMODE_CURRENT` | CurrentMode | [L424](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L424) | GET, START | mode, 0: capture (4075), and the vendor's layout |

| `0x0108` | not sent | Alerts | L56 of the same table | GET, SETGET | bit 0 ring, bit 1 vibrate: the vendor's app |
| `0x0109` | `BUTTONS`, not sent | Buttons | L57 | GET, SETGET | button, press, action: the vendor's app, and bosectl changed it on an NC 700, a QC35 II and a QC Ultra Headphones 2 |
| `0x010E` | not sent | CncPersistence | L62 | GET, SETGET | one byte, 0 or 1: the vendor's app, and bosectl on an NC 700 |
| `0x0110` | `INEAR_SETTINGS`, not sent | OnHeadDetection | L64 | GET, SETGET | on, then bits 0 to 2 pause, answer, let sound in: the vendor's app |
| `0x0114` | not sent | MotionInactivityAutoOff | L66 | GET, SETGET | one byte, 0 or 1: the vendor's app |
| `0x0116` | not sent | FlipToOff | L67 | GET, SETGET | the same |
| `0x0120` | not sent | AutoVolumeLevel | L74 | GET, SETGET | the same |
| `0x0122` | not sent | DisableCaptouch | L76 | GET, SETGET | one byte, 1 is touch on, against its name: the vendor's app, and earshot on its own QC Ultra Headphones 2 |

The subscription (`0x0902`) asks for blocks 0, 1, 2, 5 and 9, and 31 on models with modes. BudsLink leaves block 2
out, which carries the battery, and an owner reports that its battery level then never updates
([issue 36](https://github.com/maniacx/BudsLink/issues/36#issuecomment-5281877525)). The vendor's app asks for blocks
0, 1, 2, 4, 5, 7, 9, 13, 18 and 31. We leave out block 4: it carries the other paired devices' names and addresses.
This exact set of blocks is in no capture.

## Models

A setting is changed on a model only where two independent sources show it. Until 2026-12-25 one of them had to be from a
real device of that model. Checked for every row on 2026-12-21; what came later is under "Opened on 2026-12-25"; the two that missed it are off (sidetone and voice prompts on the QC Ultra
Earbuds).

"Read" and "changed" beyond the battery and firmware. The product ids and names are the vendor's (bose-rfcomm
`docs/BMAP.md` lines 82 to 174, and PairFree `devices.json`). "Vendor" is the layout in earshot section 3, which is the
second source of every payload. The QC35 family and the QC Ultra Earbuds are covered by the sections around this one.

| Model | Read, and by whom | Changed, and who showed it on this model |
| :--- | :--- | :--- |
| QC Ultra Headphones (4066) | bose-rfcomm `PROTOCOL.md` lines 427 to 447 and 1422 to 1445 | Equalizer, voice prompts, sidetone, multipoint, auto pause, auto answer, auto power off: the vendor's app, captured by bose-rfcomm (lines 1229 to 1322). Mode: its own four switches (lines 3089 to 3104) |
| QC Ultra Headphones 2 (4082) | PairFree's report; bosectl `NOTES.md` lines 515 to 540 | Equalizer, sidetone, multipoint, mode: bosectl, which reports that these work without authentication, and vendor. Auto pause, auto answer: earshot, tested on its own pair (`docs/supported-headsets.md` lines 32 to 40), and bosectl |
| QC Ultra Earbuds 2 (4062) | Battery, mode, level: bosectl `NOTES.md` lines 24 to 52. The rest: the layout bosectl shares with the 4082; a refusal shows as not supported | Mode: bosectl, and vendor |
| QC Earbuds II (4064) | bose-rfcomm `PROTOCOL.md` lines 222 to 299 | Nothing |
| QC Headphones (4075) | Our capture, PairFree's report | Mode: our capture. Equalizer, multipoint: libreqc `captures/`. Sidetone: mzbali/quietcontrol changed it, read it back and restored it, and vendor |
| QC45 (4039) | bosectl `docs/quietcomfort-45-duran.md` | Mode: the same report. Sidetone: xinutec/volume, with bytes and the answer (`02 02 01 03`, `03 01 03 0f`), and vendor |
| NC 700 (4024) | bosectl `NOTES.md` lines 53 to 125 | Noise cancelling level and switch, equalizer, sidetone: the same lines, with bytes, and vendor |
| QC Earbuds of 2020 (402F) | bosectl `qc_earbuds.py` | Noise cancelling level, mode: the same file and bosectl's README ("CNC 0-10 via direct SETGET", "4 fixed modes", verified on that device, firmware 2.0.7), and vendor |
| Ultra Open Earbuds (4068) | bosectl `ultra_open.py`, from an owner's report | Equalizer, mode: the same file, and vendor. bosectl issue 25 names its modes: 0 Stereo, 1 Immersion (firmware 4.0.22; one report, read through a summary of the page, not the page itself) |
| Sport Earbuds (402D) | bose-rfcomm `PROTOCOL.md` lines 291 to 301 | Nothing |
| QC Headphones 2 (4083) | Battery, firmware and the mode (audiovek, bosectl) | Mode, see "Opened on 2026-12-25" |
| Sport Open Earbuds (403A), Ultra Open Earbuds 2 (4089), Sport Open Earbuds of 2025 (4097) | Battery and firmware only: every model above answers both the same way. No source shows one of these three | Nothing |
| SoundSport (4012), SoundSport Pulse (4013), QuietControl 30 (4014), SoundSport Free (4018) | Nothing is sent. They are recognised by product id | Nothing |

- The QC Earbuds of 2020 list no standard serial port, only Bose's own service (PairFree `PROTOCOL.md` line 23, tried
  with bosectl), so they are recognised by that service alone and opened on it. No other model is.
- The QC45 is sent the init packet first, as bosectl does; its owner reports that firmware 4.0.4 answers without it.
- NC 700: a write that switches noise cancelling on or off ignores its level, and switching on recalls a stored one. The
  same bytes again then set the level (bosectl, lines 79 to 86). So switching on is one
  change of two requests, always both. The second goes out after the first was answered with "on". It is not a retry: if
  no answer comes, or an error, the change ends as not confirmed and nothing more is sent. A new level while it is off is
  refused. The switch is seen on this model only, so it is off on the QC Earbuds of 2020 (`CNC_SWITCHED`).
- The QC Ultra Headphones answer auto power off with three bytes (`05 00 00`). The vendor's app reads the first as the
  low and the third as the high byte; a reply whose high byte is not 0 is refused. Offered since 2026-12-25: never, 5, 20, 40 minutes, 1 and
  3 hours (above).
- The QC Ultra Headphones 2 and QC Ultra Earbuds 2 have eleven modes (0 to 10). `dcx` takes the limit from the
  model.

**No public source**, so not recognised: the QuietComfort Earbuds of 2024 (0023), which do not speak this protocol
(earshot), Hearphones (4015, 402B) and ProFlight (4021), and the Frames (402C, 404C, 4060, 4061). Speakers are out of
scope.

## Opened on 2026-12-25

Two separate sources for the model, the command and the values (`docs/engineering-rules.md`). "Real" is an owner who changed it on that model and saw it reported back; "app" is a reading of the maker's own app; "program" is
another program's code for that model that nobody says was tried. Two readings of the same app count as one source.
The rows are data at `bose/guard/rests_on.rs`, each of the kind "two separate sources": no published reading of Bose's app says which model has which.
Our bytes are compared in `crates/dc-protocol/src/bose/guard/tests.rs`. Nothing was tried by us.

| Model | Setting | Request | Source A | Source B |
| :--- | :--- | :--- | :--- | :--- |
| QC45 (4039) | equalizer | `01 07 02 02 value band` | xinutec/volume `f4b8631` `docs/bose-settings.md` L25-41 (real: both ends, read back) | airvzxf/audiovek `e8ec809` (AGPL-3.0) `docs/protocol.md` L564 (real) |
| QC45 | two devices at once | `01 0A 02 01`, `01` or `00` | the same, L62-73 (real: on and off, answered `07` and `06`) | earshot `docs/bmap-from-bose-app-13.3.4.md` L142 (app). The app shows its switch only with bit 2 set, and bosectl's QC45 reads `07` |
| QC Ultra Earbuds 2 (4062) | equalizer | `01 07 02 02 value band` | guilleml/BoseMenuBar `1c4dd40` (GPL-3.0) `docs/protocol.md` L140-156 (real, and a capture of the app) | depau/bosectl-android `README.md` L39, L54 (an owner; its bytes come from bosectl) |
| QC Ultra Headphones (4066) | Immersive Audio | `05 0F 02 01`, `01` still, `02` motion, `00` off | audiovek L1750-1760 (real) | narendran-kannan/quietcontrol `0030dd9` (MIT) `docs/hardware-notes.md` L178-187 (real) |
| QC Ultra Headphones | power-off times 20, 40, 180 | `01 04 02 01 minutes` | audiovek L440-452 (real) | earshot `docs/bose-models.md` L307 (app) |
| NC 700 (4024) | auto power off | the same: 0, 5, 20, 40, 60, 180 | audiovek L2160-2161 (an owner's: 20 and never) | xarmaq/airbose `1f55708` (AGPL-3.0) `README.md` L78, `Commands.kt` L104 (real; format from Gadgetbridge) |
| QC Headphones 2 (4083) | choosing Quiet, Aware or Immersion | `1F 03 05 02 slot 00` | audiovek L1860-1870 (real, 10.12.14) | aaronsb/bosectl pull request 37 (real, 8.3.0) |

- The "error 6" bosectl met on a QC45's equalizer was its own two bytes in the wrong order (`docs/quietcomfort-45-duran.md`, as it says now).
- Immersive Audio "off" was read on real ones and is in the app's list; neither log shows it being written alone. After a change
  of its own the mode reads as "no saved mode active".
- A gain out of range locks the equalizer of a QC Ultra until it is switched off and on (audiovek L567). The range is checked before anything is sent.
- **Two devices at once, off:** a 4066 and 4082 drop the second device. On a 4075 one owner's computer, the one that had asked, was cut
  off after the answer (Jaisalrathi1829/Void-Controller `ed40f91` `docs/protocol-notes.md` L983). The answer decides; a link that
  closes without one confirms nothing.
  So turning it off is a sensitive action (rule A4): the app and `dcx` name the device, the model and what is disconnected, and
  ask before anything is sent; on the 4075 with what happened there (`bose_asks_first`, `crates/dc-api/src/bose_offer.rs`).
- **Seen and left closed:** auto power off on the QC Headphones (4075). Two owners changed it, but 38 seconds after a short time was set and taken
  back one pair went away (mzbali/quietcontrol `docs/HARDWARE_CHECK.md` L244-252); its author asks not to repeat it. Equalizer and self voice on the
  4083 had one real source; open since 2026-12-28 by the app. QC45 auto power off: not shown by Bose's app, and the second source does not log a change.
- **In doubt:** that the QC Earbuds of 2020 have no serial port rests on PairFree issue 69, whose services are those of the 2024
  model. If so a real 2020 pair is not read. An owner's list of services settles it.

## What Bose's app writes, 2026-12-28

Bose's app has no list of settings by model: it asks for each and shows the row of what is answered, and writes it the same way everywhere. So for a model the app supports, the app is the
source of the command and its values (earshot `docs/bmap-from-bose-app-13.3.4.md`, L135 to L158, a published reading of 13.3.4), and a valid answer of the device says that this one has it. That an
answer counts so is the coordinator's ruling of 2026-12-28, under the owner's delegation. Nothing is offered before the answer. **Nobody is known to have tried these on the model**, and the
app and `dcx` say so.

| Setting | Models |
| :--- | :--- |
| Equalizer `0x0107` | QC Earbuds II, QC Earbuds of 2020, Sport Earbuds, QC Headphones 2 |
| Sidetone `0x010B` | QC Earbuds II, QC Ultra Earbuds (both), QC Earbuds of 2020, QC Headphones 2 |
| Auto pause `0x0118`, auto answer `0x011B` | QC Earbuds II, QC Ultra Earbuds 2 |
| Auto transparency `0x011D` | QC Earbuds II |
| Voice prompts `0x0103` | QC Earbuds II, QC Ultra Earbuds (both), QC Earbuds of 2020, Sport Earbuds, Ultra Open Earbuds. On and off only where bit 7 of the answer lets the user, as in the app |

**Left closed:** multipoint on the QC Ultra Earbuds (two forms of the byte), the prompts of the QC45 and QC Headphones (never answered) and of the QC Ultra Headphones 2 (the device says no), auto power off of
the QC Headphones (a pair went away), and choosing a mode on the QC Earbuds II, which the ruling does not name.

### What the device answers for

Twelve models (those read, less the QC35 family and three open earbuds) are asked for seven more functions and for the shortcut (`bose/own.rs`): `0x0108`, `0x010E`, `0x0110`, `0x0114`, `0x0116`, `0x0120`,
`0x0122` and `0x0109`. One that answers with an error has no row. Only the shortcut is asked of the QC35 II, where bosectl changed it.

- **Shortcut.** The answer has the button, how it is pressed, the action and two masks, highest byte first: what it can do and what it cannot do now. Only what the first has and the second has not is offered. Never offered, though a
  device may list it: 8 (switches to another device), 15, 21 and 25 to 27 (need the maker's app), 20 and 22 to 24 (no source explains them).
- **Not on the NC 700: `0x0114`.** The app calls it "off when still", an owner's notes "auto play/pause" (bosectl `NOTES.md` L112).
- **Two functions are left out:** ConversationMode (`0x010D`) and HeadGesture (`0x0127`). The app has their code and never uses it (earshot, section 8), so it does not show that a device takes them.
- LE Audio (`0x0125`) is left out: the headphones restart.

## What confirms a write

The device answers a SETGET with a STATUS that holds the value it now has, and that answer decides the write. The
vendor's app expects the same ("SET_GET replies with the same STATUS", earshot, section 3). The wait is 5 s.

| Settings | Models | Evidence that the answer is really sent |
| :--- | :--- | :--- |
| Noise control, sidetone, voice prompts, auto power off | QC35 II | Captures: answered 10 to 60 ms after each write, with no subscription |
| The same | QC35 | based-connect (`based.c`, `ef66145`) waits for that STATUS after noise control, language and auto power off. bose-rfcomm captured the noise control writes and their answers on its own QC35 (`PROTOCOL.md` lines 71 to 80), and read back the voice prompts and the auto power off time it had changed (lines 125 to 128 and 439) |
| Mode | QC Ultra Earbuds | Capture of a 4075: PROCESSING, then a RESULT with the new mode. None on these earbuds |
| Equalizer, spatial audio, auto answer, pause and transparency | QC Ultra Earbuds | bose-rfcomm, from captures of a QC Ultra Headphones: every accepted write is echoed back with a STATUS. **No capture on these earbuds, and not checked on a real device** |

The new models: bose-rfcomm (4066), bosectl (4024, 4082) and libreqc (4075) each saw the STATUS that follows a write.
For the 402F and 4068 only the working write is reported, not its answer. The 4039 answers a sidetone change
(xinutec/volume). A mode change on it is only reported.

A Noise Cancelling Headphones 700 applies a write but answers it only once it accepted the notification
subscription (bosectl `NOTES.md`, `d712d95`). We subscribe the earbuds, but with a set of blocks that is in no
capture. If they do not accept the block of a setting, its write is followed by one GET, and the answer to that
decides it (`session/bose/read_back.rs`). Every capture shows GETs answered after connecting. What the earbuds
accepted is read from their reply, a big-endian list of blocks: five bytes in the capture of a 4075, four on a QC
Ultra Headphones (bose-rfcomm). The reply of the QC Ultra Earbuds is in no capture; a list of another length counts
as not accepted.

`session/bose/tests/confirm.rs` covers a device that only acknowledges, one that resends an old report, one that
answers late, one that sends reports nobody asked for, and one that is not subscribed. An old report that arrives
before the answer ends the write as not confirmed, because a refusal looks the same; the answer behind it then
corrects the value shown.

## Off

| What | Models | Why |
| :--- | :--- | :--- |
| Changing the noise cancelling level (`0x0105`); it is still shown | Every model with modes but the QC Earbuds of 2020 | On the QC Ultra Earbuds their owner reports that it changes nothing in any mode (issue 36, same comment). The 4039, 4075 and 4082 refuse it without authentication (bosectl, libreqc). The mode sets it |
| Multipoint (`0x010A`) | QC35, QC35 II | A QC35 refuses the request with error 4 (bose-rfcomm, its own capture). bosectl lists it as not supported on the QC35 and QC35 II |
| Multipoint (`0x010A`) | QC Earbuds II, Sport Earbuds | They answer `00`: the bit for "supported" is clear (bose-rfcomm lines 238 and 299), so "off" would be wrong |
| Changing multipoint; it is still shown | NC 700 | It reports `03`: the bit for "can be turned off" is clear (bosectl) |
| Changing voice prompts; they are still shown | QC Ultra Headphones 2 | It reports `41`: the bit for "the user may switch them" is clear (PairFree's report, bosectl) |
| Changing multipoint; it is still shown | QC Ultra Earbuds, both generations | No source shows a form of the write that the first generation accepts, and the sources disagree on the second (see "Not settled") |
| Changing voice prompts; they are still shown | QC45, QC Headphones | The change is applied and never answered, so it cannot be confirmed (xinutec/volume, mzbali/quietcontrol). On the QC45 the first one also cleared bit 6 for good |
| Changing auto power off; it is still shown | QC Headphones | See "Opened on 2026-12-25": one pair went away after it |
| Switching noise cancelling on or off | QC Earbuds of 2020 | In no source; bosectl only sends a level with "on" |
| Choosing the mode; it is still shown | QC Earbuds II | No source shows it on that model |
| Charging (`0x0205`) | QC35, QC35 II | Both refuse it with error 4 (captures) |
| Charging (`0x0205`) | every earbuds model | BudsLink shows it as the case charging. It follows both earbuds being in the case, and did not change when a charger was connected (bosectl, QC Ultra Earbuds 2nd Gen; bose-rfcomm, Sport Earbuds) |
| In-ear (`0x0209`) | Sport Earbuds | It follows the right earbud being in the case, not in the ear (bose-rfcomm, thirteen labelled moves) |
| In-ear (`0x0209`) | QC Earbuds II, QC Ultra Earbuds (2nd Gen), QC Earbuds of 2020 and the four open earbuds | In no source for them |
| The subscription (`0x0902`) | QC35, QC35 II | The QC35's list is two bytes, not four (bose-rfcomm, its own capture). A captured QC35 II reports its changes without it |

## Never sent

| Id | Name | What it does |
| :--- | :--- | :--- |
| `0x0007` | SerialNumber | reads the serial number |
| `0x0102` | ProductName | renames the device |
| `0x0300` to `0x03FF` | FirmwareUpdate | updates or resets the firmware |
| `0x0400` to `0x04FF` | DeviceManagement | connects, disconnects or forgets the paired devices, starts pairing, and reads their addresses |
| `0x0700` to `0x07FF` | Control | turns it off, plays a sound to find it, factory resets it, or puts it in shipping mode |
| `0x0800` to `0x08FF` | Debug | vendor debugging |
| `0x0901` | Notification Reset | drops what other apps subscribed to |
| `0x0C00` to `0x0CFF` | HearingAssistance | hearing aid settings, a safety feature |
| `0x0D00` to `0x0DFF` | DataCollection | reads or deletes usage records and crash logs |
| `0x0E00` to `0x0EFF` | HeartRate | heart rate and workout data |
| `0x1100` to `0x11FF` | Wifi | Wi-Fi networks and their passwords |
| `0x1200` to `0x12FF` | Authentication | keys and activation |
| `0x1400` to `0x14FF` | Cloud | activation and cloud updates |
| `0x1600` to `0x1BFF` | Print and other diagnostics | vendor diagnostics |
| `0x1F05` to `0x1F0A` | AudioModes Persistence to SettingsConfig | changes, reorders or resets the saved modes |

The names are the vendor's, from the same table, except for `0x1700` to `0x1BFF`, which it does not name.

## Making and changing own modes (`1F06`, `1F08`, `1F09`), looked at again 2027-01-01

Not built: `1F05` to `1F0A` are on the never-sent list, and only the owner takes an id off it. The sources do not disagree on the command:

- Bose's app 13.3.4, as read by PairFree `docs/bose/PROTOCOL.md` section 7 (67877f47): `31.6 SETGET` is `[index, prompt (2), name (32, at most 31 bytes), level, auto level, (spatial, wind), (ANC)]`, the optional fields as that mode's last status carried them, so 37, 39 or 40 bytes; `31.9 START [index]` clears a user mode; `31.8 SETGET` sets the favourites.
- A recording by bosectl (as PairFree cites it): the 39-byte write worked on a QC45 (`4075`) and a 40-byte one was refused.

**Risk to put to the owner:** a wrong write overwrites or clears a mode the person made, and it stays. Building it would keep every mode's last status on disk first, as the OPPO curve is kept. Choosing or forgetting paired devices is not part of it.

## Found in the captures

- A QC35 II answers each noise control write twice, 50 to 80 ms apart. The second answer could end the next write
  as not confirmed, so one exact repeat is ignored (`session/bose/echo.rs`).
- A mode switch is answered by `PROCESSING` and then the result. `PROCESSING` is not an answer.
- The QC Ultra Earbuds report a battery record with id 4 and none with id 3 (the case). bosectl reads id 4 as both
  earbuds together. It is not shown, and the case says "not reported".
- They refuse the in-ear request with error 4, so in-ear shows as not supported.
- The vendor's layout of in-ear is bit 0 left, bit 1 right. On the Sport Earbuds, the only model where a source moved the
  earbuds, the left bit never changed (bose-rfcomm lines 697 to 721). So a clear left bit shows as "not reported", never as
  "not in the ear".
- A QuietComfort Headphones does not push an equalizer changed in the vendor's app (BudsLink issue 163). Its equalizer is
  shown with the time it was read, never as live, and is read again with the request sent after 60 s of silence, or by a
  refresh.

From notes other projects' authors made on their own devices (read 2026-12-21), not from frames kept here:

- The current mode `0x1F03` reads `ff` when no saved mode is active. Seen on the QuietComfort Ultra Earbuds (2nd
  Gen) with the buds in the case (depau/bosectl-android `1ece0cd`, `docs/PROTOCOL.md`), and on the QuietComfort
  Ultra Headphones after a spatial audio write (narendran-kannan/quietcontrol `0030dd9`, `docs/hardware-notes.md`).
  `dcx` says "no saved mode active".
- A battery level of `ff` is an absent part (depau/bosectl-android, `docs/PROTOCOL.md` section 2; bosectl `NOTES.md` lines 48
  to 50 treats it so for the combined record). No frame is shown. It is "not reported".

## Which devices are taken as Bose

The service id `00000000-deca-fade-deca-deafdecacaff` is not Bose's alone. A Sony WF-1000XM5, a Jabra Elite 8 Active
Gen 2 and a Skullcandy Crusher Evo list it too (PairFree `docs/skullcandy/PROTOCOL.md` L656, `0ebba78`, read 2026-12-21).
So a device is Bose only with that id, the serial port, and a modalias with Bose's vendor id `009E` and a product id of
the seven models (`match_bose`). Without a modalias it is listed as not recognised, no link is opened and nothing is
sent; the match is made again when the system reports one. With another vendor's modalias it is not Bose, and the other
brands are tried. Checked on 2026-12-21 (`manager/bose_tests.rs`,
`another_makers_device_with_the_same_service_is_sent_nothing`).

One gap, on the safe side: a device of another maker with this id and a serial port, whose modalias the system never
reports, stays not recognised even when another service of it names its brand. No report of such a device is known.

## Not settled

- No capture shows a write on the QC Ultra Earbuds. Their owner reports that modes, spatial audio, equalizer presets,
  auto answer, auto pause and auto transparency work with the same bytes from BudsLink.
- No log asks a QC35 II for multipoint. That it has none rests on the QC35's refusal and bosectl's table.
- The vendor's app does not support the QC35 family, so those ids rest on the captures.
- Some models accept a connection on several serial channels and answer on one (`docs/devices.md`, the hardware
  checklist). A silent channel reads as "no reply".
- BudsLink has since changed how it edits modes (`95b88ee`, `25f9013`). That is not ported.
- What each new model still lacks is a capture of the change: any owner's log settles a row of "Off".
- Whether the serial port of the QC Earbuds of 2020 opens by Bose's service on every system. On an NC 700 that
  service leads to a channel that ignores requests (bosectl, line 57), which is why every other model uses the standard one.
- The multipoint byte. The vendor's app sends a bare `00` or `01`, and a 4066, 4075, 4082 and QC45 accept that. On one QC
  Ultra Earbuds (2nd Gen) it did nothing, and the write had to keep bits 1 and 2 (`06`, `07`; depau/bosectl-android,
  `docs/PROTOCOL.md` section 4). Neither form is shown on the first generation, so both generations are only read.
- On macOS one author did not find the `deca-fade` service among the records the system keeps for a QuietComfort Ultra
  Headphones (2nd Gen) (NightMachinery/bosectl `f6d9966`, `docs/protocol.org`). We need it to recognise a Bose, so
  such a device may not be recognised there. That is one source, so recognition is not loosened.
- QC35 and QC35 II: which of the two noise cancelling strengths (`ANR`) is the stronger. We name 1 High and 3 Low, as
  every published table does; those may share one origin. ncr/omarchy-headphones `a342576` (`PROTOCOL.md`,
  `docs/captures/bose-qc35.txt` section D) says the reverse: the owner of one QC35 heard 3 as the quietest, in two rounds
  with the values not named. No such report for the QC35 II. Not changed: it needs an owner of each to compare the two.

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **Sport Open, Sport Open (2025), Ultra Open Earbuds (2nd Gen):** HellzYeahh/earshot `2da98aa` (`docs/bose-models.md` L26-L41, L206) lists them in the app's product table. Whether that opens the asked-for settings under the ruling of 2026-12-28 is for the coordinator. Not changed.
- **QuietControl 30:** one source for the noise level (Denton-L/based-connect `ef66145`). SoundSport, Pulse, Free: nothing.

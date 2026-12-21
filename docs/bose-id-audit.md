# Bose function id audit

Every function the Bose port sends, checked against a second source: the id, the operator and the bytes
after it. Written 2026-12-05. The lists are in `crates/dc-protocol/src/bose/guard/lists.rs` (`SENT`,
`NEVER_SENT`, `OFF`); that file is the authority and `bose/guard/tests.rs` checks it.

**Result.** 18 functions are sent, all with a second source. Four are off or read-only on some models. 15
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
| `0x0105` | `CNC` | Cnc | [L53](https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-tables/functions-bose-app-13.3.4.json#L53) | GET | empty. Not written, see "Off" |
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

The subscription (`0x0902`) asks for blocks 0, 1, 2, 5 and 9, and 31 on models with modes. BudsLink leaves block 2
out, which carries the battery, and an owner reports that its battery level then never updates
([issue 36](https://github.com/maniacx/BudsLink/issues/36#issuecomment-5281877525)). The vendor's app asks for blocks
0, 1, 2, 4, 5, 7, 9, 13, 18 and 31. We leave out block 4: it carries the other paired devices' names and addresses.
This exact set of blocks is in no capture.

## What confirms a write

The device answers a SETGET with a STATUS that holds the value it now has, and that answer decides the write. The
vendor's app expects the same ("SET_GET replies with the same STATUS", earshot, section 3). The wait is 5 s.

| Settings | Models | Evidence that the answer is really sent |
| :--- | :--- | :--- |
| Noise control, sidetone, voice prompts, auto power off | QC35 II | Captures: answered 10 to 60 ms after each write, with no subscription |
| The same | QC35 | based-connect (`based.c`, `ef66145`) waits for that STATUS after noise control, language and auto power off. No capture of a write |
| Mode | QC Ultra Earbuds | Capture of a 4075: PROCESSING, then a RESULT with the new mode. None on these earbuds |
| Equalizer, spatial audio, sidetone, voice prompts, multipoint, auto answer, pause and transparency | QC Ultra Earbuds | bose-rfcomm, from captures of a QC Ultra Headphones: every accepted write is echoed back with a STATUS. **No capture on these earbuds, and not checked on a real device** |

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
| Changing the noise cancelling level (`0x0105`); it is still shown | QC Ultra Earbuds | Their owner reports that it changes nothing in any mode (issue 36, same comment). bosectl notes that newer models refuse it without authentication |
| Multipoint (`0x010A`) | QC35, QC35 II | A QC35 refuses the request with error 4 (bose-rfcomm, its own capture). bosectl lists it as not supported on the QC35 and QC35 II |
| Charging (`0x0205`) | QC35, QC35 II | Both refuse it with error 4 (captures) |
| Charging (`0x0205`) | the three earbuds | BudsLink shows it as the case charging. It follows both earbuds being in the case, and did not change when a charger was connected (bosectl, QC Ultra Earbuds 2nd Gen) |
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

## Found in the captures

- A QC35 II answers each noise control write twice, 50 to 80 ms apart. The second answer could end the next write
  as not confirmed, so one exact repeat is ignored (`session/bose/echo.rs`).
- A mode switch is answered by `PROCESSING` and then the result. `PROCESSING` is not an answer.
- The QC Ultra Earbuds report a battery record with id 4 and none with id 3 (the case). bosectl reads id 4 as both
  earbuds together. It is not shown, and the case says "not reported".
- They refuse the in-ear request with error 4, so in-ear shows as not supported.

From notes other projects' authors made on their own devices (read 2026-12-21), not from frames kept here:

- The current mode `0x1F03` reads `ff` when no saved mode is active. Seen on the QuietComfort Ultra Earbuds (2nd
  Gen) with the buds in the case (depau/bosectl-android `1ece0cd`, `docs/PROTOCOL.md`), and on the QuietComfort
  Ultra Headphones after a spatial audio write (narendran-kannan/quietcontrol `0030dd9`, `docs/hardware-notes.md`).
  `dcx` says "no saved mode active".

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
- BudsLink has since added the QuietComfort Headphones (4075) and changed how it edits modes (`95b88ee`, `25f9013`).
  Neither is ported.
- A battery level of `ff` is said to mean an absent part (depau/bosectl-android, `docs/PROTOCOL.md`), without a
  frame. It shows as an invalid value, not as a percentage.
- A multipoint write of a bare `00` or `01` did nothing on one QuietComfort Ultra Earbuds (2nd Gen): the value had to
  keep bits 1 and 2 (`06`, `07`; same file). Ours sends the bare value, only on the QC Ultra Earbuds, where no capture
  shows it. If they ignore it too, the write ends as not confirmed.
- On macOS one author did not find the `deca-fade` service among the records the system keeps for a QuietComfort Ultra
  Headphones (2nd Gen) (NightMachinery/bosectl `f6d9966`, `docs/protocol.org`). We need it to recognise a Bose, so
  such a device may not be recognised there.

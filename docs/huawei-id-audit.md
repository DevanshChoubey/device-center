# Huawei and Honor frame audit

Every frame the Huawei and Honor module sends or reads, with its sources. Written 2026-12-21. The lists are in
`crates/dc-protocol/src/huawei/guard.rs` (`SENT_HUAWEI`, `SENT_HONOR`, `NEVER_SENT`) and the models in `huawei/models.rs`; those
files are the authority and their tests check them.

**Result.** Of 45 models (32 Huawei, 13 Honor), 28 change settings, 8 show the batteries and the firmware version, and 9 are
known by name only and are sent nothing. Honor earbuds have their own list of commands and one setting, the noise control mode.
The owner has none of these devices, and nothing here has been tried on a real device by us.

BudsLink does not have these brands. As the owner agreed (rule G6), only facts are taken from the projects below: numbers,
layouts, values and published frames. No code is copied.

## Sources

| Source | Commit | Licence | What it gives | Independent |
| :--- | :--- | :--- | :--- | :--- |
| melianmiko/OpenFreebuds | `d2b4905` | GPL-3.0 | The oldest driver; captures of the 7i, SE 4 ANC and FreeClip 2 in its tests | Its FreeBuds 7 driver is taken from HuaweiPods, so it is no second source there |
| Nshpiter/HuaweiPods | `bb3ffac` | GPL-3.0-or-later | Captures of Huawei's app and of real earbuds, as tests; the FreeBuds 7 was checked on the device | Yes |
| librebuds/librebuds | `c7b0833` | GPL-3.0-or-later | Own captures of the FreeBuds 5, 6 and Pro 3 (`test-vectors/round2`) and a table of what was verified on which model | Yes |
| Omega-Destroyer/PairFree | `0ebba78` | GPL-3.0 | Numbers and per-model features read from Huawei's own app (`docs/huawei/PROTOCOL.md`, `data/huawei/devices.json`) | Yes; not hardware |
| hrbtnog/freebuds-client | `c687739` | MIT | FreeBuds Pro 5: changes with read-back (`docs/PROTOCOL.md` L113-120, L499-500) | Yes |
| IAL32/freebuddies | `f5bbdef` | LGPL-3.0 | FreeBuds Pro 4: own log of Huawei's app (`app/README.md` L321, L503-519, L561, L664) | Yes |
| TheLastGimbus/FreeBuddy | `9f6d206` | Apache-2.0 | FreeBuds 4i: hardware and app logs (`lib/headphones/huawei/PROTOCOL.md`) | Yes |
| silverpoetry/HyperEars | `4b5ab1a` | GPL-3.0 | FreeBuds 5i, where changing the level failed; X5s Pro frames of Honor's app (`docs/honor-x5s-protocol.md` L19-23) | Yes |
| MrFrederic/MFBuds | `e5aaee3` | Apache-2.0 | Honor X5 Pro: a probe of the real earbuds and changes with read-back | Yes |
| shui-tiao/my-x5s-pro | `085240f` | GPL-3.0 | Honor X5s Pro: changes with read-back (`README.md` L69, L121-138, L157-159) | Yes |
| UgurErdgn/EarLink | `d5102c2` | MIT | HONOR Earbuds 4: battery and firmware requests | Yes |
| Gadgetbridge | `a0948ee` | AGPL-3.0 | FreeBuds 5i, in a copy two years old (2024-12-22) | No: it names OpenFreebuds |
| p4radigma/kalm `394e3e9`, erentomurcuk/huawei-buds-control-decky `e135adc` | | | Nothing new | No: from OpenFreebuds |
| Nezerkill/honor-earbuds `470d310`, TeskiOke/HonorEarbuds `5339563` | | (the second has no licence) | The Earbuds X5 has another, one-byte layout, so it is known by name only | Yes |

OpenFreebuds' issues could not be read from here, only its repository.

### Read on 2026-12-25

Since that day a change may be offered where Huawei's own app says that this model has it, and with which command and values; where
nothing official exists, two separate sources are needed. The same holds for reading a model known by name only. Evidence from a real
device beats both. What each entry rests on is data, with the app and the place in it or both sources and their lines, in
`huawei/evidence.rs`; a test fails an entry with neither. "Official" below means PairFree's reading of Huawei's app, which names the
app, its version and the file and key (`tools/import_huawei_app.py`) or the class (`docs/huawei/PROTOCOL.md` L316-L326). We did not
open the app ourselves.

| Source | Commit | Kind |
| :--- | :--- | :--- |
| OpenFreebuds, `docs/devices/*.md` | `eeac9cd` | A page per model that ticks what was tried on a real one and marks the rest untested. Only ticks count |
| PairFree, `data/huawei/devices.json`, `docs/huawei/` | `629c134` | Huawei's own apps, read: Audio Connect 2.0.7 and AI Life. `tools/import_huawei_app.py` shows which features come from the app's files. The script keeps the older list of presets when the app's file has none, so a list counts as the app's only where the import (`b5688f87`) made or changed it: the FreeBuds Neo here. The lists of the Pro 3, FreeArc, 5i, SE 2 and FreeBuds 4 were there before, from other projects. What each number means is the app's own (`EqMode`) |
| HuaweiPods | `bb3ffac` | Captures of Huawei's app with a real FreeArc and FreeBuds 5i. No source for the presets of the FreeBuds 4, see "Left out": for the FreeBuds 4 it reads the configuration of product ZA09 in Huawei's app (`HuaweiEqualizerCodec.kt` L104, `FreeBuds4CompatibilityTest.kt`), and says that no pair was tried |
| LibreBuds, `test-vectors/round2/equalizer.jsonl` L3 | `c7b0833` | A reply captured from a real FreeBuds Pro 3: the earbuds themselves list 2, 3, 5 and 9, so these numbers are from the device, not from an app or another project. The longer list of names in its profile is Huawei's app's and is not used |
| ncr/omarchy-headphones, `docs/captures/huawei-freebuds-se-3.txt` | `beb14a2` | Questions and replies captured from a real FreeBuds SE 3 |

## Link

RFCOMM on the serial port service. Any maker may use that service, so the whole Bluetooth name must be in the model table too,
and every other brand is asked first. The user can change the name, so no setting is read or changed until the earbuds report a
model number of the same model (`BTFT0013-000141` ends in the FreeBuds 5's `000141`). Another number makes every setting
unsupported.

A frame is `5A`, a two-byte length, `00`, the group and command, fields (tag, length, value) and a CRC-16/XMODEM of all before it.

## Frames sent

| Command | What | Payload | Huawei | Honor |
| :--- | :--- | :--- | :--- | :--- |
| `01 07` | Model number and firmware | Tags `00` to `1F`, empty; tag `07` alone for a model without a known number | freebuds-client 4.1; PairFree L113 | MFBuds, probe of 2026-11-02; EarLink `HonorInfo.java` L26 |
| `01 08` | Batteries | Tags 1, 2, 3, empty | HuaweiPods `HuaweiAncPacketsTest.kt` L187; PairFree L114 | MFBuds `docs/protocol.md` L36; EarLink L17 |
| `2B 2A` | Noise control | Tag 1, empty | HuaweiPods L276; PairFree L145 | MFBuds L37; my-x5s-pro L69 |
| `2B 04` | Change noise control | Tag 1: mode, second byte | HuaweiPods L24; PairFree L145 | HyperEars L21-23; my-x5s-pro L157-159 |
| `2B 11` | Wearing detection | Tag 1, empty | HuaweiPods `HuaweiWearDetectionControllerTest.kt` L25; PairFree L159 | MFBuds L47; PairFree L401 |
| `2B 10` | Change wearing detection | Tag 1: 0 or 1 | The same test, L30; PairFree L159 | Never |
| `2B 6C` | Low latency | Tag 2, empty; to change it tag 1: 0 or 1 | HuaweiPods `HuaweiLowLatencyControllerTest.kt` L25-29; PairFree L159 | Never: on the X5s Pro it changes dual connection |
| `2B 4A` | Equalizer | Tag 2, empty | LibreBuds `equalizer.jsonl`; PairFree L151 | Never |
| `2B 49` | Change the preset | Tag 1: the preset's number on that model | HuaweiPods `HuaweiEqualizerCodecTest.kt` L58; PairFree L151 | Never |

The second byte of a noise control change depends on the model: `00` for off everywhere; `FF` (the level used last) or a level
(3 dynamic, 1 cozy, 0 general, 2 ultra) for noise cancelling; `FF` or `02` for awareness. Honor earbuds are told the level byte
they last reported, up to 3, as Honor's app does. The report has the two bytes the other way round: level, mode.

The info reply also carries serial numbers and an address. They are not kept, not logged, and masked in recordings.

## Models

| Models | Evidence | Changes |
| :--- | :--- | :--- |
| FreeBuds 5, 6 | Frames: LibreBuds, HuaweiPods; features: PairFree | Noise cancelling and off, three levels, equalizer, wearing detection, low latency |
| FreeBuds 6i, 7i | Frames: HuaweiPods (6i), OpenFreebuds (7i); features: PairFree | Three modes, four levels, equalizer, wearing detection, low latency |
| FreeBuds 7 | HuaweiPods, checked on the device; features: PairFree | Three modes, three levels, equalizer, wearing detection, low latency |
| FreeBuds Pro 5 | freebuds-client, HuaweiPods, LibreBuds | As the 6i |
| FreeBuds Pro 2 | HuaweiPods, from a user's capture; LibreBuds; PairFree | As the 6i |
| FreeBuds Pro 4 | freebuddies, HuaweiPods | As the 6i without low latency |
| FreeBuds Pro 3 | LibreBuds, HuaweiPods. Equalizer: LibreBuds' captured reply, Huawei's app | Three modes, equalizer (default 5, bass 2, treble 3, voice 9), wearing detection, low latency |
| FreeBuds 5i | HyperEars, HuaweiPods. Equalizer: OpenFreebuds (ticked), HuaweiPods (captures) | Three modes, equalizer (1, 2, 3, 9), wearing detection, low latency |
| FreeLace Pro 2 | OpenFreebuds (ticked), Huawei's app | Three modes, four levels, low latency. One battery |
| FreeClip | OpenFreebuds (ticked), Huawei's app | Wearing detection, low latency |
| FreeBuds 4 | Official, ZA09. Not tried | Noise cancelling and off, two levels, wearing detection |
| FreeBuds Pro 2+ | Official, ZAA6. Not tried | Three modes, four levels, wearing detection, low latency |
| FreeBuds SE 5 MAX | Official, 2SFW. Not tried | Three modes, four levels, low latency |
| FreeBuds Neo | Official, ZAB4. Not tried | Three modes, four levels, equalizer (default 5, bass 2, treble 3, voice 9; its 25 for shooter games has no name in this app), wearing detection, low latency |
| FreeBuds Lipstick | Official, ZAA0. Not tried | Noise cancelling and off, two levels, wearing detection |
| FreeBuds Lipstick 2 | Official, ZAAJ. Not tried | Noise cancelling and off, three levels, wearing detection, low latency |
| FreeBuds SE | OpenFreebuds (batteries); official, ZAA1. Wearing detection not tried | Wearing detection |
| FreeBuds SE 3 | omarchy-headphones (capture of the batteries); official, ZAAO. Low latency not tried | Low latency |
| FreeBuds SE 2 | OpenFreebuds (ticked), Huawei's app. Wearing detection: official alone, ZAAF, not tried | Wearing detection, low latency |
| FreeArc | HuaweiPods (captures), Huawei's app. Low latency: official alone, ZAAP, not tried | Equalizer (default 1, sport 10, bass 2, treble 3, voice 9), low latency. Huawei's app calls 10 "Lively" |
| FreeBuds 4E | HuaweiPods; features: PairFree | Noise cancelling and off, two levels, three presets, wearing detection |
| FreeBuds SE 4 ANC | OpenFreebuds, HuaweiPods | Three modes, three levels, equalizer, low latency |
| FreeClip 2 | OpenFreebuds, HuaweiPods | Equalizer, wearing detection, low latency |
| FreeBuds 4i | FreeBuddy (described, no frame published for each setting); PairFree | Three modes, wearing detection |
| HONOR CHOICE Earbuds X5 Pro, X5s Pro | MFBuds; HyperEars, my-x5s-pro. One model number | Three modes |
| FreeBuds Pro, Studio, FreeLace Pro, HONOR Earbuds 4 | A project was used on them | None: batteries and firmware only |
| FreeBuds 3 | OpenFreebuds (ticked), Huawei's app | None: batteries and firmware only |
| FreeBuds 3i, HONOR FlyPods 3, Magic Earbuds | Official, AI Life: products ZA02, ZB02 and ZB04. Not tried. Asked for the batteries as that app does, by tag 1 alone | None: batteries and firmware only |
| FreeLace; HONOR CHOICE Earbuds X5, HONOR Earbuds 2, 2 SE, 2 Lite, 3 Pro, S2, X10 Pro, X9 | A name | Nothing is sent |

## What confirms a change

A report of the value asked for, within 5 s. Noise control is reported on its own; the rest is asked for once after the earbuds
answer. The answer (`7F 04 00 01 86 A0`) proves nothing: the X5 Pro sends it for a wearing detection change it does not make
(MFBuds `docs/protocol.md` L47), and FreeBuddy says the same of the 4i.

Batteries, noise control and which earbud is worn are pushed, so they are live. The rest is read when connecting and on a
refresh. Which earbud is worn is never asked for, so it is not reported until it changes. A battery at 0 is a part that is not
there. Charging is shown only for Huawei: on Honor the third battery field does not mean charging (my-x5s-pro).

## Never sent

`NEVER_SENT`: factory reset (`01 0D`), connection check (`01 13`), the clock (`01 05`), Honor's setting by number (`01 39`), the
firmware update (`09`) and log (`0A`) services, the ear tip test (`2B 26`, plays a sound), dual connection (`2B 2E`), the
preferred device (`2B 32`), unpairing another device (`2B 33`, `2B 34`), ringing an earbud (`2B 5D`, Honor `2B 73`), pairing
(`2B 90`) and sound quality (`2B A2`).

## Left out

- **Presets of the FreeBuds 4**: two readings of Huawei's app disagree. HuaweiPods has 1, 2 and 3 for product ZA09, PairFree
  (`devices.json`, `presets`) has fifteen. One capture of the earbuds' own list decides it.
- **Levels of the FreeBuds Pro 3 and of Honor earbuds**: the sources give the numbers different meanings. For the Pro 3's presets
  OpenFreebuds has other numbers (5, 1, 2, 9) in a list it marks as maybe working; the reply captured from a real pair offers 2, 3, 5
  and 9, so its list is wrong and not a source.
- **Noise control of the FreeLace Pro**: OpenFreebuds changes it with `FF` after the mode. Huawei's app has the mode and a level there
  and no `FF`, so that byte has one source. **Of the FreeBuds 3**: Huawei's old app has a question for it (`2B 05`),
  but HuaweiPods, which changes it on this model, has no way to read it back, so no change could be confirmed.
- **Noise control and equalizer of the FreeBuds Pro and Studio**: the old app has them, but PairFree does not say in which of the two
  layouts, and OpenFreebuds marks its own as untested. Wearing detection there is a setting of a Huawei phone, not of the earbuds.
- **Equalizer of the FreeBuds SE 2, FreeClip and FreeLace Pro 2**: OpenFreebuds alone. The reading of Huawei's app gives no list for
  them that can be followed: none for two, and for the SE 2 the one it had before. On the SE 2 and the FreeLace Pro 2 a person can try it (`docs/try-it.md`).
- **Presets the earbuds do not list**: only those a pair lists itself are offered. On the models of `huawei/evidence.rs` a pair that
  lists none gets no choice, since nothing shows then what it takes.
- **FreeLace**: in Huawei's catalogue only, without a file in either app. **HONOR Earbuds 3 Pro**: one recording (PairFree issue 443)
  and nothing official.
- **HONOR Earbuds 2 Lite**: OpenFreebuds has it from the owner of a 2 SE, a sister model. PairFree adds the battery to it by itself.
- **A value the app cannot set** (a curve of the user's own, for example): on the models opened this way no other preset or level is set
  while it is in use, because it could not be put back.
- **Level of the FreeBuds 5i**: HyperEars tried it on the earbuds and it failed (L102-111).
- **Low latency of the FreeBuds Pro 4**: freebuddies' log shows `2B 6C` changing head control there; others call it low latency.
- **Wearing detection on Honor**: read, never changed (above).
- **Find my earbuds**: Huawei and Honor use different commands, and no source shows a stop confirmed on the earbuds. It would also
  need the confirmation dialog.
- **Dual connection, sound quality, gestures, the user's own presets**: not read. The first two can drop the link.
- **Glasses** (Eyewear, W Buds): not earbuds this app lists.

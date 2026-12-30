# vivo and iQOO message audit

Every message the vivo port sends or reads, and which public project saw it on which real earbuds. Written 2026-12-21. The
lists are in `crates/dc-protocol/src/vivo/guard.rs` (`SENT`, `WRITES`, `NEVER_SENT`) and `vivo/models.rs`; those files are the
authority and their tests check them. This page links the two sources of every command and every change by file and line there.

**Result.** 43 models are known by name, and all of them are read. Five were tried on real earbuds by a public project. The other
38 are offered what the maker's own list gives them, in the message version their greeting names ("The models of the maker's
list" below). BudsLink has no vivo module. Nobody has tested device-center on vivo earbuds.

## Sources

All were read on 2026-12-21. Only names, numbers, layouts and single frames were taken, as facts. No code was copied or run.

| Source | Commit | Licence | Real earbuds it was tried on |
| :--- | :--- | :--- | :--- |
| Zhaoyi-ya/TWS-Pods-PC, `vivo/PROTOCOL.md` | `3350f42` | GPL-3.0 | TWS 3e, firmware 2.5.9, with a Bluetooth log |
| ex1side/vivo-tws, `docs/superpowers/specs/2026-12-07-vivo-tws-design.md` | `1394938` | MIT | TWS 4, firmware 2.60.1; every change read back |
| p4radigma/kalm, `src/protocol.hpp`, `tests/test_kalm.cpp` | `394e3e9` | GPL-3.0-or-later | TWS 5 Hi-Fi, firmware 2.10.55 |
| FxRayHughes/vivopods-mac, `README.md` | `be25133` | GPL-3.0 | TWS 5, firmware 2.11.1, over GATT |
| silverpoetry/HyperEars, `docs/vivo-tws-air3-pro-protocol.md` | `4b5ab1a` | GPL-3.0 | TWS Air3 Pro, captured frames; firmware not recorded |
| hdzw1155/vivo-tws-watch-control, `docs/AI_CONTEXT.md` | `28445b7` | MIT | TWS Air3 Pro, the author's own |
| moculll/ScrewVivoTWS, `VivoController/VivoController.h` | `81beeef` | none (numbers only) | TWS 3e; published 2025-06-02, before the others |
| Star-ZER0/Pods-Protocol-Reverse-Engineering, `handmade/vivo-Protocol.txt` | `7c5c566` | CC-BY-SA-4.0 | Frames of the version 4 kind; the model is not named |
| Zhaoyi-ya/OppoPodsManager, `Control/Brands/Vivo/VivoConstants.cs` | `96eddba` | GPL-3.0-or-later | None; notes of a capture of vivo's app |
| HXHGTS/vivo-buds-web, `README.md` | `f0474bc` | MIT | TWS 5 Hi-Fi, some observations |
| TIANLI0/EncoDeck, `VivoCatalog.g.cs` | `50f492e` | GPL-3.0 | None; the maker's list of names and model codes |

**Independence.** Several of these projects credit HyperEars or TWS-Pods-PC for the numbers, and TWS-Pods-PC and
OppoPodsManager have one author. So agreement between two texts alone proves little. What is counted is separate runs on separate
hardware: each change has one project that saw it work on that model, and a second that reached the number and payload on
other earbuds or from its own capture. ScrewVivoTWS is older than all of them and stands on its own. A model code or a name
from EncoDeck enables nothing.

### Read on 2026-12-25

Since that day one official source is enough for a change: the maker's own app or its data, in a public reading that names the
place. Where nothing official says it, two separate sources must agree. A run on a real pair beats both. The maker's table counts
once, however many projects copy it. Each entry of `WRITES` says which kind it rests on, and a test refuses one with neither.

| Source | Commit | Licence | What kind of source |
| :--- | :--- | :--- | :--- |
| AIXINJUELUOAI/NativeComplements, pull request 31, `VivoEarbuds.java` | `bfd9958` | Apache-2.0 | A real TWS 5, firmware 2.10.5, over RFCOMM: 12 switches through every level and kind, each read back |
| hdzw1155/WearEars, `README.md` L106, `VivoGaiaClient.java` L60-L64, L403-L409 | `10857e8` | MIT | A real TWS Air3 Pro: its acknowledgement of low latency was measured, and the equalizer values `00 01 02 03 05` ran on it (`VivoGaiaClient.java` L46). The same author as vivo-tws-watch-control, so the two count once |
| Kyocius/CurryPods, `Assets/Vivo/Data/DeviceModels.json` | `0eaa22f` | GPL-3.0-or-later | The maker's table (`tws_config`), no earbuds. EncoDeck, OppoPodsManager, HXHGTS, NobleS205 and kalm's list hold the same one |
| flexd1/HyperVivoPods, `VivoProtocol.kt` L78-L100, L304-L308 | `7333ff2` | GPL-3.0 | The maker's app, read, with the places: `EarbudSettingsFetcher` maps `set_low_latency_gaming` to 337 (`0151`) and `set_wear_monitor` to 259 (`0103`), one byte each |
| Zhaoyi-ya/OppoPodsManager, `VivoConstants.cs` L138-L141, L46-L58 | `96eddba` | GPL-3.0-or-later | Frames of the maker's app in a Bluetooth log: the equalizer values `00 01 02 03 05`; its classes for noise control |
| champlus/vivo-tws-mac, `docs/PROTOCOL.md`, `GaiaProtocol.swift` | `1069d84` | MIT | A real TWS 3 Pro. Not enough to open it, see "Open" |

### Read on 2026-12-30

| Source | Commit | Licence | What it gives |
| :--- | :--- | :--- | :--- |
| 2643189158/vivo-tws3pro-ksu, `45-GAIA命令Opcode全表.md` | `144941a` | none (facts only) | The maker's app 9.2.41.6 read, and a real TWS 3 Pro asked: the greeting is answered `00 03 03 01`; frames of versions 1, 3 and 4 are all answered in version 3; `HomePresenter.g` writes noise control as mode, level, kind (L171) |
| champlus/vivo-tws-mac, `docs/PROTOCOL.md` L52-L54, `README.md` L20 | `1069d84` | MIT | A real TWS 3 Pro: the second byte of the greeting's answer is the version to speak; noise control changed |
| sos19941015/REA-vivo-TWS, `PROTOCOL.md` | `d934316` | none (facts only) | A second reading of the maker's app (5.0.2.2.20.0): the same commands, the answer to the greeting (`[status, version, API]`, section 3.2), and the maker's table for 24 of the 38 models, which agrees with CurryPods' copy on noise control, effect number, game mode and wear detection for all 24 |
| Omega-Destroyer/PairFree, `docs/vivo/PROTOCOL.md` | `67877f4` | GPL-3.0 | A third reading (2.2.41.9): the same commands. It did not read the outer frame |
| Omega-Destroyer/PairFree, `data/vivo/commands.json` L188 | `67877f4` | GPL-3.0 | The app's `arrays.xml`: every model's effect table has 0 standard, 1 clear voice, 2 mega bass, 3 crisp treble; sos19941015 section 4.2 gives the same four |
| asny374/TWS-Air3Pro-Compose | `0940252` | see its `LICENSE` | An app for a real iQOO TWS Air3 Pro: a greeting in version 4 is answered in version 3; noise control written as mode, level and a third byte |

## Models tried on hardware

| Model | Code | Firmware | Generation | What works | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| vivo TWS Air3 Pro | `DPD2431` | not recorded | Air3 Pro | battery, noise control, five presets, game mode | HyperEars (capture), hdzw1155 (own earbuds). Game mode: WearEars, and the maker's table L2280 (`low_latency_gaming` 1) with the maker's app |
| vivo TWS 3e | `DPD2321` | 2.5.9 | 3e | battery, noise control, five presets, wear detection, where the earbuds are | TWS-Pods-PC (Bluetooth log), ScrewVivoTWS |
| vivo TWS 4 | `DPD2327` | 2.60.1 | 4 | the same, and the noise cancelling level, kind of transparency and game mode | vivo-tws (read back) |
| vivo TWS 5 | `DPD2523` | 2.11.1, 2.10.5 | 5 | battery, noise control, its level and the kind of transparency | vivopods-mac. Levels and kinds: NativeComplements (read back), and the maker's table L2520 (`noise_reduction` 5, the class of the TWS 4 and the 5 Hi-Fi) |
| vivo TWS 5 Hi-Fi | `DPD2523` | 2.10.55 | 5 | as the TWS 4, and the preset Master Hi-Fi | kalm, vivo-buds-web |

### From the maker's app

On two of these five the maker's table lists more than a project ran. It is offered, and the app and `dcx` say that nobody is known
to have tried it and that it comes from the maker's own app. The lines are of CurryPods' `DeviceModels.json`.

| Model | Setting | The table says | The command and its values |
| :--- | :--- | :--- | :--- |
| vivo TWS 5 | Equalizer, five presets | `audio_effect` 12 (L2534) | `0118` with `00 01 02 03 05`: EncoDeck `VivoModel.cs` L64-L68 (`8ee8018`) gives these values for the app's effect tables 4 and 12; the app's own frames are in OppoPodsManager `VivoConstants.cs` L138-L141, of the same family |
| vivo TWS 5 | Game mode | `low_latency_gaming` 1 (L2544) | `0151` with `00` or `01` (`EarbudSettingsFetcher`, 337) |
| vivo TWS 5, TWS Air3 Pro | In-ear detection | `earphone_monitor` 1 (L2532, L2290) | `0103` with `00` or `01` (`EarbudSettingsFetcher`, 259) |

They go out in the frame version that a real pair of the model took for noise control. A question that is not answered ends as "did
not answer" and takes no change. On the TWS 5 a preset outside the five is not replaced, because the app could not set it again.

The presets of a model follow its number in the table: 4 and 12 have `00 01 02 03 05` (OppoPodsManager
`VivoAudioEffectCatalog.cs` L35-L47), and 28 (TWS 5 Hi-Fi) also `0B`. Master Hi-Fi is not offered on the TWS 5: vivo-buds-web gives
it to the whole `DPD2523` series, the table's number does not. The earbuds send no list of what they offer: `8218`, `8251` and `8230`
carry only the value in use, so the page goes by the table.

### Frame version

No reading of the app says how it chooses the version of its frames, and `tws_config.json` has no field for it. So it is not
guessed: the earbuds are asked. The greeting is GAIA's "get API version", and its answer is a status, the protocol version and the
API version (sos19941015 section 3.2; champlus L52-L54 and 2643189158, both from a real TWS 3 Pro). A model of the maker's list
is sent the greeting and nothing else until the answer is a success with version 3 or 4; every later frame to it has that version.
Any other answer ends the session with the reason, and nothing is shown or written. A change also needs the value to have been
read on this link first, and is read back.

The tried models keep the versions that ran on them. The codes of the Air3 Pro and the 3e come from EncoDeck's list only. The
earbuds are asked for their code after the greeting; when the answer is another model's, nothing more is sent and the page says so.

The generations are kept apart in `models.rs` (`Generation`):

| | Air3 Pro | 3e | 4 | 5 | Maker's list |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Frame version of control requests | 3 | 3 | 3 | 4 | the greeting's |
| Noise control question | empty | empty | empty | `00` | `00` on noise classes 5 and 9, else empty |
| Noise control change | mode, `04 00` | mode, `03` | mode, level, kind | mode, level, kind | mode, then level and kind as reported |

**The TWS 4 and the frame version.** We send version 3. The sources, compared again on 2026-12-22:

| Source | What it shows |
| :--- | :--- |
| ex1side/vivo-tws spec L50-L72 (`1394938`) | A real TWS 4 (`DPD2327A`, firmware 2.60.1): the noise control, sent in version 3 as `mode level kind`, was read back with the new value |
| OppoPodsManager `VivoConstants.cs` L17-L18 (`96eddba`) | The vendor's app changes the noise control in version 4. It adds that the TWS 4 ignores version 3 |
| The same file, L200 | An older version of that project sent two bytes instead of three, and it blames the same failure on that. So its version 3 test does not show that the version was the cause |
| HyperEars `vivo-tws-air3-pro-protocol.md` L57-L58 (`4b5ab1a`) | A real TWS Air3 Pro answers the noise control question in either version alike |

Version 3 is the one a public project ran on a real TWS 4 with a read-back, so it stays. If a firmware ignores it, the change is
shown as not confirmed and nothing else happens.

## The models of the maker's list

What each has is the maker's table (`Kyocius/CurryPods` `DeviceModels.json`; each entry of `guard/listed.rs` names the line):
`noise_reduction` above 0 gives the noise control mode, `audio_effect` the presets of that number, `low_latency_gaming` game mode,
`earphone_monitor` in-ear detection. A change of the noise control mode sends back the level and the kind exactly as the earbuds
reported them, and is refused where the answer has none. The level and the kind themselves are not offered. Of the presets, 0 to 3 are offered on every table and 5
(audiobook) on tables 4 and 12 only; that other tables have 5, 11 ("Master Hi-Fi") or 4 ("immersive audio") rests on one community
list (EncoDeck, from OppoPodsManager), so those are not offered. The app and `dcx` say that nobody is known to have tried a change, except the noise control of the TWS 3
Pro and the iQOO TWS Air3 Pro.

The two headphones are asked for no battery and not where earbuds are: nothing says which of the battery bytes is theirs.
Headphones that also have Google's Fast Pair service are left to Fast Pair, which reports their battery.

## Recognition

A session runs for a paired device that has the control service (`00000837-d102-11e1-9b23-00025b00a5a5`) and exactly the name of
one of the 43 models. A device with the name of a model and no such service is named, with the reason nothing is read. One with
the service and an unknown name is "vivo or iQOO earbuds". Renamed earbuds are therefore not read.

## Frames

`FF`, version, `00`, length, vendor (2 bytes), command (2 bytes), payload. The vendor is `001B`, and `000A` for the
greeting. An answer has the command plus `8000`, and so has a report. Its first payload byte is a status, `00` for success. The
greeting is version 4 on every model. On the five tried models the battery question and the registrations are version 4 too.
The earbuds answer nothing before the greeting.

## Sent

| Command | Payload | Models |
| :--- | :--- | :--- |
| `0300` greeting | none | all 43 |
| `0207` batteries | none | all but the two headphones |
| `021B` model code | none | all 43 |
| `0230` noise control | none, or `00` on generation 5 | all 43 (the two headphones are sent neither `0207` nor `020D`) |
| `0218` equalizer | none | all 43 (the two headphones are sent neither `0207` nor `020D`) |
| `0251` game mode | none | TWS Air3 Pro, TWS 4, TWS 5, TWS 5 Hi-Fi |
| `0203` wear detection, `020D` where the earbuds are | none | all 43 (the two headphones are sent neither `0207` nor `020D`) |
| `0202` to `0206` ask for reports (version 4) | none | TWS 3e, TWS 4, TWS 5 Hi-Fi |

Of the models of the maker's list, each is sent the question of a setting it has and no other, and none is asked for reports.

## Changes

| Command | Payload | Models |
| :--- | :--- | :--- |
| `0130` noise control | mode (`00` noise cancelling, `01` off, `02` transparency) and the bytes of the generation table. Levels: `00` standard, `01` mild, `02` deep, `03` adaptive, `05` plane, `06` metro, `07` bus. Kinds: `01` standard, `02` voice | the five |
| `0118` equalizer | `00` standard, `01` vocal, `02` bass, `03` treble, `05` audiobook, `0B` Master Hi-Fi | per model, above |
| `0151` game mode | `00`, `01` | TWS Air3 Pro, TWS 4, TWS 5, TWS 5 Hi-Fi |
| `0103` wear detection | `00`, `01` | the five |

The models of the maker's list take the same commands and values, per the table of "The models of the maker's list".

A change is sent once. The acknowledgement confirms nothing (some commands are acknowledged and do nothing): the value is asked
for again, and only the earbuds' own answer confirms it. A change of the mode carries the level and the kind back as the earbuds
reported them. If one of them is a value the app does not know, the change is refused. The level is changed only while noise
cancelling is on and the kind only while transparency is on. That is our choice, to be safe: no source shows what the earbuds do
with a level that belongs to another mode.

## Read

| Message | Layout |
| :--- | :--- |
| `8207` | Left, right, case: percent, `FF` none; then one byte of charging bits (0 left, 1 right, 2 case). `00` is taken as "not reported" |
| `821B` | Length and text of the model code, then of the chip |
| `8230` | Mode, level, kind. On the Air3 Pro and the 3e the bytes after the mode are not shown: no source says they are levels |
| `8218`, `8251`, `8203` | One byte |
| `820D` | One byte, two bits per state and earbud (`messages.rs` has the bits) |
| `8224` | A usage report the TWS 3e, TWS 4 and TWS 5 Hi-Fi send on their own. Only the firmware version is taken from it; the rest is dropped and never logged. Until one arrives the firmware is "not reported" |

## Not offered, and why

| What | Why |
| :--- | :--- |
| Ring the earbuds (`0120`) | A sensitive action. It plays a very loud tone, and vivo-tws marks it "unverified on hardware" on the TWS 4 |
| Touch controls (`0102`, `0131`, `0150`) | The TWS 4 ignores the double tap; `FF` turns the long press off; what the touch values mean is disputed |
| Noise cancelling configuration (`010C`) | Acknowledged, with no effect anyone heard |
| Spatial audio (`0139`, `013E`) | The sources disagree about the values, or the earbuds did not answer |
| Connections and paired devices (`014A`, `014C`, `014D`, `0249`) | They change the connections, delete data, or carry addresses and names |
| Hearing protection (`0152`, `0153`) | A safety feature |
| Audio codec (`0157`) | Drops the audio connection |
| Serial number (`0215`) | Personal data the app does not need |
| Firmware question (`021C`) | One sample, and its layout is a guess |
| `0220`, `0509` | Unknown, or not needed |

## Open

- **Levels and kinds on the models of the maker's list.** sos19941015 lists the levels by noise class (class 5: deep, balanced,
  light, smart, plane, metro, office), with "balanced" (`04`) where the real TWS 4 and TWS 5 runs use "standard" (`00`), and names
  no place for the list. asny374 uses `01` and `04` on an iQOO TWS Air3 Pro, one project. Both stay closed.
- **Headphone battery.** One answer of a real pair with its charge known.
- **What one recording needs.** The greeting's answer (`8300`), the battery answer (`8207`), the noise control answer (`8230`) and
  the maker's app changing noise control once, with the model and firmware written down.
- **TWS 5 over RFCOMM.** Seen working in pull request 31 above, where it can ignore a frame written in two parts. Ours is one write.
- **"Long battery" and Chinese names.** Some earbuds may advertise a Chinese name. They are not matched by name.
- **Hardware check.** Mode changes on each model with the firmware noted.

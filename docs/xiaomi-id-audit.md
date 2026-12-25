# Xiaomi and Redmi message audit

Every message the Xiaomi and Redmi port sends or reads, checked against a second source. Written 2026-12-05,
widened 2026-12-21 and 2026-12-25. The lists
are in `crates/dc-protocol/src/xiaomi/guard.rs` (`SENT`, `REPORT_ANSWERS`, `NEVER_SENT`); that file is the authority and its tests
check it.

**Result.** 38 models are recognised: the 32 of BudsLink's table and six only the vendor's lists name. 36 read their
batteries, and all read their firmware. 24 also read some settings. Fourteen have settings that can be changed, and only
those two independent sources agree on, or a real pair was seen to take: the Redmi Buds 3 Pro, 5, 5 Pro, 6, 6 Active, 6 Lite,
6 Play, 6 Pro, 8, 8 Active, 8 Lite and 8 Pro and the Xiaomi OpenWear and OpenWear Pro ("Changes per model" and "Opened by
two separate sources" below). The owner has tested none of this.

## Sources

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `redmiBuds/` | `c7d169b` | GPL-3.0-or-later | Mostly Gadgetbridge, its author says (BudsLink issue 46). Gadgetbridge is AGPL-3.0, so our ported files carry the Gadgetbridge line and `NOTICE` names it |
| thetriu/OpenXia | `f2650cf` | MIT | Captures of the official Xiaomi Earbuds app with a Redmi Buds 6 Play (`docs/auth-validation-results.md`, `docs/feature-capture-findings.md`), and the client built from them |
| creeperkafasi/redmi-buds-linux | `e8a9b48` | MIT | Notes from the vendor app and a capture, tried on a Redmi Buds 6 Play and a 6 Lite (`PROTOCOL.md`) |
| Omega-Destroyer/PairFree | `0ebba78` | GPL-3.0 | The vendor app 1.39.0 and its server's product list (`docs/xiaomi/PROTOCOL.md`, `data/xiaomi/products.json`). Below: "the vendor's list". No device was tried |
| muirbil/Komimi | `e1ffbd3` | MIT | Notes tried on a Redmi Buds 6 Lite (`docs/PROTOCOL.md`) |
| Sam11112222/xiaomi-buds-watch-control | `c4f9e0f` | None stated | Frames from the official app's log with a Redmi Buds 8 Pro, and changes tried on it |
| chenshuyushuaima-eng/Redmibuds6proComputer-Control-Center | `af92889` | AGPL-3.0 | The vendor app 1.38.0, and reports logged from a Redmi Buds 6 Pro (`docs/noise-strength.md`) |
| robin-liquidium/redmi-buds-bar | `eb4a233` | GPL-3.0 | Tried on a Redmi Buds 8 Pro. Its ids trace to Gadgetbridge, so it counts only for what that pair did |
| janKonicek/RedmiBuds3Pro_controller | `b6497dc` | AGPL-3.0 | Its ids are Gadgetbridge's, so it counts only for what its real Redmi Buds 3 Pro answered |
| Gadgetbridge (GitHub mirror) | `a0948ee` | AGPL-3.0 | `RedmiBuds5ProProtocol.java`, for the Redmi Buds 5 Pro. The same family as BudsLink, never a second source to it |
| web1n/xiaomi-tws-models | `dd9c92d` | None stated | Model ids only (`README.md`) |

The first three were read on 2026-12-05, the others and BudsLink `a7fce99` on 2026-12-21. From all but BudsLink only
names, numbers and single frames were taken, no code. OpenXia and redmi-buds-linux credit neither BudsLink nor
Gadgetbridge. CesurPolat/MiBudsClient (`fcce0e7`) holds the same vendor list as PairFree, so the two count once.

**Not used as second sources.** Gadgetbridge beside BudsLink, which took its Redmi ids from it (rule H2). web1n/XiaomiTWS,
because BudsLink credits it. FallenLeeee, HansZC, SKVhacks and BudsTray, because their ids trace to
Gadgetbridge or BudsLink. WearEars, because it says it was written by an AI from many of the projects above.

Read on 2026-12-25, for "Opened by two separate sources". None is a second source to another of its own family:

| Source | Commit | Licence | What kind of source |
| :--- | :--- | :--- | :--- |
| PairFree, `data/xiaomi/products.json` | `629c134` | GPL-3.0 | The vendor's list, newer copy. No earbuds. web1n's table and redmi-buds-linux's list are the same list |
| Gadgetbridge, `devices/redmibuds/`, in Alessio-Olivieri/gadgetbridge-gear-s3 | `06b2c44` | AGPL-3.0 | A class per model with the modes, presets and actions it takes. Its own site could not be reached, so a copy was read; two other copies (`35aeaa3`, `463c4ea`) are the same. One family with BudsLink; it names neither the vendor's list nor PairFree |
| SKVhacks/Xiaomi-Buds | `bc2f29e` | AGPL-3.0 | A real Redmi Buds 5 (`README.md` L48). Its ids are Gadgetbridge's, so it counts beside the vendor's list only |
| ChristianVeneko/redmi-buds-bar | `8c2bedb` | AGPL-3.0 | A real Redmi Buds 8: recorded noise control frames. Its table is Gadgetbridge's, so it counts beside the vendor's list only |
| cancng/BudsPanel | `7aead4c` | AGPL-3.0 | A real Redmi Buds 8 Lite (`README.md` L32) |
| 403bug/XiaomiPods | `39577a9` | MIT | A real Xiaomi OpenWear, product id `507F`, firmware 1.0.4.7 (`README.md` L46-L55). Its values stand in the order of the vendor's list; its run on the pair is the separate part |
| BudsLink, `XiaomiOpenWearStereoPro.js` | `583a2a9` | GPL-3.0-or-later | Pull request 186, by the owner of an OpenWear Pro |
| paradox-ng/mebuds | `7028e23` | GPL-3.0 | A real Redmi Buds 8 Active (`README.md` L120): the taps, and that it answers a noise control change without having noise control |
| web1n/android_packages_apps_XiaomiTWS | `0927e57` | Apache-2.0 | "Fully tested" on a Redmi Buds 6 (`README.md` L25). BudsLink credits it, and its presets are the vendor's list, so it only shows that somebody tried them |

## Handshake

The handshake is the one OpenXia captured byte for byte (`docs/auth-validation-results.md` L63-L114):

1. We send our challenge (`C4 50`, `01` and 16 random bytes).
2. The earbuds answer with E21 of it. We check the answer; a wrong one ends the reading and nothing else is sent.
3. We send our verdict (`C4 51 01 00`), and the earbuds acknowledge it.
4. The earbuds send their challenge (`C7 50`). We answer with E21 of it (`04 50`).
5. The earbuds send their verdict (`C7 51`), and we acknowledge it (`04 51`).

E21 is the function of the Bluetooth Core Specification, computed over the fixed address 11:22:33:33:22:11. There is no
secret key. Two challenge and answer pairs from OpenXia and three from redmi-buds-linux are tests
(`auth.rs`, `captured_pairs`). Our answers take no sequence number of ours, as in the capture: after them our target
info request is number 2.

**The first target info request often goes unanswered.** BudsLink sends it right behind the last acknowledgement, as we
do. In its users' logs number 2 is never answered and the repeat, number 3, is within 45 to 85 ms: Redmi Buds 6 Play on
firmware 2.0.2.2 (issue 46, three connections), 6 Pro on 1.3.9.9 (pull request 110) and 8 Lite on 1.1.0.7 (issue 79),
read 2026-12-21. We ask up to five times, 500 ms apart, within the same 5 s, and take an answer to any of them. The
request is the same read each time.

**An unanswered challenge.** When nothing answers our challenge within 5 s, we ask for the target info anyway and read the
earbuds without a handshake. A wrong answer still ends the reading, also when it comes late, and without the target
info every reading says "no reply". Real earbuds answered with no handshake on the link: a Redmi Buds 5, its target info and
noise control (cornerstone-phones `PROTOCOL.md` L1056-L1140, `f6fb8e5`), and two Redmi Buds 8 Pro (redmi-buds-bar `PROTOCOL.md`,
xiaomi-buds-watch-control `README.md` L45). No source shows earbuds that leave a challenge unanswered, so this is a precaution.
Read 2026-12-22.

**An unanswered settings read.** The settings are asked for together. When that has no answer in 5 s, each is asked for alone,
once, for 2 s. On a real Redmi Buds 8 Pro one config it does not know (`0008`, which we never ask) left a combined read
unanswered (redmi-buds-bar `PROTOCOL.md` L196, `eb4a233`).

## Answering the earbuds' reports

`0E` (status) and `F4` (a changed setting) come from the earbuds on their own, with bit 6 of the first byte set, which
asks for an answer. Since 2026-12-21 we answer each: `04`, the same opcode, length 2, status `00` and the report's number
(`fedcba040e00020003ef`). Without it the earbuds send the report again, and an old value could replace a newer one.

| Source | First byte | What it shows |
| :--- | :--- | :--- |
| xiaomi-buds-watch-control `ProtocolSelfTest.java` L57 | `04` | **A frame of the official app**, for `0E`, from its log with a real Redmi Buds 8 Pro (the file's header says so). Its own client answers `0E` and `F4` so on that pair (`Session.java` L254-L259). It names neither BudsLink nor Gadgetbridge |
| BudsLink `redmiBudsSocket.js` L213, L226 (`a7fce99`) | `04` | The same for both opcodes, once its first questions are through |
| Komimi `docs/PROTOCOL.md` L65-L71, L121-L122, L165-L166 | `00` | A real Redmi Buds 6 Lite: "otherwise they keep repeating it" |
| redmi-buds-bar `PROTOCOL.md` L40, `Protocol.swift` L54-L57 | `00` | A real 8 Pro: the answer stopped the repeated reports |
| PairFree `XiaomiSession.kt` `receiveCommand`, `XiaomiFrame.kt` `answer` | the report's own (`07`) | From the vendor's app, `F4` only, no device |
| OpenXia `auth-validation-results.md` L242-L244 | (none) | A real 6 Play that got no answer sent the same `0E` again 3 s later. The link stayed up |

The opcode, status, number and length agree in all of them. The low bits of the first byte name the app the frame is
for, and there the sources differ. We send the official app's `04`, which it also uses for its handshake answers to a
6 Play (OpenXia L102, L114). Its own frame is recorded for `0E` alone; for `F4` the two sources are BudsLink and the
xiaomi-buds-watch-control client.

A report during the handshake is read and not answered (BudsLink waits too, and no source shows an answer there). One
that does not ask for an answer gets none. Not tested on our own hardware.

## Sent

| Kind, opcode | Config | Name | BudsLink | OpenXia | redmi-buds-linux |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `C4 50` | | Our challenge | `AUTH_CHALLENGE` | `auth-validation-results.md` L63 | `PROTOCOL.md` L91 |
| `C4 51` | | Our verdict | `AUTH_CONFIRM` | `auth-validation-results.md` L81 | `PROTOCOL.md` L93 |
| `04 50` | | Our answer to their challenge | `AUTH_CHALLENGE` | `auth-validation-results.md` L102 | `PROTOCOL.md` L103 |
| `04 51` | | Acknowledging their verdict | `AUTH_CONFIRM` | `auth-validation-results.md` L114 | |
| `C4 02` | | Target info, every attribute (`FF FF FF FF`) | `GET_DEVICE_INFO` | `auth-validation-results.md` L282 | `PROTOCOL.md` L215 |
| `C4 F3` | `0002` | Read the gestures | `GESTURES` | `feature-capture-findings.md` L191 | `PROTOCOL.md` L291 |
| `C4 F3` | `0007` | Read the equalizer preset | `EQ_PRESET` | `feature-capture-findings.md` L83 | `PROTOCOL.md` L293 |
| `C4 F3` | `000B` | Read noise control | `ANC` | `feature-capture-findings.md` L58 | `PROTOCOL.md` L296 |
| `C4 F3` | `002F` | Read low latency | `LOW_LATENCY` | `LowLatency.kt` L29 | `PROTOCOL.md` L380 |
| `C4 08` | | Switch noise control (attribute 4) | `SET_DEVICE_INFO`, named and not sent | `xiaomi-earbuds-analysis.md` L154 | `PROTOCOL.md` L317 |
| `C4 F2` | `0002` | Change one gesture | `GESTURES` | `feature-capture-findings.md` L186 | `PROTOCOL.md` L381 |
| `C4 F2` | `0007` | Change the equalizer preset | `EQ_PRESET` | `feature-capture-findings.md` L84 | `PROTOCOL.md` L379 |
| `C4 F2` | `002F` | Change low latency | `LOW_LATENCY` | `feature-capture-findings.md` L98 | `PROTOCOL.md` L380 |

Beside these, two answers to reports: `04 0E` and `04 F4` (`REPORT_ANSWERS` in `guard.rs`, "Answering the earbuds'
reports" above).

A settings change is one `len id value` record, where `len` counts the id and the value. The guard also checks the
values:

- **Noise control:** `02 04 mode` and nothing else, mode `00` off, `01` noise cancelling, `02` transparency. The other
  attributes of the command switch voice and wear detection and are refused. The official app sent
  `fedcbac408000401020402ef` to a Redmi Buds 8 Pro (xiaomi-buds-watch-control `ProtocolSelfTest.java` L56).
- **Equalizer preset:** `00` Standard, `01` Voice, `05` Bass, `06` Treble, `07` Boost volume (6 Play,
  `RedmiBuds6Play.js`), `0A` Custom, the curve set in the Xiaomi app (Komimi `docs/PROTOCOL.md` L267 and the vendor's
  list), and on the OpenWear Pro `0E` Harman, `0F` Harman Master and `15` Balanced. Which of them a model takes is in "Changes per model".
- **Low latency:** `00` or `01`.
- **Gesture:** `kind left right`, kind `04` single tap, `01` double tap, `02` triple tap, `03` touch and hold. One side
  is the new action and the other is `FF`, which leaves that earbud as it is (OpenXia's captured triple tap change,
  `fedcbac4f200073605000202ff02ef`). Tap actions: `01` play/pause, `02` previous, `03` next, `04` volume up, `05`
  volume down, `08` none. Touch and hold: `01` to `05` only. BudsLink swaps `00` and `08` for touch and hold, so the
  sources disagree on what "none" is there, and neither is sent.

A change goes only to the models of the next section. On every other model `dcx set` says the model is read only.

## Changes per model

Each needs two independent sources for that model, or a real pair seen taking it. "List" is the vendor's list
(PairFree `products.json`, the line of the function); "BL" is BudsLink's model file (`a7fce99`, the line).

| Model | Noise control | Equalizer presets | Low latency | Gestures |
| :--- | :--- | :--- | :--- | :--- |
| Redmi Buds 3 Pro | Real pair: accepted, and `09` with one earbud worn (RedmiBuds3Pro_controller `src/frame.rs` L252-L257, `README.md` L89-L91) | None | No | Read only: BL alone |
| Redmi Buds 5 Pro | Gadgetbridge `RedmiBuds5ProProtocol.java` L230; list L534 with PairFree `PROTOCOL.md` L40 | `00 01 05 06 0A`: BL L12, list L509 | Read only: not in the list | Single `01`-`05 08` (BL L60, list L499); double `01`-`05` (BL L71, list L547); triple `01`-`05` (BL L81, list L556, which has no `08`) |
| Redmi Buds 6 Lite | Real pairs: redmi-buds-linux `PROTOCOL.md` L317-L319, Komimi `docs/PROTOCOL.md` L164-L167 | `00 01 05 06 0A`: Komimi L263-L267, list L676 | No | In the next table |
| Redmi Buds 6 Play | None on the model | `00 01 05 06 07`: BL, OpenXia, redmi-buds-linux | OpenXia, redmi-buds-linux | All four, hold `01`-`05`: OpenXia, redmi-buds-linux |
| Redmi Buds 6 Pro | Reports of a real pair, and the vendor app 1.38.0 (`docs/noise-strength.md` L29-L32); list L1168 | `00 01 05 06 0A`: BL L13, list L1213 | Read only: not in the list | Single and triple `01`-`05 08` (BL L67, L88; list L1222, L1242); double `01`-`05` (BL L78, list L1232) |
| Redmi Buds 8 Lite | In the next table | Read only: BL calls `00` the standard preset, the list `15` | No | Taps `01`-`05 08`: BL L43-L66, list L1726-L1758 |
| Redmi Buds 8 Pro | The official app's frame, and tried on a real pair (`ProtocolSelfTest.java` L56, `README.md` L17-L20) | `00 01 05 06 0A`: BL L13, list L1362; `05` in the official app's log (`ProtocolSelfTest.java` L46) | No | Single and triple `01`-`05 08` (BL L64, L85; list L1272, L1292); double `01`-`05` (BL L75, list L1282) |
| Xiaomi OpenWear Pro | None on the model | In the next table | No | Taps `01`-`05 08`: BL L35-L57, list L1459-L1494 |

### Opened by two separate sources

Since 2026-12-25 neither source has to be a real pair. The entries are data with both sources and their lines
(`xiaomi/evidence.rs`), and a test keeps them equal to the model table. "List" is the vendor's list, "GB" Gadgetbridge.

| Model | Change | Sources | Tried on a real pair |
| :--- | :--- | :--- | :--- |
| Redmi Buds 5 | Noise control; presets `00 01 05 06` | List; Xiaomi-Buds (which has `07` too: not offered) | Yes |
| Redmi Buds 6 | Noise control; presets `00 01 05 06 0A`; single tap `01`-`05 08`, double and triple `01`-`05` | List; GB | Yes, web1n |
| Redmi Buds 6 Active | Presets `00 01 05 06 07`; the same taps | List; GB | Nobody that we know of |
| Redmi Buds 6 Lite | Taps `01`-`05 08` | List; GB | Nobody that we know of |
| Redmi Buds 8 | Noise control; the taps of the Buds 6 | List; redmi-buds-bar | Noise control yes, the taps nobody that we know of |
| Redmi Buds 8 Active | The taps of the Buds 6 | List; GB | Yes, mebuds |
| Redmi Buds 8 Lite | Noise control | List; BudsPanel | Yes |
| Xiaomi OpenWear | Presets `00 01 06`; taps `01`-`05 08` | List; XiaomiPods | Yes |
| Xiaomi OpenWear Pro | Presets `15` balanced, `0E` Harman, `0F` Harman Master, `01`, `06` | List; BudsLink `583a2a9` | Yes |

Where the last column says nobody, the app and `dcx` say it too. "None" (`08`) is left out on the double and triple tap where only
the list has it. On these models a value the app could not set again is not replaced: a preset or an action outside the model's
list stays until it is changed in the Xiaomi app.

**Stays closed.** The presets of the Redmi Buds 8, 8 Active and 8 Lite: mebuds (a real pair) and BudsLink call `00` the standard
one, the list and GB `15`. The gestures of the Redmi Buds 5: the list alone. Low latency of the Redmi Buds 4 Active: the list alone.

Touch and hold changes on the 6 Play only. On the others it offers the voice assistant, noise control and none, and the
sources swap the first and the last.

## Never sent

| Kind, opcode | Config | Name | Why |
| :--- | :--- | :--- | :--- |
| `03` | | Reboot | Restarts the earbuds |
| `06` | | Disconnect | Drops the earbuds' link |
| `09` | | Device run info | Its reply carries the earbuds' addresses, and the sources disagree on what it says |
| `42` | | Find the earbuds | Rings them |
| `E1` to `E7` | | Firmware update | Firmware |
| `F2` | `0009` | Ring my buds | Rings them |
| `F2` | `000B` | Store the noise control mode and level | A Redmi Buds 6 Lite stores it and reads it back, but the sound does not change (redmi-buds-linux `PROTOCOL.md` L311-L360, Komimi `docs/PROTOCOL.md` L175-L177). BudsLink sends it; we send `08` |
| `F2` | `0037` | Equalizer curve | The sources disagree on what config `0x37` is |
| `F3` | `0027` | Serial number | The serial number is never read |

Anything else is refused because it is not on the list. The earbuds' battery reports (`C7 0E`) and setting reports
(`C7 F4`) are answered when they ask for it ("Answering the earbuds' reports" above).

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| Target info reply (`04 02`) | `len type value` attributes. `01` firmware (4 bytes, nibbles 2.0.2.2), `03` vendor and product id, `07` battery. Others are ignored | OpenXia `auth-validation-results.md` L380-L392 (frame 293 of a real 6 Play); redmi-buds-linux `PROTOCOL.md` L213-L234 |
| Battery report (`C7 0E`) | Attribute type `00`: left, right, case. Bit 7 charging, the rest the level, `FF` not reported | redmi-buds-linux `PROTOCOL.md` L244-L258; OpenXia `auth-validation-results.md` L438-L443 |
| Settings reply (`04 F3`) | Status, then `len id value` records | OpenXia `feature-capture-findings.md` L58-L62 |
| Setting report (`C7 F4`) | `len id value` | OpenXia `feature-capture-findings.md` L192-L193 |

The model comes from the vendor and product id in the target info, in BudsLink's table completed with the vendor's
lists. Earbuds whose ids are in no
table show their batteries and nothing else. A level above 100 is an invalid value, and `FF` is "not reported", never
0%.

Which settings a model reads follows BudsLink's model files and, for models without settings there, the vendor's list.
A read changes nothing, so one source is enough for it. An unknown setting reads back as `00`, so a firmware without a
setting of its list can show it as "off" or "standard".

**Ids that differ from BudsLink.** The vendor's list and xiaomi-tws-models give `507F` and `5080` to the OpenWear and
`50B8` to the OpenWear Pro; BudsLink has them the other way round. `5066` is in two of BudsLink's files; it is the
Disney edition of the Xiaomi Buds 3 (xiaomi-tws-models `README.md` L44). `5034` (Redmi Buds 4, xiaomi-tws-models `README.md`
L19), `50EB` (Xiaomi Buds 6) and `50F3` (Redmi Buds 8) are added.

**Headphones.** The Redmi Headphones Neo and the Xiaomi Bone Conduction Headphones 2 are named, and their battery is
"not supported": no source shows what a one-piece headphone puts in the three battery bytes.

**No public source for settings.** These read battery and firmware only: Xiaomi FlipBuds Pro, Redmi AirDots 3 Pro, Redmi
Buds 3, 6s, 7s, 8S and SE, Xiaomi Air SE and Air 5, Xiaomi Buds 3 Pro and 4, Redmi Clip Neo.

## What confirms a write

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
| Noise control | The same: after the acknowledgement of `08`, config `000B` reads back, or the earbuds report, the new mode within 5 s | We never write `000B`, so a new mode there is the earbuds' own doing (Komimi `docs/PROTOCOL.md` L164-L173). The old mode stays shown until then. Noise cancelling with one earbud worn is refused with status `09` on a Redmi Buds 3 Pro |
| Equalizer preset, low latency, a gesture | After the acknowledgement, reading the setting back (`F3`) shows the new value, or the earbuds report it (`F4`), within 5 s | The acknowledgement alone confirms nothing: the earbuds acknowledge a change to a setting they do not have too, and an unknown setting reads back as `00` (redmi-buds-linux `PROTOCOL.md` L366-L370) |

A read-back with the old value is asked again a second later, until the 5 s are up; the write is then not confirmed and
the old value stays shown. Each answer carries the number of our request, so an answer to an earlier question cannot
confirm a change. A report that comes before the acknowledgement updates the reading and does not confirm. A refusal
(a status other than `00`) ends the write with the earbuds' refusal. A write is sent once. The tests in
`session/xiaomi/tests.rs` cover earbuds that only acknowledge, that repeat old values, that answer late and that send
updates nobody asked for.

## Open

- **Silence check.** None (rule H6): nobody has shown that idle earbuds of every model answer a request. Quiet earbuds
  stay connected.
- **Models without a capture.** Only the models marked in the tables above were seen with a real pair. The other
  models' handshake and target info are the family's. If some firmware answers differently, `dcx status` shows the
  handshake error or "not reported".
- **Changes with one source.** Noise control, presets and gestures of the models that only read them (Redmi Buds 4,
  4 Pro; Xiaomi Buds 3, 3T Pro, 4 Pro, 5, 5 Pro, 6; Clip) are in the vendor's list alone. A capture of the official app
  changing one of them would do. A real Xiaomi Clip answered nothing after the handshake (JackWPP/MiPods).
- **Not done yet.** Noise control levels, automatic noise cancelling, spatial audio, dual connection and automatic
  answering are in several of the sources above. The app has no setting for them on these earbuds.
- **One connection.** The earbuds accept one control connection. The Xiaomi Earbuds app must be closed.

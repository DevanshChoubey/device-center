# Xiaomi and Redmi message audit

Every message the Xiaomi and Redmi port sends or reads, checked against a second source. Written 2026-12-05,
widened 2026-12-21 and 2026-12-25. The lists
are in `crates/dc-protocol/src/xiaomi/guard.rs` (`SENT`, `REPORT_ANSWERS`, `NEVER_SENT`); that file is the authority and its tests
check it.

**Result.** 38 models are recognised: the 32 of BudsLink's table and six only the vendor's lists name. 36 read their
batteries, and all read their firmware. 24 also read some settings. 22 have settings that can be changed: what
the maker's own list gives the model, what two independent sources agree on, or what a real pair was seen to take ("Changes
per model" and "Opened since 2026-12-25" below). The Xiaomi Buds 5 Pro and the Xiaomi Clip are only read. The owner has tested none of this.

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

Read on 2026-12-25, for "Opened since 2026-12-25". The vendor's list is official; the others show what was tried on a real pair:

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
| `C4 F3` | `0003` | Read auto answer | `AUTO_ANSWER` | none; PairFree `PROTOCOL.md` L59 | `PROTOCOL.md` L292 |
| `C4 F3` | `0025` | Read automatic noise cancelling | `ADAPTIVE_ANC` | none; PairFree `PROTOCOL.md` L59 | |
| `C4 08` | | Switch noise control (attribute 4) | `SET_DEVICE_INFO`, named and not sent | `xiaomi-earbuds-analysis.md` L154 | `PROTOCOL.md` L317 |
| `C4 F2` | `0002` | Change one gesture | `GESTURES` | `feature-capture-findings.md` L186 | `PROTOCOL.md` L381 |
| `C4 F2` | `0007` | Change the equalizer preset | `EQ_PRESET` | `feature-capture-findings.md` L84 | `PROTOCOL.md` L379 |
| `C4 F2` | `002F` | Change low latency | `LOW_LATENCY` | `feature-capture-findings.md` L98 | `PROTOCOL.md` L380 |

| `C4 F2` | `0003` | Change auto answer | `AUTO_ANSWER` | none; the official app's frame, xiaomi-buds-watch-control `ProtocolSelfTest.java` L42 (`9bd4865`) | |
| `C4 F2` | `000B` | Change the strength of noise cancelling | `ANC` | none; PairFree `PROTOCOL.md` L56 | |
| `C4 F2` | `0025` | Change automatic noise cancelling | `ADAPTIVE_ANC` | none; PairFree `PROTOCOL.md` L59 | |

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
- **Strength of noise cancelling:** `01` (the mode in use) and `00` to `13`.
- **Low latency, auto answer, automatic noise cancelling:** `00` or `01`.
- **Gesture:** `kind left right`, kind `04` single tap, `01` double tap, `02` triple tap, `03` touch and hold. One side
  is the new action and the other is `FF`, which leaves that earbud as it is (OpenXia's captured triple tap change,
  `fedcbac4f200073605000202ff02ef`). Tap actions: `01` play/pause, `02` previous, `03` next, `04` volume up, `05`
  volume down, `08` none. Touch and hold also takes `00` voice assistant and `06` noise control.

A change goes only to the models of the next section. On every other model `dcx set` says the model is read only.

## Changes per model

These were there before 2026-12-25: each has two independent sources for that model, or a real pair seen taking it. "List" is the vendor's list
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

### Opened since 2026-12-25

Since that day one official source is enough, or two separate ones where nothing official exists. Every row here rests on something
official: the product list of the maker's app (Xiaomi Earbuds 1.39.0), which says for each model, by its ids, the presets, the
actions of each gesture and the noise control it has. The entries are data in `xiaomi/evidence.rs`, each with the model's code and
the function in that list and the line of the public copy, and a test fails one that has neither. How a change is written was
settled on real pairs of the family ("Sent" above) and is the same in the app (PairFree `docs/xiaomi/PROTOCOL.md`, sections 5 and
6: `FunctionConfigImpl.updateNoise`, `DeviceConfigSoundEffect`, `GestureType`).

"Tried" names the project that made the change on a real pair of that model. Where it says "no", nobody that we know of has, and
the app and `dcx` say so and that the change comes from Xiaomi's own list.

| Model (code in the list) | Noise control | Presets | Taps (double; triple) | Touch and hold | Tried |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Redmi Buds 4 (`l77g`) | Three modes | None on the model | `01 02 03`; `02`-`05` | `00 06` | No |
| Redmi Buds 4 Pro (`l76g`) | Three modes | `00 06 05 01` | `01 02 03`; `02`-`05` | `00 06` | No |
| Redmi Buds 4 Active (`m79arg`) | None on the model | None | None | None | Low latency (function 3011): no |
| Redmi Buds 5 (`n77g`) | Three modes | `00 06 05 01` | single all; `01 02 03`; `02`-`05` | `00 06` | Noise control and presets: Xiaomi-Buds. The rest: no |
| Redmi Buds 5 Pro (`n76g`) | Above | Above | Above | `00 06` | No |
| Redmi Buds 6 (`o77g`) | Three modes | `00 06 05 01` | All | `00 06` | web1n: "fully tested" |
| Redmi Buds 6 Active (`n79g`) | None on the model | `00 06 05 01 07` | All | Shown only: one action beside a photo | No |
| Redmi Buds 6 Lite (`n79ag`) | Above | Above | All | `00 06` | No |
| Redmi Buds 6 Play (`n79bg`) | None on the model | Above | Above | `00 08`, and `01`-`05` as before | redmi-buds-linux `PROTOCOL.md` L381 |
| Redmi Buds 6 Pro (`o76gl`) | Above | Above | `08` on the double tap | `00 06` | No |
| Redmi Buds 8 (`p77g`) | Three modes | Closed | All | `08 00 06` | Noise control and a tap: redmi-buds-bar's recording. Touch and hold: no |
| Redmi Buds 8 Active (`p79g`) | None on the model | Closed | All | `08 00` | mebuds, whose list was checked against the app's screens |
| Redmi Buds 8 Lite (`p79ag`) | Three modes | Closed | Above | `08 00 06` | BudsPanel |
| Redmi Buds 8 Pro (`p76gl`) | Above | Above | `08` on the double tap | `08 00 06` | xiaomi-buds-watch-control `README.md` L22: each gesture changed and read back |
| Xiaomi Buds 3 (`k75g`), 3T Pro (`k73ag`) | Three modes | None | `03 04`; `02 05` | `00 06` | No |
| Xiaomi Buds 4 Pro (`l71g`) | Three modes | Shown only: by firmware | `03 04`; `02 05` | `00 06` | No |
| Xiaomi Buds 5 (`n75g`) | Off and noise cancelling | Shown only: by firmware | All | `00 06` | No |
| Xiaomi Buds 6 (`p75g`) | Off and noise cancelling | `15 0E 0F 0D 01 06 0A` | All | `08 00 06` | No |
| Xiaomi OpenWear (`n74ag`) | None on the model | `00 06 01` | All | `00 06` | XiaomiPods |
| Xiaomi OpenWear Pro (`o74g`) | None on the model | `15 0E 0F 01 06` | Above | `08 00` | BudsLink `583a2a9`, by the owner of a pair |

"All" is `01`-`05` and `08` on the single, double and triple tap. Presets: `0B` Classic, `0C` Audiophile, `0D` less bass, `0E`
Harman, `0F` Harman Master, `15` balanced.

- **Touch and hold.** `00` is the voice assistant, `06` noise control and `08` nothing. The app's `GestureType` says so
  (PairFree L60, redmi-buds-linux `src/settings.rs` L168-L189). OpenXia's reading of it (L204-L220) has `06` and `08` alike and
  calls `00` "unset"; real pairs settle that: the app shows "none" and "voice assistant" for the two values a real 8 Active has
  (mebuds `features.py` L155-L166), and `00` to `05` and `08` work on a real 6 Play. BudsLink's model files swap `00` and `08`
  on some models, so they are wrong there.
- **Left out.** `09`, a photo: on a real 6 Play it changes the other gesture of the earbud too. `0A`, a recording, and `0C`,
  subtitles, need the Xiaomi app. A list with one action beside these is shown only (6 Active touch and hold, 4 Pro single press).
- **Transparency.** The list gives the Xiaomi Buds 5 and 6 function 1002 (noise cancelling) and neither 1004 nor 1005
  (transparency), so they are offered off and noise cancelling.
- **Presets by firmware.** The list gives the Xiaomi Buds 5 `00` before firmware 3.0.7.6 and `0E` after it, the Redmi Buds 6
  `0A` from 1.1.5.1, and the Xiaomi Buds 4 Pro its presets from 2.5.6.4 (MiBudsClient `assets/device_catalog.json`, `fcce0e7`,
  the server's reply; PairFree joins the lists of all firmwares, and has the one of the 4 Pro empty). Earbuds of this family
  store and confirm presets they do not have (redmi-buds-linux `PROTOCOL.md` L400-L425), so a read-back would not show the
  mistake. The presets of the Xiaomi Buds 5 and 4 Pro are therefore shown and not changed, and the Redmi Buds 6 is not offered `0A`.
- **What the earbuds list themselves.** They list their gestures (config `0002`), and only those they list have a control. No
  message of this family that a source describes lists the presets, the modes or the actions they offer.
- **A value the app could not set again** is not replaced on these models: a preset or an action outside the model's list stays
  until it is changed in the Xiaomi app.

**Stays closed, although the list has it.**

- The presets of the Redmi Buds 8, 8 Active and 8 Lite: the list calls the standard one `15`, a real 8 Active has `00` (mebuds),
  and so has BudsLink's file of the 8 Lite.
- Everything on the Xiaomi Buds 5 Pro: a real pair closed the link on frames of this protocol and took its noise control in
  another one (ncr/omarchy-headphones `PROTOCOL.md` L1017-L1048, `beb14a2`, on its serial port service).
- Everything on the Xiaomi Clip: a real one answered nothing after the handshake (JackWPP/MiPods `research/record/findings.md`).
- The Redmi Headphones Neo: no source shows what its battery bytes are, and its button is another message.

**Not in the list:** low latency of the Redmi Buds 5 Pro and 6 Pro; the gestures of the Redmi Buds 3 Pro; every setting of the
models that read their battery only.

## Auto answer, automatic noise cancelling and the level

Since 2026-12-29, all from the vendor's list (PairFree `629c134`, `data/xiaomi/products.json`; the line of each is in `xiaomi/evidence.rs` and
`xiaomi/levels.rs`).

- **Automatic noise cancelling** (`0025`, function 1001), changed on 11 models: Redmi Buds 4, 4 Pro, 5, 5 Pro, 6 and 6 Pro, Xiaomi Buds 3, 3T Pro, 4 Pro, 5 and 6. While it is on, the
  earbuds set the level themselves. Nobody that we know of has tried it: Redmibuds6proComputer-Control-Center has a control for it and says that not every one was tried.
- **Auto answer** (`0003`, function 3008), changed on 10: Redmi Buds 4, 4 Pro, 5, 5 Pro, 6, 6 Pro, 8 and 8 Pro, Xiaomi Buds 5 and 6. Tried on a real Redmi Buds 8 Pro, written and read back
  (xiaomi-buds-watch-control `README.md` L24, `9bd4865`). The caller can hear the room at once, so the row says so. It is never part of a scene, and the app never turns it on by itself.
- **How strong noise cancelling is** (`F2` of `000B`, `01 level`), changed on 12 models: Redmi Buds 4, 4 Pro, 5, 5 Pro, 6 and 8 and Xiaomi Buds 3T Pro (`01` light, `00` balanced, `02` deep), Xiaomi Buds 5 and 6
  (`00`, `02`), Xiaomi Buds 4 Pro (6 steps), Redmi Buds 6 Pro and 8 Pro (20 steps). `000B` was on the never-sent list as a whole. The coordinator told the owner so, and that a real Redmi Buds 6 Lite stored a
  value and sounded the same, that no harm is known and that Xiaomi's app uses this command, and asked on 2026-12-29: "Should I open noise strength for Xiaomi and Redmi earbuds, leaving out the Redmi Buds 6 Lite?" The
  owner: **"Open noise strength"** (as the coordinator passed it on). The guard accepts `04 00 0B 01` with a level below 20 and, under separate approval, `04 00 0B 02` with a type from 0 to 2; `dc-api` sends a model
  only the levels of its own list, and the Redmi Buds 6 Lite none.
  - The mode in use and automatic noise cancelling are read right before. Another mode, automatic noise cancelling on, a level no list has, or no answer: nothing is sent.
  - It counts when `000B` reads back the mode and the new level. That is no proof of the sound (the 6 Lite), and the page and `dcx` say so.
  - The vendor's app changes the level so while the mode is in force (PairFree `docs/xiaomi/PROTOCOL.md` L56, `629c134`). Tried on a real Redmi Buds 8 Pro, written and read back (xiaomi-buds-watch-control
    `README.md` L20, `9bd4865`). On the other 11 nobody that we know of has.
- **The type of transparency** (`02 type` of the same setting: `00` regular, `01` voices, `02` surroundings) can be changed on 11 models with owner approval. The mode must already be transparency. Readback must confirm the type. By the vendor's list: `00 01` on the Redmi Buds 4, 4 Pro and Xiaomi Buds 3, 3T Pro; `00 01 02` on the Redmi Buds 5, 5 Pro, 6, 6 Pro, 8, 8 Pro and Xiaomi Buds 4 Pro.
- There is no level while noise control is off.
- **Closed.** *Adaptive sound* (`0029`): changed on a real 8 Pro, but no source says whether the earbuds measure with a sound in the ear when it goes on. *Adaptive volume* (`0048`): it changes the volume by
  itself, as on the OPPO models. *Two devices* (`0004`): it can end the connection. *Spatial audio, head tracking and scene sound* (`001D` or `001E`, `0036`): the readings disagree on the number.

## Never sent

| Kind, opcode | Config | Name | Why |
| :--- | :--- | :--- | :--- |
| `03` | | Reboot | Restarts the earbuds |
| `06` | | Disconnect | Drops the earbuds' link |
| `09` | | Device run info | Its reply carries the earbuds' addresses, and the sources disagree on what it says |
| `42` | | Find the earbuds | Rings them |
| `E1` to `E7` | | Firmware update | Firmware |
| `F2` | `0009` | Ring my buds | Rings them |
| `F2` | `000B`, all but the strength of noise cancelling (above) | Store the noise control mode and level | A Redmi Buds 6 Lite stores it and reads it back, but the sound does not change (redmi-buds-linux `PROTOCOL.md` L311-L360, Komimi `docs/PROTOCOL.md` L175-L177). BudsLink sends it; we send `08` |
| `F2` | `0037` | Equalizer curve | The sources disagree on what config `0x37` is |
| `F3` | `0027` | Serial number | The serial number is never read |

Anything else is refused because it is not on the list. The earbuds' battery reports (`C7 0E`) and setting reports
(`C7 F4`) are answered when they ask for it ("Answering the earbuds' reports" above).

## The own equalizer (config `0x37`), looked at again 2027-01-01

Not built; `F2 0037` stays never sent. What there is:

- **The maker's app** (Xiaomi Earbuds 1.39.0, as read by PairFree `docs/xiaomi/PROTOCOL.md` L67 and `docs/xiaomi/settings.md` L27, 67877f47; item 55 is `0x37`): the report is `[1, mode, highest dB (0 means 10), lowest, id, name length, name, band
  count]` then per band a frequency and a gain (128 and over is minus the byte less 128). Sub-command `05` (`05 01 01 <count> <bands>`) **previews** a curve; the curve is set with `01 0A 01 01 01 00 <count> <bands>` and reset with `04 01 01 01`.
- **BudsLink** (`redmiBudsSocket.js` `setCustomEq`, 3cc962c) writes `05 01 01 0A <bands>`: by the app's reading that is the preview, not the setting. It is the only source that writes it for a named model.
- **Models.** The app keeps no list of models (PairFree, section 1): the earbuds' own report says whether they have a curve, and only BudsLink names models.
- So the two disagree on the command that keeps a curve. **What would settle it:** a recording of the maker's app saving a curve, with the report read after it.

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
| Noise control | The same: after the acknowledgement of `08`, config `000B` reads back, or the earbuds report, the new mode within 5 s | We never write a new mode to `000B`, so one there is the earbuds' own doing (Komimi `docs/PROTOCOL.md` L164-L173). The old mode stays shown until then. Noise cancelling with one earbud worn is refused with status `09` on a Redmi Buds 3 Pro |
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
- **Changes nobody tried.** Those marked "no" above. A recording of the official app changing noise control or touch and hold on
  one of these models would settle it.
- **Not done yet.** See "Auto answer, automatic noise cancelling and the level" for the level, adaptive sound, spatial audio, two devices and adaptive
  volume.
- **One connection.** The earbuds accept one control connection. The Xiaomi Earbuds app must be closed.

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **A catalogue reading:** TIANLI0/EncoDeck `42fdf8d`, `XiaomiModelFeatures.g.cs`, generated from Xiaomi's product catalogues, gives noise levels for the Buds 6S, 7S, 8S, Air 5, Buds 3 Pro and Headphones Neo. It names neither the app version nor the catalogue file, so whether it counts as an official source is for the coordinator. Not built.
- FlipBuds Pro, AirDots 3 Pro, Redmi Buds 3, Air SE, Buds 4, Clip Neo: nothing.

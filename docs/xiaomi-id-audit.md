# Xiaomi and Redmi message audit

Every message the Xiaomi and Redmi port sends or reads, checked against a second source. Written 2026-12-05. The lists
are in `crates/dc-protocol/src/xiaomi/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests
check it.

**Result.** All 32 models of BudsLink's table are recognised and read their batteries and firmware. Six also read some
settings, as in BudsLink's model files. Only the Redmi Buds 6 Play has settings that can be changed: the equalizer
preset, low latency and the touch gestures. Both second sources watched the official app change exactly those on a 6
Play. Noise control is read and never changed. The owner has tested none of this.

## Sources

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `redmiBuds/` | `c7d169b` | GPL-3.0-or-later | Mostly Gadgetbridge, its author says (BudsLink issue 46). Gadgetbridge is AGPL-3.0, so our ported files carry the Gadgetbridge line and `NOTICE` names it |
| thetriu/OpenXia | `f2650cf` | MIT | Captures of the official Xiaomi Earbuds app with a Redmi Buds 6 Play (`docs/auth-validation-results.md`, `docs/feature-capture-findings.md`), and the client built from them |
| creeperkafasi/redmi-buds-linux | `e8a9b48` | MIT | Notes from the vendor app and a capture, tried on a Redmi Buds 6 Play and a 6 Lite (`PROTOCOL.md`) |

All were read on 2026-12-05. From the two second sources only names, numbers and single frames were taken, no code.
Neither credits BudsLink or Gadgetbridge.

**Not used as second sources.** Gadgetbridge, because BudsLink took its Redmi ids from it (rule H2). web1n/XiaomiTWS,
because BudsLink credits it. FallenLeeee, HansZC, SKVhacks, redmi-buds-bar and BudsTray, because their ids trace to
Gadgetbridge or BudsLink. WearEars, because it says it was written by an AI from many of the projects above.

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

**Open: the earbuds' reports are not acknowledged.** `0E` and `F4` reports come as `C7`, which asks for a reply. BudsLink
and Gadgetbridge (one lineage) reply `04`, the same opcode, status `00` and the report's number. redmi-buds-bar (8 Pro)
says that this stopped repeated reports, and OpenXia saw one battery report twice. We send no reply, so a repeated old
report can briefly be shown over a newer value. No capture of it doing so is known.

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
| `C4 F2` | `0002` | Change one gesture | `GESTURES` | `feature-capture-findings.md` L186 | `PROTOCOL.md` L381 |
| `C4 F2` | `0007` | Change the equalizer preset | `EQ_PRESET` | `feature-capture-findings.md` L84 | `PROTOCOL.md` L379 |
| `C4 F2` | `002F` | Change low latency | `LOW_LATENCY` | `feature-capture-findings.md` L98 | `PROTOCOL.md` L380 |

A settings change is one `len id value` record, where `len` counts the id and the value. The guard also checks the
values:

- **Equalizer preset:** `00` Standard, `01` Voice, `05` Bass, `06` Treble, `07` Boost volume: the five of the 6 Play
  (`RedmiBuds6Play.js`). `0A` (Custom, on other models) is not sent: no second source shows it written.
- **Low latency:** `00` or `01`.
- **Gesture:** `kind left right`, kind `04` single tap, `01` double tap, `02` triple tap, `03` touch and hold. One side
  is the new action and the other is `FF`, which leaves that earbud as it is (OpenXia's captured triple tap change,
  `fedcbac4f200073605000202ff02ef`). Tap actions: `01` play/pause, `02` previous, `03` next, `04` volume up, `05`
  volume down, `08` none. Touch and hold: `01` to `05` only. BudsLink swaps `00` and `08` for touch and hold, so the
  sources disagree on what "none" is there, and neither is sent.

A change goes only to a Redmi Buds 6 Play, the model both second sources saw. On every other model `dcx set` says the
model is read only.

## Never sent

| Kind, opcode | Config | Name | Why |
| :--- | :--- | :--- | :--- |
| `03` | | Reboot | Restarts the earbuds |
| `06` | | Disconnect | Drops the earbuds' link |
| `08` | | Set target info | Switches noise control on a Redmi Buds 6 Lite, but only redmi-buds-linux shows it |
| `09` | | Device run info | Its reply carries the earbuds' addresses, and the sources disagree on what it says |
| `42` | | Find the earbuds | Rings them |
| `E1` to `E7` | | Firmware update | Firmware |
| `F2` | `0009` | Ring my buds | Rings them |
| `F2` | `000B` | Change noise control | A Redmi Buds 6 Lite stores it and reads it back, but the sound does not change (redmi-buds-linux `PROTOCOL.md` L311-L360). BudsLink sends it |
| `F2` | `0037` | Equalizer curve | The sources disagree on what config `0x37` is |
| `F3` | `0027` | Serial number | The serial number is never read |

Anything else is refused because it is not on the list. Nothing is sent in reply to the earbuds' battery reports
(`C7 0E`) or setting reports (`C7 F4`): neither second source does, and the link stays up without it.

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| Target info reply (`04 02`) | `len type value` attributes. `01` firmware (4 bytes, nibbles 2.0.2.2), `03` vendor and product id, `07` battery. Others are ignored | OpenXia `auth-validation-results.md` L380-L392 (frame 293 of a real 6 Play); redmi-buds-linux `PROTOCOL.md` L213-L234 |
| Battery report (`C7 0E`) | Attribute type `00`: left, right, case. Bit 7 charging, the rest the level, `FF` not reported | redmi-buds-linux `PROTOCOL.md` L244-L258; OpenXia `auth-validation-results.md` L438-L443 |
| Settings reply (`04 F3`) | Status, then `len id value` records | OpenXia `feature-capture-findings.md` L58-L62 |
| Setting report (`C7 F4`) | `len id value` | OpenXia `feature-capture-findings.md` L192-L193 |

The model comes from the vendor and product id in the target info, in BudsLink's table. Earbuds whose ids are in no
table show their batteries and nothing else. A level above 100 is an invalid value, and `FF` is "not reported", never
0%.

Which settings a model reads follows BudsLink's model files: noise control on the 3 Pro, 5 Pro, 6 Pro, 8 Lite and 8 Pro;
the equalizer preset on the 5 Pro, 6 Pro, 6 Play, 8 Lite and 8 Pro; low latency on the 5 Pro, 6 Pro and 6 Play; the
gestures on the 6 Play. Every other model reads battery and firmware only.

## What confirms a write

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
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
- **Models without a capture.** Only the 6 Play and the 6 Lite were seen by a second source. The other 30 models'
  handshake and target info are BudsLink's alone. If some firmware answers differently, `dcx status` shows the
  handshake error or "not reported".
- **Noise control changes.** Left out until a second source confirms how to switch it (`08` attribute 4 or `F2 000B`).
- **One connection.** The earbuds accept one control connection. The Xiaomi Earbuds app must be closed.

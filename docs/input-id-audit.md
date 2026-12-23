# USB ids and commands of mice and keyboards

Mice and keyboards that `dc_protocol::input` asks for their battery, by their own receiver or cable. Nothing
here changes a device. Every command has two independent sources, one of them from a real device; they are
stored beside it in the code (`SENT` in `crates/dc-protocol/src/input/<family>/mod.rs`). Facts only: no code was
taken from any source.

## Rules for an entry

- One line per USB id. Both the cable and the receiver id where a device has both.
- The id, the transaction id (or its counterpart) and the interface each come from a source named here, with
  its commit.
- "Real device" says who saw it work, or "no": then it is known from source code only. The app shows
  such a device's battery only when its answer passes every check.
- A device that no source lists is not added by guessing from its neighbours.

## Razer

Sources: **O** openrazer/openrazer d2ef6275, `driver/razermouse_driver.c`, `razermouse_driver.h`; **S**
gh123man/OpenSnek 9fc182bc, `docs/protocol/USB_PROTOCOL.md`; **B** whisperers26/BatteryInfo a79bf2d,
`docs/protocols/razer.md`.

| Id | Device | By | Transaction id | Wait | Sources | Real device |
|---|---|---|---|---|---|---|
| 1532:00AA | Basilisk V3 Pro | cable | 1F | 31 ms | O, S | S, 2026-03-25 |
| 1532:00AB | Basilisk V3 Pro | receiver | 1F | 31 ms | O, S | S |

The answer when the mouse sleeps (status 04) and the scale of the level are from **B**, logged on a Basilisk
V3 Pro 35K.

### Keyboards

Sources, with the commit read:

- **O** openrazer/openrazer d2ef6275, `driver/razerkbd_driver.c`: interface and wait in
  `razer_get_report_params` (L345), transaction id in `razer_attr_read_charge_level` (L739) and
  `razer_attr_read_charge_status` (L790). Both ask 07:80 and 07:84 (`razerchromacommon.c` L1057-L1070), the
  commands of the mice. No keyboard here uses another.
- **P** openrazer pull request 2700, not merged, 863fad42, same file (L405 and its charge functions). Only 02C9.
- **R** CalcProgrammer1/OpenRGB a4d6ce27, `Controllers/RazerController/RazerControllerDetect.cpp` L264-L292:
  interface and top-level usage. `RazerDevices.cpp`: the transaction id of its lighting commands.
- **H** HeyOkay/HaloBattery ee15d11b, `docs/protocols.md` L2049-L2057, and for 02C9
  `tests/HaloBattery.Tests/Golden/RazerMainAdapters.cs` L285-L292 (the collections from a user's report).
- **M** SorcRR/MacRazer 209e5636, `Sources/MacRazer/RazerAccessories.swift` L120-L136.
- **W** krisgfx9/Wireless-Device-Battery-Monitor c745b8f8, `docs/razer_hyperspeed.md`, "Verification".
- **I** https://github.com/openrazer/openrazer/issues/3022 (read 2026-12-23).

"Interface" is the interface number and its top-level usage. "Id confirmed" says whether a source that did not
take it from openrazer saw or uses the same transaction id. Tables that copy openrazer do not count.
No report descriptor of any of these keyboards was read. So it is not verified that the listed interface has a
90-byte feature report without number. If it has none, the keyboard is not found; nothing is sent.

| Id | Device | By | Transaction id | Wait | Interface | Sources | Id confirmed | Real device (battery) |
|---|---|---|---|---|---|---|---|---|
| 1532:025A | BlackWidow V3 Pro | cable | 3F | 1 ms | 2, 0001:0002 | O, R | R (lighting) | no |
| 1532:0258 | BlackWidow V3 Mini HyperSpeed | cable | 1F | 1 ms | 3, 000C:0001 | O, R | R (lighting) | no |
| 1532:0271 | BlackWidow V3 Mini HyperSpeed | receiver | 9F | 5 ms | 3, 000C:0001 | O, R | R (lighting) | no |
| 1532:0292 | DeathStalker V2 Pro | cable | 1F | 1 ms | 3, 000C:0001 | O, R | no (R lights it with 9F) | no |
| 1532:0290 | DeathStalker V2 Pro | receiver | 9F | 5 ms | 2, 0001:0002 | O, R, I | I | I, 2026-12-13 |
| 1532:0298 | DeathStalker V2 Pro Tenkeyless | cable | 1F | 1 ms | 3, 000C:0001 | O, R, M | M | M, firmware 1.7, 2026-12-18 |
| 1532:0296 | DeathStalker V2 Pro Tenkeyless | receiver | 9F | 5 ms | 2, 0001:0002 | O, R, H | H | H |
| 1532:02D7 | BlackWidow V4 Tenkeyless HyperSpeed | cable | 1F | 1 ms | 3, 000C:0001 | O, R | R (lighting) | no |
| 1532:02D5 | BlackWidow V4 Tenkeyless HyperSpeed | receiver | 9F | 5 ms | 2, 0001:0002 | O, R, W | W | W |
| 1532:02D4 | BlackWidow V4 Low-profile Tenkeyless HyperSpeed | cable | 1F | 1 ms | 3, 000C:0001 | O, R | R (lighting) | no |
| 1532:02D2 | BlackWidow V4 Low-profile Tenkeyless HyperSpeed | receiver | 9F | 5 ms | 2, 0001:0002 | O, R | R (lighting) | no |
| 1532:02C9 | BlackWidow V4 Low-profile HyperSpeed | receiver | 9F | 5 ms | 2, 0001:0002 | P, H | H | H |

Notes:

- openrazer itself uses other transaction ids for lighting than for the battery, so a lighting id that differs
  (0292, and 025C below) is not proof that the battery id is wrong.
- M reports that 0296 also answers FF. We send 9F (O, H).
- W read 02D5 through a receiver shared with a mouse, on Windows.

Left out:

| Id | Device | Why |
|---|---|---|
| 1532:025C | BlackWidow V3 Pro, receiver | O asks interface 2, R opens interface 3 (000C:0001): the sources disagree. |
| 1532:02B9, 02BA | BlackWidow V4 Mini HyperSpeed | O and H give interface 3; no source gives its usage. |
| 1532:02CD | Joro, cable | O and M give the id and 1F; no source gives its usage. |
| 1532:02CC | BlackWidow V4 Low-profile HyperSpeed, cable | P and H give interface 3; no source gives its usage. |
| 1532:02C2, 02C4 | Pro Type Ergo | Only H lists it; not in openrazer; no source gives its usage. |
| 1532:02B4 | BlackWidow V4 Pro 75%, receiver | No source read asks its battery. |

Bluetooth ids are not listed. Neither are keyboards without a battery, such as the BlackWidow V3 TKL (0A24).

## RongYuan (MonsGeek, Akko and others)

Sources, all read 2026-12-23: **F** dniminenn/sharkfin 5402ec28, `docs/PROTOCOL.md`, `receiver.rs`,
`data/devices.json`; **M** echtzeit-solutions/monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md`,
`data/devices.json` (no licence: facts only); **W** krisgfx9/Wireless-Device-Battery-Monitor c745b8f8,
`src/drivers/rongyuan.cpp`; **T** qu1ncky/BatteryTray 6df64dd7, `src/providers/rongyuan.rs`; **X**
youmikk/X-Battery 7eec9f8e, `src/backends/readonly_table.rs`.

Interface 2, usage FFFF:0002, 64-byte feature report without number (F, M, W). Byte 7 of a request is FF minus
the sum of bytes 0 to 6 (F, M).

### Receivers

| Id | Listed as | Id from | Real device |
|---|---|---|---|
| 38EE:0000, 0002, 0004, 0039 | MonsGeek or Akko keyboard | T, W | no |
| 3151:4011 | RongYuan keyboard | T, W, X | F |
| 3151:402D | RongYuan mouse | T, W | T, W (Attack Shark R3, AJ179 Pro) |
| 3151:5038 | MonsGeek keyboard | T, W, M | W |

W and T took their lists from the makers' web drivers, so they are one origin for an id they alone give.

### Commands

| Command | What | Sources |
|---|---|---|
| F7 | receiver status | F (real), M |
| F6 0A | send the next command to the keyboard | F (real), W |
| 8F | model id, a u32 little-endian after the echoed 8F | F (real), M |
| FC | fetch the answer | F (real), M |

The status reply, without the report number: answer waiting, keyboard %, mouse %, keyboard offline, mouse
offline, receiver ready, paired (1 keyboard, 2 mouse, 3 both). The meaning of the last byte is from F and X. A
slot that is not paired is not shown. A level of an offline device, or outside 1 to 100, is not used.

F6, 8F and FC send a question through the receiver. None writes a setting: F6 only picks the paired device
(F, W; M reads it as a byte kept in the receiver). We pick only the keyboard. No source says whether the choice
survives unplugging the receiver. A receiver keeps one answer at a time (M), so a maker's app that asks at the
same moment can lose its answer.

### Not supported

- **A keyboard on its cable, 38EE:0040 included.** M and F (`data/devices.json`) give 38EE:0040 as the USB id
  of a keyboard itself (MonsGeek M1 V5 TMR, Akko MOD007 PC HE and others), and no source lists it as a receiver.
  F says a keyboard has no battery command of its own. M names a command 83 for it, but its own command table
  and F give 83 as the report rate. So nothing is sent to a cable id.
- **Charging.** M reads byte 3 of the status as "charging"; F, W and T read it as "keyboard offline", and W saw
  it on a 3151:5038. We read it as offline and report no charging.
- **Mouse model names.** Only W lists mouse ids, so a mouse is named by its family and is not asked.
- **Other receivers** that T lists (other 3151 products and other vendors): no source used here says which of
  them belong to a keyboard or a mouse.
- **3151:5026** (Attack Shark X82 Pro HE): T reports a level 20 to 30 points too high while its cable charges
  it, and nothing in the reply says that the cable is in.

### Model names

`rongyuan/names.rs`: the ids of Akko, MonsGeek and Attack Shark keyboards for which F and M agree on USB ids,
maker and name. An id that is not there gives the family name.

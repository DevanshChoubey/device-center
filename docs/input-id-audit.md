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

The answer when the mouse sleeps (status 04) and the scale of the level are from **B**, logged on a Basilisk
V3 Pro 35K.

### Mice

Every entry is in **O**, or in the OpenRazer pull request named below. More sources:

- **P** OpenRazer pull requests, not merged when read (2026-12-23): 2904 9c829055 (Naga V3 Pro), 2959 d9bdbf49
  (Basilisk V4 HyperSpeed), 2975 a5b8804f (Basilisk V4 Pro).
- **R** CalcProgrammer1/OpenRGB (gitlab.com) a4d6ce27, `Controllers/RazerController/RazerDevices.cpp` (the
  transaction id there is the one for lighting) and `RazerControllerDetect.cpp` (interface, usage).
- **S** gh123man/OpenSnek 9fc182bc, `docs/DEVICE_SUPPORT.md`, `OpenSnek/Sources/OpenSnekCore/DeviceSupport.swift`,
  `captures/usb/`.
- **B** whisperers26/BatteryInfo a79bf2d, `docs/protocols/razer.md`.
- **K** Tekk-Know/RazerBatteryTaskbar 05132f7, `src/main.js`.
- **M** hsutungyu/razer-mouse-battery-windows 54fb277, `mamba.pyw`.
- **Q** OpenMouse-Project/mouse-protocol da38edb5, `docs/razer-testing.md` L439-L475.
- **V** evren-oct/vigil-watt c97adc38, `docs/hardware/brands/razer.md`.

"Id also in" lists the other sources with the same transaction id. "R says" is a different lighting id: it is
not a second source and does not speak about the battery question. "Usage from: assumed" means that no source
read gives the usage: the mouse usage 01:02 is expected, and if it is wrong the mouse is not found. 2.4 GHz and
cable only; Bluetooth ids are another protocol.

| Id | Device | By | Transaction id | Wait | Interface, usage | Id also in | Usage from | Real device |
|---|---|---|---|---|---|---|---|---|
| 1532:001F | Naga Epic | cable | FF | 1 ms | 0, 01:02 | none | assumed | no |
| 1532:0024 | Mamba 2012 | cable | FF | 1 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0025 | Mamba 2012 | receiver | FF | 1 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0032 | Ouroboros | cable | FF | 1 ms | 0, 01:02 | none | assumed | no |
| 1532:003E | Naga Epic Chroma | cable | FF | 1 ms | 0, 01:02 | R says 1F | R | no |
| 1532:003F | Naga Epic Chroma | receiver | FF | 1 ms | 0, 01:02 | none | assumed | no |
| 1532:0044 | Mamba Chroma | cable | FF | 1 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0045 | Mamba Chroma | receiver | FF | 1 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0059 | Lancehead | cable | 3F | 1 ms | 0, 01:02 | R | R | no |
| 1532:005A | Lancehead | receiver | 3F | 1 ms | 0, 01:02 | R | R | no |
| 1532:0062 | Atheris | receiver | 1F | 400 ms | 0, 01:02 | none | assumed | no |
| 1532:006F | Lancehead Wireless | receiver | 1F | 31 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0070 | Lancehead Wireless | cable | 1F | 31 ms | 0, 01:02 | R says 3F | R | no |
| 1532:0072 | Mamba Wireless | receiver | 3F | 31 ms | 0, 01:02 | M, R | R | M |
| 1532:0073 | Mamba Wireless | cable | 3F | 31 ms | 0, 01:02 | M, R | R | no |
| 1532:0077 | Pro Click | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:007A | Viper Ultimate | cable | 3F | 60 ms | 0, 01:02 | K, Q | assumed | no |
| 1532:007B | Viper Ultimate | receiver | 3F | 60 ms | 0, 01:02 | K, Q | assumed | Q |
| 1532:007C | DeathAdder V2 Pro | cable | 3F | 60 ms | 0, 01:02 | K, R | R | no |
| 1532:007D | DeathAdder V2 Pro | receiver | 3F | 60 ms | 0, 01:02 | K, R | R | no |
| 1532:0080 | Pro Click | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:0086 | Basilisk Ultimate | cable | 1F | 31 ms | 0, 01:02 | K, R | R | no |
| 1532:0088 | Basilisk Ultimate | receiver | 1F | 31 ms | 0, 01:02 | K, R | R | no |
| 1532:008F | Naga Pro | cable | 1F | 1 ms | 0, 01:02 | S, K, R | R | no |
| 1532:0090 | Naga Pro | receiver | 1F | 31 ms | 0, 01:02 | S, K, R | R, S | S |
| 1532:0094 | Orochi V2 | receiver | 1F | 400 ms | 0, 01:02 | none | assumed | no |
| 1532:009A | Pro Click Mini | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:009C | DeathAdder V2 X HyperSpeed | receiver | 1F | 31 ms | 0, 01:02 | K | assumed | no |
| 1532:009E | Viper Mini SE | cable | 1F | 60 ms | 0, 01:02 | none | assumed | no |
| 1532:009F | Viper Mini SE | receiver | 1F | 60 ms | 0, 01:02 | none | assumed | no |
| 1532:00A5 | Viper V2 Pro | cable | 1F | 31 ms | 0, 01:02 | K | assumed | no |
| 1532:00A6 | Viper V2 Pro | receiver | 1F | 31 ms | 0, 01:02 | K | assumed | no |
| 1532:00A7 | Naga V2 Pro | cable | 1F | 31 ms | 0, 01:02 | S, R | R | S |
| 1532:00A8 | Naga V2 Pro | receiver | 1F | 31 ms | 0, 01:02 | S, R | R | S |
| 1532:00AA | Basilisk V3 Pro | cable | 1F | 31 ms | 0, 01:02 | S, K, R | R | S, 2026-03-25 |
| 1532:00AB | Basilisk V3 Pro | receiver | 1F | 31 ms | 0, 01:02 | S, K, R | R | S |
| 1532:00AF | Cobra Pro | cable | 1F | 31 ms | 0, 01:02 | K, R | R | no |
| 1532:00B0 | Cobra Pro | receiver | 1F | 31 ms | 0, 01:02 | K, R | R | no |
| 1532:00B3 | HyperPolling Wireless Dongle | receiver | 1F | 60 ms | 0, 01:02 | K | assumed | no |
| 1532:00B4 | Naga V2 HyperSpeed | receiver | 1F | 31 ms | 0, 01:02 | S | S | S |
| 1532:00B6 | DeathAdder V3 Pro | cable | 1F | 31 ms | 0, 01:02 | K | assumed | no |
| 1532:00B7 | DeathAdder V3 Pro | receiver | 1F | 31 ms | 0, 01:02 | K | assumed | no |
| 1532:00B8 | Viper V3 HyperSpeed | receiver | 1F | 60 ms | 0, 01:02 | none | assumed | no |
| 1532:00B9 | Basilisk V3 X HyperSpeed | receiver | 1F | 31 ms | 0, 01:02 | S, K, R | R, S | S |
| 1532:00BE | DeathAdder V4 Pro | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00BF | DeathAdder V4 Pro | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C0 | Viper V3 Pro | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C1 | Viper V3 Pro | receiver | 1F | 60 ms | 0, 01:02 | none | assumed | no |
| 1532:00C2 | DeathAdder V3 Pro | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C3 | DeathAdder V3 Pro | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C4 | DeathAdder V3 HyperSpeed | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C5 | DeathAdder V3 HyperSpeed | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C7 | Pro Click V2 Vertical Edition | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00C8 | Pro Click V2 Vertical Edition | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00CC | Basilisk V3 Pro 35K | cable | 1F | 31 ms | 0, 01:02 | R | R | no |
| 1532:00CD | Basilisk V3 Pro 35K | receiver | 1F | 31 ms | 0, 01:02 | R | R | no |
| 1532:00D0 | Pro Click V2 | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00D1 | Pro Click V2 | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00D3 | Basilisk Mobile | cable | 1F | 31 ms | 0, 01:02 | S | assumed | S |
| 1532:00D4 | Basilisk Mobile | receiver | 1F | 31 ms | 0, 01:02 | S | assumed | S |
| 1532:00D6 | Basilisk V3 Pro 35K Phantom Green Edition | cable | 1F | 31 ms | 0, 01:02 | S, B, R | R, B | no |
| 1532:00D7 | Basilisk V3 Pro 35K Phantom Green Edition | receiver | 1F | 31 ms | 0, 01:02 | S, B, R | R, B | B |
| 1532:00DA | Cobra HyperSpeed | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00DB | Cobra HyperSpeed | receiver | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00DE | Viper V3 Pro SE | cable | 1F | 31 ms | 0, 01:02 | none | assumed | no |
| 1532:00DF | Viper V3 Pro SE | receiver | 1F | 60 ms | 0, 01:02 | none | assumed | no |
| 1532:00E0 | Orochi V2 2026 | receiver | 1F | 400 ms | 0, 01:02 | none | assumed | no |
| 1532:00E2 | Basilisk V4 Pro | cable | 1F | 60 ms | 3, 0C:01 | R | R | no |
| 1532:00E3 | Basilisk V4 Pro | receiver | 1F | 60 ms | 3, 0C:01 | R | R | no |
| 1532:00E5 | Viper V4 Pro | cable | 1F | 60 ms | 3, 0C:01 | V | V | V |
| 1532:00E6 | Viper V4 Pro | receiver | 1F | 60 ms | 3, 0C:01 | V | V | V |
| 1532:00E7 | Naga V3 Pro | cable | 1F | 31 ms | 0, 01:03 | S, R | R | S |
| 1532:00E8 | Naga V3 Pro | receiver | 1F | 100 ms | 3, 01:03 | S, R | R | S |
| 1532:00EA | Basilisk V4 HyperSpeed | receiver | 1F | 31 ms | 3, 01:03 | S | S | S |

Not certain:

- 007A, 007B: **O** sends FF. A report from a real 007B in **Q** read its battery with 3F, with 1F silent, and did not try
  FF; **K** has 3F too. So 3F is sent. 007A is not reported on.
- 00E2, 00E3: **P** 2975 waits 31 ms; a reading in OpenRazer issue 2958, as copied by
  xzeldon/razer-battery-report 58f7c7f, waits 59.9 ms. The longer wait is used.
- 00E7: **O** and **P** send the cable's report to interface 0; **R** gives the usage 01:03 and no interface.
- 00EA: the interface is from **P** 2959, the usage from a macOS capture in **S** that names no interface.

Left out:

| Id | Device | Why |
|---|---|---|
| 1532:0083 | Basilisk X HyperSpeed | Transaction id: **O** FF; **K** 1F |
| 1532:00EB | Basilisk V4 HyperSpeed, cable | No source gives its usage, and its receiver is not on the mouse usage |
| 1532:00EF, 00F0 | DeathAdder V4 Pro Carbon Fiber Edition | Not in **O**; no source saw it answer a transaction id |
| 1532:0095 | Orochi V2, Bluetooth | Another protocol |

Mice for which **O** offers no charging status (0062, 0094, 009C, 00B4, 00B8, 00B9, 00D3, 00D4, 00E0) are not asked
whether they charge: most run on a replaceable battery. The app then says nothing about charging.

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

## Logitech

HID++ 2.0: name, kind, battery and settings. Code: `crates/dc-protocol/src/input/logitech/`. Sources, all read
2026-12-23:

- **S** pwr-Solaar/Solaar e7304c4c: `lib/logitech_receiver/base_usb.py`, `base.py`, `descriptors.py`, `hidpp20.py`,
  and `docs/devices/` (output of real devices).
- **K** torvalds/linux 204d9a62: `drivers/hid/hid-logitech-hidpp.c`, `hid-logitech-dj.c`, `hid-ids.h`,
  `hid-core.c`.
- **R** libratbag/libratbag f77322f9: `src/hidpp20.c`, `data/devices/`. It shares an author with K's HID++ code.
- **B** SuchAFuriousDeath/bolt-uhid 7d836c6f: README run on a real Bolt receiver with an MX Keys S.

Nothing was tried on a device by us. No report descriptor was read.

### Receivers

USB interface 2 (S `base_usb.py`), collection FF00:0001, output reports 0x10 (6 bytes) and 0x11 (19 bytes). If an
interface has no such collection or reports, the receiver is not found and nothing is sent.

| Id | Receiver | Ids from | `logitech-djreceiver` |
|---|---|---|---|
| 046D:C52B, C532 | Unifying | S, K | yes |
| 046D:C539, C53A, C53F, C541, C545, C547, C54D | Lightspeed | S, K | yes |
| 046D:C548 | Bolt | S, K | no |

Slots 1 to 6 are asked, each with one ping. A receiver answers for an empty slot (error 08: not listed) and for a
device that sleeps or is off (09, 04: shown as off, asked nothing more). The split between 08 and 09 is from S
only (`base.py`). A device keeps its name while it sleeps; one that never answered has the receiver's name.

### Cabled devices

Id in K's `hidpp_devices` list; interface 2 from S (`descriptors.py`, `base.py` L170-L173). Collection FF00:0001 is
assumed. No source used here saw these USB ids on a real device.

046D:C081 G900, C082 G403 Wireless, C086 G903, C087 G703, C088 G Pro Wireless, C08A MX Vertical, C08D G502
Lightspeed, C090 G703 Hero, C091 G903 Hero, C094 G Pro X Superlight, C343 G915 TKL (keyboard).

### Linux: the kernel's part

The kernel's `hid-logitech-hidpp` already gives the batteries of most of these, and the app lists the system's
entries. Decided from `sysfs` at run time, not from a kernel version (`dc_transport::input`):

| Device | Opened by us | Battery from |
|---|---|---|
| Unifying receiver run by `logitech-djreceiver` | no, and the udev rule gives no access | the system |
| Lightspeed receiver run by that driver | yes, for names and settings | the system |
| Cabled device with a `power_supply` entry | yes, for settings | the system |
| Bolt, and receivers and devices without those drivers | yes | us |

A Unifying receiver is left alone because the driver switches it, and only it, to a mode in which what is typed
arrives as input reports on the interface we would read (K `hid-logitech-dj.c`, `logi_dj_recv_switch_to_dj_mode`
for `recvr_type_dj`, and `logi_dj_raw_event`; they reach `hidraw`, K `hid-core.c`). So its devices have **no
settings on Linux**.

Where the system reads the battery we ask no battery, list only devices that said their name, and show one entry
with the system's battery (`dc_api::input_devices::beside`, by name and kind; if that does not match, both are
listed). Where we read it, our entry is never merged with a system entry of the same name: it can be the same
model over Bluetooth. A device the kernel handles but reads no battery from shows none.

### Commands

Software id 0x0C. An answer is taken only when report length, device index, feature index, function and software
id match, and for a ping the mark byte. The index of a feature is looked up first (root function 0).

| Command | What | Real device | Second source |
|---|---|---|---|
| root f1 | ping, protocol version | S dump MX Keys S | K |
| root f0 | index of 0005, 1000 or 1004 | S dump MX Keys S | K |
| 0005 f0, f1 | name | S dump MX Keys S | K |
| 0005 f2 | kind | S dump MX Keys S | B |
| 1000 f0 | level, status | S dump MX Master 3 | K |
| 1004 f0 | whether it has a percentage | B | K |
| 1004 f1 | percentage, charging | S dump MX Keys S | K |

The dumps are decoded output, not captured bytes: they show that the device has the feature and answers it.

A level of 0 or above 100 is not known, never shown as 0%. 1000 is tried before 1004, as K does. 1004 charging
values 2 and 4 say nothing (the sources disagree). A device with levels only shows no level.

**Limit of the guard.** A report carries a feature's index, not its id. So a report to a feature is checked against
the commands of the feature named beside it (`Frame::logitech`), with their functions and values, and an index of
at most 0x3F (so no receiver register command can be built). At the root only the listed features are looked up.
That an index belongs to the named feature is up to the conversation, which uses only what the device answered to
the lookup.

### Settings

| Setting | Feature | Read | Write | Real device | Code source |
|---|---|---|---|---|---|
| Whether onboard profiles are on | 8100 | f2 | never | S dump G502 LS | R |
| Resolution | 2201 | f1 list, f2 | f3 | S dump G502 LS | R |
| Report rate | 8060 | f0 list, f1 | f2 | S dump G502 LS | R |
| Wheel: steps or free | 2110; 2111 | f0; f1 | f1; f2 | S dumps MX Master 3S, MX Anywhere 3 | logiops |
| Light effect | 8070 | f0, f1, f2, f14 | f3 | S dumps G733, G502 LS | R |

**logiops**: PixlOne/logiops d3a6685e, `src/logid/backend/hidpp20/features/SmartShift.cpp`, GPL-3.0, read
2026-12-23. The dumps are decoded text: they show the value the device gave, and that S set it.

What a device offers is built from what it says:

- **Resolution:** the sensor's list (first sensor). An uneven list can only be read.
- **Report rate:** the rates of its mask, 1 to 8 ms.
- **Onboard profiles on** (or not known): resolution and rate are read only. They are never switched or written.
- **Wheel:** only the mode byte is written; the other two are 0, "leave as it is". It is the same meaning as
  `WheelMode`. The speed at which a fast turn frees the wheel is left alone.
- **Lights:** the main zone and the logo; effects off, static, breathing, spectrum. **S** sends an effect's index
  in the zone, **R** its id, so an effect is offered only where the two are equal. A light can be changed only on a
  device without onboard profiles (R writes them into the profile otherwise). The last byte is 0: not stored (S;
  R writes 1, to flash). Period: the one the device names, else 5 s. No speed is chosen.

**Power cycle.** None of these is known to be kept. S sets resolution, rate and wheel again when a device comes
back, which says they are lost. Lights are sent as not stored. The interface should say that a change may be gone
after the device was switched off.

A change is sent once. The value shown is what the device says when asked again.

### Left out

| What | Why |
|---|---|
| 046D:C53D, C543 | One source each (S; K) |
| Nano receivers (C52F, C534 and others), 27 MHz receivers | Not asked for in this step; on Linux the kernel runs C52F and C534 |
| 046D:C095, C098, C09A, C09B (cabled) | No source gives their interface |
| Cabled devices not in K's list | One source for the id, or no battery |
| Bluetooth devices | Another path; the system lists their batteries |
| HID++ 1.0 registers (old devices) | Not in this step: listed as there, without a level |
| 0x1001, 0x1F20 (voltage) | No percentage from the device |
| 0x2202 (extended resolution), 0x8061 (extended rate) | One source (S) |
| 0x8040 brightness, 0x1982 keyboard backlight, 0x1990 | One source (S) |
| 0x8071 lights | To write, the program takes the lights over, and there is no read-back |
| 0x2121 fine wheel | Not the meaning of `WheelMode`; the kernel sets it |
| SmartReel on or off (the "never free" value) | One source (S) |
| Firmware, reset, change host, key changes, pairing, register writes | Never; on `NEVER_SENT` |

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

## SteelSeries

Vendor `1038`. Wireless mice by their own receiver: battery only, no setting is read or changed. Read 2026-12-23; nothing was tried on hardware by
us. Research: `docs/research/input/steelseries.md`.

Short names: R = flozz/rivalcfg `189ff05f` (WTFPL). G = gort818/aerox3-wireless `aa1020d4` (own captures, no
licence). M = WilliamWinterDev/mouseforge `049f45a0` (MIT). H = HeyOkay/HaloBattery `ee15d11b` (GPL-3.0). C =
galdorork/ratcommander-linux `28793474` (GPL-3.0).

### Receivers

| USB id | Model | Interface | Sources |
| --- | --- | --- | --- |
| 1838 | Aerox 3 Wireless | 3, usage FFC0:0001 | R (`devices/aerox3_wireless_wireless.py` 21-34), G (`aerox3-wireless.txt` 123-128, 151; real) |
| 1858 | Aerox 9 Wireless | 3, usage FFC0:0001 | R (`devices/aerox9_wireless_wireless.py` 23-32), M (`docs/PROTOCOL.md` 13, 45: captures of the maker's app; real), H (`docs/protocols.md` 1535) and C (`docs/HARDWARE-RESULTS.md` 52-54) read a level on the mouse |

### Command

Output report 0, 64 bytes: `D2`, zeros. The answer is an input report of 64 bytes.

| Answer | Meaning |
| --- | --- |
| `D2 v` | `v` without bit 7 is a step: 1 to 21 is `(v - 1) * 5` percent. 0: no answer. Above 21: no level |
| `40 FF ..` | the mouse is asleep, off or out of reach. It can come just before the answer |
| other | another program's traffic: not taken |

A silent question is asked again, three times in all. Bit 7 is "charging" by R. It was not seen through these two
receivers, so no charging state is reported.

### Never sent

Restore defaults (`91`, `D1`: they look like reads, and are said to wipe the settings and write the memory),
save (`09`, `11`, `51`), pairing (`01`, `71`, `73`), factory reset (`1B`), receiver restart (`41`), firmware version
(`90`, `D0`). The guard lets through only the one `D2` report.

### Not supported

- **Other ids** (the cables, Aerox 5, the CS2 and WoW editions, Prime, Aerox 3 Gen 2, Rival 3 Wireless Gen 2,
  Rival 650): one origin. Every other project found that reads them took the command from R; some ran it on a real
  mouse, which does not add a source.
- **Rival 3 Wireless (1830):** the only second source says it took its commands from the maker's device description.
- **Keyboards:** one origin.
- **Settings and lights:** no setting of these mice can be asked for by two independent sources, so no value is
  shown and nothing is changed. What a write without confirmation would allow is in
  `docs/research/input/steelseries.md`.

## Corsair

Vendor `1B1C`. Wireless mice and keyboards by a receiver that speaks "Bragi": battery and settings, read only. Read 2026-12-23; nothing
was tried on hardware by us. Research: `docs/research/input/corsair.md`.

Short names: K = ckb-next/ckb-next `e22eaf2f` (GPL-2.0). O = jurkovic-nikola/OpenLinkHub `b0c181ed` (GPL-3.0). H =
HeyOkay/HaloBattery `ee15d11b` (GPL-3.0, user reports from real devices). W = itayavra/batterywatch `6defd151`
(GPL-3.0, captured replies; built on K and O). P = OpenMouse-Project/mouse-protocol `da38edb5` (AGPL-3.0, own
captures).

### Receivers

All on interface 1, usage FF42:0001, reports of 64 bytes without a number.

| USB id | Sold with | Sources |
| --- | --- | --- |
| 1B7F | Dark Core RGB Pro SE | K (`src/daemon/usb.h` 171-172), O (`src/devices/devices.go` 913), H (`docs/protocols.md` 610; real) |
| 1BA6 | M65 RGB Ultra Wireless and others | K (`usb.h` 188), O (`devices.go` 914), H (`protocols.md` 622; real) |
| 1B62 | K57 RGB Wireless | K (`usb.h` 51), W (`contents/bin/tests/test_read_hid_devices.py` 360-383; real). O knows the keyboard behind a receiver (`src/devices/slipstream/slipstream.go`, case 7022) |

A receiver can be paired with another device, so it is listed as "Corsair wireless device" and the device's own
product id names it.

### Commands

`TT 02 PP`, zeros. `TT` 08 is the receiver, 09 the device in its first place. The answer is `SS 02 ST v0 v1`: who
answers, a status (0 is a value) and the value, low byte first. It does not name the property.

| Sent | Reads | Sources |
| --- | --- | --- |
| `09 02 12` | the device's product id | K (`bragi_proto.h` 42), P (`captures/corsair-ironclaw-rgb-wireless/README.md` 24-30; real) |
| `09 02 0F` | level, tenths of a percent | K (`bragi_proto.h` 43), O (`slipstream.go` 1198-1207), H (610; real) |
| `08 02 36` | the places in use, one bit each; asked only when the device is silent | K (`bragi_proto.h` 57, `device_bragi.c` 269-275), W (374-383; real) |

The level is taken when two readings are within 1 percent, at most three readings. Under 1 percent and above 100 is
no level. No charging state: it was not seen through 1B7F, and these receivers were not seen to say "charging".

### Settings, all read only

Asked as `09 02 PP`, each until two answers agree, at most three times. A status other than 0 means the device
does not have it, and it is not shown. M = `captures/corsair-scimitar-elite-wireless-se/sweeps.txt` of P; I =
`captures/corsair-ironclaw-rgb-wireless/README.md` of P.

| `PP` | Setting | Values | Sources |
| --- | --- | --- | --- |
| `01` | report rate | codes 1 to 6 are 125 to 4000 Hz; 7 is refused, the sources disagree | K (`bragi_proto.h` 17), O (`slipstreamV2.go` 133-139), M 27 (real) |
| `02` | brightness | 0 to 1000, shown in percent | K (`bragi_proto.h` 18, `led_bragi.c` 108-111), O (`k65plusWU.go` 134), M 30 (real) |
| `21`, `22` | resolution | DPI, 100 to 36000 believed | K (`bragi_proto.h` 27-28), O (`m65rgbultraWU.go` 165-168), I 13-30 (real) |

**Why nothing is changed:** every write a source shows is made in software mode, in which the device no longer
behaves as set on board and its buttons can stop working. On the one mouse where it was tried, hardware mode
refused a write with status 3 (I 29-30). The mode is never switched.

Not read: DPI stages and light effects are stored in the device's memory, which is opened only in software mode.
The sleep timer (`0E`, `37`) has one origin. Angle snapping and lift height have no setting here to show them.

### Product ids

| Id | Name | Sources |
| --- | --- | --- |
| 1B4C | Ironclaw RGB Wireless | K (`usb.h`), O (`devices.go`) |
| 1B5E | Harpoon RGB Wireless | K, O |
| 1B6E | K57 RGB Wireless | K, O |
| 1B7E | Dark Core RGB Pro SE | K, O |
| 1B80 | Dark Core RGB Pro | K, O |
| 1BB5 | M65 RGB Ultra Wireless | O, H (622; real) |
| 2B22 | Scimitar Elite Wireless SE | O, P (`captures/corsair-scimitar-elite-wireless-se`; real) |

### Never sent

Mode switch (`01 03`), any other set (`01 ..`), opening, writing and closing the device's memory (`0D`, `06`, `07`,
`05`: profiles, lights, pairing keys). No firmware update command is known. The guard lets through only the
reads above.

### Not supported

- **Sabre v2 Pro (2B2A).** Two sources agree on its level. Its interface 1 also carries media and system keys
  (Evilchuck666/SabreBat `e44e4f9c`, `TECHNICAL_GUIDE.md`), so it is not opened.
- **Places 2 to 7** of a receiver: no record of a real device in one on these three.
- **Cables.** Ironclaw RGB Wireless (1B4C) is reported to say 100 percent whatever its charge (H 633). The other
  cables have one origin or no record from a real device.
- **Other receivers** (1BDC, 2B00, 1B65, 1B66, 1B81, 2B1B, 2B42 and the rest): one origin for the id, or no record
  from a real device.
- **Older "NXP" mice:** the sources disagree on the level.

# USB ids and commands of mice and keyboards

Mice and keyboards that `dc_protocol::input` asks for their battery, by their own receiver or cable, and those whose
settings it reads and changes. Every command has two independent sources, one of them from a real device (weaker for the questions of VIA,
see there); they are stored beside it in the code (`SENT` in `crates/dc-protocol/src/input/<family>/`), with whether it changes the
device. Facts only: no code was taken from any source.

What buttons and keys do, with its commands (Razer `02/8C`, `02/0C`, `02/8D`, `02/0D`; RongYuan `8A`, `E5`, `0A`, `65`), its models and its
sources, is in `docs/research/input/remapping.md`.

## When something can be changed

Decided by the owner on 2026-12-25, for every kind of device: "if we have some official app or official docs then that is also act as
a source, the only way we need two is when there is nothing official". It replaces "two separate sources" of 2026-12-24, here and in
`docs/research/input/`. Full text: H2 in `docs/engineering-rules.md`.

- **One official source is enough:** the maker's own app, its data files, documents, published source code or firmware. A published
  reading of the maker's app counts when it names the app and the place in it (file, table, class or constant), or is the
  maker's data file itself. It says that this model has the setting, and the command and its values, for this model or for the
  protocol the app uses for it.
- **Two separate sources that say the same, only where nothing official exists.** They must not come from each other. They agree on the
  command, its bytes and its limits, for that model or for the family that the model demonstrably belongs to.
- One ordinary source, or two that disagree: read only, or not shown. Two readings of the same app that disagree: closed until settled.
- **Known not to work, or known to do harm, on a model:** stays closed there, whatever the sources say. A real device beats the official
  source.
- Each entry says in the code and here which kind its source is. A test fails for an entry with neither.
- The device must answer the reading of the same thing in the expected form first. Without that nothing is written.
- Every change is read back. What was not confirmed is not shown as done.
- Buttons and keys, and all that is stored in the device: a backup of the whole map comes first, it can be put back, and the
  left and right mouse buttons and Fn are not written.
- A model on which nobody was seen to do it says so on its page and in `dcx`.
- `NEVER_SENT` (firmware, reset, pairing, serial numbers and the like) is not touched by this rule.

**Ready sets for games** (2026-12-29, `api/input_devices/ready.rs`): three sets of depths and rapid trigger for keyboards with magnetic keys. They send nothing of their own: only the changes of depth, rapid trigger and its distances that are listed below for each maker,
each read back. The numbers (0.8, 1.0 and 2.6 mm; 0.3 and 0.5 mm) are our own reasoning, written down in `design/mock/NOTES.md`; no maker's are used. A key that could not get its old value back is left out.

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
| 1532:0083 | Basilisk X HyperSpeed | receiver | FF | 31 ms | 0, 01:02 | MacRazer | assumed | MacRazer b41e6343, `RazerDevices.swift` L476-L480 |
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
- 0083: **K** has 1F. **O** sends FF, and an owner's test in MacRazer passed with FF.
- 00EA: the interface is from **P** 2959, the usage from a macOS capture in **S** that names no interface.

Left out:

| Id | Device | Why |
|---|---|---|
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

## Razer settings

Mice and keyboards. Read 2026-12-23; RT, FN, FR, OM and the untried changes 2026-12-24. The commands and two sources for each are in
`SENT` in `crates/dc-protocol/src/input/razer/lists.rs`; what each model has is in `has.rs` beside it. Nothing here was
tried on a device by us.

Sources, besides **O**, **S** and **P** above:

- **H** bhattyash32/razer-basilisk-v3-pro 67d6a782, `probe/PHASE1.md`, `PHASE2.md`, `PHASE3.md`: a Basilisk V3 Pro on its
  receiver, 2026-12-05. Every change was read back.
- **U** justinthevoid/uncoil 18c6b69f, `docs/PROTOCOL.md`: a Basilisk V3 Pro, 2026-10-07.
- **F** freddirty/basilisk-profiler 3257c3ef, `docs/basilisk-v3-pro-protocol.md`, `data/`: USB captures of the maker's
  app with a Basilisk V3 Pro on a Mouse Dock Pro, 2026-11-01.
- **G** geezmolycos/razerqdhid 4363a883, `public/py/qdrazer/device.py`: captures of a wired Basilisk V3.
- **Z** cemozkeser/rz3 0d5ef35c, `docs/PROTOCOL.md`: a Basilisk V3 Pro 35K. Only what it measured on the mouse.
- **C** shreyk273/basilisk-v3-pro-ctl 84334754, `basiliskctl/razer.py`, `docs/protocol-notes.md`: a Basilisk V3 Pro 35K
  on its cable.

- **A** tactical-snacks/razbaswin f31b3d51, `docs/PROTOCOL.md`: a wired Basilisk V3. Every change was read back.
- **M** SorcRR/MacRazer b41e6343, `Sources/MacRazer/RazerDevices.swift`: notes of tests by owners, with firmware and date. The
  test (`DeviceTest.swift` L975-L1300) sets another resolution and polling rate, reads each back and puts the old one back; it
  dims every light, turns it red, asks the owner what they saw, and puts everything back. It only reads the DPI stages.
- **E** the same project, `RazerAccessories.swift`: the same for the lights of keyboards.
- **I** immortalbob/razer-peripherals-protocol 5813fa91: captures of the maker's app, and own tests, with a DeathAdder V2 and a
  Huntsman V2.
- **B** infinityInfinite/secbird 9353e237, `crates/secbird-core/devices.json`: notes of owners' reports. The reports themselves are
  on web pages that could not be opened, so only what this file says is used.
- **R** CalcProgrammer1/OpenRGB a4d6ce27, as above.
- **RT** Couiz/rztray 6518c4db (MIT), `crates/rzproto/src/catalog/`, `docs/protocol.md`: what each model has, taken from the maker's
  own product files, and tried by its author on a Viper V4 Pro and a BlackWidow V3 Pro. It does not take its list from O: where O has
  a mistake or a gap it differs, and it names every model by the maker's own data.
- **FN** MatthewSaintBull/freenapse 29577169, `FEATURES.md`: written and read back by the owners it names.
- **FR** JSa25/FreeRazer 8d42e801, `razer_switch.py`: a DeathAdder V2 Pro on its receiver and a Viper V4 Pro.
- **OM** OpenMouse-Project/mouse-protocol da38edb5, `docs/razer-testing.md`, `src/razer/devices.ts`: tests by owners. Its transaction ids are from O and count
  only where a test is told.

O is counted as program code only. S, H, U, A, M and I took the layout of the report from O; what they saw on a mouse is their own.

### Commands

| Ask | Change | Setting | Arguments | Limits sent | Seen on a Basilisk V3 Pro |
|---|---|---|---|---|---|
| 05:84 | 05:04 | profile in use | the answer and the change: number 1 to 5 | one of the list below | S, F; U read it |
| 00:81 | never | firmware, only where something can be tried | answer: its two numbers | | O `razerchromacommon.c`, S `PARITY.md` L77 |
| 05:81 | never | profiles it has | answer: the most there can be (of a keyboard: how many there are), then the number of each | | S, F, H |
| 04:85 | 04:05 | resolution now | profile, X, Y (2 bytes each, high first), 0, 0 | 100 to the model's highest | H, U, S |
| 04:86 | 04:06 | DPI stages | profile, active number, count, then per stage: number, X, Y, 0, 0 | 1 to 5 stages | H, U, F |
| 00:85 | 00:05 | polling rate | 1, 2 or 8 for 1000, 500, 125 Hz | those three | H, U |
| 00:C0 | 00:40 | polling rate, newer mice and keyboards | 0 and then 1, then 1, 2, 4, 8, 10, 20 or 40 for 8000, 4000, 2000, 1000, 500, 250, 125 Hz; the answer has it in the second byte | those seven | not on this one: I (Huntsman V2), M |
| 00:8E | 00:0E | polling rate, Basilisk V4 HyperSpeed receiver | profile, then as 00:85 | those three | not on this one: S, M |
| 07:83 | 07:03 | sleep time | seconds, 2 bytes, high first | 60 to 900, whole minutes; 02C9 alone 900 to 3600 | H |
| 07:88 | never | whether a keyboard sleeps at all | answer: 0, then 0 or 1 | | not on this one: B (issue 37, a real 0290), RT `protocol.md` L281 |
| 02:94 | 02:14 | scroll wheel | profile, 0 steps or 1 free | 0, 1 | U; H read it |
| 02:96 | 02:16 | wheel acceleration | profile, 0 or 1 | 0, 1 | F saw the maker's app send it and the mouse accept it; H read it |
| 02:97 | 02:17 | smart reel | profile, 0 or 1 | 0, 1 | H, U |
| 15:80 | 15:00 | wheel stage, Naga V2 Pro alone | profile, stage from 1 | 1 to 6, profile 1 alone | not on this one: RTX, RZX |
| 02:B0 | 02:30 | wheel with three modes, Naga V3 Pro alone | profile, 0 steps, 1 free, 2 fine steps | 0 to 2, profile 1 alone | not on this one: below, "Added 2026-12-28" |
| 0B:94 | 0B:14 | rotation of the sensor, Viper V3 Pro and V4 Pro | 1, 0 or 1, degrees as a signed byte | -44 to 44; 0 is sent as off | the same |
| 0B:90 | 0B:10 | dynamic sensitivity, the same | 1, 0 or 1 | 0, 1 | the same |
| 0B:91 | 0B:11 | its curve, the same | 1, 0 classic, 1 natural, 2 jump | 0 to 2 | the same |
| 07:95 | 07:15 | three lamps of the receiver, Viper V4 Pro alone | one byte for each: 0 off, 1 battery, 2 connection, 3 polling rate, 4 DPI stage | 0 to 4 | the same |
| 17:83 | 17:03 | small screen, BlackWidow V4 Pro 75% alone | percent | 0 to 100 | the same |
| 02:A0 | 02:20 | rapid trigger all the way, Huntsman V3 with analog keys | profile 0 alone, 0 or 1 | 0, 1 | not on this one: below, "Analog keys" |
| 0F:84 | 0F:04 | brightness | profile, light, 0 to 255 | the bytes of 0 to 100 % | H, S |
| 0F:82 | 0F:02 | light effect | profile, light, effect, 2 bytes, colours, colours | see below | H, S |

- **Added 2026-12-28** (`razer/plain.rs`). FN is MatthewSaintBull/freenapse 29577169 (MIT), RT Couiz/rztray 6518c4db (MIT), UN justinthevoid/uncoil 46055f5e (GPL-3.0), O openrazer d2ef6275.
  - **Rotation and dynamic sensitivity**: FN `FEATURES.md` L253-L254 with a real Viper V3 Pro, RT `docs/protocol.md` L342-L349 with a real Viper V4 Pro. `01 00 F6` was read: off, with -10 degrees kept; it is shown as "not turned", and 0 is sent as `01 00 00`. A curve of one's own (mode 3,
    `0B:13`) is not made and not chosen: with one, the row says that the value is not known. Not on other mice: FN saw many refuse the questions (00AA among them), also some that RT lists.
  - **Wheel with three modes**: UN `docs/PROTOCOL.md` L128, written to and put back on a real 00E8 (firmware 1.01), read on both. RT (L497, from data) would first send `15:0B`, the modes its button goes through; UN did not, and it worked. The Basilisk V4 Pro (00E2, 00E3) is only on RT's list.
  - **Three lamps of a receiver**: O `razerchromacommon.c` L1711-L1734 (there for 00BF), RT L481-L482 through the receiver of a real Viper V4 Pro, so on 00E6 alone. **One lamp** (`07:90`, `07:10`, transaction id FF): O L1642-L1668 and FN L275, but neither says that it was seen on a real one: only to try ([try-it.md](try-it.md)), as are dimming on the battery, tuned presses, the dial, the wheel of the Basilisk V4 Pro and the profile of 38 more keyboards.
  - **Lift-off distance: closed, waits for the owner** (coordinator, 2026-12-29). `0B:8B` asks and `0B:0B` sets: kind of calibration (0), sensor (4), 1 for one distance, then 0, 1 or 2 for 1, 2 or 3 mm. FN `src/sensor.rs` L7-L12 with a real Viper V3 Pro and RT
    L328-L349 with a real Viper V4 Pro have these bytes. Before them FN sends `0B:03` with 0 and RT with 1, and MV gives the third byte another meaning ([popular-mice.md](popular-mice.md), note 11). It is in the family of the calibration, which stays closed, so `0B:0B` is on
    `NEVER_SENT`, and no list has `0B:8B`.
  - **Small screen**: UN L391 has `17:03` from the log of the maker's app, and read 100 with `17:83` from its own keyboard; RT L524 the same. Nobody says whether it stays without power, so the page says that it can be lost.
  - **Profile of a keyboard** (05:81, 05:84, 05:04): 026C by xp3z41x/OpenRazerProfiler d7ac6710 `docs/PROTOCOLO.md` L60-L61, which also saw the lights and keys follow; 0266 by easyrazer 695830eb `huntsman-v2-analog/protocol.md` L51-L60; 025A and 025C by RT L400-L412. All on real ones. The
    list of a keyboard begins with how many profiles there are, not how many there can be. No profile is made, deleted or reset. The V3 Pro family lists six; its source only reads the one in use: not changed.
  - **More effects of the keys** (`razer/lighting.rs`). Bytes behind profile and light: two colours in turn `02 02 00 02 rgb rgb`; a wave the other way `04 02 28`; stars `07 xx S 00`; breathing in colours of its own `02 xx 00 00`; a ring around a key `06 00 28 01 rgb`.
    The first two are the same in O (`razerkbd_driver.c` L2510-L2590, L3554-L3700), RT L431-L440, xp3z41x/OpenRazerProfiler d7ac6710 (**RP**, `docs/PROTOCOLO.md` L88-L101) and easyrazer 695830eb (**ER**, `huntsman-v2-analog/protocol.md` L157-L170): on all 45 ids that have a wave. **xx differs:** for breathing 0 in O and ER, 3 in RT and RP;
    for stars 0 in O, ER and RP, 3 in RT. So both only where one was seen on a real keyboard (026C: RP; 0266: ER; 025A, 025C: RT) or its firmware was read (the V3 Pro family: ER, "Class 0F matches V2"), each with its own byte. The ring: 0266, 025A, 025C and the V3 Pro family; a real 026C does not list it. The speed of a wave (4B, 28, 0F; lower is faster) and of
    stars (3, 2, 1) on the same keyboards; elsewhere O has one speed. Stars in one or two colours: O and RT differ, not sent. A picture sent by a program (08) and the fire (09): not sent.
  - **Sleep time of the 025A and 025C**: 15 to 60 minutes (RT L286-L301, on real ones), with the question 07:88 first, as on the 02C9.
- **07:03** was on the list of commands that are never sent. It moved on two proofs: O (code), and H, which set 360 s and
  300 s on a real mouse and read both back with 07:83.
- **Wheel stage** (00A7, 00A8): **RTX** anoraknophobia/RazerTux 552afae7 (GPL-2.0), `docs/hardware-notes.md` L75-L79 and `razertux/razer/naga_v2_pro.py`
  L196-L206: its author recorded the maker's app on an own Naga V2 Pro (2026-10-27) and changes the stage with the same bytes. **RZX** jonasthim/razinux
  795f88e8 (MIT), `docs/research/naga-v2-pro-haptic-wire.md` L22: read from the maker's own code, never sent to a mouse. Both: length 2, profile and stage from 1.
  The number is a place in the list of stages that are switched on (RZX), so no name is shown and a mouse may have fewer than six. RTX does not say if its mouse
  was on the cable or the receiver: the receiver counts as not tried. The commands that write what a stage is (15:03, 04, 07, 09) and 15:08 are not sent.
  RTX saw the front button stop changing the stage after the maker's app had run; it puts that down to the app, not to these commands.
- **Sleep time of the 02C9**: 15 to 60 minutes (RT `keyboards.rs` L1732 and `protocol.md` L296; B `features.rs` L244-L269, and B's
  pull request 28, where the owner of a real 02C9 lists the sleep time as working). The longer times go through a check of their own
  (`Frame::razer_sleep`); every other device is still refused more than 900. `07:88` is asked first, on reading and right before a
  change. If the answer is 0, "never" is shown, the time is not asked for, and nothing is written: `07:08`, which would turn sleeping
  on, is not sent.
- **0F:82** had one source in `docs/research/input/razer-lighting.md`. Two more were found: H L44-L46 read effect and
  colour of all three lights of a V3 Pro, and G L225-L228 reads the same layout on a wired V3. `SENT` names S and G,
  because H says elsewhere that it uses S as a reference.
- **Wheel acceleration** has no change on a V3 Pro that a source read back. S, G, Z and C use the same command on its sister
  models. A change here is shown only if the mouse says it.
- **00:40** is sent twice, with 0 and with 1 first, as O and M do; the maker's app sent only 1 to a Huntsman V2 (I). What the byte
  means is not known. The rate of a Huntsman V2 is back at 1000 Hz after it was unplugged (I).
- **Lights**: 01 wheel, 04 logo, 0A strip (H saw each on a V3 Pro), 05 the keys of a keyboard and the side keys of a Naga (S saw
  them on a Naga V3 Pro). Light 00 is never used: it cannot be read (H, S). Side strips (10, 11) have no two names in
  `LightZone`, so they are left out. A light is only offered on a model that has it: I warns of reports that light 05
  makes a DeathAdder V2 drop off the bus.
- **Effects** that can be chosen: off (0), static (1, one colour), breathing (2, one colour), spectrum (3). H saw static and
  spectrum, U breathing; off is in O and S. On mice wave and reactive are shown and not offered: the V3 Pro does not list wave
  itself (U, `devices/razer-basilisk-v3-pro.toml`), and reactive has only S; keyboards: below. Two breathing colours and pictures sent by a
  program are not described in full, so they are reported as not understood.
- An effect without colours can be followed by bytes of an earlier one (S,
  `captures/usb/2026-11-08-basilisk-v4-hyperspeed`): they are ignored.
- The first byte of an effect's answer is 0 whatever profile was asked (S, H), so only the light is compared.

- **Wave and light when pressed on keyboards** (since 2026-12-25): O (d2ef6275 `razerkbd_driver.c` L2510-L2590, L2886-L2950, bytes in `razerchromacommon.c` L531-L544, L639-L652) and RT (6518c4db `docs/protocol.md` L437-L438,
  `catalog/gen/keyboards.rs`, and `verified.rs` L153-L154 for 025A and 025C) both have them for 42 ids; OpenSnek did both on a real 0257. RT is an ordinary source: it says "from the app" and names no place. Wave is
  `p 05 04 01 28`, light when pressed `p 05 05 00 02 01 r g b`. RT calls the light 00, as for the other effects. Where one colour was seen on a real one and these two were not, the page and `dcx` name them as not tried. **Not** on 023F, 028F, 0294, 02A1, 02A2, 02A3, 02B3, 02C9, 02CC: the
  sources have another direction or command, or only one has it. Not on mice: O sends `03:0D` there, RT `0F:02`.
- **Second layer of buttons (Hypershift)** (since 2026-12-25 on most mice whose buttons are changed): the third byte of `02:0C` and `02:8C` is 1. OM changed it on a Naga V2 HyperSpeed, RT on a Viper V4 Pro (`docs/protocol.md` L353), FN on
  a Viper V3 Pro, its SE and a Basilisk V3 (`FEATURES.md` L99-L121). RT lists every mouse with it. **Not** on 0067, and not on these Vipers: 008A, 0078, 007A, 007B, 0091, 00A5, 00A6, 00B8, 009E, 009F, 00C0, 00C1: a real Viper Mini answers with the layer that was written last, whichever is asked
  for, and OM says the same of a Viper V3 Pro (da38edb5 `src/razer/codec.ts` L120-L127), against FN's owner. An answer does not say which layer it is about, so nothing is shown for it
  either; the copy made before a change still holds what was read, and that layer never goes back. The Viper V3 Pro was open from 0.1.26 and closed on 2026-12-26, because the two reports disagree; the V2 Pro and the
  Ultimate had only RT's list and their kinship. The V3 Pro SE and the V4 Pro stay open: their owners changed both layers. What opens the others: on a real one, both layers of a button read before and after a change of the second.

- **What a button or key does to the profile and the computer** (since 2026-12-28), in the bytes of `02:0C` and `02:0D`: next and previous profile, going round (`07 01 04`, `07 01 05`), on mice and keyboards that can store several: G `docs/cmd_button-en.md` L221-L236 (a
  Basilisk V3), [easyrazer 695830eb](https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v2-analog/protocol.md) L103 (the firmware of a Huntsman V2 Analog), RT L370. Screen brighter and darker, browser, mail and calculator:
  `0A 02` and the number of the USB list (consumer page), as media keys; easyrazer L106 and RT L372 say that any such number is taken. The computer sleeps or wakes (`09 01 82`, `83`): **keyboards alone** (easyrazer L105, U 46055f5e L310, RT L371). On mice the sources
  disagree: G has 1, 2 and 4, FN L283 the numbers of the keyboards. The power button (`81`) is not offered: one press can end all work, and the author of easyrazer left it untried on purpose. Double click and turbo stay out (`docs/popular-mice.md`).

### Profiles

Resolution, stages, wheel and lights are kept once per profile. A change of a profile the mouse does not use is
accepted and has no effect (F L130). So 05:84 is asked first, also right before a change and after it. Written is only the
profile in use, only if it is still the one whose settings were read before, and only if it is profile 1 or in this table:

| Setting, in profiles 2 to 5 | Basilisk V3 Pro (00AA, 00AB) | Basilisk V3 (0099) | Basilisk V3 Pro 35K (00CC, 00CD) |
|---|---|---|---|
| 05:04, choosing the profile | S L643-L656 (1 and 3), F L132 (5 and 1); both saw the mouse follow | A L144; S names it for this model | Z section 8; C |
| 04:05 resolution | S `PARITY.md` (profile 5, kept after a reconnect); F `session2_rsp.txt` L25 (profile 3) | A L72, L137; G L80 | Z section 9; C |
| 04:06 stages | S, the same; H PHASE3 L127-L131 (profile 2); F L26-L27 | A, the same; G L85 | Z, the same; C |
| 0F:04 brightness | S, the same; F L29 | A, the same; G L236 | Z section 12; C |
| 0F:02 effect | S L588-L596 (profile 2, seen after choosing it); H, its web app copies it to a new profile and reads it back | A, the same; G L221 | Z section 12; C |
| 02:14, 02:16 wheel, acceleration | F L28-L30, L45-L47 and more (profiles 3, 4, 5); S `USB_PROFILE_CRUD_SPEC.md` L410-L413 | A, the same; G L54, L60 | **no**: Z says that they are the same for all profiles, C writes them per profile |
| 02:17 smart reel | H, copied and read back; F (profiles 3, 4, 5); S, the same | A, the same; G L65 | **no**, the same |

A, H, S, Z, C and F are from real mice; G has its layout from captures of a real one. F's replies are of the maker's app.

- **Everything else stays as it was:** in another profile than 1 these settings are shown and cannot be changed, with the way out as
  the reason. Polling rate and sleep time are not kept per profile on these mice (S, A; Z says otherwise of the polling
  rate with 00:0E on the 35K, which we do not send there).
- **Length of 05:04.** S, Z, C and A announce 1 byte, F 2 with a 0 behind the number. The bytes are the same but for the length. 1 is sent:
  it was seen to work on all three models, and Z says that lengths are strict.
- **Length of 05:81.** S and A 0, F 2, H 6, C 16, Z 80; each got the list. 6 is sent to the V3 and V3 Pro, 16 to the 35K, where Z says
  that a short one is refused.
- **Only profiles of the list are offered.** S got status 3 for the others. A list with a number twice, or without the profile in
  use, is not understood, and then nothing is offered.
- **Five stages.** A V3 Pro refused fewer than five in profiles 2 to 5 (S `USB_PROFILE_CRUD_SPEC.md` L218-L228). There only
  tables of five are sent.
- **Read back.** A change of resolution, stages or lights in profiles 2 to 5 is asked for twice: as it is stored, and as the mouse does it now.
  Both must be the new value.
- **05:04 was on the list of commands that are never sent**, because the owner has a button for it. It moved when the owner asked
  for it. 05:02, 05:03, 05:08 and 05:0B stay there.
- **Light under the mouse:** 1 white, 2 red, 3 green, 4 blue, 5 cyan (F L129, G `docs/cmd_profile-en.md`).
- **Other models that say which profile they use:** a Naga V2 Pro was told to use another one (Bmwascher/razer-naga-companion
  7e7f69d8, `RazerProtocol.cs`), one source: it can be tried (`docs/try-it.md`). A Naga V3 Pro refused, because it had only one (S). A Basilisk V3 35K (00CB): S says
  that the way to choose is not settled. Cobra Pro, Basilisk V4, Naga Pro and Trinity, Mamba Wireless, Phantom Green Edition:
  nobody. Nothing changes for the others.

Profile 0 stands for what the mouse does now (S, H PHASE3, Z). On the Basilisk V3 Pro and the 35K resolution, stages and
lights are read from there, so a change counts only when it took effect. The scroll wheel is asked from the used profile
(S, `USB_PROFILE_CRUD_SPEC.md`).

The mouse numbers its stages from 1 (H, F, S); O and the maker's app write them from 0. We ask for the table before a change
and keep its numbers. A table whose numbers have a hole, or whose active stage is missing, is not overwritten.

### Models

"Profiles" is "several" when the model says which one it uses, "one" when it has only one, and "asked" when nobody wrote down
what it answers. An "asked" model that says it does not know the question (status 5) has one profile. If it refuses
(status 3) or says nothing, resolution, stages, wheel and lights are shown and cannot be changed.

**"One, may refuse":** RT, the maker's data, gives this model no stored profiles beside its own. It is asked all the same. If it says a
number, that counts. If it refuses (status 3) or does not know the question, it is profile 1: FN saw a Viper V3 Pro, which holds one
profile, answer with a failure (`FEATURES.md` L355). If it says nothing, nothing is written.

**"Change, not tried on it"** are the settings that two sources describe in the same way, and that nobody was seen to change on this model. The
app and `dcx` say so. The two sources are O and RT unless the table names others, and why they count for the model:

- **O and RT both list the setting for that very id**, with the same command, bytes and limits. This is so for most rows.
- **DPI stages of 0064, 006C, 0072, 0073, 0085, 0086, 0088, 008D and 0098.** RT lists them, O does not. M read the table with 04:86 on all but
  0072, where the same mouse answered it on its cable (0073). O and FN have the same command for the others of the family, and FN
  wrote it to an 0085. A table the mouse does not give is not written.
- **0044** is the 0045 on its cable: O has both in one group, and M changed both settings on the 0045.
- **00C2** is the 00C3 on its cable. For its polling rate O has 00:05 and RT 00:0E; OM changed it with 00:05 on the cable of the
  earlier one (00B6), measured it, and saw 00:C0 refused.
- **00C7** is the 00C8 on its cable: FN changed the sleep time there.
- **Lights of the keyboards 0258, 0271, 025A, 0290, 0292, 0296, 0298, 02D2, 02D4, 02D5, 02D7 and the brightness of 026C.** O has light 05 for
  each. RT has the same commands and effects, and calls the light 00. Light 05 was seen to work on the same command set by S (0257), E
  (0257, 0296, 0298, and four more) and B (02C9, 02D2 read), so 05 is used. **This is the weakest family here**: RT tried light 00 on a real 025A,
  and nobody tried 05 on that one. The keyboard must first answer for light 05, and the change is read back from it.
- **Polling of 02D2, 02D4, 02D5, 02D7:** O has up to 1000 Hz for all four, RT up to 4000 Hz on the receivers. Offered is what both have.

"Second source" is the one that names the same commands for this model: O, or an OpenRazer pull request (P), or R. Where O has
another transaction id than the owner's test, the tested one is used. "Effect" is off, one colour, breathing and
spectrum, as far as O offers them for the model; the owners' tests used one colour.

A setting that a device refuses to tell is never offered for change, and one it does not know is not listed.

| Id | Model | Transaction id | Highest DPI | Profiles | Change | Change, not tried on it | Read only | Second source | Seen on it by |
|---|---|---|---|---|---|---|---|---|---|
| 1532:0064 | Basilisk | 1F | 16000 | asked | DPI, polling; brightness and effect: logo, wheel | stages | none | O, RT | S `USB_PROTOCOL.md` L974-L986; M L561-L570 |
| 1532:0065 | Basilisk Essential | 1F | 6400 | asked | polling; brightness and effect: logo, wheel | none | none | O | M L1183-L1190 |
| 1532:0083 | Basilisk X HyperSpeed, receiver | FF | 16000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L476-L480 |
| 1532:0085 | Basilisk V2 | 1F | 20000 | asked | DPI, stages, polling; brightness and effect: logo, wheel | none | none | O | M L504-L508; FN, its author |
| 1532:0086 | Basilisk Ultimate, cable | 1F, sleep FF | 20000 | asked | DPI, polling; brightness and effect: logo, wheel | stages, sleep | none | O, RT | M L549-L560 |
| 1532:0088 | Basilisk Ultimate, receiver | 1F, sleep FF | 20000 | asked | DPI, polling; brightness: logo, wheel | stages, sleep | none | O, RT | M L509-L548 |
| 1532:0099 | Basilisk V3 | 1F, stages FF | 26000 | several | DPI, stages, polling, wheel mode, acceleration, smart reel; brightness and effect: logo, wheel, strip (without breathing) | none | none | O | A, G, S; M L491-L496 |
| 1532:00CB | Basilisk V3 35K | 1F | 35000 | several | DPI, stages, polling; brightness and effect: logo, wheel, strip (without breathing) | wheel mode, acceleration, smart reel | none | O, RT | S `PARITY.md` L87-L104; M L497-L503 |
| 1532:00AA | Basilisk V3 Pro, cable | 1F | 30000 | several | DPI, stages, polling, sleep, wheel mode, acceleration, smart reel; brightness and effect: logo, wheel, strip | none | none | O | H, S, U; M L1053-L1056 |
| 1532:00AB | Basilisk V3 Pro, receiver | 1F | 30000 | several | DPI, stages, polling, sleep, wheel mode, acceleration, smart reel; brightness and effect: logo, wheel, strip | none | none | O | H, S; M L1049-L1052 |
| 1532:00CC | Basilisk V3 Pro 35K, cable | 1F | 35000 | several | DPI, stages, polling, sleep, wheel mode, acceleration, smart reel; brightness and effect: logo, wheel, strip | none | none | O | Z, C; M L1008-L1025 |
| 1532:00CD | Basilisk V3 Pro 35K, receiver | 1F | 35000 | several | DPI, stages, polling, sleep, wheel mode, acceleration, smart reel; brightness and effect: logo, wheel, strip | none | none | O | Z; M L1026-L1033 |
| 1532:00D6 | Basilisk V3 Pro 35K Phantom Green Edition, cable | 1F | 35000 | several | DPI, polling; brightness and effect: wheel, strip (without breathing) | stages, sleep, wheel mode, acceleration, smart reel | none | O, RT | M L1034-L1042; M, later notes (lights) |
| 1532:00D7 | Basilisk V3 Pro 35K Phantom Green Edition, receiver | 1F | 35000 | several | DPI, polling; brightness and effect: wheel, strip (without breathing) | stages, sleep, wheel mode, acceleration, smart reel | none | O, RT | M L1043-L1048; M, later notes on the cable (lights) |
| 1532:00B9 | Basilisk V3 X HyperSpeed, receiver | 1F | 18000 | one | DPI, polling, sleep; brightness and effect: wheel | stages | none | O, RT | S `PARITY.md` L74-L81; M L456-L464 |
| 1532:00D3 | Basilisk Mobile, cable | 1F | 18000 | one, may refuse | stages, polling, sleep; brightness and effect: logo (off and one colour) | DPI | none | O, RT | S `2026-11-23-basilisk-mobile` |
| 1532:00D4 | Basilisk Mobile, receiver | 1F | 18000 | one, may refuse | DPI, polling; brightness and effect: logo (off and one colour) | stages, sleep | none | O, RT | S, the same; M L465-L472 |
| 1532:00E2 | Basilisk V4 Pro, cable | 1F | 50000 | several | DPI, stages, polling to 8000 Hz, sleep; brightness and effect: logo, wheel, strip (without breathing) | none | none | P 2975 | M L827-L833; OM (stages, sleep, strip) |
| 1532:00E3 | Basilisk V4 Pro, receiver | 1F | 50000 | several | DPI, stages, polling to 8000 Hz, sleep; brightness and effect: logo, wheel, strip (without breathing) | none | none | P 2975 | M L816-L826; OM (stages, sleep, strip) |
| 1532:00EA | Basilisk V4 HyperSpeed, receiver | 1F | 33000 | several | DPI, stages, polling, sleep | none | brightness: strip | P 2959 | S `2026-11-08-basilisk-v4-hyperspeed`; M L797-L815 |
| 1532:0043 | DeathAdder Chroma | 1F | 10000 | asked | DPI, polling | none | none | O | M L592-L598 |
| 1532:004F | DeathAdder 2000 | 1F | 2000 | asked | DPI, polling | none | none | O | M L584-L591 |
| 1532:005C | DeathAdder Elite | 1F | 16000 | one, may refuse | DPI, polling; brightness and effect: logo, wheel | none | none | O | M L1095-L1100 |
| 1532:006E | DeathAdder Essential (2018) | FF | 6400 | one, may refuse | DPI, polling; brightness: logo, wheel | none | none | O | M L620-L631 |
| 1532:0071 | DeathAdder Essential White Edition | FF | 6400 | one, may refuse | DPI, polling; brightness: logo, wheel | none | none | O | M L632-L636 |
| 1532:0098 | DeathAdder Essential | 1F | 6400 | one, may refuse | DPI, polling; brightness: logo | stages | none | O, RT | M L613-L619 |
| 1532:007C | DeathAdder V2 Pro, cable | 1F, sleep FF | 20000 | asked | DPI, polling; brightness and effect: logo | stages, sleep | none | O, RT | M L851-L860 |
| 1532:007D | DeathAdder V2 Pro, receiver | 1F | 20000 | asked | DPI, stages, polling, sleep; brightness and effect: logo | none | none | O | M L846-L850; FR (stages, sleep) |
| 1532:0084 | DeathAdder V2 | 1F | 20000 | asked | DPI, stages, polling; brightness and effect: logo, wheel | none | none | O | I `razer-deathadder-v2.md`; M L1101-L1105 |
| 1532:008C | DeathAdder V2 Mini | 1F | 8500 | one, may refuse | DPI, polling; brightness and effect: logo | stages | none | O, RT | M L948-L955 |
| 1532:009C | DeathAdder V2 X HyperSpeed, receiver | 1F | 14000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L1068-L1071 |
| 1532:00B2 | DeathAdder V3 | 1F | 30000 | asked | DPI, polling to 8000 Hz | stages | none | O, RT | M L1057-L1067 |
| 1532:00B6 | DeathAdder V3 Pro, cable | 1F | 30000 | one, may refuse | DPI, polling, sleep | stages | none | O, RT | M L963-L966; OM (sleep) |
| 1532:00B7 | DeathAdder V3 Pro, receiver | 1F | 30000 | one, may refuse | DPI, polling, sleep | stages | none | O, RT | M L956-L962; OM (sleep) |
| 1532:00C2 | DeathAdder V3 Pro, cable | 1F | 30000 | one, may refuse | none | DPI, stages, sleep | none | O, RT | nobody |
| 1532:00C3 | DeathAdder V3 Pro, receiver | 1F | 30000 | one, may refuse | DPI | stages, sleep | none | O, RT | M L967-L969 |
| 1532:00C4 | DeathAdder V3 HyperSpeed, cable | 1F | 26000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L840-L845 |
| 1532:00C5 | DeathAdder V3 HyperSpeed, receiver | 1F | 26000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L834-L839 |
| 1532:00BE | DeathAdder V4 Pro, cable | 1F | 45000 | asked | DPI | none | stages | O | M L1077-L1085 |
| 1532:00BF | DeathAdder V4 Pro, receiver | 1F | 45000 | asked | DPI | none | stages | O | M L1086-L1090 |
| 1532:0078 | Viper | 1F | 16000 | one, may refuse | DPI, polling; brightness and effect: logo | stages | none | O, RT | M L930-L934 |
| 1532:007A | Viper Ultimate, cable | FF, lights 3F | 20000 | asked | DPI, polling; brightness and effect: logo | stages, sleep | none | O, RT | M L655-L662 |
| 1532:007B | Viper Ultimate, receiver | FF, lights 3F | 20000 | asked | DPI, polling, sleep; brightness: logo | stages; effect: logo | none | O, RT | M L642-L654 |
| 1532:008A | Viper Mini | 1F, stages FF | 8500 | one, may refuse | DPI, polling; brightness and effect: logo | stages | none | O, RT | M L935-L938 |
| 1532:0091 | Viper 8KHz | 1F | 20000 | asked | DPI, stages, polling to 8000 Hz; brightness and effect: logo | none | none | O | M L974-L982; FN issue 14 |
| 1532:00A5 | Viper V2 Pro, cable | 1F | 30000 | one, may refuse | stages, polling | DPI, sleep | none | O, RT | FN issue 13 |
| 1532:00A6 | Viper V2 Pro, receiver | 1F | 30000 | one, may refuse | stages, polling, sleep | DPI | none | O, RT | FN issue 6 |
| 1532:009E | Viper Mini SE, cable | 1F | 30000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L939-L943 |
| 1532:009F | Viper Mini SE, receiver | 1F | 30000 | one, may refuse | DPI | stages, sleep | none | O, RT | M L944-L947 |
| 1532:00B8 | Viper V3 HyperSpeed, receiver | 1F | 26000 | one, may refuse | DPI, polling, sleep | stages | none | O, RT | M L861-L866; OM (sleep) |
| 1532:00C0 | Viper V3 Pro, cable | 1F | 35000 | one, may refuse | DPI, stages, polling, sleep | none | none | O, RT | FN, its author |
| 1532:00C1 | Viper V3 Pro, receiver | 1F | 35000 | one, may refuse | DPI, stages, polling to 8000 Hz, sleep | none | none | O | M L1091-L1094; FN, its author |
| 1532:00DE | Viper V3 Pro SE, cable | 1F | 35000 | one, may refuse | stages, polling | DPI, sleep | none | O, RT | FN issue 8 |
| 1532:00DF | Viper V3 Pro SE, receiver | 1F | 35000 | one, may refuse | DPI, stages, polling | sleep | none | O, RT | M L970-L973; FN issue 8 |
| 1532:00E5 | Viper V4 Pro, cable | 1F | 45000 | one, may refuse | DPI, stages, polling to 8000 Hz, sleep | none | none | O | M L867-L875; RT |
| 1532:00E6 | Viper V4 Pro, receiver | 1F | 45000 | one, may refuse | DPI, stages, polling to 8000 Hz, sleep | none | none | O | M L876-L892; RT, FR |
| 1532:00A3 | Cobra | FF, lights 1F | 8500 | one, may refuse | DPI, polling; brightness and effect: logo | stages | none | O, RT | M L429-L435 |
| 1532:00AF | Cobra Pro, cable | 1F | 30000 | several | DPI, polling; brightness and effect: logo, wheel (without breathing) | stages, sleep | none | O, RT | M L436-L442 |
| 1532:00B0 | Cobra Pro, receiver | 1F | 30000 | several | DPI, polling; brightness and effect: logo, wheel (without breathing) | stages, sleep | none | O, RT | M L443-L452 |
| 1532:00DA | Cobra HyperSpeed, cable | 1F | 26000 | asked | DPI, polling; brightness and effect: logo, strip (without breathing) | stages, sleep | none | O, RT | M L266-L272 |
| 1532:00DB | Cobra HyperSpeed, receiver | 1F | 26000 | asked | DPI, polling; brightness and effect: logo, strip (without breathing) | stages, sleep | none | O, RT | M L259-L265 |
| 1532:001F | Naga Epic, cable | 1F | 5600 | asked | polling | none | none | O | M L738-L749 |
| 1532:0040 | Naga 2014 | 1F | 8200 | asked | DPI, polling | none | none | O | M L578-L583 |
| 1532:0050 | Naga Hex V2 | 1F | 16000 | one, may refuse | DPI, polling | none | none | O | M L571-L577 |
| 1532:0053 | Naga Chroma | 1F | 16000 | one, may refuse | DPI, polling | none | none | O | M L750-L755 |
| 1532:0067 | Naga Trinity | 1F | 16000 | several | DPI, polling | none | none | O | M L709-L731 |
| 1532:008D | Naga Left Handed Edition | 1F | 20000 | asked | DPI, polling; brightness and effect: logo, wheel | stages | none | O, RT | M L1191-L1195 |
| 1532:008F | Naga Pro, cable | 1F | 20000 | several | DPI, polling; brightness and effect: logo, wheel, keys | stages, sleep | none | O, RT | M L697-L700 |
| 1532:0090 | Naga Pro, receiver | 1F | 20000 | several | DPI, polling; brightness and effect: logo, wheel, keys | stages, sleep | none | O, RT | M L692-L696 |
| 1532:00A7 | Naga V2 Pro, cable | 1F | 30000 | several | DPI, polling, wheel stage; brightness and effect: logo, keys | stages, sleep | none | O, RT | M L995-L999; wheel stage: RTX, RZX |
| 1532:00A8 | Naga V2 Pro, receiver | 1F | 30000 | several | DPI, polling, sleep; brightness and effect: logo, keys | stages, wheel stage | none | O, RT; wheel stage: RZX | S `2026-10-06-naga-v2-pro-wireless`; M L988-L994 |
| 1532:00B4 | Naga V2 HyperSpeed, receiver | 1F | 30000 | one | DPI, stages, polling, sleep | none | none | O | S `2026-12-07-naga-v2-hyperspeed`; M L983-L987 |
| 1532:00E7 | Naga V3 Pro, cable | 1F | 50000 | several | DPI, stages, polling, sleep; brightness and effect: logo, wheel, keys | none | none | P 2904 | S `2026-10-18-naga-v3-pro-wired`; M L706-L708 |
| 1532:00E8 | Naga V3 Pro, receiver | 1F | 50000 | several | DPI, stages, polling, sleep; brightness and effect: logo, wheel, keys | none | none | P 2904 | S `2026-10-17-naga-v3-pro`; M L701-L705 |
| 1532:0039 | Orochi 2013 | 1F | 6400 | asked | DPI, polling | none | none | O | M L637-L641 |
| 1532:0094 | Orochi V2, receiver | 1F, sleep FF | 18000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L486-L490 |
| 1532:00E0 | Orochi V2 2026, receiver | 1F, sleep FF | 18000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L481-L485 |
| 1532:0034 | Taipan | 1F | 8200 | asked | DPI, polling | none | none | O | M L1000-L1007 |
| 1532:0044 | Mamba Chroma, cable | FF | 16000 | asked | none | DPI, polling | none | O; M on the receiver (0045) | nobody |
| 1532:0045 | Mamba Chroma, receiver | 1F | 16000 | asked | DPI, polling | none | none | O | M L1122-L1130 |
| 1532:0046 | Mamba Tournament Edition | 1F | 16000 | one, may refuse | DPI, polling | none | none | O | M L1131-L1137 |
| 1532:006C | Mamba Elite | 1F | 16000 | asked | DPI, polling; brightness and effect: logo, wheel | stages | none | O, RT | M L1138-L1153 |
| 1532:0072 | Mamba Wireless, receiver | 3F, sleep FF | 16000 | several | DPI, polling; brightness and effect: logo, wheel | stages, sleep | none | O; stages RT, M on the cable (0073) | M L1170-L1175 |
| 1532:0073 | Mamba Wireless, cable | 1F, sleep FF | 16000 | several | DPI, polling; brightness and effect: logo, wheel | stages, sleep | none | O, RT | M L1154-L1169 |
| 1532:004C | Diamondback Chroma | 1F | 16000 | asked | DPI, polling | none | none | O | M L599-L606; OM (polling) |
| 1532:0059 | Lancehead, cable | 3F, stages FF, sleep FF | 16000 | several | none | DPI, stages, polling, sleep; brightness and effect: logo, wheel | none | O, RT | nobody |
| 1532:005A | Lancehead, receiver | 3F, stages FF, sleep FF | 16000 | several | none | DPI, stages, polling, sleep; brightness and effect: logo, wheel | none | O, RT | nobody |
| 1532:006F | Lancehead Wireless, receiver | 3F, stages FF, sleep FF | 16000 | several | none | DPI, stages, polling, sleep; brightness and effect: logo, wheel | none | O, RT | nobody |
| 1532:0070 | Lancehead Wireless, cable | 3F, stages FF, sleep FF | 16000 | several | none | DPI, stages, polling, sleep; brightness and effect: logo, wheel | none | O, RT | nobody |
| 1532:0060 | Lancehead Tournament Edition | 1F | 16000 | asked | DPI, polling; brightness and effect: logo, wheel | stages | none | O, RT | S `USB_PROTOCOL.md` L988-L1001; M L1196-L1211 |
| 1532:0062 | Atheris, receiver | 1F, stages FF, sleep FF | 7200 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L453-L455 |
| 1532:006B | Abyssus Essential | 1F | 7200 | one, may refuse | DPI, polling; brightness: logo, wheel | none | none | O | M L607-L612 |
| 1532:0077 | Pro Click, receiver | 1F, sleep FF | 16000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L923-L928 |
| 1532:0080 | Pro Click, cable | 1F, sleep FF | 16000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L929-L929 |
| 1532:009A | Pro Click Mini, receiver | 1F | 12000 | one, may refuse | DPI, polling | stages, sleep | none | O, RT | M L1072-L1076 |
| 1532:00C7 | Pro Click V2 Vertical Edition, cable | 1F | 30000 | one, may refuse | DPI, polling; effect: strip (without breathing) | stages, sleep | none | O, RT; sleep O, FN | M L663-L681 |
| 1532:00C8 | Pro Click V2 Vertical Edition, receiver | 1F | 30000 | one, may refuse | DPI, polling, sleep; effect: strip (without breathing) | stages | none | O, FN | M L682-L691; FN issue 4 (sleep) |
| 1532:00D0 | Pro Click V2, cable | 1F | 30000 | one, may refuse | DPI, polling; effect: strip (without breathing) | stages | none | O, RT | M L918-L922 |
| 1532:00D1 | Pro Click V2, receiver | 1F | 30000 | one, may refuse | DPI, polling; effect: strip (without breathing) | stages | none | O, RT | M L903-L917 |
| 1532:022A | Cynosa Chroma | 3F |  | asked | brightness and effect: keys | none | none | O | E L74-L77 |
| 1532:023F | Cynosa Lite | 3F |  | asked | brightness and effect: keys | none | none | O | E L79-L81 |
| 1532:0257 | Huntsman Mini | 1F |  | asked | brightness and effect: keys | none | none | O | S `USB_PROTOCOL.md` L1003-L1018; E L81-L89 |
| 1532:0244 | Tartarus Pro | 1F |  | asked | brightness and effect: keys | none | none | O | S `USB_PROTOCOL.md` L1020-L1035 |
| 1532:028F | Ornata V3 | 1F |  | asked | brightness and effect: keys | none | none | O | E L97-L101 |
| 1532:02A1 | Ornata V3 | 1F |  | asked | brightness and effect: keys | none | none | O | E L91-L96 |
| 1532:02A2 | Ornata V3 X | 1F |  | asked | brightness and effect: keys | none | none | O | E L103-L105 |
| 1532:02A3 | Ornata V3 Tenkeyless | 1F |  | asked | brightness and effect: keys | none | none | O | E L106-L110 |
| 1532:0290 | DeathStalker V2 Pro, receiver | 9F |  | asked | none | brightness and effect: keys | none | O, RT | nobody |
| 1532:0292 | DeathStalker V2 Pro, cable | 3F |  | asked | none | brightness and effect: keys | none | O, RT | nobody |
| 1532:0296 | DeathStalker V2 Pro Tenkeyless, receiver | FF |  | asked | brightness: keys | effect: keys | none | O, RT | E L119-L128 |
| 1532:0298 | DeathStalker V2 Pro Tenkeyless, cable | 1F |  | asked | brightness: keys | effect: keys | none | O, RT | E L129-L136 |
| 1532:025A | BlackWidow V3 Pro, cable | 3F |  | asked | none | none | brightness and effect: keys | O, RT | nobody |
| 1532:0258 | BlackWidow V3 Mini HyperSpeed, cable | 1F |  | asked | none | brightness and effect: keys | none | O, RT | nobody |
| 1532:0271 | BlackWidow V3 Mini HyperSpeed, receiver | 9F |  | asked | none | brightness and effect: keys | none | O, RT | nobody |
| 1532:02C9 | BlackWidow V4 Low-profile HyperSpeed, receiver | FF |  | asked | sleep (15 to 60 minutes); brightness and effect: keys | none | none | P 2700; sleep: RT | B L246; sleep: B's pull request 28 |
| 1532:02D2 | BlackWidow V4 Low-profile Tenkeyless HyperSpeed, receiver | FF |  | asked | none | polling to 1000 Hz; brightness and effect: keys | none | O, RT | B L250, only read |
| 1532:02D4 | BlackWidow V4 Low-profile Tenkeyless HyperSpeed, cable | 1F |  | asked | none | polling to 1000 Hz; brightness and effect: keys | none | O, RT | nobody |
| 1532:02D5 | BlackWidow V4 Tenkeyless HyperSpeed, receiver | 9F |  | asked | none | polling to 1000 Hz; brightness and effect: keys | none | O, RT | nobody |
| 1532:02D7 | BlackWidow V4 Tenkeyless HyperSpeed, cable | 1F |  | asked | none | polling to 1000 Hz; brightness and effect: keys | none | O, RT | nobody |
| 1532:02B3 | BlackWidow V4 Pro 75% | 1F |  | asked | effect: keys | none | brightness: keys | R | U |
| 1532:026C | Huntsman V2 | 1F |  | asked | polling to 8000 Hz; effect: keys | brightness: keys | none | O, RT | I `razer-huntsman-v2.md` |

### Without a battery

Listed for their settings (`razer/wired.rs`). They are asked for one setting, to hear whether they are there.

- Interface 0, usage 01:02, wait 1 ms: every mouse in the table that is not in the battery table above, but the next two. O sends
  to interface 0; the usage is from R, and assumed for 0034, 0039, 0040, 004F and 00B2, which R does not list. I read the descriptors of 0084.
- Interface 3, usage 0C:01 (O, R): 0099, 00CB, 026C, 02B3 (02B3: R, U).
- Interface 2, usage 01:02 (R; O for 0244, 0257, 028F, 02A1, 02A3): the other keyboards. For 022A, 023F and 02A2 O sends to interface 1,
  and E found the reports on the interface with the mouse usage, as R does.
- 02B3 is wireless; no source read here asks its battery.

### Added on 2026-12-24

The rows are in `razer/has.rs`, `wired.rs`, `keyboards.rs` and `mice.rs`, each with "not tried" where nobody was seen to change it; the
sources are in [unblock.md](research/unblock.md). Nothing was tried by us.

- **Settings:** polling 00:40 of 009F, 00BE, 00BF; lights of 00EA and 025A; brightness of 02B3; sleep time of 00D0, 00D1.
- **Light number 0:** 00EA and 00EB take their light by the number 0 and give it back as 0A. `Frame::razer_light` allows the 0 for these
  two ids only; `Frame::new` still refuses it everywhere.
- **New, wireless and their cables:** 00EB, 025C, 02BA, 02B9, 02CC, 02CD. For the last three the usage is taken from their sisters.
- **New, by cable:** mice 0068, 006A, 0093, 0096, 00A1; keyboards and keypads 021E, 0226, 0227, 0228, 022B, 0241, 0243, 024E, 025D, 025E,
  0266, 026B, 0282, 0287, 028D, 0293, 0294, 0295, 02A5, 02A6, 02A7, 02E3, 02EA, 0A24. 02F0 (BlackWidow V4 75% Xbox edition, 2026-12-28) by RT alone: only read. RT has its number and
  no descriptor, and its interface 3 and usage 01:00 are taken from its sister 02A5. So no Linux rule comes with Device Center for it: the page shows one to copy, only when Linux shows
  the settings alone on that interface. An 0287 or 028D with firmware from 1.5 on has
  another usage (000C:0001) and is not found. No source read here has the report descriptor of 0287, 028D or 02A5 either. Their Linux rules came with earlier releases and stay until the owner
  decides (coordinator, 2026-12-29).

### Left out

- **Polling rate of 00C3** (009F, 00BE and 00BF are open since 2026-12-24, with 00:40): O and RT have 00:40, M changed it with 00:05. On a 00BE the two questions gave
  different rates (M L1077-L1085), and on the older receiver of the 00C3's sister OM measured that 00:40 is stored and changes nothing. So which one
  counts is not known. For 009E RT and M agree on 00:05, for 00C1 O, RT and FN (real) on 00:40.
- **Polling rate of 00C2:** O has 00:05, RT 00:0E.
- **Stages of 00BE, 00BF:** this mouse stores a change and does not use it (JR, see `docs/research/input/remapping.md`).
- **Stages of 0065:** O has a table, RT only one resolution. **0067:** a change of its profile 1 alone is accepted and dropped (cepheiden, same
  file), and M got no table.
- **Sleep time of the keyboards:** only RT, 15 to 60 minutes; and it wrote it to a real 025A alone.
- **250 Hz on the Pro Click V2 family:** O and RT list it, but O's own code for 00:05 has no byte for it.
- **00B9**: right after a change the mouse can still give the old stages (S, `USB_PROTOCOL.md` L405). It is asked twice; if both are the
  old ones, the change is shown as not taken. Its stored and its shown effect were seen to differ (S L589), so the shown one is read.
- **00D3, 00D4**: at brightness 0 the light goes out and stays out (S), so 1 % is the lowest.
- **0088**: effect. The brightness works, and one colour did not show in M's reports, the last of 2026-12-18 with a write to each light.
- **007B**: one colour was not always seen (M). O and RT agree, so it is offered with the mark.
- **0067, 0043, 004C, 004F, 0040, 0050, 0053, 0046, 0044, 0045, 0034**: lights. M could not show that they change, or they need an
  older command that no two sources describe alike.
- **00D6, 00D7**: the logo. M saw it change, O and RT do not list it. It can be tried (`docs/try-it.md`).
- **001F**: its resolution has an older command (04:01) that nobody tried. **0065**: it gives its resolution forward and back as 0.
- **00E2, 00E3, 00E7, 00E8, 00A8**: scroll wheel: 02:94 is refused (S). Newer commands (02:30) have one source for each model.
- **02B3**: polling: O's pull request 2941 has 00:40, A1mAssist/OpenSynapse 00:0E.
- **Docks** (00A4, 00F1, 00CF, 00B3): what answers is the mouse on them, and they do not say which one.
- **0024, 0025, 0032, 003E, 003F** (Mamba 2012, Ouroboros, Naga Epic Chroma): only O.
- **Every other Razer mouse and keyboard**: only O or R. What was found for others, and the record that would open each: [unblock.md](research/unblock.md).

Not offered on any model: low battery threshold (the sources agree since 2026-12-24, but it is on `NEVER_SENT`: the owner is asked), sensitivity of the smart reel and
strength of the acceleration (35K only), colours per light, wave and reactive.

Never sent (`NEVER_SENT`): device mode, serial number, pairing, reset, profile storage, erasing all macros (`06:0A`), two more commands of that class
(`06:04`, `06:0C`), calibration. The numbers are from
O (`razerchromacommon.c` L1669-L1705), G (`docs/cmd_basic-en.md`) and C (`docs/protocol-notes.md`, section 9).

### Macros in the mouse

The owner allowed this on 2026-12-25, for mice only. What each source says, with links: [stored-macros.md](research/stored-macros.md).

- **Asked:** `06:8E` (memory), `06:80` (how many), `06:8B` (which numbers), `06:88` (length), `06:89` (a part).
- **Sent:** `06:08` (make one) and `06:09` (a part of it), only under a number that was free in the last question before
  `06:08` (list, count and length agree, also for what the mouse does now, profile 0), and `06:09` only after our `06:08` was answered with "done"; `06:03` (delete), only for a macro that this app
  made, read back byte for byte just before, which no button of any profile plays. They are refused everywhere else.
- **Order:** a copy on the disk, the macro, all of it read back, then the button (`02:0C`, block `03`, or `04` while it is held). Whether the button can have it is
  asked before the first write. The macro is read once more right before the button is written, also when the button plays it already and nothing is
  written, and so is the macro of ours that the button plays until then. No part that is sent is all zeros: a mouse that kept nothing would look the same.
- **One at a time:** the app and `dcx` take turns by a lock file while macros are read or written and while a button of such a mouse changes. Where that file
  cannot be opened, macros are not written; everything else works as without it.
- **"Ours"** is only what this mouse gives back whole and equal to a kept copy, number and bytes. A number alone never says so, and neither does a copy: it can be of
  another mouse of the model. A copy is removed only after the mouse confirmed that the macro was deleted.
- **A button that is refused:** one that the kept copy of the buttons has stops storing and deleting. One that the copy does not have either is asked for again
  at the end, first in profile 0.
- **Cut off:** such a macro is deleted only when every byte that was confirmed reads as ours, and the mouse was not unplugged since: nothing else tells it
  from another mouse of its model.
- **Not sent:** anything to a Lancehead (`0059`, `005A`): its buttons do not name a macro as the others do. A mouse that answers "busy" to `06:08` is
  asked for its answer again for a second, without another `06:08`; when it stays busy it gets nothing more.
- **Counted:** storing, giving a button a macro, and deleting count as changes of the memory, as every other button change: 1 second apart, at most 100 a day.
- **Seen on a real device by others:** Basilisk V3, Naga V2 Pro. Every other mouse says "not tried". Ctrl, Shift, Alt, Win and clicks inside a macro: "not
  tried" on every Razer mouse. Middle click, the wheel and media keys: left out, two sources do not agree.

### Analog keys of the Razer Huntsman V3 Pro

1532:02A6, 02CF, 02A7, 02D0, 02D8, 02B0, 02E5 and 02E6, by cable, on interface 3 with transaction id 1F (`crates/dc-protocol/src/input/razer/hall.rs`). No keyboard was read here. One official source: [janeblower/easyrazer 695830eb](https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v3-analog/protocol.md),
a reading of the Synapse 4 module of the V3 Pro and of its firmware 1.03.00, with a section for each of the other models. Its author ran rapid trigger, the pair and depths on a real V3 Pro Mini (02B0, firmware 2.00), all on
profile 0; the depths there by an older command (`02/12`) that writes what the key does, too, and is not used here.

| Command | What | Read back by |
|---|---|---|
| `02/99`, `02/19` | 0, profile, then for each key its number, where it is let go and where it counts, in 16380ths of a millimetre | `02/99` |
| `02/9A`, `02/1A` | 0, profile, then for each key its number, on or off, and how far it moves up and down | `02/9A` |
| `02/A1`, `02/21` | profile, on or off, two keys | `02/A1` |
| `02/A0`, `02/20` | profile, on or off: rapid trigger goes on until a key is let go all the way, for every key that has it | `02/A0` |
| `02/8D` with profile 0 | what a key does now; never set on these | |

- **A change goes to profile 0 alone** (coordinator, 2026-12-27): what the keyboard does now. It is lost without power, as the page says.
- **"Keep it in the keyboard"** (approved 2026-12-28 by the coordinator, under the owner's delegation) writes how the keys react now into the stored profile in use, 1 to 6, only on a click: `02/19`, `02/1A` and `02/21` with its number (protocol.md, "Actuation" and "Snap
  Tap"). What the profile has is read whole first and is in the copy on the disk; a copy from before gets it from the next reading, unless there is another copy of such a keyboard. By the source each message erases at least two pages however many keys it has (firmware.md L161-L162), so
  only what differs is written, up to 13 keys at once. Each message is read back before the next one, and none is sent twice. "Put every original back" writes back what the profile had. The three questions about a stored profile have a way of their own in the guard, too: only for the product ids that can keep it, and only about their own keys. The guard takes a change of a stored profile only with a permit that this job alone makes for exactly
  those bytes. Not part of it: what the keys do, and `02/20` (rapid trigger all the way). Nobody is known to have tried it.
- **Rapid trigger all the way** (2026-12-28): protocol.md L76, and the place of its byte in the firmware (firmware.md L129); RT `protocol.md` L508 has the same two commands. A row on the page of the keyboard, for now alone. Nobody is known to have tried it.
- **Rapid trigger has a switch for the whole profile** that nothing reads. The source says that one key with it turns the switch on (protocol.md L81-L82), and that only the entry `FF` does (`trigger.rs` L4-L5, the form that ran on the Mini). `FF` was not shown with
  the keys read back, so it is not sent: rapid trigger is changed only while some key has it, and the last one keeps it.
- **Where a key is let go** keeps its distance from where it counts: at least 256 units (`minBreak` in Synapse), and at most half of the new depth. Else a key that was let go 0.6 mm above 1.2 mm would be let go at 0 with a depth of
  0.1 mm, and the least noise of its sensor would keep it down. The source says no more about it. An original goes back as it was, also one with 0.
- **How many bytes a question announces** is taken from the answer in the source's own test (`packet.rs` L120: 7 for one key). No answer of a real keyboard to `02/99`, `02/9A` or `02/A1` is published. A keyboard that refuses them shows only what its keys do.
- **Linux.** Every program that may open interface 3 can ask `02/9C`: how deep keys are now, many at a time, and so what is typed. So 02B0, 02CF, 02D0, 02D8, 02E5 and 02E6, which are new, have no rule from us; the page shows one to
  copy, with the first sentence of Wooting. The interface has one feature report and nothing that is typed (protocol.md L35); with anything else on it there is no rule. For 02A6 and 02A7: "What the released rules let other programs ask" below.
- **Never sent:** `02/9C` (how deep a key is now: it says what is held down) and `00/04` (the mode in which the keyboard tells that by itself, in report `0B`).

### Analog keys of the Razer Huntsman V2 Analog and Huntsman Mini Analog

1532:0266 and 0282, by cable, on interface 3 with transaction id 1F (`crates/dc-protocol/src/input/razer/hall/assigned.rs`). No keyboard was read here. One official source:
[easyrazer 695830eb](https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v2-analog/protocol.md?plain=1#L70-L91), a reading of Synapse 4 and of the firmware 1.06.00 of the V2 Analog (the handler
of a key press; the depths of a profile at +0x8E4, firmware.md L147). Its author changed depths on a real V2 Analog. By its firmware 1.03.00 the Mini Analog does the same (L412-L420); nobody tried it there, and the app says so.

| Command | What | Read back by |
|---|---|---|
| `02/92`, `02/12`, 80 bytes | profile, key, layer, where it counts, where it is let go, then what the key does, as in `02/8D` | `02/92` |

- **One byte for a depth:** n / 255 * 2.1 + 1.5 mm. The firmware keeps where a key counts to 15 to 250, and where it is let go to at least 5 and at most 10 below that. The maker's app leaves 0, which is then 1.62 mm. The page shows what the keyboard
  makes of the byte, and offers 1.6 to 3.5 mm.
- **What the key does goes back as it was just read.** A key that does something Device Center would not write, such as a macro, keeps its depth. The Fn key is left alone.
- **Only profile 0, and only the normal layer:** it is gone without power, also when the profile is changed. Every write of a stored profile erases a page of the memory (firmware.md L156-L165).
- **No rapid trigger and no pair:** the firmware does not have them (L122); the maker's app does them on the computer. So the page has no row for them.
- **Closed:** `02/11` and `02/91`, the depths alone: from the firmware only, tried by nobody. Tartarus Pro (0244): RT only.

## RongYuan (MonsGeek, Akko and others)

Sources, all read 2026-12-23: **F** dniminenn/sharkfin 5402ec28, `docs/PROTOCOL.md`, `receiver.rs`,
`data/devices.json`; **M** echtzeit-solutions/monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md`,
`data/devices.json` (no licence: facts only); **W** krisgfx9/Wireless-Device-Battery-Monitor c745b8f8,
`src/drivers/rongyuan.cpp`; **T** qu1ncky/BatteryTray 6df64dd7, `src/providers/rongyuan.rs`; **X**
youmikk/X-Battery 7eec9f8e, `src/backends/readonly_table.rs`; **O** inarisound/OpenFun60 2da31a06,
`docs/PROTOCOL.md`; **K** alkaiyali/keydous-nj81-linux 9853de72, `keydous/protocol.py`, `README.md`; **Y**
STACKSKB/byakko b5dfb924, `docs/settings-protocol.md`; **G** GKihlstadius/hallboard e44694eb, `hallboard/`; **V**
PlayerintheBUG/monsgeek-m1v5-recovery 53ee67e5, `docs/08-usb-protocol.md`; **R** Lightning-13/monsgeek-rgb
b3f76925, `docs/protocol.md`; **D** PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux 1f28144e, `ui/PROTOCOLLO.md`,
`WEBDRIVER-PLAN.md`, commit 473586e. All of them worked from the maker's own software; "real" below means that the source
also tried it on a keyboard.

Interface 2, usage FFFF:0002, 64-byte feature report without number (F, M, W). Byte 7 of a request is FF minus
the sum of bytes 0 to 6 (F, M).

### Receivers

| Id | Listed as | Id from | Real device |
|---|---|---|---|
| 38EE:0000, 0002, 0004, 0039 | MonsGeek or Akko keyboard | T, W | no |
| 3151:4011 | RongYuan keyboard | T, W, X | F |
| 3151:402D | RongYuan mouse | T, W | T, W (Attack Shark R3, AJ179 Pro) |
| 3151:5038 | MonsGeek keyboard | T, W, M | W |
| 3151:502B | RongYuan keyboard | T, W, M, O | O (MonsGeek FUN60 Ultra) |
| 3151:5006 | RongYuan keyboard | T, W, M | akko-air01-linux (Akko Air01, 3013) |
| 3151:5007 | RongYuan mouse | T, W | W (AJAZZ AJ159 APEX on its dock) |

W and T took their lists from the makers' web drivers, so they are one origin for an id they alone give.

### Cables

Each id was seen on a real keyboard, and is in the maker's list (**M**, `data/devices.json`). Many models share one id.

| Id | Real device |
|---|---|
| 38EE:0005 | F, `devices.extra.json`: Akko Air01, model 4010 |
| 38EE:0040 | V, lines 14 to 21 and 210: MonsGeek M1 V5 TMR ISO, model 4211, firmware 5.01 |
| 3151:4010 | K, `README.md` line 132: Keydous NJ81 |
| 3151:4015 | F: Akko 5075B Plus, model 1042 |
| 3151:4018 | F: Kwumsy K3, model 1074 |
| 3151:4035 | hallforge, `docs/hardware-compatibility.md`: Akko MOD007B ISO HE, model 1778 |
| 3151:5002 | akko-air01-linux, `docs/PROTOCOL.md`: Akko Air01, model 3013 |
| 3151:5029 | F: Akko MOD68, model 3163 |
| 3151:502D | F: MonsGeek FUN60 PRO UK, model 2505 |
| 3151:502F | R, lines 15 to 21: MonsGeek FUN60 Pro; F: model 4258 |
| 3151:5030 | O: FUN60 Ultra, model 2307; M: M1 V5 HE; G: Gamakay TK75 V5 |
| 3151:5041 | F: Siukie ACH105W and PL87W, models 3488 and 3489 |
| 3151:5054 | F: VGN Neon75 Extreme, models 3288 and 3391 |
| 046A:012D | F: Cherry MX8.2 TMR, model 3098 |

**38EE:0040.** Both lists give it to MonsGeek M1 V5 TMR (4212) and M1 V5 TMR ISO (4211), FUN60 PRO ISO (4372), Akko 5098 V5
HE TMR (4208) and MOD007 PC HE (4341), all of the newer command set. F also lists 4466, 4467 and 4505 with no known set.
The same keyboard with firmware 4.02 is 3151:5030 (V, line 21). It is an RY5088 board (chip AT32F405) of the new set. The owner of
a 4211 with firmware 5.01 wrote a driver for it and tried it there (D). What can be changed on each of them: "Settings".

Ids that must be left alone, because the keyboard waits for new firmware there: `BOOTLOADERS` in `models.rs`.

**38EE:0001, 0003, 0009, 000A, 0016 and 0046** (since 2026-12-25): from the maker's own list of models, which is official (sharkfin 5402ec28 `app/src-tauri/data/devices.json`, monsgeek-akko-linux b9bce32b
`data/devices.json`). The keyboard must first answer `8F` with a model that is known. An Akko TAC75 HE shares 0016 and speaks another protocol (`docs/BACKENDS.md` L8-L11 there): it has another usage page and is not opened.

Not listed: the other 3151 ids (only the maker's lists have them, and nobody looked at each);
3151:4002 and 4003, and 05AC:024F (some of these keyboards answer on the interface that carries the typing, F); 379A:1806
(a keyboard on its cable for F, a receiver for W).

### Commands

| Command | What | Sources |
|---|---|---|
| F7 | receiver status | F (real), M |
| F6 0A | send the next command to the keyboard | F (real), W |
| F6 05 | send the next command to the mouse | OM (real), IX (real) |
| 8F | model id, a u32 little-endian after the echoed 8F | F (real), M |
| FC | fetch the answer | F (real), M |

For the settings. "New" and "old" are the two command sets (`gen2` and `yc500` in the sources):

| Command | New | Old | Sources |
|---|---|---|---|
| 83 | stored report rate, byte 2 | not sent | F (real), M |
| 84 | active profile, byte 1 | not sent | O (real), F (real) |
| 85 | not sent | active profile, byte 1 | F (real), K (real) |
| 86 | debounce, byte 1 | not sent | O (real), F (real) |
| 87 | main light, bytes 1 to 7 | the same | F (real), K (real) |
| 88 | light at the sides, as 87; asked only where the maker's list says that there is one | not sent | F (real), M |
| 89 | options; byte 5 swaps W A S D and the arrows | not sent | M (real), F (real) |
| 91 | sleep timers, from byte 8 | debounce, byte 2 | O (real), F (real) |
| 92 | not sent | sleep timers, from byte 1 | Y (real), F (real) |
| 04, a change | profile | not sent | O (real), F (real) |
| 05, a change | not sent | profile | F (real), K (real) |
| 06, a change | debounce | not sent | D (real), O (real) |
| 07, a change | main light | the same | F (real), K (real) |
| 08, a change | light at the sides: only in a trial, or where one showed that it works (`docs/try-it.md`) | not sent | M, F, and GKihlstadius/hallboard e44694eb; none real |
| 09, a change | options | not sent: it overwrites the keys there | D (real), F (firmware) |
| 11, a change | sleep timers | debounce, byte 2 | new: O (real), M; old: F (real), K |

For mice, **OM** OpenMouse-Project/mouse-protocol da38edb5 (AGPL-3.0, facts only) and **IX** codewithwan/innox2-mac 50500d13 (MIT):

| Command | What | Sources |
|---|---|---|
| D3; 53, a change | options, 64 bytes, written whole: polling rate at 9, debounce at 10, sleep at 40 (Bluetooth) and 44 (receiver) | OM (real), IX (real) |
| D4; 54, a change | DPI stages, written whole: the one in use at 2, how many at 3, from 8 left and right, from 24 forward and back, colours from 40 | OM (real), IX (real) |

The status reply, without the report number: answer waiting, keyboard %, mouse %, keyboard offline, mouse
offline, receiver ready, paired (1 keyboard, 2 mouse, 3 both). The meaning of the last byte is from F and X. A
slot that is not paired is not shown. A level of an offline device, or outside 1 to 100, is not used.

F6, 8F and FC send a question through the receiver. None writes a setting: F6 only picks the paired device
(F, W; M reads it as a byte kept in the receiver). We pick the keyboard, and the mouse on the receivers 3151:402D and 5007 only. No source says whether the choice
survives unplugging the receiver. A receiver keeps one answer at a time (M), so a maker's app that asks at the
same moment can lose its answer.

### Not supported

- **The battery of a keyboard on its cable.** F says there is no such command. O reads the level with 82 on a FUN60
  Ultra (new set); K reads it with 83 on an NJ81 (old set), where it says 0 while the cable charges it. That is one source for each
  set, so neither is sent. The keyboard is listed by name, without a level.
- **Charging.** M reads byte 3 of the status as "charging"; F, W and T read it as "keyboard offline", and W saw
  it on a 3151:5038. We read it as offline and report no charging.
- **Mouse model names.** A mouse is named by its family; it is asked its model id only when its settings are read.
- **Other receivers** that T and W list (other 3151 products and other vendors): no source used here saw one work and says
  whether it belongs to a keyboard or a mouse.
- **Mouse buttons.** OM and IX change them on real mice with the same bytes (`50`, profile, button, and four bytes from byte 8), and `D0`
  reads them. But `50` is on the list of commands that are never sent, because it writes the model number elsewhere in the family. The
  owner approved it for the ids where both saw it work, and there is none: OM saw 1755 and 1851, IX 1506. So the buttons stay closed.
- **Ripple control of mice** (bit 2 of byte 12). OM and IX call it ripple, d3m3nk0/attack-shark-r2-r3-linux and three others motion sync. It is
  written back as it was read. Lift-off distance (byte 52) and straight lines (byte 53) can be changed since 2026-12-24.
- **3151:5026** (Attack Shark X82 Pro HE): T reports a level 20 to 30 points too high while its cable charges
  it, and nothing in the reply says that the cable is in.

### Settings

**Which command set.** One byte means different things in the two sets: 01 and 02 reset one of them, 11 is sleep in one and
debounce in the other. A model is asked its settings only when its set is certain:

- 130 models of the new set and 34 of the old: F names the set, and the chip in the maker's board name in M says the same
  (`rongyuan/boards.rs`).
- 55 more, of many makers: their owners had them read, and the answers show the set (`rongyuan/seen.rs`; F, and E for 3417:
  ravileal/epomaker-linux 792cf516, `docs/HARDWARE-LOG.md`).

15 keyboards with a YC3123 chip, since 2026-12-24: the maker's list, the chip in the board's name and five real keyboards of that chip agree.

29 named models do not pass, most of them with an RY6602 or RY6609 chip; they keep their name and get no settings.
The keyboard then has to prove its set: 89 must come back as options on a new one, and 92 must hold timers on an old one.

**What can be changed.** By cable only. What two separate sources say of a command set can be changed on every model of that set; the reason a model
belongs to it is above, and the keyboard proves it before anything is written. The list, model by model, with what was seen on it:
`docs/research/input/rongyuan-models.md`.

| Setting | New set, 161 models | Old set, 73 models | Sources |
|---|---|---|---|
| Profile | 139 | 47 | F, O, G, M; F, K, Y. How many: the smaller of the numbers in F (`profiles`) and M (`layer`). Both are the maker's, so it is a lower bound, not a proof. A model in one list only: no |
| Light effects | five, 160 | four, 72 | F, O, G, M; F, K, Y |
| Brightness | 160 | 72 | the same |
| Speed | 160 | seen only | new: the same. Old: F and K, Y differ on the scale |
| Colour | 15 | 17 | where someone saw which byte means one fixed colour, and 594, 2730, 2755, 2782, 2874, 2949, where F and M say the same |
| Sleep timers | the 101 that work without a cable | no | O, G, M |
| Debounce | all | 49 | D, O, G, F; F, K. 0 to 10 ms; old set 1 to 10 |
| W A S D and arrows swapped | all | no | M, D, G, O, F |
| Keys, press depth | 124 and 118 | 32 and none | `docs/research/input/remapping.md` |
| Number for letting go of a magnetic key (`65` with table 1) | only after "Try it" | none | G: from the bottom; PlayerintheBUG: from the top; O: not known. Lines: `docs/try-it.md` |
| Dead zone at the top of a magnetic key (`65` with table FB) | only after "Try it", firmware 4.00 and up | none | G and PlayerintheBUG, from the maker's app; F: in the firmware of one model. Lines: `docs/try-it.md` |
| Dead zone at the bottom of a magnetic key (`65` with table 6, 0 to 1.00 mm, counted from the bottom) | 118 | none | G, from the maker's app; O; PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux e805f865; F, from the firmware. Lines: `docs/research/input/remapping.md` |
| A key that does several things by depth (`65` with table 4, 0.5 to 2.5 mm, and with table 8, four bytes that hold nothing at the last moment; `0A` and `8A` with the layers 2 and 3; `E5` with table 4 and with `0A`) | 2949 and 2268 | none | F, from the firmware of the 2268; echtzeit-solutions/monsgeek-akko-linux b9bce32b for the 2949; G and PlayerintheBUG e805f865 for the tables and the layers. Lines, and where they differ: `docs/research/input/remapping.md` |

**Closed, and why:**

- **Sleep, old set.** Two sources set it with 12. 12 overwrites stored pictures on the new set and is never sent.
- **Options, old set.** F, K and Y differ on a bit, and one bit locks the keyboard.
- **Reactive, old set.** K says that one of its bytes is what sets it off, F says speed. Open where it was seen (1882).
- **Debounce, old set:** 69, 138, 447, 768, 909, 946, 983, 1025, 1042, 1192, 1259, 1466, 1549, 1604, 1637, 1694, 1721, 1748, 1778, 1951, 2399, 2567, 3160,
  3161. F does not list the setting for them.
- **Colour elsewhere.** 7 or 8 is one fixed colour, depending on the board, and only the maker's app says which. On 2268 firmware and app differ; on 4211 and
  4212 D says 7 and F says 8. Since 2026-12-26 the owner of such a keyboard can find it out: [try-it.md](try-it.md).
- **Light of 1151** (known harm): it stores each colour at 40 % of what it was given, so every write makes it darker (F).
- **Light of 2299:** the maker calls the board "no light". That is from its name alone.
- **Report rate.** 03 is never sent. The FUN60 Ultra stores the rate and does not use it (O).
- **29 names with an uncertain set, and the receivers of keyboards**: read as far as before, not changed.

**4211 and 4212.** D switched profiles and light effects on a real 4211, and changed debounce and options and read them back.
Its commit does not say which option; what each byte means it read in the firmware. Its transport is adapted from M, so the two are one
source for a command; F is the second one for 09. 4212 is the same entry as 4211 in F and M but for the key layout and one
letter of the board name.

- **1308 MonsGeek M5W** gets no settings: its owner reports that a question to its receiver upsets the keyboard while both are
  plugged in (TheReaperJay/monsgeek-linux-firmware-driver b75d3406, `.planning/PROJECT.md` line 39).
- **Profiles.** No command says how many there are. For 4211 F lists two; D read four from the keyboard and from its memory.
- **Light.** Whether 7 or 8 means one fixed colour differs from board to board, so a colour is shown only for the boards named
  above (`boards.rs`). On the old set the sources differ on the scale of the speed; it is shown for the X86, the K86 and the B75 PRO. A light that was switched off with a key can still report its effect.
- **Sleep, old set.** It is set with 12, which overwrites stored pictures on the new set. 12 stays refused for all.
- **Debounce.** M takes up to 50; D, F and G end at 10, and so do we.
- **Report rate.** The FUN60 Ultra stores it and does not use it (O), so it is not shown for it and its sisters. Elsewhere it is
  shown as the stored rate. The old set has no agreed command.
- **Options.** Only the swap of W A S D and the arrows is shown. The rest goes back as it was read, and nothing is written when a
  byte holds something no source knows. On the old set the sources differ on byte 1.
- **Memory wear.** One change writes once, is never repeated by itself, and is left out when the value is there already.
  0.5 seconds before and 1.5 seconds after it nothing is sent.
- **Busy.** A keyboard that is saving sends the question back (O, line 18), which looks like 0. It counts only when it came twice
  with a good answer to 8F after each.

### Mice

Code: `rongyuan/mouse.rs`, `rongyuan/mice.rs`. A mouse is asked its model id through its receiver. 53 ids go on.

- **Which family.** The maker's app has one class of commands per model. The records are in ravileal/epomaker-linux 792cf516,
  `crates/epomaker-registry/data/inventory.json`: `CommonMsPan1080`, with the cable 3151:4026 or 402A. OM read or changed five of them on real
  ones. 2285 (Lingbao M5 Pro) is not in the records; OM read it on a real one. The mouse must then answer D3 as such a mouse does.
- **Separate.** OM started from the maker's web page, IX from what its owner's mouse and the maker's app do. IX came later and names no other
  project; the two differ in how DPI down is written and in bytes 17 and 18, so neither was copied.
- **Seen:** 1755 AJAZZ AJ159 APEX (3151:5007) and 1851 AJ179 PRO (3151:402D): OM, `docs/ajazz-*.md`, every setting written, read back and put back.
  1893 Attack Shark R2: OM, `src/gearhub/index.ts`. The others: nobody we know of.
- **DPI:** 50 to the lower one of the record's highest value and that of the sensor in OM, in steps of 50. Only for the sensors PAW3395 and PAW3950;
  not on 3053, whose record says 3200. The number of stages can be changed only where the mouse reports eight places: there IX
  switches one off with 0, and the two captures of OM show such places.
- **Polling rate:** to 8000 Hz where the maker's name of the board says 8k, else to 1000. The name is one source; OM set or read 8000 on five of these.
- **Sleep:** the times that both offer: never, 30 s, 1, 2 and 5 minutes.
- **Debounce:** 0 to 10 ms. Not on 3441, which stores twice the value.
- **Bytes 17 and 18** of the options: OM and the maker's app write FF 08, IX what it read. We do as OM did on the models of our two receivers.
- **An old answer.** The receiver can still hold the block from before the change. So it is asked for something else first, and an unchanged
  value is asked for again before it counts. The change itself is sent once.
- **Closed:** 1506 VortexSeries INNO X2 PRO (IX alone knows its limits, and wrote bytes 17 and 18 the other way); 3016 Attack Shark R2, 3309, 3310 and 3485 R3
  (other chip and command class in the maker's records, against OM's catalogue); any profile but the first; every id not listed; a mouse on its
  cable, whose USB ids are not in our list.

### Model names

`rongyuan/seen.rs`: ids a real keyboard gave itself. `rongyuan/names.rs`: the ids of Akko, MonsGeek and Attack Shark keyboards for which F and M agree on USB ids,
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

Added 2026-12-24, for what is stored in a mouse and for newer features. Facts only; details and links in
`docs/research/input/logitech.md`, "Stored profiles":

- **P** hex-dump/perihub b1e940cd, with reports of real devices in its issues.
- **OL** AprilNEA/OpenLogi 7e4aa67d and pull requests 1712, 1729, 1892, 2663.
- **OM** OpenMouse, `mouse-protocol` da38edb5.
- **G** rgbgui (G502 Lightspeed). **C** charlotte 3043dd52 (G502 Hero).

Nothing was tried on a device by us. No report descriptor was read.

**Seen on a real device** (a user's screenshot, Device Center 0.1.22, Linux, 2026-12-24): a G502 X LIGHTSPEED by its Lightspeed
receiver. Its name, kind, resolution (2400) and report rate (500 a second) are read. Changes were not tried: its onboard profiles are on, so
both are read only. The system's list had its battery as "G502 X LS", a keyboard.

### Receivers

USB interface 2 (S `base_usb.py`), collection FF00:0001, output reports 0x10 (6 bytes) and 0x11 (19 bytes). If an
interface has no such collection or reports, the receiver is not found and nothing is sent.

| Id | Receiver | Ids from | `logitech-djreceiver` |
|---|---|---|---|
| 046D:C52B, C532 | Unifying | S, K | yes |
| 046D:C539, C53A, C53F, C541, C545, C547, C54D | Lightspeed | S, K | yes |
| 046D:C53D | Lightspeed | S, P, OM | no |
| 046D:C543 | Lightspeed | K, P, OM | yes |
| 046D:C548 | Bolt | S, K | no |

Slots 1 to 6 are asked, each with one ping. A receiver answers for an empty slot (error 08: not listed) and for a
device that sleeps or is off (09, 04: shown as off, asked nothing more). The split between 08 and 09 is from S
only (`base.py`). A device keeps its name while it sleeps; one that never answered has the receiver's name.

### Cabled devices

Id in K's `hidpp_devices` list; interface 2 from S (`descriptors.py`, `base.py` L170-L173). Collection FF00:0001 is
assumed. No source used here saw these USB ids on a real device.

**On interface 1:** 046D:C08B G502 Hero (S `descriptors.py` L419; MO on a real one) and C099 G502 X (OA on a real one), both collection FF00:0001:
[popular-mice.md](popular-mice.md), note 3. What the mouse's own buttons type can arrive there too; nothing of it is kept or shown. No keyboard of this
kind is listed.

**Two more on interface 1** (2026-12-28): 046D:C092 G102/G203 Lightsync and C332 G502 Proteus Spectrum. The interface is in two projects that do not come from each other: S `descriptors.py` L424 and L429, and
CalcProgrammer1/OpenRGB 04aeccb4 (GPL-2.0) `LogitechControllerDetect.cpp` L1543 and L1753 (interface 1, page FF00, usage 2, which is the long report of the same collection). The ids are also in R `data/devices/` and P `docs/devices.md` L218 and L226.
OpenMouse read the memory of a real one of each (`mouse-protocol` ef29e64d, `onboard-profiles.test.ts` L160-L226 and L277-L305): format 4 with 6 buttons and one profile, and format 2 with 11 buttons and three. Our tests change exactly those bytes and put
them back. Nobody is known to have changed anything on them with these commands, and it is said. **Closed, one source for the interface:** C084, C085, C08C, C083, C08F and C09D (OpenRGB), C07D, C07E, C08E and C093 (S). **Closed, keyboards** (G213, G512, G815, G Pro
and others): what is typed comes over the same interface (P `direct.rs` L1003-L1016).

046D:C081 G900, C082 G403 Wireless, C086 G903, C087 G703, C088 G Pro Wireless, C08A MX Vertical, C08D G502
Lightspeed, C090 G703 Hero, C091 G903 Hero, C094 G Pro X Superlight, C343 G915 TKL (keyboard).

### On Bluetooth

Added 2026-12-24. The same HID++ 2.0, with the device index 0xFF and long reports (0x11) only. Low Energy only. More sources, all read 2026-12-24:

- **FW** fwupd/fwupd f35a5096: `plugins/logitech-hidpp/README.md` L142-L144, `logitech-hidpp.quirk`, `fu-logitech-hidpp-common.c` L92-L96: devices on Bluetooth
  "require all the reports to be long".
- **CS** MikalaiBarysevich/CleverSwitch: `docs/architecture/macos-ble.md`, `src/cleverswitch/gateway/gatt_channel.py`. Used with real keyboards and mice.
- **MS** mironiasty/mac-mx-switch: `README.md`, "How it works" (MX Keys, MX Master 4).
- **MXC** spenceriam/MXControl: `docs/BLE_STATUS.md`, an MX Master 2S on Linux through BlueZ.
- **ME** sorrynofocus/MxErgoProbe: `docs/start-chat-with-chat-gippity.md`, the HID collections of a real MX Ergo on Windows.
- **RM** report maps of real devices: hifihedgehog/HIDMaestro `profiles/logitech/mx-master-3s.json`, `mx-anywhere-3s.json` (from libinput recordings);
  darthcloud/bt_traces `hid_descriptors/MXS2_mouse.txt`, `K600_KBM.txt`.

The files of CS, MS, MXC, ME and RM were read at the head of their main branch; the commit was not noted.

**What is typed is never read.** This decides the way on each system:

| System | Way | Why what is typed cannot arrive |
|---|---|---|
| Linux | the maker's GATT characteristic, through BlueZ | It is another service than the HID service with the keys. One characteristic is asked for by its UUID, and its notifications come through a socket of their own (`AcquireNotify`). No signal of the bus is subscribed to |
| Windows | the HID collection FF43:0202 | Windows makes a device of every top-level collection. The one of the keys is another device, and is not opened |
| macOS | none yet | IOKit has one device for all collections, as Linux has: OL `crates/openlogi-hid/src/transport.rs` L73-L83 |

**macOS is left out**, for two reasons. `CoreBluetooth` could reach the same characteristic (CS, MS do), but it is a new binding that nobody here can run. And harm is known there: on
macOS 26.6 HID++ questions to an MX Master 3 and an MX Mechanical by Bluetooth, sent while the radio was busy with another device, left both without any input until a system process was
ended; Bluetooth off and on did not help (OL `docs/DECISIONS.md` L36-L50). A system's battery entry is still listed. It needs a Mac and one of these devices.

On Linux `hidraw` is **not** used: a device on Bluetooth has one node for all its reports, for a keyboard also what is typed (P `crates/perihub-core/src/hidpp/direct.rs`
L38-L55; RM: keyboard, mouse and FF43:0202 in one report map), and `hidraw` hands every report to everyone who has it open (K `hidraw.c`,
`hidraw_report_event`). So there is **no udev rule** for these devices, and a test sees to it that none is made.

| Part | Value | Sources |
|---|---|---|
| Service, characteristic | `00010000-0000-1000-8000-011f2000046d`, `00010001-…` | CS, MS, MXC |
| Bytes | 18: feature index, function and software id, 16 parameters. Not 0x11 and 0xFF | CS, MS. MXC sent another layout; read as this one, its answers fit: index 2, function 0 gives the ids B019 and 4069 of that mouse |
| An answer comes the way its question went | | CS |
| Written with response | without it, writes were lost | CS |
| On HID: collection FF43:0202, report 0x11 of 19 bytes | | OL `transport.rs` L239-L279, ME, RM |

The Linux way was seen to work by MXC only, and the steps were tried here only against a BlueZ of our own (`bluetooth.rs`, tests).
A device is never connected, disconnected or paired by us. One that is not connected is not asked.

**Which devices.** The id on Bluetooth has a kind and a name in one of these, most in two: S `docs/devices/` ("btleid"), K `hid-logitech-hidpp.c` L4984-L5030, R
`data/devices/`, FW. An id on "btid" (classic Bluetooth) is not taken.

- Mice: B012, B017, B01E MX Master; B013, B018, B01F MX Anywhere 2; B015 M720; B019 MX Master 2S; B01A MX Anywhere 2S; B01B M585/M590; B01D MX Ergo; B020 MX
  Vertical; B021 M350; B023 MX Master 3; B025 MX Anywhere 3; B027 M575; B028 MX Master 3 for Business; B02A, B02B, B02C, B032 Signature M650, M550, M750, M650 for
  Business; B02D MX Anywhere 3 for Business; B031, B033 Lift; B034, B035 MX Master 3S; B037, B038 MX Anywhere 3S; B042 MX Master 4.
- Keyboards: B33B K780; B34D K850; B350 Craft; B353 K600 TV; B35B, B363 MX Keys; B365 POP Keys; B366, B367 MX Mechanical; B369 MX Keys Mini; B36F, B370 K650; B377
  K380s; B378 MX Keys S; B383 Wave Keys; B391 K980.

**One device, one entry.** On Linux the kernel has the address of the device (`HID_UNIQ`), and so has the system's entry of its battery: that joins them, not the name. The same
device at its receiver is another entry, off while it is connected by Bluetooth: of two with one name, the one that is on is listed. Nothing else ties them together, because
the number that would is with feature 0003, which is never asked. With two devices of one model, the one that is off is then not listed for each that is on.

**Not read:** the firmware version. It is feature 0003, on `NEVER_SENT` because it carries serial numbers.

**Known to do harm:** a K380 (046D:B362, classic Bluetooth) ends its link when it is sent a HID++ ping
([patatabollente/k380-mac-linux-fix](https://github.com/patatabollente/k380-mac-linux-fix), README, "Solaar Conflict"). It and B342 are not on the list. Left out too: gaming
devices on Bluetooth (B024, B354, B35F, B389 and others), and B34E, which FW calls MX Mechanical and S does not.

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

**Can a Unifying receiver be opened without what is typed? No** (asked again 2026-12-24, K at the same commit).

1. The driver puts the receiver into that mode with a report to the same interface as HID++ (`hid-logitech-dj.c` L1364-L1434). From then on what is typed at every keyboard behind it comes there as
   reports 0x20 and 0x21 (`logi_dj_raw_event`, L1793 on).
2. The driver passes them on and does not stop them: only a negative answer would (`hid-core.c`, `__hid_input_report`), so `hidraw` gets them as well (`hid_report_raw_event`).
3. `hidraw` copies each report to everyone who has the node open (`hidraw.c`, `hidraw_report_event`, L667 on). There is no way to ask for some reports only, and a report leaves the queue only by
   being read. A program that waits for an answer reads what is typed meanwhile. Dropping it afterwards is not "never read".

So it stays closed, and the udev rule gives no access. **What would be possible for a mouse, and is not built:** the driver makes a HID device, with a node of its own, for each device behind the receiver, and sends
HID++ through it with the right slot (`logi_dj_ll_raw_request`, L1456 on). The node of a mouse gets the reports of that mouse only (`logi_dj_recv_forward_dj`, L1216 on), and its report descriptor says
whether it can type. But each of its movements and clicks would be read, and `docs/devices.md` promises that what is moved is not read either. That is for the owner to decide. OL
passes these nodes over, because asking them ran into long waits (`transport.rs`, `is_receiver_child_node`).

Where the system reads the battery we ask no battery, list only devices that said their name, and show one entry
with the system's battery (`dc_api::input_devices::beside`). Where we read it, our entry is never merged with a system entry of the same name: it can be the same
model over Bluetooth. A device the kernel handles but reads no battery from shows none.

**Which entry is whose** (K, read 2026-12-24; `logi_dj_recv_add_djhid_device`, `hidpp_unifying_init`, `hidpp_initialize_battery`). Names do
not tell: the kernel has the short name the receiver keeps, we have the one the device says. The place does:

| In `sysfs` | What it says |
|---|---|
| `power_supply/hidpp_battery_N/device` | The HID device of the mouse or keyboard. N only counts up, in the order they were found |
| The directory above that | The receiver's HID device, with `HID_PHYS=<path>` |
| `HID_PHYS=<path>:<slot>` of the device | The slot, 1 to 7: the device index of HID++, which is what we ask |
| `HID_ID` of the device | Its wireless product id, the same for two of one model |
| `HID_UNIQ`, `serial_number` of the battery | The serial number from the receiver's pairing table |

So the entry in the slot we asked is that device's battery. The serial number only makes the id by which the system's list has the entry (`UPower` or
the kernel's own), as a keyed hash. If a device below the receiver has no such path, or two have one slot, no slot counts and name and kind
decide. If another device is in the slot than before, the old name is dropped and the receiver is asked at once. On a cable the entries below the
same USB device count, for every maker.

Still listed twice, because nothing ties them together: a device whose receiver the kernel does not split, by another name than
the system's (receivers of other makers); a mouse on a cable that we do not list (G502 X) while its receiver is in.

**Kind.** At a Lightspeed receiver the kernel gives every device a keyboard with lights, for the macros of a mouse, but a pointer only to mice and to
the keyboards B309 and B30C (K `logi_hidpp_recv_queue_notif`, `logi_hidpp_dev_conn_notif_equad`, `kbd_builtin_touchpad_ids`). So there one with
a pointer is a mouse, also when `UPower` says keyboard (`dc_core::peripheral::is_mouse_with_keys`). At a Unifying receiver the device says what
it has, and a mouse with keys looks like a keyboard with a touchpad: it stays a keyboard, as with any other device that has all keys, their
lights and a pointer.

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
| Whether onboard profiles are on | 8100 | f2 | f1, only a mouse without a profile of its own | OL 1729 (G502 LS) | S, OL |
| Stored profile: DPI, stages, rate, buttons | 8100 | f0, f4, f5, fB | f6, f7, f8, f3, fC | P, OL, G, C ([which](#stored-profiles)) | S, R, P, OL |
| Resolution, newer mice | 2202 | f1, f2, f5 | f6 | none seen | S, OL |
| Report rate, newer mice | 8061 | f1, f2 | f3 | none seen | S, OL |
| Brightness of a keyboard | 8040 | f0, f1 | f2 | none seen | S, OL, P |
| Resolution | 2201 | f1 list, f2 | f3 | S dump G502 LS | R |
| Report rate | 8060 | f0 list, f1 | f2 | S dump G502 LS | R |
| Wheel: steps or free | 2110; 2111 | f0; f1 | f1; f2 | S dumps MX Master 3S, MX Anywhere 3 | logiops |
| Light effect | 8070 | f0, f1, f2, f14 | f3 | S dumps G733, G502 LS | R |
| The turn that frees the wheel | 2110; 2111 | f0; f1 | f1 `00 v 00`; f2 `00 v 00` | S dumps MX Master 3, MX Anywhere 3 | logiops; OL |
| Scroll direction | 2121 | f0, f1 | f2 `mode 00 00` | S dump MX Master 3 | K, logiops, OL |
| Direction of the thumb wheel | 2150 | f1 | f2 `00 i 00` | S dump MX Master 3 | logiops, OL |
| Pointer speed | 2205 | f0 | f1 `hi lo 00` | S dump MX Ergo | OL |
| What F1 to F12 do | 40A0; 40A2; 40A3 | f0 | f1 `s 00 00`; the same; `host s 00` | S dumps K360, K380, MX Keys S | OL |
| Which computer it is with, for 40A3 | 1815 | f0 | never | S dump MX Keys S | OL |

**logiops**: PixlOne/logiops d3a6685e, `src/logid/backend/hidpp20/features/SmartShift.cpp`, GPL-3.0, read
2026-12-23. The dumps are decoded text: they show the value the device gave, and that S set it.

What a device offers is built from what it says:

- **Resolution:** the sensor's list (first sensor). An uneven list can only be read.
- **Report rate:** the rates of its mask, 1 to 8 ms.
- **Onboard profiles on:** the profile in the mouse decides. [Below](#stored-profiles). Not known, or not a mouse: read only.
- **2202, 8061:** only while no profile of the mouse's own decides. **8040:** only with a highest value of 100.
- **Wheel:** only the mode byte is written; the other two are 0, "leave as it is". It is the same meaning as
  `WheelMode`. The speed at which a fast turn frees the wheel is left alone.
- **Lights:** the main zone and the logo; effects off, static, breathing, spectrum. **S** sends an effect's index
  in the zone, **R** its id, so an effect is offered only where the two are equal. A light can be changed only on a
  device without onboard profiles (R writes them into the profile otherwise). The last byte is 0: not stored (S;
  R writes 1, to flash). Period: the one the device names, else 5 s. No speed is chosen.

Added 2026-12-24, for mice and keyboards of offices, by Bluetooth and at every receiver we open. Code: `logitech/office.rs`; how each source writes them: S
`settings_templates.py` L272-L297, L471-L476, L504-L531, L698-L742. "Nobody has tried it" is said of all of them, and of every setting over Bluetooth.

- **The turn that frees the wheel:** quarter turns a second (OL `smartshift.rs` L33-L37). S sends 1 to 49 and 255 for "never", OL any but 0, and calls 255 "permanent ratchet": 2 to 49 and
  255 are offered. 1 is left out: S shows it for a wheel that turns freely, too. The first and third byte are 0, "as it is". A wheel set to another speed can only be read: it
  could not be put back.
- **Scroll direction:** offered when the wheel says it can (f0, second byte, bit 3). Bit 2 is written, bit 1 (how finely it counts, which the kernel uses) goes back as it was. Bit 0 would send the
  turns to a program: never written. If it is set, or anything the sources do not agree on, the wheel can only be read. The kernel sets the usual direction again whenever the device connects
  (K `hid-logitech-hidpp.c` L3915-L3921), so the page says that the change can be lost.
- **Thumb wheel:** the first byte would send its turns to a program: always 0, and only read while it is 1.
- **Pointer speed:** 256 is the usual one. S takes 46 to 511; 20% to 195% is offered.
- **F1 to F12:** 1 is what is printed beside them first, 0 is F1 to F12 (S, OL `write/fn_lock.rs` L1-L22). 40A3 keeps it for each computer. An MX Keys S ignores a change for "this one" (0xFF), so the
  real number comes from 1815 (S, OL), and an answer must name the same one. Without 1815 it is 0xFF, as in both.
- **Light of the keys** (1982, version 3; added 2026-12-24): f0 gives on, options (bits 3 and 4: 1 automatic, 2 set with its own keys, 3 chosen by a program), what it can, effects, level and three times
  (steps of 5 s, low byte first); f2 how many levels and the one it shines with; f1 writes on, options, effect (FF: as it is), level, the three times, and is kept in the keyboard. Three origins:
  Logitech's own paper (`x1982_backlight_v3.pdf` in `research/drive-download.zip` of mevdschee/logirgb 210216ec), S `hidpp20.py` L1141-L1161, and OL `backlight.rs` L364-L402 (its own reading of Options+ 2.8).
  A real MX Keys S answered `01 1D 3D 03 00 00 03 00 06 00 3C 00` and `08 00 05` (AprilNEA/OpenLogi de4fc413, `fixtures/devices/mx-keys-s-001/cases/backlight-state.json` L22, L28). Changed and read back on a
  real MX Keys Mini at a Bolt receiver, levels 7, 0, 7 and back to automatic (ByYay/peripheral-studio a7a746b3, MIT, `hardware/write-experiment.json` L15; layout from S), and seen on a real MX Keys S at a Bolt receiver
  (JuhLabs/juhradial-mx 06817758, GPL-3.0, `daemon/src/hidpp/device.rs` L3185-L3213; layout from S). For every other keyboard, and by Bluetooth, "nobody has tried it" is said.
  OL found a fourth time and a third bit of the mode in Options+; the paper calls both reserved. So a keyboard with any of them set is not offered, nor one on which a program cannot choose a level
  (versions 1 and 2: MX Keys, MX Mechanical). Everything else goes back as it was read. Automatic is always a way back; "set with its own keys" cannot be written, but ends by itself at the next start. A light
  that is switched off altogether is only read.
- **Their other keys** (1B04) and 1983 are not here.

Added 2026-12-25 from Logitech's own papers, which are official and enough (`research/drive-download.zip` of mevdschee/logirgb 210216ec; one file for each feature). Nobody was seen to change them, and it is said:

- **Force of the wheel** (`x2111_smartshift_tunable_torque_v0.pdf`, tables 1 to 3): f0, byte 0 bit 0 says that it can be chosen; f1 gives mode, speed, force; f2 `mode 00 force`, 1 to 100 percent of the most it can. 0 would leave
  the mode as it is, but an MX Master 4 wants its mode beside the force (S `settings_templates.py` L762-L764), so the mode it has just told goes back. MX Anywhere 3, MX Master 4 and others with 2111.
- **Light of the keys, on or off** (`x1982_backlight_v2.pdf`, tables 1 and 2): for versions 1 and 2, on which no program can choose a level. f0 gives on, options and what it can; f1 writes on, the same options and FF, "leave the effect".
  Version 1 has no effect; S sends it the same byte (`hidpp20.py` L1156-L1161). A real MX Keys (version 1) answered `01 05 05 00`, a real MX Mechanical Mini (version 2) `01 05 05 7F` (AprilNEA/OpenLogi de4fc413, `backlight-state.json` of
  each): reading only. A bit nobody names: not offered.
- **Performance mode** (`x8090_modestatus_v1.pdf`, tables 1 to 3): f2 says whether a program can change it (bit 1), f0 gives it (byte 0 bit 0), f1 writes `on 00 01 00`, where the third byte names the one bit that changes. **Only version 1**, which
  a G304 and G305 have (S dumps). Newer mice have version 2 or 3 with other bits in the second byte (OpenMouse da38edb5 `mode-status.ts` L7-L20, the four bytes seen on real ones): those are left alone.

Added 2026-12-28. Code: `logitech/office/more.rs`. The first three from Logitech's own papers in the same archive; S has all four, and its dumps show the answers of real devices:

- **Keys that are switched off** (4521, `x4521_disable_key_v0.pdf`): f0 names the keys that can be (bit 0 Caps Lock, 1 Num Lock, 2 Scroll Lock, 3 Insert, 4 Windows), f1 those that are, f2 writes all of them at once: the others go back as they were. A bit
  without a name, or a key that is off and not named by f0: not offered. The paper does not say that it is stored, so the page says that a change can be lost when the keyboard is switched off. S dumps: K380, K600, K780, K850, Craft, MX Keys and its sisters, MX Mechanical, POP Keys.
- **The system the keys are for** (4531, `x4531_multiplatform_v1.pdf`): f0 gives what it can (byte 0 bit 1: a program can choose), how many ways and parts there are, the computer it is with and its way; f1 one part: the way, its number, the systems as bits, the
  versions; f3 writes the computer and the way. The real number of the computer is sent, not FF, which an MX Keys S ignores in 40A3. Two ways for the same systems, a way without a part or a system without a name: not offered. The paper calls the choice persistent.
- **How long the light of the keys stays on** (1982 version 3, the three times of the table above): one time changes, the rest of the block goes back as with a change of the level, and only while the mode is automatic or a level: "set with its own keys" cannot be
  written. 5 seconds to 2 hours; the keyboard's own usual times (f2, bytes 4 to 9) are among the choices.
- **How the crown of a Craft turns** (4600, `x4600_crown_v0.pdf`, tables 2 and 3): f1 gives who gets its turns, the mode (1 free, 2 steps) and three times; f2 writes them, and 0 leaves each as it is. Only the mode is sent. The first byte stays 0: 2 would send the turns to a program instead
  of the system. S `settings_templates.py` L664-L669 has the same.
- **How strongly an MX Master 4 shakes** (19B0): no paper. OpenMouse (`mouse-protocol` ef29e64d, `src/logitech/haptics.ts` L1-L60) recorded what Options+ sends to a real one and what it answers; S `settings_templates.py` L4369-L4408 has the same functions, and OL
  6e55f377 `haptic_feedback.rs` L149-L230 reads the same in Options+ 2.8. f1 gives flags (bit 0 it shakes, bit 1 saving battery) and strength; f2 writes both. Bit 1 goes back as it was; S clears it. The strengths are those of Options+: 25, 45, 60, 100. Another
  bit: not offered. Through its receiver it was changed on a real one; by Bluetooth nobody did. Playing a wave (f4) is not sent.

**Power cycle.** What is in a stored profile is kept (P 385, OL 1892). None of the others is known to be kept. S sets resolution, rate and wheel again when a device comes
back, which says they are lost. Lights are sent as not stored. The interface should say that a change may be gone
after the device was switched off.

A change is sent once. The value shown is what the device says when asked again.

### Stored profiles

DPI, DPI stages, the shift and the first stage, polling rate, buttons in both layers, on two mice and the G502 X Plus the lights, and in format 7 the lift-off distance,
of a mouse with profiles of its own (feature 8100). Layout, checksum and the way it is
written each have two separate sources (`docs/research/input/logitech.md`, "Stored profiles").

- **Which mice:** the mouse decides, not a list of models: memory 1, macro format 1, one to five profiles, up to 16 buttons, and one of these
  format/size pairs: 1/256, 2/256, 3/255, 4/255, 5/255, 7/255 (another layout), 10/255. Any other pair is read only. They are one family because the
  mouse itself names the format, and P, R and S decide by the same number.
- **Only a whole, known profile is written:** its checksum must be right before, the list of profiles too, it must be switched on
  in the list, and it must not be the factory's. The bytes of the change and the checksum differ, nothing else.
- **A copy first:** the whole profile, kept as for the buttons. "Put every original back" returns all that is changed here.
- **Read back whole.** If it is neither the new nor the old one, the old one is stored once more. Then the mouse
  is made to load it, by choosing another switched-on profile and this one again. At least 1 second lies between two writes, and
  at most 100 are made a day.
- **Macros,** allowed by the owner on 2026-12-25 ([stored-macros.md](research/stored-macros.md)): one in one sector that is empty, in macro format 1 and profile formats
  1 to 5. It is read back whole before a button points to it. "Delete" empties a sector again, only when it holds byte for byte the macro this app stored and no
  button of any profile plays it. A profile that is not whole by its checksum, a sector that cannot be read, or a macro that cannot be followed to its end, counts as used. Right before a
  button is written, the macro of ours that it gets and the one that it plays until then are read back. "Put every original back" into a profile that is damaged never
  writes the binding of a macro from the copy: such a button is switched off and named. Seen on a real device by
  others: G502 Hero, G502 Lightspeed; "nobody has tried it" on all others.
- **Never written:** left and right button in both layers, macros of other programs, the lights of any other mouse, names, the list of profiles, the factory's profiles.

| Part | Seen on a real device | All others |
|---|---|---|
| DPI, stages | G502 X (OA), G502 X Lightspeed (P 385, OL 2663), G502 X Plus (P 149), G502 Lightspeed (OL 1892, G), G502 Hero (OA, MO), G305 (P 363), G Pro X Superlight 2 (FE) | "nobody has tried it" |
| Polling rate | G502 Lightspeed (OL 1892), G502 X, G502 X Lightspeed, G502 Hero (OA), G Pro X Superlight 2 (FE) | "nobody has tried it" |
| Buttons, with what they do to the mouse itself | G502 X, G502 X Lightspeed (P 15, OA), G502 X Plus (HI), G502 Lightspeed (G, OA), G502 Hero (C, OA) | "nobody has tried it" |
| Second layer; shift and first stage | the same five (OA; MO; OE for the G502 X Plus) | "nobody has tried it" |
| Lights | G502 Hero (MO), G502 Lightspeed (P 28, KI), G502 X Plus (OE) | not offered |
| Lift-off distance (format 7) | nobody with a log | "nobody has tried it" |

OA, MO, OE, HI, KI and FE are in [popular-mice.md](popular-mice.md), "Sources", with links to what they did.

**A mouse without a profile of its own** uses its factory's, which cannot be written, and no list is made for it. It has the switch
"Onboard profiles": off gives DPI and rate to the computer until the mouse is switched off. It is never switched by itself.
A mouse with its own profiles does not get it: after it, a G403 refused them until its list was written again (OL 1892), and
P says that a PRO X 2 loses what its buttons do. A setting can be changed there without it.

**Each field of format 7 and of the lights, with its two sources.** For format 7: R's [pull request 1676](https://github.com/libratbag/libratbag/pull/1676), 30ffb475, `src/hidpp20.c`, and S's [pull request 3345](https://github.com/pwr-Solaar/Solaar/pull/3345), e924b993, `lib/logitech_receiver/hidpp20.py`.

| Field | One | Two | Here |
|---|---|---|---|
| Rate by receiver, byte 0; by cable, byte 1 | R L2373-L2374 | S L1568-L1569; FE changed byte 0 on a real one | changed: the one of the connection in use |
| First step, byte 2; shift step, byte 3 | R L2375-L2376 | S L1570-L1571 | changed |
| Five steps from byte 4: two axes | R L2377-L2381 | S L1572-L1573; FE changed one on a real one | changed, both alike |
| Lift-off distance, the fifth byte of a step | R L2380 (1 low, 2 medium, 3 high) | S L1574 has the place, FE the same place and names | changed |
| Buttons from 48, second layer from 112 | R L2392-L2393 | S L1584-L1585 | changed |
| Wheel filter (37), two times (44, 46), name, lights, byte 252 | R, S; what the values mean is from one of them, or not settled | | written back as read |
| Lights, block 0 the logo, block 1 the DPI lights (classic formats) | MO on a G502 Hero, `STATUS.md` L341-L346 | P, KI `profiles.py` L15 | changed on the G502 Hero and G502 Lightspeed |
| Lights of the G502 X Plus: block 1, the same in block 3, byte 252 to 0 | OE on a real one, `README.md` L116-L150 | R `src/hidpp20.c` L3691 and its device file | changed |
| Effect, colour, period, brightness | OE `README.md` L134-L139 | MO `STATUS.md` L269-L273 | effect and colour changed; period and brightness stay while the effect does |
| Every other block | the sources disagree | | written back as read |

**First profiles for a mouse without any: closed, 2026-12-24.** The coordinator passed on that the owner allows it under conditions. The one about a cut write of the list is not met: no source saw what a mouse does
then. Steps, sources and the test that would settle it: [popular-mice.md](popular-mice.md), "First profiles for a Logitech mouse that never had any".

### Left out

| What | Why |
|---|---|
| Formats 6, 8 and unknown ones, other sizes | 6: one source for its layout (R). The others: none |
| Stored profiles of keyboards | No second source for their layout |
| Lights in the stored profiles of any other mouse | No two sources say which block is which light |
| Switching onboard profiles off on a mouse that has its own | Known to do harm (above) |
| Buttons by 8110 | Not studied. The buttons of a mouse by 1B04 are [below](#buttons-that-report-to-the-app-1b04). Keys of a keyboard by 1C00 can be changed since 2026-12-26 (`docs/try-it.md`) |
| Nano receivers (C52F, C534 and others), 27 MHz receivers | Not asked for in this step; on Linux the kernel runs C52F and C534 |
| 046D:C095, C098, C09A, C09B (cabled) | No source gives their interface. They work through the receiver |
| Cabled devices not in K's list | One source for the id, or no battery |
| Classic Bluetooth (K380, K480 and older) | No channel of its own beside what is typed; a K380 is harmed ([On Bluetooth](#on-bluetooth)) |
| HID++ 1.0 registers (old devices) | Not in this step: listed as there, without a level |
| 0x1001, 0x1F20 (voltage) | No percentage from the device |
| Other cabled G devices on interface 1 | Mice: one source for the interface. Keyboards: what is typed arrives there too |
| 0x1982 keyboard backlight | Built: automatic, levels and the three times (version 3), on and off (versions 1 and 2). Not built: the effects |
| Profile formats 6 and 8 of 0x8100 | No paper of Logitech's on 0x8100 is published, and two sources on the layout were not found |
| 0x1990 | One source (S) |
| 0x8071 lights | To write, the program takes the lights over, and there is no read-back. Looked at again on 2026-12-26: `docs/try-it.md`, "What stayed closed" |
| 0x2121 how finely the wheel counts | The kernel sets it |
| Firmware, reset, pairing, register writes | Never; on `NEVER_SENT`. Another computer (1814) and keys kept in the keyboard (1C00) came off it on 2026-12-26 (owner; `docs/try-it.md`). 1B04 passes only as below |

## Buttons that report to the app (1B04)

Added 2027-01-01, on the owner's order to build mouse buttons. Code: `crates/dc-protocol/src/input/logitech/divert.rs` and `crates/dc-api/src/input_devices/buttons.rs`.

**Sources, read 2027-01-01.** Official: Logitech's own paper `x1b04_specialkeysmsebuttons_v6.pdf` (the commands, their flags and events) and `x1d4b_wireless_device_status_v0.pdf` (the mouse being
connected again), both in mevdschee/logirgb 210216ec, `research/drive-download.zip`. Beside them pwr-Solaar/Solaar e7304c4c `lib/logitech_receiver/hidpp20.py` and PixlOne/logiops d3a6685e
`ReprogControls.cpp`. Which buttons a mouse has, and what each allows, the mouse says itself (`getCidInfo`); that is what the rule H2 asks: nothing is guessed from another model.

- **Sent:** `getCount`, `getCidInfo`, `getCidReporting`, and `setCidReporting` with exactly the flags 0x03, 0x33 (to the app, with the movement) and 0x02, 0x22 (back). The bits that keep a diversion in
  the mouse (0x04, 0x08), a remap, analytics, raw wheel and `resetAllCidReportSettings` are refused by the guard. So are the left and right button (0x0050, 0x0051).
- **Only mice,** decided by what the device says it is. Keyboards are never asked.
- **Goes back:** when no action is chosen any more, when the app ends, by a copy of the app that holds a pipe when the app dies (in a session of its own, started again if it dies), and at the next start from
  a note on disk written before the first diversion. A mouse that is switched off forgets it by itself.
- **One owner:** only the app takes and gives back buttons, and holds a lock beside the note while it runs. `dcx` does neither then, and refuses `set` and `clear`. A button whose answer is lost is asked
  about again, three times in all, and then given back, with the reason on the page.
- **Two people logged in:** the lock is per data folder, so it does not stop a second person's app. On Linux the app asks `loginctl` whether its session is the one in front and takes buttons only then. Windows
  and macOS are not asked: there each one's app can take the same mouse. The page says so.
- **Read:** which of the taken buttons are held (never what is typed), and, only while a button with a movement is held, how far the mouse moved. A move under 50 counts of the sensor is a press. That number is our own.
- **Not tried on any real mouse.** It is said on the page and in `dcx input buttons`.
- **Not built:** macOS by Bluetooth and a Unifying receiver under Linux (what is typed passes there). On macOS no Bluetooth device is opened at all, by this listener or anything else in the input
  transport: an interface is taken only when it is on USB (`crates/dc-transport/src/input/macos.rs`, `inspect`, with its test), and the Bluetooth channel is built for Linux alone. So nothing of
  a Bluetooth mouse passes through the app there.


## Lights that follow (no new commands)

Added 2027-01-01. `crates/dc-api/src/live_lights.rs` changes a light's colour through the same change as the one a game or the program in front makes (`set_for_now`): it goes out only
where a change is **known not to be stored** (`dc_protocol::input::unstored`, with each entry's source), and the guard lets nothing else through. Today: Razer Basilisk V3 (0099), V3 Pro (00AA,
00AB) and V3 Pro 35K (00CC, 00CD), VIA keyboards, and Logitech devices whose light the device says is not kept. A change the device does not confirm ends it for that light. The light
from before is written to disk first and put back when following stops, at quit and at the next start; a change by hand ends it for that device, a scene ends it for the lights it sets, and a game or a dark screen pauses it. The old light is synced to the disk once. The last three colours go, not synced, to a small file of their own in the session's runtime folder (the data folder where there is none), each before it is sent: the old light
goes back only while the device shows what was sent (near enough: a device rounds a colour, and some keep its brightness apart), so after the computer was switched off a light that kept the followed colour is left as it is. While lights
follow, they are read again every 10 seconds, so that what another program set ends following; a moving colour can write over it before that. A refused old light stays on the disk until it shows or the person
chooses another. A level of sound is used only while the stream was seen to be on the monitor and `pactl subscribe` reported no change since; after a change the source is asked again first. A move that the system reports later than it happens could let half a second through. For the
sound only the monitor of the default output is recorded, and the app checks that the system did connect it there; otherwise it records nothing. No SteelSeries,
Corsair or other light is changed by it. The screen (X11, Windows) and the sound level (Linux, `parec`) are read only while it is on and are kept nowhere. Not tried on a device.

**Left out of G HUB, Options+ and Synapse, and why**

| What | Why |
|---|---|
| Logitech's newer lights (8071, G502 X Plus and others) | On `NEVER_SENT`: the program takes the lights over and nothing reads them back. Logitech's papers `x8071_rgbeffects_v4.pdf` and `x8081_perkeylighting_v0.pdf` are public (mevdschee/logirgb 210216ec); opening it needs a yes from the owner |
| Razer lift-off distance and calibration (0B 02 to 0D) | Calibration never. The distance (0B 0B) waits for the owner; the sources disagree on its bytes |
| Razer own effects for each key (Chroma Studio) | Keyboards: not this work's files; custom frames are not studied here |
| Logitech's Actions Ring | It needs a menu window at the pointer that takes no focus, which Wayland gives no program; not built |
| Effects that follow a game or Hue lamps | Each game has its own integration with the maker's program; Hue would use the network |
| Microphone effects | [A plan](research/microphone-effects.md) |
| Headset THX and equalizer the headset does not have | A virtual sound device on Windows and macOS; on Linux the sound correction of Bluetooth headphones exists (`soundfix`) |
| Lua scripts, Flow, sharing and accounts, firmware, Logitech feature 0003 | Left out on purpose |

## SteelSeries

Vendor `1038`. Batteries of wireless mice and keyboards, and the settings and buttons of those that can tell them. Read
2026-12-23 and 2026-12-24; nothing was tried on hardware by us. Research, with everything that stays off and the test that
would settle it: `docs/research/input/steelseries.md`.

**When two sources are two (2026-12-24, with the rule at the top).** Until then GG, the maker's software, was one source, whoever
read it. Now projects that each read GG on their own (its definition files, its web app, a capture of its traffic, a
description for a clean room) and did not take it from each other are separate, and the firmware is separate from GG. Two readings
of GG alone are still not enough here: one of the two is a real device, a capture or the firmware. A project that took a command
from another adds what its own device answered, not the command.

Short names, with where each comes from.

| Key | Project | Origin |
| --- | --- | --- |
| R | flozz/rivalcfg `189ff05f` (WTFPL), its issues and pull requests | captures of GG; each owner in an issue is named |
| G | gort818/aerox3-wireless `aa1020d4` | own captures |
| M | WilliamWinterDev/mouseforge `049f45a0` (MIT) | battery from R; own captures of GG, which ask `92` |
| W | mlkonrad/mousework `99d3824e`, `mousework/probe.py` | GG, described by others for a clean room; its Rival 3 Wireless was run on the mouse |
| O | GUHPY/OpenGG `620f4b3a`, `docs/protocol.md` | own captures and tests on an Apex Pro TKL Wireless Gen 3. The scale of the level comes from R and was not compared with GG |
| X | aw2p/APEX `1fd6a75a`, `docs/RESEARCH.md` | asks as O does; read on an Apex Pro Mini Wireless |
| S | milescoviello/steelmc `e957348f` (MIT) | the devices' firmware and GG; run on an Aerox 9 Wireless |
| V | Ven0m0/steelseriesgg-rs `117e08f1`, `src/devices/hid_reports.rs` | report rate command from R, its question from W; both run on a Rival 3 Gen 2 by a contributor, 2026-11-17 |
| F | MrMati/rival_re `4f5a3e12` | the firmware of the Rival 3 Gen 2, read by hand |
| B | ovurrsl/webGG `13441a9a`, `docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md` (all rights reserved; facts only) | knows the commands from GG and R; its owner recorded answers of an Aerox 3 Wireless Gen 2 before and after changes, 2026-12-10, firmware 1.1.6. Its page on the Rival Pro, `docs/14-SENSEI-RIVAL-PRO-8K-RE-AND-HANDOFF.md`, comes from the maker's web app, without a device: a reading of GG |
| L | ViktorPetrov0605/ssmouse `c515a307`, `src/protocol.rs` | GG; answers captured on a Rival 3 Wireless, firmware 1.04 |
| P | hex-dump/perihub `b8d47ad7`, `crates/perihub-core/src/apex/mod.rs` | its author's own Apex 3 TKL, firmware 3.0.4. Its key map comes from T |
| T | gorkemgun/apex-3-tkl `2246f1c3`, `apex3_tkl/` | the firmware, and an Apex 3 TKL |
| E | OpenRGB `a4d6ce27`, `SteelSeriesApex8ZoneController.h` | own captures |
| C | galdorork/ratcommander-linux `28793474`, `docs/HARDWARE-RESULTS.md` | battery and settings from R, the buttons from R pull request 243; it asked its owner's Aerox 9 Wireless by itself, by cable and by receiver, 2026-11-18 |
| Q | OpenMouse-Project/mouse-protocol `da38edb5`, `src/steelseries/` | battery from R; the other commands from GG's definition files; for the mice below it says that it had no device |
| H | HeyOkay/HaloBattery `ee15d11b`, K kboeckler/mouse-monitor `e05e7639`, D joaoarebalo/Wireless-Device-Battery-Monitor-Fallen `770625bf` | battery commands from R or GG: they add real readings, not a source |

**Lights of the Aerox 3 Wireless** (since 2027-01-01, "Send"): `21 01 zone r g b` by cable, `61` by the receiver, zones 0 to 2 from the top of the strip; not kept without power. rivalcfg 189ff05f `aerox3_wireless_wired.py` (colour commands), gort818 aa1020d4 `aerox3-wireless.txt` L17-L23 (seen), steelmc `mice.json`. Only 1838, 183A and 187A; nothing goes to the Dragon Lore by its receiver (1878).

### Models

All on usage FFC0:0001, interface 3; the Rival Pro on 2, the Apex 3 TKL on 1, the Rival 5 on 0. R and W give every mouse of a row the same command and
layout, so what was seen on one holds for the row. The ids are in W 313-337.

| USB ids (receiver, cable) | Model | Battery | Settings | Seen on the device |
| --- | --- | --- | --- | --- |
| 1838, 183A; 1878, 187A | Aerox 3 Wireless; CS2 Dragon Lore | yes | none | G; Q 87-88 (`d2 15`, `92 95`); D for the Dragon Lore |
| 1852, 1854; 185C, 185E; 1860, 1862 | Aerox 5 Wireless; Destiny 2; Diablo IV | yes | none | K `battery_test.go` 29-32; an owner in S issue 102 |
| 1858, 185A | Aerox 9 Wireless, receiver and cable | yes | DPI stages, report rate, brightness and buttons, **changed**; sleep, **changed** by the receiver alone | battery M 45, H 1535, C 52-54; settings and buttons S `aerox/README.md` 62 (receiver), C 14-20 and 37-43 (both); sleep S 7f97b20b `aerox/src/device.rs` 324-327, 389-395 |
| 1874, 1876 | the same, WoW | yes | DPI stages and brightness, **changed; nobody was seen to do it** | the row above only. The battery is shown because R names this edition for it: `aerox9_wireless_wired.py` L16-L21 (1876) with L137-L143, and `aerox9_wireless_wireless.py` L39 (1874) |
| 1840, 1842; 1848, 184A | Prime Wireless; Prime Mini Wireless | yes | none | the row only |
| 1890 | Aerox 3 Wireless Gen 2, receiver | yes | DPI stages and report rate, **changed**; buttons, **changed; nobody was seen to do it** | B 40-46 (42: the buttons read); R issue 276: demencia89, ccoenen |
| 1892 | the same, cable | yes | DPI stages, **changed**; report rate and buttons, **changed; nobody was seen to do it** | B 40-42 (rate and buttons read); R issue 276: ccoenen, FoxAmes (DPI) |
| 1830 | Rival 3 Wireless | yes | DPI stages, report rate and sleep, **changed** | L 526-545 and its README (all three, firmware 1.04), W |
| 1872 | Rival 3 Wireless Gen 2 | yes | report rate and sleep, **changed; nobody was seen to do it** | the row above only |
| 1870 (cable only) | Rival 3 Gen 2 | has none | report rate and DPI stages, **changed**; brightness and buttons, **changed; nobody was seen to do it** | V; DPI steelseriesgg-rs 7805ec17 `experimental-protocol.md` 85-86. The wireless one is 1872 and takes none of these |
| 184D (cable only) | Prime Mini | has none | report rate, **changed; nobody was seen to do it** | none |
| 1824, 184C (cable only) | Rival 3 | has none | none | "Send", see "Older mice with a cable" below |
| 1836 (cable only) | Aerox 3 | has none | none | the same |
| 1850 (cable only) | Aerox 5 | has none | none | the same |
| 183C, 183E (cable only) | Rival 5 | has none | report rate, **changed; nobody was seen to do it**; DPI: "Send" | the same |
| 1622 (cable only) | Apex 3 TKL | has none | brightness, **changed** | P, T `updater.py` 53, E 81-101 |
| 1880 | Rival Pro | yes | DPI stages, report rate, sleep, click response and buttons, **changed** | R pull request 294: alexandru-g, firmware 2.14.2 |
| 1628 (cable only) | Apex Pro TKL (2023) | has none | keys, **changed**. Temporary screen picture, sent only | see "Apex Pro TKL (2023)" below |
| 1642 (cable only) | Apex Pro TKL Gen 3 | has none | keys, **changed; nobody was seen to do it** | as the 1628: see below |
| 1640 (cable only) | Apex Pro Gen 3 | has none | keys, how deep they must go and rapid trigger, **changed**. Temporary screen picture on USB version 0416, sent only | see "Apex Pro" below |
| 1610, 1614 (cable only) | Apex Pro, Apex Pro TKL | has none | the same, **changed; on the TKL nobody was seen to do it**, nor the keys on the Apex Pro | the same |
| 1624 | Apex Pro Mini Wireless | yes | none | X 163 (`D2 14 00 00 02`) |
| 1626; 1630, 1632 | Apex Pro Mini Wireless by cable; Apex Pro TKL Wireless | yes | none | nobody named for the battery. The command: the maker's description of its wireless keyboards (Ven0m0/steelseriesgg-rs `15572915` `docs/development/gg-keyboard-apis.md` L140-L142); the answer: steelmc `c3555bcf` `devices/families/keyboards.json` |
| 1644, 1646 | Apex Pro TKL Wireless Gen 3 | yes | none | O 3-25, 60-61 |

**Why a model belongs to a family.** WoW Edition (1874, 1876): R gives it the profile of the Aerox 9 Wireless, W and M list it in the
same family with the same table of commands, but S found in its firmware 1.5.2 the same handlers only for the version, the radio link, DPI and lighting: so its report rate and buttons are not asked for. Rival 3 Wireless Gen 2 (1872): W
lists it with the Rival 3 Wireless as one family for the report rate and the power settings, and R sends it the same `17`. Its DPI is **not** the same
(`2C`, two directions), so it is not shown. 1890 and 1892 are one mouse by receiver and by cable, whose commands differ by the bit `40`.
"Keep in the mouse" is closed for 1890: the sources give two different commands for it (`docs/try-it.md`, "Keep in the mouse").

### Commands

Output report 0, 64 bytes, zeros after what is shown. The answer is an input report of 64 bytes. `40 FF ..` means that
the device is asleep, off or out of reach, and can come just before the answer.

| Sent | Answer | Sources |
| --- | --- | --- |
| `D2`, by receiver; `92`, by cable | `D2 v`, `92 v`. `v` without bit 7 is a step: 1 to 21 is `(v - 1) * 5` percent, 0 is no answer, above 21 no level. Bit 7 is charging; it is reported by cable only, where it was seen | G 151, R `aerox3_wireless_wired.py` 165-171, W 136-141, O 25 |
| the same, Aerox 3 Gen 2 | `D2 s p`: `p` percent, `FF` not measured yet. `s` is 0 to 2; 1 was seen while charging and 2 when full, by one owner, so it is not reported | R issue 276, W 153-155 |
| `92`, Rival Pro | `92 0 p ..`: percent of the battery in the mouse | R pull request 294, W 185-187 |
| `AA 01` | `p 0 c`, no echo: `p` percent, `c` 0 or 1. The sources disagree on `c`, so it is not reported. Taken when two answers in a row are the same | R `rival3_wireless.py` 71-77, W 72-73 and 239 |
| `BC` | `BC 1` the receiver reaches its device, `BC 0` not. Keyboards are asked this first: O reads no level without it | O 11, S `aerox/src/protocol.rs` 90 and 196 |
| `AB` | `AB c`, report rate: 1, 2, 3, 4 are 1000, 500, 250, 125 Hz | V 2809-2815 (1 and 4 seen), F `AGENTS.md` 26 and `decomp.c` 3328-3333, W 121-124 |
| `2B c` | `2B 0`, received. **Confirmed only by `AB` afterwards** | V 2728-2733 (125 and 1000 Hz, counted), F `decomp.c` 3336-3342 (takes 1 to 4), R `rival3_gen2.py` 30-44 |
| `ED`; by cable `AD` | the command, `n a`, then per stage left-right and forward-back (16 bits, low byte first) and lift | B 43 (`ed 04 01 e8 03 ..` before, `ed 05 01 90 01 ..` after the change), W 158-163, R issue 276 comment 7663164931 (`AD`) |
| `6D n a` and five stages | `6D 0`, received. The lift and the unused stages are sent back as they were read a moment before | B 43-44, R issue 276 comment 7663164931 |
| `EB`; by cable `AB` | the command, `r c`: rate by radio and by cable. 0 to 5 are 4000, 2000, 1000, 500, 250, 125 Hz; 2 is the highest by cable | B 41 and 45, W 166-168 |
| `6B r c` | `6B 0`. `c` is `r`, or 2 when `r` is less, the pairs that GG sends: a rate under 1000 Hz also holds for the cable | B 45 (`6b 02 02`, `eb 02 02`, `6b 00 02`, `eb 00 02`), S `devices/families/extras.json` 1676-1715 |
| `2D n a` and five stages, Aerox 3 Gen 2 by cable | `2D 0`, received | R issue 276 comment 7663164931 (FoxAmes, on the mouse), Q `aerox-3-wireless-gen2.ts` 31-40 |
| `2B r c`, the same by cable | `2B 0`. The pairs of `6B`; the rate by radio stays when the two are such a pair | Q 42-48, S `devices/families/extras.json` 1676-1715, read by B 41 |
| `ED`; by cable `AD`, Aerox 9 | the command, `n a`, then five sensor values (one byte, the table of `A0`) | S `aerox/src/protocol.rs` 99 and 262-300, C 14 and 37 |
| `6D n a` and five values; by cable `2D` | `6D 0`, received. The unused ones go back as they were read | S `aerox/src/device.rs` 365-379, R `aerox9_wireless_wired.py` 25-37, C 16 and 41 |
| `EB`; by cable `AB`, Aerox 9 | the command, then 0 to 3: 1000 to 125 Hz | S 98, C 14 and 42 (500 Hz read back) |
| `6B c`; by cable `2B` | `6B 0`. The mouse then finds its receiver again, about 1.2 s; it is asked after 1.5 s | S `device.rs` 350-363, R 38-52, C 42 |
| `E3`; by cable `A3`, Aerox 9 | the command, `b i s 0`, then milliseconds until idle (32 bits). `b` and `i` are the brightness and that when idle, 0 to 15, `s` smart light | S 93 and 403-427, C 14 and 37 |
| `63` and the same eight bytes; by cable `23` | `63 0`. Only `b` is ours; the others go back as they were read | S 403-427, R pull request 301 (`2749a16b`) `aerox5_wireless_wired.py` 6-13 and 114-165 |
| `EA p`; by cable `AA p`, Aerox 9 | the command, then the buttons of page 0, 1 or 2: 6, 6 and 8, five bytes each. The page is not in the answer | S 97 and `device.rs` 341-350, C 14 and 37 |
| `6A p` and a page; by cable `2A p` | `6A 0` | S `device.rs` 461-482, R pull request 243 (`4a8f45f1`), C 17, 39-40 (button 12 as F8, read back and pressed) |
| `EA`; by cable `AA`, Aerox 3 Gen 2 | the command, then 8 buttons | B 42, Q 49-52 |
| `6A` and 8 buttons; by cable `2A` | not seen | Q 49-52, B `docs/05` 42 (the layout, read on the mouse) |
| `AA`, Rival Pro | `AA 0`, then 8 buttons | R pull request 294, B `docs/14` 99 |
| `2A` and 8 buttons, Rival Pro | `2A 0` | R pull request 294, Q `sensei-rival-pro.ts` 50, B `docs/14` 115 |
| `B4`, Rival Pro | `B4 0 n a`, then per stage as above and landing | R pull request 294 ("read back with command or 80"; layout of the write), W 195-202 |
| `34 n a` and five stages | `34 0`. 1 to 65000 DPI; lift and landing go back as they were read | R pull request 294, Q 52-58, B `docs/14` 113 |
| `AD`, Rival Pro | `AD 0 n a`, then per level the rate of the sensor and of the radio: 0 to 6 are 8000 to 125 Hz. The radio's is shown | R pull request 294 (codes and layout of the write), W 205-210 |
| `2D n a` and five pairs, Rival Pro | `2D 0`. The pair in use gets the same rate twice, the others stay; the sensor is never faster than the radio | R pull request 294, Q 45-49, B `docs/14` 114 |
| `A9`; `29 t`, Rival Pro | `A9 0 t`: milliseconds until it sleeps (32 bits), 1 to 20 minutes | R pull request 294, Q 63, B `docs/14` 105 and 121 |
| `9C`; `1C t`, Rival Pro | `9C 0 t`: click response in milliseconds (32 bits), 0 to 20 | R pull request 294, B `docs/14` 107 and 123 |
| `A0`, Rival 3 Wireless | `n a`, `a` from 1, then five sensor values (16 bits) for 100 to 18000 DPI | L 526-531, W 240; the table: L and R `dpi/truemove_air.py`, equal in all 180 values |
| `97`, Rival 3 Wireless | 0 to 3: 1000 to 125 Hz | L 532-533, W 242 |
| `AB`, Rival 3 Wireless | two power savings, seconds until the light dims, seconds until it sleeps (16 bits each) | L 537-545, W 243 |
| `20 n a` and five sensor values, Rival 3 Wireless | none; it is asked twice afterwards. Unused values are 0 | L 462-482, W `protocol.py` 144-149, R `rival3_wireless.py` 15-29 |
| `17 c`, Rival 3 Wireless and its Gen 2 | none | L 455-459, W `protocol.py` 196-199, R `rival3_wireless.py` 34 and `rival3_wireless_gen2.py` 35, Q `rival-3-wireless-v2.ts` 40-43 |
| `2B` and the six bytes of `AB`, the same two | none. The first four go back as they were read; 1 to 20 minutes | L 484-489, W `protocol.py` 221-226 |
| `A3`, Apex 3 TKL: **feature report of 256 bytes** | `A3 l`, brightness 0 to 16, 80 ms later | P 54 and 228-234, T `updater.py` 53 and `device.py` 44-62 |
| `23 l`, Apex 3 TKL: output report | none | P 154-157, E 81-92 |

The answers of the Rival 3 Wireless have no echo: each counts only when all after its fields is 0 and it came twice in a
row. After a change 300 ms pass before the question (B 45). Before every change the setting is asked for once more; when
that fails nothing is sent.

**One command, one kind of report for each device.** The Apex 3 TKL takes both kinds (`Channel::Both`): its `A3` is a feature report.
An Aerox 9 Wireless is asked the same with an output report by cable. The guard knows both forms, and every other command only as an output
report.

**The buttons.** Five bytes each: `00` nothing, `01` to `05` a mouse button, `30` the DPI button, `31` and `32` the wheel, `33` and `34` its
tilt, `51` a key after up to three of its modifiers (keyboard page), `61` a media key (R pull request 243, S `aerox/src/protocol.rs`, C
`src/aerocommand/readback.py` 135-180, Q). After a code that is no key the mouse leaves bytes of what was there before (C `readback.py` 13): they are not
compared, and not sent back. A button with another code is not understood, and then nothing is written. The left and right buttons are never changed, and
no map is written without a left click. The order on the Aerox 9 is left, right, wheel click, tilt left, tilt right, DPI, the side buttons 3, 6, 9, 12, 2, 5,
8, 11, 1, 4, 7, 10, wheel up, wheel down (R pull request 243; C 15, on the mouse). On the two with 8 it is left, right, wheel click, back, forward,
DPI, wheel up, wheel down.

**The report rate can change the DPI** on an Aerox 9 Wireless (M 23), so everything is read again after it.

A 0 percent without steps is not taken for a level: it is also what an empty answer says.

**What can be lost when it is unplugged or off** (`Offer::kept` is false): the report rate of the Rival 3 Gen 2 (V 2731), the
brightness of the Apex 3 TKL (E 51-53, P 218), and what is changed on the Aerox 3 Wireless Gen 2 (B 44: written to its
working memory), the Aerox 9 Wireless (C 43: the report rate was back at 1000 Hz) and the Rival Pro, with their buttons. For the Aerox 3
R's FoxAmes says that DPI set by cable stayed, so the page says "can be lost". The command that saves is
sent only when the person asks for it ("Keep in the mouse", owner, 2026-12-26; `docs/try-it.md`). **A Rival 3 Gen 2 stores its DPI without it:** a real one came back with it after it was unplugged, and its report rate did not
(Ven0m0/steelseriesgg-rs 7805ec17, `.claude/rules/experimental-protocol.md` L85-L93). Its buttons are in the same part of its memory (F `types.h`, `runtime_cfg_t`), so a change of them can stay, too. For the Rival 3 Wireless and its Gen 2 the sources disagree: L says that only lights and buttons are lost
(`src/device.rs` 410), W that the mouse starts with what was saved last (`cli.py` 375-377). So it is said of them too.

**Not settled: whether these mice store several profiles** (Aerox 9 Wireless, Aerox 3 Wireless Gen 2, Rival Pro). They are asked what their buttons do now, not which profile that is, and there is one copy for each mouse.
No source read here shows several, or a way to choose one on the mouse, so "Put back" also undoes what another program changed. With several, it could write the buttons of one over another's, which the Apex Pro TKL (2023) is guarded against
(`KeyBackup::is_other`). The maker's pages could not be opened from here (2026-12-25). What would settle it, for each of the three: the maker's own page or manual on how many profiles the mouse stores and whether one is
chosen on it; or, on a real one with its firmware, the answer to `AA` (`EA` by receiver) before and after the maker's app stores a second profile with other buttons and the mouse is switched to it. If there are several, the guard is needed here too.

### Opened with one official source, 2026-12-25

| Model | Setting | Question, change | Official source, and what else |
| --- | --- | --- | --- |
| Rival 3 Gen 2 | DPI stages | `B4`; `34 n i`, then five sensor values and five again | its firmware (F `input/decomp.c` L3543-L3606; numbers in `AGENTS.md` L16-L33) and GG's own file `rival-3-v2.lisp` (Q `rival-3-v2.ts` L139-L159). GG and R have the same 84 values, 200 to 8500 |
| the same | brightness | `A3`; `23 v`, 0 to 100 | F L3655-L3669; R `rival3_gen2.py` L86-L96 |
| the same | 8 buttons | `AA`; `2A` | F L3391-L3407; Q L198-L291 |
| Prime Mini | report rate | `AB`; `2B`, 1 to 4 | GG's own file `prime_mini.lisp` (Q `prime-mini.ts` L27-L28, L74-L79); R `prime_mini.py`. Whether its answer starts with the command is not known: without that nothing is offered |
| Aerox 9 Wireless, receiver | sleep | `E9`; `69`, milliseconds (32 bits, low byte first), 0 is never, to 20 minutes | the firmware 1.2.4 (S 7f97b20b); R `aerox9_wireless_wired.py` L89-L100 |

`crate::sources` lists what counts as official and the place each one names.

### What stays closed

| Model | What | Why |
| --- | --- | --- |
| Aerox 3 Wireless, Aerox 5 Wireless, Prime Wireless, all editions | everything but the battery | nobody found a question that reads a setting (A: szymonwilczek/alloyctl `c39816d`, "no command reads the current configuration back"). Since 2026-12-26 polling rate, DPI, sleep and dimming can be sent without a check (owner; `docs/try-it.md`), but not to the Dragon Lore by its receiver |
| Aerox 9 Wireless by its cable, and the WoW ones | sleep `E9`, `69` | the firmware that was read is that of the receiver and of the plain one; in the WoW firmware these handlers are others (S 7f97b20b `aerox/README.md` L46) |
| Aerox 9 Wireless WoW Edition (1874, 1876) | report rate and buttons: not asked, not shown (closed 2026-12-26) | the same line of S: in its firmware 1.5.2 only the handlers for the version, the radio link, DPI and lighting came out the same as in 1.2.4. R and W give it the commands of the plain model: readings that disagree, and a wrong value in the right form would not be noticed. Both read on a real one, compared with GG, and changed, opens them |
| the same | colours, reactive light, light at the start | the colours (`A1`) do not answer (C 14); the others have no setting here that fits them |
| Aerox 3 Wireless Gen 2 | high efficiency, dimming, lights | no two sources on a question and its answer, or no setting here that fits |
| Rival 3 Wireless | buttons `19`, `1A`; debounce `1E` | the buttons cannot be read; the debounce is two values, and ours is one |
| Rival 3 Wireless Gen 2 | DPI `2C` | **known harm:** a wrong write made the mouse unusable (R `README.rst`, 4.16.1). Its reading is in W only |
| Rival 3 Gen 2 | debounce; colours | no setting here that fits, or they cannot be read back |
| Rival 5 (183C, 183E) | Linux and macOS | its settings are on interface 0, where the mouse itself is. No source shows whether the keys that its buttons press come there, too, so it is opened on Windows alone, where the system keeps the two apart. A record of its descriptors opens it |
| the same, Rival 3 (1824, 184C), Aerox 3 (1836), Aerox 5 (1850) | buttons, colours | cannot be read back; the report of the buttons holds all of them, left and right click, too |
| Rival 100, 105, 106, 110, 300, 300S, 310, 500, 600, 650, 700, 710, Sensei RAW, 310 and TEN, Prime, Prime+ | everything | all settings are on interface 0, and no source names the usage there, so the system cannot tell the settings from the mouse itself. The commands of the Rival 100, 110, 300, 600 and the Sensei RAW are known from SteelSeries' own files (OpenMouse mouse-protocol ef29e64d `src/steelseries/`). A record of the descriptors of one opens its family |
| Rival Pro | scroll jump, motion sync, LAN mode, low power rate, light of the base | no setting here that fits them |
| Apex 3 TKL | keys `2A`, `AA`; colours `21` | the keys have one origin (T) and are kept only by the command that saves; the colours cannot be read |
| Apex Pro Mini Wireless, Apex Pro TKL Wireless Gen 3 | how deep a key goes, rapid trigger, keys | the changes have no question that reads them back; the keys are stored with whole profiles in the memory |

#### Older mice with a cable

Read 2026-12-28, facts only. Nobody is on record by name who saw each of these work, and none of it was tried by us.

| Sent | Mouse | Sources |
| :--- | :--- | :--- |
| `AB`, answer `AB r`; `2B r`: report rate, 1 to 4 are 1000, 500, 250 and 125 Hz | Rival 5 | official: SteelSeries GG 121.0.0 `rival-5.lisp`, as OpenMouse mouse-protocol ef29e64d has it (MIT, `src/steelseries/rival-5.ts` L31, L67-L82) |
| `2D 1 0` and five sensor values; `11` keeps | Rival 5 | the same L73-L74, L105-L129. The table of the sensor is that of the Aerox 9; OpenMouse compared four of its values with GG's file |
| `2B r`; `2D 1 1 s`; `11 0` keeps | Aerox 3 | R 189ff05f `aerox3.py` L16-L43, L155-L158; steelmc c3555bcf `devices/families/mice.json` L8-L320, which says that it checked the commands in firmware 1.0.22 |
| `2B r`; `2D 1 0 s`; `11 0` keeps | Aerox 5 | R `aerox5.py` L16-L43, L158-L161; steelmc L1198-L1620, firmware 1.0.1 |
| `04 0 r`; `0B 0 1 1 s`; `09 0` keeps | Rival 3 | R `rival3.py` L22-L49, L144-L147; steelmc L5156-L5286, firmware 0.81 |

steelmc has the names of R for models and fields, so only its look into the firmware counts as a second word. The usage of 1836, 1850 and 183C: OpenRGB 04aeccb4 `SteelSeriesControllerDetect.cpp` L479, L486, L514.
For the Rival 3 it names only the interface, 3 (L511-L512); that its usage is that of its sisters is **our conclusion**. Were it another one, the mouse would not be found, and nothing sent.

#### Temporary pictures on two Apex screens

The user chooses a still PNG. The app shows the exact 128 by 40 monochrome frame before sending it.
The file stays local. The keyboard gets only the frame. No saved image, profile, brightness or screensaver setting changes.
The separate screen handle requires both the feature and output reports on the listed vendor interface.
Reports below include a leading zero for the unnumbered report. The release output is padded to 65 bytes.

| Cable device | Image feature report | Release output | External evidence |
|---|---|---|---|
| `1038:1628` Apex Pro TKL (2023) | `00 1F 81`, 640 bytes in rows with the left pixel in the high bit, two zero bytes | `00 1F 82` | [GG description](https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/docs/development/gg-keyboard-apis.md#L98-L113), [owner test on Windows, firmware 1.19.7](https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/.claude/rules/experimental-protocol.md#L59) |
| `1038:1640` Apex Pro Gen 3, USB version `0416` only | `00 61`, five pages of 128 columns with the highest row in bit zero, one zero byte | `00 69` | [GG description](https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/docs/development/gg-keyboard-apis.md#L161-L200), [OpenGG on Windows, firmware 4.16.8](https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/.claude/rules/experimental-protocol.md#L61), [actual report size](https://github.com/milescoviello/apex-oled/blob/192b519abf97b0a0e846acd7d380d5d85b025aa3/README.md#L21-L57) |

[Keeping a static image on the display risks burn-in](https://github.com/milescoviello/apex-oled/blob/192b519abf97b0a0e846acd7d380d5d85b025aa3/README.md#L165-L171).
Device Center requests release after 30 seconds, on cancellation or during normal shutdown. A transfer failure also triggers a release attempt.
If the app crashes or the cable comes out, reconnect and use **Clear screen** or `dcx input screen <device> --restore`.
The keyboard cannot confirm what it shows. Neither model has been tested with Device Center.

#### Apex Pro TKL (2023), 1628

Interface 1, usage FFC0:0001, feature reports of 644 bytes without a number (Kaan88/mdapex `2d194462` `PROTOCOL.md` L12-L17). Read 2026-12-25, facts only.

| Bytes | Meaning | Sources |
| :--- | :--- | :--- |
| `B6 00 n`, then `key 0 0 0 0 0` for each | what these keys do. The answer: `B6 00 00 n`, then `key does a b c d` | Ven0m0/steelseriesgg-rs `f51f5b89` `.claude/rules/experimental-protocol.md` L52 (real, firmware 1.19.7, 2026-11-11, all 91 keys); PashOK7/HallJoy `753f88f8` `steelseries_apex_gen3_protocol.h` L43-L47, L95-L103 (from the firmware of its sister 1642) |
| `36 00 n`, then `key does a b c d` for each | sets them; no answer | the same L51 (Caps Lock became Escape, felt, read back and restored); mdapex `REVIEW.md` L90-L92 (from the maker's own description) |

`does` is `51` with key codes, `61` with a media key, `00` for nothing. **Weaker:** of these only `51` was changed on a real one; `61` was read on it, and `00` comes from the layout alone. The page and `dcx` say that nobody has tried those two. A key is its number of the USB keyboard page, Fn is `F0` and
never changed. Without a pause after the question an answer can miss its end (OpenMouse, 23 of 360), so an answer must name every key that was asked for. A count of `FF` brings every default back: the guard
refuses it. The change is in the working memory; the keyboard stores that when its own menu is used, so the page says that it *can* forget it. The keys only a tall Enter has (`32`, `64`) and the Japanese ones are left
out, because it was not asked which it is.

**The Apex Pro TKL Gen 3 (1642)** is asked and changed the same way. The maker's description of it includes that of the 1628 (Ven0m0/steelseriesgg-rs `15572915` `.claude/rules/experimental-protocol.md` L39), its firmware 1.19.7 has the same commands
(`docs/development/firmware-notes.md` L299, L305; HallJoy above, from the same firmware), and its interface is 1 (steelmc `c3555bcf` `devices/udev/70-steelmc-devices.rules` L126-L127). Nobody is known to have read or changed a key of a real one.

**Five profiles.** The keyboard stores five, each with its own keys (mdapex `DESIGN.md` L15-L18), and one can be chosen on it (L380). mdapex switches with `B2 n` and hears of a switch as an event; neither it nor steelseriesgg-rs has a question for the
profile in use. So the app keeps with the copy what it changed. A key that does neither what it did in the copy nor what it was changed to here makes the whole map one of another profile, or of another program: nothing is changed or put back then, and the page says why.
Not covered: a profile whose keys are the same as those of the changed one, key for key.

#### Apex Pro: 1640, 1610 and 1614

Read 2026-12-28, facts only: milescoviello/steelmc `c3555bcf` (MIT), `apex-analog/README.md` L414-L488, `src/commands.rs`, `src/keyboard.rs` and the recorded bytes in `tests/keyboard.json`. Its author read the handler of each command in the
firmware 4.16.8 (**official**), and changed, read back and felt these on a real Apex Pro Gen 3; an owner of an Apex Pro (1610) says that depth and rapid trigger work there (its issue 130). It says that the TKL (1614) runs the same code, and that nobody has
tried it. Ven0m0/steelseriesgg-rs `15572915` has the same numbers from the maker's app (`docs/development/gg-keyboard-apis.md` L202-L218).

Interface 1, usage FFC0:0001, output and input reports of 64 bytes without a number. An answer does not name its question, only the keys that were asked about.

| Bytes | Meaning |
| :--- | :--- |
| `E3 00 n`, then `key 0 0 0 0 0` for each, 10 at most | what these keys do in the normal layer: `key does a b c d`, as on the Apex Pro TKL (2023) |
| `63 00 n`, then `key does a b c d` | sets them |
| `B1 n`, then `key 0 0` | where a key counts as pressed and as let go, in 255ths of its way: `key press release` |
| `31 n`, then `key press release` | sets them; it does nothing to the left Windows key |
| `B2 n`, `32 n`, then `key mode` | 2 is rapid trigger, 0 none; another mode is shown as none and stays as it is |
| `B4 n`, `34 n`, then `key tenths` | how far a key moves for rapid trigger, down and up, 1 to 40 tenths of a millimetre; from here 2.0 mm at most |
| `B3 02 n`, `33 02 n`, then `key press release` | where a second press starts, further down than the first; `FF FF` is the very bottom, as the keyboard comes |
| `E3 02 n`, `63 02 n` | what the second press does, as in the normal layer; the keyboard comes with nothing there. The layer `01`, which is that of the key of the maker, is never asked for |
| `B5 n`, `35 n`, then `key 0 or 1` | "Protection Mode": for a moment after a key next to it was pressed, the key must go deeper to count |
| `B6 n`, `36 n`, then `key tenths` | how much deeper, 1 to 40; the firmware takes numbers below 0, too, which make a key count sooner: never sent, and shown as "another depth" |
| `3A n`, then `key r g b`, 15 at most | the colour of these keys, until it has no power or gets `3B`. No question tells the colours |
| `3B` | its own lights again |
| `B7`, `37`, then four bytes, low one first | how long that lasts, in milliseconds, one time for all keys; from here 1 to 1000, as the source has it |

- **Depth.** The 255ths are no even steps. For each tenth of a millimetre from 0.1 to 4.0 we send the pair that the maker's app sends (captured from it by OpenGG, in steelseriesgg-rs `src/devices/keyboards/apex_pro_2024_profile.rs` L89-L130). The
  curve in the firmware (steelmc `src/curve.rs` L8-L29) has the same places up to 3.0 mm. **They disagree by one step on what a depth is called:** steelmc sends 34 for 1.4 mm, the maker's app 31. We follow the app. A depth that is no pair of the app is
  not shown, and goes back as it was.
- **Only the firmware 4.16.8.** Asking for the version (`90`) is on our never-sent list, so the version of the USB device decides, as in the source: `0416`. With another one, or where the system does not tell, nothing is sent and the page says why.
  **Weak:** `0416` says 4.16, not the last 8.
- **Is there a 4.16 without these commands?** (Asked by the coordinator, looked up 2026-12-29.) No source names one. The maker's description of the three keyboards has `33` and `35` for all of them, without a condition about the firmware (steelseriesgg-rs
  `docs/development/gg-keyboard-apis.md` L203-L216, `base_apex_pro`). The one number inside 4.16 that the maker's app looks at is 4.16.3, and what comes with that is Rapid Tap alone (`docs/development/apex-7-gg-capture.md` L160-L189, about the Apex 7).
  That is no proof, so the keyboard decides: only when it answers `E3 02`, `B3 02`, `B5`, `B6` and `B7`, each in its form, there are a second press and a guard. Without one of the answers there is neither, and the rest works as before.
- **The second press stays below the first.** The keyboard ignores one that is not (steelmc `src/keyboard.rs` L499), and what it does when the first is moved below the second nobody says. So a first press that would come to the second or below it is refused with
  the reason, for one key and for several. When both go back, the second goes to the bottom first, and to its place last.
- **What was seen on a real Apex Pro Gen 3** (steelmc README L426-L427): the guard on and off, read back and felt; where a second press starts and what it does, sent and read back, not felt. **Tried by nobody:** `36` and `37`, and all of this on the 1610 and 1614.
- **One colour on all devices** (2026-12-29). `3A` and `3B` only change the memory of the chip that lights the keys (steelmc `src/commands.rs` L31-L32, README L463-L464), and the author saw both work on a real Apex Pro Gen 3 (`src/keyboard.rs` L48). `3A` was also seen on a real
  1610, 1614 (with the firmware 4.8.1) and 1640 (Ven0m0/steelseriesgg-rs `15572915`, `.claude/rules/experimental-protocol.md` L21, L26, L28); `3B` on the 1610 and 1614 by nobody we know of, and the page says so. All 113 keys of the chip's own table are told (steelmc `src/keys.rs`
  L173-L180), also those that this keyboard does not have, as the source does. The keyboard never says which colours it has: it counts as "Sent", never as confirmed. "Put back" sends `3B`. Only with the firmware `0416`, as above. The Apex Pro TKL (2023), 1628, stays out: its way back
  is `41`, which is never sent. A test holds that neither `41` nor `09` can go out on this way.
- **Gone without power.** Nothing here is stored. `09` would write over one of the five stored sets of settings, whose number the keyboard does not check: it is never sent.
- **What is typed.** `D7` tells every program that has the keyboard open how deep each key is. Device Center never asks it, opens the keyboard only for a conversation about its keys, comes with no rule for Linux and shows one to copy, with what it costs.
- **Closed:** `DA` (calibration), and **Rapid Tap** ("last key wins"): its pairs are set with `1B`, which is on the never-sent list of this family, because it is a factory reset on mice. That needs a yes from the owner.

### Never sent

Restore defaults (`91`, `D1`, `FD`: they look like reads, and are said to wipe the settings and write the memory),
save (`09`, `11`, `51`), pairing (`01`, `71`, `73`), factory reset (`1B`), receiver restart (`41`), firmware version
(`90`, `D0`). The guard lets through only the reports in the table above, byte for byte.

## Corsair

Vendor `1B1C`. Mice and keyboards over a Bragi receiver have battery and settings reads. The Ironclaw RGB Wireless also has two settings over its USB cable, and the
Scimitar RGB Elite one. Nothing was tried on hardware by us. Research: `docs/research/input/corsair.md`.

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
| 2B00 | Scimitar Elite Wireless SE | O 4bf0a06 (`devices.go`, 11008), H ee15d11b (`protocols.md` 612; an owner saw 65 percent, issue 764) |
| 1B62 | K57 RGB Wireless | K (`usb.h` 51), W (`contents/bin/tests/test_read_hid_devices.py` 360-383; real). O knows the keyboard behind a receiver (`src/devices/slipstream/slipstream.go`, case 7022) |

| 1B65 | the receiver of several mice | K (`usb.h` L176), O 4bf0a06 (`devices.go` L918, case 7013), H (610) |
| 1B81 | the receiver of several mice | K (`usb.h` L170), O 4bf0a06 (`devices.go` L922, case 7041), H (610) |
| 1BDC | the receiver of several mice | O 4bf0a06 (`devices.go` L912, case 7132), H (610), P (an Ironclaw behind it; real) |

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

### Settings, read only over a receiver

Asked as `09 02 PP`, each until two answers agree, at most three times. A status other than 0 means the device
does not have it, and it is not shown. M = `captures/corsair-scimitar-elite-wireless-se/sweeps.txt` of P; I =
`captures/corsair-ironclaw-rgb-wireless/README.md` of P.

| `PP` | Setting | Values | Sources |
| --- | --- | --- | --- |
| `01` | report rate | codes 1 to 6 are 125 to 4000 Hz; 7 is refused, the sources disagree | K (`bragi_proto.h` 17), O (`slipstreamV2.go` 133-139), M 27 (real) |
| `02` | brightness | 0 to 1000, shown in percent | K (`bragi_proto.h` 18, `led_bragi.c` 108-111), O (`k65plusWU.go` 134), M 30 (real) |
| `21`, `22` | resolution | DPI, 100 to 36000 believed | K (`bragi_proto.h` 27-28), O (`m65rgbultraWU.go` 165-168), I 13-30 (real) |

**Why nothing is changed:** two sources agree on the writes, but the rule at the top does not open them, because they are known not to work
as the device is: every write a source shows is made in software mode, in which the device no longer
behaves as set on board and its buttons can stop working. On the one mouse where it was tried, hardware mode
refused a write with status 3 (I 29-30). The receiver path keeps software mode closed.

DPI stage values and light effects are stored in device memory and are outside this read path.
The sleep timer (`0E`, `37`) has one origin. Angle snapping and lift height are not read over a receiver.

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

### Scimitar RGB Elite, cable (1BE3)

Interface 1, usage FF42:0001, reports of 128 bytes. P = `captures/corsair-scimitar-rgb-elite` at `76b1b262` (one real unit, firmware 1.2.21, and a
recording of iCUE). This mouse takes changes in hardware mode: nothing switches its mode. Its mode is read first, and nothing is written when another
program holds it (mode 2).

| Property | Shown or changed | Sources |
| --- | --- | --- |
| `01`, `02`, `21`, `22` | report rate, brightness, resolution: read only | P, O 4bf0a06 (`src/devices/scimitar/scimitar.go`) |
| `07` | angle snapping: read and **changed** (0 or 1) | P (`properties.hex` L47, L305: iCUE's own `08 01 07 00 01`), O (`scimitar.go` L139) |

Device Center has not tried it on a real mouse. P also writes the report rate (the mouse re-enumerates), brightness, live DPI (lost on unplug), the DPI
stage `4F` and lift-off `06`; see "Needs the owner's yes" below.

### Cabled settings

| Id | Setting access |
| --- | --- |
| 1B4C | Windows over USB cable. macOS requires a vendor-only HID collection. |

The owner's software-mode approval covers only the cabled Ironclaw RGB Wireless, USB `1B1C:1B4C`, on the
`FF42:0001` vendor collection. Windows is supported through that collection. On macOS the descriptor must show
that the collection carries vendor-only data. Linux direct access is closed until a descriptor establishes that
opening the interface cannot expose keystrokes or mouse clicks. No udev rule is installed for it.

| Property | Access | Values |
| --- | --- | --- |
| `03` | Temporary mode switch | 1 hardware, 2 software |
| `02` | Read and change brightness | 0–100%, sent in tenths of a percent |
| `4F` | Read and select the profile 1 DPI stage | 1–3 on screen, 0–2 on wire |
| `01`, `21`, `22` | Read report rate and live DPI | USB report rate and separate X/Y DPI |

The app and `dcx` wait at least 30 seconds after wake before sending changes, record recovery before entering
software mode and read the setting back. The brief switch can interrupt the mouse's normal controls. The wired
battery reading is omitted because it can report 100% regardless of charge. Device Center hardware testing is
pending. OpenMouse recorded these properties on Windows with wired firmware 5.1.135 and iCUE closed.
[OpenMouse capture and Bragi codec](https://github.com/OpenMouse-Project/mouse-protocol/commit/1fc5be739666a968ad08e1dcdb0b353ed0ee5e75).

### Never sent

The generic guard allows only the reads above. The model-specific wired encoders allow the three writes listed in
Cabled settings and the one write of the Scimitar RGB Elite. Report-rate writes can make the mouse disconnect during the change and stay closed. Opening or
writing device memory, pairing commands and firmware writes also stay closed.

### Not supported

- **Sabre v2 Pro (2B2A).** Two sources agree on its level. Its interface 1 also carries media and system keys
  (Evilchuck666/SabreBat `e44e4f9c`, `TECHNICAL_GUIDE.md`), so it is not opened.
- **Places 2 to 7** of a receiver: no record of a real device in one on these four.
- **Other cables.** One origin or no record from a real device.
- **Other receivers** (1B66, 2B1B, 2B42 and the rest): one origin for the id, or no record
  from a real device.
- **Older "NXP" mice:** the sources disagree on the level.

## Corsair wired mice without a battery ("NXP")

Vendor `1B1C`. Settings of two older wired mice; they change without a mode switch. Added 2026-12-23, angle snapping and stage colours 2026-12-30; nothing was
tried on hardware by us.

Short names: K = ckb-next/ckb-next `e22eaf2f` (GPL-2.0). O = jurkovic-nikola/OpenLinkHub `b0c181ed` (GPL-3.0). P =
OpenMouse-Project/mouse-protocol `da38edb5` (AGPL-3.0): its command bytes come from K, so it is not counted as a
second source for them; it is the record of a real device. Z = z64me/harpoon-rgb-mouse `927c914` (`src/harpoon.c`
118-163), a separate tool that writes `07 13 02`, `07 13 Dn` and `07 13 05` to a Harpoon RGB with no mode switch.

| USB id | Model | Firmware read | Interface | Sources |
| --- | --- | --- | --- | --- |
| 1B5D | Ironclaw RGB | 3.24 | 1, usage FFC2:0004 | K, O (`src/devices/ironclaw`), P (`captures/corsair-ironclaw-rgb/README.md`; real, on Linux, no maker's software) |
| 1B5C | Nightsword RGB | 3.41 | 1, usage FFC2:0004 | K, O (`src/devices/nightswordrgb`), P (`captures/corsair-nightsword/PROTOCOL.md`; real, with the maker's software running) |

### Commands

Feature reports of 64 bytes. `0E ..` reads and is answered with its first four bytes; `07 ..` writes and is not
answered. Byte 3 is 0: the settings in use.

| Sent | Does | Sources |
| --- | --- | --- |
| `0E 01 00` | firmware, ids, milliseconds between reports | K (`nxp_proto.h` 11), P (real) |
| `0E 13 02 00`, `05`, `D1`-`D5` | stage in use, stages on, a stage (DPI high byte first, colour) | K (`dpi.c` 253-256, 280), P (real) |
| `07 13 02 00 n` | use stage `n` | K (`dpi.c` 164), O (`ironclaw.go` `toggleDPI`), P (real) |
| `07 13 05 00 mask` | switch stages on and off | K (`dpi.c` 200: one code for every mouse of this kind, both of these among them), P (real, on the Ironclaw); the maker's software sends it to a Scimitar RGB (hex-dump/perihub `docs/protocols/corsair-legacy-mouse.md`) |
| `0E 13 04 00`, `07 13 04 00 v` | angle snapping, off (0) or on (1) | P (`captures/corsair-nightsword/write-probe.txt` L14-L17 at `da38edb5`; real), K (`dpi.c` L256), O 4bf0a06 (`nightswordrgb.go` L139) |
| `07 13 Dn 00 f xl xh yl yh r g b` | a stage: DPI low byte first, `f` 1 when X and Y differ | K (`dpi.c` 177-195), O (`nightswordrgb.go` `updateMouseDPI`), P (real) |

**What can be changed:** the DPI stages and which one is used, the colour of each stage, and angle snapping. The Ironclaw takes 1 to 3 stages, the Nightsword 1 to 5
(until 2026-12-24 it kept the number it had). **Nobody was seen to change the number on a Nightsword;** P writes the command for it and did not send it
(`captures/corsair-nightsword/PROTOCOL.md` 132, 145). A stage that is off ignores what is written to it, so the mask goes first. Stage 0 (the button held to aim) is left as it is, and so is the colour of a stage whose resolution is changed. A change is lost
when the mouse is unplugged. The report rate is shown and not changed.

**Another firmware:** only the report rate is shown, because the byte order of a stage was seen on these two
firmwares only.

### Never sent

Reset and bootloader (`07 02`), firmware (`07 0C`, `07 0D`), special function, light and key modes (`07 04`, `07 05`,
`07 40`), stored profiles (byte 3 = 1, `07 15`, `07 16`, `07 17`, `7F`), report rate (`07 0A`), light colours
(`07 22`).

## Corsair: what stays read only or off

| What | Missing | The smallest test an owner could run |
| --- | --- | --- |
| Settings of Bragi devices over receivers | a write that a device takes in hardware mode. The one record says it is refused (status 3) | with no Corsair software running, send `09 01 02 00 2C 01` (brightness 30 percent) and note the status byte of the answer. 0 means hardware mode takes it |
| Report rate of the NXP mice | a real record of `07 0A` | on an Ironclaw RGB, send `07 0A 00 00 02`, wait for it to come back, read `0E 01 00`: byte 16 is 2 |
| Lights | every source takes them over first (`07 05 02`, or software mode) | none: a mode switch is not sent |
| M65 RGB Elite, Glaive and other NXP mice | the firmware version and reply format of a real one, over feature reports on interface 1 | send `0E 01 00` and `0E 13 02 00` as feature reports and post both answers with the DPI the mouse was set to |
| Scimitar RGB | on firmware 3.04 it answers on the interface that carries the pointer, which is not opened | none |
| Harpoon RGB (1B3C, wired) | the writes are shown (Z), and its answers come on the pointer's interface, so nothing can be read back | none while that interface is not opened |
| Sleep of the wireless devices | a second source for property `0E` | read `09 02 0E 00` and compare with the time set in the maker's software |
| Battery of the receiver 1B66 | one source has the id (K) | send `09 02 0F 00` and post the answer with the level the maker's software shows |
| Lift height of the NXP mice, `07 13 03` | a second source for these two models | with the maker's software, set the lift height and record what it sends |
| Vanguard 96 (2B1B, 2B0F), Sabre v3 Pro (2B42, 2B43) | they speak another protocol (Slipstream v2, reports of 512 or 1024 bytes); one record each, H | a new protocol module; not built |

### Needs the owner's yes (no software mode)

These would not switch any mode, but the reports are on the list that is never sent:

- **Scimitar RGB Elite (1BE3):** report rate `01 01`, brightness `01 02`, live DPI `01 21`/`01 22`, DPI stage `01 4F`. P changed and read them back in
  hardware mode on one real mouse ([capture](https://github.com/OpenMouse-Project/mouse-protocol/tree/76b1b2629728c3ba5368e35231133aa1ac1b6153/captures/corsair-scimitar-rgb-elite)),
  O has them ([scimitar.go](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/scimitar/scimitar.go)).
  The report rate makes the mouse re-enumerate.
- **Ironclaw RGB and Nightsword RGB:** report rate `07 0A` (ckb-next, OpenLinkHub, z64me on a real Harpoon; the mouse leaves USB and comes back).

### A short software-mode visit for further models (not built for mice and keyboards)

The owner has allowed the visit for two devices only (Ironclaw RGB Wireless by cable, 1B4C; Virtuoso XT receiver, 0A64). Listed here are the further
models that two separate projects drive with Bragi: ckb-next `e22eaf2f`
([`usb.h` L313](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L313), which keeps them in software
mode all the time) and OpenLinkHub `4bf0a064` (one file per model under
[`src/devices`](https://github.com/jurkovic-nikola/OpenLinkHub/tree/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices)). The conditions would be those of 1B4C:
note on disk first, a way back on every exit, read back after the return to hardware mode. **Nothing below was checked for what comes through its
interface on Linux, and none was seen to make this visit on a real device by us.**

| USB id (cable) | Model | Driven with Bragi for | OpenLinkHub folder |
| --- | --- | --- | --- |
| 1B5E | Harpoon RGB Wireless | brightness, DPI stage | `harpoonWU` |
| 1B7E | Dark Core RGB Pro SE | brightness, DPI stage | `darkcorergbproseWU` |
| 1B80 | Dark Core RGB Pro | brightness, DPI stage | `darkcorergbproWU` |
| 1B70 | M55 RGB Pro | brightness, DPI stage | `m55rgbpro` |
| 1B93, 1BAC | Katar Pro, Katar Pro XT | brightness, DPI stage | `katarpro`, `katarproxt` |
| 1BE3 | Scimitar RGB Elite | none needed: it takes changes in hardware mode (above) | `scimitar` |
| 1B6E | K57 RGB Wireless | brightness | `k57rgbWU` |
| 1BA4, 1BA1 | K55 RGB Pro, Pro XT | brightness | `k55pro`, `k55proXT` |
| 1BA0, 1BAD | K60 RGB Pro, Low Profile | brightness | `k60rgbpro`, `k60rgbprolp` |
| 1B7C, 1B7D, 1BC5 | K100 RGB | brightness | `k100` |
| 1BAF | K65 RGB Mini | brightness | `k65rm` |
| 1B73, 1BB9 | K70 RGB TKL, Champion | brightness | `k70rgbtklcs` |
| 1BB3, 1BD4 | K70 RGB Pro | brightness | `k70pro` |
| 2B0A, 1BFF, 1BFD | K70 Core RGB | brightness | `k70core` |
| 1B89 | K95 RGB Platinum XT | brightness | `k95platinumXT` |

"Settings" are those of the 1B4C pattern: what OpenMouse found kept after the return (brightness, DPI stage, lift-off, report rate). The report rate is
left out here, as on 1B4C: changing it makes the device disconnect. Lift-off would need a source per model. Live DPI and angle snapping are lost on return.
On the Ironclaw, brightness was refused in hardware mode (status 3); nobody recorded that for the others.

**One project only** (OpenLinkHub), so not to be opened on this: M65 RGB Ultra (1B9E) and Ultra Wireless (1BB5, 1BD6), Scimitar Elite Wireless SE (2B22;
OpenMouse [recorded one](https://github.com/OpenMouse-Project/mouse-protocol/tree/76b1b2629728c3ba5368e35231133aa1ac1b6153/captures/corsair-scimitar-elite-wireless-se),
with iCUE changing the DPI in such a visit, but wrote nothing itself), Scimitar Elite Wireless (1BDB), Darkstar (1BB2), Harpoon V2 (2B2E), Ironclaw
Wireless SE (2B32), M55 (2B03), M75 (1BF0 to 1BF2, 2B08), Nightsabre (1BB8), Nightsword v2 (2B1C), Sabre RGB Pro (1B79, 1B7A, 1B98), Sabre v3 Pro,
Makr 75, K65 Plus, Vanguard.

**Headsets:** the visit is built for six receivers; what each can change and why the rest stays closed is in `headset-id-audit.md`.

**Harm that somebody reported**

- In software mode a mouse's buttons come as Corsair's own reports: a real Dark Core stopped clicking
  ([ckb-next issue 854](https://github.com/ckb-next/ckb-next/issues/854)). It must be kept alive (`12` every 10 to 50 seconds) and set back with
  `01 03 00 01`; no source says after what time a device falls back by itself.
- OpenMouse, a real Ironclaw: live DPI and angle snapping were lost after the return.
- OpenMouse, a real Scimitar Elite Wireless SE: one Bragi report written to the wrong interface (3, the keyboard's) re-enumerated the mouse until it was
  switched off and on
  ([README](https://github.com/OpenMouse-Project/mouse-protocol/blob/76b1b2629728c3ba5368e35231133aa1ac1b6153/captures/corsair-scimitar-elite-wireless-se/README.md)).
- Not found: a report of harm from a visit as short as that of 1B4C.

## ATK, VXE and VGN

Vendors `373B` and `3554`; `3554` is shared by many makers. Wireless mice, by their cable or their own receiver. Read 2026-12-26; nothing
was tried on hardware by us. The rule here is that of the owner of 2026-12-25 (H2 in `docs/engineering-rules.md`): one official source is enough,
here the maker's web app ATK HUB, as published readings quote it. No app or firmware was downloaded for this; facts only, no code was taken.

| Key | Project | Origin |
| --- | --- | --- |
| OM | OpenMouse-Project/mouse-protocol `da38edb5` | reads ATK HUB 3.2.27; `captures/` has recordings of real mice, one of them of ATK HUB itself while it changed an R1 Pro |
| AC | NasirA1991/atk-control `72a98010` | reads ATK HUB 3.2.37 (`docs/audit/`); its author changed a MAD R+ and an R1 Pro, owners others |
| AT | cobanov/atkctl `1755d851` | reads ATK Hub 3.2.27, second protocol; replies of an A9 Plus NK recorded |
| RE | randalthor17/hw-re-docs `22f71ede`, `atk-vxe-r1-nk/PROTOCOL.md` | own work on a VXE R1 NK, written and read back |
| VX | Konzumik/vxe-ctl `a3aeeb6d`, `ref/PROTOCOL.md` | reads ATK HUB 3.2.35 and names the class and byte |
| GR | qwerpik/gryzon `6146f2fa` | an A9 Ultimate+, written and read back; the memory in our tests is its |
| AH | yusgsysh/atk-hub `ce39b0c8` | second protocol, receiver 1216; lists of keys on buttons |

### Which mouse it is

A USB id only says where to look. An interface is taken for one of these only with the listed vendor and product, the listed usage page and usage, and
report 8 of the right length; and the mouse must answer the question for its two numbers (CID, MID) with the right command, length and, in the
first protocol, checksum. The 231 pairs that ATK HUB names are in `atk/identities.rs`. One that is not there shows its battery and has no settings.
The same pair means another mouse in the other protocol; the vendor id plays no part (an R1 SE+, 2,31, was seen behind both, AC).

The ids are in `atk/products.rs`. **Left out:** `373B:12AF` (a receiver in 3.2.27, a mouse in 3.2.37); receivers that are only a number in one project (`373B:111B`, `3554:F400`, `F50B`,
`F58D` and the fourteen named below); mice of the maker on usage pages FF10, FFA0 and FFB2 (another protocol).

### Where it can be opened

Linux and macOS hand over everything an interface sends, and on nearly all of these mice the keys that their buttons press come through the interface with the
settings. Windows makes a device of every collection, and only that of the settings is opened there. What the published descriptors show:

| Id | What | On the interface with the settings | Linux | macOS | Read in |
| --- | --- | --- | --- | --- | --- |
| 373B:124C | VXE R1 NK, cable | interface 1: FFB1, FF05. Keyboard, mouse and media keys are on another | **opened by the app** | **opened** | OM `captures/vxe-r1-nk/wired.json`; RE, "USB Interfaces" |
| 373B:1216 | receiver of the second protocol | interface 2: keyboard, media keys, FFB1, FF05 | by the helper | not opened | OM `captures/vxe-r1-nk/receiver.json`; AH `docs/hid.md`; RE |
| 373B:1115 | A9 Plus NK, cable | interface 1: media keys, FF02 (report 13), FF02 (report 8), FF04 | by the helper | not opened | OM `docs/atk-testing.md` 117-128 and `captures/atk-a9-plus-nk` |
| 373B:10C9 | its receiver | the same | by the helper | not opened | OM, the same |
| 373B:1085 | receiver | the settings are collection 5 of interface 1, so four are beside them; which, nobody says | by the helper, if it can name them all | not opened | vxe-battery-tray (a path on Windows) |
| all others | | **no descriptor published** | the same | not opened | "Check my device" prints the collections, so a report settles it |

The number of the interface of 124C is read from the order of the nodes in OM's recording; RE has the same two collections. If it is wrong the mouse is not
found: an interface with a keyboard on it is never taken, whatever its number. The rule file has 124C, interface 01, and no other id of this family.

#### Linux: the helper program

`drivers/hid/hidraw.c` (torvalds/linux `a79543c1`, `hidraw_report_event`) gives every open file every report of the interface, without a filter. A rule in
`udev` would therefore give the keys to every program of the person, so there is none. Between the mouse and the app stands a small program,
`/usr/libexec/device-center/mouse-helper` (`crates/dc-mouse-helper`), which `pkexec` starts with all rights by a policy file of its own:

- **Who may start it:** the person who sits at the computer, without a password. Nobody over the network, in the background or while another person uses the computer.
- **What happens to keys:** keys that the mouse's own buttons press can reach this program while it asks the mouse or changes it. It looks at the number of a report
  and nothing else, overwrites every one that is not the one with the settings (number 8, of an MCHOSE mouse `4D`, of the Omni receiver of ASUS 1 and 3), and never passes on, stores, counts or logs it. Of that number only the answer to the question just sent goes to
  the app. With a mouse that speaks in feature reports it asks for no input report at all. The app itself never opens the interface, so no such key reaches it. After a change the program closes the interface at once and reads nothing.
- **What is sent:** only what the guard of this family takes (`SENT`, `NEVER_SENT`), with a number and length that this very mouse takes; the guard is in the program too, so asking it directly does
  not get around it. The makers this program serves are a table in `makers.rs`, with six entries: ATK (with VXE, VGN, the first mice of Lamzu and Pulsar, and a Redragon), MCHOSE, Rapoo, Ninjutso, AULA and the Omni receiver of ASUS (each below, under its name).
- **Which calls:** `write` and `read` of `hidraw`, and for feature reports `HIDIOCSFEATURE` and `HIDIOCGFEATURE` from `dc-transport-linux`. That crate has these two calls and nothing else, and brings only `rustix`, which
  the program has anyway. Which kind it is, the list of models says, not the one who asks.
- **What it is asked:** blocks of fixed length over a pipe; the first byte is the version, and another one is refused. The two USB ids and the name of the USB port, which is compared and never part of a path; then one report at a time. No
  arguments: `pkexec` writes them into the log of the system.
- **What it opens:** the program finds the interface itself and looks in `sysfs` at the bus, vendor, product, interface number and report descriptor, before and after opening. Every
  collection must be one it can name: mouse, keyboard, system keys, media keys, or a page of the maker's own. The report with the settings must have the listed length, and nothing in it, in, out or feature,
  may be on another page than the maker's own. Otherwise the interface stays closed. This decides on the person's computer about 373B:1085 and all ids without a published
  descriptor. The device it opened must have the numbers that `sysfs` has for that node of `hidraw`.
- **What it keeps of its rights:** before it reads a byte it closes every file it inherited, gives away all capabilities (also from the bounding and ambient sets) and the way to get any
  back (`no_new_privs`), and turns off core dumps. It needs none of them: the interface belongs to `root` with mode 0600, and the program is `root`.
- **How long:** the interface is open for one question: up to half a second, 1.2 seconds for the V3 mice of MCHOSE, and in feature reports half a second and the fixed time that the mouse needs. A call for a
  feature report that the kernel holds longer (up to five seconds for a USB device that hangs) cannot be ended; what comes of it is then dropped, and the app does not wait for it. Then the program ends when the app closes the pipe, after 10 seconds without a question and after 60 seconds in all.
- **Where it is not installed** (AppImage, Flatpak, the plain archive, a build of one's own), or not allowed to start, the mouse is shown with that reason. One that ends in the middle
  of a change means "not confirmed", never "not changed", and the change is not sent again.

**What this does not prevent**
- Any program of the person at the computer can start the helper too, and read or change these mouse settings. That is the same as for every mouse with a udev rule today. None of them gets the keys.

**Tried (2026-12-26, Ubuntu 24.04 in a container, polkit 124, no mouse):** the policy file and the program with the real `pkexec` and `polkitd`, and a made-up session. It started for the person
at the computer and answered; it was refused for a session that is not in use, for one over the network and for a user without a session. With an argument it said nothing.
**Not tried:** a real mouse, a real `hidraw` node, a real desktop session.

#### Why each receiver is a mouse's own

The helper opens no receiver that a keyboard could use too, but for the Omni receiver of ASUS, whose keyboard has a report number of its own ("ASUS ROG and TUF"). `RECEIVERS` in `atk/products.rs` has the reason of each, and a test fails without one. Named by ATK HUB 3.2.27
(atkctl `Sources/ATKKit/Catalog.swift`), all of vendor 373B: `111A` "Wireless mouse 8k dongle", `1155` "Wireless mouse 8k dongle-L1", `11DC` "NK mouse 8K NANO dongle", `1216` "NK mouse NANO dongle", `124F` "Wireless mouse 8k dongle-L0", `1290` "Wireless mouse 8k dongle-M1", `1291` "Wireless mouse 8k NANO dongle-M1", `12CD` "Wireless mouse 8k NANO dongle-M1", `12D1` "Wireless mouse -8K TOWER dongle", `12EA` "Wireless mouse 8k dongle-G", `12F5` "Wireless mouse 8k dongle-M1", `1302` "Wireless mouse 8k dongle-O", `1315` "Wireless mouse 8k NANO dongle-M1", `1332` "Wireless mouse 8k dongle-G", `133E` "Wireless mouse 8k NANO dongle-A1", `133F` "Wireless mouse -1k dongle", `1346` "Wireless mouse 8k dongle-M1", `1347` "Wireless mouse 8k NANO dongle-M1", `1348` "Wireless mouse 8k NANO dongle-M1", `134B` "Wireless mouse 8k dongle". The others:

| Receiver | Why |
| --- | --- |
| `3554:F505` | its name, "VGN Dragonfly 4K Receiver", and an R1 Pro used behind it: `atk-control` `docs/PROTOCOL.md`, "VXE 4K receiver" |
| `3554:F58A` | "VXE NordicMouse 1K Dongle": `vxe-mouse-battery` `7cc012f`, `PROTOCOL.md`; an R1 Pro recorded behind it: `OpenMouse`, `captures/vxe-r1-pro` |
| `3554:F58E` | "VXE Mouse 1K Dongle", an R1 SE+ behind it: `OpenMouse` `docs/atk-testing.md` 427-434; `ATK_tray` `7a5d9e3`, `models.py` |
| `373B:101A` | "ATK Mouse 1K Dongle", an A9 Ultra used behind it: `OpenMouse` `docs/atk-testing.md` 39; `atk-a9-driver` `a320060` |
| `373B:101B` | "ATK Mouse 8K Dongle": `OpenMouse` `docs/atk-testing.md` 52; `atk-a9-driver` `a320060`, `catalog.py` |
| `373B:1031` | of an F1 Ultimate: `ATK_tray` `7a5d9e3`, `models.py`; `atk-control` `RECEIVER_CEILINGS` |
| `373B:1040` | a MAD R+ used behind it: `atk-control` `docs/PROTOCOL.md` 156; of a MAD R Major+: `ATK_tray` `7a5d9e3`, `models.py` |
| `373B:104D` | of a MAD R: `ATK_tray` `7a5d9e3`, `models.py`; `atk-control` `RECEIVER_CEILINGS` |
| `373B:1085` | "Wireless mouse -1k dongle": `vxe-battery-tray` `19c0c64`, `README.md`; two mice used behind it: `atk-control` `docs/PROTOCOL.md` 284, 294 |
| `373B:10C9` | "Nearlink Mouse Dongle" and "NK mouse NANO dongle", an A9 Plus NK used behind it: `OpenMouse` `docs/atk-testing.md` 114-128 |
| `373B:11D9` | "Wireless mouse 8k dongle-L", an A9 Ultimate used behind it: `OpenMouse` `docs/atk-testing.md` 219-240 |
| `373B:11F4` | an A9 NB Ultra behind it, by its owner's report: `atk-control` `atk_control/devices.py` 211 |
| `373B:11FE` | a mouse (1,37) used behind it: `atk-control` `docs/PROTOCOL.md` 410; `atk-a9-driver` `a320060`, `catalog.py` |
| `373B:1278` | an A9 Ultimate+ used behind it: `gryzon` `6146f2fa`, `README.md` 48 |

Until 2026-12-26 the list also had 373B:1159, 115E, 11A7, 11A9, 11C8, 11CD, 11CE, 11D8, 11FD, 1279, 127A, 12CC, 12E9 and 1303. They are only numbers in one table of AC (`RECEIVER_CEILINGS`), without
a place in the maker's app and without a mouse that was seen behind them, so they are out on every system.

#### macOS: closed

`IOHIDQueue` could be given the elements of report 8 alone. Apple's source (apple-oss-distributions/IOHIDFamily `777ccd96`, `IOHIDElementPrivate.cpp`, `processReport`) shows that a queue
gets only the elements added to it, but also that an element is queued only when its value changed: the same answer twice would be lost. The option that turns that off, and
whether the whole report can be had through public functions, are in no document of Apple that was found. So it stays closed. A try on a real Mac has to show:

1. With only the elements of report 8 in the queue, and the device opened without seizing it, pressing a button that types a key gives the app nothing at all: no value, no callback, no count.
2. Each answer comes whole: all 16 or 63 bytes, in order, also those of a report whose elements are one array.
3. The same question twice gives two answers with the same bytes.
4. Whether the Input Monitoring permission is asked for, and that everything else works when it is refused.
5. That macOS lets the app send report 8 while the system uses the same interface as a keyboard.

An idea, not built: two different questions in turn, such as the battery and the two numbers of the mouse. The command is a byte of each answer, so consecutive answers always differ in that element. That
does not help with elements that stayed the same, whose old value would have to be read from the element itself; whether that is safe only point 2 shows.

**The battery without opening it.** Newer Linux kernels read it by themselves: `drivers/hid/hid-kysona.c` (in v6.15, not in v6.12) for `3554:F58A` and `F58C`,
and `hid-pulsar.c` in the master branch also for `3554:F58F` and `373B:1085`. That entry of the system's list is then shown for the mouse, and the helper asks only which mouse it is and whether it is
there. No other interface with a battery report is published.

### Commands

Report 8. **First protocol**, 16 bytes after the number: command, 0, address (two bytes, high first), length, data; the 17 bytes add up to 55.
**Second**, 63 bytes: checksum (requests only), 72, target (1 behind a receiver), 0, 0, command, length, data. Sources of every command: `SENT` in `atk/mod.rs`.

| First | Second | What |
| --- | --- | --- |
| `03` | `81` | whether the receiver reaches its mouse |
| `10` | `4A` | CID and MID |
| `04` | `07`, `0F` | battery, charging. The byte is a percentage in ATK HUB, 1 to 100; 0 or more than 100 is no level |
| `08`, `0E` | `09`, `17` | read the memory, the profile in use; the settings, the table of stages and buttons |
| `12`, `17` | | which firmware it has; whether long range is on |
| `07`, `0F`, `16` **change** | `01`, `02`, `03`, `05`, `0B`, `0C`, `0D`, `15`, `16` **change** | see below |

**Never sent:** first protocol `05`, `06`, `13` (pairing), `09` (factory reset), `0D`, `5A`, `5B` (upgrade); second `13` (reset), `18` (writes any memory), `82`,
`83` (pairing). The first protocol’s profile command (`0F`) is available only for the Keep operation described below. Macros remain closed. The guard checks the address, length and check bytes of each write, and refuses the left and the right button.

### Settings

A change reads the mouse's numbers and settings, writes only what differs and reads again, up to three times; the change is never sent twice.

| Setting | First protocol: place | Second: command | Rests on (first; second) |
| --- | --- | --- | --- |
| Polling rate | `00` | `01` | recording of ATK HUB, OM; ATK Hub, AT |
| DPI stages | `02`, `04`, `0C`; PAW3955 `1B00` | `02` | the same; the same |
| Colours of the stages | `2C`, two at a time | closed | recording of ATK HUB, OM |
| Lift-off: Low, Medium, High | `0A` | `03` | the same as the rate; the same |
| Lift-off: 0.7 to 1.7 mm | `0A`, 1 to 11 | `03`, 0 to 10 | two separate: GR and OM; ATK Hub, AT |
| Debounce | `A9` | `16` | as the rate |
| Sleep | `AD`, and `B7` where `B5` is on; an A9 Ultimate+ (1,53) only `BB` | `15` | as the rate; `BB`: two separate, GR and OM `docs/zaopin-testing.md` |
| Straight lines (angle snapping) | `AF` | `0B` | ATK HUB 3.2.35 byte 175, VX; ATK Hub, AT |
| Motion sync | `AB` | `0D`, read at 6 | recording of ATK HUB, OM (`receiver-atk-hub.txt` 169-176); ATK Hub, AT, and RE on a real R1 NK |
| Ripple control | `B1` | `0C`, read at 8 | the same recording, 189-196; the same |
| Light that shows the stage | `4C` to `53` | closed | two separate: OM `docs/vxe-r1-pro-testing.md` and AC `set_led_mode` |
| Buttons 3 to 6 | `60`, four bytes each | `05` | ATK HUB 3.2.35, VX; two separate: RE and AC |
| Keys on a button | `100`, 32 bytes each | `05` | ATK HUB 3.2.35, VX; two separate: RE and AH |
| Performance mode: Basic, Competitive, Competitive Max | `B5`, six bytes: the sleep of the sensor as it was read, then 0, 1 or 2 | not built | ATK HUB 3.2.35 byte 185, VX; OM `ef29e64d` `docs/atk-testing.md` L170-L181 and L245-L254 |
| Rotation of the sensor, -30 to 30 | `BD`: the angle, then 1 for on; 0 degrees is off | none has it | ATK HUB 3.2.35 byte 189, VX; the same document L108-L131 and L292-L295 |
| Long range | commands `16` and `17` | not built | ATK HUB 3.2.35, VX; AC `a976598a` `docs/audit/ultra-long-range-hardware.md`, the frames of a real MAD R+ |

**Rates** are not offered above 1000 Hz by cable, nor above what the receiver is listed with, unless the mouse already uses one.
**Stages:** in the second protocol they are added and removed only on the R1 NK, where RE did it; others keep their number, and the app has no button to add or remove one.
**Colours:** only of a mouse with the light that shows the stage, and only when every colour has its right check byte. The colour beside one that changes goes back byte for byte.
**Lift-off on a scale:** the PAW3950 Ultra and the PAW3955 have numbers 1 to 11 for 0.7 to 1.7 mm. AC has two heights for them. Real mice settle it: an A9 Ultimate, an A9 Ultra Max 2.0, an
A9 Ultimate+ and an A9 Plus 3.0 came with number 6, 1.2 mm, which AC calls "unmapped".
**Sleep of the A9 Ultimate+ (1,53):** GR measured it on the mouse (its commit `6146f2fa`): the mouse was gone 11 seconds after the last movement whatever `AD` said, and 61 seconds with 60 at `BB`. A real device
beats the app, so `BB` is what is shown, from 10 seconds to 4 minutes, and a change writes only `BB`: the time that ATK HUB shows (`AD`) and that of the sensor (`B5` to `B8`) stay as they were. GR writes all three; its commit says that `AD` does not count, and `src/mouse.rs` that a shorter time of the sensor stops the pointer sooner. The other A9 Ultimate+ (1,39) was not looked at: its sleep is closed.
**Performance mode:** 3 ("MAX 13K") is known by its number only: then the row is not shown. ATK HUB offers Competitive Max on some mice, and its readers do not agree on which: it is there where an owner chose it (2,37 and 2,54), and where it is on already.
**Rotation:** not on 2,128 and 2,137 (`SensorAngle` false in ATK HUB 3.2.37), on 42 others only from the firmware on that ATK HUB asks for (`turns_since`, AC `a976598a` `atk_control/hub_data.py` L246-L290; the mouse says its firmware to `12`), and only where the four bytes were ever written. An angle that is stored and off is shown as "Not turned".
**Long range:** asked for only behind a receiver, as ATK HUB shows it, and not on the 23 mice that it leaves out (`FarDistance` false). A mouse that does not answer has no row.

**Keeping changes after power-off.** The first-protocol A9 Ultimate (1,3), MAD R+ (2,54) and VXE R1 Pro
(2,8) update a working profile when changed. The **Keep in the mouse** action is available after Device Center
has confirmed a change and has read the settings. It briefly switches profiles and returns to the profile that
was active. The pointer speed and button actions may change in between. The app warns before sending, and
`dcx input set --keep` prints the same warning.

- [ATK Control’s protocol and hardware evidence](https://github.com/NasirA1991/atk-control/blob/main/docs/PROTOCOL.md#onboard-profile-commit) reports that DPI edits made with this sequence survived a power cycle on a VXE R1 Pro and a MAD R+. The A9 Ultimate owner’s [report](https://github.com/NasirA1991/atk-control/issues/11) records persistence after reconnection.
- [ATK Control’s reading of ATK HUB](https://github.com/NasirA1991/atk-control/blob/main/atk_control/protocol.py#L859-L877) encodes command `0F` with address 0, length 1, and a zero-based slot 0–3. Device Center reads the original slot using `0E`, sends each switch once, and separately reads each active slot. It rechecks the current mouse identity before sending a restoration. [Independent reading of ATK HUB 3.2.32 by hrtz](https://github.com/azaek/hrtz/blob/main/docs/PROTOCOL.md#atk)
- The allowed links are A9 Ultimate cable `373B:11B6` and 8K receiver `373B:11D9`, MAD R+ cable `373B:104B` and 8K receiver `373B:1040`, and R1 Pro 1K receiver `3554:F58A` and 4K receiver `3554:F505`. Each also requires the exact first-protocol CID/MID. The same USB ID can front a different mouse.
- Device Center can verify that the original profile returned. Check the settings after switching the mouse off and on to verify persistence. This operation has not been tested on hardware with Device Center.

**Tried by whom.** On these pairs an owner is known to have changed the named things and read them back. Everywhere else, and for everything not named, the app
and `dcx` say that nobody is known to have tried. What an owner tried is not always offered: see "What stays closed".

| Mouse | CID, MID | Changed by its owner | Source |
| --- | --- | --- | --- |
| A9 Ultimate | 1,3 | rate, stages, colours, lift-off, straight lines, ripple control, light, buttons, rotation | AC, OM (ripple control: OM `ef29e64d`, `docs/atk-testing.md`) |
| A9 Ultra Max 2.0 Tri-Mode | 1,37 | rate, stages, debounce, sleep, straight lines, motion sync, ripple control, buttons | AC |
| A9 Ultimate+ | 1,53 | everything but motion sync and ripple control; keys on buttons too | GR |
| VXE R1 Pro | 2,8 | everything but keys on buttons, rotation and long range | AC, OM |
| ATK MAD R+; F1 Pro Max | 2,54; 2,37 | everything but keys on buttons | AC; OM `ef29e64d` `docs/atk-testing.md` L100-L142 |
| VXE R1 Pro Max; R1 SE+ | 2,27; 2,32 | everything but buttons | OM |
| VXE R1 SE+ | 2,31 | rate, stages | AC |
| X1 Pro Max; A9 Plus NK | 2,39; 2,83 | everything but light and buttons; the performance mode only of 2,83, and no rotation or long range | OM; AC |
| VXE R1 NK (first protocol) | 2,67 | rate, stages, light, buttons | AC |
| VXE R1 NK (second) | 2,8 | everything, keys on buttons too | RE |
| VXE R1 S NK (second) | 2,9 | everything but keys on buttons | AC |
| VXE R1 SE+ (second) | 2,22 | rate, stages, buttons | AC |
| A9 Plus 3.0 (second) | 2,34 | everything but straight lines and keys on buttons | AC |

### What stays closed

- **DPI on PAW3311 and PAW3315, first protocol:** the readings differ and no real mouse settles it.
- **DPI and lift-off of 1,30:** two versions of ATK HUB name another sensor.
- **PAW3395SE:** AC counts in steps of 50, OM by a list with gaps. A real R1 SE+ settles it for the list (`12`, `25`, `4B` are 800, 1600, 3200).
- **PAW3955:** AC reads four bytes, OM, VX and GR six at `1B00`. GR's real mouse settles it.
- **Lift-off on the PAW3395 Ultra, and on the PAW3950 in the second protocol:** one source has two or three heights, another eleven.
- **Sleep of the A9 Ultimate+ with 1,39:** see "Sleep" above.
- **Light of the second protocol:** ATK HUB leaves it on for mice whose owners say they have none. **Light of the R1 Pro Max when it says off and breathing.**
- **Colours of the stages in the second protocol:** no mouse with such a light was seen. They are kept as they are.
- **Media keys on buttons of the second protocol:** one source, AH, without a real try. Reading them is possible.
- **Macros:** changing them is not built. Looked at 2027-01-02 for stored macros of ATK and VXE: the one public reading of where they are kept and how they are bound that was found ([OpenMouse](https://github.com/OpenMouse-Project/mouse-protocol/tree/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/atk)) is of the R1 family, and the app has no macro pages for this protocol yet.
- **Choosing the profile** (2027-01-01) is offered only where somebody switched it on a real one and read it back: A9 Ultimate (1,3), MAD R+ (2,54) and VXE R1 Pro (2,8), command `0F` with the numbers 0 to 3 (atk-control's reading of ATK HUB, and hrtz), and on the Atlantis generation of Lamzu and on Pulsar (see their section). Not on the second protocol, whose command for it nobody gives.
- **Performance mode of the second protocol** (`1F`): AC takes it from another project. **Long range of the second:** its numbers mean something else there.

### Not certain

- **Sleep on other mice of the first protocol:** they too can have a time at `BB`. Nobody measured which of the two counts there, and nothing disagrees with ATK HUB, so its place is used.
- The level is what ATK HUB prints as a percentage. How the mouse works it out nobody says.

## MCHOSE

Mice only. Added 2026-12-26 from published sources; **nothing here was tried by us**. MCHOSE has four protocols; which one a mouse speaks is in
`crates/dc-protocol/src/input/mchose/models.rs` (`Model::variant`). The commands and never-sent list are in `mchose/mod.rs`, with a link beside each. The
maker's web app is M HUB (`mchose.com.cn`), for the G3 its page `/gmouse`, and for the first A5 a Windows program. We did not open or download any of them.

### Sources

| Short | What it is | Kind |
|---|---|---|
| T | [michalzembron/MCHOSE-Tray](https://github.com/michalzembron/MCHOSE-Tray/blob/3391b566ac0699c4bb032e49ef56c2110b5a2d11/docs/PROTOCOL.md): M HUB `main-*.js`, `readMap$1`, `setMap$1`, `mouseDiffConfig$1`; each command marked as tried on an A7 V2 Ultra or not | official reading, with a real mouse |
| B | [Bagareal/myL7PRO](https://github.com/Bagareal/myL7PRO/blob/3e825fd85e3e933c938569eb5e17d2cb54d16af5/PROTOCOL.md): M HUB `main-B_prkphY.js`, and recordings of what it sent to an L7 Pro | official reading and recording |
| A | [alexfrih/mchose-linux](https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/PROTOCOL.md): M HUB `purify.es-Dc-oxOSy.js` (`X3`, `Rat`), `/gmouse` `page.pretty.js`; an L7 Pro and a G3 V2 | official reading, with real mice |
| O | [OpenMouse-Project/mouse-protocol](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/mchose-protocol.md): M HUB `purify.es-DfJclCKp.js`, build 0cac79355; recordings on an L7 Pro+; an A7 V2 Ultra+, L7 Ultra, L7 Ultra+, A7 Ultra and A7 V3 Ultra+ | official reading, recording, real mice |
| H | [HifumiDaisuki01/MchoseBatteryTray](https://github.com/HifumiDaisuki01/MchoseBatteryTray/blob/1e20f9b6910bf1e0743d3d20d9688b87e8c992a4/PROTOCOL.md): M HUB `purify.es-CjCZz1i7.js` with its SHA-256; the list of models, and the order of the bits | official reading |
| W | [Wangpinglan/mchose-linux](https://github.com/Wangpinglan/mchose-linux/blob/5f5ad5fad8f74d001578ce5d9caf304d9622a266/PROTOCOL.md): the Windows program 2.0.6.6, with class names; an A5 Pro | official reading, with a real mouse |
| K | [aipno/mchose-linux](https://github.com/aipno/mchose-linux/blob/6711102e7ef0ffa5784e4d563a247228f98af591/docs/PROTOCOL.md): a K7 Ultra | real mouse |
| V | [brayanspagnol/OpenMHub](https://github.com/brayanspagnol/OpenMHub/blob/537db3da4e83f07447b684e4cf657f83d4d18a17/app/renderer/drivers/realtek.js): an A5 V3, limits from `mouseDiffConfig` | official reading, with a real mouse |
| L | [LORQAQ/mchose-tray](https://github.com/LORQAQ/mchose-tray/blob/a40465a130ed9b33f61ae1283c6cdbb08b7267c7/docs/PROTOCOL.md): an A7 Pro | real mouse |
| N | [Fri-eren/MouseNest](https://github.com/Fri-eren/MouseNest/blob/8b18673680bf75b0d6be66605537de64c71add88/docs/MCHOSE_PROTOCOL_NOTES.md): a list of ids "from the web driver", without a place | ordinary |
| R | [hadoooooouken/M-RustHub](https://github.com/hadoooooouken/M-RustHub/blob/af046a5e94bd7a8bc1897c24fc2b1609f703a496/docs/protocol_buttons.md): a G3 V2 | real mouse |

A project that ports another one is not counted as separate from it.

### Models

`T` in the last column: somebody is known to have changed all of that on a real one. The app and `dcx` name what nobody is known to have tried.

| Protocol | Mouse, by cable | Settings | Known to be tried |
|---|---|---|---|
| 1 | L7 Pro `5253:00B0` | DPI, rate, height, sleep, delay, straight lines, motion sync, ripple control, buttons | T (B, A) |
| 1 | L7 Pro+ `3837:4015` | the same | DPI, rate, height, delay, motion sync (O) |
| 1 | L7 Ultra `5253:00B1`, L7 Ultra+ `3837:4016` | the same | DPI; on the Ultra+ also rate and height (O) |
| 1 | A7 V2 Ultra `3837:4019` | the same | T but for the buttons (T) |
| 1 | A7 V2 Ultra+ `3837:4021` | the same | T (O) |
| 1 | A7 V2 Pro `3837:4018`, A7 V2 Pro+ `3837:4023` | the same; the Pro+ without the height | the height of the Pro (O) |
| 1 | A7 Ultra `5253:0011`, `5253:1011` | the same | rate (O) |
| 1 | K7 Ultra `3837:4150` | the same | all but the three switches and buttons (K) |
| 1 | A7 Pro `5253:0010` | without the height | DPI (L) |
| 1 | A5 V3 `3837:4022` | without the height | DPI, rate, sleep, delay, buttons (V) |
| 1 | M7 `5253:0020`, A7 `5253:0070`, L7 `5253:00C0` | without the height; DPI only shown | nobody |
| 1 | M7 Pro `5253:0030`, M7 Ultra `5253:0031`, AX5 V2 `5253:00A1` and `3837:4010`, A5 V2 Ultra `3837:1101`, A7X Ultra `3837:4011`, A7 Ultra (RE) `3837:4110` | battery only | – |
| 2 | G3 V2 `3837:418C` | DPI, rate, sleep, delay, straight lines, wheel direction | T (A) |
| 2 | A7e `3837:4012`, A7e Pro `3837:4013` | battery only | – |
| 3 | `3837:4026` to `402A`, `4030` to `4038` (A5 V3 Pro, A5 V3 Ultra+, K7 V2 Pro+, K7 V2 Ultra+, G3 V3, V7, A7 V3, Pro, Pro+, Ultra+, R7 Ultra, K5 Pro, K5 Ultra) | DPI, rate, sleep, delay, straight lines, motion sync, ripple control; the height of the K7 V2 Pro+, A7 V3 Pro and A7 V3 Pro+ | nobody |
| 3 | `3837:403A` to `4040` (A7 V3-X, K7 V2 Pro, K7 V2 Ultra, A7 V3 Ultra, V7 Pro, A7 V3 Magnetic, K5 V2) | battery only | – |
| 4 | A5 Pro `2023:F017`, A5 Pro Max `F019`, AX5 Pro `F026`, AX5 Pro Max `F022` | rate, height, sleep, delay, straight lines; DPI of the A5 Pro Max, of the others only shown | rate of the A5 Pro (W); the A5 Pro Max was used with a program that sets DPI and rate (O) |

Receivers: protocol 1 `5253:1020` (8K), `5253:1021` (1K), `3837:1001`, `1009`, `100A` (1K), `100B` (8K), `100C`; protocol 2 `3837:4245`; protocol 3
`3837:1014`, `1016`, `1018` (8K), `101C`, `101D`; protocol 4 `2023:F013` (1K), `F015` (4K), `F024`. In protocols 1 and 4 the mouse behind one says which it
is. In protocol 3 it does not: an A7 V3 Ultra+ and a K7 V2 Ultra+ both gave the number of the A5 V3 Ultra+. There only what every one of them has can be
changed, and the DPI is shown.

### Recognising one

Vendor and product, interface 2, the maker's collection (FF01:0001, for protocol 2 FF01:0010, for protocol 4 FFFF:0000), its reports with their lengths, and
then an answer in the expected form. `5253` is an id of the maker of the chip, and `2023` is not only for mice, so none is taken by its vendor alone.

**The interface with the keys** is another one wherever a source says it: interface 1 on an L7 Pro (A), an A7 Pro (L), a K7 Ultra (K) and a G3 V2 (R), and
interface 2 has only the maker's collections there and on a K7 V2 Ultra+. **No id is known that shares it with keys.** For the other models no source
shows the interfaces. So the descriptor is looked at each time before the mouse is opened, and on Linux and macOS an interface that has anything beside the
maker's collections is not opened. Windows gives each collection by itself, and only the maker's are opened there.

On Linux a rule gives access before anybody can look, and to every program of the person. So **only an id of which a source shows interface 2 has a udev rule**
(`WITHOUT_KEYS` in `mchose/models.rs`, with a test):

| Id | What shows it |
|---|---|
| `5253:1020`, the 8K receiver of the L7, M7, A7 | A, with an L7 Pro: three interfaces, the third with FF01 and FF0B |
| `5253:1021`, the 1K receiver | L, with an A7 Pro: a table of all three |
| `3837:1001`, the receiver of a K7 Ultra | K: the two collections of interface 2 |
| `3837:418C`, `3837:4245`, a G3 V2 and its receiver | R: what is on each of the three |
| `2023:F015`, the 4K receiver of an A5 | W: the whole descriptor; interface 2 by [Klegus/mchose-macos](https://github.com/Klegus/mchose-macos/blob/7fd17a6664c59053de75facee3ee2fce7d631eea/README.md#L138) |

**No rule**, because no source shows whether keys come along: `5253:0010`, `0011`, `1011`, `0020`, `0030`, `0031`, `0070`, `00A1`, `00B0`, `00B1`, `00C0`;
`3837:1009`, `100A`, `100B`, `100C`, `1014`, `1016`, `1018`, `101C`, `101D`, `1101`, `4010` to `4013`, `4015`, `4016`, `4018`, `4019`, `4021` to `4023`, `4026` to
`402A`, `4030` to `4038`, `403A` to `4040`, `4110`, `4150`; `2023:F013`, `F017`, `F019`, `F022`, `F024`, `F026`. All but `4012`, `4013`, `101C` and `101D` are asked by the helper program (below). Of `3837:1018` a source names some reports of interface 2
without saying that these are all, and of `3837:100B` one names the collections of the whole mouse but not their interfaces. Of the others the app and `dcx` say on Linux why they
are not opened, and "Check my device" writes what the interface holds. **One such report without `0001:` or `000c:` in it is enough to add the id to the list.**

### Linux: which of them the helper program asks

The program of "Linux: the helper program" above has an entry for these mice (`crates/dc-mouse-helper/src/makers.rs`): protocol 3 in output and input reports, protocols 1 and 4 in feature reports.

- **Cables:** every one in the lists above without a rule but the A7e and A7e Pro. M HUB (H), and for the first A5 and AX5 the maker's own table (W), have them as mice.
- **Receivers:** `3837:1009`, `100A`, `100B`, `100C`, `1014`, `1016`, `1018`, `2023:F013` and `F024`; `RECEIVERS` in `mchose/models.rs` has the reason of each. **Not `101C` and `101D`:** of those there is only
  the number in M HUB's list of receivers, with no mouse. No source shows a keyboard behind any of them, and none says that there can be none.
- **Beside the settings** may be a mouse, a keyboard, system keys and media keys. A report with the number of the settings and any of those in it, in, out or feature, keeps the interface closed. The first A5 and AX5
  have reports without a number, so nothing at all can be beside theirs.
- **Not asked:** the A7e and A7e Pro (`3837:4012`, `4013`). Their answers are input reports without a number, so a key could not be told from an answer.

**Protocol 3.** An answer is report `4D` with 63 bytes, version 1, a checksum that is there and right, the error byte 0, the command of the question and the length that belongs to it; for the DPI also the profile that
was asked about. What the mouse says by itself has the command `0600` (A) and is overwritten like a key. An A7 V3 Ultra+ gave all the answers used here in 1 to 3 ms by cable, and its receiver takes 1.001 seconds to say, with
the one byte `FF`, that the mouse is out of reach (O, `src/drivers/mchose/v3-hid.ts` 78-90). So the helper waits up to 1.2 seconds for these mice, and the app shows such a mouse as asleep or out of reach.

**Protocols 1 and 4** have no checksum. The helper sets the question as a feature report, waits (90 ms; 35 ms for protocol 4), fetches the report with the same number and length once, and closes the interface. For a change
it sets the report and closes; nothing has to be fetched for the mouse to take it. It never asks for an input report there, so keys that are typed meanwhile stay in the kernel and go when the interface is closed. What an answer rests on:

| | Protocol 1 | Protocol 4 |
|---|---|---|
| Number and whole length | as the question | 64 bytes, as the question |
| Told from the question | something other than zeros follows the command | the first byte is `A1`; in every question it is 0 |
| Of this question | the command repeated | page and command repeated, for the DPI also the profile |
| What it holds | battery: one of the vendor ids `3837` and `5253`; configuration: a count of stages, stages, rates and a resolution that there can be | read by the app, which takes no value that there cannot be |

**An answer from before to the same question** looks the same, and O saw a mouse of protocol 1 give an old one when it was asked too early. It cannot make a change look done that was not: the answer
before the change is the last old one there is, so it either has another value, and the app asks again, or the mouse had the wanted value already. A battery level can be the one of the question before, a minute old.

### Commands

Protocol 1 inverts every byte behind the report's number. Each change is followed by reading the configuration, up to five times, because the mouse can need
up to two seconds (O).

| Command | What | Sources |
|---|---|---|
| `11 06` | battery, link, which mouse | T, B, A, O, H, K |
| `12 67` | the configuration, 63 bytes | T, B, A, O, K |
| `12 40` | DPI, up to six stages, the two directions apart | T, B, O (recorded) |
| `11 41` | rate; 0 for the link that stays as it is | T, B, O (recorded) |
| `11 42` | height, and one of ripple control, straight lines and motion sync (1 on, 2 off), or the performance mode (1 to 3), or the angle (after a 1); the height goes along each time, all other fields stay 0 | T, B, O (recorded); mode and angle O |
| `11 43` | delay, 0 to 20 ms | T, B, O (recorded) |
| `11 0A` | sleep, 0 to 100 minutes | T, B, O |
| `12 52` | one button; the left (0) and the right one (2) are refused | B (recorded), O |
| `55 30`, `55 ED`, `55 0E`, `55 0F` | G3: battery, link, read and write the settings, which have no buttons in them | A, R |
| `0900`, `0002`, `0003` | V3: battery, settings, DPI | A, O, H |
| `0102`, `0103` | V3: write the settings and the DPI. The count and the stage have other places than when they are read | A, O |
| page 0: `81`, `83`, `85`, `87`, `88`; page 1: `80`, `81`, `82`, `84`, `88` | first A5: firmware with the number of the mouse, battery, profile, sleep, delay; rate, DPI, stage, straight lines, height | W, O |
| page 0: `07`, `08`; page 1: `00`, `01`, `02`, `04`, `08` | the changes of the same | W, O |

**The battery is a percentage in every one of them**: the maker's app shows the byte as it is, and one outside 1 to 100 is "not known".

### Where the sources differ, and what was done

- **The link of a mouse in protocol 1.** O reads bit 4 for the A7 V2. H shows from the maker's parser that it is bit 3, and a K7 Ultra, an L7 Pro+ and an
  A7 V2 Ultra+ behave like that. Bit 3 is used. A receiver repeats an old level for a mouse it does not reach, so this decides whether a level is shown.
- **The heights of an L7 Pro.** A counts from 0, the recording of B from 1. The recording holds, and O has the same for the L7 Pro+ and the A7 V2 Pro. Of the A7 V2
  Pro+ O says 0, so its height is closed.
- **`3837:100A`.** O calls it the id on Bluetooth, T, H and V a receiver of 1000 Hz. In both cases it gets no more than 1000 Hz.
- **`55 ED`.** A, R and two more read 1 as "the mouse is there", V the other way round. Tried on real ones by A and R. If it were wrong, the app would show a
  mouse as off, not an old level.
- **The sleep time and DPI of the first A5.** `Klegus/mchose-macos` reads other bytes from the same program. An A5 Pro (W) gave 900 seconds, which is the 15 minutes
  of the maker's table; that reading is used.

### What stays closed

- **The left and the right button**, everywhere. So also the buttons of the G3 V2 (`55 09`) and of V3 (`0101`): one command writes all of them. On the G3 V2 it
  makes the mouse drop off for a moment, too (R).
- **`12 57`**, which writes the whole configuration of protocol 1: it has the left and right button in it, and T has it among the commands not to send.
- **G3 V2, height**: A counts from 1, R from 0. **Settings by its receiver**: A saw that the receiver kept them and the mouse did not get them, V writes them.
- **V3, height** of the models with two heights (A counts from 1, O from 0) and with five, for which the app has no row; of `4026`, because other models give
  that number. Two different delays for the left and right button are only shown as "not reported".
- **G3 V2 Pro**: `4042` in one list, `4242` in another. **G3 A and G7**: `A8A5:2255` and `A8A4:2255` are ids of the chip's maker YJX, and more than one model has
  them, so a mouse of another brand would be called MCHOSE.
- **Turning the sensor and the performance mode** (2026-12-29): [O at ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/mchose-protocol.md#L437-L475), from M HUB, changed and put back on a real
  A7 V2 Ultra+. The mode comes back in the upper two bits of byte 17 (0, 2 and 3; 1 is none), the angle in byte 49, -30 to 30 degrees. After 1.2 seconds the mouse still said the old value, so it gets 1.6 seconds and is then asked several times. V3: the
  lower two bits of byte 5 and byte 6 of the settings (L650-L690 there); nobody is known to have tried it. No source says to which side a positive angle turns. A number that M HUB does not have is shown and not changed; on a V3 mouse nothing in that block
  is changed then, because it is written whole.
- **Motion sync and ripple control of the first A5**: W does not have them, and Klegus and O, which read the same program, ask for them with different commands (`09` and `89`). Of the G3 V2
  A says that only the Pro has them.
- **The sensor's angle, performance modes, profiles**: the app has no rows for them (profiles: not built). **Macros**: not built; a
  button that plays one stays as it is.
- **Lights**: an A7 V2 Ultra+ answers the question for them with zeros, and M HUB shows none for the L7 Pro. The charging dock MagDock (`3837:1012`) has some
  and is no mouse. The colours of the DPI stages of the first A5 are known (W) and not built.
- **Bluetooth**: no source shows the maker's collection there.

### Never sent

Reset (`11 0B`, `0105`, page 0 `C0`, page 1 `0D`), the profile switches, game mode, macros, names, the button commands above, and anything on FF0B, which is for the
firmware. Mice whose firmware is being replaced (`2023:F012`, `F016`, `F018`, `F021`, `F023`, `F025`) are not in the list of models.

## ASUS ROG and TUF

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of ASUS. The code is in `crates/dc-protocol/src/input/asus/`: ids and what each mouse has in
`models.rs`, the commands and the never-sent list with a link beside each in `mod.rs`, what may follow a command in `report.rs`.

### Sources

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| R | [dvalfrid/rigstats 0cc3106d](https://github.com/dvalfrid/rigstats/blob/0cc3106d5a1cd444bad81a3bc97079f1e0797a4f/docs/control-architecture.md), lines 1530-1960: a reading of ASUS Gear Link (gearlink.asus.com), its module for the Harpe Ace Aim Lab Edition (1A94), with the names of its functions; and what its author changed on that mouse | MIT | official, and a real device |
| S | [phifogg/squire-gear b1062ce2](https://github.com/phifogg/squire-gear/blob/b1062ce2452e43c6ea640c5b8ac5c36c5f3143c2/protocol.json): recordings of a Keris II Origin, of what Armoury Crate sent to it, and a user's report of a Harpe II Ace | MIT | real devices |
| G | [seerge/g-helper ddece35f](https://github.com/seerge/g-helper/tree/ddece35f5cb3b19b46ad88db1e06d3db036f511f/app/Peripherals/Mouse): all models | GPL-3.0 | ordinary |
| L | [libratbag f77322f9](https://github.com/libratbag/libratbag/tree/f77322f9c8fa3d6ef27685628a5bed8080954ac9) (`src/asus.c`, `data/devices/asus-*`) and [ratbag-python cd6146e1](https://github.com/kyokenn/ratbag-python/tree/cd6146e17fb4438619b22f53e875a982a279dd31), which rogdrv uses. The driver of both is by one author, so they are **one** source | MIT | ordinary |
| O | [OpenRGB 04aeccb4](https://github.com/CalcProgrammer1/OpenRGB): interfaces, usage page, lights | GPL-2.0-or-later | ordinary |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/asus-harpe-ace-mini.md): a Harpe Ace Mini by cable and receiver. Its table of other models is taken from G, L and O and is no source | AGPL-3.0 | a real device |
| 1 | One model each, on a real one: [rogdrv-web ba6b9300](https://github.com/AriseFX/rogdrv-web) (1A72, GPL-3.0), [ChakramXControl fccef07f](https://github.com/RhoninSeiei/ChakramXControl) (1A18, MIT), [keris-control c9584422](https://github.com/Nonempirical/keris-control) (1B16, no licence), [rog-harpe-mac b089491e](https://github.com/SHD-ISAC/rog-harpe-mac) (1A94, MIT), [rog-mouse-battery 0e2874cd](https://github.com/BillyNeverDies/rog-mouse-battery) (197F, MIT), [rog-battery-monitor 533807ed](https://github.com/Darkdragon14/rog-battery-monitor) (1979, MIT), [rog-keris-configurator 738ee84c](https://github.com/awazakh/rog-keris-configurator) (1A68, MIT), [asus-md301-indicator b4cd0843](https://github.com/lukileczo/asus-md301-indicator) (1CD3, MIT) | | real devices; their commands are mostly from G or L |

Facts only were taken; no code.

### How a mouse is recognised

Vendor 0B05, a listed product id, the interface of that model, on it a collection FF01:0001 with an output report of 64 bytes without a number (behind the two receivers of several mice: numbers 1 and 3, 63 bytes), nothing on that
interface that is not the maker's own, and an answer that repeats the question. An answer `FF AA` is a mouse that sleeps or does not know the question: never a level.

- **The Omni receiver (1ACE)** carries a mouse and a keyboard. It is asked what it has (`A0 00`, report 1), and only then the mouse (report 3), if it is one we know. The keyboard (report 2) is never asked, not even for its battery.
- **The SpeedNova 8K receiver (1AD0)** comes with the Harpe II Ace and the Harpe II Extreme Edition 20, which count their DPI differently. It does not say which one it has, so only the battery is shown. By cable the Harpe II Ace has its settings.
- **Not listed:** 189E, which OpenRGB has for two different mice, and every id of a mouse while its firmware is being replaced (such as 1A93).

**Linux:** these mice have a rule, by their cable and by a receiver of their own. The interface numbers no reports (G and L send them without a number, S and `rog-mouse-battery` saw it on Linux), so it has only one input report, the answers. The mouse also says there by itself
which of its **buttons** is pressed (`12 01`) and that its profile changed. Device Center does not take those for answers and keeps none; another program with access could see them, as it can the mouse itself. The SpeedNova 8K receiver has a rule, too: it comes with
mice only.

**The Omni receiver has no rule.** Its interface 2 has three collections, all the maker's own (S, `CLAUDE.md` 321, `docs/more-devices.md` 259), and one of them is the keyboard's, report 2. That no key comes there is what S and R saw, and not proven; R says that such a keyboard sends events of
its own (`70`). A rule would give every program that interface, so the helper program asks it ("Linux: the helper program" above; its entry is in `crates/dc-mouse-helper/src/makers.rs`): reports 1 and 3 only, nothing is sent to the keyboard, and every report with another
number is overwritten and dropped, unread but for its number. The interface must have nothing but the maker's own pages. After a change the helper reads nothing, so each change is followed by a rest of 0.3 seconds and then read back.

**Windows and macOS:** the app opens the interface itself, and the system hands over every report of it. One whose number is not 1 or 3 is overwritten and dropped before anything looks at it (`crates/dc-transport/src/input/unread.rs`); nothing there writes a log.

### What is offered

"yes": others changed it on a real one of this model. "yes\*": two separate sources agree for this model, and nobody is known to have tried it; the app and `dcx` say so. `r`: its own receiver. `o`: its number behind the Omni receiver.

| Mouse | Ids | Battery | DPI stages | Stage colours | Rate | Debounce | Straight lines | Sleep | Lift-off | Lights | Profile in use |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ROG Keris II Origin | 1C0C, 1C0E o | percent | 100 to 42000 by 50 | yes | yes | no | yes | yes | no | yes | yes |
| ROG Harpe II Ace | 1C69 | percent | 100 to 42000 by 50 | yes | yes | no | yes | yes | no | yes | no |
| ROG Harpe Ace Aim Lab Edition | 1A92, 1A94 r, 1A94 o | percent | 100 to 36000 by 50 | yes | yes | yes\* | yes | yes\* | no | yes | yes |
| ROG Harpe Ace Mini | 1B63, 1B65 o | percent | 100 to 42000 by 50 | yes | yes | no | yes | yes | no | no | yes |
| ROG Keris II Ace | 1B16, 1B18 o, 1B1A o | percent | no | no | yes | no | no | yes | no | yes | no |
| ROG Gladius III Wireless AimPoint | 1A70, 1A72 r, 1A72 o | percent | 100 to 36000 by 50 | yes | yes | yes | yes | no | no | yes | yes |
| ROG Keris Wireless AimPoint | 1A66, 1A68 r, 1A68 o, 1A6A o | percent | 100 to 36000 by 50\* | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Chakram X | 1A18, 1A1A r | percent | 100 to 36000 by 50 | no | yes\* | yes\* | yes\* | no | no | yes | yes |
| ROG Strix Impact III Wireless | 1AD7 o | percent from 5 [1] | 100 to 36000 by 50\* | no | yes\* | no | yes\* | no | no | no | yes\* |
| ROG Strix Impact III | 1A88 | none | 100 to 12000 by 50\* | no | yes\* | no | yes\* | no | no | yes\* | yes\* |
| ROG Spatha X | 1977, 1979 r | percent | 100 to 19000 by 50\* | no | yes\* | no | yes\* | no | no | yes\* | yes\* |
| TUF Gaming Mini Wireless Hatsune Miku Edition | 1C56, 1C57 r | percent from 5 [1] | 100 to 12000 by 50\* | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| ROG Gladius III | 197B | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Gladius III Wireless | 197D, 197F r | percent | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Keris Wireless | 195E, 1960 r | quarters | 100 to 16000 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Keris | 195C | none | 100 to 16000 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Chakram | 18E3, 18E5 r | quarters | 100 to 16000 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| ROG Chakram Core | 1958 | none | 100 to 16000 by 100\* | no | yes\* | no | yes\* | no | no | yes\* | no |
| ROG Gladius II Core | 18DD | none | 200 to 6200 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Gladius II Origin | 1877 | none | 100 to 12000 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| ROG Gladius II Origin PNK LTD | 18CD | none | 100 to 12000 by 100\* | no | yes\* | yes\* | yes\* | no | no | no | yes\* |
| ROG Gladius II | 1845 | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Gladius II Wireless | 18A0 r | quarters | 100 to 16000 by 100\* | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| ROG Pugio | 1846 | none | 100 to 7200 by 50\* | no | no | no | no | no | no | yes\* | yes\* |
| ROG Pugio II | 1906, 1908 r | quarters | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Strix Impact | 1847 | none | 100 to 5000 by 50\* | no | yes\* | yes\* | no | no | no | yes\* | no |
| ROG Strix Impact II | 18E1 | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Strix Impact II Electro Punk | 1956 | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Strix Impact II Wireless | 1947, 1949 r | quarters | no | no | yes\* | yes\* | yes\* | no | no | yes\* | yes\* |
| ROG Strix Carry | 18B4 r | quarters | no | no | yes\* | yes\* | yes\* | no | no | no | no |
| TUF Gaming M3 | 1910 | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| TUF Gaming M3 Gen II | 1A9B | none | no | no | yes\* | yes\* | yes\* | no | no | yes\* | no |
| TUF Gaming M4 Air | 1A03 | none | no | no | yes\* | no | yes\* | no | no | no | yes\* |
| ROG Keris II Origin (KJP) | 1D4C, 1D4E o | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| ROG Keris Wireless EVA Edition | 1A57, 1A59 r | quarters | no | no | no | no | no | no | no | no | no |
| ROG Harpe Ace Extreme | 1B67, 1B68 o, 1B69 o | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| ROG Gladius III Wireless AimPoint EVA-02 Edition | 1B0A, 1B0C r | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| TUF Gaming M4 Wireless | 19F4 r | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| TX Gaming Mouse | 1A8D r | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| TX Gaming Mouse Mini | 1AF3, 1AF5 r | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| SmartO Mouse MD200 | 1A24 r | percent from 5 [1] | no | no | no | no | no | no | no | no | no |
| ProArt Mouse MD301 | 1CD3 r, 1CD5 | percent | no | no | no | no | no | no | no | no | no |
| ROG SpeedNova 8K receiver | 1AD0 r | percent | no | no | no | no | no | no | no | no | no |

1. Only G says that this mouse counts in percent, and its older sisters count quarters. So 1 to 4 is shown as "not known".

"Quarters": the mouse knows only four steps, and the app shows 25, 50, 75 or 100 %.

Where a cell says "no", one of these is the reason:

- **The sources disagree.** DPI: L counts it in steps of 50 and G in steps of 100, or the other way round, on the Gladius III, Gladius II, Pugio II, Strix Impact II (also Electro Punk and Wireless), TUF M3 and TUF M4 Air. The stage in use is read in
  two places on the Strix Carry, and counted from 0 or 1 on the TUF M3 Gen II, so their DPI stages are left out. The rate and straight lines of the Pugio are written in different fields. How many profiles there are, or where the one in use is, differs on the
  Gladius II Origin, Chakram, Chakram Core, TUF Mini, TUF M3 Gen II and Strix Carry. A trial would prove nothing: they disagree on how the value is read, too.
- **One source.** Sleep: only G has it for most models. The stage in use, except on the first four and the Chakram X: `dcx` and the app say that it is chosen with the button on the mouse (a Keris Wireless refused that command, `dum1pr0/keris-ctl` `11497ce3`). The number of stages, except on the Keris II Origin and Harpe II Ace. Every
  setting of the last ten.
- **Lights.** Of the Harpe Ace Mini and Strix Impact III Wireless, whose one light has the number 0, 1 or 3 by source. A Harpe II Ace did not keep it as 1, and did as 0. Of the Gladius II Origin PNK LTD, whose light has two colours. Rainbow, comet and battery colour are shown as "other" and never sent.
- **Angle tuning, acceleration, motion sync, zone mode:** there is no row for them yet, or one source. Motion sync of the Harpe II Ace has only G.

What a change holds beside the setting goes back as it was read: the colour of a stage, the low battery warning, the kind of battery and the light when it is full with the sleep time, the direction and speed of a light. A changed setting is read back first, and only then stored
(`50 03`). That command stores everything the mouse has at that moment, also what another program changed and did not store.

**Lift-off is closed on every model**, though R and S changed it on real mice. Its command (`51 35`) is the one that calibrates: ASUS Gear Link's function for it is called `setCalibration` (R, "Where GearLink is safer"), the height goes with the surface and its three
calibration values, and one byte, the type, separates a new height from the start of a calibration. Calibration is never sent, so this is not either, and the question for it (`12 06`), which nothing else needs, is not asked.

### Buttons

Added 2027-01-01 (owner's yes for the button commands of these brands). The code is in `asus/buttons.rs`. `12 05 00` answers two bytes for each of eight buttons, in the
order left, right, wheel click, back, forward, DPI, wheel up, wheel down: what it does and its kind (0 a key, 1 a mouse action). `51 21 00 00 <button> 01 <code> <kind>` sets one, where
`<button>` is the code it had when new (`f0 f1 f2 e4 e5 e6 e8 e9`). Then the buttons are read again, and only when the mouse says the new one is it stored (`50 03`). The left and the
right button are read and never written: the guard takes no other source than `f2 e4 e5 e6 e8 e9`.

| Source | Read and write |
| --- | --- |
| G-Helper `ddece35f`, `AsusMouse.cs` (`ReadAndLogButtonBindings`, `GetSetButtonBindingPacket`, `ButtonSlots`) | both |
| libratbag `f77322f9`, `src/asus.c`, `data/devices/asus-*` (with ratbag-python, by the same author: **one** source) | both |
| ASUS Gear Link, as `rigstats` `0cc3106d`, lines 1881-1895, reads it, and what its author did on a Harpe Ace on 2026-10-18 | both, official and a real device |
| ASUS Gear Link, captured by [OpenMouse](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/asus-harpe-ace-mini.md) on a Harpe Ace Mini | write, official and a real device |
| `squire-gear` `b1062ce2`, `protocol.json` 235: a Keris II Origin answered `12 05` with these eight | read, a real device |

**Offered, by cable, own receiver and Omni receiver:** ROG Keris II Origin (1C0C), Harpe Ace Aim Lab Edition (1A92), Harpe Ace Mini (1B63), Gladius III Wireless AimPoint (1A70),
Keris Wireless AimPoint (1A66), Strix Impact III Wireless (1AD7), Strix Impact III (1A88), Gladius III (197B), Gladius III Wireless (197D), Keris Wireless (195E), Keris (195C),
Gladius II Core (18DD), Gladius II Origin PNK LTD (18CD), Strix Impact II (18E1), Strix Impact II Electro Punk (1956), Strix Impact II Wireless (1947), TUF Gaming M4 Air (1A03).
Only the Harpe Ace Aim Lab Edition and the Harpe Ace Mini are known to have had a button changed; on the others the app and `dcx` say that nobody is known to have.

**What a button can get:** the left, right and wheel click, back, forward, scroll up and down, the next DPI stage, and one key without Ctrl or Shift (the numbers that G-Helper and
libratbag share: letters, digits, Enter, Escape, Backspace, Tab, Space, minus and the keys beside them, F1 to F12, Home, Page up, Delete, Page down, the arrows, number pad 1 to 9).
**Closed:**

- **Off:** G-Helper sends `00 00`, libratbag and Gear Link's capture `FF 01`. Two ordinary sources disagree, so it is offered only on the Harpe Ace Aim Lab Edition (`00 00`, done on a real
  one) and the Harpe Ace Mini (`FF 01`, Gear Link).
- **Media keys:** only G-Helper has their numbers for other mice than the Mini, and the reading of Gear Link for the Harpe Ace counts them differently.
- **Double click, sniper, rapid fire, keys with modifiers:** one source, or a second command (`51 22`, not sent).
- A button that does something else is shown, and left as it is.

**Mice without buttons here, and why:** where the sources have other places (Gladius II, which has one more; Pugio and Pugio II, whose order differs), write-only buttons (Chakram X,
Spatha X), one source only (Keris II Ace, Harpe II Ace and Extreme Edition 20, Harpe Ace Extreme, EVA Editions, M4 Wireless, TX, MD200, MD301, KJP), or no known profile number
(Gladius II Origin, Gladius II Wireless, Chakram, Chakram Core, Strix Carry, Strix Impact, TUF M3, TUF M3 Gen II, TUF Mini Miku), so that a copy could not be told from that of another profile.
Whether a Harpe Ace Mini answers `12 05` is not certain: Gear Link never asks it. A mouse that does not answer as above shows no buttons and gets none changed.

**Corrected 2027-01-02:**
- A Keris Wireless AimPoint (1A66) and a TUF M4 Air (1A03) are offered the first six places: left, right, wheel click, back, forward, DPI. [libratbag's files](https://github.com/libratbag/libratbag/tree/f77322f9/data/devices) list 7 and 6 buttons for them; which the seventh of the Keris is, nothing says.
- libratbag lists 5 buttons for the Harpe Ace Aim Lab Edition (1A92). The official reading says more: [RIGStats](https://github.com/dvalfrid/rigstats/blob/0cc3106d5a1cd444bad81a3bc97079f1e0797a4f/docs/control-architecture.md), "Button bindings", reads ASUS Gear Link, whose eight are left, right, wheel click, back, forward, DPI, wheel up and wheel down, and its author changed them on one. All eight stay.
- A change that is read back and not answered when it is stored (`50 03`) is said to work now and perhaps not to stay. Through the Omni receiver on Linux the helper program passes no answer to a change, so there it is always said.
- Wheel down is never turned off. A reply to `12 05` that ends in `00 00` was only partly filled: it is an error, and no copy is made of it.

### Never sent

Factory reset (`50 04`), height and surface (`51 35`, calibration), surface reset (`51 36`), pairing, forgetting and restarting of the receiver (`A2`, `B0`), the serial number (`12 12`, by which libratbag tells the mice behind the receiver apart), rapid fire (`51 22`), and every other number. **No question is
tried out:** R tells how a ROG keyboard was asked `12 01` to `12 3F` one after another and stayed broken, also after a reset and new firmware.

### Not known

Whether the usage 0001 is right on the older models (O and G only say the page), how often a change can be stored, and whether a rate above 1000 Hz works with the booster on a Harpe Ace Aim Lab Edition: it is offered from two sources and was seen on a Keris II Ace.

## Rapoo

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of Rapoo. The code is in `crates/dc-protocol/src/input/rapoo/`: ids and what each mouse has in `models.rs`,
the commands and the never-sent list with two links beside each in `mod.rs`, what may follow a command in `report.rs`; how an answer is fetched is in `input/fetched.rs`.

### Sources

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| H | [hschraep/open-ahub 5b87d097](https://github.com/hschraep/open-ahub/blob/5b87d0975706feaccf63984abdac507d9b177ded/device-models.json): the list of mice in Rapoo's web driver (hub.rapoo.com, `index-Cb1PF5vF.js`) with ids, sensor and driver class; its author has a VT3 | GPL-3.0 | official, and a real device |
| C | [nico2525nn/rapoo-control cc597229](https://github.com/nico2525nn/rapoo-control/blob/cc5972290042f0457ec0ddeaa588a6bf9368acb4/docs/PROTOCOL.md): `RapooDevice.dll` of A HUB 1.0.19, its list of mice and the class of each; its author has a VT9 Pro 4K | MIT | official, and a real device |
| 7 | [matheus-wallace/rapoo-vt7max-linux ab911c24](https://github.com/matheus-wallace/rapoo-vt7max-linux/blob/ab911c2423addb912f9880f14b36a495147e02e1/docs/PROTOCOL.md): `libRapooDevice.dylib` of A HUB 1.0.19 and the web driver, tried on a VT7 MAX | MIT | official, and a real device |
| R | [matheusgomes062/rvt e0454e07](https://github.com/matheusgomes062/rvt/blob/e0454e07ef93cd9252156a12663d8c7f72dd438e/docs/PROTOCOL.md): another VT7 MAX, on Windows, with A HUB recorded | MIT | a real device |
| 2 | [baoru0908/rapoo-vt2-hid-protocol 132cb3c5](https://github.com/baoru0908/rapoo-vt2-hid-protocol/blob/132cb3c52f3c7a8736b59b6717a1c163a19f7753/docs/protocol.md): a VT2 on macOS, with the web driver recorded | Apache-2.0; data CC0, texts CC BY 4.0 | a real device |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/tree/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs): `rapoo-vt2.md`, `rapoo-vt9-pro-testing.md`, `rapoo-mt760.md` and the recordings beside them | AGPL-3.0 | real devices |
| T | [D3m0nZOnFire/mousectl 8a8ddd77](https://github.com/D3m0nZOnFire/mousectl/blob/8a8ddd7721d46405ed17e84849b92054a2eb4191/docs/PROTOCOLS.md): RapooGameDevDriver 1.6.29, tried on a VT3 Pro HSDM by its receiver | MIT | a real device |
| 9 | [sahil-tgs/rapoo-vt9-mac ea0946b9](https://github.com/sahil-tgs/rapoo-vt9-mac/blob/ea0946b97ea08df07957f20f56abd637c132c8a3/teardown/TEARDOWN.md): the first VT9 Pro on nRF52 | none | a real device |
| P | [pedro3z0/rapoo-software-linux e7fce5c7](https://github.com/pedro3z0/rapoo-software-linux/tree/e7fce5c76392592c0bd6437ecfcc782b83d40f2b): the project the brief named. It rests on the web driver and A HUB 1.0.19; its own documents list the form of the answers as still to be confirmed on a device. R took its places from it, so the two count once | MIT | ordinary |

Facts only were taken; no code. The ids and names in H and C agree for every mouse that both have.

### How a mouse is recognised

Vendor 24AE, a listed product id, interface 1 (the MT760: any), on it a collection FF00:000E with the report 6 of 32 bytes, or BA of 31, in and out. Behind a receiver of an nRF54 mouse the mouse then says its own id (`A3`), and what is offered is what that mouse
has; one we do not know is asked for nothing more. The memory must look like that of such a mouse (rate, stages, resolutions within the sensor's, motion sync, height), or nothing is shown and nothing is written.

**An answer does not say which question it belongs to.** So everything is read twice, the second time backwards, and only what is the same twice counts. It is not sent by the mouse either: it is fetched with `GET_REPORT(Input)`.
The mice of the first HSDM and 4K line lose about four questions in ten, and an old answer then still lies there: one counts only after the mouse was busy (M, T). A lost question is asked again; a lost **change** is not, and is then reported as not done.

**A change stays:** the mouse stores each one by itself, about 2 to 3 seconds after it was made (R 3.1, seen on a VT7 MAX), so nothing more has to be sent. If the mouse loses its power before that, the change may be gone.

**Linux:** the interface with the settings also has the keys that the buttons press (R, 2, 9), so there is no rule for it, and the helper program asks the mouse. It fetches one report by its number and never reads what the interface sends. **Windows** makes a
device of every collection, and only FF00:000E is opened. **macOS** hands over the whole interface, so these mice are listed there and not opened. Of the HSDM and 4K mice and the MT760 no source shows whether keys come along; they are treated the same way.

### What is offered

By receiver and by cable. "tried": somebody changed it on a real one and read it back; on every other mouse the app and `dcx` say that nobody is known to have.

| Mice (receiver, cable) | Battery | DPI stages | Rate | Motion sync | Sleep | Lift-off |
| --- | --- | --- | --- | --- | --- | --- |
| **PAW3398:** VT0 (1410, 4610), VT1 (1415, 4615), VT2 (1422, 4622), VT3 (1412, 4612), VT3S (1411, 4611), VT6 (1451, 4651), VT7 (1413, 4613), VT9 (1414, 4614) | percent, charging | 50 to 26000 | 125 to 8000 Hz | yes | 2 to 120 minutes | no |
| **PAW3950:** VT0 Air MAX (14A1, 46A1), VT0 MAX (1420, 4620), VT0 MAX MASTER (144A, 464A), VT1 MAX (1444, 4644), VT1S V2 (146A, 466A), VT2 MAX (1423, 4623), VT2 V2 (1468, 4668), VT2K MAX (14A4, 46A4), VT2S V2 (145D, 465D), VT3 MAX (1417, 4617), VT3 V2 (1462, 4662), VT3S Air MAX (14A2, 46A2), VT3S MAX (1421, 4621), VT3S MAX MASTER (144B, 464B), VT3S V2 (1464, 4664), VT4 V2 (145B, 465B), VT6 MAX (1452, 4652), VT7 MAX (1416, 4616), VT7 V2 (1460, 4660), VT7S V2 (1459, 4659), VT8 V2 (146C, 466C), VT9 MAX (1418, 4618), VT9 V2 (1466, 4666), VT9S V2 (1453, 4653) | percent, charging | 50 to 45000 | 125 to 8000 Hz | yes | 2 to 120 minutes | 0.7 to 1.7 mm |
| **PAW3955:** VT1S MAX V2 (1B0A, 4B0A), VT2 Air MAX V2 (1B12, 4B12), VT2 MAX Gen 3 (1B17, 4B17), VT2 MAX MASTER V2 (1475, 4675), VT2 MAX V2 (1B09, 4B09), VT2S Air MAX V2 (1B13, 4B13), VT2S MAX MASTER V2 (1476, 4676), VT2S MAX V2 (1B04, 4B04), VT3 Air MAX V2 (1B0C, 4B0C), VT3 MAX Gen 3 (1B18, 4B18), VT3 MAX MASTER V2 (146D, 466D), VT3 MAX V2 (1B06, 4B06), VT3 Pro V2 (14A5, 46A5), VT3S Air MAX V2 (1B0D, 4B0D), VT3S MAX MASTER V2 (146E, 466E), VT3S MAX V2 (1B07, 4B07), VT3S Pro V2 (14A6, 46A6), VT4 Air MAX V2 (1B14, 4B14), VT4 MAX MASTER V2 (1477, 4677), VT4 MAX V2 (1B03, 4B03), VT7 Air MAX V2 (1B0E, 4B0E), VT7 MAX Gen 3 (1B19, 4B19), VT7 MAX MASTER V2 (1470, 4670), VT7 MAX V2 (1B05, 4B05), VT7 Pro V2 (14A7, 46A7), VT7S Air MAX V2 (1B0F, 4B0F), VT7S MAX MASTER V2 (1471, 4671), VT7S MAX V2 (1B02, 4B02), VT7S Pro V2 (14A8, 46A8), VT8 Air MAX V2 (1B15, 4B15), VT8 MAX MASTER V2 (1478, 4678), VT8 MAX V2 (1B0B, 4B0B), VT9 Air MAX V2 (1B10, 4B10), VT9 MAX MASTER V2 (1473, 4673), VT9 MAX V2 (1B08, 4B08), VT9 Pro V2 (14A9, 46A9), VT9S Air MAX V2 (1B11, 4B11), VT9S MAX MASTER V2 (1474, 4674), VT9S MAX V2 (1B01, 4B01), VT9S Pro V2 (14AA, 46AA) | percent, charging | 50 to 60000 | 125 to 8000 Hz | yes | 2 to 120 minutes | 0.7 to 1.7 mm |
| **First 4K and HSDM line:** VT9 Air HSDM (1200, 4400), VT9 Pro HSDM (1205, 4405), VT1 Pro HSDM (1214, 4414), VT3 Pro HSDM (1215, 4415), VT3 Pro HSDM (1231, 4431), VT0 Pro 4K (1202, 4402), VT0 Mini 4K (1203, 4403), V20 Pro 4K (1207, 4407), V200 Pro 4K (1210, 4410), VT9 Pro 4K (1211, 4411), VT2 Pro 4K (1212, 4412), V30 Pro 4K (1213, 4413) | percent, charging | 50 to 26000 | 125 to 4000 Hz, by receiver only | yes | 2 to 120 minutes | no |
| **The same with a newer sensor:** VT1 Pro MAX HSDM (1233, 4433), VT1 Air MAX HSDM (1234, 4434), VT3 Pro MAX HSDM (1244, 4444) | percent, charging | 50 to 45000 | 125 to 4000 Hz, by receiver only | yes | 2 to 120 minutes | no |
| VT9 Pro on nRF52 (185A, 418A) | percent, charging | no | no | no | no | no |
| MT760 (1870, 4500) | percent | no | no | no | no | no |

Tried: DPI stages, rate, motion sync and sleep on a VT2 (2, M), VT3 (H), VT7 MAX (7, R), VT9 Pro 4K (C) and, by its receiver, a VT3 Pro HSDM 1231 (T); lift-off on the VT7 MAX.

DPI goes in steps of 50, though the newer sensors know finer ones, and the number of stages stays as it is. A mouse on which one stage has a value between two steps does not take changes of its stages here. By the cable a battery of 1 % is shown as "not known": a VT2 said
that when its receiver was pulled out (2, `docs/battery.md` 5).

**The Realtek mice (cables 44xx) keep profiles and do not tell which is in use** (the one question a source gives, `A7`, is never sent). Their settings are read and changed in the first profile, and the app and `dcx` say so; no stage is shown as the one in use, and none is chosen from here (2027-01-02, owner's release kept as it was).

### What stays closed

- **Straight lines and ripple control:** one byte, and the sources disagree on whether a set bit means on or off (7, M, T and 9: off; H, P and R: on) and which bit is which (C has them the other way round).
- **Debounce:** the same number is 4 ms in 7, R and M, 2 ms in 2 and in C for the revision B of the first line, 16 ms in one reading of M, and again 2 ms in C, in steps of a half, for the first line.
- **Lift-off on the PAW3398:** Rapoo's list counts from 1.0 mm (P, C), a VT2 showed one step less (2). On the first 4K and HSDM line no source settles the scale.
- **Rate by the cable on the first 4K and HSDM line:** T writes the third byte, C the first and the third.
- **Settings of the first VT9 Pro (nRF52):** 9 found resolutions in steps of 50, C reads them as they are.
- **Settings of the MT760:** its memory is laid out differently (M). M changed them on a real one; not built.
- **One source, or no row in the app yet:** angle of the sensor, glass mode, key scan rate, sensor mode for each rate, power of the radio, light at a low battery, profiles, names, macros.

Not listed: the revision B of the first line (such as 1227, 4427) except that VT3 Pro, because C gives them other commands and a VT3 Pro of that revision took the first ones (T); the cafe mice (ESM...), VT2 RT, VT7 SE, VT1 SE, VT2 Ultra, the office mice other than the MT760, keyboards,
and 3040, a receiver that waits for new firmware.

### Buttons

Added 2027-01-01 (owner's yes for the button commands of these brands). `rapoo/buttons.rs`. Four bytes for each button at `4 * number` of a profile: 0 left, 1 wheel click, 2 right, 3 DPI up, 4 DPI down, 5 forward, 6 back, 13 the bottom button. A change writes those four bytes and then every button is read again, twice.

**Which buttons** a mouse has: A HUB 1.0.19's `RapooDevice.dll` and its layout files, as `Catalog.g.cs` of [rapoo-control](https://github.com/nico2525nn/rapoo-control/blob/cc5972290042f0457ec0ddeaa588a6bf9368acb4/uno/RapooControl/Device/Catalog.g.cs) has them (official), 61 mice of the nRF54 line. **What the bytes are:** the same app (`Protocol.cs`) and Rapoo's web driver, as [rapoo-vt7max-linux](https://github.com/matheus-wallace/rapoo-vt7max-linux/blob/ab911c2423addb912f9880f14b36a495147e02e1/docs/PROTOCOL.md) and [rvt](https://github.com/matheusgomes062/rvt/blob/e0454e07ef93cd9252156a12663d8c7f72dd438e/docs/PROTOCOL.md) read it on two VT7 MAX. Only on the VT7 MAX is one known to have been changed; on the others the app and `dcx` say that nobody is known to have.

**A button can get:** a mouse button, a key with modifiers, DPI up, down or next, or nothing. The left and right button are never written.
**Closed on the 15 mice with Realtek's chip (first 4K and HSDM lines, cables 44xx), 2027-01-02:** no source says whether their buttons are kept for each profile. `rapoo-control`'s `PROTOCOL.md` 4.6 has a question for the profile in use (`B7`), and its memory map of these mice gives one fixed place; that other lines store profiles differently it says itself. Without that answer a change could land in a profile that is not in use.

**Closed:** media keys (rapoo-vt7max-linux writes them low byte first, `rvt` and A HUB high byte first), the wheel (two ways to write it), macros (a button that plays one is shown and left), profile names and switching, the 11 newer mice that A HUB 1.0.19 does not list (VT2 Air MAX V2, Gen 3 models and others), the office mice.

### Never sent

`A0` and `A1` (pairing), `A7` (one source says restart, another says it reads a mode), `A8` (firmware), `AD` (factory reset), `AB` (a greeting of one driver, after which more is allowed), every place outside the ones above: the left and right button, the address of the radio, the names of
the profiles (an empty name resets a profile, R 5.3), macros. The feature report `2B` of the HSDM mice cuts the mouse off until the cable is pulled (M); no feature report is asked for at all.

### Not known

- Whether `AA` gives the battery on every nRF54 mouse. It did on a VT7 MAX (7); 2 did not find it in the VT2's desktop program and did not try it. A mouse that refuses it is shown without a battery.
- Whether a change of the rate makes a receiver drop off for a moment, as other makers' do.
- How long a mouse of the first line needs after a change before it can be read again.

## Lamzu and WLmouse

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of either maker. Both makers' newer mice speak the same protocol. The code is in `crates/dc-protocol/src/input/lamzu/`:
ids and what each mouse has in `models.rs`, the commands and the never-sent list with two links beside each in `mod.rs`, what may follow a command in `report.rs`. The first Lamzu mice speak another protocol: the next section.

### Sources

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| L | [DenzoNL/lamzuctl d16e85ae](https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/PROTOCOL.md): Lamzu's web app Aurora 1.0.40, its list of mice and receivers (`device_db.rs`) and its commands; its author changed a Maya X on Windows | MIT | official, and a real device |
| W | [Creationsss/wl-mouse 946cc06f](https://github.com/Creationsss/wl-mouse/blob/946cc06f43859a39ad2c3a40cf3b065638c9c52c/data/env-models.json): the list of mice in WL MOUSE HUB 1.0.47, as it is | AGPL-3.0 | official |
| H | [ARTJ1/WLMouseHub 3166992d](https://github.com/ARTJ1/WLMouseHub/blob/3166992d317bf0ae7f432a57719c0dbd2de15c24/docs/PROTOCOL.md): the commands of that app, tried on a HUAN | none | official, and a real device |
| A | [ak4duy/lamzu-hub-linux f0755ac6](https://github.com/ak4duy/lamzu-hub-linux/tree/f0755ac6): on Linux a Thorn V2 of the 54H20, revision 2 (mouse id 0040, `model.rs` 4), behind its 8000 Hz receiver, every setting written and read back; by its cable it was only read | MIT | a real device |
| B | [man1akmn/BeastHub b366ffbe](https://github.com/man1akmn/BeastHub/tree/b366ffbe): a Beast Max behind its receiver | MIT | a real device |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/lamzu-inca-testing.md): an Inca 8K behind its receiver, with its answers | AGPL-3.0 | a real device |

Facts only were taken; no code.

### How a mouse is recognised

Vendor 373E, 37B0 or 36A7, a listed product id, interface 2 with the collection FFFF:0000 and its one feature report of 64 bytes without a number, and nothing else on that interface. The answer must repeat the target, the class and the command of the question and say that it is
ready; an older answer that still lies there is left. A receiver that comes with several mice says the ids of the one it has, and one that we do not know shows its battery and no settings. Its receiver answers for itself while the mouse sleeps, so nothing counts but what the mouse says.

The interface sends no keys. So the app opens it itself on **Linux** (with the rule file), **Windows** and **macOS**. Bootloader ids are not listed.

### What is offered

40 mice by their cable and 41 receivers. On all of them battery and charging, the profile in use (1 to 3), DPI stages in steps of 50 and the stage in use, lift-off at 0.7, 1 and 2 mm (1 and 2 mm on the Beast Mini and Beast X), straight lines, motion sync, ripple control,
polling rate, sleep and debounce. A change is of the profile in use.

| Mice | Highest DPI |
| --- | --- |
| **Lamzu:** Maya X, Maya X V2, Tachi, Tachi Lite, Inca, Maya, Paro, Thorn, Thorn V2, Atlantis OG Champion, Atlantis Mini, and those on the nRF54H20: Maya M, Maya, Maya X, Atlantis Mini, DM198, DM198 OP | 30000 |
| **Lamzu:** Thorn V2 (54H20, two revisions), Orcus, and those of the LM20 line: Maya X, Maya M, Maya, Orcus V2, LX11, Inca V2, Mini | 50000 |
| **WLmouse:** HUAN, Beast Miao, Strider, Ying, Sword X, Beast Mini Pro, Beast Max, Beast X Pro, Beast G | 30000 |
| **WLmouse:** HUAN M, Beast X V2 | 50000 |
| **WLmouse:** Beast Mini, Beast X | 26000 |

Rate: 125 to 1000 Hz by the cable of most; from 500 to 8000 Hz on the Lamzu receivers of 8000 Hz and the cables of the nRF54H20 and LM20 lines; from 125 to 8000 Hz on the receivers of WLmouse and the cables of the HUAN, HUAN M, Beast G and Beast X V2.

Tried by others: everything on a Thorn V2 (54H20, revision 2) (A) and a HUAN (H); profile, DPI, rate and sleep on a Maya X (L); DPI and rate on a Beast Max (B). On every other mouse the app and `dcx` say that nobody is known to have.

**Corrected 2027-01-02:** until then the app took the older Thorn V2 (37B0:0021) for the mouse of source A, and showed its settings as tried. No source says that anybody changed anything on an 0021; it now says that nobody is known to have. The 8000 Hz receiver 0032 comes with both revisions of the 54H20 one, so it is asked which mouse it has.

### What stays closed

- **A resolution for each direction:** the maker's app writes the stages again after it. A mouse that has it on takes no change of its stages here.
- **No row in the app, or nobody tried it:** angle of the sensor, glass mode, frame rate, high-speed mode, light of the receiver, light, distance.
- **Macros:** not built. A button that plays one is shown and left as it is.

### Buttons

Added 2027-01-01 (owner's yes for the button commands of these brands). `lamzu/buttons.rs`. Class 3, command 0, for the profile in use: `[profile, button, 0, kind, length, bytes]`; the question sends kind `FF` and length 10. Buttons: 1 left, 2 right,
3 wheel click, 4 back, 5 forward; on the Thorn V2 of the 54H20, revision 2, also 20, the DPI button. Both makers' web apps say this: [Lamzu's](https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/PROTOCOL.md) (12.1 to 12.4, `sm.SetButton`, official)
and [WLmouse's](https://github.com/ARTJ1/WLMouseHub/blob/3166992d317bf0ae7f432a57719c0dbd2de15c24/docs/PROTOCOL.md) (official). What each rests on: for **Lamzu** the reading of its app alone, which names the button ids once for all the mice it serves (12.3, its list `Q2`) and says nothing model by model; for **WLmouse** its data file [env-models.json](https://github.com/Creationsss/wl-mouse/blob/946cc06f43859a39ad2c3a40cf3b065638c9c52c/data/env-models.json) too, which gives each of its 13 mice the same five (`KeyBindingSeq`). That file has no Lamzu mouse in it. Both are official readings, so both makers' mice meet H2. The DPI button is there only on that revision (id 0040), where
[lamzu-hub-linux](https://github.com/ak4duy/lamzu-hub-linux/tree/f0755ac6) changed it on a real one; on the other models it has no second source that a person can press it, so it is not shown.

**A button can get:** a mouse button, a key with Ctrl, Shift, Alt or the logo key, a media key, DPI up, down or next, or nothing. The left and the right button are read and never written; the guard takes no other number than 3, 4, 5 and 20.
**Closed:** macros, rapid fire (type 2, shown as it is), polling, lift-off and performance cycling. On that revision the app says nothing is untried; on every other mouse that nobody is known to have tried.

### Never sent

Factory reset (the same command starts a firmware update), the reset of a profile, the ids of the receiver, the serial number, macros, and every command that writes or erases the firmware. `lamzu/mod.rs`, `NEVER_SENT`.

### Not known

- Whether the receivers of 1000 Hz of the Lamzu Maya X, Tachi, Inca, Maya, Paro, Thorn and Atlantis Mini behave as those of 8000 Hz, which were the ones seen.
- After another profile is chosen, a Maya X is away for up to a second or so (L): the app waits, and says that it is not certain when that is not enough.

## First Lamzu mice, and Pulsar

The Atlantis generation of Lamzu and the first wireless mice of Pulsar have ids under the shared vendor 3554 and speak the first protocol of ATK ("Compx"), so their code is in `crates/dc-protocol/src/input/atk/`, with what is their own in `series.rs`. Added 2026-12-28; **nothing here was tried by us**.

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/lamzu-atlantis-testing.md): `lamzu-atlantis-testing.md` (an Atlantis Mini by its cable beside Lamzu's own program, an OG V2 by both), `lamzu-maya-testing.md`, `lamzu-thorn-testing.md`, `pulsar-x2h-mini-testing.md`, and `captures/lamzu-maya` | AGPL-3.0 | official (what the maker's program showed; its `Config.ini`), and real devices |
| L | [DenzoNL/lamzuctl d16e85ae](https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/PROTOCOL.md), section 14: the same protocol in Lamzu's web app | MIT | official |
| C | [LeadSun/lamzu-cfg 51c08791](https://github.com/LeadSun/lamzu-cfg/blob/51c087919f731d55ef593b8006030b8aecc97676/src/atlantis.rs): an Atlantis Mini Pro and a Thorn on Linux | Apache-2.0 or MIT | a real device |
| P | [packerlschupfer/pulsar-mouse-linux 7c7198d4](https://github.com/packerlschupfer/pulsar-mouse-linux/blob/7c7198d4b419eddbb7fef17ce00a9910d9a4998a/src/pulsar_mouse/drivers/nordic.py): `Cfg.ini` of Pulsar Fusion 1.3.3, recordings of that program, and owners' reports | MIT | official, and real devices |
| G | [Royza/Pulsar-X2A-Gnome-Ext 43530a78](https://github.com/Royza/Pulsar-X2A-Gnome-Ext/tree/43530a78bbc97c572977a5e21b74474d1cd9253a): an X2A Custom by its cable and its 1K receiver, on Linux | MIT | a real device |

**Ids:** Lamzu F50F (cable), F50D (1K receiver, only in the maker's table and in one battery program), F510 (4K receiver). Pulsar F507 (cable), F508 (1K receiver), F509 (4K receiver).

**Which mouse it is,** it says in the answer to the question that opens every conversation of the maker's own program (`01`): Lamzu 11 and Atlantis OG V2, Atlantis Mini, Thorn, Maya, Paro or Atlantis Nordic-R'lyeh; Pulsar 6 and one of 21 models (Xlite, Xlite Mini, X2, X2 Mini, both Bruce Lee,
Xlite V3, V3 Mini, V3 Large and V3 Custom, X2A, X2A Mini, X2V2, X2V2 Mini, X2H, X2H Mini, X2 Custom). One that refuses that question has the name of its series. One that says another maker's number has its battery and no settings.

| | Lamzu | Pulsar |
| --- | --- | --- |
| Battery, charging | percent, as the mouse says it | the same |
| DPI stages | 1 to 8, 100 to 26000 in steps of 50 | the resolutions; how many there are and which one is used only with the button on the mouse, because it keeps another number and does not act on it (M) |
| Polling rate | 125 to 1000 Hz, with the 4K receiver to 4000 Hz | the same |
| Lift-off | 1 and 2 mm | 1 and 2 mm |
| Debounce | 0 to 15 ms | 0 to 15 ms |
| Straight lines, motion sync, ripple control | yes | yes |
| Sleep | 10 s to 10 minutes, in place AD | 10 s to 10 minutes, in place B7: in AD stands 6 whatever Fusion shows (P) |

By the cable the memory can still hold the 2000 or 4000 Hz of the receiver, and the mouse runs at 1000 Hz: that is shown, as in the maker's program (M).

Tried by others: on a Lamzu Atlantis Mini all of it, on an OG V2 DPI, rate and lift-off, on a Thorn the rate, on a Maya all but sleep, straight lines and ripple control (M); on a Pulsar X2H Mini all but sleep (M). The X2A Custom of G does not say which of the 21 it is, so it is not counted.

**Linux:** the interface with the settings also has system and media keys, and which others nobody says for every one, so there is no rule for it and the helper program asks. **Windows** opens only the collection FF02:0002. **macOS:** listed, not opened.

**Weak points:** the 4K receiver of a Thorn left the USB bus for a second after each change of the rate, that of a Maya did not (M): then the app says that the change is not certain, though the mouse may have taken it, and shows the right value at the next look. **Closed:** macros, colours,
light, performance mode.

**Choosing the profile** (2027-01-01). Four profiles, read with `0E` and set with `0F` (0 to 3). Atlantis: Lamzu's web app (`lamzuctl` `d16e85ae`, section 14) and an Atlantis Mini switched and back (OpenMouse, `lamzu-atlantis-testing.md`, "Onboard profiles"). Pulsar: Fusion 1.3.3 and what it writes (`pulsar-mouse-linux`, `nordic.py`). Nobody is known to have switched it on a Pulsar of these. The Redragon M933-ULT has only the question.

**Buttons** (2027-01-01, owner's yes for the button commands of these brands). The same four bytes at `60` as the mice of ATK, and the keys of a button at `100`; `atk/buttons.rs`.

| | Buttons | Sources |
| --- | --- | --- |
| Atlantis generation of Lamzu | left, right, wheel, back, forward, the DPI button on the bottom | Lamzu's web app, the kinds "from Ka enum", 96 and 256: [lamzuctl 88559734](https://github.com/DenzoNL/lamzuctl/blob/88559734f3a59c9a44b6708cdd4e79cd6695d382/PROTOCOL.md) (later kept only as its section 14); [lamzu-cfg](https://github.com/LeadSun/lamzu-cfg/blob/51c087919f731d55ef593b8006030b8aecc97676/src/atlantis.rs), on an Atlantis Mini Pro |
| Pulsar | left, right, wheel, back, forward | Pulsar's Fusion 1.3.3, `Cfg.ini` (KM 10: `rcKey1-5`), with what Fusion and Pulsar's web app write, as [pulsar-mouse-linux](https://github.com/packerlschupfer/pulsar-mouse-linux/blob/7c7198d4b419eddbb7fef17ce00a9910d9a4998a/src/pulsar_mouse/drivers/nordic.py) reads them; buttons and key combinations written on a real Xlite V3 |

The left and the right button are never changed. A Pulsar button gets no wheel or sideways scroll (its program has no such kind). The second pair on the right side of the X2A and X2 Custom models (KM 14) is not shown: which slot is which rests on one user's reading. Tried by
somebody only on the Pulsar Xlite V3; on the others the app and `dcx` say that nobody is known to have.
**Closed: the Redragon M933-ULT.** Only [m933-configurator](https://github.com/ladishash/m933-configurator/blob/a9fa26b2d005b8135462f0a9328921f15d9eb572/configurator/M933.cs) says what is on its buttons (set in Redragon's app and read back); OpenMouse's reading of the same mouse does not touch them. One ordinary source: looked at again 2027-01-02. Its comparison of memory after changes in Redragon's app is not a reading of that app which names the place in it, and "Try it" is built for single settings, not for a map of buttons. **Newer Pulsar mice** (vendor 3710) are not listed yet: `docs/brands.md`. The X2 CrazyLight (receiver 3710:5406, cable 3414), looked at 2027-01-02: [pulsar-mouse-linux](https://github.com/packerlschupfer/pulsar-mouse-linux/blob/7c7198d4b419eddbb7fef17ce00a9910d9a4998a/docs/protocol-x2-crazylight.md) (captures of Pulsar Fusion, tried on one) and [OpenMouse](https://github.com/OpenMouse-Project/mouse-protocol/tree/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/drivers/pulsar) (checked against Pulsar's web configurator) agree that it speaks the first protocol of ATK with resolutions in steps of 10. **What is missing:** neither names the usage page and usage of the collection that takes report 8, and a device is opened only where both match. The report descriptor of a real one (266 bytes on interface 1) would give them.

## Ninjutso

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of Ninjutso. The code is in `crates/dc-protocol/src/input/ninjutso/`.

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| R | [Turducken1984/ninjutso-rs 3865bc40](https://github.com/Turducken1984/ninjutso-rs/blob/3865bc40f4ac0689d755853b1dcd099b682d9ea0/README.md): a TEN on Linux behind its receiver, settings written and read back. Its numbers come from M | GPL-3.0 | a real device |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/ninjutso/index.ts): the commands of the maker's web app NinjaForce, without the file they are from | AGPL-3.0 | ordinary |
| C | [Nuitfanee/ClickSync 3a945428](https://github.com/Nuitfanee/ClickSync/blob/3a945428b25bf6b2db0e8750f819666caff9cda5/src/protocols/protocol_api_ninjutso.js): a Sora V3 | GPL-2.0 | ordinary |
| D | [DrStopor/ninjutso-battery-tray 4c11f581](https://github.com/DrStopor/ninjutso-battery-tray/blob/4c11f581af327afba6bc88c46fdbcfd512a773a7/docs/hid-protocol.md): NinjaForce 1.0.8 (`index-VPYasxOu.js`, `getPrf`, `getRepRate`, `getStage`, `getDpi`), and the answers of a TEN | MIT | official for reading, and a real device |
| S | [luxiaosaki-alt/SoraV3Battery dd67cfdc](https://github.com/luxiaosaki-alt/SoraV3Battery/blob/dd67cfdc1b68ec40343765e44093b8fb445d20fd/protocol.py): the battery of a Sora V3, and what a receiver says while its mouse sleeps | none | a real device |

**Recognised by** vendor 093A (that of the sensor's maker, which others use, too), product E020 (TEN), EA01 (TEN AIR), E010 (Sora V3), or the receivers EB01 and EB02; interface 2 with the collection FF01:0001 and the feature report 6 of 15 bytes; and an answer that repeats the
command. A receiver first says whether it reaches its mouse, and then which one it is.

| | TEN | TEN AIR | Sora V3 |
| --- | --- | --- | --- |
| Battery, charging | yes | yes | yes |
| DPI stages: the resolutions, and which is used | 100 to 30000 in steps of 50 (R) | shown (M) | 100 to 26000 in steps of 1: up to there C and M agree |
| Rate | 1000, 2000, 4000, 8000 Hz (R) | shown (M) | the same as the TEN (C, M) |
| Lift-off | low, medium, high (R) | shown (M) | no: the middle number is "medium" in M and "low" in C |
| Motion sync | yes (R) | shown (M) | no: only M has it, and says that some do not answer |
| Sleep | shown (M) | shown (M) | 1 to 15 minutes (C, M) |

R has its numbers from M, and M does not name the file of the maker's app, so the two are **one** source. What counts for the TEN is that R's author changed DPI, rate, lift-off and motion sync on a real one and read them back; the sleep time is not among them. C is about the Sora V3 and has its numbers from elsewhere,
so there C and M are two sources; nobody is known to have changed anything on one, and the app and `dcx` say so. The TEN AIR (EA01) is only in the lists of M and R. "Shown": the value is read and cannot be changed. Which setting rests on what is in `ninjutso/models.rs`, and a test fails without it. The number of stages stays as it is.

An answer does not say which stage it is of, so another question comes between two stages. **Linux:** no source lists every collection of the interface, so there is no rule for it and the helper program asks. **Windows** opens only FF01:0001. **macOS:** listed, not opened.

**Never sent:** buttons, another profile, factory reset (`14`), pairing (`1A`), the number of stages.

**Buttons stay closed** (2027-01-01). Only [ClickSync](https://github.com/Nuitfanee/ClickSync/blob/3a945428b25bf6b2db0e8750f819666caff9cda5/src/protocols/protocol_api_ninjutso.js) has a button map, for a Sora V3, and it is an ordinary source with nobody's real change. OpenMouse, ninjutso-rs and the battery projects have none for the TEN or the Sora V3. Looked at again 2027-01-02: one ordinary source allows no more than "Try it", which is built for single settings, not for a map of buttons. **Closed:** angle, system mode, click settings, light of the receiver: no row in the app.

**Not listed, and what is missing:** the **Sora V2** (1915:AE11 to AE16, receivers AE1C, AE8C and AE8A): four projects read its battery with feature report 5 on usage page FFA0, and none says the usage or the interface; one report of "Check my device" would settle it. The **Sora V1** (248A:5B2E, 5B2F):
one source ([M](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/ninjutso-sora-v1-testing.md)); its battery can be read, its settings can not.

## Glorious

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of Glorious. Two protocols: `crates/dc-protocol/src/input/glorious/` for the newest mice, and the battery of the older ones in `crates/dc-protocol/src/input/lamzu/`, because
they answer that question in the same way as the mice of Lamzu.

| | Source | Licence | Kind |
| --- | --- | --- | --- |
| V | [Virel0/glorious-linux 821955be](https://github.com/Virel0/glorious-linux/blob/821955bec7d73ec390348aae7fd3c82057083594/src/v3.rs): Glorious CORE 2.1.23 (`ModelV3DeviceHandler`), tried on a Model D 3 and a Model O 3 | GPL-3.0 | official, and real devices |
| O | [andrewandneil/glorious-model-o3-tools 518282c7](https://github.com/andrewandneil/glorious-model-o3-tools/blob/518282c761e181ecde4e7ff4af2370fd84896c41/o3.py): recordings of Glorious CORE with a Model O 3, tried on Linux, macOS and Windows | MIT | a real device |
| B | [AwesomeTy18/GloriousBatteryMonitor e508d73f](https://github.com/AwesomeTy18/GloriousBatteryMonitor/tree/e508d73f4e2ff870a65eddc2b76746f1a5c35c95/Mice): the ids of the older ones and their battery | MIT | ordinary |
| K | [Ryu-CZ/hid-glorious-battery b13c2a2f](https://github.com/Ryu-CZ/hid-glorious-battery/blob/b13c2a2f555e621c13694d6ddf799e173aa3cbd6/README.md): the battery of a Model O Wireless by both ways | GPL-2.0 | a real device |
| M | [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/drivers/vendors.ts): the same ids from Glorious CORE, and the answers of a [Series One Pro](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/glorious-series-one-pro.md) and a Model O 2 Pro 4K/8K | AGPL-3.0 | official for the ids, and real devices |

**Model O 3 Wireless** (3794:A312) and **Model D 3 Wireless** (3794:A322) by cable, and their receiver (3794:A300): interface 0, collection FF00:0001, feature report 3 of 63 bytes. Behind the receiver the mouse says its name. Keys come through interface 1 (V, its rule file), so the app opens interface 0
itself on Linux (with the rule file), Windows and macOS.

| | How |
| --- | --- |
| Battery, charging | percent. A Model O 3 has two; the one that is built in is shown, as in Glorious CORE (V), and the other one when that has no state |
| DPI stages | the resolutions of those that are on, 100 to 26000 in steps of 50. Which one is used changes only with the button on the mouse: what can be sent is the one it begins with, and that cannot be read back (O) |
| Rate | 125 to 1000 Hz by the cable, to 8000 Hz through the receiver: two settings, and the one of the link in use is shown |
| Lift-off | 0.7 and 1 mm. V has 2 mm, too, O has not |
| Motion sync | yes |
| Sleep | never to 60 minutes |

Others changed all of these on both (V, O). **Closed:** debounce (two times, one for the main buttons and one for the others: no row in the app), light. **Never sent:** firmware, serial number, the stage it begins with.

**Buttons** (2027-01-01, owner's yes for the button commands of these brands), `glorious/buttons.rs`: command `BB 18` for one button, `98` to read it: its number (0 left, 1 right, 2 wheel click, 7 forward, 8 back, 19 DPI; 21, the dock's, is not shown) and five bytes. O's
`o3.py` (`BUTTONS`, `ACTIONS`, made from recordings of Glorious CORE with a Model O 3) and V's reading of CORE 2.1.23 (`MouseFunctionToHIDMap`). Offered: a mouse button, scroll up and down, a key with modifiers, a media key, DPI up and down, nothing. The left and the
right button are read and never written. A button can also turn modifiers only, which is shown. **Closed:** DPI shift, macros, the function numbered `8 2`, which one reading calls lighting and the other profile. Nobody is known to have changed a button on a Model D 3; on the O 3 its author did.

**Battery only**, by cable and receiver, 258A with interface 2 and the collection FFFF:0000 alone: Model O Wireless (2011, 2022), O- Wireless (2013, 2024), D Wireless (2012, 2023), D- Wireless (2014, 2025), O Pro Wireless (2015, 2027), O 2 Pro (2019, 2033), D 2 Pro (201A, 2034), O 2 Pro 4K/8K (201B, 2035), D 2 Pro
4K/8K (201C, 2036), Series One Pro (2018, 2031), Series Two Pro (201D, 2039). Their settings can be written and not read, so nothing is changed on them. One project has the ids of the Model O and D the other way round; B, M and K do not.

**Not listed, and what is missing:** the **Model O 2 Wireless** (093A:822D, 822A) and **Model I 2 Wireless** (093A:821D, 821A) can not be asked: their settings are only written, and their battery comes by itself through the interface that has the keys. The **Model I** (22D4:1503): one source, and one write in thirty empties the
settings until it is sent again. The wired **Model O and D** (258A:0036, 0033) have one block of 520 bytes and no battery; not built.

## Redragon

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**. One mouse is offered, the **M933-ULT**: 3554:FB36 by its cable, 3554:FB35 behind its receiver. It speaks the first protocol of ATK, so its code is in `crates/dc-protocol/src/input/atk/series.rs`.

| Source | Licence | Kind |
| --- | --- | --- |
| [ladishash/m933-configurator a9fa26b2](https://github.com/ladishash/m933-configurator/blob/a9fa26b2d005b8135462f0a9328921f15d9eb572/configurator/M933.cs): the places in the memory, found by changing one setting at a time in Redragon's app and comparing the memory of a real one (`configurator/dumps`) | MIT | ordinary, with a real device |
| [OpenMouse mouse-protocol ef29e64d](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/redragon-m933-ult.md): another one, by both ways; each setting written, read back and put back | AGPL-3.0 | ordinary, with a real device |

Both agree on every place and value used here. Behind its receiver the mouse says 23 and 47 (`01`), and any other mouse there has no settings; by its cable it refuses that question, and its id is its own.
Offered, all tried by others: battery and charging, the resolutions of its stages (100 to 45000: steps of 10 up to 10000, then 100, then 200), rate (125 to 1000 Hz by cable, to 8000 Hz by receiver), lift-off (1 and 2 mm), debounce, sleep, straight lines, motion sync, ripple control.
The number of stages and the stage in use stay as they are: the sources have another highest number. The percentage is the mouse's own, which moves in big steps; Redragon's app works out another one from the voltage. Linux, Windows and macOS as with the first Lamzu mice above.

**Not listed, and what is missing**

| Mice | What is known | Why not |
| --- | --- | --- |
| Wired M612 (04D9:FC61), M724 (FC7A), M808 (FC5F), M901 (FC5E), M908 (FC4D) | [OpenMouse](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/redragon-m724-testing.md) read RDCfg and changed DPI, rate and light on each; [dokutan/mouse_m908](https://github.com/dokutan/mouse_m908) has them, too | good enough sources for settings; not built. They have no battery. A session that is opened and not closed hangs the interface until the mouse is plugged in again, so it needs care |
| M690 PRO (258A:002E, 002F) | one source, three mice | the id of the receiver is also that of other makers |
| M719 PRO, M913, M991 (25A7) | one source each; the battery is a level from 1 to 10 | no percentage; the id is shared by many makers |

## AULA

Mice only. Added 2026-12-28 from published sources; **nothing here was tried by us**, and we did not open or download anything of AULA. The battery is read, and by the cable the buttons (below); no other setting. The code is in `crates/dc-protocol/src/input/aula/`.

| Source | Licence | Kind |
| --- | --- | --- |
| [shDavlatbek/aulaar 564ad4e8](https://github.com/shDavlatbek/aulaar/blob/564ad4e8ac18fd79427c65a040eae4e947f39c29/docs/PROTOCOL.md): AULA HUB (hub.aulacn.com), the module `vision` of its Evision SDK. It is written for a V9 Ultra+; the document does not say which commands were seen on one | GPL-2.0 | official |

| Mice | Ids | Read |
| --- | --- | --- |
| V9+, V9 Pro+, V9 Ultra+, V9 Max+ | 320F:22B7 by cable | battery in percent; whether it charges is not known |
| V9, V9 Pro, V9 Ultra, V9 Max | 320F:22B8 by cable | the same |
| X9, X9 Pro, X9 Ultra, X9 Max | 320F:22B6 by cable | the same |
| all of them | receivers 320F:22A0 and 22BA | the same |

Several mice share an id and only a longer conversation says which one it is, so the app names the series. An answer counts only when it repeats the command: a relative of the V9 (WALLHACK, in OpenMouse) does, and of the V9 itself no source shows an answer. If it does not, the app shows no battery.
The interface also sends keys, so on **Linux** the helper program asks, **Windows** opens only the maker's collection, and on **macOS** they are listed and not opened.

**Settings, by cable and receiver.** See "Settings" below. **Never sent:** macros, factory reset, pairing.

**Buttons, by the cable** (2027-01-01, owner's yes for the button commands of these brands), `aula/buttons.rs`. Source: the same reading of AULA HUB (`docs/PROTOCOL.md`, "Commands" and "Button matrix"). Command `07` reads the table of when the mouse was new, `08` that of now, and `09` writes it, between `01` and `02`. Eleven slots of three bytes; which slot is which button shows in the table of when it was new. A change writes the table as it was read with one slot changed, then reads it again. By the cable the table goes in one report, and the guard refuses one that has not exactly one left and one right click. Over a receiver it would go in two pieces, so nothing is read or written there. **Nobody is known to have changed a button on one**, and the app says so. Offered: a mouse button, a key with modifiers, a media key, DPI up, down and next. **Closed:** off (no source says how), macros, rapid fire.

**Settings** (opened by the owner on 2027-01-02, "Open all six", relayed by the coordinator), `aula/settings.rs`. One official source: the reading of AULA HUB above (`docs/PROTOCOL.md`, "Block transfer", "Commands" and "Config block"). **Nobody is known to have tried it on any of these mice.** One block of 128 bytes holds all settings: `05` reads it and `06` writes it whole, between `01` and `02`, by the cable in 3 pieces and through a receiver in 6. There is no checksum and no version.

| Offered | Bytes | Values |
| --- | --- | --- |
| DPI stages and the one in use | 12, and 9 bytes for each from 14 | 100 to 42000 in steps of 50 (the source gives this one range for all models, none for each); as many stages as are switched on |
| Report rate | 11 by cable, 10 through a receiver | 125 to 8000; up to 1000 through the older receiver 22BA, for which no source says more |
| Lift-off distance | 13 | 1 or 2 mm |
| Sleep | 68, 69 | 180, 240, 300, 600, 900, 1200 s |
| Debounce | 70 | 1, 2, 4, 6, 8, 10 ms |
| Motion sync, angle snapping | 71, 72 | off, on |

**Reading.** `03` is read as a block, between `01` and `02`: 10 bytes, of which byte 7 is the model, and 22, of which 20 and 21 are the firmware (`aulaar`, `device.py` `config_id`, `mouse_firmware`). The other commands were read again in the same way: `05`/`06` pieces, `1A`, `AA`, `07`/`08`/`09` are as the source builds them. Every answer to a block must repeat the command, the length and the place. The document says only that the length comes back; that the command and the place do is how `aulaar`'s test mouse (`tests/fake_device.py`) answers, so a mouse that did not repeat the place would not be read at all. An answer that is the question byte for byte is taken, as `aulaar` takes it: it is what a piece of zeros, the model 0 and an absent mouse behind a receiver say.

**Limits.** Only mice whose byte 7 of `03` is one of the source's twelve models. The block is read twice just before a change; only the bytes of the one setting differ in what is written, and every other byte goes back as read. A block of another length or with a value outside the source's range is never written; the guard checks each piece, too. Before the first write the whole block is on disk. After a write all 128 bytes are read and compared: done only if all of them are as planned. **Put back** writes the kept block, and only while the mouse holds a block that was planned here (the stage in use is not compared: the button on the mouse changes it); what is merely read back never counts as written, and where the mouse changed other bytes too there is no put back. A kept block that the mouse does not hold is moved aside under a dated name before another is kept; a file that cannot be read stops changes. After a cut-off write nothing is changed until it is put back or the person keeps what the mouse holds, and it is named at the next start. The copy holds the model and the firmware, and is not used for another. A change is refused exactly when a notice that stops changes is shown; "keep it as it is" needs no answer from the mouse. Files moved aside are `kept-settings/<id>.before-<time>-<number>.json` in the app's data folder; none is ever deleted (each is about 2 KB). The app never reads them: only a person can use one. **Limit:** two mice of one model and firmware behind one receiver cannot be told apart. One that holds exactly what the other held before or after a write takes that write's cut-off notice away; the old block stays on disk. Not set by scenes or game profiles. Before the first change the page and `dcx` say that nobody is known to have tried it and that each change writes the whole block. These models have one profile (byte 0 is 0; another value closes the block).

**Closed:** the lights (bytes 1 to 8 and 76 to 78) and the sensor's rotation (74): the source has them, they are not built.

**Not listed:** the **SC380 Pro** (receiver 258A:0138): [OpenMouse](https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/aula-sc380-pro.md) read AULA's program and a real one, which is enough for its battery, DPI and
rate. But its settings come together with keys and its reports have 520 bytes, and the helper program for Linux carries 65: first that has to grow. SC590 Pro (B6A4:4000, 4001: one source), SC680 (it sends its battery unasked, together with keys), SC800, SC830 (one source each, settings only written), Kunlun X5 (one source).

## VIA (QMK keyboards)

Keys in every layer (versions 9 to 13), and from version 11 the RGB matrix or the backlight, are read and changed; the rest is only read.
Research, with every source and commit: `docs/research/input/via.md`. **Q** qmk/qmk_firmware 8994cbeb,
**Y** bskaplou/vitaly e851da22, **B** Sora-bluesky/kbd-signal 09a3e26f, **V** vial-kb/vial-gui aef8222a. Nothing here
was tried on a keyboard by us, and no capture exists: the test data is synthetic.

### How sure the commands are

**Changes** have two sources that were written apart, one of them with a real keyboard: "Sources for changes" in the
research file. They are `05` (a key), `07 03` and `09 03` (RGB matrix), `07 01` and `09 01` (backlight), with `04`, `12`,
`08 03` and `08 01` to read them back. `FE 00` to `FE 02` ask a Vial keyboard for its rows and columns. Every change is read back, because the answer repeats it also when nothing
happened. The light is set, read, and only then kept, once.

**Layer keys, tap and hold, and keys for the next key only** (`52 80` layer, `52 A0` modifiers, since 2027-01-01; from version 11 on, and Vial) go out with the same `05`; only their codes are new: the maker's own source (Keychron/qmk_firmware 57e682ca, `quantum/keycodes.h` L41-L60, L106). One that would leave no way back is refused before
anything is sent, by the map that was just read. On keyboards of other makers we don't know the options of the firmware: with two held layers at once the worst is a layer that stays on until the key is pressed again or the cable is pulled. Codes and the rule: `docs/research/input/via.md`, "Codes of keys". The app says that nobody is known to have tried them.

**Keys in versions 10 and 11.** The VIA app has one way to set a key for every version from 8 on, and Remap, which was written apart from it, the
same bytes. Nobody was seen to do it on such a keyboard. Only for the Keychron K3 Pro (3434:0230) a source names the model and the read-back; on
every other keyboard the page says that nobody has tried it.

**Opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree:** the light below (`07 02`, `08 02`, `09 02`, version 11 and later; Remap, rumcake, and a
real one in mymakercorner/nazg), the LED matrix (`07 05`, `08 05`, `09 05`, version 12 and later; rumcake and QMK, **no real keyboard on record**),
and the light up to version 10 (`07 80` to `83`, then `09`; vial-gui, vitaly, and real ones in Sora-bluesky/kbd-signal and
diude1/Matrix-Vial-Light). Set, read back, and only then kept, once. The last two are marked "not tried": nobody wrote that `09` there survived
unplugging, and it keeps every light at once. With rumcake, effect 0 may not switch the light off; the read-back shows it. Knobs (`15`) have
one source, macros are left out. **On a Vial keyboard** its knobs, layout options and tapping times can be changed since 2026-12-26 (owner; `docs/try-it.md`).

**Questions.** Each command is defined by **Q** (the light up to version 10: by **V**) and was answered by a real keyboard, as **Y** or
**B** show. But **Y** and **B** were written from that definition. So these are two sources, one of them real, and not two
*independent* ones. That is weaker than the other families here. It is used only for the questions in this table.

| Command | What | Seen on a real keyboard |
|---|---|---|
| 01 | protocol version | B: Keychron K8 Pro (9), Q1 HE 8K (13); Y: K6 Pro (12) |
| 11 | layer count | Y: K6 Pro |
| 02 02 | layout options | Y: Corne v4, with Vial firmware |
| 08 03 01 to 04 | RGB matrix: brightness, effect, speed, colour; version 11 and up | B: Q1 HE 8K |
| 08 80 to 83 | the same of the one light it has; up to version 10 | B: K8 Pro |

### How a keyboard is recognised

Any USB id can speak VIA, so there is no table of ids. A family can also be recognised by a report descriptor:
`dc_protocol::input::recognise` gives one entry (`via::MODEL`) that stands for all of them, and the USB ids and the name
come from the keyboard found (`Interface::ids`, `Interface::name`).

1. The USB id is not in a table above. A listed device is only what its table says.
2. One interface has the collection FF60:61 and nothing else, with one output report of 32 bytes and no number.
3. It is not one that is known to speak something else (below).
4. The answer to command 01 is right: a version from 9 to 13, and zeros after it.

Until step 4 nothing else is sent, because other firmware uses the same collection and may use any number for
something else. A keyboard that answers wrongly or not at all is asked again only when it is plugged in again, when the
user refreshes, or after a day. It is then a keyboard that can't be controlled yet.

### Keyboards that only look like it

They have the same collection and most of them the same reports, and commands of their own. Not even the version is asked: an ATK keyboard answers it with 9, as one with VIA does. They are listed in `via/lookalikes.rs`, each with its source, and are shown as keyboards that can't be controlled yet. An id in the
list of the VIA project (`via/boards.txt`, `via/keychron.txt`) is never one of them. Found 2026-12-28; none was tried by us.

| Ids | What | What VIA's numbers are there | Source |
| --- | --- | --- | --- |
| all of `373B` | ATK, EDGE, RS, Velota, MADLIONS | `07` and `08` another block of the light, `09` not known, `02 96` and `03 96` the settings | [keyboard-protocol `dc94eed9`](https://github.com/OpenMouse-Project/keyboard-protocol/blob/dc94eed9a0aec7e7164c88b5aec1739f69bbdaf7/docs/atk-support.md), AGPL-3.0: 108 ids, one real MAD68 HE (`105C`) read |
| `3794:B010`, `B011` | Glorious GMMK Eternal | none; reports of 63 bytes with the number 9, so it was never recognised | the same, `docs/glorious-support.md`, a reading of Glorious CORE |
| `372E:103E`, `106C` | AULA HERO 68 XS, cable and receiver | none; the number 9, too | the same, `docs/aula-support.md`, a real one |
| `0C45:FDFD`, `FEFE`, `FEF9` | receivers of the AJAZZ AK820 Pro and AK980, ATTACK SHARK X66, EWEADN X87, GANSS GS3075T, WEIKAV NUT75 | `07` the sleep time, `09` macros, `12` writes the keys of the Fn layer | the same, `src/ajazz/index.ts`; [HaloBattery `ee15d11b`](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md), GPL-3.0, real ones |
| `05AC:024F` | receivers of the AULA F108 Pro and GANSS GS3104T-PRO, under a number of Apple's | the same family | HaloBattery, real ones |

**Not in the list:** four "ATK x QK Hex80" boards of `373B` have QMK firmware and may speak VIA. No source gives their ids, so they are left alone with the rest. The receiver `36B0:3002` carries keyboards that speak VIA (URX Core75) and some that do not (PMO); it does not say which, so it is
asked for the version, as before. A Red Square receiver (`342D:E411`) has reports with the number 7 and is not recognised.

### What is not shown as a value

- Firmware may send a question back unchanged. So a layer count of 0 is "not reported", and there is a light only if
  one of its four values is not 0. A keyboard whose four values are all 0 shows no light.
- Layout options of 0 are shown as 0: the firmware marks a command it does not know with FF.
- The number of an effect means something else in each firmware. Only 0 (off) and, from version 11, 1 (one colour) have
  a name; the others are `LightEffect::Unknown`, and only the one in use can be chosen, with another colour or speed.
- A keyboard that shows no RGB matrix is asked for its backlight. One that is at 0 and steady looks like a question sent
  back, so it is not shown until it is switched on at the keyboard.
- VIA has no battery reading. Such a keyboard is not in the list of batteries.

### What Keychron keyboards have beside VIA

Polling rate, debounce, the time until they sleep on their battery, and pairs of keys of which one counts, on Keychron and Lemokey keyboards. Added 2026-12-29; **no keyboard was read or changed**, by us or by anyone we know of, and the app and `dcx` say so.

Source, official: the firmware that Keychron published, [Keychron/qmk_firmware 57e682ca](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/keyboards/keychron/common/keychron_raw_hid.c#L171-L232) (GPL-2.0-or-later, branch `2025q3`), and beside it `usb_report_rate.c`,
`debounce/keychron_debounce.c`, `wireless/wireless.c` and `snap_click/snap_click.c`. Facts only. The code is in `crates/dc-protocol/src/input/via/keychron.rs` and `letters.rs`.

**Which keyboards.** That firmware does not build every keyboard with all of them. `crates/dc-protocol/src/input/via/more.txt` has the 301 that are built with one, each with its ids, what it has, and the folder of that firmware that says so (`keyboards/keychron/…`, `keyboards/lemokey/…`); `scripts/keychron-more.py` made it from
the build files. All of it is one branch, `2025q3`; a keyboard that only an older branch has is left out. Only the keyboards of this list are asked, and only for what the list says.

| Setting | Built with | Keyboards |
|---|---|---|
| Polling rate | `common/usb_report_rate.c` | 14: C100 8K, C1, C2 and C3 Pro 8K, V1, V3 and V6 8K |
| Debounce | `common/debounce/` | 258: most wired Q and V, the Max and 8K models, K8 Pro, and newer ones such as J5, K1 version 6 and R3 |
| Sleep | `common/wireless/` | 196: the Max models, the magnetic ones (HE), the K8 Pro, and newer ones such as J5, K1 version 6 and R3 |
| Pairs of keys, "Snap Click" | `common/snap_click/` | 266: every one of the 301 but the magnetic ones, which have pairs of their own. They need the keys, and those we know of 86 |

125 of the first 293 are among the 304 Keychron and Lemokey ids whose keys we know (`via/boards.txt`, `via/keychron.txt`); the other 168 are not in the list of the VIA project. **Left out:** the other 179 of the 304. That branch does not say that they have these commands: K2 to K10 Pro but the K8 Pro, Q1 of the first
version, and many magnetic ones that only Keychron Launcher has.

After its answer for the version of VIA, the keyboard is asked which of these it has, and what it does not name is not asked for. Older firmware does not know the question and shows none of them.

| Bytes | What | Read back by |
|---|---|---|
| `A7 01` | the version of these commands (2 is spoken), and a bit for each thing it has: 2 debounce, 3 pairs, 4 sleep, 5 rate | |
| `A7 0D` | the rate: 0 is 8000 Hz, 6 is 125 Hz, and a bit for each one there is | |
| `A7 0E` rate | sets it | `A7 0D` |
| `A7 05` | the debounce: whose kinds (0 only), the kind, the time in ms | |
| `A7 06` kind, time | sets it; the kind goes back as it was read. 0 to 50 ms are offered. Where the kind is "none" the time is only shown | `A7 05` |
| `A7 0B` | seconds until the light goes out, seconds until it sleeps | |
| `A7 0C` both | sets them; the first goes back as it was read. From 60 seconds, as the firmware takes no less | `A7 0B` |
| `A7 07` | how many pairs it has room for (20) | |
| `A7 08` from, count | these pairs, 9 at most: the kind (0 none, 1 regular, 2 the last one, 3 the first key, 4 the second, 5 neither) and the codes of the two keys | |
| `A7 09` from, 1, kind, key, key | sets one pair. New ones are of the kinds 2 to 5; another one only goes back. "Take it off" writes the empty pair | `A7 08` |
| `A7 0A` | stores all pairs. Sent only after `A7 08` has said that every pair is what it should be, once for a change. The keyboard does not say later whether it stored them, and the page says so | |

The keyboard stores each change at once. **Never sent:** the factory reset (`A7 11`), the information for the firmware update (`A7 02`), the switch at the back (`A7 10`). **Not built:** N-key rollover (`A7 12`, `13`): the firmware refuses the change; see `docs/vendor-parity.md`; the language (`A7 03`, `04`): no row in the app yet.

### The colour of each key of Keychron and Lemokey

Added 2026-12-29. **No keyboard was read or changed**, by us or by anyone we know of, and the app and `dcx` say so. Source, official: the firmware that Keychron published, [Keychron/qmk_firmware 57e682ca](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/keyboards/keychron/common/rgb/keychron_rgb.c#L132-L410)
(GPL-2.0-or-later): `common/rgb/keychron_rgb.c` L132-L209, L283-L291, L331-L410, and `per_key_rgb.c` L28-L40. Facts only. The code is in `crates/dc-protocol/src/input/via/colours.rs` and `key_colours.rs`.

**Which keyboards.** The ones in `crates/dc-protocol/src/input/via/colours.txt` (made by `scripts/keychron-colours.py`) whose keys we know, too. Each line has the ids, the number of lights in the build files (112 at most) and the folder that says so. On all of them the effect that shows the
colours has the number 23.

| Bytes | What | Read back by |
|---|---|---|
| `A8 01` | the version of these commands; only 1.0 is spoken | |
| `A8 05` | how many lights it has | |
| `A8 06` row, `FF FF FF` | which light each key of this row has | |
| `A8 09` from, count | so many colours, 9 at most: hue, saturation, brightness | |
| `A8 0A` from, count, colours | sets them, in its working memory only. The brightness is not used by the firmware and goes back as it was read | `A8 09` |
| `A8 02` | stores everything about its lights | |
| `07 03 02`, 23 | the effect, only with "Show them" and "Put the old effect back"; then `09 03` once, which stores it | `08 03 02` |

- **Its lasting memory:** the firmware writes to it only with `A8 02`, not with each message. So one press of "Save" is one write: `A8 02` is sent once, after `A8 09` has said that every light is what it should be, and not at all when one differs. Whether it was stored cannot be read; the
  keyboard only answers that it took the command. Choosing a colour in the app sends nothing.
- **The firmware does not check the end of the list when colours are set:** beyond the last light it would write over something else. So nothing is changed unless `A8 05` says exactly the number of the build files (never 0, never more), and a message cannot be made beyond that
  number. The guard refuses everything beyond 112. A keyboard that says another number is only told as "another number of lights".
- **The way back:** every light and the effect are on the disk (`key-colours.json`) before the first change, and stay there. "Put the original back" and `dcx input colours <device> back` use them. "Show them" is read back, and the old effect stays in the copy.
- **Not asked:** the bit of `A7 01` that says that a keyboard has these commands. The list and `A8 01` decide it.
- **Never sent:** which lights belong to which zone and what the zones do (`A8 0D`, `0F`), and the lamps (`A8 04`). **Not built:** the kinds of the effect (`A8 07`, `08`), and zones.

### Zones of Keychron and Lemokey

**Read only for now.** `A8 0D` and `A8 0F`, which set them, are on the never-sent list until the owner says yes (2027-01-02): the list shown to the owner did not name zones. No row of them is in the app, and `dcx` refuses. What follows is what was built and comes back with that yes.

Added 2027-01-01 from the maker's firmware, `Keychron/qmk_firmware` 57e682ca, `keyboards/keychron/common/rgb/keychron_rgb.c` L212-L280, `mixed_rgb.c` and `keychron_rgb_type.h`; **no keyboard was read or changed**. `A8 0B` says how many zones and how many effects in the list of each (2 and 5; else nothing of this is shown), `0C`/`0D` the zone of every light, `0E`/`0F` the effects of a zone (effect, hue, saturation, speed, time in ms); effect 24 shows them, `A8 02` keeps them. The guard takes no other zone, nothing beyond the last light, no place beyond the fifth and no effect from 24 on in a list. A copy of zones and lists is on the disk with the colours before the first change. Effect numbers are those of the 21 animations that all 171 listed keyboards have.

### Magnetic keys of Keychron and Lemokey

Command `A9` on the same interface, of the keyboards in `crates/dc-protocol/src/input/via/keychron.txt` (175 pairs of USB ids; made by `scripts/keychron-boards.py`), only when the
version it answers is 4. Version 5 is covered below. No keyboard was read. Two official sources, which agree bit for bit:

- **The firmware the maker published:** [Keychron/qmk_firmware 57e682ca](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/keyboards/keychron/common/analog_matrix/analog_matrix.c#L862-L978),
  branch `2025q3`, with `profile.c`, `analog_matrix_type.h` and `action_socd.c` beside it: the K2, K4, K6, K8, K10, Q0 to Q6, Q12 HE and the Lemokey L1, P1, P2, P3 HE.
- **Keychron Launcher, the maker's web app:** [OpenMouse-Project/keyboard-protocol 518e27c7](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/keychron-support.md),
  a reading of `main.d60cabdb24f8f1c7.js` and of `static/device/*/json/v3.json`. Its author did not try it on a keyboard either.

| Bytes | What | Read back by |
|---|---|---|
| `A9 01` | version; 4 selects this format | |
| `A9 10` | profile in use, how many, length of one, how many keys by depth and pairs | |
| `A9 12` profile, from (2), count | up to 26 bytes of the profile | |
| `A9 14` profile, mode, depth, down, up, all, 3 bytes per row | how one key reacts, in tenths of a millimetre | `A9 12` |
| `A9 15` profile, 0 or 3, row, column | whether a press stays | `A9 12` |
| `A9 15` profile, 1, row, column, place, four depths, four key codes, four times two actions | what a key does by depth (DKS), in one of 20 places (`profile.c` L221-L257, `okmc_config_t` in `analog_matrix_type.h` L95-L118; Launcher in the same order: `src/keychron/index.ts` L313-L332). Actions: 0 nothing, 1 let go, 2 press, 6 tap (`action_okmc.c` L21-L27); 7, press again, is only shown | `A9 12` |
| `A9 16` profile, two keys, place, kind | a pair, by which of the two counts while both are held: 2 the deeper one, 3 the last one pressed, 4 the first key, 5 the second, 6 none (`action_socd.h` L17-L26). When one is let go the other one counts (`action_socd.c`). Kind 1, the deeper one until both are all the way down and then both, is only shown | `A9 12` |
| `A9 1F` profile | stores the profile; asked only when every byte read back is what it should be | its answer |

- **The size is proven.** The length of a profile must be that of the rows and columns in the list, and the key map is checked as for every VIA keyboard.
- **By depth.** On the way up a point counts 0.1 mm above the one on the way down, the least there is. The firmware lets everything go once the key is up, and does what is set for "up, first" only when the key was past the second point (`action_okmc.c`
  L149-L218). A job that could leave a key pressed on any way is refused all the same (`dc_core::by_depth`, tested for all 256 combinations against a simulation), at encode too. A key whose points for up are elsewhere, or that presses again, is only shown.
- **What stays as it is.** What all keys have (the global setting) is read and never changed, except to put back a copy that has another one. The game controller, pairs of kind 1, the name of the
  profile, and the other two profiles are left alone. A key that is changed gets numbers of its own, and its original goes back byte for byte.
- **Calibration** is stored in another place (`analog_matrix_eeconfig.h`) and none of these commands touches it.
- **Depths** are 0.2 to 3.8 mm for the keyboards of the published firmware (keychron.com, the pages of the K2 HE and the Q1 HE, 2026-12-27), and for the others what Launcher has for each. Fourteen have no number anywhere: there depths are only shown.
- **Never sent** (`via/never.rs`): `A9 11` and `13` (another profile, its name), `1D` and `1E` (resets), `20` to `23` (stick), `30` (how deep a key is now: it says what is held down), `40` to `42` (calibration), `50` and `51` (kind of switch).

#### Version 5 profile defaults and per-key settings

The cable interface uses the VIA raw HID collection `FF60:0061` with 32-byte
reports. That descriptor and the five IDs already present in `keychron.txt`
route discovery to the magnetic VIA reader. The device reports command version 5.
[MKF raw HID configuration](https://github.com/Keychron/MKF/blob/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/configs/raw_config.h)

The
[Keychron MKF firmware](https://github.com/Keychron/MKF/tree/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/analog_matrix)
and the [Launcher command layout](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/src/keychron/index.ts)
agree on the travel commands and seven-byte key slots. Nobody is known to
have tried this change on a real keyboard outside Launcher.

| Bytes | What |
|---|---|
| `A9 01` | Magnetic command version. The v5 write requires exactly 5. |
| `A9 10` | Active profile, profile count, length in bytes and travel unit at byte 8. For writing the device must report 3 profiles, unit 3 (0.001 mm) and the exact MKF profile length. |
| `A9 12` profile, offset (LE16), length | Reads up to 26 bytes with an echoed profile, offset and length. A v5 change compares the entire profile, including the opaque tail, against the pre-write profile with only the requested fields amended. |
| `A9 14` profile, mode, actuation (LE16), down (LE16), up (LE16), `01` | Sets the profile default, without a key bitmap. The existing mode and rapid-trigger distances are copied exactly, including in the command for restoring the original actuation. |
| `A9 14` profile, mode, actuation (LE16), down (LE16), up (LE16), `00`, bitmap | One switch. Six little-endian 24-bit row masks start at byte 11. The final three bytes are zero. |
| `A9 1F` profile | Requests storage after matching readback. A success reply acknowledges the request. Flash persistence after power loss is unverified. |

The five supported Q1 HE 8K variants are USB `3434:1010`–`3434:1013` and
`3434:1016`. Each PID and its switch curves come from
[the exact MKF model configs](https://github.com/Keychron/MKF/tree/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/keyboard/keymap/q1_he_8k).
The Launcher definitions supply the 0.10 mm minimum. The maximum is the smallest
`full_travel_unit - btm_dead_travel` among the switches for that PID: 3.00 mm
for the original four variants and 3.40 mm for ANSI v2. Existing fields
outside the proven range or a profile default that cannot be represented
exactly in hundredths are shown without write controls.

The profile default applies where a key inherits its actuation from the
profile. Keys with individual overrides retain them. The global branch does
not refresh live key thresholds in this firmware. Reload the profile or
power-cycle the keyboard to apply the saved default. Device Center does not
select profiles.

The [command handler](https://github.com/Keychron/MKF/blob/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/analog_matrix/analog_matrix.c#L1534-L1594)
and [per-key update](https://github.com/Keychron/MKF/blob/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/analog_matrix/profile.c#L404-L443)
give the separate per-key path. The [profile layout](https://github.com/Keychron/MKF/blob/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/analog_matrix/analog_matrix_type.h#L88-L148)
has 97 seven-byte slots including the default, 20 advanced actions, 20 pair records and a 32-byte tail. The total is 1,191 bytes.
Each variant's switch mask excludes holes and the encoder at position 14. Paired keys and advanced modes stay untouched.
A zero in each of the four travel fields means that field follows the profile. Backups keep those zeros even when an explicit override would give the same depth.
Older backups retain the original profile default and acquire per-key originals from a complete reading.

Send one `A9 14` per changed switch, with exactly one bit set. Recheck the profile after reading the VIA map,
check the active profile before writing, and require a matching reply for each setter. Read the whole profile again and compare
all bytes before storing. A failed save needs fresh verification. Avoid switching profiles or running Launcher during the change.
Version 5 second jobs, calibration, live travel and profile selection remain unavailable.

- **Not known:** how long storing takes (300 ms are waited, then up to 1 s for the answer), and whether the receiver passes `A9` on: only the cable is used.

### Magnetic keys of Wooting

Vendor 31E3, the collection FF55:0001, by cable. Two projects, each with captures of a real 60HE+:

- [eng1n88r/wooting 7d4c6ad0](https://github.com/eng1n88r/wooting/blob/7d4c6ad09d78ffd783261ba93ac75233fbeece5d/docs/protocol.md), `docs/protocol.md` and `docs/captures/README.md`: firmware 2.14.1 and 2.14.2, what Wootility 5.4.2 sends.
- [OpenMouse-Project/keyboard-protocol 518e27c7](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/wooting-support.md), `docs/wooting-support.md` and `src/wooting/index.ts`:
  firmware 2.13.0, and a reading of Wootility 5.4.2, the maker's app. Its author changed the depth and rapid trigger of single keys, read them back, and put them back.

| Product ids | Model | |
|---|---|---|
| 1320 to 1322 | 60HE+ | depth and rapid trigger were changed on a real one |
| 1230 to 1232, 1310 to 1312, 1340 to 1342 | Two HE (ARM), 60HE (ARM), 60HE v2 | nobody is known to have tried |
| 1400 to 1402, 1410 to 1412 | 80HE, 80HE+ | nobody is known to have tried |
| 1500 to 1502, 1510 to 1512 | UwU, UwU RGB | nobody is known to have tried |

A question is the feature report `01 D1 DA command profile 0 0 0`; the answer an input report. A change is an output report `n D1 DA kind flags length message`, without an answer. The messages are protocol buffers.

| Bytes | What | Read back by |
|---|---|---|
| `01`, `0B` | firmware (2.10 or later is spoken, no other first number), profile in use | |
| `27`, `30` | what all keys have, what the keys type; only read | |
| output `15`, flags profile × 2 + 1 | the depths of single keys | `31` |
| output `1D`, the same flags | rapid trigger of groups of keys | `3D` |
| output `18`, flags 0, then `35` | the jobs of single keys, first staged and then stored, including pairs, keys that stay on and eligible By depth jobs | `34` |
| `26` | the keyboard takes the profile from its memory, once everything read back is right | its answer |

**The jobs of single keys** (`18`, `34`). The numbers are those of Wootility 5.4.2 (`docs/wooting-support.md` L102-L112 and L358-L376 of the second project); the messages of "Rappy Snappy" and "Toggle Key" were captured too (`docs/captures/README.md` L118-L130 of the first).

| Job | Message | Here |
|---|---|---|
| SOCD, field 5 | the other key, which one counts, 0 | 1 "Neither", 2 "Primary Priority" (the key that has the job), 3 "Secondary Priority", 4 "Last Input Priority". 0 "Both", and any with "both on bottom out", are only shown |
| Rappy Snappy, field 4 | the other key, 0 | the one that is further down. The 0 is as captured; it is also the number of "Both", so the app says that it is not known what happens when both are all the way down. Any other number is only shown |
| Toggle Key, field 3 | the code of a key | the key that has the job holds itself. One that holds another key is only shown |
| DKS, field 1 | four codes, 255 for none; four bytes, one for each point | "Hold" 0, "Down" 1, "Up" 2, "Single" 3, two bits for each key (second project, `docs/wooting-support.md` L355-L376, `src/wooting/index.ts` L2872-L2932). The one captured (`docs/captures/README.md` L124) reads the same: W down at the start and up in the end, the Shift down when it is fully pressed. A third field would set a second depth in an unknown unit. Those jobs stay locked. The two-field form is limited to the wired 60HE+ as described below |

The first project reads the third field of a SOCD message as the way ("1 = last input wins"). The names in the maker's app say otherwise, and an owner's pair with "Last Input Priority" had 4 in the second field and 0 in the third, so that reading is not used.
No source says what a key does when the other one is let go; the app does not say it either.

- **Mod-tap** (field 2, since 2027-01-01). `{2: {1: tap code, 2: hold code}, 8: key, 9: 0}`: captured from Wootility 5.4.2 on a 60HE+ (`docs/captures/README.md` L103-L105 of the first project, five entries) and the same two numbers in the message descriptors of the app
  (`AKC_ModTapItem` in the second). The hold code is the key's own code; a mod-tap that holds another code is only shown. A third field (a time) and a fourth (how it decides) have no known unit: we send neither, so the keyboard's own time counts, and one that has them is only shown. Nobody is known to have tried it through Device Center on any model.

- **By depth (DKS).** The owner approved the wired 60HE+ only, on 2026-12-29. The three USB ids `1320`–`1322` represent its gamepad modes. The firmware must be 2.13.0, 2.14.1 or 2.14.2, the versions documented by the two projects above.
  [Wootility’s W and left Shift example](https://github.com/eng1n88r/wooting/blob/7d4c6ad09d78ffd783261ba93ac75233fbeece5d/docs/captures/README.md#L120-L130)
  agrees with the [action encoding and ten-entry limit](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/wooting-support.md#L358-L390).
  Require a round trip through the known encoding and a release after both shallow and full presses. Keep to one complete report. Device Center has not been tested on a physical 60HE+.
- **Saving and undoing.** Save a copy before changing a key. Compare the full list with what was shown and check the active profile again before output `18` and save `35`. Read `34` reports stored jobs, so compare all bytes after saving and again after reload `26`. Check the profile once more.
  On the 60HE+, a change to the list or a restore needs the original list or the last confirmed list for this device, layout and profile. This also applies to a pair saved by an older version. An interrupted save can leave a different job active in RAM. Keep the interrupted state until a reload and fresh reads confirm the result. Never infer success from a save reply.

- **What stays as it is.** Each list is read whole, changed for the keys that were chosen, and written once. What is in it of other keys stays byte for byte. A list with a field that is not known is neither shown nor changed. What all
  keys have, what they do, the lights, the game controller and the other profiles are never written.
- **Depths** are 0.1 to 4.0 mm, `0x4000` + millimetres / 4 × 16383.
- **What is typed.** While Wootility is open it asks all the time how deep each key is (`49`, `4A`), and on Linux, macOS and Windows each program that has the interface open can get the answers. So:
  - the keyboard is opened only for one conversation about its keys that somebody asked for: not to list it, and not to see whether it is there or may be opened;
  - the first report with one of the four numbers of live values (`14`, `2C`, `49`, `4A`) ends the conversation. Only its first four bytes are compared. The rest is not looked at, kept, counted or logged; the interface is closed, and the
    memory it was in is overwritten (what the system itself holds of it is out of reach);
  - before a change the app listens once more for such a report, and after each change again. One that comes after a change makes it "not confirmed"; the old value is on disk;
  - these commands are on the never-sent list.
  Tests: `input/wooting/tests.rs` (at every read there is), `input_devices/tests_wooting.rs` (logs, state, the report of "Check my device").
- **Linux.** No rule comes with Device Center, because each program of the user could then see what is typed. The page shows one to copy, and this price in its first sentence. Wooting publishes a rule file of its own for Wootility
  ([help article 147](https://help.wooting.io/article/147-configuring-device-access-for-wootility-under-linux-udev-rules), known from a search result of 2026-12-27, not read whole): who installed that has given the same access already.
- **Not known:** whether a pair works on the keyboard as Wootility says (it was only read and written), what firmware before 2.13 answers, and whether a list of depths or of rapid trigger that needs more than the report of 32 bytes is taken (from about five keys on): no
  source sent one. What was not taken is told, because it is read back.
- **Not here:** the One, the Two and the first 60HE. Their older firmware has another usage page and other reports.

**Lights** (since 2027-01-01; both projects, `docs/protocol.md` L93-L115 and `docs/wooting-support.md` L290-L346): `32` the core of the light and `23`, `24` the colours of the rows (16 bit), written with outputs `16`, `0E`, `0F` and stored with `08`. Changed here: the colour of single keys and the brightness. The core and both pages go out as they were read, with the change, before `08`, which saves all of the profile's lights; so what another program chose and had not stored is replaced, or, where reads give the memory in use, stored. Both are said before saving. The effect is not changed: the sources differ on what "Static" is. Nobody is known to have tried it through Device Center. Which light belongs to which key (the place in the matrix) was seen on a 60HE+ only; the app and `dcx` say so on other models. The UwU without RGB (`1500`-`1502`) has no coloured lights (`hasRGB: false`) and is offered none. With Tachyon mode on, a brightness above 179 is refused (`eng1n88r/wooting` `docs/protocol.md` L120-L121).

### Magnetic keys of MCHOSE

Five keyboards, by cable. The source is a reading of the maker's app M HUB (`www.mchose.com.cn/cizhou`, `main.7d734adfcc65efb81c4d.js`, command set `glw`), checked on real keyboards by its authors:
[OpenMouse-Project/keyboard-protocol 518e27c7](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/mchose-support.md), `docs/mchose-support.md`, `src/mchose/`.
The mice of this maker are under "MCHOSE" above; they have other protocols.

| Id | Model | Seen by the source |
|---|---|---|
| 41E4:2116 | Ace 68 II (also sold as Ace 68 Pro) | depth and rapid trigger changed, read back and put back; firmware 121 |
| 41E4:2132 | Ace 68 Air III | one depth changed, read back and put back; of rapid trigger no change is named; firmware 116 |
| 3837:3024 | Ace 68 V2 III | read only, firmware 116; nobody is known to have tried a change |
| 3837:300D | Mix 87 III | read only, firmware 1.22; nobody is known to have tried a change |
| 41E4:2120 | Ace 68 Air II | not at all, only in the app; nobody is known to have tried a change |

A report is `55 command 00 sum length place place 00` and up to 56 bytes; the keyboard answers with `AA` in front.

| Bytes | What | Read back by |
|---|---|---|
| `03`, `04` | firmware; which profile is in use | |
| `05` | settings of the profile: from it only the layer in use and whether the debug mode is on | |
| `07`, `08` | what the keys did when it was new, which says where they are, and what they do now; only read | |
| `A1` profile × 1024 + place, 56 bytes | how the keys react: the pieces of the table that differ | `A0` |

- **What is changed:** how deep a key must go (0.1 to 3.4 mm), rapid trigger, its distances in steps of 0.01 mm, and the dead zones at the top and at the bottom (0 to 0.5 mm). The kind of the switch and which key of a pair counts stay bit for bit.
- **The dead zones** are the upper seven bits of bytes 5 and 7 of a key, in hundredths of a millimetre; M HUB calls them "Top" and "Bottom" (`docs/mchose-support.md` L127-L142). Nobody is known to have changed one, and the app says so. They go back with the rest of how the key reacts. A table with a number that the source does
  not have is neither shown nor changed.
- **The interface is an exception by name** (coordinator, under the owner's delegation, 2026-12-27). Its settings are on interface 1 in 0001:0000, "undefined", and not on a page of the maker's own, which is the rule for reading input reports. It is opened
  only for these five ids, only on interface 1, only when that is the sole collection there, with 64 bytes in, 64 bytes out, no number and no feature report, and when nothing in the whole descriptor is a key, a button, a movement, or a control of
  the system or of what plays. On Windows, which does not show the descriptor, the same is asked of what it says about each report. Tests: `its_interface_has_nothing_but_the_64_bytes_in_and_out`, `an_mchose_keyboard_is_opened_only_when_nothing_else_is_there`.
  The descriptor of a real one is in no source: it may turn out that one of them stays closed.
- **It must answer in the known form before anything is written:** the firmware with a date in letters, a list of the four profiles, a layer of the profile in use, at least 60 keys, and for each key the mark that every key had that was read.
- **What is typed.** In a debug mode that M HUB turns on (its page of key travel, and the calibration) the keyboard tells every program that has it open which key moves and how deep, in reports that start with `A0`. All that is written under "What is typed" for
  Wooting counts here, too. The settings are read before the keys; if the mode is on, nothing more is asked. The mode itself is never set, and the block that has it is never written.
- **Linux.** No rule comes with Device Center; the page shows one to copy, with the same first sentence as for Wooting, because every program with access could turn that mode on.
- **What a key does** (since 2027-01-01): `09`, the keymap of one layer (512 bytes each, four per profile) in pieces of 56 bytes, read back with `08`. Only the layer in use is written. An entry is `10 modifiers usage`, `20 mask 00` (mouse button), `21 00 01`/`FF` (wheel) or `30 usage usage` (media); same source, "Key actions" and `src/mchose/keymap.ts`, tried on a real Ace 68 Air III and Ace 68 II. Fn keys (type `F0`) and places without a key are never written; a key with a second job is changed only after the job is taken off; a piece of the keymap of nothing but zeros is refused. Macros are never written.
- **Copies** are kept for each profile and layer (Windows, and Mac): a keymap is only written from a copy of the same layer, and an entry of type `F0` is never written back. How keys react and the slots are of the whole profile, so the copy of the second layer takes them from the first. A copy from before this kept no layer: only depths go back from it. Before a key is changed, what is read now becomes its keymap, and the old one stays in the file, never written; not where another copy of such a keyboard under another name has other keys, and then no key is changed.
- **Second jobs** (since 2027-01-01), as in the same source, "Rapid snap and SOCD pairs", "Key actions" and `src/mchose/advanced.ts`, tried on a real Ace 68 Air III and Ace 68 II: tap and hold (`92`, slot, time in 10 ms; table `A4`/`A5` of 32 slots of tap and hold), pairs of which one counts (`94`, slot, other key; two slots `{own, other}`; the rule in the upper half of byte 1 of both travel records, mirrored for the second), and a key that stays on (`91`, slot; table `A6`/`A7`). A slot is filled before a key names it and emptied only after none does. A free slot is one of nothing but zeros. Rapid snap (`93`), layer tap (`95`) and DKS (`90`) are only shown and stay. A change that was cut off can leave half of one of ours (an entry `91`, `92` or `94` that does not fit its slot or its partner): taking it off, "Original" and "Put back" restore entry, slot and rule from the copy. Where the copy has the same half it is no original: the key gets what it was new with (`07`). The 56-byte pieces cut some entries in two (places 18, 37, 74, 93 and so on), so a slot named twice is not believed by such a key, and a slot is emptied only by the one key that names it. Not every cut can be recognised: taking a job off that is cut at such a place can leave a plain entry that looks like a key somebody chose. So the copy notes every key that the change touches before the first write, and each stays named, with what puts it back, until it was read back whole. A cut can also leave a slot filled that no key names: nothing reads it, it stays, and it takes one of the 32 places. On the keys for a Mac the factory table read here (the first layer's) is not written: a half there that the copy has too is mended by giving the key a key. The rule of a pair is in the travel table, which both layers of a profile share: before a job is changed the other layer is read, and a rule that a pair there uses is left as it is; another one is refused.
- **Which profile is in use** (since 2027-01-01): `04` reads `[place, how many, order of 4]`; `0E` writes the same 56 bytes with the place changed and is read back with `04` (same source, "Profile table"; its authors changed it on a real Ace 68 Air III, "Hardware checks"; on the other four models nobody is known to have). It goes over the same interface as every other command here, which types nothing. Before it, the settings of the profile that is to be used are read (`05` at its place): where the keyboard is set there to tell which key moves, or they do not come, nothing is changed. No key is changed by it, so no copy is made.
- **Never sent** (`mchose_he/mod.rs`): `06` (settings with the debug mode), `A8`, `A9`, `B1` (calibration), `EE` (reset), `5F` and `80` to `84` (firmware), `0B`, `0D`, `A3`, `F2` (colours, macros, DKS, names: not built), and every other change.
- **Not here:** polling rate and lights, both in the settings block `06` that also has the debug mode; DKS and rapid snap pairs; Steps of 0.001 mm: the source says that an Ace 68 II accepts them and its keys then stop working. A key that has them is shown with them, and gets
  steps of 0.01 mm when its distance is changed.

### What stayed closed on keyboards (2027-01-01)

Looked at for "build what the makers' apps do". Each of these is on a never-sent list for more than "not built yet", or needs a way of its own that was not built; none was opened.

| Keyboard | What | Why it stayed |
| --- | --- | --- |
| Wooting | what the keys do (`114`, `14` out) | on the never-sent list as "not verified". Since: a capture from Wootility on a 60HE+ (`eng1n88r/wooting` 7d4c6ad0, "Key codes recovered") and the app's message descriptors (OpenMouse 518e27c7); the report header for `14` has one source. An empty message means "default keys" |
| Wooting | use another profile (`17`) | on the never-sent list: "the keys of the keyboard do that" |
| Wooting | one depth as the base of all keys (`111`) | on the never-sent list: "it changes every key that has nothing of its own". One depth for all keys is there without it: "All keys" gives every key a depth of its own |
| MCHOSE | polling rate and lights | both in the settings block `05`/`06`, which has the debug mode; `06` is on the never-sent list for that |
| MCHOSE | DKS (`A3`, `90`) | The source has the bytes of a slot, but not for certain what they do on a typed key: how many "zones" a bar stays held can be read as a tap or as a press until the next point, the app folds a full bar into three that no rule there explains, and the authors never typed such a key ("Not exercised"). MCHOSE's help pages could not be reached (2027-01-01). An editor would show a guess as what the key does; such a key stays only shown. To settle it: the maker's description of the bars, or somebody with the keyboard |
| MCHOSE | rapid snap pairs (`93`) | what such a pair does is not said |
| Keychron | another magnetic profile (`A9 11`) | on the never-sent list: "the keys of the keyboard do that" |
| Keychron | game controller (`A9 20` to `23`) | "not verified", and `A9 23` stops the typing |
| VIA, Vial | knobs of plain VIA (`15`), Vial's further functions (`FE 0D`), unlocking, macros | unchanged |
| MonsGeek, Akko | report rate, key colours, live light | on the never-sent list as "changes the device" or "not a setting"; `03` is also stored and not used on one model |
| SteelSeries | buttons of the Aerox 3, Aerox 5 and Prime Wireless | nothing reads them back, so no way back |
| SteelSeries | macros stored in the device | no source |
| Corsair | brightness, DPI and DPI stage of the Scimitar RGB Elite without software mode (`01 02`, `01 21`, `01 22`, `01 4F`) | two sources, one real (above, "Needs the owner's yes"); on the never-sent list as "settings are only read here" |

### Not offered: AULA MINI60HE MAX

0C45:80A1, by cable. [OpenMouse-Project/keyboard-protocol 518e27c7](https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/aula-hfd-support.md) (`docs/aula-hfd-support.md`) has its commands for depth,
rapid trigger and pairs. Its authors changed them on a real one with firmware 1.53, read them back and put them back. It names no app of the maker and no place in one, so it is one ordinary source.

- **What is missing:** a second, separate source for the numbers of the commands (H2). [megablue/mini60he-max-reverse-engineering](https://github.com/megablue/mini60he-max-reverse-engineering), a reading of the maker's firmware 1.52, confirms the id, the numbers of
  the keys and eight bytes for each key, but does not name the commands.
- A blog about a sister model (thefriendlyghost.nl, "Unshackling the AULA Mini 60 HE Pro") may have them. It was seen only in the results of a search on 2026-12-27, and not read.
- The vendor id is that of a maker of chips, which many keyboards share. Such a keyboard must be recognised by more than its ids.

### What the released rules let other programs ask

A rule gives a device to every program of the person at the computer, not only to Device Center. For these keyboards the rules up to 0.1.30 did that before it was known what can be asked there. They stay for now, because without
them the lights, keys and depths that work today would stop; the owner decides. Device Center never sends any of these commands: they are on the never-sent lists, and the guard refuses them.

| Keyboards with a rule | What any program can ask | How sure |
|---|---|---|
| Razer 02A6 (Huntsman V3 Pro), 02A7 (its Tenkeyless) | `02/9C`: how deep keys are now | a reading of the firmware and of Synapse ([protocol.md L77](https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v3-analog/protocol.md?plain=1#L77)); not seen on a real one |
| Razer 02EA (Huntsman V3 HE Magnetic Tenkeyless) | perhaps the same | no source has its commands; its sisters have it, so it is taken as possible |
| Razer 0266 (Huntsman V2 Analog), 0282 (Huntsman Mini Analog) | not `02/9C`, which their firmware does not have; in the mode of the factory `FE/A7`, the raw value of the sensor of each key | [protocol.md L336-L346, L364-L369](https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v2-analog/protocol.md?plain=1#L336-L346), on a real 0266; the 0282 only by reading |
| RongYuan keyboards with magnetic keys (MonsGeek, Akko and others) | `E5` with table FE: how deep each key is now, answered on the interface that the rule opens | [sharkfin L667](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L667); older firmware (yc500) does not have it |
| the same | `1B` turns on reports of each key that moves. The switch is on the interface that the rule opens; the reports come on another one (FFFF:0001), which it does not open | the same source, L759-L806, on real keyboards |

| SteelSeries 1624 (Apex Pro Mini Wireless, receiver) | on its cable, as 1626, `A2` gives the value of each sensor; whether the receiver passes that on is not known | [HallJoy, Mini Wireless](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/current/STEELSERIES_APEX_PRO_MINI_WIRELESS_ISSUE13_2026-11-25.md?plain=1#L7-L13), for the 1626; not seen working on a real one |
| SteelSeries 1628 (Apex Pro TKL 2023) | a reader of its firmware 1.19.7 found no such question, and says that this is no proof | [HallJoy, TKL 2023](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/current/STEELSERIES_APEX_PRO_TKL2023_LOG_2026-10-27.md?plain=1#L102-L112) |
| SteelSeries 1644, 1646 (Apex Pro TKL Wireless Gen 3) | not known; nobody has looked | none |

**New Apex Pro keyboards get no rule from us** (coordinator, 2026-12-28): 1642, where `F3 50` gives the value of each sensor (HallJoy, `steelseries_apex_gen3_protocol.h`), 1626 (`A2`, above), 1630 and 1632, of which nobody knows, and 1610, 1614 and 1640 (`D7`). The app shows one to copy, with
its price. A test fails when a keyboard named Apex Pro is in the file and not one of the four above.

A RongYuan keyboard without magnetic keys cannot tell a depth. Many models share one id, so a rule cannot tell them apart.

### Access on Linux

No rule for these keyboards comes with Device Center. A rule in `60-device-center-input.rules` needs USB ids, and a
udev rule alone cannot look at the usage page. The options:

| Option | Why (not) |
|---|---|
| Open every `hidraw` node | No. Every program could then read what is typed, and talk to security keys. |
| Open the nodes of known keyboards by a list of ids | No. Ids are reused by hobby boards, and the list is another project's (GPL-3.0). |
| A helper that udev runs, which reads the descriptor and opens only FF60:61 | Exact, but a program that runs as root for every HID device. And see below. |
| A rule that the user writes for one keyboard | Exact, and the user decides. **Chosen 2026-12-27 (coordinator, under the owner's delegation):** the app and `dcx input access` show it for this keyboard, to copy. Neither installs it. |
| No access | What there is until then. |

The magnetic keyboards of Keychron and Lemokey answer `A9 30`, how deep a key is, to every program with the rule, so their rule has the price of the Wooting ones (`via::tells_how_deep`).
Even exact access has a price: through this interface every program of the user can change what the keys do, and on some
firmware read which keys are held down (02 03). That must be the user's decision. The app says so
(`VIA_NO_ACCESS`), and a keyboard that is already open to the user, as some VIA guides advise, just works.

For one keyboard, as `/etc/udev/rules.d/61-my-keyboard.rules`. `lsusb` shows the ids (here FEED:0001); the interface
number is often 01, and must not be the one of the keys, which is usually 00:

```text
SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ATTRS{bInterfaceNumber}=="01", ENV{MY_KEYBOARD_INTERFACE}="01"
SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ENV{MY_KEYBOARD_INTERFACE}=="01", ATTRS{idVendor}=="feed", ATTRS{idProduct}=="0001", TAG+="uaccess"
```

Then run `sudo udevadm control --reload` and plug the keyboard in again. This rule was not tried on a real system; `udevadm verify` and `scripts/check-input-udev-rules.sh` on fake devices take it.

**For which keyboards it is shown** (`crates/dc-api/src/input_devices/rule.rs`): those that Linux does not let the app open, that look like VIA, and whose rows and columns are in our lists (`via/boards.txt`, `via/keychron.txt`), so that there are keys to change. They are of every maker in that list, Keychron among them. Never for one
that is open already, for one we have no settings for, or for another family. **It is refused** when a collection below FF00 is on the interface (what is typed could come with it), when its descriptor was not read or has none, when the keyboard has two interfaces that look the same, and in the Flatpak.
**What goes into it:** two ids as four hexadecimal digits and the number of the interface as two, made from numbers and checked again. Never a name, a serial number or anything else that a device says, because the text is installed with `sudo`.

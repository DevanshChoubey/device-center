# USB ids and commands of mice and keyboards

Mice and keyboards that `dc_protocol::input` asks for their battery, by their own receiver or cable, and those whose
settings it reads and changes. Every command has two independent sources, one of them from a real device; they are
stored beside it in the code (`SENT` in `crates/dc-protocol/src/input/<family>/`), with whether it changes the
device. Facts only: no code was taken from any source.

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

## Razer settings

Mice only, on the USB ids above, transaction id 1F. All read 2026-12-23. The commands and two sources for each are in
`SENT` in `crates/dc-protocol/src/input/razer/lists.rs`; what each model has is in `offers.rs` beside it. Nothing here was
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

O is counted as program code only. S, H and U took the layout of the report from O; what they saw on a mouse is their own.

### Commands

| Ask | Change | Setting | Arguments | Limits sent | Seen on a Basilisk V3 Pro |
|---|---|---|---|---|---|
| 05:84 | never | used profile | answer: number 1 to 5 | | S, F, U |
| 04:85 | 04:05 | resolution now | profile, X, Y (2 bytes each, high first), 0, 0 | 100 to the model's highest | H, U, S |
| 04:86 | 04:06 | DPI stages | profile, active number, count, then per stage: number, X, Y, 0, 0 | 1 to 5 stages | H, U, F |
| 00:85 | 00:05 | polling rate | 1, 2 or 8 for 1000, 500, 125 Hz | those three | H, U |
| 07:83 | 07:03 | sleep time | seconds, 2 bytes, high first | 60 to 900, whole minutes | H |
| 02:94 | 02:14 | scroll wheel | profile, 0 steps or 1 free | 0, 1 | U; H read it |
| 02:96 | 02:16 | wheel acceleration | profile, 0 or 1 | 0, 1 | F saw the maker's app send it and the mouse accept it; H read it |
| 02:97 | 02:17 | smart reel | profile, 0 or 1 | 0, 1 | H, U |
| 0F:84 | 0F:04 | brightness | profile, light, 0 to 255 | the bytes of 0 to 100 % | H, S |
| 0F:82 | 0F:02 | light effect | profile, light, effect, 2 bytes, colours, colours | see below | H, S |

- **07:03** was on the list of commands that are never sent. It moved on two proofs: O (code), and H, which set 360 s and
  300 s on a real mouse and read both back with 07:83.
- **0F:82** had one source in `docs/research/input/razer-lighting.md`. Two more were found: H L44-L46 read effect and
  colour of all three lights of a V3 Pro, and G L225-L228 reads the same layout on a wired V3. `SENT` names S and G,
  because H says elsewhere that it uses S as a reference.
- **Wheel acceleration** has no change on a V3 Pro that a source read back. S, G, Z and C use the same command on its sister
  models. A change here is shown only if the mouse says it.
- **Lights** of the V3 Pro: 01 wheel, 04 logo, 0A strip (H saw each). Light 00 is never used: it cannot be read (H, S).
- **Effects** that can be chosen: off (0), static (1, one colour), breathing (2, one colour), spectrum (3). H saw static and
  spectrum, U breathing; off is in O and S. Wave and reactive are shown and not offered: the V3 Pro does not list wave
  itself (U, `devices/razer-basilisk-v3-pro.toml`), and reactive has only S. Two breathing colours and pictures sent by a
  program are not described in full, so they are reported as not understood.
- An effect without colours can be followed by bytes of an earlier one (S,
  `captures/usb/2026-11-08-basilisk-v4-hyperspeed`): they are ignored.
- The first byte of an effect's answer is 0 whatever profile was asked (S, H), so only the light is compared.

### Profiles

Resolution, stages, wheel and lights are kept once per profile. A change of a profile the mouse does not use is
accepted and has no effect (F L130). So 05:84 is asked first, also right before a change. Only profile 1 is written,
and only when it is the used one. On another profile the settings are shown and cannot be changed.

Profile 0 stands for what the mouse does now (S, H PHASE3, Z). On the Basilisk V3 Pro and the 35K resolution, stages and
lights are read from there, so a change counts only when it took effect. The scroll wheel is asked from the used profile
(S, `USB_PROFILE_CRUD_SPEC.md`).

The mouse numbers its stages from 1 (H, F, S); O and the maker's app write them from 0. We ask for the table before a change
and keep its numbers. A table whose numbers have a hole, or whose active stage is missing, is not overwritten.

### Models

"Change" and "read" list what is offered. The second source of each line is O, or P for 00E7, 00E8 (pull request 2904) and
00EA (2959).

| Id | Model | Highest DPI | Change | Read only | Seen on it by |
|---|---|---|---|---|---|
| 1532:00AA, 00AB | Basilisk V3 Pro | 30000 | resolution, stages, polling, sleep, wheel, smart reel, acceleration, brightness and effect of wheel, logo, strip | none | H, S on 00AB; U |
| 1532:00CC, 00CD | Basilisk V3 Pro 35K | 35000 | the same | none | Z, C on 00CC; Z says that 00CD speaks the same |
| 1532:00B4 | Naga V2 HyperSpeed | 30000 | resolution, stages, polling, sleep | none | S, `captures/usb/2026-12-07-naga-v2-hyperspeed` |
| 1532:00A8 | Naga V2 Pro, receiver | 30000 | resolution, polling, sleep, effect of the logo | stages, brightness of the logo | S, `2026-10-06-naga-v2-pro-wireless` |
| 1532:00E8 | Naga V3 Pro, receiver | 50000 | resolution, polling, sleep, brightness and effect of wheel and logo | stages | S, `2026-10-17-naga-v3-pro` |
| 1532:00E7 | Naga V3 Pro, cable | 50000 | resolution, polling, sleep, brightness of wheel and logo | stages, effects | S, `2026-10-18-naga-v3-pro-wired` |
| 1532:00EA | Basilisk V4 HyperSpeed, receiver | 33000 | sleep | resolution, stages, brightness of the strip | S, `2026-11-08-basilisk-v4-hyperspeed` |
| 1532:00B9 | Basilisk V3 X HyperSpeed | 18000 | polling, sleep | none | S, `docs/protocol/PARITY.md` L74-L81 |
| 1532:00D3 | Basilisk Mobile, cable | 18000 | polling, sleep | none | S, `2026-11-23-basilisk-mobile` |
| 1532:00D4 | Basilisk Mobile, receiver | 18000 | none | polling | the same |

Left out, by model:

- **00B9**: resolution and stages: right after a change the mouse can still give the old table (S, `USB_PROTOCOL.md` L405).
  Lights: its stored and its shown effect were seen to differ (S L589).
- **00D3, 00D4**: resolution and stages: nobody asked it which profile it uses. Lights: S uses light 04 and saw 00 refused, O
  uses 00.
- **00B4**: it has one profile (S: 05:8A answers 1) and no lights. 05:84 is refused, so it is not asked.
- **00A8**: scroll wheel: 02:94 is refused, and only S read the acceleration. Brightness: S wrote it to light 00 only.
- **00E7, 00E8**: the side panel (light 05) has no name in `LightZone`. The scroll wheel cannot be read with 02:94 (S). Stages
  were only written back unchanged.
- **00EA**: polling uses 00:8E and 00:0E, which other sources describe differently. Brightness and effect are written to light
  00 and read from 0A. Stages behind the count read as 0, and S does not write them without the full table.
- **00A7** (Naga V2 Pro, cable): S has no log of a change over the cable.
- **00D6, 00D7** (35K Phantom Green): in O; S says that nobody has tried it.
- **Every other Razer mouse**: only O. SorcRR/MacRazer b41e6343, `README.md` L121-L154, lists more models as working, mostly from
  reports without a name and without the bytes. That is not used as proof.
- **Keyboards**: none. MacRazer has reports of the brightness of the DeathStalker V2 Pro Tenkeyless (0296, 0298), but on 0296 with
  transaction id FF where O sends 9F, and nobody says which profile a keyboard uses. The keyboards with better proof
  (BlackWidow V4 Pro 75% in U; Huntsman Mini and Tartarus Pro in S) have no battery entry in our table, so they are not found.

Not offered on any model: low battery threshold (the sources disagree on its values), polling above 1000 Hz (O only, and
not for these models), sensitivity of the smart reel and strength of the acceleration (35K only), colours per light.

Never sent (`NEVER_SENT`): device mode, serial number, pairing, reset, profile and macro storage, calibration. The numbers are from
O (`razerchromacommon.c` L1669-L1705), G (`docs/cmd_basic-en.md`) and C (`docs/protocol-notes.md`, section 9).

## RongYuan (MonsGeek, Akko and others)

Sources, all read 2026-12-23: **F** dniminenn/sharkfin 5402ec28, `docs/PROTOCOL.md`, `receiver.rs`,
`data/devices.json`; **M** echtzeit-solutions/monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md`,
`data/devices.json` (no licence: facts only); **W** krisgfx9/Wireless-Device-Battery-Monitor c745b8f8,
`src/drivers/rongyuan.cpp`; **T** qu1ncky/BatteryTray 6df64dd7, `src/providers/rongyuan.rs`; **X**
youmikk/X-Battery 7eec9f8e, `src/backends/readonly_table.rs`; **O** inarisound/OpenFun60 2da31a06,
`docs/PROTOCOL.md`; **K** alkaiyali/keydous-nj81-linux 9853de72, `keydous/protocol.py`, `README.md`; **Y**
STACKSKB/byakko b5dfb924, `docs/settings-protocol.md`; **G** GKihlstadius/hallboard e44694eb, `hallboard/`; **V**
PlayerintheBUG/monsgeek-m1v5-recovery 53ee67e5, `docs/08-usb-protocol.md`; **R** Lightning-13/monsgeek-rgb
b3f76925, `docs/protocol.md`. All of them worked from the maker's own software; "real" below means that the source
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
| 3151:5029 | F: Akko MOD68, model 3163 |
| 3151:502D | F: MonsGeek FUN60 PRO UK, model 2505 |
| 3151:502F | R, lines 15 to 21: MonsGeek FUN60 Pro; F: model 4258 |
| 3151:5030 | O: FUN60 Ultra, model 2307; M: M1 V5 HE; G: Gamakay TK75 V5 |
| 3151:5041 | F: Siukie ACH105W and PL87W, models 3488 and 3489 |
| 3151:5054 | F: VGN Neon75 Extreme, models 3288 and 3391 |
| 046A:012D | F: Cherry MX8.2 TMR, model 3098 |

**38EE:0040.** Both lists give it to MonsGeek M1 V5 TMR (4212) and M1 V5 TMR ISO (4211), FUN60 PRO ISO (4372), Akko 5098 V5
HE TMR (4208) and MOD007 PC HE (4341), all of the newer command set. F also lists 4466, 4467 and 4505 with no known set.
The same keyboard with firmware 4.02 is 3151:5030 (V, line 21). Nobody we know of changed a setting on a keyboard with this id,
so everything on it is read only.

Ids that must be left alone, because the keyboard waits for new firmware there: `BOOTLOADERS` in `models.rs`.

Not listed: 38EE:0001, 0003, 0009, 000A, 0016 and 0046 and the other 3151 ids (only the maker's lists have them);
3151:4002 and 4003, and 05AC:024F (some of these keyboards answer on the interface that carries the typing, F); 379A:1806
(a keyboard on its cable for F, a receiver for W).

### Commands

| Command | What | Sources |
|---|---|---|
| F7 | receiver status | F (real), M |
| F6 0A | send the next command to the keyboard | F (real), W |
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
| 89 | options; byte 5 swaps W A S D and the arrows | not sent | M (real), F (real) |
| 91 | sleep timers, from byte 8 | debounce, byte 2 | O (real), F (real) |
| 92 | not sent | sleep timers, from byte 1 | Y (real), F (real) |
| 04, a change | profile | not sent | O (real), F (real) |
| 05, a change | not sent | profile | F (real), K (real) |
| 07, a change | main light | the same | F (real), K (real) |
| 11, a change | sleep timers | not sent | O (real), M |

The status reply, without the report number: answer waiting, keyboard %, mouse %, keyboard offline, mouse
offline, receiver ready, paired (1 keyboard, 2 mouse, 3 both). The meaning of the last byte is from F and X. A
slot that is not paired is not shown. A level of an offline device, or outside 1 to 100, is not used.

F6, 8F and FC send a question through the receiver. None writes a setting: F6 only picks the paired device
(F, W; M reads it as a byte kept in the receiver). We pick only the keyboard. No source says whether the choice
survives unplugging the receiver. A receiver keeps one answer at a time (M), so a maker's app that asks at the
same moment can lose its answer.

### Not supported

- **The battery of a keyboard on its cable.** F says there is no such command. O reads the level with 82 on a FUN60
  Ultra (new set); K reads it with 83 on an NJ81 (old set), where it says 0 while the cable charges it. That is one source for each
  set, so neither is sent. The keyboard is listed by name, without a level.
- **Charging.** M reads byte 3 of the status as "charging"; F, W and T read it as "keyboard offline", and W saw
  it on a 3151:5038. We read it as offline and report no charging.
- **Mouse model names.** Only W lists mouse ids, so a mouse is named by its family and is not asked.
- **Other receivers** that T and W list (other 3151 products and other vendors): no source used here saw one work and says
  whether it belongs to a keyboard or a mouse.
- **Settings of mice.** No source used here describes them.
- **3151:5026** (Attack Shark X82 Pro HE): T reports a level 20 to 30 points too high while its cable charges
  it, and nothing in the reply says that the cable is in.

### Settings

**Which command set.** One byte means different things in the two sets: 01 and 02 reset one of them, 11 is sleep in one and
debounce in the other. A model is asked its settings only when its set is certain:

- 126 models of the new set and 33 of the old: F names the set, and the chip in the maker's board name in M says the same
  (`rongyuan/boards.rs`).
- 48 more, of many makers: their owners had them read, and the answers show the set (`rongyuan/seen.rs`; F, and E for 3417:
  ravileal/epomaker-linux 792cf516, `docs/HARDWARE-LOG.md`).

49 named models do not pass, most of them with a YC3123, RY6602 or RY6609 chip; they keep their name and get no settings.
The keyboard then has to prove its set: 89 must come back as options on a new one, and 92 must hold timers on an old one.

**What can be changed.** Only what someone changed and read back on a keyboard with that model id, and only by cable:

| Model | Profile | Main light | Brightness | Sleep timers | Source |
|---|---|---|---|---|---|
| 2307 MonsGeek FUN60 Ultra | 4 | five effects, speed, colour | yes | yes | O |
| 1967 Attack Shark X86 | - | three effects, speed, colour | yes | - | F, lines 105 to 111 |
| 2399 Menel Nia87 | - | static and wave, colour | - | - | Y, `docs/lighting-protocol.md` |
| 4010 Akko Air01, 1798 Akko MU01, 655 Keydous NJ80 AP500, 909 ROYALAXE Y98, 1074 Kwumsy K3, 2379 Atas A75 | 4 | static, colour | - | - | F |
| 3163 Akko MOD68, 2505 MonsGeek FUN60 PRO UK, 742 EPOMAKER TH80, 762 FEKER IK75 PRO, 840 OUSAID DK67 V2, 1265 EPOMAKER RT100, 1768 KiiBoom81 V3, 1819 Gamakay TK75-PRO, 1855 Luminkey60 Pro, 3489 Siukie PL87W, 4258 Nyfter HE 82K | 4 | - | - | - | F |
| 2403 AJAZZ ALUX68 MAX | - | - | yes | - | F |

A dash is read only. F without a line is `devices.extra.json`, `_evidence` of that id. F changed the X86 through its receiver; we
do it by cable only. Every other model is read only. 1478 VGN A75 is left out because its light did not come back.

- **Profiles.** No command says how many there are, and the sources differ for the same model (4211 and 4212: F two, M four).
- **Light.** Whether 7 or 8 means one fixed colour differs from board to board, so a colour is shown only for boards where
  someone saw it (`boards.rs`). On the old set the sources differ on the scale of the speed; it is shown for the X86 alone. A light that was switched off with a key can still report its effect.
- **Sleep, old set.** It is set with 12, which overwrites stored pictures on the new set. 12 stays refused for all.
- **Debounce.** The sources differ on the range (1 to 10, or 0 to 50). Read only.
- **Report rate.** The FUN60 Ultra stores it and does not use it (O), so it is not shown for it and its sisters. Elsewhere it is
  shown as the stored rate. The old set has no agreed command.
- **Options.** Only the swap of W A S D and the arrows is shown. On the old set the sources differ on byte 1. Read only.
- **Memory wear.** One change writes once, is never repeated by itself, and is left out when the value is there already.
  0.5 seconds before and 1.5 seconds after it nothing is sent.
- **Busy.** A keyboard that is saving sends the question back (O, line 18), which looks like 0. It counts only when it came twice
  with a good answer to 8F after each.

### Model names

`rongyuan/seen.rs`: ids a real keyboard gave itself. `rongyuan/names.rs`: the ids of Akko, MonsGeek and Attack Shark keyboards for which F and M agree on USB ids,
maker and name. An id that is not there gives the family name.

## Logitech

HID++ 2.0, read only: name, kind and battery. Code: `crates/dc-protocol/src/input/logitech/`. Sources, all read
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

| Id | Receiver | Ids from | The kernel runs it |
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

### Linux: what the kernel does is left to it

The kernel's `hid-logitech-hidpp` already gives the batteries of most of these, and the app lists the system's
entries. So a Logitech interface is neither opened nor listed when (`dc_transport::input`):

- the driver `logitech-djreceiver` runs it. That driver has the receiver send what is typed as input reports on
  the same interface (K `hid-logitech-dj.c`, `logi_dj_raw_event`), and they reach `hidraw` (K `hid-core.c`). So
  the node must not be read, and the udev rule gives no access to it; or
- a cabled device already has a `power_supply` entry.

We then ask only Bolt receivers, receivers and cabled devices without that driver, and nothing twice. It is
decided from `sysfs` at run time, not from a kernel version. Because such a device is never asked, our entry and a
system entry of the same name are never merged: it can be the same model over Bluetooth.

One gap: a device that the kernel's driver lists but reads no battery from is not asked by us either.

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

**Limit of the guard.** A report carries a feature's index, not its id. The guard therefore checks the shape: only
functions 0 to 2 with the parameters above, an index of at most 0x3F (so no receiver register command can be
built), and at the root only the three listed features. That an index belongs to a listed feature is up to the
conversation, which uses only what the device answered to the lookup.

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
| Every setting, register write and pairing | Read only; on `NEVER_SENT` |

## SteelSeries

Vendor `1038`. Wireless mice by their own receiver: battery only. Read 2026-12-23; nothing was tried on hardware by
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

Save (`09`, `11`, `51`), pairing (`01`, `71`, `73`), factory reset (`1B`), receiver restart (`41`), firmware version
(`90`, `D0`). The guard lets through only the one `D2` report.

### Not supported

- **Other ids** (the cables, Aerox 5, the CS2 and WoW editions, Prime, Aerox 3 Gen 2, Rival 3 Wireless Gen 2,
  Rival 650): one origin. Every other project found that reads them took the command from R; some ran it on a real
  mouse, which does not add a source.
- **Rival 3 Wireless (1830):** the only second source says it took its commands from the maker's device description.
- **Keyboards:** one origin.

## Corsair

Vendor `1B1C`. Wireless mice and keyboards by a receiver that speaks "Bragi": battery only. Read 2026-12-23; nothing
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
`05`: profiles, lights, pairing keys). No firmware update command is known. The guard lets through only the three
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

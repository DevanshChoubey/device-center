# Razer lighting: mice and keyboards

Facts only, in our own words. No code or text was copied. Read on 2026-12-23 from clones at the commits below.
Nothing was sent to a device. "Real" means the source itself says it was seen on hardware.

## Sources

| Key | Project, commit | Licence | Real hardware evidence | Depends on |
|---|---|---|---|---|
| OR | openrazer/openrazer `d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd` | GPL-2.0-or-later | code comments show byte lines with no model or date [OR chromacommon:503-510](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L503-L510); counted as not real | origin for most layouts |
| RGB | CalcProgrammer1/OpenRGB (GitLab) `a4d6ce27d8c031390cefa133e18d0257e3b898f2` | GPL-2.0-or-later | none stated in the files read | device list and report type taken from OR (file headers, comments): **same source as OR** for shared layouts |
| OS | gh123man/OpenSnek `9fc182bc7f5953020f9377523cdb5b2385e5149e` | Apache-2.0 | V3 Pro, 2026-06-17/20 [OS PERLED:3-4](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L3-L4); other models by contributors | builds on OR plus own tests |
| UN | justinthevoid/uncoil `18c6b69f1e46fe281d4c2f76e9995895bb795ba4` | GPL-3.0 | V3 Pro, BlackWidow V4 Pro 75%, Goliathus, 2026-10 [UN PROTOCOL:204-214](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L204-L214) | layouts from OR/RGB; own checks |
| BH | bhattyash32/razer-basilisk-v3-pro `67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4` | no licence file | V3 Pro receiver, 2026-12-05 [BH PHASE2:17-18](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L17-L18) | OS as reference; own checks |
| FD | freddirty/basilisk-profiler `3257c3ef68a580d80436da17bde7eb6b2c59ea0d` | GPL-2.0 | capture, V3 Pro on dock, 2026-11-01 [FD protocol:5-6](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L5-L6) | own |
| QD | geezmolycos/razerqdhid `4363a8836ab970c712fa8f2a9dd530a7e7bc5011` | MIT | captures, Basilisk V3 wired [QD basic-en:4](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/basic-en.md#L4) | own |
| RB | tactical-snacks/razbaswin `f31b3d514b67649d4d84d36cba6a7609a77e46f7` | MIT | Basilisk V3 wired [RB PROTOCOL:5](https://github.com/tactical-snacks/razbaswin/blob/f31b3d514b67649d4d84d36cba6a7609a77e46f7/docs/PROTOCOL.md#L5) | OS plus own probes |
| RZ | cemozkeser/rz3 `0d5ef35c30b68511a19b38b5d1b988039e28e13c` | MIT | V3 Pro 35K, dated [RZ PROTOCOL:449-455](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L449-L455) | own; also read vendor modules (only measured results used) |
| SK | shreyk273/basilisk-v3-pro-ctl `8433475496d3fd418b6d4597f6ffc1c048ec2e87` | MIT | V3 Pro 35K [SK razer.py:3](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/basiliskctl/razer.py#L3) | mixed, then own tests |
| MR | SorcRR/MacRazer `ce948dab9f777498a80e2a2e9336b85167408ee6` | GPL-2.0 | anonymous user reports only [MR README:140](https://github.com/SorcRR/MacRazer/blob/ce948dab9f777498a80e2a2e9336b85167408ee6/README.md#L140) (weak) | OR |

**Since 2026-12-24** two separate sources are enough, on whatever model they saw it (`docs/input-id-audit.md`, "When something can be changed"). The verdicts below keep the
older, stricter wording; what each model can change now is in that file.

**Verdict rule.** "Two sources, one real" = two independent sources agree and one saw it on hardware of the model
named in the row. RGB does not count as a second source beside OR where it took the layout.

## Command families

Four ways to light a Razer device. A device takes the family its table says; do not try one after another.

| Family | Class/id (set; get = id + 0x80) | Used by |
|---|---|---|
| A. Single LED | `03/00` on/off, `03/01` colour, `03/02` effect, `03/03` brightness, `03/04` blink | old mice and keyboards, game/macro/profile lamps [OR chromacommon:83-202](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L83-L202) |
| B. Standard matrix | `03/0A` effect, `03/0B` custom frame, `03/0C` one-row frame | older Chroma keyboards, a few mice [OR chromacommon:208-396](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L208-L396) [OR chromacommon:450-472](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L450-L472) [OR chromacommon:1019-1036](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1019-L1036) |
| C. Extended matrix | `0F/02` effect, `0F/03` frame, `0F/04` brightness | current mice and keyboards, V3 Pro included [OR chromacommon:481-776](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L481-L776) |
| D. Mouse extended (early) | `03/0D` effect | few mice (e.g. Naga Chroma, Naga Hex V2) [OR chromacommon:784-898](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L784-L898) [OR mouse_driver:5245](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5245) |

Other: laptops use `0E/04` for brightness [OR chromacommon:993-1014](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L993-L1014); a few devices have their own payloads [OR chromacommon:1422-1549](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1422-L1549).
A separate 320-byte report drives ARGB controller channels [OR common.h:139-147](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L139-L147).

## LED ids

| Id | Zone | Id | Zone |
|---|---|---|---|
| `00` | whole device / "zero" | `08` | game mode lamp |
| `01` | scroll wheel | `0A` | underglow (V3 family, not in OR's list) |
| `03` | battery | `0C`..`0E` | red, green, blue profile lamps |
| `04` | logo | `0F` | docked |
| `05` | keyboard backlight | `10`, `11` | right side, left side |
| `07` | macro lamp | `1A`..`1F`, `20`..`22` | ARGB channels; charge lamps |

Source [OR common.h:36-58](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L36-L58); `0A` from OS [OS USB_PROTOCOL:555-558](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L555-L558), BH [BH PHASE2:42](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L42), UN [UN PROTOCOL:194](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L194).

## Basilisk V3 Pro (`00AA`, `00AB`)

Transaction id `0x1F` for all lighting [OR mouse_driver:2476-2477](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2476-L2477) [RGB RazerDevices.cpp:5046-5056](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerDevices.cpp#L5046-5056).

### Extended matrix commands

| Command | Class/id, size | Arguments | Read back |
|---|---|---|---|
| Effect | `0F/02`, 6 + 3 x colours | storage, LED, effect, flags, speed, colour count, RGB.. | `0F/82`, size `0x0C`, args storage, LED |
| Brightness | `0F/04`, 3 | storage, LED, 0..255 | `0F/84`, size 3; reply arg 2 |
| Custom frame | `0F/03`, 5 + 3 x cells | storage, row, first col, last col (inclusive), RGB.. from arg 5 | **none** |
| Show frame | `0F/02`, effect `08` | storage 0, LED 0 | effect reads `08` |
| List zones / effects | `0F/80`, `0F/81` | none / LED | records of 5 bytes, first = LED id |

| Effect id | Name | Extra bytes (after storage, LED, id) | On V3 Pro |
|---|---|---|---|
| `00` | off | `00 00 00` | OR, BH/OS family |
| `01` | static | `00 00 01 R G B` | OR, OS, BH seen |
| `02` | breathing | random `00 00 00`; one `01 00 01 RGB`; two `02 00 02 RGB RGB` | OS, UN seen; not offered by OR for this model |
| `03` | spectrum | `00 00 00` | OR, OS, BH |
| `04` | wave | direction 1 or 2, speed (`0x28`, lower = faster), `00` | OR, OS |
| `05` | reactive | `00`, speed 1..4, `01`, RGB | OS; not in OR for this model |
| `08` | custom frame | zeros | FD, OS |
| `07`, `09`, `0A` | starlight, fire, wheel | see family C | not listed by the V3 Pro; do not offer |

Layouts [OR chromacommon:498-706](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L498-L706) [OS USB_PROTOCOL:579-587](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L579-L587); ids [UN PROTOCOL:189-199](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L189-L199). The mouse itself lists `0,1,2,3,5,8` per zone, not wave
[UN v3-pro.toml:61-65](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/devices/razer-basilisk-v3-pro.toml#L61-L65). Byte 2 and 3 differ by effect: check each against the table, not by one formula. Wheel (`0A`) is a
keyboard effect in OR [OR chromacommon:616-628](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L616-L628).

| Command | Verdict | Sources |
|---|---|---|
| Static, spectrum (set) | two sources, one real | OR [OR mouse_driver:1212-1213](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L1212-L1213) [OR mouse_driver:1320-1321](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L1320-L1321); BH set, read back, seen [BH PHASE2:18](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L18); OS [OS PARITY:118](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/PARITY.md#L118) |
| Off, wave | two sources, one real | OR [OR mouse_driver:1020-1021](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L1020-L1021) [OR mouse_driver:1263-1264](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L1263-L1264); OS family list [OS USB_PROTOCOL:579-587](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L579-L587) [OS PARITY:118](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/PARITY.md#L118). No per-effect visual note for V3 Pro |
| Breathing | two sources, one real | OS [OS USB_PROTOCOL:585-587](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L585-L587); UN green breathing seen [UN PROTOCOL:212-214](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L212-L214); layout also in OR [OR chromacommon:662-695](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L662-L695) |
| Reactive | one source | OS [OS USB_PROTOCOL:584](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L584) (V3 X and family); RZ lists it unverified on 35K [RZ PROTOCOL:475](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L475) |
| Effect get `0F/82` | one source | OS only, V3 Pro, 2026-06-16 [OS USB_PROTOCOL:591-596](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L591-L596). QD uses it on V3 wired [QD device.py:225-228](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/public/py/qdrazer/device.py#L225-L228). No second V3 Pro proof |
| Brightness set/get | two sources, one real | OR [OR chromacommon:714-739](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L714-L739) [OR mouse_driver:2406-2407](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2406-L2407) [OR mouse_driver:2476-2477](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2476-L2477); OS probe all LEDs [OS USB_PROTOCOL:563](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L563); BH 0, 255, 0 read back [BH PHASE2:17](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L17) |
| Custom frame set | two sources, one real | OR [OR chromacommon:746-776](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L746-L776) [OR mouse_driver:3983-3984](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3983-L3984); OS [OS PERLED:15-27](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L15-L27); FD capture of the stream [FD protocol:48-49](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L48-L49) |
| Zone and effect list `0F/80`, `0F/81` | two sources, one real | RGB [RGB RazerController.cpp:1225-1268](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerController/RazerController.cpp#L1225-1268); UN read [UN PROTOCOL:75-76](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L75-L76) [UN PROTOCOL:209](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L209); FD captured `0F/80` [FD protocol:50](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L50) |

### Zones, storage, frames

| Fact | Detail | Source |
|---|---|---|
| Zones | `01` wheel, `04` logo, `0A` underglow | [OS USB_PROTOCOL:555-561](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L555-L561) |
| Writing LED `00` | OR and RGB write `00` for the whole mouse; BH's scan got failure on `0F/84` with `00`: **do not read LED 0** | [OR mouse_driver:2406-2407](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2406-L2407) [RGB RazerDevices.cpp:5053](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerDevices.cpp#L5053) [BH PHASE2:34](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L34) |
| Read per zone | read brightness and effect per zone `01`, `04`, `0A`; zones may differ | [OS USB_PROTOCOL:566](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L566) |
| Storage | `0` live only, `1` base profile, `2`..`5` stored banks. OR writes `1`, RGB writes `0` | [OS USB_PROTOCOL:563](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L563) [OS CRUD_SPEC:134-145](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROFILE_CRUD_SPEC.md#L134-L145) [RZ PROTOCOL:459-466](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L459-L466) [OR chromacommon:32-34](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L32-L34) [RGB RazerController.cpp:1426-1442](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerController/RazerController.cpp#L1426-1442) |
| Effect reply storage byte | reads `00` whatever was asked; match on LED and your own request | [OS USB_PROTOCOL:593](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L593) |
| Profile 1 is not always active | a write to a bank that is not active is invisible | [FD protocol:127-132](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L127-L132) |
| OR cannot set underglow | OR offers all (`00`), logo (`04`), wheel (`01`) | [OR mouse.py:1696-1722](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/mouse.py#L1696-L1722) |
| Matrix size | OR, RGB, UN: 1 x 13; OS: 14 cells with tail on `00AB` (**disagree**) | [OR mouse.py:1691-1700](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/mouse.py#L1691-L1700) [RGB RazerDevices.cpp:5054-5055](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerDevices.cpp#L5054-5055) [OS PERLED:11](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L11) |
| Cell order | OS: 0 logo, 1 wheel, 2.. underglow. RGB and UN: 0 wheel, 1 logo (**disagree**; verify by eye) | [OS PERLED:57-74](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L57-L74) [UN v3-pro.toml:1](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/devices/razer-basilisk-v3-pro.toml#L1) [UN v3-pro.toml:45](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/devices/razer-basilisk-v3-pro.toml#L45) |
| Frame pad byte | arg 4 must be 0 | [OS PERLED:26](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L26) |
| Frame persistence | lost on restart; cannot be read back | [OS PERLED:49-53](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L49-L53) |

Frame verdicts: cell count **sources disagree**; cell order **sources disagree**.

- OS says a frame shows without setting effect `08`; QD and RGB set it [OS PERLED:13](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V3_PRO_PERLED_UNDERGLOW.md#L13) [RGB RazerController.cpp:933-942](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerController/RazerController.cpp#L933-942). Set it once,
  not on every frame [UN v3-pro.toml:40](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/devices/razer-basilisk-v3-pro.toml#L40).
- RZ, 35K only: each live brightness/effect write stepped brightness down [RZ PROTOCOL:482-487](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L482-L487) [RZ PROTOCOL:509-521](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L509-L521). One source.
- A mouse restores stored lighting on wake, so live colours vanish (35K via dock, quoted by SK) [SK notes:623](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/docs/protocol-notes.md#L623).

## Other mice

OR picks family and id per model; RGB keeps its own table (matrix type, id, LED). RGB's mouse rows: 28 extended
`0x1F` LED 0, 19 extended `0x3F` backlight, 5 linear `0x3F`, a few others (counted from
[RGB RazerDevices.cpp:5046-5056](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerDevices.cpp#L5046-5056) and the rest of that file).

| OR group (static effect) | Family, id | Examples |
|---|---|---|
| 30 models | C, `0x1F` | Viper 8K, Naga X, Naga Pro, V3 family [OR mouse_driver:5306](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5306) |
| 23 models | C, `0x3F` | DeathAdder Elite, Lancehead [OR mouse_driver:5272](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5272) |
| 16 models (matrix call) | C, `0x1F`, LED 0 | Basilisk V3, Cobra Pro, V3 Pro [OR mouse_driver:1212-1213](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L1212-L1213) |
| 5 models | B, `0xFF` | Mamba, Mamba TE, Orochi Chroma [OR mouse_driver:5315](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5315) |
| 2 models | D, `0x3F` | Naga Chroma, Naga Hex V2 [OR mouse_driver:5245](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5245) |
| 9 models | A, `0x3F` | Abyssus V2, DeathAdder Chroma/3500/2013 [OR mouse_driver:5227](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L5227) |

Brightness read in OR: `0x1F` or `0x3F` extended, `0x3F`/`0xFF` legacy [OR mouse_driver:4370](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L4370) [OR mouse_driver:4404](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L4404) [OR mouse_driver:4431](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L4431) [OR mouse_driver:4450](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L4450).
Frame ids in OR include `0x80` (Mamba) and `0xFF` (Mamba TE) [OR mouse_driver:3946-4012](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3946-L4012).

Model differences with hardware notes (OS): Basilisk (2017) and Lancehead TE are family C with their own zone sets
[OS USB_PROTOCOL:983-984](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L983-L984) [OS USB_PROTOCOL:997-998](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L997-L998); Naga V2 Pro writes brightness at LED `00` but reads at `04` [OS USB_PROTOCOL:566](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L566); its lighting
reads fail while the link idles [OS USB_PROTOCOL:1054](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1054); Mouse Dock Pro answers only `0xFF`, reads brightness at LED `0F`
[OS USB_PROTOCOL:1158-1162](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1158-L1162). Verdict for each of these: one source.

## Keyboards

### OR's groups (backlight LED `05`)

| Group | Family | Transaction id | Examples | Brightness / frame lines |
|---|---|---|---|---|
| Old Chroma, Blades | B (effects, frame); A or `0E/04` (brightness) | `0xFF` | BlackWidow Chroma, DeathStalker Chroma | [OR kbd_driver:4341-4343](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4341-L4343) [OR kbd_driver:4777-4778](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4777-L4778) |
| BlackWidow Chroma V2, Orbweaver Chroma | B | `0x3F` | | [OR kbd_driver:2531-2532](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L2531-L2532) [OR kbd_driver:4728-4729](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4728-L4729) |
| 2018-2020 optical and Ornata | C | `0x3F` | Huntsman Mini/Elite/TE, BlackWidow V3, Ornata Chroma | [OR kbd_driver:4213-4214](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4213-L4214) [OR kbd_driver:4664-4665](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4664-L4665) |
| 2019 on, wired | C | `0x1F` | BlackWidow Elite, V3 Pro wired group, V4, V4 Pro, Huntsman V3 Pro, Tartarus V2/Pro | [OR kbd_driver:4241-4242](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4241-L4242) [OR kbd_driver:4704-4705](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4704-L4705) |
| Wireless (receiver) | C | `0x9F` | BlackWidow V3 Pro, DeathStalker V2 Pro | [OR kbd_driver:4259-4260](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4259-L4260) [OR kbd_driver:4716-4717](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4716-L4717) |
| Stealth/Ultimate 2012-14 | A | `0xFF` | | [OR kbd_driver:3057-3058](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L3057-L3058) [OR kbd_driver:4268-4269](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4268-L4269) |

The HID report index differs too: `01` default, `02` or `03` for many newer models [OR kbd_driver:345-412](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L345-L412). OS saw Huntsman
Mini answer on macOS through its 90-byte interface [OS USB_PROTOCOL:1016](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1016).

### Sizes, effects, storage

| Fact | Detail | Source |
|---|---|---|
| Matrix | BlackWidow Chroma and V3 6 x 22; Huntsman V2 6 x 22; Huntsman Mini 5 x 15; V4 Pro 8 x 23 | [OR keyboards.py:471-473](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/keyboards.py#L471-L473) [OR keyboards.py:1124-1127](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/keyboards.py#L1124-L1127) [OR keyboards.py:572-574](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/keyboards.py#L572-L574) [OR keyboards.py:1982-1985](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/keyboards.py#L1982-L1985) [OR keyboards.py:2192-2195](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/keyboards.py#L2192-L2195) |
| V4 Pro 75% | 6 x 18, underglow LEDs packed into spare cells | [UN v4-pro-75.toml:32-43](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/devices/razer-blackwidow-v4-pro-75.toml#L32-L43) [UN PROTOCOL:234-237](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L234-L237) |
| Frame B | `03/0B`, size `0x46`: `FF`, row, first col, last col, RGB.. | [OR chromacommon:450-472](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L450-L472) |
| Frame C | `0F/03`: 0, 0, row, first col, last col, RGB.. (size 5 + data or `0x47`) | [OR chromacommon:746-776](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L746-L776) |
| Matrix effects B | off `00`, wave `01`, reactive `02`, breathing `03`, spectrum `04`, custom `05`, static `06`, starlight `19`; no LED or storage byte | [OR common.h:68-77](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L68-L77) [OR chromacommon:208-396](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L208-L396) |
| Storage (C) | OR writes `1`; Huntsman V3 Pro group asks the active profile (`05/84`, `0x1F`) first | [OR kbd_driver:706-723](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L706-L723) [OR kbd_driver:2572](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L2572) |
| Read-back in OR | brightness only (and lamp states); no matrix effect read | [OR kbd_driver:4363](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4363) [OR mouse_driver:2463](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2463) |

### Keyboard verdicts

| Command | Model | Verdict | Sources |
|---|---|---|---|
| `0F/02` effects, `0F/04` brightness | Huntsman Mini | two sources, one real | OS write, read, restore with `0x1F` [OS USB_PROTOCOL:1008](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1008) [OS USB_PROTOCOL:1012-1013](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1012-L1013); OR uses `0x3F` [OR kbd_driver:4213-4214](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4213-L4214). Both ids answered [OS USB_PROTOCOL:1080](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1080) |
| `0F/02` effects, `0F/04` brightness | Tartarus Pro (LED `00` brightness = `05`) | two sources, one real | OS [OS USB_PROTOCOL:1029-1030](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1029-L1030); OR [OR kbd_driver:4190-4191](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4190-L4191) |
| `0F/02`, `0F/03` | BlackWidow V4 Pro 75% | two sources, one real | UN verified custom frame, wave; spectrum seen [UN PROTOCOL:73-74](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L73-L74) [UN PROTOCOL:212-214](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L212-L214); OR [OR kbd_driver:4704-4705](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4704-L4705) |
| Brightness get | BlackWidow V4 Pro 75% | two sources, one real | UN read 114 [UN PROTOCOL:77](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L77); OR [OR kbd_driver:4422-4423](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4422-L4423) |
| Family B (`03/0A`, `03/0B`) | any | one source | OR (RGB copies) [OR chromacommon:208-472](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L208-L472) |
| Family C with `0x9F` | wireless keyboards | one source | OR (RGB copies) [OR kbd_driver:4259-4260](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L4259-L4260) |
| `0F/82` effect read | keyboards | one source | OS "effect readback" for Huntsman Mini, Tartarus Pro [OS USB_PROTOCOL:1012](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1012) [OS USB_PROTOCOL:1029](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1029) |

Keyboard quirk (UN): the V4 Pro stops applying frames if replies are not read, and freezes if effect `08` is re-sent
[UN PROTOCOL:229-233](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L229-L233).

## What is ready, what is not, what is risky

**Ready to build (Basilisk V3 Pro):** brightness per zone with read-back; static and spectrum per zone; off, wave,
breathing after one visual check each. Use zones `01`, `04`, `0A`, id `0x1F`, and read `05/84` to choose the bank.
Effect read-back `0F/82` has one source: until a second, a write confirmed only by it should stay disabled
(rule H3, H5).

**Not ready:** reactive; custom frames (cell count and order disagree, no read-back, so no "confirmed" state);
onboard bank editing; other mice and keyboards without their own two sources; family B and D.

**Risky:**

- Never send `00/04` to "enable" lighting. RGB sends driver mode to some accessories [RGB RazerController.cpp:68-77](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/RazerController/RazerController/RazerController.cpp#L68-77); Linux
  `hid-razer` (GPL-2.0+) sends `00/04` with mode `02` to old BlackWidows ([linux hid-razer.c:28-42](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-razer.c#L28-L42)). Do not copy that. `01` is the bootloader [QD cmd_basic-en:40](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/cmd_basic-en.md#L40), `02` a test mode [OR chromacommon:16-32](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L16-L32).
  On Tartarus Pro OS says never send `03` [OS USB_PROTOCOL:1033](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1033).
- Never send `0F/05` (LED calibration, name only) [SK notes:765](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/docs/protocol-notes.md#L765), serial/edition writes, or pairing commands
  [OR chromacommon:1669-1705](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1669-L1705).
- `05/02`, `05/03`, `05/08` change stored profiles; do not send from lighting code [OS USB_PROTOCOL:738](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L738).
- Frame streaming beside other commands needs one lock per device; a stale reply can look like success
  [OS USB_PROTOCOL:73-79](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L73-L79).
- A wrong transaction id usually times out; do not loop over ids after a `03` failure [OS USB_PROTOCOL:63-67](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L63-L67).
- OpenRazer, OpenRGB or vendor software running together will overwrite colours and replies.

## Not checked

No hardware. Per-model tables were grouped by script from OR's case lists; only the lines cited were read by eye.
Model counts are from that script and may miss branches that call shared helpers. RGB's full device table and its
keyboard layouts were not compared row by row. BLE lighting, ARGB controllers, headsets, docks and mats are out of
scope.

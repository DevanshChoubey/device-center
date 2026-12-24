# Razer mouse settings: facts for DPI, polling, power and the scroll wheel

Facts only, in our own words. No code or text was copied. Model first in scope: Basilisk V3 Pro, `1532:00AA`
(cable) and `1532:00AB` (receiver). Read on 2026-12-23 from clones at the commits below. Nothing was sent to a
device. "Real" means the source itself says it was seen on hardware.

## Sources

| Key | Project, commit | Licence | Real hardware evidence | Depends on |
|---|---|---|---|---|
| OR | openrazer/openrazer `d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd` | GPL-2.0-or-later | none stated per command (counted as not real) | origin for most layouts |
| OS | gh123man/OpenSnek `9fc182bc7f5953020f9377523cdb5b2385e5149e` | Apache-2.0 | dated probes on V3 Pro, e.g. 2026-06-16 [OS PARITY:134](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/PARITY.md#L134) | says it builds on OR plus own tests [OS USB_PROTOCOL:3](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L3) |
| UN | justinthevoid/uncoil `18c6b69f1e46fe281d4c2f76e9995895bb795ba4` | GPL-3.0 | V3 Pro, 2026-10-07, write and read-back [UN PROTOCOL:91-96](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L91-L96) | layouts from OR [UN PROTOCOL:91](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L91); its checks are its own |
| BH | bhattyash32/razer-basilisk-v3-pro `67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4` (SHA-256 repo) | no licence file | V3 Pro receiver, 2026-12-05 [BH PHASE1:3](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE1.md#L3) [BH PHASE2:23-35](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L23-L35) | uses OS as reference; its checks are its own |
| LX | Lixian666/RazerBatteryMenu `72b4b81e3931630c53be8118240bd4d1a4d64364` | MIT | V3 Pro receiver, 2026-09-18 [LX VALIDATION:16-19](https://github.com/Lixian666/RazerBatteryMenu/blob/72b4b81e3931630c53be8118240bd4d1a4d64364/VALIDATION.md#L16-L19) | checked against OR; its test is its own |
| FD | freddirty/basilisk-profiler `3257c3ef68a580d80436da17bde7eb6b2c59ea0d` | GPL-2.0 | USB capture, V3 Pro on Mouse Dock Pro `00A4`, 2026-11-01 [FD protocol:5-6](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L5-L6) | own capture of vendor software traffic |
| QD | geezmolycos/razerqdhid `4363a8836ab970c712fa8f2a9dd530a7e7bc5011` | MIT | captures on Basilisk **V3 wired** [QD basic-en:4](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/basic-en.md#L4) | own; borrows report format from OR/RGB |
| SK | shreyk273/basilisk-v3-pro-ctl `8433475496d3fd418b6d4597f6ffc1c048ec2e87` | MIT | Basilisk **V3 Pro 35K** [SK razer.py:3](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/basiliskctl/razer.py#L3) | OR and others, then own tests |
| RZ | cemozkeser/rz3 `0d5ef35c30b68511a19b38b5d1b988039e28e13c` | MIT | **V3 Pro 35K**, dated [RZ PROTOCOL:3-8](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L3-L8) | own tests; also read vendor software modules and logs (see "Not used") |
| RB | tactical-snacks/razbaswin `f31b3d514b67649d4d84d36cba6a7609a77e46f7` | MIT | Basilisk **V3 wired** `0099` [RB PROTOCOL:5](https://github.com/tactical-snacks/razbaswin/blob/f31b3d514b67649d4d84d36cba6a7609a77e46f7/docs/PROTOCOL.md#L5) | OS plus own probes |

OpenRGB, libratbag (no Razer driver), Linux `hid-razer` (macro keys only) and OpenLinkHub give nothing for
these settings. BatteryInfo covers battery only.

**Not used as proof:** tables taken from vendor application code. RZ and UN also read vendor logs or modules;
only their on-device results are cited here.

**Since 2026-12-24** two separate sources are enough, on whatever model they saw it (`docs/input-id-audit.md`, "When something can be changed"). The verdicts below keep the
older, stricter wording; what each model can change now is in that file.

**Verdict rule.** "Two sources, one real" = two independent sources agree on class, id and layout, and one saw it
on a **V3 Pro** `00AA`/`00AB`. Evidence from sibling models (35K, V3 wired) is listed but does not count.

## Transport

| Item | Fact | Source |
|---|---|---|
| Report | 90-byte HID feature report, report id 0: status, transaction id, remaining (2), protocol, size, class, id, 80 arguments, XOR of bytes 2..87, 0 | [OR common.h:125-137](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L125-L137) |
| Get or set | id bit 7 set = get, clear = set | [OS USB_PROTOCOL:91-95](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L91-L95) |
| Status | 0 new, 1 busy, 2 ok, 3 fail, 4 no answer (mouse asleep), 5 not supported | [OR common.h:79-84](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L79-L84) |
| Transaction id on V3 Pro | `0x1F` for everything here; **except** low battery, where OR sends `0xFF` | [OR mouse_driver:2698](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2698) [OR mouse_driver:3759-3769](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3759-L3769) |
| Wait before reading | 31 ms on V3 Pro | [OR mouse_driver:62-63](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L62-L63) [OR mouse_driver:83](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L83) |
| Stale replies | a reply can belong to an earlier request: check class, id, size, checksum, and echoed selector bytes where they exist | [SK notes:75](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/docs/protocol-notes.md#L75) [UN PROTOCOL:59-60](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L59-L60) |

## Storage byte and profiles (read this first)

| Fact | Source |
|---|---|
| OR names the byte `0` NOSTORE and `1` VARSTORE (keep) | [OR common.h:32-34](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razercommon.h#L32-L34) |
| On the V3 Pro it is a profile number: `0` = live values, `1` = base profile, `2`..`5` = stored onboard banks | [FD protocol:30-36](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L30-L36) [OS CRUD_SPEC:134-145](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROFILE_CRUD_SPEC.md#L134-L145) [RZ PROTOCOL:459-466](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L459-L466) |
| Writing a bank that is not the active one has no visible effect | [FD protocol:127-132](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L127-L132) |
| So "VARSTORE" writes go to profile 1, **not** to whatever profile is active | [FD protocol:130](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L130) |
| Active profile: get `05/84` (reply arg 0), select `05/04` | [OS USB_PROTOCOL:630-656](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L630-L656) [FD protocol:131-132](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L131-L132) |
| Number of banks: OS table says 3 profiles, FD and OS probes see ids up to 5 (**disagree**) | [OS USB_PROTOCOL:968](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L968) [FD protocol:133](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L133) [OS USB_PROTOCOL:671-672](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L671-L672) |

## Summary for the V3 Pro

| Setting | Get | Set |
|---|---|---|
| Current DPI | two sources, one real | two sources, one real |
| DPI stages | two sources, one real | two sources, one real |
| Polling 125/500/1000 | two sources, one real | two sources, one real |
| Polling profile scope (`00/8E`, `00/0E`) | sources disagree | sources disagree |
| High polling (`00/C0`, `00/40`) | one source | one source |
| Sleep (idle) timer | two sources, one real | two sources, one real |
| Low battery threshold | sources disagree | sources disagree |
| Scroll wheel mode | two sources, one real | two sources, one real |
| Scroll acceleration | two sources, one real | two sources, one real (weak, see below) |
| Smart reel | two sources, one real | two sources, one real |
| Smart reel threshold, acceleration strength | one source | one source |

## DPI

| Field | Current DPI | Stages |
|---|---|---|
| Get class/id, size | `04/85`, 7 | `04/86`, `0x26` |
| Set class/id, size | `04/05`, 7 | `04/06`, `0x26` |
| Arguments | storage, X (2, big-endian), Y (2), 0, 0 | storage, active stage, count, then per stage: number, X (2), Y (2), 0, 0 |
| Range | 100..30000 on V3 Pro (OR's wire clamp 100..50000 is for all models) | 1..5 stages |
| Reply | same layout; X at args 1-2, Y at 3-4 | same layout |
| Storage used | OR: get with 0, set with 1 on this model; UN: 0 | 1 (OR); 0..5 readable (OS) |
| Kept by mouse | 0: until DPI button or power cycle; 1..5: stored | stored per bank |

| Command | Verdict | Sources |
|---|---|---|
| Get DPI | two sources, one real | OR [OR chromacommon:1234-1241](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1234-L1241) [OR mouse_driver:2862-2863](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2862-L2863); OS real [OS USB_PROTOCOL:345-364](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L345-L364); LX real [LX VALIDATION:17](https://github.com/Lixian666/RazerBatteryMenu/blob/72b4b81e3931630c53be8118240bd4d1a4d64364/VALIDATION.md#L17) |
| Set DPI | two sources, one real | OR [OR chromacommon:1211-1229](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1211-L1229) [OR mouse.py:1724](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/daemon/openrazer_daemon/hardware/mouse.py#L1724); LX 800/1600 read back [LX VALIDATION:18](https://github.com/Lixian666/RazerBatteryMenu/blob/72b4b81e3931630c53be8118240bd4d1a4d64364/VALIDATION.md#L18); BH [BH PHASE2:9](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L9); UN [UN PROTOCOL:91-93](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L91-L93) |
| Get stages | two sources, one real | OR [OR chromacommon:1317-1324](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1317-L1324) [OR mouse_driver:3391](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3391); OS real [OS USB_PROTOCOL:376-391](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L376-L391) [OS USB_PROTOCOL:407-410](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L407-L410); BH [BH PHASE2:27](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L27) |
| Set stages | two sources, one real | OR [OR chromacommon:1281-1312](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1281-L1312) [OR mouse_driver:3269](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3269); UN [UN PROTOCOL:92-93](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L92-L93); BH [BH PHASE2:11](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L11); FD capture [FD protocol:42](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L42) |

Details that matter:

- **Stage numbering.** OR writes stage numbers from 0 [OR chromacommon:1292-1294](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1292-L1294). FD saw written numbers from 0 but read-back numbers
  from 1, with active from 1 [FD protocol:42-43](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L42-L43). OS calls them usually 1-based and says to treat the active value as a
  token matched against the numbers read [OS USB_PROTOCOL:385](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L385) [OS USB_PROTOCOL:403](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L403). UN: active 1-based, records 0-based [UN PROTOCOL:102](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L102).
  Read the table first and keep its numbers.
- Stored banks on V3 Pro refused a write with a count below 5 in one probe; OS pads to five rows [OS USB_PROTOCOL:412](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L412).
- A passive input report `05 02 X X Y Y` announces DPI button changes; it is host dependent [OS USB_PROTOCOL:416-444](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L416-L444) [FD protocol:147-149](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L147-L149).
- **Which models:** OR gives `dpi` to practically all mice and stages to most; older mice use a one-byte form
  (`04/01`, `04/81`) with `0xFF` [OR chromacommon:1246-1265](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1246-L1265).

## Polling rate

| Field | Classic | High rate |
|---|---|---|
| Get | `00/85`, size 1, reply arg 0 | `00/C0`, size 1, reply arg 1 |
| Set | `00/05`, size 1, arg = code | `00/40`, size 2: arg0 = 0 or 1, arg1 = code |
| Codes | `01`=1000, `02`=500, `08`=125 Hz | `01`=8000, `02`=4000, `04`=2000, `08`=1000, `10`=500, `20`=250, `40`=125 Hz |
| Storage byte | none | arg0 meaning unknown; OR sends some models both 0 and 1 |

| Command | Verdict | Sources |
|---|---|---|
| Classic get/set on V3 Pro | two sources, one real | OR [OR chromacommon:1092-1124](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1092-L1124) [OR mouse_driver:2033-2034](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2033-L2034) [OR mouse_driver:2255](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2255); OS real [OS PARITY:117](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/PARITY.md#L117); LX 500 then 1000 read back [LX VALIDATION:19](https://github.com/Lixian666/RazerBatteryMenu/blob/72b4b81e3931630c53be8118240bd4d1a4d64364/VALIDATION.md#L19); BH [BH PHASE2:13](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L13); UN [UN PROTOCOL:93-94](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L93-L94) |
| Per-profile `00/8E` get, `00/0E` set (`profile, code`) | sources disagree | QD (V3 wired; arg is the interval in ms) [QD device.py:75-78](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/public/py/qdrazer/device.py#L75-L78) [QD cmd_basic-en:126](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/cmd_basic-en.md#L126); RZ (35K) says `00/85` and `00/05` only touch the active profile [RZ PROTOCOL:382-389](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L382-L389); RB (V3 wired) says polling is global [RB PROTOCOL:56](https://github.com/tactical-snacks/razbaswin/blob/f31b3d514b67649d4d84d36cba6a7609a77e46f7/docs/PROTOCOL.md#L56) |
| High rate `00/C0`, `00/40` | one source | OR only, and not for `00AA`/`00AB`: HyperPolling dongle `00B3` and other mice [OR chromacommon:1138-1186](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1138-L1186) [OR mouse_driver:2269](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2269) |

- RZ's "value accepted but not applied" warning: the 35K answered ok to any id on `00/0E` [RZ PROTOCOL:135-142](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L135-L142). Always read back.
- FD saw `00/C0` answered `[store, 08]` through the dock, meaning not identified [FD protocol:54](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md#L54).
- RZ's "high rate unsupported on 35K" used class `02`, not `00`, so it says nothing about `00/C0` [RZ PROTOCOL:400-409](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L400-L409).
- **Which models (high rate, OR):** Viper 8K, Viper Mini SE, DeathAdder V3, V3 Pro (one alt id), V4 Pro, Viper V3 Pro
  wireless, Viper V4 Pro, HyperPolling dongle [OR mouse_driver:2269](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2269).

## Sleep (idle) timer

| Field | Fact |
|---|---|
| Get / set | `07/83` / `07/03`, size 2 |
| Argument | seconds, big-endian |
| Range | OR clamps 60..900 [OR chromacommon:1341-1352](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1341-L1352); RZ (35K) says the mouse stores 10..65535 [RZ PROTOCOL:496](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L496). Use 60..900 |
| Storage | no storage byte; one value for the device, not per profile [OS CRUD_SPEC:430](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROFILE_CRUD_SPEC.md#L430) |
| Default seen | 300 s [BH PHASE2:29](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L29) |

| Command | Verdict | Sources |
|---|---|---|
| Get | two sources, one real | OR [OR chromacommon:1329-1332](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1329-L1332) [OR mouse_driver:3524](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3524); BH real [BH PHASE2:29](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L29); UN "reads sensibly" [UN PROTOCOL:94-95](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L94-L95) |
| Set | two sources, one real | OR [OR mouse_driver:3635](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3635); BH 300, 360, 300 read back [BH PHASE2:15](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L15) |

**Which models (OR):** most wireless mice (e.g. Basilisk V3 Pro and 35K, Basilisk Ultimate, Naga Pro, Naga V2 Pro,
Viper V2/V3 Pro, DeathAdder V2/V3 Pro, Cobra Pro, the HyperPolling dongle) [OR mouse_driver:6874-6875](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L6874-L6875) [OR mouse_driver:7596-7597](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L7596-L7597).

## Low battery threshold

| Field | Fact |
|---|---|
| Get / set | `07/81` / `07/01`, size 1 |
| Argument | one byte, share of 255 (`0x0C` ~5 %, `0x26` ~15 %, `0x3F` ~25 %) [OR chromacommon:1362-1379](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1362-L1379) |
| Transaction id | OR `0xFF` on V3 Pro [OR mouse_driver:3759-3769](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3759-L3769) [OR mouse_driver:3879](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3879); OS documents `0x1F` [OS USB_PROTOCOL:500-512](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L500-L512) |
| Storage | no storage byte; device-wide [OS CRUD_SPEC:431](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROFILE_CRUD_SPEC.md#L431) |

| Command | Verdict | Sources |
|---|---|---|
| Get | sources disagree | UN read `0x4C` (30 %) on a wired V3 Pro, outside OR's range, and keeps writes off [UN PROTOCOL:109](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L109); RZ (35K) says it stores percent 5..100 as is [RZ PROTOCOL:494](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L494); BH read `07/82`, another register [BH PHASE2:30](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L30) |
| Set | sources disagree | as above; no V3 Pro write and read-back found |

`07/82` is not the threshold: OR uses it for dock brightness [OR chromacommon:1191-1206](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1191-L1206), RZ for the LED brightness cap on
battery [RZ PROTOCOL:495](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L495). BH's `0x55` (85) matches RZ's default [BH PHASE2:30](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L30).

## Scroll wheel: mode, acceleration, smart reel

All have size 2: argument 0 = storage (profile), argument 1 = value. The reply carries the value in argument 1.

| Setting | Get | Set | Values |
|---|---|---|---|
| Mode | `02/94` | `02/14` | 0 tactile, 1 free spin (RZ: 35K also has 2, "micro tactile" [RZ PROTOCOL:428](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L428)) |
| Acceleration | `02/96` | `02/16` | 0 off, 1 on |
| Smart reel (auto free spin on a fast flick) | `02/97` | `02/17` | 0 off, 1 on |

Storage: OR always sends 1 [OR chromacommon:1558-1637](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1558-L1637). Kept in the mouse, per profile bank by OS and QD [OS CRUD_SPEC:420-429](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROFILE_CRUD_SPEC.md#L420-L429)
[QD device.py:54-68](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/public/py/qdrazer/device.py#L54-L68); RZ says device-wide on the 35K [RZ PROTOCOL:540-542](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L540-L542) (**disagree** on scope).

| Command | Verdict | Sources |
|---|---|---|
| Mode get/set | two sources, one real | OR [OR mouse_driver:2970-2971](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2970-L2971) [OR mouse_driver:2992-2993](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2992-L2993); UN wrote, read back and felt it [UN PROTOCOL:117-119](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L117-L119); BH read [BH PHASE2:31](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L31) |
| Acceleration get | two sources, one real | OR [OR chromacommon:1600-1607](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1600-L1607); BH read [BH PHASE2:32](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L32); UN read [UN PROTOCOL:119](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L119) |
| Acceleration set | two sources, one real | OR [OR chromacommon:1587-1595](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1587-L1595) [OR mouse_driver:3018-3019](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3018-L3019); FD capture shows vendor software sending `02/16` `[1,0]` to a V3 Pro [FD session1:18](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/data/session1/session1_cmds.txt#L18). FD did not name it; no V3 Pro write and read-back. RB did one on V3 wired [RB PROTOCOL:137](https://github.com/tactical-snacks/razbaswin/blob/f31b3d514b67649d4d84d36cba6a7609a77e46f7/docs/PROTOCOL.md#L137) |
| Smart reel get/set | two sources, one real | OR [OR chromacommon:1617-1637](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1617-L1637) [OR mouse_driver:3066-3067](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L3066-L3067); BH on, off, on read back [BH PHASE2:19](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE2.md#L19); UN [UN PROTOCOL:117-119](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L117-L119) |
| Smart reel threshold `02/A3`/`02/23`, acceleration strength `02/A2`/`02/22`, level 0..4 | one source | nothing for V3 Pro. 35K only: RZ [RZ PROTOCOL:430-443](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L430-L443), SK [SK notes:498-500](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/docs/protocol-notes.md#L498-L500) |

- A button bound to the scroll mode function makes the 35K ignore smart reel [RZ PROTOCOL:438-439](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L438-L439).
- **Which models (OR, all three):** Basilisk V3, V3 35K, V3 Pro, V3 Pro 35K, Phantom Green [OR mouse_driver:6808-6813](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L6808-L6813)
  [OR mouse_driver:6841-6846](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L6841-L6846) [OR mouse_driver:6880-6885](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L6880-L6885). OS: not supported on V3 X HyperSpeed [OS PARITY:82](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/PARITY.md#L82) [OS USB_PROTOCOL:1050](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L1050) (Naga V2 Pro:
  mode unsupported, acceleration answers).

## What is ready, what is not, what is risky

**Ready to build (V3 Pro, write then read back):** current DPI; DPI stages (keep the stage numbers you read);
polling 125/500/1000; sleep timer 60..900 s; scroll mode; smart reel; scroll acceleration (read now, enable
writing after one read-back on hardware). Each new write needs a reviewed allowlist change; idle time `07/03`
is on our never-sent list today.

**Not ready:** low battery threshold (keep it `Unsupported`/disabled); high polling; per-profile polling; reel
threshold and acceleration strength; other models without their own evidence; onboard bank editing.

**Risky:**

- Never send `00/04` (device mode). `01` is the bootloader [QD cmd_basic-en:40](https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/cmd_basic-en.md#L40), `02` a factory test mode [OR chromacommon:16-32](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L16-L32), `03`
  stops normal button behaviour. Reading `00/84` is harmless.
- Never send: serial number write `00/02`, edition or reset writes `00/06`, `00/0B`; pairing `00/41`, `00/42`,
  `00/46` [OR chromacommon:1669-1705](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1669-L1705); calibration `0B/..`; charge limit `07/12`, `07/14`. The non-pairing ids are only names
  from a vendor-derived table, quoted by SK [SK notes:742-770](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/docs/protocol-notes.md#L742-L770): keep them denied.
- Never send without a separate design: macro flash `06/..` (format, delete), profile create/delete/metadata
  `05/02`, `05/03`, `05/08`: a partial metadata write damaged a V3 Pro profile [OS USB_PROTOCOL:738](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L738).
- A DPI, scroll or polling write can hit a bank that is not active, so the read-back is right but the mouse does
  not change. Read `05/84` first.
- Vendor software or OpenRazer running at the same time can overwrite settings or answer in our place.
- **Outside this task, affects shipped battery code if 35K is added:** RZ says `07/84` is a sleep duration, not
  charging, on the 35K [RZ PROTOCOL:502-507](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L502-L507). OR and SK read it as charging [OR chromacommon:1062-1070](https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#L1062-L1070) [SK razer.py:160-161](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/basiliskctl/razer.py#L160-L161). For 35K:
  sources disagree. Today we ship only `00AA`/`00AB`.

## Not checked

No hardware here. Cable `00AA` alone for sleep and scroll (BH used the receiver; UN verified "Basilisk V3 Pro",
file says wired or dongle). Persistence after a power cycle for every setting except where stated. Older mice's
DPI layouts. The OpenRazer wiki and issue tracker.

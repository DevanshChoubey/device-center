# Corsair wireless mice and keyboards on USB

Research notes, facts only, in our own words. Read 2026-12-23. Vendor id `1B1C`. Nothing here was run on hardware by us.


**Newer than the rest (2026-12-24):** with the owner's new rule the Nightsword RGB can also have more or fewer DPI stages, and nothing else opened:
the wireless devices refuse a change unless they are switched to software mode, which is not done. See `docs/input-id-audit.md`.

## How to read this

- Status per model, exactly one of **two sources, one real** (two independent origins agree, at least one seen on real hardware), **one source**, **sources disagree**.
- A project built on another is the same source. Its hardware reading counts as the "real" part, not as a second source.
- "one source" is also used where two codebases agree but no real-hardware record exists for that model. The note says so.

## Sources

| Key | Project | Licence | Independent? |
|---|---|---|---|
| ckb-next | ckb-next/ckb-next `e22eaf2f` | GPL-2.0 | yes (calls the protocol "Bragi") |
| OpenLinkHub | jurkovic-nikola/OpenLinkHub `b0c181ed` | GPL-3.0 | yes: no derivation notice from ckb-next found. README says most devices are tested on hardware, not which |
| SabreBat | Evilchuck666/SabreBat `e44e4f9c` | GPL-3.0 | yes: from watching the receiver's answers |
| HaloBattery | HeyOkay/HaloBattery `ee15d11b` | GPL-3.0 (+ an added permission) | no: names ckb-next and OpenLinkHub; has user reports with frames |
| OpenMouse | OpenMouse-Project/mouse-protocol `da38edb5` | AGPL-3.0 | no for property ids (names ckb-next, OpenRGB, OpenLinkHub); own captures and probes |
| krisgfx9/WDBM | krisgfx9/Wireless-Device-Battery-Monitor `c745b8f8` | GPL-3.0 | no: names ckb-next and OpenRGB |

## Three protocols

| Name | Which devices | Report |
|---|---|---|
| Bragi | most wireless models since about 2020 | output report id 0, `TT 02 PP` |
| NXP (older) | Dark Core RGB, Dark Core SE, K63 Wireless | `0E 50`, 64 bytes |
| Compx | Sabre v2 Pro | report id `08`, 17 bytes |

## Bragi: battery and charging

Vendor collection usage page `FF42`, usage 1 (interface 1 on most receivers, 2 on some cabled keyboards). 64-byte report behind id 0. Exceptions: 128 bytes (Scimitar RGB Elite), 512 (Sabre v3 receiver), 1024 (some keyboards).

| | Value |
|---|---|
| Request | `00, TT, 02, PP, 00..` `TT` = `08` receiver or cabled device, `09` = first paired device (`08` + slot) |
| `PP` | `0F` level, `10` charge state, `12` product id, `36` (receiver) slot bitmap |
| Answer | `SS 02 ST v0 v1 ..`: slot, command, status (0 ok, 5 unsupported), value LE. The property is **not** echoed |
| Level | tenths of a percent, 0..1000 |
| Charge state | 1 charging, 2 on battery, 3 full |
| Device off | the slot does not answer |
| Mode change needed | **no**, for reading (see below) |

Sources: [ckb-next bragi_common.c 6-19](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_common.c#L6-L19), [ckb-next bragi_proto.h 43-44](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L43-L44), [ckb-next device_bragi.c 316-325](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/device_bragi.c#L316-L325), [ckb-next structures.h 371-374](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/structures.h#L371-L374), [OpenLinkHub slipstream.go 1198-1207](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstream/slipstream.go#L1198-L1207), [OpenMouse bragi.ts 21-22](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/corsair/bragi.ts#L21-L22), [HaloBattery protocols.md 630](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L630).

**Newer "v2" receivers** (Slipstream v2 `2B1B`, Sabre v3): `00, EP, 01, 01, 02, PP`; `EP` 1 = paired device through the receiver, 0 = the device on its cable (`00 00 01 00 02 PP`). Answer has status at byte 4 and value from byte 5. [OpenLinkHub slipstreamV2.go 1091-1093](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstreamV2/slipstreamV2.go#L1091-L1093), [OpenLinkHub slipstreamV2.go 813](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstreamV2/slipstreamV2.go#L813), [HaloBattery protocols.md 2263](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L2263).

### Does reading need software mode?

Mode is property `03`: 1 hardware, 2 software (set: `TT 01 03 00 02`).
- No: a cabled Ironclaw RGB Wireless with iCUE closed answered reads, battery included, and only **writes** were refused in hardware mode ([OpenMouse README.md 24-30](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L24-L30)). A cabled Scimitar Elite Wireless SE answered `0F` and `10` on Linux without iCUE ([OpenMouse properties.hex 1-12](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-scimitar-elite-wireless-se/properties.hex#L1-L12)). HaloBattery sends no mode write and users confirmed levels ([HaloBattery protocols.md 2244](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L2244)).
- Others switch anyway: ckb-next switches to software before reading properties at start-up and back after ([ckb-next device_bragi.c 152-161](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/device_bragi.c#L152-L161)); OpenLinkHub switches and stays ([OpenLinkHub slipstream.go 157](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstream/slipstream.go#L157)).
- **We must not switch.** In software mode the device stops behaving as set on board. Not yet seen: a receiver on Linux with no vendor software ever having run.

### Traps

- The answer does not name the property, and another program (iCUE, SignalRGB, ckb-next) shares the channel: [HaloBattery protocols.md 610](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L610). One owner of the device at a time; ask twice.
- Receivers send their own notices on the same pipe; accept only the exact shape.
- Ironclaw RGB Wireless is reported to say 100 % on its cable whatever the charge (third-hand, not checked): [HaloBattery protocols.md 633](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L633).
- A level of 0 is treated as no reading by OpenLinkHub ([OpenLinkHub slipstream.go 1205-1207](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstream/slipstream.go#L1205-L1207)).

### Status per model (battery level)

| Model | Ids (receiver / cable) | Status | Evidence |
|---|---|---|---|
| Dark Core RGB Pro SE | 1B7F / 1B7E | receiver: **two sources, one real**; cable: **one source** (no hardware record). No charge state seen on receiver | ckb-next [ckb-next usb.h 171-172](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L171-L172); OpenLinkHub [OpenLinkHub devices.go 913](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L913); capture and confirmation [HaloBattery protocols.md 610](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L610) |
| M65 RGB Ultra Wireless | 1BA6 / 1BB5 | receiver: **two sources, one real**; cable: **one source** | ckb-next lists 1BA6 as generic receiver [ckb-next usb.h 188](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L188); OpenLinkHub [OpenLinkHub devices.go 887](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L887), [OpenLinkHub devices.go 914](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L914); user: 83-84 % vs iCUE 85 % [HaloBattery protocols.md 622](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L622) |
| M75 Wireless | 1BDC | **one source** | OpenLinkHub [OpenLinkHub devices.go 912](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L912); user confirmation [HaloBattery protocols.md 610](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L610). `1BDC` is a shared receiver: an Ironclaw was seen behind it ([OpenMouse README.md 5-6](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L5-L6)) |
| Scimitar Elite Wireless SE | 2B00 / 2B22 | **one source** | OpenLinkHub [OpenLinkHub devices.go 915](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L915); real: user 65 % and charging [HaloBattery protocols.md 612](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L612); probe on 2B22 = 78.0 %, charging [OpenMouse properties.hex 9-12](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-scimitar-elite-wireless-se/properties.hex#L9-L12) |
| Ironclaw RGB Wireless | 1B66 / 1B4C | cable: **two sources, one real**; receiver 1B66: **one source** | ckb-next [ckb-next usb.h 167-168](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L167-L168); OpenLinkHub [OpenLinkHub devices.go 868](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L868); cable read seen [OpenMouse README.md 26-28](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L26-L28) |
| Harpoon RGB Wireless | 1B65 / 1B5E | **one source** (two codebases, no hardware record) | [ckb-next usb.h 175-176](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L175-L176), [OpenLinkHub devices.go 918](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L918) |
| Dark Core RGB Pro | 1B81 / 1B80 | **one source** (same) | [ckb-next usb.h 169-170](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L169-L170), [OpenLinkHub devices.go 922](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L922) |
| Sabre v3 Pro | 2B42 / 2B43 | **one source** | OpenLinkHub [OpenLinkHub sabrev3proW.go 155-156](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/sabrev3proW/sabrev3proW.go#L155-L156); user frames 94 % and 97 % [HaloBattery protocols.md 2244](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L2244) |
| Katar Pro, Sabre RGB Pro, M75 Air, M55, Nightsabre, Nightsword v2, Darkstar, Harpoon v2, Ironclaw SE Wireless | various | **one source** | OpenLinkHub list only [OpenLinkHub devices.go 864-905](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L864-L905). Katar Pro Wireless runs on AA cells |
| Keyboard: VANGUARD 96 Wireless | 2B1B / 2B0F | **one source** | OpenLinkHub [OpenLinkHub devices.go 861](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L861); real: 18 % via receiver, 100 % on cable, charging [HaloBattery protocols.md 2263](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L2263) |
| Keyboard: K57 RGB Wireless | 1B62 / 1B6E | **one source** (two codebases, no hardware record) | [ckb-next usb.h 51-52](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L51-L52), [OpenLinkHub devices.go 827](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L827) |
| Keyboards: K65 Plus, K70 Core TKL, K70 Pro TKL / Mini, K100 Air, MAKR 75, VANGUARD 99 Air | various | **one source** | [OpenLinkHub devices.go 808-863](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L808-L863). No hardware record found |

Charging state: same status as the level only where the evidence shows it (M65 via cable, Sabre v3, VANGUARD 96, Scimitar SE: **one source** each as an independent origin); elsewhere not seen.

**Owner decision:** if another project's capture counts as the second source (rule H2 wording), M75, Scimitar SE, Sabre v3 and VANGUARD 96 move to two sources, one real.

## Older NXP devices

Request `0E 50`; answer byte 4 = level step 0..4, byte 5 = state (offsets without a report id). Whether the read works without software mode is **not established**.

| Model | Ids | Status | Detail |
|---|---|---|---|
| Dark Core RGB SE ([OpenLinkHub devices.go 867](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L867), [OpenLinkHub devices.go 929](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L929)) | 1B4B / 1B51 | level: **sources disagree** | ckb-next maps steps to 0, 15, 30, 50, 100 % ([ckb-next device.c 261-290](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/device.c#L261-L290)); OpenLinkHub to 0, 25, 50, 75, 100 % ([OpenLinkHub darkcorergbseW.go 461-498](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/darkcorergbseW/darkcorergbseW.go#L461-L498)), and records one real frame ([OpenLinkHub darkcorergbseW.go 482](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/darkcorergbseW/darkcorergbseW.go#L482)) |
| Dark Core RGB (not SE), K63 Wireless | 1B35/1B64; 1B45, 1B50, 1B8C, 1B8F | **one source** | ckb-next marks them experimental ([ckb-next usb.h 62-65](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L62-L65), [ckb-next usb.h 160-161](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.h#L160-L161)) |

Never show a percentage here: it is five steps of unclear size. ckb-next's state mapping: raw 1 = on battery, 2 = charging, 3 = full.

## Compx: Sabre v2 Pro

Receiver `2B2A`, vendor interface 1, report id `08`, 17 bytes. Request `08 04 00 .. 00 49` (last byte = `0x55` minus the sum). Answer echoes `08 04`; byte 2 status (0 ok), byte 6 percent, byte 7 = 1 with the cable in, bytes 8-9 millivolts BE. Asleep or off: no answer. No mode change. The mouse has no USB device of its own on the cable there.
[SabreBat device.py 25-33](https://github.com/Evilchuck666/SabreBat/blob/e44e4f9c4d6b6ec85bdc4521aafad708b740cb5b/src/sabrebat/device.py#L25-L33), [SabreBat device.py 73-78](https://github.com/Evilchuck666/SabreBat/blob/e44e4f9c4d6b6ec85bdc4521aafad708b740cb5b/src/sabrebat/device.py#L73-L78), [SabreBat TECHNICAL_GUIDE.md 27-61](https://github.com/Evilchuck666/SabreBat/blob/e44e4f9c4d6b6ec85bdc4521aafad708b740cb5b/TECHNICAL_GUIDE.md?plain=1#L27-L61).

| Item | Status | Sources |
|---|---|---|
| Level, 2B2A | **two sources, one real** | SabreBat (real: cable in and out, 95 %); OpenLinkHub sends the same request and reads byte 6 ([OpenLinkHub sabrev2prodongle.go 404-411](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/sabrev2prodongle/sabrev2prodongle.go#L404-L411)) |
| Charging flag (byte 7) | **one source** | SabreBat |
| Online check `08 03 .. 4A` | **two sources, one real** | [OpenLinkHub sabrev2prodongle.go 385-397](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/sabrev2prodongle/sabrev2prodongle.go#L385-L397), [SabreBat TECHNICAL_GUIDE.md 57-61](https://github.com/Evilchuck666/SabreBat/blob/e44e4f9c4d6b6ec85bdc4521aafad708b740cb5b/TECHNICAL_GUIDE.md?plain=1#L57-L61) |
| Other ids: MG/CF receivers 2B34/2B35, cables 2B28/2B29/2B25 | **one source** | [OpenLinkHub devices.go 919-921](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/devices.go#L919-L921), [HaloBattery protocols.md 1376-1377](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L1376-L1377) |

## Settings (writes)

All Bragi writes are `TT 01 PP 00 value(LE)`. Software mode is needed (hardware mode answered status 3 on the tested mouse, [OpenMouse README.md 29-30](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L29-L30)). The owner subsequently approved a temporary mode switch only on the cabled Ironclaw RGB Wireless, for brightness and the profile 1 DPI stage. Other mouse paths stay read only. [Current Ironclaw audit](../../input-id-audit.md#cabled-settings).

| Setting | Property | Status | Sources |
|---|---|---|---|
| Polling rate | `01` (1..4 = 125..1000 Hz; higher codes up to 7 = 8000) | **two sources, one real** | [ckb-next bragi_proto.h 50-54](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L50-L54), [OpenLinkHub slipstreamV2.go 133-139](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstreamV2/slipstreamV2.go#L133-L139); reads seen on wired mice [OpenMouse README.md 26-28](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L26-L28) |
| DPI X / Y | `21` / `22` | **two sources, one real** (Ironclaw: iCUE capture) | [ckb-next bragi_proto.h 25-28](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L25-L28), [OpenLinkHub m65rgbultraWU.go 165-168](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/m65rgbultraWU/m65rgbultraWU.go#L165-L168), capture [OpenMouse README.md 13](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L13) |
| Brightness | `02` | **two sources, one real** (wired) | [ckb-next bragi_proto.h 18](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L18), [OpenLinkHub k65plusWU.go 134](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/k65plusWU/k65plusWU.go#L134); read seen [OpenMouse README.md 26-28](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L26-L28) |
| Sleep timer | `37` then `0E`, 4 bytes, milliseconds | **one source** | [OpenLinkHub scimitarSEWU.go 144](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/scimitarSEWU/scimitarSEWU.go#L144), [OpenLinkHub scimitarSEWU.go 1630](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/scimitarSEWU/scimitarSEWU.go#L1630) |
| Lighting | open handle `0D`, write `06`/`07`, close `05` | **two sources, one real** for the framing; layouts differ per model | [ckb-next bragi_proto.h 6-14](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L6-L14), [OpenMouse bragi.ts 36-45](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/corsair/bragi.ts#L36-L45) |

Onboard saves write profile files through the same handle commands; they are persistent.

## Dangerous commands: never send

| Command | What it does | Status | Source |
|---|---|---|---|
| Bragi `01 03 00 02` / `01` | switches software / hardware mode | **two sources, one real** | [ckb-next bragi_proto.h 46-48](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L46-L48), [OpenLinkHub slipstream.go 93](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstream/slipstream.go#L93), [OpenMouse README.md 29-30](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L29-L30) |
| Bragi open/write on resources `05`, `06` | overwrites pairing id and key (unpairs) | **one source** | [ckb-next device_bragi.c 333-348](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/device_bragi.c#L333-L348), [ckb-next bragi_proto.h 66-67](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L66-L67) |
| Bragi `06`, `07`, `0D` | write to device memory | **two sources, one real** | [ckb-next bragi_proto.h 8-14](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h#L8-L14), iCUE save capture [OpenMouse README.md 14](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L14) |
| v2 `1B 01` | "login" sent by OpenLinkHub; effect unknown | **one source** | [OpenLinkHub slipstreamV2.go 91](https://github.com/jurkovic-nikola/OpenLinkHub/blob/b0c181ed55e6ea3d2bb26f48ca3fa4103f04bdf7/src/devices/slipstreamV2/slipstreamV2.go#L91) |
| NXP `07 02 aa` | reboot to bootloader | **one source** | [ckb-next nxp_proto.h 31-35](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/nxp_proto.h#L31-L35) |
| NXP `07 02 ..`, `07 0C`, `07 0D` | reset, firmware start and data | **one source** | [ckb-next nxp_proto.h 12-17](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/nxp_proto.h#L12-L17) |
| Compx `07`, `09` | write settings memory, factory reset | **one source** (stated as likely, by family) | [SabreBat TECHNICAL_GUIDE.md 57-61](https://github.com/Evilchuck666/SabreBat/blob/e44e4f9c4d6b6ec85bdc4521aafad708b740cb5b/TECHNICAL_GUIDE.md?plain=1#L57-L61) |

Allowlist only: Bragi `02` with `0F`, `10`, `12`, `36`; v2 the same gets; NXP `0E 50`; Compx `04` (and `03`). ckb-next's `12` keep-alive is not a read and is only for software mode ([ckb-next device_bragi.c 17-36](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/device_bragi.c#L17-L36)).

Bragi firmware update commands: none found; ckb-next turns firmware update off for these devices ([ckb-next usb.c 449-451](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/usb.c#L449-L451)).

## Ready, not ready, risky

**Ready to build (battery, read only)**
- Sabre v2 Pro `2B2A`: level.
- Bragi level through receivers 1B7F (Dark Core RGB Pro SE) and 1BA6 (M65 RGB Ultra, slot 1).
- Ironclaw RGB Wireless on cable 1B4C can report 100% regardless of charge. The cabled settings omit its battery reading.

**Not ready**
- M75, Scimitar SE, Sabre v3, VANGUARD 96 (one origin each; see owner decision).
- All other keyboards and mice listed as one source; Dark Core SE (disagreement).
- Charging state, except as a later capture shows. All settings writes.

**Risky**
- Answers do not name the property; a concurrent program can give a wrong value.
- Slots on shared receivers can hold any device: read `12` before naming one; do not trust the receiver's USB id.
- No one has shown a read on a Linux receiver that never saw vendor software. Capture that first.
- Mode switching changes how buttons work; do not copy the start-up of ckb-next or OpenLinkHub.
- Not checked: Bluetooth, headsets, mouse pads; OpenRGB was not used as a fact source.

## Settings without software mode (searched again 2026-12-23)

**Result: every Bragi setting is read only for us.**

**Correction of 2026-12-24:** this said that no source shows a write that a device took in hardware mode and then reported. One does:
the wired Scimitar RGB Elite (`1BE3`) took its report rate, DPI and brightness and gave them back
(OpenMouse `da38edb5`, `captures/corsair-scimitar-rgb-elite/README.md` L26-40). Its commands are on `NEVER_SENT`; the owner is asked
([unblock.md](../unblock.md)). For every other Bragi device the sentence still stands.

| Source | What it says |
|---|---|
| [OpenMouse README.md 29-30](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L29-L30) | Ironclaw RGB Wireless, on its cable: hardware mode refuses every set (status 3). Real |
| [OpenMouse sweeps.txt 7-44](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-scimitar-elite-wireless-se/sweeps.txt?plain=1) | Scimitar Elite Wireless SE, cable and receiver, hardware mode: gets of `01`, `02` answer; `1F`, `21`, `22` answer status 5. Real |
| Skyttehehe/peripheral-lite `NOTES.md` 304-305 | a Corsair headset refuses writes in hardware mode (status 9) and takes them in software mode. Real, headset only |

Read-only values that two independent sources agree on: report rate `01`, brightness `02`, resolution `21`/`22`.
Report rate code 7: ckb-next's list and OpenLinkHub's (8000 Hz) do not give it the same rate
([ckb-next structures.h 227-236](https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/structures.h#L227-L236)).

A second source was found for the K57 RGB Wireless receiver `1B62`: captured replies in
[BatteryWatch 374-383](https://github.com/itayavra/batterywatch/blob/6defd151/contents/bin/tests/test_read_hid_devices.py#L374-L383)
(built on ckb-next and OpenLinkHub, so it counts as the real device, not as a source).

**Wired devices without a battery** were not added: the app lists a device by its battery, and needs a way to
show one that has none first.

## Writes without a mode switch: older wired mice (2026-12-23)

The "NXP" mice take resolution writes to the settings in use, and answer reads of them. Evidence and commands are in
`docs/input-id-audit.md`, "Corsair wired mice without a battery".

Derived from one another, and counted once: OpenMouse's NXP commands come from ckb-next. OpenLinkHub is separate.

Owner reports read in ckb-next issues 346, 347, 558, 575, 716, 909 added no receiver whose battery level was seen.
[Issue 347](https://github.com/ckb-next/ckb-next/issues/347#issuecomment-460018029) says DPI selection works on an
M65 RGB Elite (`1B5A`) under ckb-next; nothing shows how that mouse answers our reads, so it is not added.

The wider search also read GitHub code and issues and GitLab. Codeberg refused this machine and lore.kernel.org is
not reachable from it, so neither was searched. GitLab's projects for Corsair mice and keyboards that came up were
mostly copies of OpenRGB, which sets lights only.

## Read again 2026-12-30

OpenMouse `76b1b262` has a real Scimitar RGB Elite (1BE3) that takes writes in hardware mode: this corrects the statement above that no source shows such
a write. Built: its angle snapping, and reads of its report rate, brightness and resolution. The list of models for a software-mode visit, the writes that
need the owner's yes and the harm reports are in `docs/input-id-audit.md`, "Corsair". Not found: a published reading of iCUE that stores a setting to a
device without a visit in software mode (the recording of a Scimitar Elite Wireless SE shows iCUE visiting even to read the stored profile).

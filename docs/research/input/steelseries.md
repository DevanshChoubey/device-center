# SteelSeries wireless mice and keyboards on USB

Research notes, facts only, in our own words. Read 2026-12-23. Vendor id `1038`. Nothing here was run on hardware by us.

## How to read this

- Status per command and model, exactly one of **two sources, one real** (two independent origins agree, at least one seen on real hardware), **one source**, **sources disagree**.
- A project that took the command from another counts as the same source. Its real-device reading is noted, but does not add a source.
- "Real" means the cited place says so. The evidence is named.

## Sources

| Key | Project | Licence | Independent? |
|---|---|---|---|
| rivalcfg | flozz/rivalcfg `189ff05f` | WTFPL | origin of almost every mouse reader below |
| linux | torvalds/linux `204d9a62` (battery commit [9adf0c6c](https://github.com/torvalds/linux/commit/9adf0c6c34b917f4eb5c3474c9a41b9657d7891e)) | GPL-2.0-or-later | no: the commit says it is rivalcfg's protocol; tested on a device |
| gort818 | gort818/aerox3-wireless `aa1020d4` | none found | yes: own Wireshark notes, dated 2021-08-13, before rivalcfg's Aerox 3 battery (2021-09-01, [commit 7357c7d](https://github.com/flozz/rivalcfg/commit/7357c7dee4b4d656259d6a242894b3857e9f905e)) |
| alloyctl | szymonwilczek/alloyctl `24504973` | GPL-2.0-only | partly: own hardware probing, cross-checked with rivalcfg and gort818 |
| mouseforge | WilliamWinterDev/mouseforge `049f45a0` | MIT | battery command from rivalcfg; own USBPcap of GG |
| ssmouse | ViktorPetrov0605/ssmouse `c515a307` | MIT | yes for Rival 3 Wireless, but see "owner decision" |
| OpenMouse | OpenMouse-Project/mouse-protocol `da38edb5` | AGPL-3.0 | no: transcribed from rivalcfg; some own hardware notes |
| steel-mouse | yurtemre7/steel-mouse `7eff58fd` | MIT | no: rivalcfg; own live captures |
| mouse-monitor | kboeckler/mouse-monitor `e05e7639` | MIT | no: rivalcfg; own live captures |
| HaloBattery | HeyOkay/HaloBattery `ee15d11b` | GPL-3.0 (+ an added permission) | no for mice; user reports from real devices |
| krisgfx9/WDBM | krisgfx9/Wireless-Device-Battery-Monitor `c745b8f8` | GPL-3.0 | no: says mice follow rivalcfg |
| ferloom/WDBM | ferloom/Wireless-Device-Battery-Monitor `64b34d0e` | GPL-3.0 | no for mice; own keyboard logs |
| ratcommander-linux | galdorork/ratcommander-linux `28793474` | GPL-3.0 | no: rivalcfg; tested on one Aerox 9 |
| dms-aerox3 | Crambeary/dms-aerox3-battery-widget `49cfdc4b` | none for widget; vendored rivalcfg WTFPL | no: a copy of a rivalcfg branch |

**Left out on purpose:** OpenMouse's Aerox 3 Gen 2 and Rival 3 Wireless Gen 2 modules say they transcribe encrypted vendor files. That is vendor material, so no fact here uses them. Other projects built from a GG specification were not used either.

## USB ids, interface, report

All mouse commands: **HID output report, report id 0**, on interface 3 (usage page `FFC0`, usage 1), answer as a 64-byte input report. Rival 650 uses interface 0. rivalcfg opens by interface number and sends only the bytes it needs; others pad to 64.
Interface and ids: [rivalcfg aerox3_wireless_wired.py 9-21](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L9-L21); usage page: [OpenMouse steelseries-testing.md 82-83](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/steelseries-testing.md?plain=1#L82-L83), [mouseforge PROTOCOL.md 13](https://github.com/WilliamWinterDev/mouseforge/blob/049f45a0f64b17a6d1291fc07e68bef79462461a/docs/PROTOCOL.md?plain=1#L13).

| Model | Cable id | 2.4 GHz id | Iface | Source |
|---|---|---|---|---|
| Aerox 3 Wireless | 183A | 1838 | 3 | [rivalcfg aerox3_wireless_wireless.py 21-34](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wireless.py#L21-L34) |
| Aerox 3 Wireless CS2 Dragon Lore | 187A | 1878 | 3 | same |
| Aerox 5 Wireless (+Destiny 2, Diablo IV) | 1854, 185E, 1862 | 1852, 185C, 1860 | 3 | [rivalcfg aerox5_wireless_wired.py 11-26](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox5_wireless_wired.py#L11-L26), [rivalcfg aerox5_wireless_wireless.py 23-38](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox5_wireless_wireless.py#L23-L38) |
| Aerox 9 Wireless (+WoW) | 185A, 1876 | 1858, 1874 | 3 | [rivalcfg aerox9_wireless_wired.py 11-20](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wired.py#L11-L20), [rivalcfg aerox9_wireless_wireless.py 23-32](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wireless.py#L23-L32) |
| Prime / Prime Mini Wireless | 1842, 184A | 1840, 1848 | 3 | [rivalcfg prime_wireless_wired.py 11-20](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/prime_wireless_wired.py#L11-L20), [rivalcfg prime_wireless_wireless.py 23-32](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/prime_wireless_wireless.py#L23-L32) |
| Aerox 3 Wireless Gen 2 | 1892 | 1890 | 3 | [dms-aerox3 aerox3_wireless_gen2_wired.py 12](https://github.com/Crambeary/dms-aerox3-battery-widget/blob/49cfdc4bd2c49b04a6a7a55b56a4c4361ea4d32b/vendor/rivalcfg/devices/aerox3_wireless_gen2_wired.py#L12), [dms-aerox3 aerox3_wireless_gen2_wireless.py 25](https://github.com/Crambeary/dms-aerox3-battery-widget/blob/49cfdc4bd2c49b04a6a7a55b56a4c4361ea4d32b/vendor/rivalcfg/devices/aerox3_wireless_gen2_wireless.py#L25) |
| Rival 3 Wireless | - | 1830 | 3 | [rivalcfg rival3_wireless.py 9-11](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L9-L11) |
| Rival 3 Wireless Gen 2 | - | 1872 | 3 | [rivalcfg rival3_wireless_gen2.py 10-11](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless_gen2.py#L10-L11) |
| Rival 650 Wireless | 172B | 1726 | 0 | [rivalcfg rival650.py 9-16](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival650.py#L9-L16) |

## Battery and charging: Aerox and Prime

| | Value |
|---|---|
| Request | cable: `00 92`; receiver: `00 D2` (`92` with bit `40`) |
| Answer | byte 0 echoes the command; byte 1: bit 7 = charging, low 7 bits = `v` |
| Level | `(v - 1) * 5`, `v` = 1..21, steps of 5 % |
| Asleep / off / out of range | the receiver answers `40 FF ..` with no echo; level byte `00` or `FF` must give no reading |
| Mode change needed | no. No source switches any mode to read it |

Code: [rivalcfg aerox3_wireless_wired.py 165-171](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L165-L171), [rivalcfg aerox3_wireless_wireless.py 7-16](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wireless.py#L7-L16). Asleep frame: [mouse-monitor battery.go 4-12](https://github.com/kboeckler/mouse-monitor/blob/e05e7639a71cc5a4dc81c5b1ce87d0d7b85b0470/battery/battery.go#L4-L12) (seen), [OpenMouse steelseries-testing.md 104-107](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/steelseries-testing.md?plain=1#L104-L107) (seen, `40 ff 01`), [gort818 aerox3-wireless.txt 131-132](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L131-L132) (seen), [alloyctl steelseries-aerox3-wireless.rst 418-428](https://github.com/szymonwilczek/alloyctl/blob/245049733867834bbd565bc69e7219c369061d70/Documentation/protocol/steelseries-aerox3-wireless.rst?plain=1#L418-L428).

Traps:
- An off mouse once read as 630 %: [rivalcfg README.rst 155](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/README.rst?plain=1#L155). A range check is required.
- A level byte of `7F` is called "full" by one codec for Aerox 5/9 ([HaloBattery protocols.md 1517-1524](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L1517-L1524)) but is out of range for rivalcfg. **Sources disagree**: show no level.
- Some readers take `v` > 21 as a direct percentage ([steel-mouse hid.rs 512-516](https://github.com/yurtemre7/steel-mouse/blob/7eff58fd3ebc4be86ef94c5dd00ebedf69c375d3/src/protocol/hid.rs#L512-L516)). No capture shows it. Refuse it.
- Unrelated reports and GG's own traffic arrive on the same interface; require the echo. [steel-mouse hid.rs 842-846](https://github.com/yurtemre7/steel-mouse/blob/7eff58fd3ebc4be86ef94c5dd00ebedf69c375d3/src/protocol/hid.rs#L842-L846), [krisgfx9/WDBM steelseries.cpp 138-144](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/src/drivers/steelseries.cpp#L138-L144).

### Status per model

| Model | Status | Sources and real-device evidence |
|---|---|---|
| Aerox 3 Wireless, receiver 1838 | **two sources, one real** | rivalcfg; gort818 notes list request `d2` without naming it ([gort818 aerox3-wireless.txt 151](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L151)) and `12 <v>` reports with the same level coding under charging ([gort818 aerox3-wireless.txt 123-128](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L123-L128)). Read-backs (not independent): alloyctl `d2 14` = 95 % ([alloyctl steelseries-aerox3-wireless.rst 356](https://github.com/szymonwilczek/alloyctl/blob/245049733867834bbd565bc69e7219c369061d70/Documentation/protocol/steelseries-aerox3-wireless.rst?plain=1#L356)); steel-mouse live capture ([steel-mouse hid.rs 721-732](https://github.com/yurtemre7/steel-mouse/blob/7eff58fd3ebc4be86ef94c5dd00ebedf69c375d3/src/protocol/hid.rs#L721-L732)); OpenMouse `d2 15` ([OpenMouse steelseries-testing.md 87-88](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/steelseries-testing.md?plain=1#L87-L88)). The meaning of `d2` itself comes from rivalcfg |
| Aerox 3 Wireless, cable 183A | **one source** | rivalcfg. Read-back `92 95` in OpenMouse ([OpenMouse steelseries-testing.md 87-88](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/steelseries-testing.md?plain=1#L87-L88)) |
| CS2 Dragon Lore 1878/187A | **one source** | rivalcfg. WDBM says `D2 0A` and `92 8B` were checked on hardware ([krisgfx9/WDBM steelseries.cpp 163-166](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/src/drivers/steelseries.cpp#L163-L166)) |
| Aerox 5 Wireless (all six ids) | **one source** | rivalcfg. Real replies for 1852 `D2 15` and cable `92 95` ([mouse-monitor battery_test.go 29-32](https://github.com/kboeckler/mouse-monitor/blob/e05e7639a71cc5a4dc81c5b1ce87d0d7b85b0470/battery/battery_test.go#L29-L32)); derived from rivalcfg |
| Aerox 9 Wireless, receiver 1858 | **two sources, one real** | rivalcfg; mouseforge's USBPcap of GG shows GG asking `92` (with `40` on the receiver) ([mouseforge PROTOCOL.md 45](https://github.com/WilliamWinterDev/mouseforge/blob/049f45a0f64b17a6d1291fc07e68bef79462461a/docs/PROTOCOL.md?plain=1#L45)). Level: `d2 04` = 15 %, same as GG ([HaloBattery protocols.md 1535](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L1535)); `d2 03` = 10 % ([ratcommander-linux HARDWARE-RESULTS.md 52-54](https://github.com/galdorork/ratcommander-linux/blob/2879347435dcfd16ffa63a37002afc7d0a9fc9b3/docs/HARDWARE-RESULTS.md?plain=1#L52-L54)). Charging bit on the receiver not seen |
| Aerox 9 cable 185A; WoW 1874/1876 | **one source** | rivalcfg |
| Prime / Prime Mini Wireless (four ids) | **one source** | rivalcfg. Prime Mini receiver marked tested in a WDBM issue ([krisgfx9/WDBM steelseries.cpp 198](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/src/drivers/steelseries.cpp#L198)) |

## Battery: Aerox 3 Wireless Gen 2 (1890 / 1892)

Another answer layout: `echo, status, level`. Status 0 = battery, 1 = charging, 2 = charged. Level 0..100, `FF` = not measured yet (about a minute after the cable goes in or out). `40 FF 00 00` = asleep or off. Requests `00 D2` / `00 92`.
[dms-aerox3 aerox3_wireless_gen2_wired.py 156-162](https://github.com/Crambeary/dms-aerox3-battery-widget/blob/49cfdc4bd2c49b04a6a7a55b56a4c4361ea4d32b/vendor/rivalcfg/devices/aerox3_wireless_gen2_wired.py#L156-L162), [HaloBattery protocols.md 1549-1554](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L1549-L1554), [krisgfx9/WDBM steelseries.cpp 167-170](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/src/drivers/steelseries.cpp#L167-L170).

Status: **one source** (a rivalcfg branch and an owner's log in rivalcfg issue 276, as retold by others; we could not open the issue). The widget author says both ids work: [dms-aerox3 README.md 5-7](https://github.com/Crambeary/dms-aerox3-battery-widget/blob/49cfdc4bd2c49b04a6a7a55b56a4c4361ea4d32b/README.md?plain=1#L5-L7). It is not in released rivalcfg.

## Battery: Rival 3 Wireless and Rival 650

Request `00 AA 01`. Answer, no echo: byte 0 = level in percent, byte 2 = charging flag. Code: [rivalcfg rival3_wireless.py 71-77](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L71-L77), [rivalcfg rival650.py 118-124](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival650.py#L118-L124).
Linux driver: reply after about 80 ms; mouse off or asleep = **no answer at all**; accept only a reply that is awaited, with level <= 100, byte 1 zero and the rest zero: [linux hid-steelseries.c 592-598](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-steelseries.c#L592-L598), [linux hid-steelseries.c 774-782](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-steelseries.c#L774-L782). It also warns that another program's reply can be taken as ours (commit message).

| Model | Level | Charging flag | Sources |
|---|---|---|---|
| Rival 3 Wireless 1830 | **two sources, one real** (see owner decision) | **sources disagree** | rivalcfg + linux (same origin; tested on the device per commit); ssmouse: `AA 01`, 16-bit LE level, third byte "always 0" ([ssmouse protocol.rs 9](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L9)), capture `2F 00 00` = 47 % ([ssmouse fake.rs 29](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/fake.rs#L29)) |
| Rival 3 Wireless Gen 2 1872 | **one source** | **one source** | rivalcfg ([rivalcfg rival3_wireless_gen2.py 72-78](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless_gen2.py#L72-L78)) |
| Rival 650 1726 / 172B | **one source** | **one source** | rivalcfg. Live capture `5A 00 00` = 90 % on 1726 ([steel-mouse hid.rs 773-777](https://github.com/yurtemre7/steel-mouse/blob/7eff58fd3ebc4be86ef94c5dd00ebedf69c375d3/src/protocol/hid.rs#L773-L777)), derived |

**Owner decision:** ssmouse says it got its command set from GG's device descriptor and then checked it on hardware ([ssmouse protocol.rs 3-4](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L3-L4)). If we do not accept that project, 1830 drops to **one source**.

## Keyboards: battery

No request is sent: the keyboard pushes an input report `00 12 VV` on usage page `FFC1` (interface 4). `VV` coded like the Aerox level byte. Other key or light events replace it, so a read often finds nothing.

| Model | Ids | Status | Evidence |
|---|---|---|---|
| Apex Pro TKL Wireless | 1630 (receiver), 1632 (cable) | **one source** | owner's listen log (90 %, as GG) and a HaloBattery user's confirmation of level and charging ([HaloBattery SteelSeriesProvider.Apex.cs 6-21](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/src/HaloBattery.Core/Providers/Vendors/SteelSeriesProvider.Apex.cs#L6-L21), [HaloBattery protocols.md 1562-1570](https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L1562-L1570)). The second builds on the first |
| Apex Pro Mini Wireless | 1624, 1626 (cable) | **one source** | two owner logs; the author did not try it on hardware ([ferloom/WDBM steelseries.rs 176-183](https://github.com/ferloom/Wireless-Device-Battery-Monitor/blob/64b34d0edbbde8bab4440e606ced49ee2c56f811/src/drivers/steelseries.rs#L176-L183)) |
| Apex Pro TKL Gen 3 Wireless | 1644, 1646 | no battery source found | ids appear only in OpenRGB (lighting, below) |

## Settings (writes)

Bytes for the cable; on the Aerox/Prime receivers OR the first byte with `40`. Answers echo the command. Nothing can be read back on these models.

| Setting | Bytes | Status | Sources |
|---|---|---|---|
| Polling rate, Aerox 3 Wireless receiver | `6B` + 00/01/02/03 = 1000/500/250/125 Hz | **two sources, one real** | [rivalcfg aerox3_wireless_wired.py 38-52](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L38-L52), [gort818 aerox3-wireless.txt 62-67](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L62-L67) |
| Sleep timer, same | `69` + 3 bytes LE, milliseconds; 0 = off; rivalcfg allows 0-20 min | **two sources, one real** | [rivalcfg aerox3_wireless_wired.py 89-100](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L89-L100), [gort818 aerox3-wireless.txt 101-108](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L101-L108), [alloyctl steelseries-aerox3-wireless.rst 292](https://github.com/szymonwilczek/alloyctl/blob/245049733867834bbd565bc69e7219c369061d70/Documentation/protocol/steelseries-aerox3-wireless.rst?plain=1#L292) |
| DPI presets, same | `6D`, count, active, one coded byte per preset | **two sources, one real** | [rivalcfg aerox3_wireless_wired.py 24-37](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L24-L37), [gort818 aerox3-wireless.txt 41](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L41) |
| LED zone colour, same | `61 01` zone R G B (not kept over power cycle) | **two sources, one real** | [rivalcfg aerox3_wireless_wired.py 53-79](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L53-L79), [gort818 aerox3-wireless.txt 17](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L17), [OpenMouse steelseries-testing.md 95-96](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/steelseries-testing.md?plain=1#L95-L96) |
| Aerox 5 / 9, Prime settings | same family (`2D`, `2B`, `29`, `23`) | **one source** | [rivalcfg aerox9_wireless_wired.py 28-106](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wired.py#L28-L106) |
| Polling and DPI, Rival 3 Wireless | `17` + value; `20` + table (16-bit per preset) | **two sources, one real** (same owner decision) | [rivalcfg rival3_wireless.py 15-43](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L15-L43), captures [ssmouse protocol.rs 568-580](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L568-L580) |
| Sleep, Rival 650 | `2B 01 01 ..` | **one source** | [rivalcfg rival650.py 105-116](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival650.py#L105-L116) |
| Keyboard lighting | Apex Pro TKL Wireless has a direct-light packet `61` | **one source** | ids and packet: OpenRGB `a4d6ce27`, GPL-2.0, [SteelSeriesApexBaseController.h 58](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/SteelSeriesController/SteelSeriesApexBaseController.h#L58), [detect 553-557](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/SteelSeriesController/SteelSeriesControllerDetect.cpp#L553-557); hardware use not stated |

## Dangerous commands: never send

| Command | What it does | Status | Source |
|---|---|---|---|
| `11 00` (cable), `51 00` (receiver), `09` (Rival 3/650) | save to flash | **two sources, one real** for Aerox 3 and Rival 3 | [rivalcfg aerox3_wireless_wired.py 172-175](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L172-L175), [gort818 aerox3-wireless.txt 73](https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L73), [alloyctl steelseries-aerox3-wireless.rst 325](https://github.com/szymonwilczek/alloyctl/blob/245049733867834bbd565bc69e7219c369061d70/Documentation/protocol/steelseries-aerox3-wireless.rst?plain=1#L325), [rivalcfg rival3_wireless.py 78-81](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L78-L81), [ssmouse protocol.rs 18-20](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L18-L20) |
| `01`, with `3B` and `11` before it (Aerox 3 receiver) | re-pairs the receiver | **one source** | [alloyctl steelseries_aerox3_wireless.c 54-56](https://github.com/szymonwilczek/alloyctl/blob/245049733867834bbd565bc69e7219c369061d70/drivers/steelseries/aerox3_wireless/steelseries_aerox3_wireless.c#L54-L56) |
| `1B`, `41`, `71`, `73` (Rival 3 Wireless) | factory reset, receiver restart, pairing | **one source** | [ssmouse protocol.rs 18-20](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L18-L20), [ssmouse protocol.rs 503-508](https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L503-L508) |
| `90`, `D0` | firmware version (a read) | - | do not send without need |

Firmware update and bootloader opcodes: not researched, not listed. Use an allowlist only: `92`/`D2` (or `AA 01`), nothing else. Note that `11` means save on the cable and something else in the pairing sequence.

## Not covered

Rival Pro / Sensei Pro (1880): a reader exists ([ferloom/WDBM steelseries.rs 308-309](https://github.com/ferloom/Wireless-Device-Battery-Monitor/blob/64b34d0edbbde8bab4440e606ced49ee2c56f811/src/drivers/steelseries.rs#L308-L309)), from an open rivalcfg pull request; one source. rivalcfg's issues and pull requests could not be opened from here (GitHub access limit). We did not check older wireless models or Bluetooth.

## Ready, not ready, risky

**Ready to build (battery, read only)**
- Aerox 3 Wireless receiver 1838.
- Aerox 9 Wireless receiver 1858 (level; show charging only after a capture).
- Rival 3 Wireless 1830 level, only if the owner accepts ssmouse. No charging state.

**Not ready**
- Aerox cables, Aerox 5, CS2 edition, Prime, Gen 2, Rival 3 Gen 2, Rival 650: one source. A capture of our own, or a second independent origin, unlocks them. If the owner counts another project's capture as the second source (rule H2 wording), Aerox 5 (1852, 1854), Aerox 3 cable, CS2 and Rival 650 1726 would move up.
- All keyboards.
- All settings writes: none can be read back, so rule H5 (confirmation) is weak; only an echo exists.

**Risky**
- rivalcfg warns that commands sent too fast can hang some mice ([rivalcfg mouse.py 96-101](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/mouse.py#L96-L101)).
- One wrong DPI write made a Rival 3 Wireless Gen 2 unusable until fixed ([rivalcfg README.rst 82](https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/README.rst?plain=1#L82)).
- A sleeping mouse gives `40 FF` or silence; never show the last value as current (rule A2). Some projects keep it; we must not.
- GG running at the same time mixes its replies into ours.

## Reading settings back (searched again 2026-12-23)

**Result: no setting is read and none is changed.**

| Source | What it shows | Why it is not enough |
|---|---|---|
| [milescoviello/steelmc](https://github.com/milescoviello/steelmc) `aerox/src/device.rs`, `aerox/README.md` 40-64, MIT | Aerox 9 Wireless, firmware 1.2.4: reads for report rate `EB`, DPI `ED`, sleep `E9`, low power `E8`, lights `E3`, `E6`, buttons `EA`; writes read back through the receiver (real) | one origin. Taken from the mouse's firmware |
| [ovurrsl/webGG](https://github.com/ovurrsl/webGG) | the same kind of reads for Aerox 3 Gen 2 and Aerox 5 | says it was taken from the maker's app: not used |

**Safety:** steelmc says `91` and `D1` look like reads and restore the defaults, saving them to flash
(`aerox/src/protocol.rs` 86). Both are on our never-sent list. Never probe for a read by trying the "read" bit.

### What a write without confirmation would allow, for the owner

No write below can be read back by two sources. A change would be shown as sent, never as applied, and there is no
way to put the old value back.

| Model | Writes with two sources, one real | What it would give | Risk |
|---|---|---|---|
| Aerox 3 Wireless, `1838` | report rate `6B`, sleep `69`, DPI `6D`, zone colour `61` (table "Settings" above) | set rate, sleep time, DPI stages, three colours (lost at power off) | a DPI write replaces all stages, which cannot be read first. A rate write drops the link for a moment |
| Aerox 9 Wireless, `1858` | report rate `6B`, sleep `69`, DPI `6D`, colour `61` (rivalcfg `aerox9_wireless_wired.py` 29, 43, 58-76, 94; [mouseforge PROTOCOL.md 23-45](https://github.com/WilliamWinterDev/mouseforge/blob/049f45a0f64b17a6d1291fc07e68bef79462461a/docs/PROTOCOL.md?plain=1#L23-L45), seen in the maker's app's traffic) | the same as the Aerox 3 | the same; mouseforge says a rate write also resets the DPI |
| Rival 3 Wireless, `1830` | report rate `17`, DPI `20` (second source takes its commands from the maker's device description) | rate, DPI | a wrong DPI write made the newer Rival 3 Wireless unusable until repaired |

The cheapest way to more: a second, independent confirmation of steelmc's reads on an Aerox 9 with firmware 1.2.4
(a capture of our own would do). That would allow report rate, DPI and sleep to be read and then changed.

## Fourth search: two separate sources are enough (2026-12-24)

Read this part first. With the owner's new rule (`docs/input-id-audit.md`, "When something can be changed") the tables below were gone through
again, model by model, and what they call "built, read only" or "one source" is newer here. What is sent, with its sources, is in the audit.

| Mouse | Can be changed now | The two sources | Seen on the model |
|---|---|---|---|
| Aerox 9 Wireless `1858`, `185A` | DPI stages, report rate, brightness, buttons | steelmc (firmware, and the mouse); rivalcfg with its pull requests 243 and 301, asked on another mouse by ratcommander-linux | yes |
| the same, WoW `1874`, `1876` | the same | the same: one family in rivalcfg, mousework and mouseforge | no |
| Aerox 3 Wireless Gen 2 `1890` | also its buttons | webGG on the mouse (the reading and its layout); OpenMouse from GG's files (the change) | no |
| the same by cable `1892` | DPI stages, report rate, buttons | OpenMouse; an owner in rivalcfg issue 276 (DPI); webGG on the mouse (the readings) | DPI only |
| Rival Pro `1880` | DPI stages, report rate, sleep, click response, buttons | rivalcfg pull request 294 on the mouse; OpenMouse and webGG from GG | yes |
| Rival 3 Wireless `1830` | DPI stages, report rate, sleep | ssmouse on the mouse; mousework | yes |
| Rival 3 Wireless Gen 2 `1872` | report rate, sleep | the same: one family in mousework, the same command in rivalcfg | no |

**For the owner, still open: mice that cannot be read back.** Two separate sources agree on these changes, and nothing can confirm them (by receiver, by cable):
report rate `6B`, `2B`; DPI stages `6D`, `2D`; sleep `69`, `29`; brightness and dimming `63`, `23`; colours `61`, `21`; reactive light `66`, `26`; light at
the start `67`, `27`; high efficiency `68`, `28`; buttons `6A`, `2A`. The models: Aerox 3 Wireless (`1838`, `183A`, `1878`, `187A`), Aerox 5 Wireless
(`1852`, `1854`, `185C`, `185E`, `1860`, `1862`), Prime Wireless (`1840`, `1842`) and Prime Mini Wireless (`1848`, `184A`; the two have no zone
colours of the Aerox). Their buttons could not be put back either: nobody can read what they did.

## Third search: who can read a setting back (2026-12-23)

Read this part first: where it differs from the text above, this is newer. About 100 projects were
searched, and those with commands of their own read, with libratbag, OpenRGB and the issues named below. What is built from it is in `docs/input-id-audit.md`.

**Counting.** The maker's software (GG) is one source, whoever read it. The mouse part of these projects comes from
rivalcfg and adds nothing: PeriHub, steel-mouse, mouse-monitor, squeak's checks, Aerox-5-control, aerox-gestures,
ratcommander-linux, justfaked/aerox9ctl, Cricetus-Imperator, rivalgui, Tune and steelseriesgg-rs (except what they ran on
a mouse), and every `rivalcfg` front end.

### Which mice can be read back

| Mouse | Reads | By | Status |
|---|---|---|---|
| Rival 3 Gen 2 `1870` | report rate `AB` | steelseriesgg-rs on the mouse; rival_re from the firmware | **built, with the change** |
| the same | DPI stages `B4`, active stage `AE`, brightness `A3`, buttons `AA` | rival_re only (`AGENTS.md` 22-34, `decomp.c` 3543, 3655) | one source, never run |
| Aerox 3 Wireless Gen 2 `1890` | DPI stages `ED`, report rate `EB`, buttons `EA` | webGG on the mouse, with values recorded before and after a change of the first two; an owner in rivalcfg issue 276 (`AD`) | **built, with both changes**; buttons not |
| the same by cable, `1892` | `AD`, `AB`, `AA` | webGG read the last two on the mouse | **built, read only**: no change by cable was read back |
| Rival Pro `1880` | DPI stages `B4` | rivalcfg pull request 294; GG by mousework | **built, read only** |
| the same | report rate `AD` | the same two; the meaning of the codes from the captures in the pull request | **built, read only** |
| the same | sleep `A9`, debounce `9C` and others | pull request 294 | one source |
| Rival 3 Wireless `1830` | DPI stages `A0`, report rate `97`, sleep `AB`, debounce `9E` | ssmouse, with captured answers; mousework from GG | **built, read only** (not the debounce) |
| Aerox 9 Wireless `1858` | report rate `EB`, DPI `ED`, sleep `E9`, lights `E3`, buttons `EA` | steelmc, changed and read back on the mouse, firmware 1.2.4 | one source |
| Aerox 3, 5 and Prime Wireless | the same is likely | nobody. alloyctl searched an Aerox 3 Wireless and found no read | none. Can be sent without a check since 2026-12-26 (`docs/try-it.md`) |
| Rival 310, Sensei 310 | DPI of both stages and colours `92` | FFY00, who also wrote it in libratbag and rivald | one source |
| Rival 600 | active stage `16` | libratbag only | one source |
| Rival 100, 110, 300 | nothing | rivalcfg's author tried them (issue 117) | cannot |
| Rival 3 `1824`, `184C`, Rival 700, 710 | nothing seen; only the firmware version answers | alloyctl (`184C`); PeriHub issue 97 (`1730`) | cannot, as far as known |

### Which keyboards can be read back

| Keyboard | Setting | Status |
|---|---|---|
| Apex 3 TKL `1622` | brightness, `23 level` (0 to 16) and `A3` | **two sources, both real**: OpenRGB (write) and PeriHub on its author's keyboard (write, and read by a 256-byte feature report); apex-3-tkl reads it the same way on another. **Built** |
| the same | keys, `2A` and `AA` | PeriHub took it from apex-3-tkl: one source, run on two keyboards. It writes the keyboard's memory with `11` |
| Apex 9 Mini `1620` | brightness `23` (0 to 10), `A3` | OpenRGB, change 3432, on the keyboard: one source. Apex 9 TKL `1634`: the same code, never run |
| Apex Pro, 7, 7 TKL, 5 | brightness | an Apex 5 and an Apex 7 TKL never answer `A3` (DeviceHub, PeriHub issue 364) |
| Apex Pro TKL Wireless `1630`, `1632` | battery `D2`, `92` | steelmc, and two owners with it (issues 52, 103): one source for the command |

### Changes that cannot be confirmed yet

| Change | What is missing | The smallest test an owner can run |
|---|---|---|
| Rival 3 Wireless `1830`, DPI `20`, report rate `17`, sleep `2B` | a recorded value read after a change. ssmouse says that all of them were verified, and shows only single readings | with ssmouse: `info --json`, `set polling 500`, `info --json`; the same for `set dpi` and `set sleep`. Send the six outputs |
| Aerox 3 Wireless Gen 2 by cable, `2D`, `2B` | the same | by cable: `AD`, `AB`, change both in GG, close it, `AD`, `AB` |
| Rival Pro, DPI `34`, report rate `2D`, sleep `29` | the same: only alexandru-g | record GG while changing each once (USBPcap), and send `B4`, `AD`, `A9` before and after |
| Rival 3 Gen 2, DPI `34`, brightness `23` | a device that answered `B4` and `A3` | send `B4` and `A3`, change the DPI and brightness in GG, close it, send them again; send the four answers |
| Aerox 9 Wireless, report rate, DPI, sleep | a second source for `EB`, `ED`, `E9` | with the receiver and GG closed: send `EB`, `ED`, `E9`; change the three in GG, close it, send them again |
| Aerox 3, 5, Prime Wireless | any source for a read | the same as the Aerox 9, on this mouse |
| Rival 310, Sensei 310, DPI `53` | a second source for `92` | send `92`, press the DPI button, send `92`; change a stage in GG, send `92` |
| Apex 9 Mini, brightness | a second source | send `A3`, press the brightness keys, send `A3` |
| Apex Pro TKL Wireless `1630`, battery | a second source for `D2` | send `BC` and `D2`, and say what GG shows |
| Rival 650, battery | which usage page its interface 0 has | send its report descriptors |

Never try the "read" form of an unknown command to find one: `91`, `D1` and `FD` erase settings.

### Decided (the coordinator, 2026-12-23)

1. **When GG and an owner's device are two sources:** see `docs/input-id-audit.md`, "SteelSeries". By that rule the Aerox 3
   Wireless Gen 2 is changed through its receiver. The Rival 3 Wireless is not yet: nobody recorded a value after a
   change.
2. **Mice that cannot be read back** stay without settings. The proposal before the owner: a button "Send" and never a switch
   that shows a state; beside it "Sent at 14:05. This mouse cannot tell what it is set to."; no value before the first
   change, none after a restart, never "applied", and no DPI stages, because sending them replaces stages that nobody
   could read first.
3. **Two kinds of report on one device** are allowed, each command as one kind only.

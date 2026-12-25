# Logitech HID++ 1.0 and 2.0: research input

Researched 2026-12-23. Documentation only. Facts in our own words; no code or text copied. No vendor document was used (Solaar's `docs/` folder holds a PDF and a link to vendor files; neither was used).

## Sources

"Real" says what in the source shows a real device. A link's `L..` part is the line.

| Key | Project, commit | Licence | Real-hardware evidence |
|---|---|---|---|
| S | pwr-Solaar/Solaar `e7304c4c` | GPL-2.0-or-later (file headers) | `docs/devices/`: edited `solaar show` output of real devices ([00README.txt L1-5](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/00README.txt#L1-L5)) |
| K | torvalds/linux `204d9a62` | GPL-2.0-only ([hid-logitech-hidpp.c L1](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1)) | Some comments report device behaviour ([hid-logitech-hidpp.c L1212-1215](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1212-L1215)); no captures |
| R | libratbag/libratbag `f77322f9` | MIT-style ([hidpp20.c L1-24](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L1-L24)) | None used here. Shares an author with K's HID++ work, so K+R count as **one** source below. piper uses libratbag: same source, not used |
| BU | SuchAFuriousDeath/bolt-uhid `7d836c6f` | MIT or Apache-2.0 | README shows a run on a Bolt receiver with an MX Keys S ([README.md L109-110](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/README.md#L109-L110)). Says it follows Solaar's approach |
| M | pcolman/mx-battery `8b83509f` | GPL-3.0 | README: MX Master 3 / 3S / 4 on Bluetooth, macOS |
| T | andyvorld/LGSTrayBattery `5d730a9f` | GPL-3.0 | Windows app. Takes its HID++ facts from Solaar ([readme.md](https://github.com/andyvorld/LGSTrayBattery/blob/5d730a9fd6d8b47d4a0727131bfa4f15b9560fc9/readme.md)): **same source as S** for protocol; own source for Windows only |
| W | renanleonel/windows-taskbar-battery `bff8589c` | MIT | README lists devices tested on Windows ([README.md L60-65](https://github.com/renanleonel/windows-taskbar-battery/blob/bff8589c936b13aa6271df7326a10e78929851db/README.md#L60-L65)) |
| O | CalcProgrammer1/OpenRGB `a4d6ce27` (GitLab) | GPL-2.0 (LICENSE) | Not checked |

K is GPL-2.0-only and our app is AGPL: take facts, never code.

Verdicts used: **2R** = two sources, one real. **1** = one source. **D** = sources disagree. "Sources" means independent ones.

## USB ids (vendor 046D unless said)

| Receiver | Ids | HID++ interface (S) | Verdict |
|---|---|---|---|
| Bolt | C548 | 2 | 2R: S [base_usb.py L149](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base_usb.py#L149), K [hid-ids.h L1019](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-ids.h#L1019); dump `Bolt Receiver C548.txt` |
| Unifying | C52B, C532 | 2 | 2R: S [base_usb.py L151-153](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base_usb.py#L151-L153), K [hid-logitech-dj.c L2076-2083](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2076-L2083) |
| Nano | C52F, C534 (max 2) | 1 | 2R: S [base_usb.py L155-165](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base_usb.py#L155-L165), K [hid-logitech-dj.c L2085-2092](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2085-L2092) |
| Nano, others | C518 C51A C521 C525 C526 C52E C535; Lenovo 17EF:6042 | 1 | 1: S [base_usb.py L155-168](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base_usb.py#L155-L168) |
| Listed differently | C531, C537, C51B | 1 (S: Nano) | **D** on kind: S says Nano; K says "gaming" for C531/C537 ([hid-logitech-dj.c L2094-2101](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2094-L2101)) and 27 MHz mouse for C51B ([hid-logitech-dj.c L2142-2145](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2142-L2145)) |
| Lightspeed | C539 C53A C53F C541 C545 C547 C54D | 2 | 2R: S [base_usb.py L170-178](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base_usb.py#L170-L178), K [hid-logitech-dj.c L2102-2133](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2102-L2133) |
| Lightspeed | C53D (S only), C543 (K only) | 2 | 1 each |
| 27 MHz | C517 (both); C513 (K only) | 1 | C517 2R; C513 1 ([hid-logitech-dj.c L2135-2141](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2135-L2141)) |

Unknown ids C500-C5FF are treated by S as receivers ([base.py L263-264](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L263-L264)). Do not copy that: we allow known ids only.

Direct devices (cable or Bluetooth): no single id list exists. S accepts USB C07D-C094 and C32B-C344 and Bluetooth B012-B0FF and B317-B3FF when it cannot read the descriptor ([base.py L229-234](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L229-L234)). K lists exact ids ([hid-logitech-hidpp.c L4934-5056](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4934-L5056)).

## Finding the HID interface

| Fact | Verdict and sources |
|---|---|
| Choose by report descriptor: input report 0x10 with 6 data bytes and/or 0x11 with 19 | 2R: S [udev_impl.py L111-114](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/hidapi/udev_impl.py#L111-L114); R wants a vendor usage page FF00-FFFF [hidpp-generic.c L294-305](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp-generic.c#L294-L305); K checks lengths [hid-logitech-hidpp.c L4651-4667](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4651-L4667) |
| Receiver HID++ is USB interface 2 (Unifying, Bolt, Lightspeed) | 2R: S, K [hid-logitech-dj.c L643](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L643), BU [node.rs L11-12](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/node.rs#L11-L12) |
| Nano uses interface 1 | 1: S. K's comment names 2 as the DJ interface; not checked on hardware. Trust the descriptor, not the number |
| Windows: short and long are separate collections; vendor page (mask FF00), usage 1 = short, 2 = long | 2R: T [HidDeviceInfoHelpers.cs L32-37](https://github.com/andyvorld/LGSTrayBattery/blob/5d730a9fd6d8b47d4a0727131bfa4f15b9560fc9/LGSTrayHID/HidApi/HidDeviceInfoHelpers.cs#L32-L37), W [hidpp.rs L96-108](https://github.com/renanleonel/windows-taskbar-battery/blob/bff8589c936b13aa6271df7326a10e78929851db/src/logitech/hidpp.rs#L96-L108) |
| Some wired G keyboards use page FF43, usages 0602/0604 | 1: O [LogitechControllerDetect.cpp L162-182](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/LogitechController/LogitechControllerDetect.cpp#L162-182) |
| Bluetooth usage page | Not found in a source I read. Not checked |
| Linux: access to `/dev/hidrawN` needs a udev rule; Solaar ships one and warns that raw access allows firmware updates | 1: S [42-logitech-unify-permissions.rules L1-5](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/rules.d/42-logitech-unify-permissions.rules#L1-L5) |

## Reports

| Report id | Total bytes (with id) | Use | Verdict |
|---|---|---|---|
| 0x10 | 7 | short HID++ | 2R: S [base.py L90-97](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L90-L97), K [hid-logitech-hidpp.c L45-51](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L45-L51), R [hidpp-generic.h L40-44](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp-generic.h#L40-L44) |
| 0x11 | 20 | long HID++ | 2R: same |
| 0x12 | up to 64 | very long | 1: K |
| 0x20 | 15 | DJ (receiver's own forwarding) | 1: S [base.py L92-97](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L92-L97). We do not need it |

Layout: `id, device index, b2, b3, parameters...`, zero padded.
HID++ 2.0: b2 = feature index, b3 = function (high nibble) + software id (low nibble).
HID++ 1.0: b2 = sub id (80 write short, 81 read short, 82 write long, 83 read long), b3 = register. 2R: S [hidpp10.py L56-67](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10.py#L56-L67), K [hid-logitech-hidpp.c L111-112](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L111-L112), R [hidpp10.c L2612-2620](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp10.c#L2612-L2620).

Some devices have no short report: send long instead (K [hid-logitech-hidpp.c L447-450](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L447-L450), R [hidpp20.c L140-143](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L140-L143)).

Device index: receiver = FF, paired device = slot 1-6 (2R: S, K [hid-logitech-hidpp.c L117-124](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L117-L124)). Direct device: **D** - S uses FF for HID++ 2.0 and falls back to 00 ([device.py L210-216](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/device.py#L210-L216)); R defines 00 for wired ([hidpp-generic.h L37-38](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp-generic.h#L37-L38)). Try FF, accept a reply with FF or 00 ([base.py L729](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L729)).

## Commands we could send (reads)

`f0`, `f1`... = function number. In bytes, function N is `N<<4 | swid`.

| Command | Request | Reply parameters | Verdict and sources |
|---|---|---|---|
| Ping / protocol version | index 0, f1, params 00 00 X | major, minor, X | 2R: S [base.py L818-839](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L818-L839) (dumps show "HID++ 4.5"), K [hid-logitech-hidpp.c L982-1022](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L982-L1022) |
| Root: feature id to index | index 0, f0, id hi, id lo | index (0 = not there), type, version | 2R: S [hidpp20.py L378-387](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L378-L387), K [hid-logitech-hidpp.c L960-980](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L960-L980), R [hidpp20.c L262-283](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L262-L283). Type/version bytes: S and R only |
| Feature set 0x0001: count, id at index | f0; f1 index | count (without root); id hi, id lo | 2R: S [hidpp20.py L161-178](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L161-L178), R [hidpp20.c L320-345](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L320-L345); dumps list features |
| 0x0005 name length, name part | f0; f1 offset | length; UTF-8 bytes | 2R: S [hidpp20.py L1851-1870](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1851-L1870), K [hid-logitech-hidpp.c L1084-1191](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1084-L1191) |
| 0x0005 device kind | f2 | kind | 2R: S [hidpp20.py L1836-1849](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1836-L1849), BU [calls.rs L93](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/calls.rs#L93). K defines it ([hid-logitech-hidpp.c L1088](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1088)) |
| 0x0007 friendly name | f0; f1 offset | length; offset byte then text | 1: S [hidpp20.py L1875-1894](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1875-L1894) |
| 0x1000 level | f0 | percent, next percent, status | 2R: S [hidpp20.py L2191-2204](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2191-L2204), K [hid-logitech-hidpp.c L1223-1264](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1223-L1264); dumps (MX Master 3, G305), M |
| 0x1000 capability | f1 | level count, flags | 1: K [hid-logitech-hidpp.c L1298-1325](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1298-L1325) |
| 0x1001 voltage | f0 | mV hi, mV lo, flags | 2R: S [hidpp20.py L2207-2241](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2207-L2241), K [hid-logitech-hidpp.c L1408-1449](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1408-L1449); dump shows mV ([G Pro Wireless Gaming Mouse 4079.txt L30-31](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/G%20Pro%20Wireless%20Gaming%20Mouse%204079.txt#L30-L31)). Flag bits: see below |
| 0x1004 capabilities | f0 | levels mask, flags (bit1 = has percent) | 2R: K [hid-logitech-hidpp.c L1626-1632](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1626-L1632), BU [calls.rs L106](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/calls.rs#L106) + [raw.rs L381-387](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/raw.rs#L381-L387) |
| 0x1004 status | f1 | percent, level bits, charging, external power | 2R: S [hidpp20.py L2244-2265](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2244-L2265), K [hid-logitech-hidpp.c L1685-1713](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1685-L1713), BU; dumps (MX Keys S), M |
| 0x1F20 ADC | f0 | mV hi, mV lo, flags | 2R: S [hidpp20.py L2271-2277](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2271-L2277), K [hid-logitech-hidpp.c L1913-1936](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1913-L1936); dumps (G935 [G935 Gaming Headset 0A87.txt L31](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/G935%20Gaming%20Headset%200A87.txt#L31)). Flags: see below |
| Register 07 battery (1.0) | 81 07 | level (7/5/3/1), charge code | 2R: S [hidpp10.py L275-283](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10.py#L275-L283), K [hid-logitech-hidpp.c L746-767](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L746-L767), R [hidpp10.c L409-432](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp10.c#L409-L432); note in a K800 dump [Wireless Illuminated Keyboard K800 2010.txt L26](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/Wireless%20Illuminated%20Keyboard%20K800%202010.txt#L26) |
| Register 0D battery mileage (1.0) | 81 0D | percent, -, charge state | 2R: S [hidpp10.py L268-273](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10.py#L268-L273), K [hid-logitech-hidpp.c L798-818](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L798-L818); M705 dump [Marathon Mouse M705 101B.txt L23](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/Marathon%20Mouse%20M705%20101B.txt#L23) |
| Receiver: paired count | FF 81 02 | byte 1 = count | 1: S [receiver.py L339-343](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L339-L343) |
| Receiver (Unifying style): pairing info | FF 83 B5 (20+slot-1) | rate, wpid, kind | 2R: S [receiver.py L266-276](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L266-L276), R [hidpp10.c L2622-2642](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp10.c#L2622-L2642) |
| Receiver: device name | FF 83 B5 (40+slot-1) | length, text | 2R: S [receiver.py L246-249](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L246-L249), K [hid-logitech-hidpp.c L867-901](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L867-L901), R [hidpp10.c L2645-2662](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp10.c#L2645-L2662) |
| Receiver: serial (extended info) | FF 83 B5 (30+slot-1) | serial | 2R: S, K [hid-logitech-hidpp.c L903-922](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L903-L922), R. We do not need it; it is private data |
| Bolt: pairing info | FF 83 B5 (50+slot) | kind, wpid | 1: S [receiver.py L502-508](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L502-L508) (dump of C548 exists) |
| Bolt: device name | FF 83 B5 (60+slot) 01 | length at byte 2, text | 1: S [receiver.py L496-500](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L496-L500) |

Never allow any other register or function (deny by default).

## Finding paired devices

1. Ask each slot 1-6. W does only this ([mod.rs L75-79](https://github.com/renanleonel/windows-taskbar-battery/blob/bff8589c936b13aa6271df7326a10e78929851db/src/logitech/mod.rs#L75-L79)) (tested on Lightspeed). S scans up to 7 because some receivers go past their maximum ([receiver.py L352-364](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L352-L364)); K allows index 7 ([hid-logitech-dj.c L22-23](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L22-L23)).
2. Error 08 (unknown device) on ping = empty slot; 09 or 04 = paired but not reachable. 1 for the exact split: S [base.py L847-854](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L847-L854); K treats 08 and 09 as not connected ([hid-logitech-hidpp.c L1001-1004](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1001-L1004)).
3. Reading names/kinds from the receiver works while the device sleeps (it answers from pairing data). This is what S and K do; a sleeping-device test was not seen.
4. Connect/disconnect events: sub id 41 from the slot; bit 6 of the first data byte set = link lost. 2R: S [notifications.py L189-199](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/notifications.py#L189-L199), K [hid-logitech-hidpp.c L498-504](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L498-L504), BU [raw.rs L117](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/raw.rs#L117).
5. Events only come if the receiver's notification flags are on (register 00, wireless bit) and existing devices are announced after writing 02 to register 02. **Both are writes** to the receiver. K does both ([hid-logitech-dj.c L1306-1330](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L1306-L1330), [hid-logitech-dj.c L1397-1418](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L1397-L1418)), S too ([receiver.py L222-255](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L222-L255)). We can avoid them by polling slots.

27 MHz receivers have no pairing registers; S reads the id from udev ([receiver.py L569-576](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L569-L576)). Leave them out.

## Battery details

Order when a device has several. **D**: K tries 1000, 1004, 1001, 1F20 ([hid-logitech-hidpp.c L4359-4369](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4359-L4369)); S tries 1000, 1001, 1004, 1F20 ([hidpp20.py L2182-2188](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2182-L2188)); T 1000, 1001, 1004 ([HidppDevice.cs L177-183](https://github.com/andyvorld/LGSTrayBattery/blob/5d730a9fd6d8b47d4a0727131bfa4f15b9560fc9/LGSTrayHID/HidppDevice.cs#L177-L183)). Feature counts in S dump files: 1000 in 60, 1004 in 22, 1001 in 8, 1F20 in 6 (our count; one device can have several files).

**0x1000 status** (2R: S [common.py L640-647](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/common.py#L640-L647), K, BU [raw.rs L427-436](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/raw.rs#L427-L436)): 0 discharging, 1 recharging, 2 almost full, 3 full, 4 slow recharge, 5 invalid battery, 6 thermal error, 7 other charge error (7: K and BU only).
- Percent is 0 = **unknown** while not discharging (2R: K [hid-logitech-hidpp.c L1233-1235](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1233-L1235), BU [raw.rs L417](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/raw.rs#L417); M says the same). Never show 0%.
- K invents 100% at status 3; we should show "full" without a number.
- Some devices report only a few steps (1: M, MX Master 3 [hidpp.py L77-78](https://github.com/pcolman/mx-battery/blob/8b83509fbb9239304072f4b971ac2a26a9e14851/mxbattery/hidpp.py#L77-L78)).

**0x1004 charging byte.** K [hid-logitech-hidpp.c L1643-1662](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1643-L1662) and BU [raw.rs L405-411](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/src/hidpp/raw.rs#L405-L411): 0 discharging, 1 charging, 2 charging slowly, 3 complete, 4 error. S reads the same byte with the 0x1000 table (2 almost full, 4 slow recharge): **D for values 2 and 4**; 0, 1, 3 are 2R. Level bits 1 critical, 2 low, 4 good, 8 full: 2R (S [hidpp20.py L2254-2263](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2254-L2263), K [hid-logitech-hidpp.c L1584-1587](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1584-L1587)). If the capability says "no percent", show the level only. S substitutes a number for percent 0 ([hidpp20.py L2265](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2265)); we must not.

**0x1001 flags.** Bit 7 external power, low bits 0 charging / 1 full / 2 not charging; bit 3 fast; bit 5 critical: 2R (S, K). Bit 4: **D** - S and K say slow/trickle, R names value 0x10 wireless charging ([hidpp20.h L163-167](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.h#L163-L167)). The device gives **no percent**: every percent is a table estimate (K [hid-logitech-hidpp.c L1480-1513](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1480-L1513), S [hidpp20.py L2280-2300](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2280-L2300)); K warns the curve may not fit ([hid-logitech-hidpp.c L1482-1485](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1482-L1485)). Show volts, or mark as estimate.

**0x1F20 flags.** 01 = discharging, 03 = charging: 2R. 07: **D** (K full [hid-logitech-hidpp.c L1927-1928](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1927-L1928); S reads bit1 = recharging [hidpp20.py L2275-2276](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L2275-L2276)). Bit0 clear = no valid value (S). A headset that is off answers with an error (1: S [hidpp20.py L1912-1917](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1912-L1917)).

**Register 07 charge code** (second byte): 00 discharging, 21 charging, 22 full: 2R (S [hidpp10.py L256-266](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10.py#L256-L266), K [hid-logitech-hidpp.c L712-741](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L712-L741)). 24/25 charging and 26 full: 1 (K; S's bit masks do not give the same result: D for 24-26). Level is 4 steps, not percent.
**Register 0D** status: top two bits of the third byte, 0 discharging, 1 charging, 2 full, 3 error: 2R (K [hid-logitech-hidpp.c L772-793](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L772-L793), R [hidpp10.c L486-498](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp10.c#L486-L498); S's values 30/50/90 agree).
A device may have 07, 0D, both or neither: S tries and remembers ([hidpp10.py L94-112](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10.py#L94-L112)).

Unsolicited battery events (software id 0) exist for 1000/1001/1004/1F20 and registers 07/0D (K [hid-logitech-hidpp.c L4199-4221](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4199-L4221), S [base.py L619-632](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L619-L632)). Turning on 1.0 battery events is a write ([hid-logitech-hidpp.c L669-673](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L669-L673)).

Not covered: S also handles a newer "Centurion" headset framing (report 0x50/0x51, own battery feature 0x0104): 1 (S [base.py L99-109](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L99-L109)). K has a separate driver for one such headset's battery ([hid-logitech-headset.c L1-30](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-headset.c#L1-L30)). Leave out.

## Device names

Order: feature 0x0005 (awake device) else receiver register (works for 1.0 devices and, per the design, sleeping ones). Name part replies hold up to 16 bytes per long report; loop by offset. Names are private: never log in full.

## Reply matching and software id

- A reply repeats device index, feature index and function+software id. 2R: K [hid-logitech-hidpp.c L482-487](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L482-L487), R [hidpp20.c L174-177](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L174-L177), S (compares both bytes [base.py L769](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L769)).
- Software id 0 = event from the device. 2R: S [base.py L629-630](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L629-L630); T and BU follow the same.
- Register replies repeat sub id and register. For B5 also check the first parameter, or one slot's answer is taken for another (S [base.py L771-777](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L771-L777)).
- **Register and root calls to the receiver have no software id**: two programs asking the same register cannot be told apart.
- All openers of a hidraw node see all replies; S drains old input before each request ([base.py L866-894](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L866-L894)) and locks only inside its own process.

| Software id | Used by | Source |
|---|---|---|
| 01 | Linux kernel | [hid-logitech-hidpp.c L42-43](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L42-L43) |
| 07 | OpenRGB | [LogitechHIDPP20Controller.h L72](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/LogitechController/LogitechHIDPP20Controller/LogitechHIDPP20Controller.h#L72) |
| 08 | libratbag | [hidpp20.c L132](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L132) |
| 0A | LGSTrayBattery, mx-battery | [HidppDevices.cs L18](https://github.com/andyvorld/LGSTrayBattery/blob/5d730a9fd6d8b47d4a0727131bfa4f15b9560fc9/LGSTrayHID/HidppDevices.cs#L18), [hidpp.py L34](https://github.com/pcolman/mx-battery/blob/8b83509fbb9239304072f4b971ac2a26a9e14851/mxbattery/hidpp.py#L34) |
| 0B | Solaar, W | [base.py L897-915](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L897-L915), [hidpp.rs L20](https://github.com/renanleonel/windows-taskbar-battery/blob/bff8589c936b13aa6271df7326a10e78929851db/src/logitech/hidpp.rs#L20) |
| 0D, 0F | G HUB, device firmware (1: S comment) | [base.py L902-906](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L902-L906) |

We should pick an unused one (for example 0C) and match it strictly.

## Errors

| Kind | Reply | Verdict |
|---|---|---|
| 1.0 | `10 dev 8F subid register code` | 2R: S [base.py L730-746](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L730-L746), K [hid-logitech-hidpp.c L489-496](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L489-L496) |
| 2.0 | `11 dev FF featureIndex func+swid code` | 2R: S [base.py L747-767](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L747-L767), K, R [hidpp20.c L179-184](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L179-L184) |

1.0 codes (S [hidpp10_constants.py L129-141](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp10_constants.py#L129-L141), R [hidpp-generic.h L56-68](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp-generic.h#L56-L68)): 01 bad sub id (also how a 1.0 device answers a ping), 02 address, 03 value, 04 connect failed, 05 too many, 06 exists, 07 busy, 08 unknown device, 09 resource error, 0A unavailable, 0B parameter, 0C wrong PIN.
2.0 codes (S [hidpp20_constants.py L281-290](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20_constants.py#L281-L290), R [hidpp-generic.h L70-79](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp-generic.h#L70-L79)): 01 unknown, 02 argument, 03 range, 04 hardware, 05 internal, 06 feature index, 07 function, 08 busy, 09 unsupported.
Both tables: two sources; which codes were seen on hardware is not recorded.

## Sleeping devices

- Timeouts: S waits 0.9 s for the receiver, 4 s for a device ([base.py L126-133](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/base.py#L126-L133)); K waits 5 s ([hid-logitech-hidpp.c L324-328](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L324-L328)); T 100 ms; W 600 ms.
- W: the first request to a sleeping device can time out and wake it; it retries twice for unknown devices and does not wake known ones, to save battery ([mod.rs L86-98](https://github.com/renanleonel/windows-taskbar-battery/blob/bff8589c936b13aa6271df7326a10e78929851db/src/logitech/mod.rs#L86-L98)). 1.
- On no answer K marks the battery offline and status unknown ([hid-logitech-hidpp.c L4498-4508](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4498-L4508)). For us: "not responding", never the last value as live. A silence check needs a known-answered request (rules H6): the ping is one (S, K).
- Feature indices can be cached per device, but a slot can be re-paired: check wpid again after a reconnect.

## What Linux already does

`hid-logitech-dj` splits supported receivers into one HID device per paired device ([hid-logitech-dj.c L848-874](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L848-L874)); `hid-logitech-hidpp` then binds to every such child ([hid-logitech-hidpp.c L4917](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4917), 27 MHz at #4932) plus a listed set of USB and Bluetooth ids ([hid-logitech-hidpp.c L4934-5056](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4934-L5056)). Each gets a `power_supply` if a battery read works ([hid-logitech-hidpp.c L4336-4432](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4336-L4432)).

| Case | Kernel battery? |
|---|---|
| Unifying C52B/C532, Nano C52F/C534, gaming C531/C537, Lightspeed C539 C53A C53F C541 C543 C545 C547 C54D, 27 MHz | Yes, if the child answers ([hid-logitech-dj.c L2075-2145](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L2075-L2145)) |
| **Bolt C548** | **No**: not in the DJ list above; only quirk/multitouch entries ([hid-quirks.c L149](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-quirks.c#L149)) |
| Nano C518 C51A C521 C525 C526 C52E C535, Lightspeed C53D | No DJ entry in this commit |
| Wired USB in the list (G403, G502 LS, G502 X, G703, G900, G903, G Pro family, MX Vertical, G915 TKL, G935 and others) | Yes ([hid-logitech-hidpp.c L4934-4973](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4934-L4973)) |
| Bluetooth ids in the list (MX Master, M720, MX Keys, many) | Yes ([hid-logitech-hidpp.c L4975-5056](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4975-L5056)) |
| Other wired or Bluetooth ids | No HID++ battery from this driver (another driver or plain HID battery may exist: not checked) |
| PRO X 2 headset | Own driver ([hid-logitech-headset.c L300-304](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-headset.c#L300-L304)) |

The entry: name `hidpp_battery_N` ([hid-logitech-hidpp.c L4418](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4418)); parent is the device's HID node ([hid-logitech-hidpp.c L4423](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4423)); scope "device", online, status, model name (without "Logitech "), manufacturer, serial, and then capacity **or** capacity level, plus voltage for 1001/1F20 ([hid-logitech-hidpp.c L1789-1848](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L1789-L1848), [hid-logitech-hidpp.c L4394-4410](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-hidpp.c#L4394-L4410)). Capacity from 1001/1F20 is a voltage estimate.

**So we do not do it twice:** on Linux, for each HID node, first look for a `power_supply` under it; if present, read that and send nothing. Do our own HID++ only for Bolt, unlisted receivers and unlisted direct ids. Note the kernel's `online` = 0 and "unknown" status must map to not-current.

Bolt in the kernel: BU's README says support was merged for 7.3-rc1 and reverted in 7.3-rc6 ([README.md L22-31](https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/README.md#L22-L31)). 1 source; I could not open the two commits. The checked tree (`204d9a62`) has no Bolt DJ entry. Re-check per kernel version at run time (look for the `power_supply`, not the kernel number).

A child's hidraw node can also carry HID++: the DJ driver overwrites the device index ([hid-logitech-dj.c L1466-1481](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L1466-L1481)); receiver reports also reach the receiver's hidraw ([hid-logitech-dj.c L1738-1743](https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/hid-logitech-dj.c#L1738-L1743)).

## Running next to Solaar, G HUB, libratbag, OpenRGB

- Reads are safe to share if we match strictly and ignore the rest. Another client's long request can still make a device busy (error 07/08); report it, do not retry silently.
- Notification flags and settings are shared state: a second program writing them changes what the first sees. We write none.
- S keeps settings and re-applies them (1: S, `persist` flags e.g. [settings_templates.py L1299](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L1299)); a later DPI write by us may be undone. Confirm by read-back and say so.

## Windows and macOS

- Windows: two collections per interface (above). G HUB runs beside W and T; own software id needed. 2R for reading battery this way (T, W), W with tested devices.
- macOS: needs Input Monitoring permission, even read only; open shared, never seize (1, M [README.md L48-52](https://github.com/pcolman/mx-battery/blob/8b83509fbb9239304072f4b971ac2a26a9e14851/README.md#L48-L52), [machid.py L168](https://github.com/pcolman/mx-battery/blob/8b83509fbb9239304072f4b971ac2a26a9e14851/mxbattery/machid.py#L168)). S says its macOS support is limited ([installation.md L16-19](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/installation.md#L16-L19)).
- Bolt on Windows/macOS: claimed by several small apps found by search; I did not verify any.

## Settings for later (not in the first version)

| Feature | What | Functions | Verdict |
|---|---|---|---|
| 0x2201 DPI | list, current, set | f1 list, f2 get, f3 set | 2R: S [settings_templates.py L1061-1085](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L1061-L1085), R [hidpp20.c L1508-1511](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L1508-L1511); dump [G305 Lightspeed Wireless Gaming Mouse 4074.text L55-57](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/G305%20Lightspeed%20Wireless%20Gaming%20Mouse%204074.text#L55-L57) |
| 0x8060 report rate | list mask, get, set (ms) | f0, f1, f2 | 2R: S [settings_templates.py L592-621](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L592-L621), R [hidpp20.c L1705-1707](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L1705-L1707); dump lists it |
| 0x8061 extended rate | | | 1: S [settings_templates.py L625-631](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L625-L631) |

S notes both need onboard profiles off to take effect ([settings_templates.py L1064](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L1064)).

## Dangerous: put on the denylist

| What | Where | Source |
|---|---|---|
| Firmware update | features 00C0-00C3, 00D0 | [hidpp20_constants.py L48-52](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20_constants.py#L48-L52) |
| Device reset | 1802 | [hidpp20_constants.py L60](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20_constants.py#L60) |
| Change host (device leaves this computer, no reply) | 1814 | [settings_templates.py L1295-1301](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L1295-L1301) |
| Persistent key remap; hidden features | 1C00; 1E00 | [hidpp20_constants.py L85-88](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20_constants.py#L85-L88) |
| Onboard profiles (writes flash); allowed since 2026-12-24 as [below](#stored-profiles) | 8100 | [hidpp20_constants.py L159](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20_constants.py#L159) |
| Pairing lock / unpair / discovery | registers B2; Bolt 2C1, C0 | [receiver.py L331-337](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L331-L337), [receiver.py L512-532](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/receiver.py#L512-L532) |
| Any register write (80, 82) and any feature not listed as a read above | | rule: fail closed |

## Ready, not ready, risky

**Ready to build** (2R, read only):
- Read the kernel's `power_supply` on Linux where present.
- Ping, root lookup, 0x0005 name/kind, 0x1000, 0x1004 (values 0, 1, 3), over Unifying/Bolt/Lightspeed slots and direct devices.
- Names from the Unifying receiver register.

**Not ready:**
- Bolt receiver registers (1 source); slot ping works without them.
- 0x1001 and 0x1F20 as percent (estimate); show voltage or mark it.
- 0x1004 values 2 and 4; 1F20 flag 07; register 07 codes 24-26.
- HID++ 1.0 registers: 2R but old devices; do after 2.0.
- All settings. Bluetooth usage page and macOS: capture first.

**Risky:**
- Shared hidraw with Solaar/G HUB/kernel: wrong reply taken as ours.
- Register calls carry no software id.
- Waking sleeping devices drains them.
- Showing 0% while charging on 0x1000.
- Test recordings must come from real devices (rules E); Solaar dumps are decoded text, not byte captures.

## Settings: checked while building (2026-12-23)

New source: **L** PixlOne/logiops `d3a6685e`, GPL-3.0; `AdjustableDPI.cpp`, `SmartShift.cpp`. Its author tested it
on MX mice. Independent of S. Facts only.

| Command | Request | Reply | Sources |
|---|---|---|---|
| 8100 mode | f2 | 1 profiles, 2 host | S, R [hidpp20.c L2058-2080](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L2058-L2080) |
| 2201 list | f1 sensor | sensor, values; over 0xE000 = step | S, R, L |
| 2201 get, set | f2 sensor; f3 sensor hi lo | sensor, value, default | S, R, L |
| 8060 list, get, set | f0; f1; f2 ms | mask (bit n = n+1 ms); ms | S, R |
| 2110 get, set | f0; f1 mode ad 0 | mode (1 free, 2 ratchet), ad | S, L |
| 2111 get, set | f1; f2 mode ad torque | mode, ad, torque | S, L |
| 8070 info | f0 | zones, nv(2), ext(2); ext bit 0 = effect can be read | S, R |
| 8070 zone, effect | f1 zone; f2 zone index | index, location(2), count; zone, index, id(2), caps(2), period(2) | S, R |
| 8070 get, set | f14 zone; f3 zone effect params(10) store | zone, effect, params | S, R |

- **D** 8070: the effect byte of get and set is the zone's index for S, the effect id for R. The store byte is 0
  for S, 1 (RAM and flash) for R.
- 8070 parameters (S and R agree): static colour 0-2; breathing colour 0-2, period 3-4, intensity 6; cycle period
  5-6, intensity 7. Intensity 0 means 100 (R).
- One source only, not used: 1990, and 0xFF as "never free the wheel". 2202, 8061 and 8040 have a second one since
  2026-12-24 (below); 1982 has Logitech's own paper since then, and is used.
- 8071: no read-back (S).
- The wheel, rate and resolution are set again by S after a reconnect: they are not kept.

## Stored profiles

Checked 2026-12-24. Sources that did not take it from each other: **S**, **R** ([hidpp20.c L1791-2055](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.c#L1791-L2055)), **P** hex-dump/perihub
`b1e940cd`, **OL** AprilNEA/OpenLogi `7e4aa67d` (write test `adb698d8`), **C** charlotte `3043dd52` (`modules/logitech-hidpp/CLEANROOM.md`),
**G** rgbgui (`source/src/devices/g502.rs`). S has it in [hidpp20.py L1640-1730](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1640-L1730). Facts only.

| 8100 function | What |
|---|---|
| f0 | memory, profile format, macro format, profiles, factory profiles, buttons, sectors, sector size |
| f1, f2 | set, get the mode: 1 the mouse's profiles, 2 the computer. Not stored |
| f3, f4 | choose, get the profile in use (sector number; 01xx is the factory's) |
| f5 | read 16 bytes of a sector. The last ones of a 255-byte sector are read from 239 |
| f6, f7, f8 | begin (sector, offset, length), 16 bytes each, end |
| fB, fC | get, choose the DPI step |

| Bytes of a profile | What |
|---|---|
| 0 | milliseconds between two reports |
| 1, 2 | the step used at first, the step while the shift button is held |
| 3-12 | five DPI steps, low byte first; 0 is none |
| 32-95, 96-159 | 16 buttons of 4 bytes, and the same while G-shift is held |
| last two | checksum, CRC-16/CCITT-FALSE, high byte first |

A button: `80 01` mouse button (bit mask), `80 02` key with modifiers, `80 03` media key, `90` the mouse's own action, `00` macro, all `FF`
nothing (P, OL, G). Sector 0 is the list: sector, on or off, ended by `FF FF`, with the same checksum.

**What a button does to the mouse itself** (first byte `90`, then): `01` scroll left, `02` scroll right, `03` DPI up, `04` DPI down, `05` next DPI step, `06` the first step,
`07` the shift step while held, `08`, `09`, `0A` next, previous, next profile and round again, `0B` the second layer while held, `0C` shows the battery, `0D` a certain profile,
`10`, `11` wheel down, up. The last two bytes say nothing: `00 00`, `FF FF` and `FF 00` were seen; we write `00 00`. Byte 9 of the memory's answer: the low two bits are 2 when there is a second layer, the next
two are 2 when there is a shift step. Sources: [popular-mice.md](../../popular-mice.md), "Sources for the two columns that are new".

**Format 7** (G Pro X Superlight 2, 255 bytes): the same things in other places.

| Bytes | What |
|---|---|
| 0, 1 | the rate by the receiver and by cable, as a number: 0 to 6 for 125 to 8000 a second |
| 2, 3 | the first step, the shift step |
| 4-28 | five steps of five bytes: left-right, forward-back (low byte first), lift-off distance (1 low, 2 medium, 3 high) |
| 48-111, 112-159 | 16 buttons, and 12 for the second layer |
| 253, 254 | the same checksum |

**Lights** (from byte 208, four blocks of eleven bytes): `00` off; `01 R G B`; `0A R G B`, period in milliseconds (high byte first), a form, brightness; `03`, five zeros, period, brightness. Which
block is which light: [popular-mice.md](../../popular-mice.md), note 4.

What was done on real mice (more in [popular-mice.md](../../popular-mice.md)):

| Mouse, connection | Format/size | What | Source |
|---|---|---|---|
| G502 X Lightspeed, receiver C547 | 3/255 | DPI 2400 to 2450, read back, kept after replugging, put back | [P 385](https://github.com/hex-dump/perihub/issues/385) |
| G502 X Lightspeed, cable C098 | 3/255 | DPI, buttons, macro, whole copy put back | [P 15](https://github.com/hex-dump/perihub/issues/15) |
| G502 X Lightspeed | 3/255 | name changed and put back, sectors equal | [OL 1712](https://github.com/AprilNEA/OpenLogi/pull/1712) |
| G502 X Plus | 5/255 | DPI | [P 149](https://github.com/hex-dump/perihub/issues/149) |
| G502 Lightspeed, receiver C539; a G403 | 3/255 | DPI and rate, kept after power off | [OL 1892](https://github.com/AprilNEA/OpenLogi/pull/1892) |
| G502 Lightspeed | 3/255 | buttons | G |
| G502 Hero | 2/256 | an edit read back, the whole put back | C |
| G305, G Pro X Superlight, receiver | 3/255, 4/255 | saving | [P 363](https://github.com/hex-dump/perihub/issues/363), [P 350](https://github.com/hex-dump/perihub/issues/350) |

Format 1/256 is in R, and in P as experimental. Format 10/255 is a G502 X Lightspeed with newer firmware (MPM 30.01):
a DPI step was changed on a real one and kept after power off ([OL 2663](https://github.com/AprilNEA/OpenLogi/pull/2663)), and
[S 3395](https://github.com/pwr-Solaar/Solaar/pull/3395) read a real one and gives it the layout above. Nobody was seen to change the
rate of a G502 X Lightspeed, nor the buttons of one with format 10.

**Known harm.** A G403 refused its own profiles after the computer's mode until its list was written again (OL 1892). P notes that a PRO X 2
loses its button assignments in that mode. So a mouse with its own profiles is not switched.

**Other features with a second source now:** 2202 and 8061 (S, OL), 8040 (S, OL, P). Nobody was seen to use them, so each says that it is not tried.

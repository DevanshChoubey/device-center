# VIA / QMK raw HID: research input

Researched 2026-12-23. Documentation only. Facts in our own words; no code or text copied.

## Sources

| Key | Project, commit | Licence | Real-hardware evidence |
|---|---|---|---|
| Q | qmk/qmk_firmware `8994cbeb` (firmware side) | GPL-2.0-or-later ([via.c L3-6](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L3-L6)) | None in the files used |
| A | the-via/app `f97a6738` (host side) | GPL-3.0 (LICENSE) | None in the files used |
| D | the-via/keyboards `9a9b0e35` (definitions) | GPL-3.0 (LICENSE) | None |
| Y | bskaplou/vitaly `e851da22` | MIT | README shows output from real keyboards: Keychron K6 Pro, silakka54, Corne v4 ([README.md L91-105](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L91-L105)) |
| B | Sora-bluesky/kbd-signal `09a3e26f` | MIT | States measurements on Keychron K8 Pro and Q1 HE 8K ([README.md L244-250](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/README.md#L244-L250)) |
| V | vial-kb/vial-gui `aef8222a` (host) | GPL-2.0-or-later (file headers) | None used |
| VQ | vial-kb/vial-qmk `dd43959a` (firmware fork of Q) | GPL-2.0-or-later | None used |
| KC | Keychron/qmk_firmware, branch `wireless_playground`, `666862cb` | GPL-2.0 (LICENSE) | None used |
| F | ferloom/Wireless-Device-Battery-Monitor `64b34d0e` | GPL-3.0 | Says a mouse reading was checked on real hardware; not the keyboard path |
| I | team-mirae/ikarosu `dfaa99e2` | MIT | "Tested on macOS only" ([README.md L32](https://github.com/team-mirae/ikarosu/blob/dfaa99e22dd42e195b8f8d511ed33e70cf4f2904/README.md#L32)); HHKB with Vial-style firmware |

**Independence.** Q and A are two sides of one protocol, made by the same community: they count as **one** source. V and VQ are descendants. Y and B are separate programs, but written from Q, so they are not independent sources either. What they add is a result **seen** on a real keyboard.

Verdicts: **1R** = one source, seen on a real keyboard (Q defines it, and a client written from Q or Vial recorded an answer). **1** = one source, no recorded answer. **D** = sources disagree.

So, from these sources alone, no VIA command has two independent ones. Others were found later the same day: next section.

## Sources for changes

Added 2026-12-23, after the owner asked that keys and lights can be changed. What was looked for: programs and firmware that other people wrote, and where somebody says what a real keyboard did.

| Key | Project, commit | Licence | Derived from | Real keyboard |
|---|---|---|---|---|
| P | PRK Firmware: picoruby/picoruby `3e161879`, [via.rb](https://github.com/picoruby/picoruby/blob/3e161879fb6f03486d11b339ebf4d6ca37623d79/mrbgems/picoruby-prk-via/mrblib/via.rb) | MIT | Own firmware in Ruby; follows the protocol, no code of Q | OLSK60 (Adafruit KB2040), see R |
| R | remap-keys/remap `6f41d2f4` | AGPL-3.0, not for commercial use without leave; read for facts only | Own web client in TypeScript; names Q as its reference | "loaded correctly from Remap and rewritten with no problems", with P: [prk_firmware issue 116](https://github.com/picoruby/prk_firmware/issues/116#issuecomment-1187302191) |
| M | HaoboGu/rmk `a7f3bf40` | MIT or Apache-2.0 | Own firmware in Rust | Many boards run it; no report of a single change was found |
| U | Univa/rumcake `d73468f7` | MIT | Own firmware in Rust, version 12 | None found |
| K | puppe1990/keychron-control `068ecf25` | MIT | Own client in Rust | Keychron K3 Pro: keys "with readback", light "apply and save to EEPROM" ([README.md L3-L25](https://github.com/puppe1990/keychron-control/blob/068ecf257014710c05f244da641d97b90f11d593/README.md#L3-L25)) |
| O | daefron-cmd/DOIO-KB03-01-editor `5d17c418` | GPL-2.0 | Own client in Python | DOIO KB03-01: ["Verified behavior"](https://github.com/daefron-cmd/DOIO-KB03-01-editor/blob/5d17c41880840b33db98862eda32ca86e6457018/docs/KB03_led_findings.md#L3-L14), light read, set and kept; keys read ([core.py L15-L22](https://github.com/daefron-cmd/DOIO-KB03-01-editor/blob/5d17c41880840b33db98862eda32ca86e6457018/core.py#L15-L22)) |
| L | linder3hs/lofree-flow-2 `ebf12833` | MIT | Own client in Swift | Lofree Flow 2, version 12: backlight set, and kept "across mode switches and reboots" ([README.md L44-L46](https://github.com/linder3hs/lofree-flow-2/blob/ebf1283358d14427b133aa9c725f710f514d5d98/README.md#L44-L46)) |
| H | FrameworkComputer/qmk_hid `621ef711` | BSD-3-Clause | Own client in Rust, by the maker of the keyboards | Framework 16 numpad, and one Keychron: backlight read ([README.md L111-L121](https://github.com/FrameworkComputer/qmk_hid/blob/621ef71153b118ca5bf81620af2e6a1e7f11786b/README.md#L111-L121)) |

Not counted: srwi/qmk-via-api, whose README says that parts come from the VIA app; Vial (V, VQ), a fork of Q; juarendra/VIA-Arduino `17b5d097`, own firmware that was only compiled. All of them had Q's definition of the protocol before them, as every speaker of a protocol has. What makes two of them count is that they were written apart and that a real keyboard did what they say.

| Command | Real keyboard | Second | Result |
|---|---|---|---|
| 04 read one key | O | P | on |
| 05 set one key | R with P (version 9) | K (version 12, reads back); A, one way for all versions from 8 on ([keyboard-api.ts L249-L268](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L249-L268)) | on, versions 9 to 13 |
| 12 read the map | Y | M | on |
| 07/08 03, RGB matrix | B, O, K | K, H, U | on, from version 11 |
| 09 03, keep it | O | K, H | on, from version 11 |
| 07/08 01, backlight | L (set), H (read) | R | on, from version 11 |
| 09 01, keep it | L | R | on, from version 11 |
| 07 80 to 83, light up to version 10 | B (Keychron K8 Pro) | V, Y (constants), A | **on**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree: set, read back, then kept once; "not tried", see below |
| 09 alone, keep it up to version 10 | Y says "persisted" on a Corne v4, not that it was there after a restart | V; since 2026-12-24 also vitaly e851da22 | **on**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree: with it |
| 07/09 02, light below (rgblight) | none | R ([Commands.ts L124-L345](https://github.com/remap-keys/remap/blob/6f41d2f4/src/services/hid/Commands.ts#L124-L345)) and U ([mod.rs](https://github.com/Univa/rumcake/blob/d73468f7cf7efe4559a9698a4f8fc8c53594b187/rumcake/src/via/protocol_12/mod.rs)): the same numbers for brightness, effect, speed and colour | **on**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree: from version 11. Real: mymakercorner/nazg f4710d78, `CLAUDE.md` L186 |
| 07/09 05, LED matrix | none | U and Q; R has it commented out | **on**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree: from version 12. No real keyboard on record: "not tried" |
| 14/15 knobs | O says it reads and sets them | none that is not a fork | **off** |

Without 09, a change of the light before version 11 would be gone after the keyboard was unplugged, and nothing would say so. So the light of these keyboards was only read until 2026-12-24; now it is set, read back and kept with one `09`, and the page says that nobody tried it.

Vial keyboards with an RGB matrix have commands of their own (`07 41`, `08 41`, then `09`). Y set the effect and the speed on a Corne v4 and read them back; it says "persisted", not that they were there after a restart. **Off** for the same reason as version 10.

### Tests an owner could run

Each settles one row. With any VIA program (not Device Center), and the keyboard on its cable:

1. **Light up to version 10** (for example a Keychron K8 Pro or Q1 with its first firmware): change the brightness, save, unplug the keyboard, plug it in again. Is the brightness still the new one? The program should be one that is not a fork of VIA, or the bytes it sent should be recorded: `07 80 xx`, then `09`.
2. **rgblight** (a light under the keyboard, version 11 or higher): set brightness, effect and colour with Remap, unplug, plug in, look. Remap sends `07 02 ..` and `09 02`.
3. **LED matrix**: the same with `07 05 ..` and `09 05`.
4. **Knobs**: read a knob with `14`, set it with `15`, read it again, and turn it.
5. **Versions 10 and 11**: change one key and read it back. It is on, but nobody was seen to do it.
6. **Light of a Vial keyboard**: `vitaly rgb -e 6 -p`, unplug, plug in, `vitaly rgb -i`. Is the effect still 6?

### Which key is it

VIA answers by row and column, and tells neither how many there are nor what is printed on a key.

- **How many**: from D, by USB ids. Only numbers are taken: ids, rows, columns, and which places have a key (`via/boards.txt`, 2051 boards, made by `scripts/via-boards.py`). D is GPL-3.0; numbers are facts, as with the other sources in `LICENSING.md`, and the app needs no network for it. The coordinator decided on 2026-12-23 that the list ships (not the owner): this project is AGPL-3.0-or-later, and section 13 of GPL-3.0 allows the combination even if the list is more than facts. It is named in `NOTICE`.
- **USB ids are not unique**, so the size is checked before the map is believed (`via/size.rs`). The first key of every row and layer is read with 04 and compared with 12. Then:
  - From version 12 on, the places just inside and just outside the matrix are asked for. Q, M and U say 0 outside ([nvm_dynamic_keymap.c L85-L92](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/nvm/eeprom/nvm_dynamic_keymap.c#L85-L92)), and that proves the size. P has no such check and may stop, so version 9 is not asked.
  - Otherwise, for every other size up to 32 rows and columns, a key is looked for that would answer something else. If there is none, that size stays possible, and only the keys that are the same with both are changed: as a rule those of the first layer, when the upper ones are unused. The others are read only and say why.
  - If the map after a change shows that another key changed, that is reported with the key, nothing more is sent, and no key of that keyboard is changed any more.
  - What is left: a keyboard with the same USB ids and another size that gives the same answers to all of this in its first layer.
- **What is printed**: not in D either. A key is named after what it types in the first layer, with its row and column: "Layer 2, row 2, column 1: Q".
- **A keyboard that is not in D** and says version 9 is asked whether it is a Vial one. That holds its own definition: `FE 00` gives the version of Vial (4 bytes, lowest first; only 6 is followed), `FE 01` its length, `FE 02` with a number each part of 32 bytes. It is JSON in an xz file with a checksum: rows, columns and layout. Real: Y reads it from a silakka54 and a Corne v4 ([README.md L389](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L389)); second: M answers the same way ([vial.rs L24-L51](https://github.com/HaoboGu/rmk/blob/a7f3bf408193121722dce00477af4b1034a5bd85/rmk/src/host/via/vial.rs#L24-L51)). These answers do not repeat the question, so a keyboard in D is not asked.
- **Any other keyboard** is not changed.

### Codes of keys

Plain keys, held modifiers and media keys have the same codes in P (version 9), M, U (version 12) and Q. Keys for macros changed their codes with version 12, those for layers with version 11, and Vial uses the new ones with version 9. They are named from then on; before, they are "unknown". They can be put back in any version, because the bytes are.

Screen brighter (BD) and darker (BE), browser (B5), mail (B1), calculator (B2), sleep (A6) and wake (A7) are in the maker's own firmware source, Keychron/qmk_firmware 57e682ca [keycodes.h:269-293](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/quantum/keycodes.h#L269-L293).
OpenMouse-Project/keyboard-protocol 518e27c7, `src/via/index.ts` L105-L128, has the same for every version. They are offered from version 11 on, and on Vial keyboards.

**Layer keys, and tap and hold** (2026-12-29), from version 11 on and on Vial: `0001` the same as in the layer below, `5220` + layer while held, `5260` + layer on and off, `2000` + modifiers x 256 + key, and `4000` + layer x 256 + key. The official source is
Keychron/qmk_firmware 57e682ca [keycodes.h L41-L60, L106](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/quantum/keycodes.h#L41-L60); OpenMouse-Project/keyboard-protocol 518e27c7, `src/keychron/keycodes.ts` L6-L77, has the maker's four tables, and the one for version 11 is the same as for 12. Nobody is known to have tried them from here.
A layer that is on is found again only through a key, so every change is checked against the map that is read right before it (`dc-core/src/layers.rs`):
- While held (`5220`, `4000`): the same key must be `0001` on that layer. The other layers do not count, because the firmware remembers in which layer a key was pressed ([action_layer.c L318](https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/quantum/action_layer.c#L318), `store_or_get_action`; the option that turns
  this off, `STRICT_LAYER_RELEASE`, is set by no board of Keychron). That matters for keyboards with one first layer for Mac and one for Windows.
- On and off (`5260`): only from layer 1, and the same key must be `0001` on every layer above.
- As long as a key leads to a layer, the same key stays `0001` there. A layer that the keyboard does not have (answer to 11), or that is not above the key, is refused.
- The original always goes back, also when it leads to a layer where the key does something of its own: it was so before.
- `5200` (to a layer for good), `5240` (another first layer) and the one for the next key only are shown, not offered.

The codes that start the firmware update or erase the memory when pressed (7C00 to 7DFF; before version 12, 5C00 to 5FFF) are never written, not even back. A key that has one is left alone.

## Detection

| Fact | Verdict and sources |
|---|---|
| HID usage page FF60, usage 61 | 1R: Q [usb_descriptor_common.h L44-49](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/tmk_core/protocol/usb_descriptor_common.h#L44-L49), A [node-hid.ts L19-25](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/shims/node-hid.ts#L19-L25), B measured [via.py L21-22](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L21-L22); [README.md L40](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/README.md#L40) |
| Descriptor: one input and one output report, 32 bytes each, **no report id** | 1R: Q [usb_descriptor.c L458-478](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/tmk_core/protocol/usb_descriptor.c#L458-L478), [usb_descriptor.h L304](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/tmk_core/protocol/usb_descriptor.h#L304); A writes a 0 id byte + 32 [keyboard-api.ts L766-779](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L766-L779); B [via.py L44](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L44) |
| V-USB (small AVR) boards use 8-byte USB packets but the same 32-byte message | 1: Q [vusb.c L149-152](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/tmk_core/protocol/vusb/vusb.c#L149-L152) |
| FF60/61 alone does **not** mean VIA: any QMK raw HID firmware may use it. Confirm with command 01 | 1: A probes the version and drops a board that does not answer [devicesThunks.ts L148-158](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/store/devicesThunks.ts#L148-L158) |
| Over Bluetooth the raw interface did not appear (Keychron K8 Pro) | 1 (real): B [README.md L318](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/README.md#L318) |
| Linux needs a udev rule for hidraw | 1: B [README.md L40](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/README.md#L40) |

## Messages

`[command id, data ...]`, 32 bytes. The reply is the same buffer with values filled in ([via.c L487-489](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L487-L489)). Unknown command or value: first byte becomes FF ([via.c L479-483](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L479-L483)). 16-bit values are big-endian. Verdict: 1R (Q; Y checks FF [protocol.rs L79](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/src/protocol.rs#L79)).

- There is **no request id**. Match the echo of command (and channel/value id). Replies reach every program that has the interface open (1, real on Windows: B [via.py L200-214](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L200-L214)). A uses one queue per keyboard ([keyboard-api.ts L716-748](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L716-L748)).
- A keyboard's own code sees every command first and may change any meaning ([via.c L283-298](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L283-L298)).
- Some values or channels answer nothing useful or do not reject: see lighting.

## Commands

| Id | Name | Data -> reply | Verdict and sources |
|---|---|---|---|
| 01 | protocol version | -> hi, lo at bytes 1-2 | **1R**: Q [via.c L301-305](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L301-L305), A [keyboard-api.ts L231-238](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L231-L238), B (9 and 13 seen), Y (12 and 9 seen [README.md L96](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L96)) |
| 02 01 | uptime | -> 4 bytes | 1: Q [via.c L308-314](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L308-L314) |
| 02 02 | layout options | -> 4 bytes | **1R**: Q [via.c L316-322](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L316-L322), Y shows them for a Corne v4 (a Vial board) [README.md L428-440](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L428-L440) |
| 02 03 | switch matrix state | offset -> rows | 1: Q [via.c L324-350](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L324-L350). **Never send** (shows pressed keys) |
| 02 04 | firmware version | -> 4 bytes | 1: Q [via.c L352-358](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L352-L358) |
| 02 06 | keycodes version | -> 4 bytes | 1: Q [via.c L360-366](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L360-L366) |
| 03 02 | set layout options | 4 bytes | 1: Q [via.c L379-383](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L379-L383) |
| 03 05 | device indication (toggles lights/sound) | value | 1: Q [via.c L384-388](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L384-L388), [via.c L161-186](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L161-L186) |
| 04 | get keycode | layer,row,col -> code at bytes 4-5 | 1: Q [via.c L398-403](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L398-L403). A probe script for a real board uses it [via_probe.py L35-39](https://github.com/MoonZhe/Nut65/blob/d5fd9429e842e9ab4edd44e45ed80bf43f61b277/tools/via_probe.py#L35-L39) but no result is recorded |
| 05 | set keycode | layer,row,col,code | 1: Q [via.c L404-407](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L404-L407). Y documents the command but shows no result |
| 06 | keymap reset | | 1: Q [via.c L408-411](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L408-L411). A does not offer it ([keyboard-api.ts L27](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L27)) |
| 07 / 08 / 09 | custom set / get / save | see lighting | see lighting |
| 0A | EEPROM reset | | 1: Q, only if built with `VIA_EEPROM_ALLOW_RESET` [via.c L418-424](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L418-L424); A has it [keyboard-api.ts L558-560](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L558-L560); I uses it on a Vial-style board [via.rs L1-4](https://github.com/team-mirae/ikarosu/blob/dfaa99e22dd42e195b8f8d511ed33e70cf4f2904/cli/src/via.rs#L1-L4) |
| 0B | bootloader jump | | **D**: id defined, but current Q has no handler ([via.c L412-484](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L412-L484)); VQ jumps when unlocked [via.c L434-447](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.c#L434-L447); older or vendor firmware may too |
| 0C / 0D | macro count / buffer size | -> count; size hi, lo | **1R**: Q [via.c L425-434](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L425-L434), Y lists macros of a real board (Vial) [README.md L542-554](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L542-L554) |
| 0E | macro read | offset(2), size<=28 -> data from byte 4 | **1R**: Q [via.c L435-440](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L435-L440), Y as above |
| 0F | macro write | offset, size, data | 1: Q [via.c L441-446](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L441-L446), A [keyboard-api.ts L606-649](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L606-L649) |
| 10 | macro reset | | 1: Q [via.c L447-450](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L447-L450) |
| 11 | layer count | -> count at byte 1 | **1R**: Q [via.c L451-454](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L451-L454), Y shows 5 layers on a K6 Pro [README.md L91-99](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L91-L99). Absent before protocol 8; A then assumes 4 ([keyboard-api.ts L248-258](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L248-L258)), we should not |
| 12 | keymap buffer read | offset(2), size<=28 -> data from byte 4 | **1R**: Q [via.c L455-460](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L455-L460), Y prints a K6 Pro keymap [README.md L395-420](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L395-L420) ([protocol.rs L522-550](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/src/protocol.rs#L522-L550)) |
| 13 | keymap buffer write | offset, size, data | 1: Q [via.c L461-466](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L461-L466), A [keyboard-api.ts L357-369](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L357-L369) |
| 14 / 15 | encoder get / set | layer, id, direction | 1: Q, only with encoder map [via.c L467-477](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L467-L477) |
| 16 | UI sync request (sent **by** the keyboard) | | 1: A only [keyboard-api.ts L44-117](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L44-L117). Not in Q. Ignore unknown input reports |

Keymap layout: layer, then row, then column, 2 bytes each; offset = `2 * (layer*rows*cols + row*cols + col)` (1R: A [keyboard-api.ts L284-319](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L284-L319), V [keyboard_comm.py L199-208](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/protocol/keyboard_comm.py#L199-L208), Y). Rows and columns are not in the protocol: they come from the definition.

Q's handler states the 28-byte limit only in comments ([via.c L456-458](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L456-L458)); never ask for more. VQ checks it ([via.c L420-425](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.c#L420-L425)).

## Protocol version

| Version | Meaning | Source |
|---|---|---|
| 7 | A reads key by key | [keyboard-api.ts L144-146](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L144-L146), [keyboard-api.ts L260-269](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L260-L269) |
| 8+ | buffer read/write, layer count | same |
| 9 | "v2" lighting; seen on K8 Pro stock firmware; also what Vial reports | [README.md L246](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/README.md#L246), [via.h L42](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.h#L42) |
| 11+ | A uses v3 definitions and channels | [devicesThunks.ts L207](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/store/devicesThunks.ts#L207) |
| 12 | seen on a K6 Pro | [README.md L96](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L96) |
| 13 (0x000D) | current Q | [via.h L40-42](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.h#L40-L42); seen on Q1 HE 8K ([via.py L98-99](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L98-L99)) |

Treat an unknown (higher) version as unsupported for writes. The version changes when command ids change ([via.h L40-41](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.h#L40-L41)).

## Lighting

**v3 (protocol 11+)**: `07|08, channel, value id, data`; save: `09, channel`. Channels and ids ([via.h L88-125](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.h#L88-L125)):

| Channel | Values | Verdict |
|---|---|---|
| 1 backlight | 1 brightness, 2 effect | 1: Q [via.c L523-565](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L523-L565) |
| 2 rgblight | 1 brightness, 2 effect, 3 speed, 4 color (hue, sat) | 1: Q [via.c L603-655](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L603-L655) |
| 3 RGB matrix | same four | **1R** for get/set: Q [via.c L690-743](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L690-L743), B on Q1 HE 8K [via.py L96-125](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L96-L125) |
| 4 audio | 1 enable, 2 clicky | 1: Q |
| 5 LED matrix | 1 brightness, 2 effect, 3 speed | 1: Q |
| 0 custom | keyboard-specific | 1: Q [via.c L218-225](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L218-L225); meaning only from the definition |

- Effect 0 = off. Effect numbers depend on the firmware's enabled effects: take names from the definition.
- Set changes RAM only; 09 writes EEPROM (1: Q [via.c L657-659](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L657-L659), [via.c L721-746](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L721-L746); B never sends 09 for that reason [via.py L9-11](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L9-L11)).
- Brightness is scaled, so read-back may differ from what was sent (1R: Q [via.c L696-723](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L696-L723); B measured 44 -> 42 [via.py L346-354](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L346-L354)). A confirm rule must allow for this scaling, or compare the read-back before and after.
- A write to a wrong channel is not harmless: B saw state change and the handle fail (1, real: [via.py L112-118](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L112-L118)). Never guess a channel.
- Unknown value ids inside a channel are silently echoed by Q's get functions (no FF) ([via.c L695-713](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L695-L713)). An echo is not proof of support (B saw channel 0 answer [via.py L98-101](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L98-L101)).

**v2 (protocol up to 10)**: no channel: `07|08, value id, data`, save `09`.

| Ids | What | Verdict |
|---|---|---|
| 80 brightness, 81 effect, 82 speed, 83 color | rgblight or RGB matrix | **1R**: V [constants.py L22-25](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/protocol/constants.py#L22-L25), B on K8 Pro [via.py L28-42](https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/kbd_signal/via.py#L28-L42) |
| 09 brightness, 0A effect | backlight | 1: A [keyboard-api.ts L128-132](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L128-L132); V is a descendant [constants.py L20-21](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/protocol/constants.py#L20-L21) |
| 0C, 0D, 17 colors | older vendor boards | 1: A [keyboard-api.ts L131-142](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L131-L142) |

## Battery

**There is no battery reading in VIA or in upstream QMK's VIA handler.** The keyboard value ids are only those above ([via.h L79-86](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.h#L79-L86)) and no command reports power. We answer `Unsupported`, never a number.

Vendor forks:

| Finding | Verdict |
|---|---|
| Keychron's fork adds its own ids from A0 (version, firmware, features, default layer, A7 misc, A8 RGB, A9 analog, AA wireless DFU, AB factory test) through the keyboard hook ([keychron_raw_hid.h L23-28](https://github.com/Keychron/qmk_firmware/blob/666862cb8123b64a6b96718d739c6203ad99031f/keyboards/keychron/common/keychron_raw_hid.h#L23-L28), [keychron_raw_hid.c L88-198](https://github.com/Keychron/qmk_firmware/blob/666862cb8123b64a6b96718d739c6203ad99031f/keyboards/keychron/common/keychron_raw_hid.c#L88-L198)). No battery read seen in that handler | 1: KC (one branch only) |
| F reads `A4` = level %, mV, charging state from **third-party** Keychron firmware (ldkv fork), and says stock firmware does not answer it over the 2.4 GHz receiver ([keychron.rs L11-16](https://github.com/ferloom/Wireless-Device-Battery-Monitor/blob/64b34d0edbbde8bab4440e606ced49ee2c56f811/src/drivers/keychron.rs#L11-L16)) | 1; not on stock. In the stock branch above A4 is not a battery command: **D** |

Do not send A4: the same id can mean something else (A3 is default layer there).

## Which keyboard is it

| Way | Detail | Verdict |
|---|---|---|
| USB VID and PID | A looks up `VID*65536+PID` in the definitions ([hid-keyboards.ts L6-9](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/hid-keyboards.ts#L6-L9)); each D file holds vendorId, productId, rows, cols ([0_sixty.json L2-8](https://github.com/the-via/keyboards/blob/9a9b0e35ebf2987eea28e195108d9c30ca495a32/v3/0_sixty/0_sixty.json#L2-L8)) | 1R: A+D (one family); Y looks up the same definitions for a real K6 Pro ([README.md L389-397](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L389-L397)) |
| A keyboard id over VIA | **None.** Only firmware version (02 04), meant to match a definition ([via.h L44-52](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.h#L44-L52)) | 1: Q |
| Vial id | `FE 00` -> Vial version (4 bytes LE) and 8-byte uid; `FE 01/02` -> size and LZMA definition from the keyboard | 1 (one family): V [keyboard_comm.py L125-126](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/protocol/keyboard_comm.py#L125-L126), VQ [vial.h L36-51](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/vial.h#L36-L51) |

VID/PID are not unique: many hobby boards reuse or invent ids. Ask the version too and show the name as "per definition". D is GPL-3.0; see "Which key is it" above for what is taken from it.

## Dangerous: denylist

| Id | Effect |
|---|---|
| 0B | jump to bootloader (keyboard stops being a keyboard) |
| 0A | EEPROM reset: keymap, options, macros |
| 06 | keymap reset |
| 10 | erase all macros |
| 0F, 13 | overwrite macro / keymap buffers. A clears all macros before writing them ([keyboard-api.ts L621-622](https://github.com/the-via/app/blob/f97a673828a4b0fbd24b716b9b8724bbd4cb38bc/src/utils/keyboard-api.ts#L621-L622)) |
| 02 03 | matrix state: keylogger risk; `VIA_INSECURE` builds answer freely ([via.c L25-27](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L25-L27), [via.c L329-338](https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/quantum/via.c#L329-L338)) |
| Keychron AA, AB | wireless firmware update, factory test ([keychron_raw_hid.c L175-186](https://github.com/Keychron/qmk_firmware/blob/666862cb8123b64a6b96718d739c6203ad99031f/keyboards/keychron/common/keychron_raw_hid.c#L175-L186)) |
| FE 03 and up | Vial: knobs, unlock and lock, settings. Only FE 00 to FE 02 are sent |
| Reading macros (0E) | not harmful to the device, but macros may hold passwords: do not read unless the user asks; never log |

## Vial differences

- Same usage page and 32-byte messages; reports VIA version 9 ([via.h L42](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.h#L42)).
- Found by the USB serial containing a fixed `vial:` marker ([util.py L20](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/util.py#L20), [util.py L107-112](https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/util.py#L107-L112); seen on real boards, [README.md L83-85](https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/README.md#L83-L85)). Note: that serial string is a marker, not a unique serial.
- Own prefix FE; vialRGB and more under the custom/lighting ids ([vial.h L36-63](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/vial.h#L36-L63)).
- Locked keyboard: macro writes and bootloader jump are ignored ([via.c L400-405](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.c#L400-L405), [via.c L434-439](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.c#L434-L439)); during unlock most commands are not handled ([via.c L216-223](https://github.com/vial-kb/vial-qmk/blob/dd43959ae5c08d8a28d38a1acf7b04e86b14a344/quantum/via.c#L216-L223)). Ignored commands are echoed unchanged, **not** FF: an echo is not a confirmation. Read back.

## Ready, not ready, risky

**Ready to build** (read only, if the 1R rows are accepted; see "Independence"):
- Detection: FF60/61, then 01. Not for the keyboards that speak something else there, ATK among them, which answers 01 with 9: `docs/input-id-audit.md`, "Keyboards that only look like it".
- 11 layer count, 12 keymap read, 02 02 layout options, 0C/0D.
- v3 RGB matrix get (channel 3) and v2 80-83 get, only where the definition says the board has it.
- Battery: `Unsupported`.

**Built since** (see "Sources for changes"): keys in every layer, RGB matrix and backlight, both read, set and kept.

**Not ready:**
- Macros, the light up to version 10, rgblight, LED matrix, audio, encoders.

**Risky:**
- Custom firmware may reuse any id.
- Echo-style replies make "success" look real when nothing happened.
- Other open programs (VIA, vendor tool) get our replies and we get theirs.
- V-USB and wireless boards: not tested by any source we used.
- No byte captures exist yet; recordings for tests must come from a real keyboard.

# Gaming headsets: facts read from public source projects

How to read this file:

- Numbers are hexadecimal when they are report numbers, command bytes, usage pages or product ids. Ranges such as 0-100 are decimal.
- **official**: the maker's app, firmware or a capture of the app's traffic, and the project names the place. One is enough.
- **two separate**: two projects that do not come from each other agree.
- **one only**: a single project, or several that copy each other. Not enough by the rule. "tested device" is added when that project shows a real one.
- **disagree**: readings differ. The setting stays closed.
- "Read-back" is the command that reads a setting. Without one the setting cannot be used here.
- Nothing from these projects was run. No maker's app or firmware was fetched. Paths are inside the named project at the named commit.

## Projects used

"Own" = own work on a device or on the maker's app. The word "real device" only repeats what the project shows; where it is a bare claim, that is said.

| Letter | Project | Commit | Licence | Own work or from whom | Real device |
|---|---|---|---|---|---|
| R1 | leag/razer-barracuda | ba3c5371f784b861c185a615f5296f45dc0cac3a | MIT | own reading of Razer Audio app 30.0.0 and of the receiver firmware; layout of the questions from R5 | yes, 0552 |
| R2 | nightdevx/barracuda-x-battery | 0511a0179e2db85839714b5bea5a147079336943 | MIT | settings from R1, base from R3 | yes, 0550 |
| R3 | mehdibouchami/razer-barracuda-x-battery | 5482c039267b41cadf5e8dc2ead43d39970ac415 | MIT | own test | yes |
| R5 | TarikTopalovic/razer-barracuda-2.4-linux | cc57a8c0e02b848c9025433dc745d3bc45120910 | MIT | own captures of Synapse 4 | yes, 053C |
| R6 | nanomad/openbarracuda | f98781ec8426b8619c14772056b5ef601823f7e1 | README says MIT, no licence file | own reading of Synapse 4 logs and scripts | yes |
| R7 | HeyOkay/HaloBattery | ee15d11bf5a360d84db7ef44b9a38930b18ec0fb | GPL-3.0 | mostly from others, named per model; users confirm by issue | per model |
| R8 | krisgfx9/Wireless-Device-Battery-Monitor | fc95f7d36bf635735ddeef09e75559323b0b32f3 | GPL-3.0 | mostly from others (docs/credits.md) | per model |
| R9 | openrazer pull request 2862 | 846cc499a9ac8b174e251cec4256bda8661dfb0a | GPL-2.0-or-later | started from R11, then own capture of Synapse | yes, V2 Pro 2023 |
| R10 | openrazer pull request 2794 | 3d48ab3d1101f9b65f824ac2d2376d78449427c3 | GPL-2.0-or-later | own captures of Synapse 4 | yes, V3 and V3 Pro |
| R11 | Ashesh3/razer-device-control | 1659abb02a594b7bf8197c63a011581773b1e6b8 | MIT | own reading of Synapse logs | yes |
| R11a | evyrx/blackshark-linux | a5bb5649eb3d527a73248308d16769f7730015e7 | MIT | own captures of Synapse, kept in the project | yes, V3 X (Xbox) |
| R12 | victor141516/razed | be0cf85a5c2ee0b0c0ea9dcd7cca32844401ac25 | none | names no source | claim |
| R13 | WardenPro/blackshark-battery-tray | 7b44256283dc55356ff75b3cf63c1a6fc832b204 | none | own captures | yes, V3 057A |
| R14 | justik13/razer-blackshark-v2-hyperspeed-webhid | aeb0d90b35124671abf614fc0368522bcb8dcb48 | MIT | own | yes |
| R15 | bbesli/Synapse-for-Linux | 89fac49edb0a9086f941e5d5107453e1b7e3f127 | MIT | map from R14, then checked on its own device | yes, 0565 |
| R16 | aamirsahmad/razer-headset | bad6f639f990bdc36a3f4ae707f8147d05233945 | Apache-2.0 / MIT | from R14 and R15 | claim |
| R17 | Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux | 02a9c8ca2e0de79b42512d3747e0affd1946d042 | MIT | own capture of Synapse | yes |
| R18 | tochtlani/synapseless | 47c5b5b682b9e3301e7d330bff90665e23afe94b | licence file present, type not checked | own | yes, X Chroma |
| R19 | Sapd/HeadsetControl | 580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25 | GPL-3.0 | many authors, own captures per model | per model |
| R20 | Kefisto/razer-synapse-linux | a34ba3dae480ab4005ac1f0b70d1035174543605 | none | constants look taken from R10 | claim |
| R21 | openrazer pull request 2899 | 4afe3869ff4db82ea1d625a9c31e1d2ddbd40c87 | GPL-2.0-or-later | own | yes, V3 X |
| R22 | Dankestrick/OmaKraken | b6cee37b5dac02360d5518fff643046948146e06 | MIT | own captures of Synapse, plus openrazer pull request 2884 | yes |
| A1 | tdryer/eh-fifty | 57066cc9f6ae2d2d7277a65d5f946d8044c4bf58 | MIT | own | yes, A50 gen 4 |
| A2 | nichtlegacy/AstroBar | 2791fd626a9ae306c0c5ededbf12ce2ebfa24c10 | MIT | gen 4 from A1, A50 X from R19 | yes: gen 4, and an A50 X by a helper |
| A3 | demoriaan/astro-a50-control | 97312e5170b7b11fc70eb1e9d8fb1dd66b5ec1ec | MIT | same codes as A1, plus own finds | yes, gen 4 |
| A4 | onepushmain/astro-a50-linux | b45471728344508c6d2b2e4d94ec0c5870264e0f | MIT | port of A1 | claim |
| A5 | BenStein1/OpenAstroCC | 0d5857f26f4bcb9c92d42b20e21002a018d3579a | GPL-3.0-only | own reading of Astro Command Center 1.0.226, with addresses | yes, gen 3 |
| A6 | leonavas/omarchy-astroa50 | 41135a33b969926bbf773c7393f53a8cc8d4eac1 | MIT | from A1 and R19 | claim |
| S1 | penguinwokrs/openinzone | 4dccfdef99755c51b9f7cce109565da622625169 | GPL-3.0 | own reading of INZONE Hub (INZONEHub.dll), names the classes | yes, Buds and first H9 |
| S2 | marcinjakubowski/zoneout | 49ebedb178f10c84c7e42e0e946c0ac971d08376 | MIT | own captures | yes, H9 II and Buds |
| S3 | patyhank/linzone-hub | d12fe2376193aecf9caec1a438369c75b1aa173a | MIT | own reading of INZONE Hub | some |
| S4 | TomoriLab/inzone-linux | 0ab38fac22a7b58aa04622ed4654edc6bffeb180 | MIT | H9 II; unpacks the maker's installer | yes |
| S5 | jpcarranza94/inzone-h9-mac | 9c9b66696c08fd3320493132cada7bff7533d84d | MIT | own | yes, first H9 |
| S6 | ugai/inzone-h9-gen1-headset-status | a7fa9dda3878151b20a96e62c90def8392258253 | 0BSD | own | yes, first H9 |
| S9 | slauzinho/inzone-settings | 3806a2a30fa3f6221e43a5978a8c1c28de7c1285 | MIT | frame from S1 and S2, then own device logs kept in evidence/ | yes, H9 II |
| M1 | aravance/audezectl | f6dc2c57416c084963f0b02c781454aafd487ae0 | Apache-2.0 | own reading of Audeze's Android app com.audeze.penrose 1.0.119, names the classes; compares with M2 and R19 | yes, first Maxwell 4B19; Maxwell 2 untested |
| M2 | junaydirfan/audezeforlinux | e158a4e8ea85eeb07d0f3acd55885340eb81c80e | MIT | own captures and reading of Audeze HQ 1.2.48 | yes, Maxwell 2 |
| M3 | kats1123/maxwell-firmware-research | 87c14d052a894d0322a209e0afb6f1697e36aed9 | none | own firmware reading, first Maxwell | yes |
| M4 | GregDuhamel/HeadsetBatteryIndicator | eab31d68a5585d9f0a70725c4a843d4f58657183 | MIT | own | first Maxwell; Maxwell 2 not covered |

## Razer: words used below

- **PA frame**: Razer's own frame, starts `50 41` going out and `50 49` coming back. Used by the Barracuda family and the BlackShark V2 Pro.
- **FF14 frame**: the newer frame on usage page FF14. Used by the BlackShark V2 HyperSpeed, V3, V3 Pro, Barracuda X Chroma and Kraken V4 Pro.
- **Remote mode**: a switch in the receiver. While it is on, the receiver passes questions on to the headset. A battery reading on every PA model needs it. **It is a change**, small and temporary: send ON, ask, send OFF. Never leave it on.
- In both frames the number that writes a setting is the number that reads it plus 80 hex (read 13, write 93).

### FF14 frame, common to all its models

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Question | output report 02, 64 bytes: `02 00 SS 00 00 00 LEN 00 00 TT CC 00 N args`, byte 62 = XOR of bytes 0 to 61, byte 63 = 0 | R10 driver/razerkraken_driver.h:99-119; R15 docs/PROTOCOL.md:39-59; R18 PROTOCOL.md:14-24; R17 README.md:61-78 | official (Synapse captures in R10 and R17) |
| SS | 60 plus a 5-bit counter. A fixed 60 also works | R15:42; R17 kraken:92-97 | two separate |
| LEN | 4 + number of argument bytes; N = number of argument bytes | R10 .h:103-107; R15:44,50 | two separate |
| TT | 80 = headset through the receiver; 00 = the receiver itself, or a headset on its own cable | R10 .h:104,110-115; R15:47,69-74; R17 README:66-67 | two separate |
| Answer | same report; byte 1 = 02 good (05 = refused), byte 8 = 80, byte 10 = CC, byte 11 = 01 answer / 02 unasked message, byte 12 = count, values from byte 13 | R15:41-51; R18:26-32; R10 .h:106 | two separate |
| Answer checksum | XOR of bytes 1 to 61 (the report number is left out). One reader also accepts the question form | R15:56-59, crates/synapse-core/src/devices/blackshark_v2_hs/protocol.rs:222-229 | R15 tested device; one only |
| Match | byte 10 = CC, and the same low 5 bits in byte 2. Every open program gets every answer | R15:61-65 | R15 tested device |
| Unasked traffic | Kraken V4 Pro base sends a status frame about every 5 s, so never take "the next report" as the answer | R17 README:76-78 | one only (real device) |

## Razer Barracuda X (2022)

Receivers: `1532:0552` (Macronix chip), `1532:0550` (YS-Tech chip), `1532:054E` (treated like 0550; only the level was confirmed). **Not the same model:** 0536 = Barracuda X (2021), 0574 = X Chroma, 053C and 0584 = Barracuda, 053A = Barracuda Pro.

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| 0552 interface | interface 3, usage page FF00, report 01 in and out, 64 bytes with the number | R1 docs/PROTOCOL.md:87-118; docs/FIRMWARE_ANALYSIS.md:100-116 (Macronix bridge firmware, descriptor at 0x5d64, 103 bytes) | official |
| 0552: also on it | report 02 input, 4 bytes, consumer keys (volume, mute, previous, play/pause, next, voice). **No keyboard, no telephony** | same as above | official |
| 0550 interface | interface 3, usage page FF00 usage 0001, report 02 | R2 barracuda.py:131-137,174-194; R8 src/drivers/razer_headset.cpp:26-39,373-389 | R2 tested device. Other collections on it: not found |
| 0552 frame | `01 80 LEN 50 41 GROUP SEQ body`, zero padded, no checksum | R1 docs/PROTOCOL.md:230-244; R2 barracuda.py:86-118 | official |
| 0550 frame | `02 80 LEN crcLow crcHigh body`; CRC-16, polynomial 1021, start 0, over all 64 bytes with the two CRC bytes zero | R2 barracuda.py:131-137; R3 (its own test); R8 razer_headset.cpp:26-39 | two separate |
| 0550 handshake | after each send, get-report input 02: byte 1 `O` = taken, `F` = busy; try again up to 5 times, 50 ms apart | R2 barracuda.py:174-194; R8 razer_headset.cpp:373-389 | R2 tested device |
| Answer | `50 49 GROUP SEQ` 4 bytes, length low, length high, data. One answer can be split over reports, one report can hold two answers | R2 barracuda.py:86-118; R1 docs/PROTOCOL.md:230-244 | two separate |
| Is the headset there | group 0E body `01 E3` (no remote mode needed) gives `02 00 E3 00` off, `... 01` linked. At most 3 tries, 2 s apart | R1 docs/PROTOCOL.md:24-30,145-155 | official + tested device |
| Link change, unasked | byte 16 = 00 gone, 01 back | R1 docs/PROTOCOL.md:126-133 | tested device, one only |
| Remote mode | group 0E body `02 E1 01` on, `02 E1 00` off. **A change; always put back** | R1 docs/PROTOCOL.md; R2 barracuda.py | two separate |
| Battery | group 08 body `03 21 00 00`, answer `21 01 01 VV`, VV = percent 0-100 | R1 docs/ANDROID_ANALYSIS.md:52-78; R2 barracuda.py:28; R3 | official |
| Cable | group 08 body `03 2A 00 00`, answer `2A 01 01 00/01`. 01 = cable plugged; it does not tell "full" | R2 barracuda.py:29; R1 | two separate |
| Second byte of the data | 01 = answer, 02 = unasked message | R1; R2 barracuda.py:27 | two separate |
| Off, asleep, on Bluetooth | no answer; the link query says 00 | R1 docs/PROTOCOL.md:145-155 | tested device |
| Waits | answer up to 1.5-2 s, remote mode 0.8 s; ask at most every 60 s; 15 s of rest after plugging in | R2; R1; R8 src/drivers/razer_barracuda_gate.h:2-17 | choices of the projects |

Settings. All are group 08. Read body `03 ID 00 00`; write body `(3+n) (ID+80) 00 n values`. Remote mode is needed for both.

| Setting | Read | Write | Values | Sources | Verdict |
|---|---|---|---|---|---|
| Equalizer preset | 13 | 93 | 00 default, 07 game, 08 music, 09 movie, FF custom. Kept in the headset | R1 docs/ANDROID_ANALYSIS.md:52-78,171-200 (Razer Audio 30.0.0, classes named; tested over USB); docs/HEADSET_FIRMWARE_ANALYSIS.md:83-101; R2 barracuda.py:31,37,241-293 | official + tested on 0550 |
| Custom equalizer | 15 | 95 | ten bytes 0-10, 5 = flat; bands 31 Hz to 16 kHz. The step in dB is unknown | R1 same; R2 barracuda.py:33,38 | official |
| Do not disturb (Bluetooth calls) | 27 | A7 | 0, 1. Acts on Bluetooth only | same; R2 barracuda.py:34 | official |
| Switch off when idle | 2C | AC | 0, 5, 15, 30, 45, 60 minutes, 0 = never | same; R2 barracuda.py:35,39 | official |

Stay closed: **gaming mode** 14/94 (over USB the write is accepted but the value read does not move: R1 docs/AUDIO_EFFECTS.md:23); **sidetone** group 06, 70-72 (no audible effect: R1); **quick connect** 2D/AD (holds Bluetooth addresses).

## Razer Barracuda (2.4 GHz)

### 1532:053C (model of 2021/22)

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3, usage page FF00, report 01, 64 bytes, no checksum | R5 FINDINGS.txt:11-24 | official (USB captures of Synapse 4) |
| Remote mode | `01 80 07 50 41 0E 08 02 E1 01` (off: last byte 00), wait about 50 ms. **A change** | R5 FINDINGS.txt:49-83 | official |
| Question | `01 80 08 50 41 08 08 03 ID` | same | official |
| Answer | ID at byte 13, 01/02 at 14, count at 15, value at 16 | same | official |
| IDs | 20 link, 21 percent, 2A charging, 55 microphone mute (0 = open) | R5 FINDINGS_synapse_ui_capture.md; FINDINGS_dongle_param_map.md | official |
| Settings | Synapse writes sidetone 98 (0/1) and 99 (0-16), idle time AC | R5 same | **no read-back** on this model: R5 README.md:113 says it cannot be read back. It read the write numbers, not 18/19/2C, so nobody has shown the right question fails or works |

### 1532:0584 (newer model)

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3, usage page FF00, report 02 | R6 docs/protocol.md:9-115 | official (Synapse 4 log and script class `AudioMxicMabelT1_ecr`) |
| Frame | `02 80 LEN 00 00 50 41 08 00 KIND ID args`; KIND 03 read, 04 write with args `00 01 value` | R6 protocol.py:39-80,89-145 | official |
| Remote mode | body `0E 00 02 E1 01/00`. **A change** | same | official |
| Answer | `00 LL 00 ID 01 count value`; 01 = fresh, 02 = pushed or old | R6 protocol.py:167-231 | official |
| Battery | 21 percent, 2A charging, 20 link | same | official |
| Sidetone level | read 19, write 99, 0-15 | same | official |
| Switch off when idle | read 2C, write AC, 0 or 15-60 minutes | same | official |
| Cannot be read back | microphone preset 96, sidetone on/off 98, microphone mode D6 | same | no read-back |

Warning from R6 docs/protocol.md:145-147: never try KIND 04 with unknown numbers. It can switch functions off for good; only a firmware write brings them back.

## Razer Barracuda Pro (1532:053A)

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | usage page FF00, report 01, 64 bytes. Interface number not written | R7 src/HaloBattery.Core/Providers/Vendors/BarracudaProvider.cs:6-57; docs/protocols.md:314-318 | official (Synapse capture on a real unit, owner confirmed) |
| Remote mode | `01 80 07 50 41 0E 08 02 E1 01`, off with 00. **A change** | same | official |
| Battery | `01 80 08 50 41 08 08 03 21`: byte 13 = 21, byte 14 = 01/02, byte 15 = count, byte 16 = percent | same | official |
| Charging | the same with 2A, byte 16 = 0/1 | same | official |
| Off | no answer | same | official |
| Settings, noise control | nothing found | | not found |

## Razer BlackShark V2 Pro (2020) (1532:0528)

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3, usage page FF00 usage 0001, **feature** report FF, 64 bytes. Cable id 052E | R8 src/drivers/razer_headset.cpp:11-15,222-262; R7 src/HaloBattery.Core/Providers/Vendors/Razer/Blackshark2020Protocol.cs:6-60 | question official (Synapse capture); R8 copies R7 for parts |
| Question | `FF 0A 00 FD 04 12 F1 02 05`, wait 100 ms, read up to 5 times | same | official |
| Answer | starts `FF 0F 05 FE 12 04 1F 08 05`; byte 11 state, 12-13 millivolt high byte first, 14 percent | same; R7 docs/protocols.md:320-340 | one only for the state byte |
| State | 09 charging, 06 full, 01-03 on battery | same | one only |
| Percent | comes in steps 100, 80, 50, 30, 10. While charging it jumps, do not show it then | same | one only |
| Off | the old answer comes back, starting `FF 01 00` | same | one only |
| Settings | nothing found | | not found |

## Razer BlackShark V2 Pro (2023) (1532:0555)

Cable/headset id 0556; 0583 and the Xbox model 0A49 take the same frames (R12 src/dev.rs:15; R7 docs/protocols.md:4792-4795).

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3, usage page FF00 usage 0001, report 02, 64 bytes, no checksum (two zero bytes) | R9 driver/razerblackshark_driver.h:21-325; R12 src/dev.rs:1-8,322-330 | tested devices, two separate |
| Question | `02 80 (8+n) 00 00 50 41 08 00 (3+n) ID 00 n values` | R9 .h; R12 dev.rs:224-232; R11 (Synapse log names `AudioMxicDevice.sendCommandOut`) | official |
| Remote mode | `02 80 07 00 00 50 41 0E 00 02 E1 01/00`, then wait 35 ms. **A change** | R12 dev.rs:216-222; R9 .c:97-235 | official |
| Answer | byte 12 = ID, 13 = 01 (02 = unasked), 14 = count, values from 15 | R12 dev.rs:7,248-251; R9 .c:97-235 | two separate |
| Waking up | the first frame after about 0.3 s of silence is lost. Send remote-on before every question; 3 tries, 150-600 ms each | R9 .c:97-235; R12 dev.rs:236-256 | two separate |
| Off | no answer | same | two separate |
| Battery | 21 percent | R9; R12 dev.rs:29; R7; R11 | official |
| Charging | 2A: 0 on battery, 1 or 2 on the cable | R9 .c:614-627; R7 capture | tested device |

Settings (read ID / write ID). R9 wrote and read each one on hardware; the writes come from a Synapse capture (R9 .h:91-194). R12 does the same work and reads back.

| Setting | Read | Write | Values | Verdict and notes |
|---|---|---|---|---|
| Equalizer preset | 13 | 93 | 07 game, 08 music, 09 movie, FF custom, FA-FE five esports ones | official. Sequence: empty question 1E, then 9D with 01 (normal) or 02 (esports), then 93. Going from one family to the other can land on that family's last preset: read 13 and repeat, up to 4 times (R12 dev.rs:266-289; R9 .c:337-368) |
| Ten bands | 15 | 95 | signed bytes in dB; R12 claims plus or minus 12 | official. **The bands go into the preset that is active.** Read 13 first and stop unless it is the wanted one, else another preset is overwritten (R12 dev.rs:291-307; R9 .c:337-368) |
| Sidetone on | 18 | 98 | 0, 1 | official |
| Sidetone level | 19 | 99 | 0-10 (R9) | official |
| Switch off when idle | 2C | AC | 0, 15-60 minutes | official |
| Do not disturb | 27 | A7 | 0, 1 | official |
| Microphone mute | 55 | none | 0, 1 | read only |

Kept: R12 README.md:26 says settings stay in the headset. One only.
Disagree: R11 calls 93 "volume". Its value 255 is the custom preset; R9 and R12 read it back as preset. Take preset.
Order for a preset, looked up on 2026-12-26 by the coordinator (R12 src/dev.rs:212-278, "Synapse's selector sequence"; R9 driver/razerblackshark_driver.c, `blackshark_apply_preset_verified`), each after a remote-on frame: `03 1E 00 00`, `04 9D 00 01 01`, `04 93 00 01 VV`; then remote-on, 100 ms, read 13. All of it again when
13 says another preset, four times at most.
Closed: indicator light 66/E6, acknowledged but nothing happens (R9 .h:91-194).

## Razer BlackShark V2 Pro PlayStation (1532:1014)

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3, usage page FF00 usage 0001, report 02, 64 bytes, CRC-16 and `O`/`F` handshake as in Barracuda X 0550. A consumer-key collection is on the same interface | R19 lib/devices/razer_blackshark_v2_pro_ps.hpp:31-203,694-806 | official (Razer's updater and headset firmware 1.0.7 are named there) |
| Linked | group 0E body E6, bit 3 of the state = linked | same | official |
| Remote mode | read with E0, set with E1 01/00, plus one extra "control" command of group 06; 300 ms to settle. **A change, and a larger one than on other models** | same | official |
| Battery | group 08 `21 00 00` percent; group 08 `2A 00 00`: 0 none, 1 charging, 2 full, 3 unknown | same | official |
| How often | at most every 300 s; always put local mode back | same | choice of R19 |
| Side effect | asking percent while charging starts a 4 s timer in the headset, purpose unknown | same | one only |
| Settings | none found | | not found |

Bytes, looked up on 2026-12-26 by the coordinator (R19 lib/devices/razer_blackshark_v2_pro_ps.hpp). **Remote mode is not needed and not used:** the headset sends notices in either mode, on link-up, on every percent change and when the charger goes in or out. The extra command belongs to group 06, which its updater uses.

- Question for the link: `02 80 LL CC CC 50 41 0E SEQ 01 E6`; CRC16 (polynomial 1021, start 0, not reflected) over all 64 bytes with its field zero, low byte first; SEQ 1-127.
- Receipt: input report 02 by get-report; byte 1 `O` taken, `F` not taken: the same frame again after 20 and 60 ms, no more.
- Answer: `02 LL 50 49 01`, seven bytes, `0E (80 or SEQ) SS`; SS at byte 14 must be 0; bytes 15, 16 = `50 49`; byte 25 = E6, byte 26 = the state, bit 3 = linked. LL counts what follows it; the rest is old.
- Notice: `02 0E 50 49 08`, five bytes, `04 00 ID DIR 01 VALUE`; DIR 2 unasked, 1 an answer to another program. ID 21 percent, 2A 0 none, 1 charging, 2 full, 3 not known.

## Razer BlackShark V2 HyperSpeed (1532:0565)

FF14 frame. Cable id 056E (a second cable id 0566 is listed by R8, not tested).

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 3. Out report 02 / in 02, 63 bytes + number, page FF14 | R15 docs/PROTOCOL.md:15-30 | tested device (R15, headset and receiver firmware 1.07) |
| Also on it | FF13 (reports 06/07, Airoha service channel, **firmware writes**), consumer keys (in 0C), telephony (in 05 / out 05). **No keyboard** | R15:20-27 | tested device |
| Link | TT = 00, CC = 20: 0/1. Ask this first; when the headset is off, questions with TT = 80 get no answer | R15:76-77,92 | tested device |
| Battery | TT = 80, CC = 21: percent | R15:93; R7 src/HaloBattery.Core/Providers/Vendors/BlackSharkMtkProvider.cs; R14 | tested device + official shape of R10 |
| Charging | CC = 2A: 0, or more than 0 | R15:95 | tested device |
| Headset on its cable while the receiver is plugged in | the receiver stops answering for it; ask the cable id with TT = 00 | R7 docs/protocols.md:366-377 | one only |

Settings (R15:79-115, each written and read back on a real unit; the map came first from R14, so R14, R15 and R16 are **one line of work, not three**. The verdict rests on R15's tested device):

| Setting | Read | Write | Values | Notes |
|---|---|---|---|---|
| Equalizer preset | 13 | 93 | 00 flat, 07 game, 08 music, 09 movie, FF custom | does not touch the enhancement flag |
| Custom bands | 15 | 95 | ten signed bytes, -9 to +6 dB | **written value = dB + 5, read value = dB.** Reading 15 always gives the custom slot. Writing: 9E = 1, 9D as it was, 93 = FF, 95, wait 40 ms, 93 = FF again |
| Sidetone on | 18 | 98 | 0, 1 | |
| Sidetone level | 19 | 99 | 0-15 | |
| Block Bluetooth calls | 27 | A7 | 0, 1 | |
| Switch off when idle | 2C | AC | minutes, 0 = never | |
| Receiver light | 66 | E6 | 0 off, 1 link, 2 battery, 3 warning | TT = 00 |
| Microphone mute | 55 | none | 0, 1 | read only |

Closed: 1D/9D and 1E/9E: write accepted, effect not shown (R15:90-91).

## Razer BlackShark V3 (1532:057A) and V3 Pro (1532:0577)

Cable: V3 0579, V3 Pro 0576. V3 Pro Xbox: 0A55 receiver, 0A4E cable. FF14 frame with TT = 80 on the receiver, 00 on the cable.

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 5, report 02, 64 bytes, page FF14 usage 0001 | R7 docs/protocols.md:3029-3045 | one only for the list |
| Also on it | consumer keys (000C:0001), FF13:0001, telephony (000B:0005). **No keyboard** | same | one only |
| Battery, V3 Pro | CC = 21 **with one argument 00** (LEN 5, N 1): percent | R10 driver/razerkraken_driver.c:1705-1719; docs/v3_pro_protocol.md | official (Synapse 4 capture, real V3 Pro) |
| Battery, V3 | CC = 21 with no argument | R10 .c:1716-1718,1865-1867 | **disagree**, see below |
| Charging | CC = 2A: 0/1. Do not use the second byte of the 21 answer | R10 .c:2448-2451 | official |
| Not ready / off | value FF, or no answer. Link: unasked message CC = 20, value 1 = back. Ask battery 0.6 s after it | R10 .c:2452-2470 | tested device |
| **Harm of asking too often** | asking 21 every 2 s breaks the radio link and restarts the headset. Two questions 2 s apart at start were fine. Ask once at start and after link-up, then listen to the unasked 21 and 2A messages | R10 .c:1749-1752,1857-1870 | tested device |
| Wake frames | before the first question: CC 02 with TT 00, CC 2A with TT 00, CC 2A with TT 80, 2-3 ms apart. Without them the V3 receiver drops questions | R10 .c:1642-1688 | official (Synapse capture) |
| Spacing | 120 ms between questions | R10 .c:1842-1848 | tested device |

**Disagree (V3 battery by asking):** R13 README.md:43-62 (own captures, 057A) says the receiver always answers FF to the question and only tells the level unasked. R10 got a real value from the same model. Both agree on the unasked message. So listen first; take an answer when it is 0-100; treat FF as "not known yet".

Settings. "Swept" = R10 asked all these numbers on a real V3 receiver and got believable values (R10 .c:1794-1819, .h:110-115). Write shapes are from Synapse captures.

| Setting | Read | Write | Values | Sources | Verdict |
|---|---|---|---|---|---|
| Sidetone | 19 | 99 | 0-15 | R10 .h:41,86,126-129; .c:1968-1990,2496-2501 | official; both |
| Switch off when idle | 2C | AC | 0, 15, 30, 45, 60 minutes | R10 .h:43,142; .c:2562-2571 (30 written, 1E read on a V3) | official; **best proven one** |
| Low latency | 5F | DF | 0, 1. The radio link restarts | R10 .h:47,132; .c:2080-2100 | official; both |
| Noise control (V3 Pro only) | 12 | 92 | two bytes: mode 00 off, 01 noise cancelling, 50 ambient; level 1-4 | R10 .h:134-141; .c:2034-2070,2546-2561 | official |
| Game/chat balance | 5C on V3 Pro, 65 on V3 | DC on V3 Pro | 0 game, 10 middle, 20 chat | R10 .h:45,57,144-146; .c:2108-2131 | V3 Pro official; V3 write (E5, sub-number 01) not proven: closed |
| Sound in a call | 5D | DD | 0 mix, 1 lower, 2 mute | R10 .h:46,147; .c:2139-2161 | official |
| Voice prompts for mute | 66 | E5 with two bytes `00 on` | 0, 1 | R10 .h:58,149; .c:2169-2191,2517 | official for the write; read 66 swept once |
| Function key | 6A | EA | 0 game/chat, 1 sidetone, 2 footsteps, 3 Bluetooth volume | R10 .h:59,90 | tested device |
| Microphone mute | 55 | none | 0, 1 | R10 .h:44 | read only |

Closed:
- **Microphone preset** 16/96 (20-23): the names disagree. R10 gives two orders (.h:37 and .h:83) and its document a third; R20 repeats the one at .h:83. The numbers are right, the names are not settled.
- **Equalizer preset / bands** E1, 95, E0, EB with read 15 and 60: five frames for one change. 60 for slots 0-8 shows the active one in its fourth value byte (R10 .c:2572-2592). Possible later, too much for a first step. **13 is not the active preset here** (R10 .h:49-56), unlike on V2.
- **THX** 9E: the same number is used to ask and to write (R10 .h:60,130). Do not send.
- **Receiver light** E6 (0-2, R10 .h:91): 66 is taken by voice prompts on these models, so no safe read-back.

## Razer BlackShark V3 X (1532:057D)

Cable 057C, Xbox 0A5B. **Its own frame, unlike V3 and V3 Pro.**

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 0, page FF82 usage 0001, **feature** report 07, 64 bytes, by set-report and get-report | R11a PROTOCOL.md:6-18; R7 docs/protocols.md:3047 onwards; R21 driver/razerblackshark_driver.c:17-35 | two separate |
| Also on it | consumer keys, telephony, a second vendor page FF90 that refuses writes. **No keyboard** | R11a:6-11; R7 docs/protocols.md:3047 onwards | two separate |
| Question | `07 00 TXN 00 00 00 LEN CLASS CMD args`, byte 62 = XOR of bytes 3 to 60 | R11a:20-45; R21 .c:86-111 | official (Synapse captures kept in R11a captures/) |
| Answer | get-report after 50 ms. Same TXN, CLASS, CMD and a good checksum; byte 1 = 02 good, 01 busy (often still good), 00 = never ran, ask again. 4 tries | R21 .c:123-205 | tested device (057C and 057D) |
| Battery | class 07, cmd 80, args `00 00`: byte 10 = percent | R11a:133-139; R21 .c:390-411 | official |
| Charging | class 07, cmd 84: byte 10 = 0/1 | R21 .c:413-427; R7 | two separate |
| Off | a well-formed answer with every value FF | R21 .c:490-497 | tested device |

Settings. Each read sends args `00 00`. **Wait 250 ms after a write before reading**, else the old value comes back (R21 .c:73-78).

| Setting | Read | Write | Values | Sources | Verdict |
|---|---|---|---|---|---|
| Sidetone | class 18, 83; value at byte 11 | class 18, 03, args `00 03 V` | 0-15 | R11a:95-105; R21 .c:429-469 | official write, tested read |
| Switch off when idle | class 07, 83; bytes 9-10, high byte first, **seconds** | class 07, 03, two bytes | 1800, 2700, 3600 seen. FFFF = headset off | R11a:122-131; R21 .c:471-525 | official write, tested read |
| Power saving on | class 07, 88; byte 10 | class 07, 08, args `00 V` | 0, 1 | R11a:115-120; R21 .c:527-567 | same |
| Equalizer preset | class 18, 80; byte 12 | class 18, 00, args `00 01 00 V` | 0-3 | R21 .c:585-625; R11a:49-66 | **names disagree**: R11a says 1 game, 2 movie, 3 music; a later commit of R21 corrects its own names. R11a took read 81 for the preset; 81 is the bands. Closed until a device decides |
| Ten bands | class 18, 81; from byte 11 | class 18, 01, args `00 01` + ten bytes | -6 to +6 dB, bit 7 = minus | R11a:68-93; R21 .c:627-688 | official write, tested read |
| Microphone noise filter | class 18, 8F; byte 10 | class 18, 0F, args `00 V` | 0, 1 | R11a:107-113; R21 .c:690-730 | official write, tested read |

Bytes, looked up on 2026-12-26 by the coordinator: LEN (byte 6) counts only the args; TXN (byte 2) is a counter that comes back. In `captures/synapse_restart.pcap` of R11a (Synapse itself, Xbox receiver 0A5B):

| Question | Its byte 62 | Answer | Its byte 62 |
|---|---|---|---|
| battery `07 00 03 00 00 00 02 07 80 00 00` | 85 | `07 02 03 00 00 00 02 07 80 00 5C` (92 percent) | D9 |
| charging `07 00 02 00 00 00 02 07 84 00 00` | 81 | `07 02 02 00 00 00 02 07 84 00 00` (no) | |
| timer, 07 83 | | `07 02 02 00 00 00 02 07 83 0E 10` (3600 s) | 98 |

The answer to a write of the timer has `00 00` as args. 057C and 057D are the receivers of R21.

## Razer Barracuda X Chroma (1532:0574): not asked for, but complete

Interface 3, collection FF14:0001 (R7 docs/protocols.md, "Razer Barracuda X Chroma", confirmed by two owners).

FF14 frame. One interface holds FF13, FF14, consumer keys, telephony and a lamp array (R18 PROTOCOL.md:5-12). No keyboard. Checked on a real unit, firmware 1.0.9, receiver 1.4.0 (R18:3). Battery 21, charging 2A, link 20 with TT = 00 (R18:46-49; R7 docs/protocols.md:4769-4786, two owners).
Settings with read-back (R18:34-68): preset 13/93 (07, 08, 09, FF), bands 15/95 (dB), sidetone 18/98 and 19/99 (0-15), idle 2C/AC, do not disturb 27/A7, light effect 40/C0 (static = `01 R G B`), light brightness 41/C1 (0-255). Verdict: tested device; the same numbers as the V2 HyperSpeed.

## Razer Kraken V4 Pro (base 1532:0568, headset on its cable 1532:0567)

FF14 frame. **Kraken V4** (056C, cable 056B) is listed by R8 with the same frame; untested.

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | base: 4 (interface 2 refuses). Cable: 5 | R17 kraken:40-43,170-174,206-208; README.md:56-59 | official (Synapse capture, real device) |
| Battery | 21 percent; FF = no link to the headset | R17 README.md:61-82 | official |
| Charging | 2A: 1 = charging. Byte 12 is always 1 and means nothing | same :71-75 | official |
| Link | 20: 1 = linked | same | official |
| Equalizer preset | read 13, write 93: 07 game, 08 music, 09 movie, FF custom. The write carries N = 1 and one value | R17 README.md:127-166; kraken:316-395 | official + read back. Not known if it is kept |
| Cannot be read back | sidetone 98 and 99 (0-15), game/chat DC (0-20), light colour | R17 kraken:463-490,540-558 | the reads 18, 19, 5C exist on sister models but nobody tried them here: no read-back |
| Light | needs a replay of 55 recorded frames on the base, and a wrong handshake on the cable breaks the light ring until replug | R17 README.md:84-125 | leave out |

Also on the interface: no descriptor quoted. Not found.

## Razer Kraken V3 Pro (1532:052C): not HID

Its settings channel is a **USB serial port** (CDC). The HID interface has media keys only (R8 src/drivers/razer_kraken_v3pro.cpp:3-13). 28-byte questions `01 F3 FF 18 02 20 CMD`, last byte = minus the sum of bytes 7-26 (R22 helpers/omakrakenctl:3-10,205-211). CMD 24 = battery (value 3 = percent in steps of 10, value 0 bit 2 = charging), 25 = sidetone (on, level 0-4), 26 = power saving (on, seconds); writes use 21 instead of 20 and are read back (R22:332-345,367-373). Official (Synapse captures). Haptics and lights cannot be read back. Plugging the charger can stop the channel until the receiver is replugged (R22 README.md:128). **Not buildable in a HID program.**

## Astro A50 generation 4

USB `9886:002C` with the base switched to PC. With the switch on console the base shows as 002B: sound only, no control interface (R19 lib/devices/logitech_astro_a50_gen4.hpp:24-28). R8 also lists 002A and 002D (Xbox), untested (src/drivers/astro.cpp:9-17,45-48).

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 6, usage page FF32 usage 0074 | A1 eh_fifty.py:25,79-111; A3 docs/PROTOCOL.md:9-11 | two devices tested; A3 uses the same codes as A1 |
| What else is on it | nothing: one report number 02, 63 bytes in (usage 75) and out (usage 76). **No keyboard, no consumer keys, no telephony** | A3 docs/PROTOCOL.md:9-11; the same descriptor in A5 for gen 3, evidence/hid-report-descriptor.hex | two separate |
| Question | output report 02: `02 CMD LEN payload`, zero padded to 64. Command numbers with the top bit set need an extra `0A` in front | A1:79-111; A3:12-19 | two devices |
| LEN byte | low 6 bits length, top 2 bits a counter 0-3 that is echoed. A1 always sends 0 | A3:12-19 | A3 device; official for gen 3 (A5) |
| Answer | `02 STATUS LEN data`: 02 = good, 00 = accepted without data, 01 = error (4-byte code and a text). LEN is sometimes wrong, cap it at the report size | A1:79-111; A3:12-24 | two devices |
| Match | one answer per question, in order, found by the echoed counter. There is no fixed place for the command number, but most write answers repeat the command and its first values. Every open program sees every answer. No unasked reports. After a timeout, throw away late answers for up to 1 s | A3:20-24,96-98 | A3 device |
| Wait | up to 3 s, because the save command takes over 2 s | A1:25 | A1 device |
| Checksum | none | A1, A3 | two devices |
| Linked and docked | 54, no payload: bit 0 = docked, bit 1 = headset on and linked | A1:271-278; A3:39; R19 gen4:270-291 | two separate (R19 tested its own) |
| **Battery** | 7C, no payload: one byte, low 7 bits percent, bit 7 charging | A1:318-325; A3:65; R19 gen4:270-291 | two separate |
| Headset off | **ask 54 first**: the base keeps the last level after the headset is switched off. An error text `HID_ERROR_SLAVE_NO_SLAVE` also or `HID_ERROR_SLAVE_TIMEOUT` also means the headset did not answer | R19 gen4:46-47,270-291; A3:39 | two separate |
| Mode switch for a reading | none | A1, A3 | |

**Two copies of every setting.** The base holds a live copy and a saved copy. A write changes the live one only; it is lost when the base loses power. Command 61 saves **all** live values at once, also those another program changed, and takes about 2 s (answer 2 = busy) (A3:34-82; A1:423-505).

Settings with read-back (A1 eh_fifty.py:159-226,294-408,423-505; A3 docs/PROTOCOL.md:34-82; R19 gen4:35-125,385-450):

| Setting | Read | Write | Values | Verdict |
|---|---|---|---|---|
| Sidetone | 68 [05], answer `68 05 live saved` | 62 [05, v] | 0-100. The base takes larger numbers, so clamp (R19 gen4:68) | two separate |
| Microphone level | 68 [04] | 62 [04, v] | 0-100, clamp | A1, A3 |
| Noise gate | 6A, answer `6A live saved` | 64 [v] | 0 streaming, 1 night, 2 home, 3 tournament. The write answer echoes the value | two separate |
| Equalizer preset | 6C | 67 [v] | 1-3. The read lags: ask every 200 ms, up to 8 times (R19 gen4:410-422) | two separate |
| Equalizer gains | 69 [preset], 5 live + 5 saved, value = dB + 12 | 63 [preset, 5 values] | A1 and R19 say -7 to +7 dB, A3 and A5 say -12 to +12. Use -7 to +7 | disagree on range |
| Default game/voice balance | 77 [0 = live, 1 = saved] | 73 | 0-255 | A1, A3 |
| Live balance | 72 | none (wheel on the headset) | 0 = voice, 255 = game | read only |
| Alert volume | 7A [0 / 1] | 76 | 0-100 | A1, A3 |
| Microphone equalizer | 7B [0 / 1] | 71 | 0-2 | A1, A3 |
| Stream port levels | 68 [00-03] | 62 [00-03, v] | 0-100: mic, chat, game, aux | A1, A3 |

Closed on gen 4:

- Auto power off, 78 / 74: A3:57,61 says minutes 10, 15, 20, 25, 30; R19 gen4:61-63 could not confirm the meaning; A4 calls 74 and 75 without effect. **Disagree.**
- Base light, 79 / 75, nine bytes 20-70: same doubt on gen 4 (A3:58,62). It is official on gen 3.

Bytes of the answers, looked up on 2026-12-26 by the coordinator (A1 eh_fifty.py and A3 docs/PROTOCOL.md agree). Data = what follows LEN.

- Without the command in front: 54 `[bit 0 docked, bit 1 on and linked]`, 7C `[percent, 80 charging]`, 6C `[preset]`, 72, 77, 7A and 7B `[value]`. 77, 7A and 7B take one byte: 0 live, 1 saved.
- With the command in front: `68 slider live saved`, `6A live saved`, `69 preset`, 5 live, 5 saved.
- Answers to writes: `62 slider`, `67 preset`; of 71, 73 and 76 the command alone; of 64 the value alone.

Known repair if the base stops answering: plug it out and in; hold Game and Dolby 15 s to reset the headset (A1 README.md:7-8).

## Astro A50 generation 3

USB `9886:0015`. R8 also lists 0014, 0018, 001D, 0026, untested (src/drivers/astro.cpp:9-17).

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | 6, usage page FF32 usage 0074, one report 02 in and out, 63 bytes, descriptor of 39 bytes. No keyboard or other keys | A5 evidence/hid-report-descriptor.hex; docs/FINDINGS.md:87-116 | official + tested |
| | R8 says some gen 3 firmware has no report number (astro.cpp:71-75) | R8 | one only |
| Frame | same as gen 4, with the counter | A5 docs/GEN3-IMPLEMENTATION-GUIDE.md section 3; addresses in docs/A50-PROTOCOL.md | official |
| **Battery** | **7C is refused on gen 3.** Ask 72 with payload 01. Answer: 16 data bytes, four groups. Data byte 6 = equalizer preset 1-3, 10 = balance 0-255, **14 = battery: low 7 bits percent, bit 7 charging** | A5 guide section 5; docs/A50-PROTOCOL.md:103,107-109 | official + tested |
| Headset off | not known in A5; R8 asks 54 when it is answered | R8 astro.cpp | one only. Show the level only with care: it may be old |
| Mode switch | none | A5 | |

Settings, read / write, tried on a real base with the old value put back (A5 guide section 4; docs/A50-PROTOCOL.md:148-153). All official:

| Setting | Read / write | Values |
|---|---|---|
| Sidetone (id 5), microphone level (id 4), stream port levels (ids 0-3) | 68 / 62 | 0-100 |
| Equalizer gains | 69 / 63 | -12 to +12 dB, five values |
| Equalizer bands | 70 / 6F | frequency 80-15000 Hz and width; width must be 0 for bands 1 and 5. Leave out at first |
| Default balance | 77 / 73 | 0-255 |
| Base light | 79 / 75 | nine bytes, each 20-70; the write answers status 00 |
| Alert volume | 7A / 76 | 0-100 |
| Microphone equalizer | 7B / 71 | 0 bright, 1 airy, 2 warm |

- Battery bytes, looked up on 2026-12-26 by the coordinator (A5 docs/A50-PROTOCOL.md; guide section 5): counted from 0 at the first byte after LEN, no command in front. Four groups `[02, field, value, 00]`; field 2 = preset (value at 6), 3 = balance (at 10), 4 = battery (at 14). Another field: not reported. STATUS must be 02. The read 77 has no payload.
- Noise gate 6A / 64 **takes 12 bytes on gen 3, not one**. Never send the gen 4 form. Leave closed.
- 61 saves everything. Whether values last after a power loss was not tested.

## Astro A50 generation 5 and A50 X

Gen 5 is `046D:0B1C`, A50 X is `046D:0B0B`. Interface 8, usage page FF32 usage 0074, report 02, 64 bytes (R19 lib/devices/logitech_astro_a50.hpp:15-55).

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Frame | `02 0C LEN 00 CMD HANDLE payload`, LEN = 3 + payload. HANDLE is a number of our choice that comes back | R19 logitech_astro_a50.hpp:15-55 | official (G HUB captures), tested gen 5 |
| Match | same CMD (HANDLE: see below), and LEN above 3. LEN = 3 is only a receipt for a write. The base also sends unasked reports; read up to 8 | R19:125-407 | official |
| **Battery** | 06, no payload: report byte 6 = percent, byte 8 not 0 = docked/charging | R19:125-407; A2 Sources/AstroBarCore/A50XProtocol.swift:20-34,122-163 | official; also tested on an A50 X |
| Headset off | **cannot be seen**: the base answers the same | A2 README.md:88-91 | one only (tested) |
| Balance | 0A: 0-12, 0 = chat, 6 = middle, 12 = game. Read only | R19; A2 | official |
| Volume | 08: byte 8, 0-21 | R19; A2 | official |
| Other things on the interface | A2 says the vendor part stands alone and the consumer keys are on another interface. No descriptor quoted | A2 | claim |

Bytes, looked up on 2026-12-26 by the coordinator (R19 logitech_astro_a50.hpp:155-165 and 53-54): balance is asked with `02 0C 03 00 0A 0C` and answered with `02 0C 04 00 0A 0C VV`. **Match on CMD alone, not on HANDLE:** the battery answer comes back with HANDLE 00, `02 0C 06 00 06 00 LEVEL LEVEL2 DOCK`.

Settings: sidetone 09 (`01 FF`, 0-6), base light 0F (0-100), noise gate 14 (0 off, 1 night, 2 home, 4 tournament). A question for the same number without payload reads them back **on the A50 X** (A2 A50XDevice.swift:123-174; README.md:84-95). On gen 5 nobody has shown the read; A6 bin/astro-a50:11-16 calls them write-only. **Gen 5: battery, balance and volume only. A50 X settings: one tested project.** The names of noise gate value 0 differ. Equalizer 0D: no read-back.

## Astro A20 X and old A20

- A20 X, transmitter `046D:0B35` interface 5, cable `046D:0B2E` interface 3, usage page FFA0 usage 0001: Logitech "Centurion" frames, `50 23 LEN FLAGS index function params`, battery feature 0104 behind bridge feature 0003, answer byte 0 percent, byte 2 = 1 or 2 charging (R19 lib/devices/logitech_astro_a20x.hpp:15-210; lib/devices/protocols/logitech_centurion_protocol.hpp:92-153,242-330,385-453,558-620). R7 takes this over and calls it not verified (docs/protocols.md:4681-4694). **One only. Closed.** No setting with a read-back is known.
- Old A20, `9886:` 0037, 0038, 0039, 0043, 0044, 0045: only R8, "as A50 gen 4", untested. **Closed.**

## Sony INZONE: the frame all models share

The maker's program is INZONE Hub. S1 names its classes and enums in INZONEHub.dll (docs/PROTOCOL.md:603-615); S3 reads the same program on its own (docs/INZONE_Hub_Technical_Reference.md:640-800). So the frame is **official**, and S2 and S9 show it working on real devices.

| Fact | Value | Sources |
|---|---|---|
| Report | 02 in and out, 64 bytes: `02 n packet`, n = packet bytes in this report, at most 62. Longer packets go on in the next report | S1:82-100; S9 PROTOCOL.md:53-64; S3:81-102 |
| Question | `01 00 FC L 96 C3 ADDR ID TYPE tidLo tidHi params SUM`, L = 8 + number of params | S1:100-170; S9:66-109 |
| Answer | `04 FF L 00 96 C3 ADDR ID TYPE tidLo tidHi params SUM`, L = 9 + number of params | same |
| SUM | low byte of a plain sum. Question: from `96` to the last param. Answer: from the `00` in front of `96` | same; S3:686-688 |
| ADDR | 41 = computer to headset, 21 = computer to dongle. Answers 14 and 12 | S1; S3:690-699; S9:75 |
| TYPE | 01 read, 02 write, 10 answer to a read, 20 answer to a write, A0 unasked notice | S3:701-709; S1 |
| Match | same ID, same transaction number, right TYPE, right sum. INZONE Hub shares the channel and its answers arrive too | S1; S9; R7 docs/protocols.md:387-393 |
| Unknown ID | silence, no error. Wait: S9 used 1.5 s. H9 II answers in under 60 ms, Buds in 225-300 ms (S2 SPECS.md:9) | S9 PROTOCOL.md:111-139 |
| Link | read 01 with ADDR 21: 01 = headset linked. 00 = not, 02 = pairing (S6 protocol.rs:32-34) | S9:117; S1 |
| Mode switch for a reading | none | all |
| Equalizer, surround, microphone level | made on the computer, **not in the headset**. There is nothing to send | S1:196-241,555-570; S9:177 |

A write is answered with TYPE 20 that only repeats what was sent. **That is not a proof.** Read again; for noise control, sleep time and voice prompts wait for the A0 notice or about 250 ms, otherwise the old value comes back (S9 PROTOCOL.md:164-175; evidence/2026-12-07-sdk-write-settle-probe.txt).

## Sony INZONE H9 II

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| USB | `054C:0FA8` with the dongle switch on PC. On OTHER it is 0FA9 and has **no control channel** | S9 PROTOCOL.md:11-20; S2 SPECS.md:3; S1:40-42 | official + tested |
| Interface | 5, usage page FF04 usage 0001 | S9 PROTOCOL.md:38-47, evidence/2026-12-07-pc-mode-probe.txt:1-4; R7:3648-3652 | tested |
| **Also on interface 5** | consumer keys 000C (report 0C in); telephony 000B usage 0005 (report 05 in and out); vendor FF13 usage 0001 (reports 06 out, 07 in), **the chip maker's service channel that can erase firmware**. No keyboard | S9:38-47,225-227 | tested. A program let onto this node can reach the service channel too |
| **Battery** | read 04: params `[status, percent]`. Status 0 on battery, 1 charging. Percent FF = headset off | S1; S3:797-803; S9:120; R19 lib/devices/protocols/sony_inzone_protocol.hpp:101-129 | official + tested. S6 says status 2 = error: treat other values as unknown |

Settings with read-back. All written, read back and put back on a real H9 II (S9 PROTOCOL.md:164-175, evidence/2026-12-07-sdk-hw-roundtrip.txt); S2 SPECS.md:118-131 and S4 Sources/InzoneCore/Device.swift:39-56,165-181 use the same numbers. Read and write use the same ID.

| Setting | ID | Params | Notes | Verdict |
|---|---|---|---|---|
| Sidetone | 23 | `[0-10, FF]` | | official + tested |
| Game/chat balance | 22 | `[0-100]` | 0 = all game, 50 = middle, 100 = all chat. Steps of 10 in INZONE Hub | official + tested |
| Headset volume | 21 | `[mute, 0-30, FF]` | a written mute is echoed but not applied: always send 0 | official + tested. Sound gets louder: raise only on a user's own action |
| Noise control | 41 | `[mode, level, FF, voice focus]` | mode 0 off, 1 noise cancelling, 2 ambient; level 1-20; focus 0/1. Read first, change one byte, write all four | official + tested |
| Noise control at power-on | 43 | `[0-3]` | off, cancelling, ambient, last used | official + tested |
| Noise button cycle | 42 | `[off, NC, ambient]`, each 0/1 | at least two must be 1 (S4 Device.swift:618-619) | read tested in S9; write only in S4 |
| Sleep time | 81 | **two bytes** `[m, m]` | 0 = never, 5, 10, 15, 30, 60, 180 minutes. After 0 the second byte keeps the last time | official + tested. S2 sends 05 as second byte, S4 and S9 send the time twice: use the latter |
| Voice prompts | 84 | `[0/1]` | | official + tested |
| Voice language | 83 | `[0-2]` | English, Japanese, Chinese | official + tested |
| Bluetooth at power-on | 63 | `[0-2]` | off, on, last used | official + tested |

Read only: microphone mute 24 (first byte; a written mute is ignored), microphone attached 8F (0 = attached), Bluetooth state 61. Silent on this model: 25, 62, 82, 85, 8E (S9:139).

**Disagreement:** R19 sony_inzone_protocol.hpp assumes sidetone 0-50, volume 0-50 and balance 0-90, and says itself that some ranges are not verified. S1, S2, S4 and S9 agree on 0-10, 0-30 and 0-100, tested. Use those.

Kept after switching off: these are headset settings and the headset answers with them, but no project shows a test over a power cycle.

## Sony INZONE Buds

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| USB | `054C:0EC2`. 0EC3 is the PS5 position (S3 kernel/hid-inzone-battery-dkms/hid_inzone_battery.c:21-22) | S1:26-42; S2 SPECS.md:5 | official + tested |
| Interface | 5, usage page FF04 usage 0001 | S1:26-38,202-215 | tested |
| **Also on it** | consumer keys 000C, vendor FF13 (service channel), FF01, FF03. **No keyboard, no telephony listed** | S1:26-34,202-215 | tested, one only |
| **Battery** | read 04: `[status left, % left, status right, % right, status case, % case]`. FF = that part does not report (bud in the case) | S1:430-486; S3:805-813; S2 SPECS.md:11-30 | official + tested |
| Charging | **not reported at all**. Say "unknown", never "not charging" | S1:457-486; S2:14,24-30 | two separate |
| Case level | a copy from the moment a bud was last put in, not live | S1:488 on; S2:24-27 | two separate |
| Both buds in the case | no answer at all, the dongle stays on USB | S2:28-30; kinako19/inzone-buds-battery-tray (4ebabd26a93acd0901e2806195f7595efe794b03) README.md:30-46 | two separate |
| Left and right | R19 sony_inzone_buds.hpp has them the other way round; S1 checked with one bud docked | S1:440-457 | disagree; S1 is tested and official |

Settings with read-back on real Buds (S1:314-430; S2 SPECS.md:7 confirms volume, balance, sidetone and noise mode on its own Buds): volume 21 `[0, 0-30, FF]`; balance 22 `[0-100]`; sidetone 23 `[0-10, FF]`; noise control 41, four bytes as on the H9 II; sleep time 81 **one byte, only 00 or 0F**; voice prompts 84 `[0/1]`; language 83 `[0-2]`; Bluetooth switching for calls 8E `[0/1]`; microphone mute 24 `[0/1, FF, FF]`, which works on the Buds only. Verdict: official + tested. 8B (touch assignment) is not understood: do not write it.

## Sony INZONE H5

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| USB | `054C:0EBF` | S1:40-42; S3; R19 lib/devices/sony_inzone_h5.hpp:17-25; R7 | official |
| Interface | 5, usage page FF04 usage 0001 (R7:387-391, confirmed on an H5). R19:40-47 says usage 0002 and "three collections" | R7; R19 | **disagree on the usage**: find it by usage page FF04 and report 02 |
| **Battery** | the common question 04, `[status, percent]`, percent FF = off | R7 docs/protocols.md:387-393 (raw answer from a real H5; also names a second project tested on an H5); S3:797-803 | official + tested |
| Other collections | not listed by name | | not found |
| Settings | R19 offers sidetone and microphone level with a guessed range 0-50 | R19 sony_inzone_protocol.hpp:85-93 | one only, range not verified. **Closed** |

## Sony INZONE H9 and H7, first generation

- `054C:0E53` in PC position, 0E4C in PS5 position (no control channel) (S5 docs/protocol.md:8-21).
- **The control channel is a USB serial port, not HID**: interface 6, 460800 baud, 8N1, no flow control, RTS and DTR on (S1:44-68; S3:112-120; S5:21). R7:383 says 115200. The packets are the common ones without the two report bytes. The HID interface 3 has collections 000C, FF00, FF01, FF03 and none of them carries the control channel (S1:46-52).
- Only one program can hold the port. While it is open INZONE Hub cannot reach the headset, and the other way round (S1:66-71).
- Battery 04 `[status, percent]`, official and tested by S1, S5 and S6. The link question 01 is not dependable here; S5:93-94 takes a good battery answer as "linked".
- Settings tested by S1:74-80 on an H9: volume, balance, noise control, sidetone, sleep time (**one byte**: 0, 5, 15, 30, 60, 180). Balance: S5:65 says 0-20, S1 says 0-100: **disagree**.
- H7: nobody tested one. Verdict: well known, but **not buildable as a HID device**; it needs a serial path.

## Audeze Maxwell 2

The first Maxwell and the Maxwell 2 speak the same protocol (Airoha "RACE"). Official readings: R19 from Audeze.exe and a capture (lib/devices/audeze_maxwell_device.hpp:19-24, first Maxwell); M2 from Audeze HQ 1.2.48 (docs/PROTOCOL.md:5-6) with a real Maxwell 2; M1 from Audeze's Android app 1.0.119, class `AirohaHeadsetControlsManagerImpl` (docs/PROTOCOL.md:5-16,198-212), with a real first Maxwell.

| Product id (vendor 3329) | Device | Evidence |
|---|---|---|
| 4B28 | Maxwell 2 Xbox dongle | M2 docs/DEVICE.md:3-10, README.md:131: real device |
| 4B2E | Maxwell 2 Xbox on the cable | M2 README.md:132: real device |
| 4B29 | Maxwell 2 PlayStation/PC dongle | R19 lib/devices/audeze_maxwell2.hpp:27-31 |
| 4B2A | Maxwell 2 PlayStation on the cable | M2 README.md:134: id is a guess |
| 4BA8, 4BA9 | Maxwell 2 ANC dongles | M2 README.md:135-136, R19: seen, settings untested |
| 4B18, 4B19 / 4B1A, 4B1E | first Maxwell dongles / cable | M1 docs/PROTOCOL.md:45-55 |

| Fact | Value | Sources | Verdict |
|---|---|---|---|
| Interface | **the number changes.** Maxwell 2 dongle: 5 with the headset on, **0 with the headset off**. Maxwell 2 on the cable: 0. First Maxwell dongle: 0. Find it by usage page FF13 usage 0001, never by number | M2 docs/PROTOCOL.md:13; R19 audeze_maxwell2.hpp:55-58 (5); M1:59-61 (0 on 4B19) | tested |
| **Also on it (Maxwell 2 dongle, interface 5, descriptor of 175 bytes)** | FF13: 06 out, 07 in, 03, 04 and 0A in. Telephony 000B usage 0005: 05 in and out. Consumer keys 000C usage 0001: 0C in. **No keyboard** | M2 docs/DEVICE.md:26-51 | tested. The list is quoted, the raw bytes are not |
| **Also on it (first Maxwell, interface 0)** | FF13 06 out and 07 in, consumer keys 0C, telephony 05. No keyboard named | M1 docs/PROTOCOL.md:59-63 | tested, one only |
| Danger of access | **the same reports 06 and 07 carry firmware update, erase and factory reset.** A program let onto this node can do all of that | M1:150-174; M3 FLASHING.md:155-165 | official |
| Question | output report 06, 62 bytes: `06 LEN ROUTE bytes`, at most 59 bytes, zero padded. Bytes: `05 5A lenLo lenHi cmdLo cmdHi payload`, len = payload + 2 | M2:19-61; M1:71-119; R19:26-42 | official |
| ROUTE | 80 = to the headset through the dongle; 00 = the device on the cable, or the dongle itself | M2:27; M1:80-84 | official |
| Answer | **fetched with GET_REPORT for input report 07** (Linux: HIDIOCGINPUT, 62 bytes). A plain read sees nothing. LEN 0 = nothing yet; bytes after LEN are old rubbish | M2 docs/NOTES.md:49-53; M1:62-80; R19:260-293 | two separate |
| Answer frame | `05 5B len cmd ...` direct answer, `05 5D` later result. One report can hold several, one can span several reports | M1:85-86,109-119; R19:36-42 | official |
| Match | no counter: match command and setting number. **Reading takes the answer away from every other program**, and ours can be taken too. Repeat a read up to 3 times; **send a write only once** | R19:63-65,309-335; M1:102-107 | official |
| Waits | 50 ms before each fetch, up to 1.25 s; an answer takes 60-120 ms. Requests strictly one after another | R19:63-65,229-232,263; M1:92-93,145-146 | official |
| Checksum | none | all | |
| **Battery** | `05 5A 03 00 D6 0C 00`. First `05 5B 03 00 D6 0C status` (00 good, 02 refused), then `05 5D 05 00 D6 0C status role percent` | M2:94-103; R19:56-57,451-486; M1:186 | official + tested on a Maxwell 2 |
| Charging | **not in the protocol.** Seen only because the headset shows up as its own USB device (4B2E and so on) while on a data cable | M2:103 | tested, one only |
| Headset off | the headset does not answer: time-out. The dongle itself (ROUTE 00) still answers | M2:14,102-103; R19:468-470 | two separate |
| Switching on or off | the dongle leaves USB for about 2 s and comes back, often under another number. The open file is dead: open again. It may replay old answers, so read the state fresh | M2:104; M1:139-142 | two separate |
| Stuck dongle | plays sound, takes writes, but answers every question with LEN 0, also at ROUTE 00. Only replugging helps | M2:14; M1:95-100; M4 src/maxwell/wedge.rs:1-15 | two separate |
| Precision | 52 % and 70 % seen just before and after a restart | M2:105 | one only |
| Mode switch for a reading | none | | |

Settings with read-back.

- Family A: read `01 09 KEY 00`, answer `01 09 KEY 00 status value`; write `00 09 KEY 00 value`, answer `00 09 KEY 00 status`.
- Family B: read `83 2C KEY 00`, answer `83 2C status KEY 00 value`; write `82 2C KEY 00 value`, answer `82 2C status KEY 00`. **The status stands in a different place.**
- Sources for both: M2:119-163; M1:176-212; R19:44-61,93-123,343-418.

| Setting | Family, key | Values | Verdict |
|---|---|---|---|
| Equalizer preset | A 00 | 1-10: Audeze, Treble Boost, Bass Boost, Immersive, Competition, Footsteps, four own | official + tested on a Maxwell 2 (M2:69-92) |
| Microphone noise filter | A 24 | 0 off, 1 low, 2 high | official + tested on a Maxwell 2 (M2:136); not in the Android app |
| Sidetone level | A 2C | 0 to the number read from A 2D (31 seen) | official + tested |
| Sidetone on/off | B 07 | 0 / 1 | **trap:** on a first Maxwell every write flips it, whatever the value (R19:59-60,430-448). Read first; write once, only if it must change; then read again |
| Game/chat balance | B 0B | 0-20, 10 = middle | official for the numbers. **Which end is game: disagree.** The code of R19 (:594-611) makes 0 the chat end, M1:212 says R19 makes 0 the game end, and M1:31 did not check by ear. Do not name the ends before a device check |
| Voice prompt loudness | A 20 | 0-15, 0 = off, 7 = normal | official (M1:201, R19:116-118). M2 allows up to 100 in its code: use 15. M3 PROTOCOL.md:134 names key 20 otherwise, from firmware reading alone |
| Sleep time | B 01 | 8 bytes: `01 00` for on or `00 00` for never, then the seconds in two bytes, low byte first; then the same four bytes again. Allowed: never, 5, 10, 15, 30, 45, 60, 90, 120, 240, 360 minutes | official (M1:209; R19:554-580). M2:161 lists the reading on a Maxwell 2 (0, 300, 600, 1200 s), but its code refuses to write it (maxwell2/protocol.py:235-257): **on a Maxwell 2 no project shows the write working** |

- Setting sidetone: switch it on first, wait for the answer, then write the level. The level alone wakes sidetone on a first Maxwell but leaves a Maxwell 2 silent (R19:59-61,503-516).
- Read only: microphone mute A 22, 00 muted, FF not (M2:135; M1:202).
- Kept after switching off: no project says so for these keys on a Maxwell 2.
- Own equalizer curves: possible, but they write into permanent storage (844-byte records). Leave closed.
- **Closed on the Maxwell 2:** volume limiter A 28 and channel gains A 29, A 2A. The Maxwell 2 answers 80 for all three and refuses a gain write (M2:137-152).

## Never send

**Razer Barracuda X, 0552** (R1 docs/FIRMWARE_ANALYSIS.md:131-162; docs/COMMAND_REVIEW.md:104-267; docs/PROTOCOL.md:220-318)

- Bare outer codes 41, 42, 43, 44, C2, D1, D2: restart, chip registers, memory.
- Group 06 numbers 22, 30, 35-39, 3A, 3C, 42, 44, 48, 60-68: write or erase storage, restart.
- Group 07 numbers 0D and E1-E4: delete the pairing, factory reset. Number 09: pairing. Power off: `08 00 02`.
- Group 0E numbers F0 and E5: pairing. 2D / AD hold Bluetooth addresses: do not read or log.
- Voice prompt language: it installs firmware.
- Do not leave remote mode on; it is suspected of muting the sound (R8 razer_barracuda_gate.h:2-17).

**Razer Barracuda, 053C and 0584**

- 053C: no trying of bare codes one after another. It put the receiver into its boot loader (5020) and it had to be written again (R5 FINDINGS.txt:205-216). No classes 06, 07 and no pairing numbers of 0E.
- 0584: no kind 04 frames with unknown values (R6 docs/protocol.md:145-147).

**Razer BlackShark and Kraken**

- Any frame on usage page FF13 (reports 06 and 07): the chip maker's service channel, with firmware writes.
- BlackShark V3: 21 sent every 2 s breaks the link; 9E as a question; DF restarts the link (sources in the V3 section).
- Kraken V4 Pro: the feature-report handshake while the cable is in stops the base light until replugging (R17 README.md:121-125). No "recovery" replay of captured traffic.

**Astro**

- 61 on its own initiative: it saves everything, also what other programs changed. Only on the user's own click.
- The one-byte noise gate (64) on a gen 3. The gen 3 wants one of four fixed 12-byte packets (A5 guide section 4.2).
- The two-byte form of 63 on an A50; it belongs to the A20 (A5 guide section 4).
- Codes nobody has explained, such as DA on gen 3, and every firmware command.
- Slider values above 100: the base takes them (R19 logitech_astro_a50_gen4.hpp:68).

**Sony INZONE**

- ID A0: firmware update (S3:750).
- Everything on usage page FF13, reports 06 and 07: flash write 0402, flash erase 0404, memory write 1681, storage writes and update 1Cxx (S9 PROTOCOL.md:225-227).
- 8B on the Buds: block not understood (S1). 05 (host switch): meaning unknown (S9:121).
- ID 02 returns serial numbers: do not log it. FF13 also gives out a Bluetooth address by itself (S9:215-221).

**Audeze Maxwell and Maxwell 2** (all on the ordinary reports 06 / 07)

- 1101 with payload `95 00`: factory reset (M1 docs/PROTOCOL.md:165). No other key event through 1101 either.
- 1C00 to 1C0A except 1C07 (version): firmware update; 1C02 restarts. 0402 writes and 0404 erases flash (M1:173-174; M3 FLASHING.md:155-165). A wrong boot loader kills the device for good (M3 BOOTLOADER.md:186).
- 0A0D and 0A01: write permanent storage. 1680: raw memory access.
- A 28 with 8E: takes the volume limit off, louder amplifier (M1:205,214-216). A 28, 29, 2A in general.
- Sidetone switch and sidetone level back to back without waiting: **it crashed a first Maxwell's firmware** (R19 commit 88630ad, message).
- A second try of a write whose answer did not come.
- 2CB1 messages carry what looks like a Bluetooth address: do not log (M1:136-137).

## Not found

- Barracuda Pro: interface number and any setting shown on a real device.
- BlackShark V2 Pro 2020 and PlayStation: settings with read-back.
- Full list of collections for Barracuda X 0550, Barracuda 053C, BlackShark V2 Pro 2023 and Kraken V4 Pro.
- Astro A50 gen 5: a quoted descriptor, any read-back of a setting on a real gen 5, a sign that the headset is off.
- Astro A50 gen 3: a proven sign that the headset is off.
- Old Astro A20: any real device. A20 X: a second project with a real device.
- INZONE H5: names of all collections, ranges of its settings.
- INZONE H7 first generation: any real device.
- Maxwell 2: raw descriptor bytes; the collections on interface 0 when the headset is off; a sleep-time write; whether settings survive a power cycle; anything tested on the ANC models except their ids.
- lqvp/inzone-buds-reverse is an empty repository.
- No download was refused.

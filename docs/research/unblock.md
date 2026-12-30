# Settings that were closed: what was looked for, what was found

Work list of 2026-12-24. **Nothing here was tried on a device by us.** Every fact was read, nothing was copied; the line that settles a row
was opened before the row was opened in the code. The exact sources of each command are beside it in the code (`SENT` lists, `has.rs`,
`models.rs`, `send_gate.rs`, `lists.rs`) and in the audits.

**Rule** (owner, 2026-12-25, for every kind of device; full text: H2 in `docs/engineering-rules.md`). One official source is enough: the maker's own
app, its data files, documents, published source or firmware, or a published reading that names the app and the place in it. Two separate sources
that agree only where nothing official exists. A real device beats both, and readings that disagree close the setting. The device answers the question first,
the change is confirmed, the original is kept, and "nobody has tried it" is shown where that is so. The rows below were looked for under the
older rules of 2026-12-21 and 2026-12-24.

**Results.** *Open*: in the app and `dcx`. *Ready*: the sources pass, it is not built. *Asks the owner*: passes, but it is on our own
closed list. *Closed*: with the record that would open it.

**Where was looked.** GitHub code, issue, repository and commit search by the bytes, product ids and function names, in English and for a part in
Chinese; more than 600 public repositories cloned from github.com and gitlab.com, projects in Chinese, Russian, Portuguese and other languages among
them. For Razer no search was made in Japanese, Korean, German or Russian: that is still worth doing.
**Blocked, and not worked around:** codeberg.org, gitee.com, lore.kernel.org, patchwork, reddit, grep.app, sourcegraph, and GitHub's own
issue pages: issue texts were read through the search, comments under them were not.

## Razer

O openrazer d2ef6275 (GPL-2.0), RT Couiz/rztray 6518c4db (MIT, from the maker's product files), S gh123man/OpenSnek 9fc182bc (Apache-2.0,
own hardware), M SorcRR/MacRazer 8814e779 (GPL-2.0, owners' tests), B infinityInfinite/secbird 9353e237 (MIT/Apache-2.0, owners' reports in
its issues), FN MatthewSaintBull/freenapse 29577169 (MIT).

| Setting | Models | Was missing | Found | Result |
|---|---|---|---|---|
| Polling rate, `00:40` | 009F, 00BE, 00BF | which command counts | O `razermouse_driver.c` L2258-2272, L2336-2349, RT `mice.rs` L1872, L2544, the same six rates. M: a 00BE says 2000 to `00:C0` and 1000 to the old question | **Open**; 009F "not tried" |
| Polling rate | 00C3 | the same | O the same, second write with id FF; openrazer issue 2950: about 7400 Hz measured with `00:40`, while the old register said 1000 | left to the session for popular mice |
| Polling rate | 00C2, 02B3 | | 00C2: O `00:05`, RT `00:0E`. 02B3: O's pull request 2941 `00:40`, A1mAssist/OpenSynapse `00:0E` | Closed. Opens: one write with the measured rate before and after |
| Lights | 00EA; 00EB (new) | written as 00, read as 0A | S `BASILISK_V4_HYPERSPEED_USB.md` L29-30, L70-73 (own mouse), O's pull request 2959 (another owner), RT | **Open**. The guard takes the number 0 for these two ids alone |
| Lights | 025A; 025C (new) | which light number | O 05, pull request 1901 (an owner of a 025C: "all the others work") | **Open** |
| Brightness | 02B3 | second source | O's pull request 2941 L4174, L4354 (an owner), RT `keyboards.rs` L1509 | **Open**, not tried |
| Sleep time | 00D0, 00D1 | second source | O L3525, L3636; FN `FEATURES.md` L224-227: the sister 00C8, written and read back | **Open**, not tried |
| Lights | 24 cabled keyboards and keypads without an entry, 02BA, 02B9, 02CC, 02CD | interface, second source | O and RT for each; B's reports for 026B 02A5 028D 0241 0226 025E 022B 02A6 02A7 02EA 0266 02E3; the usage of the others is OpenRGB's a4d6ce27 | **Open**, not tried. For 02B9, 02CC, 02CD the usage is taken from their sisters: if it is wrong they are not found and nothing is sent. 022B: brightness only read, O and RT use two numbers |
| Polling rate | 026B 0287 028D 02A5 | second source | O `razerkbd_driver.c` L4829, L4900, RT | **Open**, not tried |
| DPI, polling, lights | 0096, 0093, 0068, 006A, 00A1 | interface, second source | M L754-759, L1126-1146, L1201-1207; O; RT | **Open**; 006A and 00A1 not tried; 0068 without lights (its mat has the same id) |
| Wheel mode, acceleration, smart reel (`02:30`) | 00E7, 00E8 | second source | O's pull requests 2904 and 2945 (two owners), B's pull request 62 | Ready. The old mode is read for about a second; ask `15:8B` first |
| Wheel (`02:30`) | 00E2, 00E3 | | **Known harm:** B issue 126, the wheel "stops working ... locks itself to tactile" | Closed. Opens: captures of the maker's app from two of these mice, and a replay after which the wheel works |
| Wheel | 00A7, 00A8 | | `02:B0` is refused. A stage of its own, `15:00` 1 to 6: anoraknophobia/RazerTux 552afae7, jonasthim/razinux 795f88e8 | **Open** as another kind of setting, 1 to 6; on the receiver not tried |
| Sleep time | 02C9 | second source | RT; B's pull request 28 (a real one); 15 to 60 minutes | **Open**, with its own limits. `07:88` is asked first; `07:08` is not sent |
| Sleep time | other keyboards | | RT alone | Closed. Opens: `07:83`, `07:03`, `07:83` on one |
| Lights, class 03 | 0043; 0040, 0034 on and off only | read-back | O; mbuesch/razer f63d9ea3, older than O | Ready: three commands and three questions for one light |
| Lights | 0067, 0088 | | seen to fail more often than to work (M) | Closed. Opens: one run in the used profile, read before and after, with the colour seen |
| Lights | 0046 004C 004F 0044 0045 0050 0053 | | no question for the effect, or one source | Closed. Opens: `03:80`, `03:82`, `03:83` before and after one write |
| Low battery threshold, `07:01` | 45 mice and more | the scale | O, RT, M and OpenMouse agree now: a share of 255, 0C to 3F for 5 to 25 % | **Asks the owner**: on `NEVER_SENT` |
| Low battery threshold | 00CC 00CD 00D6 00D7 | | one project reads a plain percentage | Closed. Opens: a `07:81` answer beside the maker's app |

## Logitech mice and keyboards

| Setting | Found | Result |
|---|---|---|
| Keyboard backlight, 1982 | Logitech's own paper (in mevdschee/logirgb 210216e), Solaar e7304c4 `hidpp20.py` L1141-1161, OpenLogi de4fc413, writes on two real keyboards. The "fourth fade time" does not exist | **Open** for version 3: automatic and levels in one row, so the way back is always there. Tried by others on an MX Keys Mini and an MX Keys S at a receiver |
| 1990 | It is the feature of the Litra lamps | Closed: no keyboard on record has it |
| Wheel never free (`FF`), wheel force, 2110 and 2111 | The papers of both, Solaar `settings_templates.py` L698-779, logiops d3a6685 | Ready: two new kinds of setting |
| Lights in the stored profiles of G915 TKL, G815 | csmarvz/g-lite 584433c, thisfrontenddev/dotfiles e5b85a0, two owners | Ready: writes the profile memory |
| Which light is which, G403 G703 G903 | libratbag against three others | Closed. Opens: two colours in the two records, and which light took which |
| G keys in stored profiles | one source | Closed. Opens: a sector before and after one key was changed in G HUB |
| Cabled C095 C098 C09A C09B | HID++ alone on interface 2 (four sources) | Ready, listing only; C095 and C098: read the descriptor first |
| Cabled C07D C08B C099 C332 | what is typed comes on the same interface | Closed on Linux |
| Voltage as a percentage, 1001 | the maker's table covers three mice | Closed: it would be an estimate |

## USB headsets

| Setting | Models | Found | Result |
|---|---|---|---|
| Listed at all | HyperX Cloud II Wireless (HP) | We looked on interface 0; hex-dump/perihub issue 478 and wushuai0802/myfinder-device-battery issue 4035 show real ones on 3 | **Bug, corrected** |
| Power-off timer | Logitech PRO X, G535, G935 | craftycorvid/famulus 049be0b recording L24-25, L50-57 (index 6, not 7: the old "disagreement"); HeadsetControl 580e62d `logitech_g535.hpp` L84-110; mattmattmatt1/g935-linux d2ec7e7 L1139-1155; Solaar L1619 | **Open** |
| Sidetone on and off | Cloud II (HP) | HyperHeadset 4575766 `cloud_ii_wireless_dts.rs` L128-142; lbkeppler/lowerx a427271 `README.md` L78 (a sister, real) | **Open** |
| Sidetone read, timer | Cloud III S | GabrielRoncari/Hyperx-LINUX a4800a8 `cloud3s.md` L39-42 (real), HyperHeadset, Tomlacko/cloud3s-web-control 033125c | **Open**, 10, 20, 30 minutes. "Never" closed: 0 against 7AC0 |
| Battery, sidetone, timer | Cloud III Wireless 05B7, 0C9D | 0zLloen/headset-firmware-re 2d30dba `usb-and-hid.md` L126-134 (set, read back, restored); HyperHeadset; HyperBatteryMonitor 21083dc | **Open**; 0C9D not tried |
| Battery, timer | Cloud Alpha Wireless 098D | HeadsetControl, HyperBatteryMonitor, FedeltaMedia/hyperx-cloud-alpha-battery 4ceafb2; interface from s0ng1v/Octans issues 51, 52 | **Open** |
| Sidetone | Cloud Alpha Wireless | the change has three sources, the question `05` only HyperHeadset | Closed. Opens: the answer to `21 BB 05` before and after `21 BB 10 01` |
| Battery, sidetone, timer | Arctis Nova 5, 5X | HeadsetControl `steelseries_arctis_nova_5.hpp` L178-287 (real), Linux-Arctis-Manager 1ccd4e4, real answers in Arctis-Sound-Manager 4a0f228 | **Open**, without a save command (one source; the one that sends it also sends `35`, the radio mode) |
| Sidetone, timer | Nova 7 and 7X, newer firmware; 22AB (new) | The maker's description gives them the Gen 2's protocol; read back on a real 227E | **Open**, not tried |
| Battery | Arctis 1 Wireless, Arctis 7 | HeadsetControl 580e62d `steelseries_arctis_1.hpp` L59-L74, `_7.hpp` L65-L80 (owners); Linux-Arctis-Manager 1ccd4e4 `base_arctis_1_wireless.yaml` L24-L33, `base_arctis_7.yaml` L60-L76; the Linux driver | **Open**, reading only |
| Battery | Arctis Pro Wireless | the Linux driver, HeadsetControl 580e62d, Linux-Arctis-Manager 1ccd4e4 (an owner's answer) | **Open**, reading only, in five steps |
| Battery, sidetone, timer | Logitech PRO X 2 (0AF7) | a real one in csmarvz/g-lite 584433c (read, set, heard, read again), HeadsetControl, Solaar, the Linux driver | **Open**. Its equalizer: ready, not built |
| Sidetone, timer | Arctis 9 | steelmc 7f97b20b: a real transmitter on interface 0, each setting changed and read back | **Open** since 2026-12-25. Its battery is a voltage: closed |
| Read-back | Nova 7 first firmware, 7P | nobody shows an answer | Closed. Opens: the answers to `20` and `A0` of a 2202 |
| 2258, 22A4 | Nova 7X | percentage against five steps | Closed. Opens: one `B0` answer with the headset more than half full |
| Timer | Corsair HS80 RGB Wireless | sources agree | Closed: a change needs software mode |
| Stored sidetone gain, timer, light brightness | Corsair Virtuoso XT receiver 0A64 | HeadsetControl 17fc34f, `lib/devices/corsair_virtuoso_xt.hpp` | **Open** with the owner-approved temporary mode switch, recovery note, fresh read-back, pop warning and 30-second wake hold. Device Center hardware testing is pending |
| Sidetone, timer | Void Elite, HS70 | no read-back, no timer command | Closed. Opens: a capture of iCUE moving the slider |
| Sidetone enable switch | Virtuoso XT | Separate from the stored gain | Closed. No write to `46` |
| Cloud II (Kingston), Cloud Flight | | known "strange sound"; only a voltage | Closed. Opens: a capture of NGENUITY |

## SteelSeries mice and keyboards

| Setting | Models | Found | Result |
|---|---|---|---|
| Keys, `36` and `B6` | Apex Pro TKL 2023, 1628 (new) | Ven0m0/steelseriesgg-rs f51f5b8 (changed, read back, restored), Kaan88/mdapex 2d19446, PashOK7/HallJoy 753f88f | **Open**, 83 keys. Off (`00`) and media keys (`61`): nobody has tried them, and the page and `dcx` say so. It has five profiles (mdapex DESIGN.md L15-L18, L380) and no two sources have a question for the one in use, so nothing is written over keys that are neither the copy nor ours. Left out: the two keys only a tall Enter has and the Japanese ones, because which it is would need another question; mouse buttons and macros on a key |
| How deep a key goes, live | 1642; 1610, 1614, 1640 | the question has one origin | Closed. Opens: `B8 61` of a 1628 or `B1 01 1A` of a 1640 from a second person |
| DPI, brightness, buttons | Rival 3 Gen 2, 1870 | the changes are proven; the questions `B4`, `A3`, `AA` are read from the firmware only | Closed. Opens: those three answers of one mouse. **Correction:** our audit said that alloyctl saw no answer; it never asked these |
| Sleep | Aerox 9 | the question `E9` in steelmc alone | Closed. Opens: `A9` or `E9` and the time that GG shows |
| Sleep, high efficiency, lights | Aerox 3 Gen 2 | no answer on record | Closed. Opens: `A8` and `A3` before and after one change in GG |
| Brightness | Apex Pro, Apex 7 TKL | known not to work | Closed |

## RongYuan (MonsGeek, Akko, Attack Shark, Ajazz)

OM OpenMouse-Project/mouse-protocol da38edb5, IX codewithwan/innox2-mac 50500d13, DM d3m3nk0/attack-shark-r2-r3-linux a9e1841.

| Setting | Models | Found | Result |
|---|---|---|---|
| Lift-off distance (byte 52), straight lines (byte 53) | mice with PAW3395 (two heights), PAW3950 and 3955 (three) | OM (real 1755, 1851, 1893), IX (real 1506), DM (real 1893) | **Open** |
| Ripple control (bit 2 of byte 12) | the same | OM and IX call it ripple, DM and three others motion sync or "smooth" | Closed. Opens: the maker's app switching one of the two, with the block before and after |
| Buttons (`50`, read by `D0`) | 1755, 1851 | OM wrote, read back and restored on both; IX only on 1506 | **Asks the owner**: on no id did both see it work, which the approval asks for. Built as a commit of its own that is not on the branch |
| Rapid trigger on and off | magnetic keyboards of the newer set, firmware 3.00 to 5.FF | OpenFun60 fb385b9 (real FUN60 Ultra), hallboard e44694eb `tools/gui_real.py` L92-L104 (real TK75 V5, set, read back, restored) | **Open**; "not tried" on every model but the FUN60 Ultra |
| How far a key moves for it, tables 2 and 3 | the same | OpenFun60 fb385b9 `docs/PROTOCOL.md` L3, L70-L76 (real FUN60 Ultra, written and read back); hallboard e44694eb `tools/gui_real.py` L92-L104 (check script for a real TK75 V5) | **Open**, 0.10 to 2.00 mm. An old 0 goes back, once rapid trigger is seen to be off; another unknown number is not changed |
| How far a key moves for it | the same | OpenFun60 `mcp/Tools.cs` L209, hallboard `magnet.py` L72-L73, PlayerintheBUG 1f28144e `ui/PROTOCOLLO.md` L109: 0.01 to 2.00 mm | Ready: two more sliders |
| Models whose command set was uncertain | 15 with the chip YC3123 | the maker's list (sharkfin), the chip in the board's name, five real keyboards of that chip, two firmware images | **Open** |
| | 12 with RY6602 (3543 3579 3582 3658 3954 3955 4017 4018 4311 4374 4379 4397) | the same with one real keyboard | Closed. Opens: `8F` and `89` of one more |
| | 12 with RY6609, 2 with PAN1086, 969 1308 1991 | no real keyboard | Closed. Opens: `8F` and `89` of one of them |
| Battery of a keyboard on its cable | all | New set, `82`: always 100 on a real FUN60 Ultra (OpenFun60 5bdc832 `PROTOCOL.md` L28). Old set, `83`: 0, 100 or a frozen value on four real ones | Closed, **known not to work** |

## VIA

| Setting | Found | Result |
|---|---|---|
| Light below the keys, `07 02` `08 02` `09 02`, version 11 and later | QMK, Remap 6f41d2f4, rumcake d73468f7; real: mymakercorner/nazg f4710d78 `CLAUDE.md` L186 | **Open**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree |
| The one light up to version 10, `07 80` to `83`, `09` | vial-gui aef8222a, vitaly e851da22; real: Sora-bluesky/kbd-signal 09a3e26f (Keychron K8 Pro), diude1/Matrix-Vial-Light 6d85506 | **Open**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree; "not tried": `09` there keeps every light at once, and nobody wrote that it survived unplugging |
| LED matrix, `07 05` `08 05` `09 05`, version 12 and later | QMK and rumcake, two firmwares written apart. **No real keyboard anywhere** | **Open**, opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree; "not tried" |

On a keyboard with rumcake effect 0 may not switch the light off: that firmware has a separate switch. The read-back shows it.

## Corsair

| Setting | Models | Found | Result |
|---|---|---|---|
| Report rate, DPI, brightness **without software mode** | Scimitar RGB Elite, cable, 1BE3 (listed since 2026-12-30: read, and angle snapping changed) | OpenMouse `captures/corsair-scimitar-rgb-elite/README.md` L26-40 (set and read back) and its iCUE recording; OpenLinkHub 4bf0a06 `scimitar.go`; ckb-next e22eaf2f | **Asks the owner**: `01 01`, `01 02`, `01 21`, `01 22` are on `NEVER_SENT` for every Corsair device. **Correction:** `corsair.md` said that no source shows a write in hardware mode |
| Report rate, `07 0A` | NXP mice, 1B5C and six more | ckb-next `device_mouse.c` L97-104, OpenLinkHub, z64me/harpoon-rgb-mouse 927c914 (real) | Ready. Only 1, 2, 4, 8: a wrong value is kept by the mouse; it leaves USB and comes back |
| DPI | the other NXP mice, M65 RGB Elite and Glaive among them | the answers of two real mice have different byte orders | Closed. Opens: `0E 13 D1 00` with the DPI that iCUE shows |
| Battery | receivers 1B65 1B81 1BDC 2B00 | two sources each, real for 1BDC and 2B00 | Built (2026-12-30) |
| Battery | 2B1B 2B42 | one origin | Closed. Opens: `01 01 01 02 0F` and its answer from someone who recorded iCUE |
| Sleep | Bragi devices | `0E` has two sources to read; a change is refused in hardware mode | Ready to read; a change stays closed |

**What software mode would take** (`01 03`; it stays closed). In it the buttons and keys come as Corsair's own reports: the program must play every
one of them, or clicks stop (ckb-next issue 854, a real Dark Core). It must be kept alive with `12` every 10 to 50 seconds, and set back with
`01 03 00 01` after closing what is open. If the program dies, the device stays without buttons until it falls back or is unplugged; no source says
after what time. Kept afterwards: rate, brightness, lift-off, the DPI stage; lost: live DPI, straight lines (OpenMouse, a real Ironclaw).

## Earbuds and headphones

| Setting | Models | Sources (the real one first) | Result |
|---|---|---|---|
| Noise control, equalizer 1 to 5, low latency, two devices, gestures | CMF Buds Neo | kbmod/earlink 2748530, BudsLink pull request 97, two owners; PairFree 629c1344 with a real reply | **Open** |
| Bass; Immersion Boost; spatial sound | CMF Buds Neo | a real pair answers 05, which "twice the level" cannot give; one byte against two | Closed. Opens: a phone's Bluetooth log of the maker's app moving each |
| Low latency | CMF Buds | YTArmen/cmf-buds-linux 1e4dc03 L131-141; BudsLink | **Open** |
| Noise control | CMF Buds | the same owner has 01 to 03, 05, 07; the maker's list has one strength | Closed. Opens: the answer to `C01E` after the maker's app set each mode |
| Bass, low latency | CMF Buds 2a | abhinavbahadursingh/cmfBuds2 9772e36, FRSRD/BudsControl 85150a0, two owners | **Open** |
| Low latency, gestures | Nothing Ear (open) | a log of the maker's app in PairFree; BudsLink | **Open** |
| Dynamic bass | Nord Buds 3 Pro, Buds Pro 3 | S1M0N38/opnb3p c034d1b, chirag3082/nordbuds 4eba62d; nic0manz/oneplus_buds3_pro_dotnet ecb5ab8; the maker's data | **Open** |
| Dynamic bass | Nord Buds 4 | sent by one owner's program, no result on record | Closed. Opens: `010D`, `0403 1D 01`, `010D`, with firmware |
| Equalizer | Buds Pro 2; Nord Buds 3 | GazzasaurusRex/oneplus-buds-omarchy b85229d L28-35; melodyctl issue 1; the maker's data | **Open** |
| Gestures, find | OnePlus Buds 4 | pacceka-buddha/BudsControl 7a93986 L38-39, erratos/OpoMelodyTray 2b3bf7b L128-130 | **Open** |
| Voice assistant gesture | realme | 04 in captures of four models, 03 in the maker's data for 57 | Closed. Opens, for each model: a phone's log of setting it, and the tap that starts it |
| Noise control | OPPO Enco X3, Enco Free4（丹拿版）, OnePlus Buds Pro | JonathanChan-geek/EncoX3-Mac 1aec5e6, biu-ykxl/oppo-enco-controller 4cfd976, GazzasaurusRex/oneplus-buds-omarchy b85229d L17-18; the maker's data in PairFree 629c134 | **Open** for the modes on record |
| Equalizer | OPPO Enco X3 (0, 1, 2, 3, 7), OnePlus Buds Pro (0 to 3, heard) | the same; the names are the maker's own, in PairFree 629c134 `data/oneplus/devices.json` L597-L614, L8398-L8419 | **Open**, five and four presets by name |
| Noise control | OPPO Enco Free4 `068C10` | Zeno-cc/OPPO-Earbuds-Mac-Controller ba6917b `docs/DEVICE_SUPPORT.md` L13: status values only; wang29a/EncoFree4Menu 380b920 `README.md` L34: Off and Deep set and read back, without the product id; Xocks/Enco-Free4-Control-for-macOS 0a665dc `docs/Feature_Status.md`: every mode set and read back, with the product id | **Open**. This and what else two public sources open for OnePlus, OPPO and realme: `docs/oppo-id-audit.md`, "Opened with two public sources" |
| Enco Free4 Dynaudio, `18` `1B` `0422` | | **Known harm: they drop the link** | Closed |
| Equalizer | Galaxy Buds Core, Buds3, Buds FE | Mr-L3gne/buds-studio a0ef0a2 L455, Sliv3er/Silverbud fd579bb L117, agentsc07/buds-sidekick 0c9cc51 L16; GalaxyBudsClient | **Open** |
| Low latency | Galaxy Buds Core | buds-studio L489; Samsung's app in PairFree | **Open** |
| Ambient and noise cancelling level | Galaxy Buds3 Pro | linziyou0601/galaxy-buds-mac-control f1ec18f L71; Samsung's plugin in shu-vro/openbuds 80cc97a L183-184 | **Open** |
| Ambient level 0 to 2 | Galaxy Buds2 Pro | furkanisikay/BudsSwitch 4e6f679 L122; GalaxyBudsClient | **Open** |
| Other refused Galaxy settings | | sources still disagree; the Buds3 ignore ambient and adaptive | Closed. Opens: for each, the change, its acknowledgement and the state at the next connection |
| Equalizer, sound mode | Edifier W820NB Plus | mechanig/edifier-control 08a4f96 L65-68, `smoke.py` L45-48; Edifier's app in edifier-connect-next 59cf291 | **Open**, without preset 5 |
| Sound mode | Edifier W830NB | TIANLI0/EncoDeck 8ee8018 L423-430 | **Open** |
| Equalizer | Edifier Fit900NB | pgntgz/QuietFlow f861e06 L54-56 (capture); edifier-connect-next L152 | **Open** |
| Equalizer; ambient level | Edifier W830NB | only value 0 is on record | Closed. Opens: one other preset written and read; `C1 [1B 05 07]` and the answer to `CC` |
| Noise mode | Soundcore Space One Pro | SckraT/SoundcoreNext c1bf3e6 (measured), OpenSCQ30 b9d2bab | **Open**: `06 81` with six bytes, five carried back |
| Noise mode | Soundcore Space 2 | OpenSCQ30 b9d2bab, PairFree 629c134 ("not tried on the headphones"); ncr/omarchy-headphones beb14a2, an owner's frames | **Open** (later on 2026-12-25) |
| Pause when taken out | Jabra Elite 8 Active | Kindleshard/unofficial-jabra-elite-8-active cb19218 L339-L346 (real); PairFree 0ebba78 `docs/jabra/SETTINGS.md` L56, the form of this model | **Open** |
| In-ear detection | Jabra Elite 8 Active | the same, L272-L280: Jabra Sound+ 5.21.0 recorded switching it on a real one, sent to `04` and read back; L81, the form of this model, has `08` | **Open** since 2026-12-26: official, and a real device beats a reading |
| Wind noise | Jabra Elite 8 Active | the same, L255-L264: the app recorded switching it on a real one, and read back | **Open** since 2026-12-26: official |
| Balance, VoiceAware, voice prompts, automatic power off | JBL Live 770NC | mauricioprado00/jbl-ctl 0927c9f `jbl.py:148-181`, `:221-278` (real); PairFree 0ebba78 L119-135, L197, L211-213 (the maker's app) | **Open** |
| Battery, firmware, settings shown; noise mode | Soundcore Liberty 4 Pro | SoundcoreNext c1bf3e6 (capture, set and read back), PairFree 629c134 L709-719 | **Open**: the mode goes to its end of the scale |
| The other settings | Soundcore Liberty 4 Pro | the same | **Open** since: wind noise, power off, wearing detection, low battery prompt on 04.29 (`docs/soundcore-id-audit.md`). The equalizer since 2026-12-26. Not yet: strength, spatial audio, easy chat |
| Noise mode | Soundcore P31i, P40i | no frame of a real one | Closed. Opens: one `06 81` and the next state |
| Press and hold | AirPods | applied, but never told back | Closed. Opens: a recorded `09 1A` sent by the AirPods |
| Two devices at once | Bose QuietComfort 45 | xinutec/volume db0bd5a `docs/bose-settings.md` L61-74 (its own pair: switched, read back, restored); the maker's command and its one byte: [bose-id-audit.md](../bose-id-audit.md), `0x010A` | Ready. Turning it off can end our own link: it needs a question first, then a new connection and a reading before it counts as done. That is a kind of confirmation the app does not have yet |
| Two devices at once | Bose QC Ultra Earbuds | one source, and a disagreement | Closed. Opens: `01 0A 02 01 07` and `... 06` with the answers |

## Found on the way: what is sent today and should be looked at

1. **Galaxy custom ambient (`82`)** went out with four bytes where real earbuds have six. **Closed on 2026-12-25** on the Buds2, Buds2 Pro, Buds FE, Buds Core and Buds3 Pro.
2. **Nord Buds 2**: the sources disagree which noise byte is off and which on. **Closed on 2026-12-25**, and the two are not named.
3. **DeathAdder V3 Pro receiver (00C3)**: reading `00:05` back does not prove the rate, see above.
4. **VIA `09` up to version 10**: nobody showed that a change survives unplugging. The page and `dcx` say so since 2026-12-25.
5. **0287 and 028D** with firmware from 1.5 on have another usage and are not found. Opens: an owner's list of interface and usage on 1.5.

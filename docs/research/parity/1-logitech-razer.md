# Logitech and Razer: what the makers' apps can do that we cannot (mice and keyboards)

Work list for building sessions, by a research session on 2026-12-28. Not checked line by line: read each source again before building on it.

Read on 2026-12-28 against /home/user/wt/ocreview (0.1.31). Nothing was built, tried on a device or changed. "Many / some / few" for the number of
people is my own guess from how common a model is; no sales numbers were found.

**Sources, with the commit that was read.** SO = Solaar e7304c4 (GPL-2.0), `lib/logitech_receiver/settings_templates.py`. OL = OpenLogi 6e55f37
(MIT/Apache-2.0), `crates/openlogi-hidpp/src/feature/`; many places name Options+ 2.8. LP = Logitech's own papers, in mevdschee/logirgb 210216e (MIT)
`research/drive-download.zip`: official. OM = OpenMouse mouse-protocol 518e27c (AGPL-3.0), `docs/logitech-support.md`. PH = PeriHub a232c0e (MIT).
OG = OpenRGB 04aeccb (GPL-2.0). LB = libratbag f77322f (MIT). OR = OpenRazer d2ef627 (GPL-2.0). RT = rztray 6518c4d (MIT), `docs/protocol.md`; real devices: Viper V4 Pro, BlackWidow V3 Pro.
FN = freenapse 2957716 (MIT), `FEATURES.md`; real Viper V3 Pro. QD = razerqdhid 4363a88 (MIT). ER = easyrazer 695830e (GPL-3.0); it
names the Synapse 4 module 678 and the firmware: official. UN = uncoil 46055f5 (GPL-3.0), `docs/PROTOCOL.md`; reads Synapse's own logs and real devices.
GPL and AGPL sources: take facts only, no code. Code paths below are under `crates/`; LOG = `dc-protocol/src/input/logitech/`, RAZ = `dc-protocol/src/input/razer/`.

## A. Work list, best first

Verdicts: **now** = an official source, or two separate ones, or a real device of that model with read-back plus a second source.
**Try it** = sources differ, or only one that is not official. Effort S = up to a day, M = some days, L = a week or more (for one programmer).

| # | Brand | Feature | Models | Source and place | Verdict | Effort | Code touched | Read back? |
|---|---|---|---|---|---|---|---|---|
| 1 | Logitech | Add the cabled G mice that sit on interface 1: DPI, steps, rate, buttons, lights come with code we have | G203/G102 Lightsync C092 (many), G502 Proteus Spectrum C332 (some) | SO `descriptors.py` L424, L429 and OG `LogitechControllerDetect.cpp` L1543, L1753 agree. G203 memory is format 4 (PH `docs/devices.md` L259, from LB PR 1676) | now | S | LOG `models.rs` L37-47, L82-93; `docs/input-id-audit.md` L1210 | yes |
| 2 | Razer | Second layer (Hypershift / Fn) of keyboards, stored in the keyboard | BlackWidow V4 Pro 75% 02B3, V3 Pro 025A, Huntsman V2 Analog 0266, V3 Pro family | `02:0D` / `02:8D` with layer 1: UN L275, L323 (real 02B3); ER `docs/en/devices/huntsman-v2-analog/protocol.md` L62-L89 (real 0266); ER V3 file L101; RT 3.7 | now on these; Try it on our other keyboards | M | RAZ `buttons/keyboards.rs` L1 (normal layer only), its lists; page of keys gets a second tab | yes |
| 3 | Razer | Keep press depth, rapid trigger and key changes in the keyboard | Huntsman V3 Pro family: 02A6 A7 B0 CF D0 D8 E5 E6 (some; players ask for it) | ER `docs/en/devices/huntsman-v3-analog/protocol.md` L66-L104: profiles 1-6 are written to memory; `02:12`/`02:0D`/`02:1E` for keys | now. Checked by ER on the Mini only, and there only profile 0 | M | RAZ `hall.rs` L11, L127; `buttons/keyboards.rs` L147 (`v3`, only read) | yes (`99 9A 92 9E`) |
| 4 | Razer | Continuous rapid trigger, on/off | the same family | `02:20` / `02:A0`: ER same file L76; RT 3.14 | now | S | RAZ `hall.rs`, `lists.rs`; new field in `dc-core/src/input.rs` L202 | yes |
| 5 | Logitech | How strong the haptic motor is, and off | MX Master 4 (some, growing) | 19B0 functions 1 and 2: SO L4369-L4408; OL `haptic_feedback.rs` L181-L210 (names Options+ 2.8, seen on a real MX Master 4) | now | S | LOG `wire.rs`, `office.rs`; new field | yes |
| 6 | Logitech | Switch off Caps Lock, Num Lock, Scroll Lock, Insert, Windows key | MX Keys, S, Mini, Business; MX Mechanical, Mini; POP Keys; K780, K850, K600, Craft (many) | LP `x4521_disable_key_v0`; dumps in SO `docs/devices/` (MX Keys S, POP Keys) | now. Lost when the keyboard is off (OM, K400 Plus): say so or send again on connect | S | LOG `wire.rs`, `office.rs`; new field | yes |
| 7 | Logitech | Backlight: how long it stays on (hands near, hands away, on the cable) | MX Keys S and others with 1982 version 3 (some) | LP `x1982_backlight_v3` function 1, bytes 4-9, 5 s to 2 h; SO L399-L436 | now | S | LOG `office.rs` L99, L142 (the times are already read and sent back as they were); `wire.rs` L1181 | yes |
| 8 | Logitech | Which computer system the keys are for (Windows, macOS, Linux, iOS, Android ...) | the keyboards of row 6 with 4531 (many) | LP `x4531_multiplatform_v1` functions 0-3; SO L1225 | now | S | LOG `wire.rs`, `office.rs` | yes |
| 9 | Logitech | Click depth, rapid trigger and click haptics of the two main buttons | PRO X2 Superstrike (few) | 1B0C: SO L4214-L4366, dump `PRO X 2 Superstrike 40BD.txt`. Logitech's guide confirms 10 depths and 5 trigger steps, not the bytes | Try it (one source) | S-M | LOG `wire.rs`; reuse the fields of `RAZ hall.rs` | yes |
| 10 | Razer | Wheel with three modes: steps, free, fine steps | Naga V3 Pro 00E7/E8 (few); Basilisk V4 Pro 00E2/E3 (some) | `02:30`/`02:B0`: UN L128 (written and put back on a real 00E8); RT 3.13 lists all four ids and also sends `15:0B` first | Naga: now. Basilisk: Try it (RT only) | S | RAZ `has.rs` L116, L232; `settings.rs`; `Wheel` needs a third value | yes |
| 11 | Razer | Game mode on/off (Windows key locked) | 45 keyboards of ours that OR and RT both list (many: Huntsman, Huntsman Mini, BlackWidow V3/V4, DeathStalker V2) | `03:00`/`03:80`, LED 8: OR `razerkbd_driver.c` L952-L1150; RT 3.11 (real on BlackWidow V3 Pro) | now for BlackWidow V3 Pro; Try it elsewhere: OR calls it only a lamp, storage byte differs by model | S-M | RAZ `lists.rs`, `has.rs`, `keyboards.rs`; new field | yes |
| 12 | Razer | Sensor rotation (-44 to 44 degrees) and dynamic sensitivity (off, classic, natural, jump) | Viper V3 Pro 00C0/C1, Viper V4 Pro 00E5/E6 (some) | `0B:14`, `0B:10`, `0B:11`: FN L253-L254; RT 3.5. Not on the never-sent list | now on these four ids. Not on others: FN saw refusals on ids that RT lists (00AA) | S-M | RAZ `has.rs` L186-L194, `lists.rs`; new fields | yes |
| 13 | Razer | Lift-off distance 1, 2, 3 mm | the same four; then the 45 ids RT lists | `0B:03` + `0B:0B`: FN L261, RT 3.5, QD `docs/cmd_sensor-en.md` table | Try it: all agree on `0B:0B`; for one distance FN and QD send 0 in `0B:03`, RT sends 1 | S | RAZ `lists.rs`, `has.rs`; field `LiftOff` exists | yes |
| 14 | Razer | Buttons: next/previous profile, sleep/power/wake key, more values for "DPI while held" | profile: mice with several profiles and keyboards; system keys: keyboards; held DPI: mice | RT 3.6 table; FN L283-L284; QD `docs/cmd_button-en.md` L221-L241; ER V2 file L93-L110; UN `Button` table L304 | now | S | RAZ `buttons/blocks.rs` L25-L60, L117-L190; `dc-core/src/input_keys.rs` L216 | yes |
| 15 | Razer | Choose the stored profile of a keyboard | BlackWidow V3 Pro 025A, Huntsman V2 Analog 0266; then the V3 Pro family | `05:81/84/04`: RT 3.8 (real 025A); ER V2 file L51-L60 (real 0266). ER V3 file has only the read `05:84` (L46) | now on 025A and 0266; V3 Pro family and others Try it | S | RAZ `settings.rs`, `has.rs` (`choose`, today three mice families, L91-L100) | yes |
| 16 | Razer | Press depth of the first analog keyboards (1.6 to 3.5 mm) | Huntsman V2 Analog 0266 (some), Mini Analog 0282 | `02:12`/`02:92`, one byte: ER V2 file L70-L91 (real 0266). Tartarus Pro 0244: RT only, Try it | now | M (needs its own shape beside `hall.rs`) | RAZ `hall.rs`, `lists.rs`, `has.rs` L332 | yes |
| 17 | Razer | Lights: ripple; starlight in random colours; wave direction and speed; breathing in random and two colours | about 70 keyboards; mice only where the wave is allowed today | ripple and all bytes: ER V2 file L153-L172 (real 0266), RT 3.9. Starlight random: OR `razerchromacommon.c` L561, OG `RazerController.cpp` L308, ER: the same bytes | starlight random, wave speed, breathing in two colours: now. Breathing random: Try it (byte 3 is 0 in ER, 3 in RT). Ripple: now on 0266, Try it elsewhere. Starlight with colours: Try it (byte 3 is 0 in OR and ER, 1 or 2 in OG and RT) | M | `dc-core/src/input.rs` L146-L163 (new effects, direction, speed, second colour); RAZ `lighting.rs`, `has.rs` L69-L73; every client | yes (`0F:82`) |
| 18 | Razer | Lamp of the dongle: battery, connection, polling, DPI | Viper 8K dongles 009F, 00B3, 00C1 (`07:10`); Mouse Dock Pro 00BF (`07:15`) | OR `razerchromacommon.c` L1642-L1730; RT 3.12; FN L275 (00C1) | now for `07:10` on 00C1; others Try it | S | RAZ `lists.rs`, `has.rs`. Today nothing is sent to a dongle itself | yes |
| 19 | Razer | Sleep time of keyboards; dim the light on battery | BlackWidow V3 Pro 025A/025C (some); RT lists 27 wireless keyboards | `07:03`, `07:08`, `07:0B`: RT 3.2 (real 025A) | sleep: now on 025A (`07:03` we already send). Dimming: Try it (RT only) | S | RAZ `has.rs` L303 | yes |
| 20 | Logitech | Game mode: which keys it blocks | G915 X TKL, PRO X TKL, G515 (some) | 4523 + 1B10: OM "Game Mode" (real G915 X TKL); PH `docs/protocols/logitech-keyboard-lighting.md` L366 (what G HUB sent) | Try it: the keyboard does not give the old list back | M | LOG `wire.rs`, a new part | **no** |
| 21 | Logitech | Rapid trigger and key priority on/off | PRO X TKL RAPID C35B, G515 RAPID C363 (some) | 1B08 functions 1, 2, 4, 5: OM L13-L16 names G HUB 2026.10 `lghub.app` agent; never tried on a keyboard. Depth per key: not solved there | now by rule for the two switches; I advise Try it | M | LOG `models.rs`, `wire.rs`, fields of `hall.rs` | yes |
| 22 | Razer | Two key presses tuned for typing or games | Huntsman V2 026B/026C (some) | OR `razerchromacommon.c` L925-L1000, `razerkbd_driver.c` L1162 | Try it (one source) | S | RAZ `lists.rs`, `has.rs` | yes |
| 23 | Logitech | The crown: steps or smooth | Craft (few) | LP `x4600_crown_v0` function 2; SO L655-L668 | now (never the "divert" value) | S | LOG `wire.rs`, `office.rs` | yes |
| 24 | Razer | Dial and small screen: what the dial does, screen brightness | BlackWidow V4 Pro 75% 02B3 (few) | `17:00`, `17:03`: UN L335-L395 (Synapse logs, names in clear) | screen brightness: now. Dial: Try it (UN does not know whether it works without Synapse) | S-M | RAZ `lists.rs`, new fields | yes |
| 25 | both | More media and system keys: screen brightness, browser, mail, calculator | all devices whose keys can be changed today (many) | the codes are the USB list; any code passes as a plain 16-bit number: ER V2 file L106, RT 3.6 fn 10 | now | S | `dc-core/src/input_keys.rs` L117 (7 keys today) and `from_usage` | yes |
| 26 | both | On-screen note for Caps Lock and Fn lock; lights off when the screen is off | all | app only, no command to a device beyond brightness (OL `docs/DECISIONS.md` L588 describes Options+ 2.8) | now | S-M | `dc-desktop`, `dc-app` | - |
| 27 | both | Actions that also click, move or scroll the mouse; save and share settings as a file | all | app only | now | M | `dc-desktop/src/typing.rs`, `dc-api/src/actions`, scenes `file.rs` | - |
| 28 | Razer | New models | DeathAdder V4 Pro Carbon 00EF/00F0, Huntsman V3 Pro Mini 8K 02D1, V3 HE 02E4, Reclusa Mini 02F4/02F5, V4 75% Xbox 02F0, Pro Type Ultra 0277/027B, Joro dongle 02DA | RT catalog (`crates/rzproto/src/catalog/gen/`), generated, one source | Try it, reading first | S each | RAZ `models`, `has.rs` | yes |
| 29 | Logitech | Gestures, buttons per program, Actions Ring, thumb wheel actions, natural remap of MX mice | all MX, Lift, M-series mice (very many): **the biggest gap of all** | LP `x1b04_specialkeysmsebuttons_v4`, `v6`: official. Design is ready: `docs/research/input/logitech-buttons-live.md` | closed until the owner opens 1B04 (never.rs L34); then now | L | LOG new part, `dc-desktop`, a small helper process, a sentence in `docs/devices.md` | yes |
| 30 | Logitech | Effects and colour for each key of newer G lights | G915, G815, G515, PRO X TKL, G502 X Plus live (many) | LP `x8071_rgbeffects_v4`, `x8081_perkeylighting_v0`; PH and OM on real keyboards | closed: 8071 (never.rs L36). Not at all today | L | LOG `glow.rs` | **no** for 8081; live effect no |

**Count of the 30 rows:** now 14 (1, 3-8, 12, 14, 16, 23, 25-27); now on some models and Try it on others 8 (2, 10, 11, 15, 17-19, 24); now by the rule but I advise Try it 1 (21);
Try it 5 (9, 13, 20, 22, 28); closed 2 (29, 30).

**A first group for the executors** (little risk, all "now", mostly S): 1, 4, 5, 6, 7, 8, 14, 25. Next: 2, 3, 12, 15, 16, 17.

Notes that save time:
- Row 1: the audit left other interface 1 devices closed because typed keys can come over the same interface. For *mice* that is only what their own
  buttons send, as on the G502 Hero and G502 X that we already accept (`models.rs` L37-L47). Keyboards on interface 1 (G213, G512, G815, G Pro) do carry
  typing (PH `crates/perihub-core/src/hidpp/direct.rs` L1003-L1016): leave them closed.
  More mice with one source for the interface, so Try it: G203 Prodigy C084, G Pro C085, G Pro Hero C08C, G403 C083, G403 Hero C08F (OG L1542-L1549, L1755);
  G502 C07D, G402 C07E, MX518 C08E, M500S C093 (SO L412-L425).
- Row 3: write profile 1 only when it is the profile in use; switching to driver mode is not needed (it is on the never-sent list). Keep a copy of the old values first, as for buttons.
- Row 4 and 3: key pairs stay one pair here. RT has `02:27` with up to four pairs, but ER found no such command in the V3 Pro firmware.
- Row 12: some games may see rotation as normal; it is a setting of Synapse and is stored in the mouse.
- Row 14: double click (`0B`) and turbo (`0D`, `0E`) have the same good sources but `docs/popular-mice.md` left them out on purpose: "some games treat it as cheating". See C.

## B. What the makers' apps can do, and what we have

The makers' pages could not be opened here (www.logitech.com, www.logitechg.com, insider.razer.com and others do not resolve). "W" = seen in the text of a web search
for that page; "S" = named by a published source above; "memory" = only from memory.

### Logitech G HUB

| Feature | Maker's page | Us | Proof or gap |
|---|---|---|---|
| DPI, up to 5 steps, DPI shift, first step | W support.logi.com 360023258354 (old guide) | have (profile formats 1-5, 7, 10; live 2201/2202) | LOG `stored.rs`, `dialog.rs` L406-L496 |
| Different DPI left-right and up-down | W pcgameshardware on G502 X 44K | part: shown when equal | LOG `dialog.rs` |
| Report rate | W same guide | have | LOG `wire.rs` L49-L50 |
| Lift-off distance | W logitechg.com superstrike guide | part: format 7 only | LOG `sector.rs` L245-L271 |
| Surface tuning, BHOP mode | S `docs/popular-mice.md` L214 on | missing, no source for the bytes | - |
| Click depth, rapid trigger, haptics (Superstrike) | W superstrike guide | missing | row 9 |
| Buttons, G-Shift, macros in the mouse | W on-board memory page 6505257646743 | have, on mice with profiles | LOG `buttons.rs`, `macros.rs` |
| Buttons of mice whose profiles are off, or of keyboards (G keys) | S | missing | 1B04 and 8010 not used |
| Several profiles in the device | W 6505257646743 | part: choose one; none is made, switched on or named | LOG `never.rs` L11-L12 |
| Profile per game or program | memory | part: scenes and games change what is not stored | `dc-api/src/scenes/game.rs`, `switch.rs` |
| Lights: off, one colour, breathing, all colours | S | part: 8070 zones, stored lights of three mice | LOG `glow.rs` |
| Lights: wave, ripple, each key, screen, sound, animations | memory | missing | row 30 |
| Brightness of keyboards | S | have | LOG `wire.rs` L48 |
| Game mode keys | S (PH: G HUB's own traffic) | missing | row 20 |
| Rapid trigger, key priority, depth per key | W logitechg.com guides | missing | row 21 |
| Cabled G203, G502 Proteus and others | - | missing | row 1 |
| Cabled G502 X Lightspeed C098, G502 X Plus C095, PRO X 2 C09B | - | part: through the receiver only | no source for the interface, see D |
| Lua scripts, OBS and Discord actions | memory | missing; left out on purpose | `docs/vendor-parity.md` |
| Battery and warning | S | have | `dc-api/src/alerts.rs` |

### Logitech Options+

| Feature | Maker's page | Us | Proof or gap |
|---|---|---|---|
| Buttons, gestures, per-app profiles | W logitech.com Options+ page | missing for mice; have for keys that a keyboard can keep (1C00) | LOG `extras.rs` L5-L13; row 29 |
| Actions Ring | W same | missing | row 29; needs a window at the pointer |
| Smart Actions | W same | part: actions with programs, text, keys, scenes, on keys that can be changed | `docs/actions.md` |
| Flow (one mouse, several computers) | W same | missing; needs a network service | not proposed |
| Pointer speed, DPI | S | have | LOG `office.rs` L40, `dialog.rs` |
| Wheel: steps/free, SmartShift, force, direction; thumb wheel direction | S | have | LOG `office.rs` |
| Thumb wheel or wheel does another thing | memory | missing | needs "divert" |
| Haptic feedback MX Master 4 | W Options+ page | missing | row 5 |
| Force of the MX Master 4 haptic panel (19C0) | S SO L4180 | missing | one reading (OL copies SO): Try it, small |
| Backlight on/off, automatic, level | W support 14191787673879 | have on MX Keys S and Mini, on/off elsewhere | LOG `office.rs` L34 |
| Backlight time | W the same page: "duration and brightness" | missing | row 7 |
| Fn keys first | W Getting Started MX Keys S | have | LOG `wire.rs` L45-L47 |
| Disable keys, OS layout | S (SO, OL) | missing | rows 6, 8 |
| Easy-Switch | W | have: go to another computer | LOG `extras.rs` (1814) |
| Lock-key note on screen | S OL DECISIONS L588 | missing | row 26 |
| Presenter effects, lights, webcams, touchpads | W Options+ page | missing; other kinds of device | not part of this task |
| Unifying mice and keyboards | - | part: no settings on Linux | LOG `mod.rs` L59 |

### Razer Synapse 4

| Feature | Maker's page | Us | Proof or gap |
|---|---|---|---|
| DPI X/Y, steps, polling rate, sleep | S FN map L230-L330 | have on most mice | RAZ `has.rs` |
| Lift-off, smart tracking, asymmetric | W mysupport.razer.com 506 | missing | rows 13; C |
| Mouse mat calibration | W 1605 | missing | never sent (0B08, 0B09, 0B0C, 0B0D) |
| Rotation, dynamic sensitivity | S FN | missing | row 12 |
| Sensitivity matcher | W razer.com Synapse 4 launch | missing | app only, small sum; few need it |
| Low power threshold | S FN L273 | missing | never sent 0701; C |
| Buttons, media, DPI, tilt | S | have on most mice and 15 keyboards | RAZ `buttons/` |
| Double click, turbo, profile, power keys | S FN L283 | missing | row 14; C |
| Hypershift | W Synapse 4 launch page | part: mice yes, keyboards no | row 2 |
| Macros in the device, and in the app | W the same | have (tried by us: no) | RAZ `buttons/macros.rs`, `docs/actions.md` |
| Wheel: tactile/free, acceleration, smart reel | S | have on Basilisk V3 kind; not on the newest wheels | row 10 |
| Several profiles in the device | W launch and release notes | part: choice on three Basilisk families, Try it on Naga V2 Pro | rows 15; `trial.rs` |
| Actuation, rapid trigger, Snap Tap | W razer.com Snap Tap news | part: V3 Pro family, until unplugged | rows 3, 4 |
| Snap Tap on other keyboards | W: "needs Synapse to be active" | missing | not in the keyboard; some games forbid it |
| Dead zone, several pairs, dual key priority | S RT 3.14 | missing | RT only, bytes from data: Try it later |
| Gaming mode | W insider.razer.com notes June 2026 | missing | row 11 |
| Dongle lamps, dimming on battery, dial, screen | S | missing | rows 18, 19, 24 |
| Profile per game | W blog "5 ways" | part: scenes | as for G HUB |
| Launch a program, text | memory | have, while the app runs | `docs/actions.md` |

### Razer Chroma

| Feature | Maker's page | Us | Proof or gap |
|---|---|---|---|
| Off, static, breathing, spectrum | S | have | RAZ `has.rs` L73 |
| Wave, reactive | S | part: keyboards; mice closed, two commands in the sources | `docs/vendor-parity.md` L648 |
| Starlight, ripple, wheel, direction, speed, two colours | S RT 3.9 | missing | row 17; wheel effect is for four keyboards in OR (0287, 028D, 0293, 02A5) and 32 in RT |
| Colour for each key, Chroma Studio | memory | missing | OR 97 keyboards; not stored, needs the app to run and cannot be read back |
| One light for all devices | memory | have (one colour) | scenes |
| Games, sound, screen | memory | missing | L, app must run all the time |

## C. Closed on purpose, and questions only the owner can answer

On a never-sent list:
1. **1B04, buttons of Logitech office mice** (LOG `never.rs` L34, "another part of the app"). Opening it brings row 29. A smaller step first: only
   *remap to another button of the same mouse*, no program needed; the change is lost when the mouse is switched off (LP v4, L443). **May this small step be built, or the whole design?**
2. **8071, newer lights** (`never.rs` L36). Owner's reasons of 2026-12-26 still hold: the device never dims while a program has the lights. No change advised.
3. **0701, low battery threshold** (RAZ `lists.rs` L659, "sources disagree"). New: FN (real Viper V3 Pro) and RT (real Viper V4 Pro and BlackWidow V3 Pro)
   agree on 0-255 for 0-100 %; OR limits it to 0C-3F. UN read 4C (30 %) on a V3 Pro where nobody had set it, which fits the same scale. **May it be opened for those models?**
4. **0B05, separate lift and landing distance** (`lists.rs` L664). FN and RT agree; a read must never be written back as it came (RT 3.5). QD: with mode 3 or 5 it holds a calibration. Bring: 2-26 steps instead of 3. Better leave it.
5. **0502, 0503, 0508, 050B, profiles of Razer**: new, delete, name, reset. Leave closed; a half-written name once damaged a profile.
6. **0004, driver mode**: Synapse's live functions. Leave closed.
7. Firmware (00C0-00C3, 00D0), resets (1802, Razer 000B), pairing (8002, 80B2, 82C0, 82C1, Razer 0041, 0042, 0046), hidden features (1E00), calibration (0B08, 0B09, 0B0C, 0B0D, 0F05), charge limit (0712): one line each, not proposed.

Other questions:
8. **Double click and turbo on Razer buttons**: sources are good, left out because of cheating rules. Build them with a note, or not?
9. **1C00 on mice** (some keep changes): the audit keeps it shut because the left click is on the same list. We could allow all but left and right.
10. **RT as a source**: its list of models is generated from Razer's own app, but it does not say from which place. I counted it as an ordinary source. If it counts as official, rows 10 (Basilisk V4 Pro), 11, 13, 19 and 28 become "now" for far more models.
    I advise against it: FN's owners saw refusals (rotation on 00AA) where RT says yes.
11. **First profile for a Logitech mouse without any**: closed on 2026-12-24 for a good reason (a cut write). Still no new source.

Not proposed by the brief's rules: renaming (0007, 050x), left and right click, Fn itself, Flow, cloud and shop features.

## D. What could not be verified

- **Makers' help pages**: only the text of web searches. No complete official feature list was read, so section B can miss new or small features.
- **Nothing was tried on a device.** "Real" always means: the source says so.
- **Cabled C095, C098, C09B**: PH saved to C098 (issue 15) and C095 (issue 490) by cable, so they work; the interface is in reports I did not open. One look at a USB report of any owner settles it.
- **Interface of C081, C082, C086, C087**: OG says 1 (L1756-L1760), SO and our code say 2. If an owner says "not found by cable", look here first.
- **Rows 6 and 8, wire bytes**: read from the papers and SO; whether each keyboard in the row takes them comes from dumps in SO, not from the maker. The device itself says what it has.
- **Row 11**: whether the lamp alone also locks the Windows key was seen only on the BlackWidow V3 Pro.
- **Row 3**: ER says what the firmware does with profiles 1-6; nobody wrote them on a real V3 Pro as far as ER tells.
- **MX Master 4 haptics**: the numbers were compared in two projects; OL says it checked itself against SO and a real mouse, so they are not fully separate. OL also names Options+ 2.8.
- `docs/vendor-parity.md` and `docs/popular-mice.md` are out of date: G-Shift, DPI/profile/tilt as an action and scenes per game exist now; "all of class 0B is never sent" is not so (0B03, 0B0B, 0B10, 0B11, 0B13, 0B14 are not on the list).

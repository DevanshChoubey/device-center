# 3. Keyboards (RongYuan, Keychron, Wooting, VIA, MCHOSE), ATK and MCHOSE mice

Work list for building sessions, by a research session on 2026-12-28. Not checked line by line: read each source again before building on it.
Read on 2026-12-28 in `/home/user/wt/ocreview` (release 0.1.31). "Ours" paths are below `crates/dc-protocol/src/input/`. Nothing was run on a real device.
Makers' websites are blocked here. Feature lists come from published readings of the makers' web apps, from firmware source, and from search results.

**Sources.** All are cloned in `/tmp/claude-0/s/154017361103/scratchpad/srck/`. Take facts only; no code.

| Short | Repository, commit, licence | What it is |
|---|---|---|
| KC | Keychron/qmk_firmware 57e682ca, GPL-2 or later, `keyboards/keychron/common/` | **official** firmware source |
| OM | OpenMouse-Project/keyboard-protocol 518e27c7, AGPL-3 | names app and place for Keychron (`main.d60cabdb24f8f1c7.js`), MCHOSE (`main.7d734adfcc65efb81c4d.js`), Wooting (Wootility 5.4.2): **reading of the maker's app** |
| OMM | OpenMouse-Project/mouse-protocol ef29e64d, AGPL-3 | the same for MCHOSE mice (newer than the da38edb5 that we cite) |
| WO | eng1n88r/wooting 7d4c6ad0, MIT | recordings of Wootility 5.4 on a real 60HE+ |
| SF | dniminenn/sharkfin 717b5fc3, GPL-3 | RongYuan: reads several firmwares, tests on real boards |
| MA | echtzeit-solutions/monsgeek-akko-linux b9bce32b, no licence | RongYuan: firmware 4.07 of board 2949, own reading |
| PB | PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux e805f865, GPL-3 | RongYuan: firmware V501 and the maker's web app |
| HB, OF | GKihlstadius/hallboard e44694eb, MIT; inarisound/OpenFun60 3f2e28f1, MIT | RongYuan, real TK75 V5 and FUN60 Ultra |
| AT | cobanov/atkctl 1755d851 | ATK mice; names ATK Hub 3.2.29 `filter-BRWy5Cag.js` |
| VX | Konzumik/vxe-ctl a3aeeb6d | ATK mice; names ATK V HUB 3.2.35 `filter-*.js`, class CompxMouse |
| AC | NasirA1991/atk-control a976598a | ATK mice; reads ATK HUB 3.2.37, tests on a real MAD R+ and others |
| NP | fldc/nuphyctl 2abb7634, MIT | NuPhy; names `main.ba072d08.js`, tested on a real Air75 V3 |

Verdicts: **now** = allowed by the source rule. **Try it** = only with the 30 second question. **no** = source not good enough yet. **owner** = the command is on a never-sent list, so nobody builds it before the owner says yes.
All sizes of "people" are my estimate; I found no sales numbers.

## A. Work list, best first
### A1. Can be built now (nothing here is on a never-sent list)
#### 1. Keychron and Lemokey magnetic: all kinds of key pairs.
Today only "last key wins".
- Models: the boards in `via/keychron.txt` (175) that answer version 4. People: many.
- Source: KC `analog_matrix/action_socd.h` L17-26: 1 deeper key, 2 deeper key alone, 3 last key, 4 first key, 5 second key, 6 neither. Set by `profile.c` `profile_set_socd` (from about L279). Official. Verdict **now**. Effort S. Reads back: yes, `A9 12`. Code: `KeyJob` in `dc-core/src/input_keys.rs` L373 (LastWins gets a "who wins"), `via/he/change.rs` (job), `via/he/profile.rs`, `dc-app/src/screens/input/jobs.rs`. The same new type is used by 9 and O1.
#### 2. VIA, Vial and Keychron: more things a key can do.
Layer keys (hold, toggle, switch), tap-hold with a modifier or a layer, mouse buttons and wheel, calculator, mail, browser, screen brightness.
- Models: all 2,000 or so listed VIA boards. People: many; this is the most used function of VIA after normal keys. Ours: only shown. `via/keycode.rs` `encode` (L71) gives nothing for mouse, and `KeyChange` (`input_keys.rs` L282) has no layer or tap-hold; media are 7 keys (L117).
- Source: OM `docs/keychron-support.md` "Key remapping" and `src/keychron/` tables (Launcher's own); QMK `quantum/keycodes.h` (official; quoted in our docs, not opened again by me). Numbers differ before version 11, 11, and 12: use one table for each version. Verdict **now** for versions 11 to 13; leave 9 and 10 out at first. Effort M. Reads back: yes, `04`. Care: never let the last way back to layer 0 disappear; keep `can_write` (L95).
#### 3. RongYuan magnetic: release point and dead zones.
- Models: about 118 with press depth (`rongyuan/magnetic.rs`). People: many (MonsGeek, Akko, Attack Shark, AJAZZ, Epomaker). Ours: tables 0, 2, 3, 5, 7, 9 are written; 1 (release), 6 (bottom) and FB (top) are not.
- Source: MA `docs/PROTOCOL.md` L652 and L791-794, and SF `docs/PROTOCOL.md` "gen2" L673-715: two separate firmware readings. HB `hallboard/magnet.py` L62-85 has the limits. A real R82 HE was set from 0.910 to 0.915 mm and Attack Shark's own program showed 0.915 as "Release" (OM `docs/attackshark-support.md` L75-76). Bytes: `65`, table 1, two bytes, same unit as press depth, **counted from the top**. 0.1 to 3.3 mm, at most travel minus bottom dead zone; default 2.8. Bottom 0 to 1.0 mm, default 0.3 (above 340 the firmware makes 30). Top: one byte, only firmware 4.00 and later; SF found it only in the image of 3708. Verdict **now** for release and bottom; top dead zone **Try it**. Effort S to M. Reads back: yes, `E5`. Code: `KeyDepth` (`input_keys.rs` L358), `rongyuan/magnetic.rs`, `screens/input/depth.rs`. Release is only used without rapid trigger; hide it otherwise.
#### 4. ATK, VXE, VGN mice: Motion Sync and ripple control.
- Models: all that have settings today, both protocols. People: many. Ours: missing in `atk/settings/view.rs` L49-59. The rows exist already (`InputField::MotionSync`, `RippleControl`, `input.rs` L233-235; MCHOSE uses them), so `docs/vendor-parity.md` "no row in the app" is out of date.
- Source: first protocol, memory 171 and 177, value plus check byte: VX `ref/PROTOCOL.md` table EEPROM row 169; AT `docs/PROTOCOL.md` "Compx A9 Ultra". Second protocol, commands `0D` and `0C`, read in `09` at 6 and 8: AT `docs/PROTOCOL.md` command table. Readings of the maker's app. AC changed both on real mice and read them back. Verdict **now**. Effort S. Reads back: yes. Code: `atk/settings/view.rs`, `atk/talk.rs`, `SENT` in `atk/mod.rs`.
#### 5. MCHOSE mice: performance mode and turning the sensor (-30 to +30 degrees).
- Models: A7, A7 V2, L7, K7 (variant hub) and V3. People: some to many.
- Source: OMM `docs/mchose-protocol.md` "Performance mode" and "Angle tuning" (L437-475): `11 42`, field 7 = 1 performance, 2 eSports, 3 ultra; field 8 = 1 with field 9 = degrees. Reads back in the block at byte 17, bits 6-7, and byte 49. Tried and restored on a real A7 V2 Ultra+; seen in M HUB's own frames on an L7 Pro+. V3: byte 5 bits 0-1 and byte 6 (L650-690), from M HUB, never tried. Verdict **now**; V3 labelled "not tried". Effort S to M. Wait 2 seconds before the reading back. Code: `mchose/settings/hub.rs` L134-155, `v3.rs`, and the guard, which refuses both on purpose today (`mchose/tests/guard.rs` L57-59). `PerformanceMode` is only on/off (`input.rs` L319): a choice of three is needed. New field for the angle. "Game mode" `1102` is something else and stays closed.
#### 6. Keychron: polling rate, debounce, N-key rollover, sleep, Snap Click.
For Keychron boards that are **not** magnetic too.
- Models: Q, K, V, C Pro, Max, HE and 8K boards; the keyboard itself says what it has (`A2`, `A7 01`). `via/boards.txt` lists 129 Keychron ids. People: many.
- Source, official, KC: list `keychron_raw_hid.c` L171-232; rate `usb_report_rate.c` (0 = 8000 Hz to 6 = 125); debounce `debounce/keychron_debounce.c` L185-215; N-key `nkro.c`; sleep `wireless/wireless.c` L664-722 (light off at least 5 s, idle at least 60 s); Snap Click `snap_click/snap_click.c` L131-185 (last-key-wins pairs on ordinary switches). Verdict **now**. Effort M. Reads back: yes, each has its own question. Code: new file beside `via/he.rs`; commands into `SENT`. Do **not** send `A7 11` (factory reset). `dc-core` already has PollingRate, Debounce, SleepAfter. Check: in the answer to the rate question byte 2 is "ok", byte 3 the rate, byte 4 what is possible (`usb_report_rate.c` L69-110); the change has the rate in byte 2.
#### 7. DKS: one key does up to four things by depth.
One screen, three families. Do Keychron first.
- **Keychron, now.** KC `analog_matrix/profile.c` L221-256: `A9 15`, profile, mode 1, row, column, slot, four depths, four key codes, eight action bytes. Actions 1 let go, 2 press, 6 tap, 7 press again. Depths go out in the order 0, 3, 1, 2 (OM `src/keychron/index.ts` L313-332). Reads back `A9 12`.
- **RongYuan: now on 2949 and 2268, Try it elsewhere.** The open point is solved: the second point is **table 0, the press depth**; table 4 is the first. Two separate firmware readings agree: MA `docs/PROTOCOL.md` L745-800 (2949, Ghidra; the maker's page "only edits dynamicTravel plus the shared full depth") and SF `docs/PROTOCOL.md` L735-756 (2268; second point counts at 3.2 mm at the latest). HB's "3.2 mm" is only a picture. Bytes: mode 2 in table 7; first point 0.5 to 2.5 mm; table 8 four bytes, one for each action, 2 bits for each of 4 events (0 nothing, 1 tap, 2 until the next, 3 further); read back in table 0A. The four keys are in layers 0 to 3 of `0A`/`8A`; today only 0 and 1 are allowed. Trap: OF says that a question for one key always gives 0.50 as first point; read the whole table.
- **Wooting, now.** OM `docs/wooting-support.md` L358-390 and WO `docs/protocol.md` L101. Output `18` (already sent by us) and `35`; four keys and four action bytes; reads back `34`.
- MCHOSE: see O1. People: some. Effort L together (the editor is the work), then S to M for each family. Code: new `KeyJob` kind, `jobs.rs`, `via/he/`, `rongyuan/keymap/jobs.rs`, `wooting/change.rs`.
#### 8. RongYuan: more things a key can do.
Combinations of 2 or 3 keys, mouse buttons, every media and system key (today `KeyOffer` gives single strokes and 7 media keys).
- Models: about 156 with changeable keys. People: many.
- Source: PB `ui/PROTOCOLLO.md` L131-150 (from the tables of the maker's web app) and SF `docs/PROTOCOL.md` "Slot values" L231-242: `[0, k1, k2, k3]`, `[1, 0, F0 to F4, v]`, `[3, 0, usage low, usage high]`. Verdict **now**. Effort S for combinations and media, S for mouse. Reads back: yes, `8A`. Code: `rongyuan/keymap.rs`, `MediaKey` (shared with 2).
#### 9. Wooting: tap-hold, toggle, all pair kinds, Rappy Snappy.
- Models: boards with firmware 2.10 or later (60HE+, 60HE v2, 80HE, Two HE ARM and so on). People: many. Ours: only pair kind 4 (`wooting/values.rs` L29).
- Source: OM `docs/wooting-support.md` L358-376 and WO `docs/protocol.md` L101, `docs/captures/README.md` L88-131 (an owner's tap-hold keys and each kind recorded). Pair 0 both, 1 neither, 2 first, 3 second, 4 last. Verdict **now** for pairs, toggle and Rappy Snappy. Tap-hold **Try it**: the unit of its hold time is not published. Effort M. Reads back: yes, `34`. Text: some games forbid these (Counter-Strike does, says Wooting's own guide). Rapid trigger is allowed there.
#### 10. Wooting: light timers, debounce, Num Lock light.
Output `17`: WO `docs/protocol.md` L100 and `docs/captures/README.md` L66, L144-145; OM "Global settings".
- Verdict **now**. Effort S. Reads back: yes, `33`. Keep every unknown field. Do not confuse with command `17` (profile), which is on the never-sent list. People: many. Code: new `wooting/settings.rs`; Wooting has no settings page yet.
#### 11. Wooting: lights.
Brightness, effects, colours, colour for each key.
- Source: OM `docs/wooting-support.md` L290-357; WO `docs/protocol.md` L93 and L99. Output `16`, `0E`, `0F`, then `08`. Verdict **now** for brightness, fixed colour and wave (recorded); other 13 effects **Try it**. Effort M to L. Reads back: yes, core and colours. **Trap (WO L111-114):** `08` without the rows sent first copies the active profile's colours over the slot.
#### 12. ATK mice: sensor mode, rotation, long range, profile switch.
- Source: VX table, bytes 181-186 (0 basic, 1 eSports, 2 MAX) and 189 (-30 to 30, then on); profile `0E`/`0F`, long range `16`/`17`. AC `docs/PROTOCOL.md` L106-135: long range tried on a real MAD R+. Second protocol: sensor mode `1F`, profile `0A` (AC, "Reference cross-check"); no rotation there. Verdict **now** for the first protocol; second protocol **Try it** (AC quotes another project). Mode 3 "MAX 13K": show only. Rotation only where the memory is filled in, not `FF`. Effort M. Reads back: yes.
- **Also fix:** AC found that a change on first-protocol mice is only stored for good when the profile is switched away and back (`docs/PROTOCOL.md` L91-106, power-cycle tests on two mice). We know this only for the A9 Ultimate (`docs/input-id-audit.md` L1724). With `0F` our DPI and rate changes would survive switching off on others too. Worth a look first.
#### 13. MCHOSE magnetic: dead zones, "RT without rapid trigger" mode, and 0.005 mm steps.
They are in the table that we write already (`A1`).
- Source: OM `docs/mchose-support.md` "Key-travel record": press dead zone byte 5 bits 1-7, release byte 7 bits 1-7, 0 to 0.50 mm; mode 1 and 2; precision 1 = 0.005. Verdict **now**. Precision 2 (0.001 mm) stays closed: keys stopped on an Ace 68 II (`mchose_he/values.rs` L56). Effort S. Reads back: yes, `A0`. People: some, 5 ids today.
#### 14. Keychron magnetic, protocol version 5.
`via/he/profile.rs` accepts only version 4.
- No published Keychron branch has it: I looked at 2025q3, hall_effect_playground, wls_2025q1 and wireless_playground; the newest number is 4.
- Source: OM `src/keychron/index.ts` L253-262, L492-612, and `docs/keychron-support.md` "Evidence": a reading of Launcher that names file and class. Unit code 2 = 0.01 mm, 3 = 0.001, else 0.1; key slot 7 bytes; DKS slot 21 bytes; 20 DKS places, then pairs of 3 bytes. **New against our audit: the place of the pairs is now known.** Verdict **now** by the rule, but nobody ever ran it on a board: say "not tried", and refuse unless the size the keyboard gives equals the size worked out. Effort M. Reads back: yes. People: some, growing.
#### 15. Keychron: colour for each key and mixed lights.
KC `rgb/keychron_rgb.c` L125-400, `A8`: types, up to 9 lights at a time, zones with an effect list, saved with its own command. Read and write.
- Verdict **now** (official). Effort L (needs a keyboard picture with colours; the same page would serve 11, O2 and O8). People: many. Only when `A2` shows bit 7.
#### 16. RongYuan, older command set: press depth.
Boards 1466 (K85), 1604, 1618, 1637, 1674, 3160, 3161 and others with one-byte tables.
- Source: OM `docs/attackshark-support.md` (K85 real) and SF `docs/PROTOCOL.md` "yc500" L834-931 (two firmwares). They agree on tenths of a millimetre, `(value + 1) / 10`. SF: 1466 with 1.07 has no `65`; from 2.00 it has. Verdict **Try it**, and only when `E5` answers. Effort M. Reads back: yes. People: few to some.

### A2. New families
| # | Family | Models, people | Source | Verdict | Effort, reads back |
|---|---|---|---|---|---|
| 17 | **NuPhy** (web app, not VIA boards) | Air75 V3 and others served by drive.nuphy.io; vendor 19F5. Many | NP `docs/reverse-engineering.md`: keys `B2`/`B3` with QMK numbers, sleep `F3`/`F5`, lights `D6`. Names the file for the settings; keys verified on a real Air75 V3 | keys, sleep: **now**. Lights: **Try it**. Magnetic (HE): **no**, "a different configuration block" | L; yes for keys and sleep. Never `B4` (restore) |
| 18 | **Glorious** GMMK Pro, 2, 3, 3 HE, GMBK, Eternal | Some to many | OM `docs/glorious-support.md`, from Wheelguard e34953e (MIT), a reading of Glorious CORE 2.1.23. No hardware test | keys, rate, debounce, press depth: **now, as "Send"**: the boards tell nothing back | L; **no** |
| 19 | **ATK, MADLIONS, EDGE magnetic keyboards** (373B, FF60:61) | 108 ids. Some to many | OM `docs/atk-support.md`, from the OpenATK program; only reading tried, on one MAD68 HE | **no**: one source that is not the maker. *Opens:* a second reading | L; most yes |
| 20 | **AULA** | F75, F87, F99: many. HERO 68, MINI60 HE, WIN60 HE: some | OM `docs/aula-*.md`; F99 Pro lights by receiver from xx12ek/aula-f99-pro-hub. OpenRGB has a merge request for wired F75/F99, not opened | **no** (one source for each model) | M to L; yes |
| 21 | **Royal Kludge** (258A, not the QMK ones) | RK61, RK68, RK84, about 90 names. Many | rnayabed/rangoli 503cdc3b, GPL-3, from recordings on one RK71; lists others as untested | **no**. *Opens:* a comparison with oddlyspaced/rkcu cf353d02 (RK61) and OpenRGB | M; **no**, writes only |
| 22 | **DrunkDeer** A75, G60, G65, G75 | Some to many | 2xxn/cli-drunkdeer e59361e4, Apache-2; vendor 352D | **no**: one source; depth cannot be read back in it | M; lights only |
| 23 | **Corsair K70 MAX, K70 PRO TKL, Vanguard** | Many | See item list and table in `2-steelseries-corsair-headsets.md`: OpenLinkHub 4bf0a064 only, and only in "software mode" | **no** | L; not seen |
| 24 | **SteelSeries Apex Pro** | Many | See items 1 and 5 of `2-steelseries-corsair-headsets.md` | there | there |

Not found or not looked into: Redragon and Wraith W75 (0416:7372, OM has both, one source), Arbiter Polar, Kochi, MelGeek, Gamakay, ASUS ROG Falcata. Epomaker's magnetic boards are mostly RongYuan and in our list.

## B. Per brand
### RongYuan: MonsGeek, Akko, Attack Shark, AJAZZ and others
List from the maker's web app as PB, HB and SF read it. Search only confirmed that the pages exist (monsgeek.com/download).

| Feature | State | Proof or item |
|---|---|---|
| Change keys, normal layer | have, about 156 boards | `rongyuan/keymap.rs` |
| Combinations, mouse, all media keys | missing | item 8 |
| Fn layer | closed | `rongyuan/never.rs` L28 |
| Press depth, rapid trigger with two distances | have, new command set | `rongyuan/magnetic.rs` L24-57 |
| Release point, dead zones | missing | item 3 |
| Last key wins, tap-hold, toggle | have on 2949, 2307, 4211, 2268; Try it on others | `rongyuan/keymap/jobs.rs` |
| DKS | missing | item 7 |
| Profile, debounce, WASD swap | have | `rongyuan/settings.rs` L147-250 |
| Sleep | part: new command set only | `rongyuan/settings.rs` L201 |
| Report rate | keyboards: shown only; mice have it | `rongyuan/settings.rs` L45, L226; O9 |
| Main light, brightness, speed | have; free colour on 32 boards, others Try it | `rongyuan/settings.rs`, `boards.rs` |
| Side light | part: brightness, by trial | `rongyuan/settings.rs` L191 |
| Colour for each key, light pictures | closed | `never.rs` L24; O8 |
| Macros | closed | `never.rs` L23, L40; O7 |
| Windows key lock, Mac mode | missing | options command; SF says that the bytes 1 to 4 are "meanings unestablished" for new boards: **no** |
| Keyboards behind a receiver | missing | not looked into again |
| Small screen, music lights, live depth, calibration, firmware | closed or out | `never.rs` |
| Mice: DPI, rate and so on | have | `rongyuan/mouse.rs`; buttons closed, O10 |

### Keychron and Lemokey (Launcher)
Pages by search: keychron.com/blogs/news/keychron-launcher-guide, /how-to-set-snap-click-on-launcher, /how-to-set-keyboard-bounce-time-on-launcher.

| Feature | State | Proof or item |
|---|---|---|
| Keys on every layer, knobs on plain VIA | part | `via/keymap.rs`; new actions item 2; knobs O12 |
| Lights: effect, speed, colour, brightness, below the keys | have | `via/light.rs` |
| Colour for each key, mixed lights | missing | item 15 (no `A8` in our code) |
| Press depth, rapid trigger, last key wins, toggle | have, version 4 | `via/he.rs`, `via/he/change.rs` |
| Other pairs, DKS | missing, shown as "other" | items 1, 7 |
| Version 5 | missing | item 14 |
| Key as game controller axis or button | missing | KC `profile.c` L258-264: allowed **now**, effort M, few people; its curve (`A920`-`A923`) is on the never list |
| Profiles of the magnetic settings | closed | `via/never.rs` L46; O13 |
| Rate, debounce, N-key, wireless sleep, Snap Click | missing | item 6 (no `A7` in our code) |
| Macros | closed | O5 |
| Calibration, switch kind, resets, firmware | out | `via/never.rs` |
| Keychron mice | not in the task | - |

### Wooting (Wootility)
Pages by search: help.wooting.io/category/70-wootility, /article/99-how-to-use-dks; wooting.io/wootility/changelogs/5.4.1.

| Feature | State | Proof or item |
|---|---|---|
| Press depth and rapid trigger for single keys | have, firmware 2.10 and later | `wooting/change.rs` |
| The same number for all keys, Tachyon mode | closed | `wooting/mod.rs` L395; O3 |
| Last key wins | have | `wooting/values.rs` L29 |
| Other pairs, tap-hold, toggle, Rappy Snappy, DKS | missing | items 9, 7 |
| Change keys, Fn layers | closed | `wooting/mod.rs` L396; O3 |
| Lights | missing | item 11 |
| Timers, debounce, Num Lock | missing | item 10 |
| Switch, make, delete, name profiles | closed | `wooting/mod.rs` L386-391 |
| Game controller (map, curves) | missing | WO `docs/protocol.md` L169-190, recorded: allowed **now**, M to L, some people |
| One, Two, first 60HE (older firmware) | missing | another protocol, nobody published recordings: **no** |
| Sharing codes, starting apps with a profile | out | account or cloud |

### MCHOSE keyboards (M HUB)
Pages by search: support.mchose.store articles 49078340935700 and 49818714737172 (product page names SOCD, RS, DKS, MT, TGL, macros).

| Feature | State | Proof or item |
|---|---|---|
| Press depth 0.1 to 3.4, rapid trigger, distances | have, 5 ids | `mchose_he/change.rs` |
| Dead zones, second mode, 0.005 steps | missing | item 13 |
| Pairs, Rapid Snap, tap-hold, toggle, DKS | closed | `mchose_he/mod.rs` L164-166; O1 |
| Change keys, all layers | closed | L154; O1 |
| Lights, rate, locks, debounce, sleep, scan rate, "berserk" | closed | L153; O2 |
| Colour for each key; profiles; macros | closed | L155-157; O2 |
| Boards of the 3837 vendor that use report 4D | missing | nobody published them: **no** |

### ATK, VXE, VGN mice (ATK HUB)
List: AC `docs/FEATURE_PARITY.md`, made from ATK HUB Web 3.2.37.

| Feature | State | Proof or item |
|---|---|---|
| DPI stages, rate, lift-off, sleep, debounce, straight lines | have; not DPI of PAW3311 and PAW3315 in the first protocol | `atk/settings/view.rs` L49-59, `atk/dpi.rs` |
| Buttons 3 to 6, keys on them | have; media keys not in the second protocol | `atk/buttons.rs` |
| Stage light and colours | part: first protocol only | `atk/settings/view.rs` L57 |
| Motion Sync, ripple control | missing | item 4 |
| Sensor mode, rotation, long range, profile | missing | item 12 |
| Macros | missing | first protocol from memory 768 (VX), no layout there: **no** |
| Wheel guard, fast trigger, dynamic sensitivity, glass, turn-around, frame sync, receiver light | missing | AC: "read only" or "not established": **no** |
| Pairing, firmware, reset | out | `atk/mod.rs` L367-384 |

### MCHOSE mice (M HUB)
| Feature | State | Proof or item |
|---|---|---|
| DPI, rate, sleep, debounce, straight lines | have on most | `mchose/settings/{hub,a5,g3,v3}.rs` |
| Lift-off | part, by model | `mchose/models.rs`. OMM has the V3 table with 14 models (L692-712): reading of M HUB, so more V3 heights are allowed **now**, S |
| Motion sync, ripple | have; not G3 V2 and first A5 | `hub.rs` L51, `v3.rs` L80 |
| Performance mode, angle | missing | item 5 |
| Glass mode (V3 bit 7) | missing | OMM L672-690, reading of M HUB: **now**, S, "not tried" |
| Buttons on hub models | have; G3 V2, V3, A5 closed | `mchose/mod.rs` L176-184; O11 |
| Profiles, macros | closed | O11 |
| Lights of the MagDock | missing | OMM L510-560: tried on a real one, reads back `07`, writes `27`: **now**, M, few people (a device of its own) |

### VIA and Vial
Pages by search: get.vial.today/manual, docs.splitkb.com Vial usage guide; VIA from the published app source, quoted in our docs.

| Feature | State | Proof or item |
|---|---|---|
| Normal keys and 7 media keys on every layer | have, versions 9 to 13 | `via/keymap.rs`, `via/keycode.rs` L71-93 |
| Layer keys, tap-hold, mouse, other media | missing | item 2 |
| Lights: all four kinds and below the keys | have | `via/light.rs`, `LightForm` in `via/mod.rs` |
| Knobs | Vial have; plain VIA closed | `extras.rs`; `via/never.rs` L39; O12 |
| Layout options, tapping times | Vial have; plain VIA shown | `extras.rs` L191-228 |
| Macros | closed | `via/never.rs` L35-36; O5 |
| Tap dance, combos, key overrides (Vial) | closed | `via/never.rs` L102; O6 |
| Save to a file and load | part: own copy for one keyboard | `dc-api/src/input_devices/backups.rs`. A file made by us: no source needed, S to M |
| Key tester | out | our promise not to read what is typed |

## C. Closed on purpose, and questions for the owner
### On a never-sent list: what an opening would bring
| # | What | List and reason there | Source, back? | My advice |
|---|---|---|---|---|
| O1 | MCHOSE magnetic: second jobs, pairs, DKS, changed keys (`09`, `A3`, `A5`, `A7`) | `mchose_he/mod.rs` L154, L164-166, "not needed" | OM `docs/mchose-support.md` L172-213 and `src/mchose/advanced.ts`: M HUB, **and** written, read back and restored on a real Ace 68 Air III. Reads back `08`, `A2`, `A4`, `A6` | **yes, first.** The reason is only "not needed". M. Typing with such keys was not tried |
| O2 | MCHOSE magnetic: rate, locks, sleep, lights (`06`), colours (`0B`), profile (`0E`), macros (`0D`) | L153, L155-157. `06` holds the debug mode that tells what is typed | same file L96-116, L214-245, tried. Rate codes 4, 3, 2, 1 = 1, 2, 4, 8 kHz | yes for `06` and `0E`, if the guard refuses every change of byte 7 bit 3 and of unnamed bytes. M |
| O3 | Wooting: what keys do (`0114`), all keys at once (`0111`), profile (`17`) | `wooting/mod.rs` L386, L395-396, "not verified" and others | **new:** WO `docs/protocol.md` L97, L123-134 has the whole key number table and the recording. Reads back | yes for `0114` and `17`. M |
| O4 | Wooting "Tachyon" | in `0111` | WO L118-121; also lowers brightness | with O3 |
| O5 | VIA macros (`0E`, `0F`) | `via/never.rs` L35: may hold passwords | QMK, official; `docs/research/stored-macros.md` has the plan. Reads back | yes, with hidden text, version 12 and later. M |
| O6 | Vial tap dance, combos, overrides (`FE0D`) | L102 "not verified" | Vial's published firmware is official; not opened by me | probably. M to L |
| O7 | RongYuan macros (`0B`, `16`) | `rongyuan/never.rs` L23, L40 | `stored-macros.md`: one slot, five boards; a wrong slot number erases the calibration | no, as already advised |
| O8 | RongYuan colour for each key (`0C`) | L24 | SF `docs/PROTOCOL.md` L589-648. SF says that the answer `8C` does not show changes, and too many uploads stop the keyboard until it is unplugged; PB says that `8C` reads the stored picture | only as "Send", slot 0, one upload in 10 s. L |
| O9 | RongYuan report rate (`03`) | L22 | SF L549: firmware only, old set has none | later, one board at a time as "Try it" |
| O10 | RongYuan mouse buttons (`50`) | L62: writes the model number on keyboards | not looked at again | as before |
| O11 | MCHOSE mice: profile (`1158`, `0906`), V3 and G3 buttons (`0101`, `5509`), macros | `mchose/mod.rs` L168-186 | OMM: M HUB's frame for `1158`; buttons write left and right too | profile yes, S; the rest no |
| O12 | Knobs on plain VIA (`15`) | `via/never.rs` L39 "not verified" | official: QMK and Launcher (OM `docs/keychron-support.md` "Key remapping"); we send the same kind on Vial | yes. S. The reason is out of date |
| O13 | Keychron magnetic profile (`A911`) | L46 | official, KC `analog_matrix/profile.c` | yes. S |

### Not proposed (one line each)
Calibration, live key depth, factory reset, firmware and bootloader, pairing, switch kind, names of keyboards and profiles, Fn key and Fn layer (RongYuan `10`, Wooting layers 1-2), left and right click, serial numbers, VIA `06`/`10` (erase), screens with pictures (RongYuan `25`, `2C`, `30`, `31`), import by code or cloud profiles.

### Other questions
1. Is "Send" (no way to read back) acceptable for a whole keyboard family (item 18, Glorious)? A change of one part resets its lights to the default.
2. Version 5 of Keychron: may it be offered although no board ever got these bytes?

## D. What I could not verify
- **Possible bug to check first:** ATK and MADLIONS keyboards (373B) have the same USB page as VIA (FF60:61) and answer "version 9". `via/mod.rs` `recognise` (L70) takes them. None is in `via/boards.txt`, so their keys stay closed, but the light form of version 9 (`LightForm::One`) may be offered, and their commands `07` and `08` mean another block (OM `docs/atk-support.md` "Commands"). I read this in code only; no board was tried. Simple fix: leave 373B out of VIA. Glorious Eternal (3794:B010, B011) shares the page too.
- Makers' help pages could not be opened. I know titles and short extracts from search only. Feature lists therefore rest on the readings above, and a new function of a maker's app may be missing here.
- For item 2 I did not open QMK's `keycodes.h` in this session; the builder must take the numbers from it for each version.
- RongYuan top dead zone (`FB`): HB, PB and MA know it, SF saw it only in one of three images.
- RongYuan DKS: two firmwares were read, no one published typing tests with it. Layers 2 and 3 were written on a few boards only. A wrong layer byte once hung an Epomaker HE65 V2 (OF).
- MCHOSE pairs and DKS were written and read back; nobody tested them by typing.
- ATK second protocol: sensor mode and profile rest on a table that AC copied from another project.
- NuPhy: which product ids use this protocol is not in NP; it finds the keyboard by its page. Changing the sleep times was not tried on hardware.
- DrunkDeer, Royal Kludge, Corsair and AULA: I judged by one project each. A second independent one would turn them into "now" or "Try it".
- Lines are of the commits named above. "About L" means that I took the start of the section and not a single line.

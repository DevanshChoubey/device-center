# Macros stored in the device: what is known, what is safe

Research of 2026-12-25. **We tried nothing on a device.** Every fact was read in public projects; no code was copied. Form and rule are those of
[unblock.md](unblock.md): two separate sources that agree (a fork or port is not separate), the device answers a reading first, a copy is kept, and the
change is read back.

**The question.** Another part of the work plays macros from our app. Here: for which families could a macro live *in* the device, so that it works
without our app, and be read, written and put back safely?

## Short answer

| Family | Verdict | Why |
|---|---|---|
| Logitech, HID++ `8100` | **Safe to build**, after the owner agrees to change one sentence in our own list | Three projects played macros on a real G502 HERO and three on a real G502 LIGHTSPEED. A macro goes into an empty part of the memory; nothing old is touched |
| Razer mice, class `06` | **Needs the owner** (delete, `06:03`) | Two or more projects, own recordings and real mice. A macro gets a new number; nothing old is touched. Half-written ones can only be cleaned up with a command on our closed list |
| Razer keyboards | **Closed** | Nobody shows a macro stored in one |
| VIA, version 12 and later | **Needs the owner** (`0E`, `0F`) | The commands are certain. Reading shows stored passwords, and all macros share one memory |
| Vial | **Closed** | A locked keyboard drops the change without saying so, and our own rule leaves the lock alone |
| RongYuan keyboards | **Needs the owner**, one slot, on five boards | The format is certain. The slot numbers are not: on some firmware a reading of slot 1 shows slot 2 |
| RongYuan mice | **Closed** | One source with a real mouse |
| SteelSeries | **Closed** | A macro is part of a whole profile of 9,600 and more bytes, and the only description of it comes from the maker's program |
| Corsair, hardware mode | **Closed** | Nobody in public knows how the newer ones store a macro. The old K90 cannot be read |

**Recommended order:** Logitech, Razer, VIA, RongYuan slot 0. Nothing for the others. Reasons are [at the end](#recommended-order).

**Two corrections to our own notes**
1. *"A wrong RongYuan slot can run code on the keyboard"* is doubtful for macros. The project that says so (MA, `PROTOCOL.md` L1390-L1398, from slot 16)
   says the opposite in its longer analysis (`docs/bugs/oob_hazards.txt` L69-L70: "no stack overflow here"). What that analysis, and a second firmware
   reading, do agree on is bad enough: a slot number that is too high **erases other data, the calibration of the magnetic keys included**.
2. *"The sources disagree on RongYuan slot numbers"* has one likely cause: some firmware **reads** at twice the distance at which it **writes**. See
   [RongYuan](#rongyuan-monsgeek-akko-attack-shark-ajazz).

## Sources

Real = saw it on a device of its own. "Maker" = read in the maker's program. Lines are of the commit named here.

| Short | Project and commit | Kind |
|---|---|---|
| OR | openrazer/openrazer, pull request 2962, `0f267ea8` | Real: Naga V2 Pro 00A7, 00A8; own recording of Synapse |
| SB | infinityInfinite/secbird `9353e237` | Real: Basilisk V3 0099; commands from the maker |
| QD | geezmolycos/razerqdhid `4363a883` | Real: Basilisk V3 0099; own recordings, no maker's code (`README.md` L19) |
| NS | Renari/naga-synapse `75329d1f` | Real: Naga V2 Pro (cable), Naga Pro 008F, 0090. Builds on QD and older openrazer (`README.md` L183-L187), so its *format* is not a separate source; its *tests* are |
| BM | DhanwanthParameswar/basilisk-v4-pro-macos `13df8af3` | Real: Basilisk V4 Pro; recordings, maker, firmware |
| FN | MatthewSaintBull/freenapse `29577169` | Real: Basilisk V2; reports of owners |
| RC | Dromares/razerctl `e27bd932` | Maker only; nothing sent |
| OS | gh123man/OpenSnek `9fc182bc` | Real; no macros. The damaged profile |
| PH | hex-dump/perihub `809041bf` | Real: G502 HERO; reports of owners |
| CC | wjrichards/860-control `c5e6c9d3` | Real: G502 HERO, step by step with the bytes |
| CH | kapsikkum/charlotte `3043dd52` | Real: G502 HERO, what the mouse typed was recorded |
| GL | csmarvz/g-lite `584433cc` | Real: G Pro Wireless, G502 LIGHTSPEED, G815, first G502 |
| RG | vb2007/rgbgui `f2921bca` | Real: G502 LIGHTSPEED |
| LR | libratbag/libratbag `f77322f9`; pull requests 1919 (real G502 LIGHTSPEED) and 1850 (real G604) | Numbers of the commands; most others started from it |
| LL | mevdschee/logirgb `210216ec` | Real G502 HERO, macros only from papers |
| QM | qmk/qmk_firmware `6edd6171` | The firmware itself |
| VQ | vial-kb/vial-qmk `dd43959a` | The firmware itself, a branch of QM |
| RM | haobogu/rmk `61015bad` | Another firmware, written apart |
| VA | the-via/app `f97a6738` | The program made for VIA |
| VI, VG | bskaplou/vitaly `e851da22` (a real silakka54, Vial); vial-kb/vial-gui `aef8222a` | |
| NZ | mymakercorner/nazg `f4710d78` | Real: a Concordia (VIA), a Leyden Jar board |
| SF | dniminenn/sharkfin `5402ec28` | Real: X86, and answers sent in by owners |
| K8 | P0sseid0n/k86-studio `a47c8e84` | Real: Attack Shark K86, played |
| BY | STACKSKB/byakko `db91466f` | Real: Nia87, played; own recording of the maker's program |
| BK | Kutius/beekb-driver `50c2b83e` | Real: Bee X80, stored and read back |
| KN | alkaiyali/keydous-nj81-linux `9853de72` | Real: NJ81, macros do not work there |
| MA | echtzeit-solutions/monsgeek-akko-linux `b9bce32b` | Firmware 4.07 (id 2949), read |
| PB | PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux `1f28144e` | Real M1 V5 TMR, V501, firmware read as well |
| X6 | abdeljalal99/x65-web-driver `8ccf66fe` | Real: X65HE, 3.09, played |
| HB | GKihlstadius/hallboard `e44694eb` | Real: TK75 V5, V505 |
| OF | inarisound/OpenFun60 `0ab0defa` | Real: FUN60 Ultra, v306 |
| M6 | 1vogada/max68he-web `f5049a7d` | Attack Shark MAX68HE |
| IX | codewithwan/innox2-mac `50500d13` | Real mouse: INNO X2 PRO (1506) |
| SG | zfzfh/steelseriesgg-linux `9f4b5771` (a relative of Ven0m0/steelseriesgg-rs) | Real Apex 7 and Apex Pro TKL 2023, reading; maker |
| GG | TheWoomy27/steelseries-gg-linux `560cc430` | Maker; tested in general on an Apex 7 |
| AK, OG, MD | estridell/apexkb-rs `5d139ed8`; GUHPY/SteelSeries-OpenGG `620f4b3a`; Kaan88/mdapex `2d194462` | Real; all three carry macros along and never make one |
| CU | cvuchener/corsair-usb-config `61e5a521` | Corsair K90 and K40 |
| HC | mikkeyboi/hyprdeck-corsair `81238c12` | A survey of ckb-next, OpenLinkHub and OpenRGB |

## Logitech

**Verdict: safe to build** for memory 1, macro format 1 and profile formats 1 to 5, which are the ones we write already. "Not tried" is shown on every model
but the G502 HERO and the G502 LIGHTSPEED. It is not on `NEVER_SENT` as a number, but the text above that list (`logitech/never.rs`) says that
macros never are written, and `wire.rs` lets nothing past the profiles. That is a decision of ours, so the owner should say yes once.

| | |
|---|---|
| Ask first | `8100` function 0: memory, profile format, macro format, profiles, factory profiles, buttons, sectors, sector size |
| Read | function 5: `sector (2) offset (2)`, answers 16 bytes. All sectors can be read |
| Write | function 6: `sector (2) 00 00 length (2)`; function 7: 16 bytes at a time; function 8: end. The same three that we use for profiles (LR `hidpp20.c` L1799-L1802) |
| Where | A sector that is not the list (0), not a profile, and that no button of any profile points to, in both layers and through jumps. Empty ones read all `FF`, or all `00` without a checksum. On a G305 an empty one answers "invalid argument" (PH `logitech-onboard-profiles.md` L582-L589) |
| Bind | The four bytes of a button: `00 sector 00 offset`. The left and right buttons stay out, as now |
| Checksum | The last two bytes of the sector, the same as in a profile |
| Limits | One macro in one sector: 252 or 253 bytes and the end. A key tapped with a wait after each half is 12 bytes, so about 21 taps. A wait is 0 to 65,535 ms. At most 6 keys and the modifiers at once, or a key can stay down (PH `CHANGELOG.md` L68). A G502 HERO has ten free sectors, a G305 four |

| Bytes | Step | Seen on a real one |
|---|---|---|
| `43` / `44`, modifiers, key | key down / up | CC, CH, PH, GL, RG |
| `40`, ms (2, high first) | wait | CC, CH, PH, GL, RG |
| `41` / `42`, buttons (2) | mouse buttons down / up | CH L374-L392, PH, GL |
| `45` / `46`, code (2) | media key down / up | PH, RG |
| `20`, steps | wheel | PH, RG |
| `01` | wait until the button is let go | CC, CH, PH |
| `02` | again while the button is held | CC, CH, PH |
| `03` | again and again | **Disagree:** the second press stops it (CC `hardware.md` L55, CH L272) or starts it anew, and only another profile stops it (PH `macros.rs` L16, GL L18) |
| `60 00 sector offset(2)` | go on elsewhere | PH, GL, LR 1919; LR's own code reads it wrongly as 3 bytes |
| `61` | move the pointer | RG alone |
| `FF` | end. Without it the mouse goes on into whatever follows (LL L424) | all |

**An example that was typed by a real mouse** (CC `hardware.md` L29-L45): sector 6 = `43 00 04 44 00 04 43 00 05 44 00 05 FF`, then `FF` to the end and the
checksum; button = `00 06 00 00`. Pressing it typed "ab".

**Can the old content come back?** Yes: only the button's four bytes and one empty sector change. One detail: a sector that was all `00` cannot be
written back as a normal write. The mouse answers error `04`, or does not answer; the content was right both times (CC L64-L74, CH L260). Better: leave
our sector as `FF` with a checksum.

**If it stops halfway.** Macro first, read back, then the profile. Then a stop leaves a half-written sector that nothing points to. A stop while the
*profile* is written is the risk we accept today for button changes. What a mouse does with a write that never got its end is not known (PH L562).

**Known harm**
- LR writes "button off" as `00 ..`, which is a macro: the button then runs whatever lies there (issue 1898, real G502 HERO).
- G HUB puts several macros into one sector. Writing "the sector of this button" again deletes the others (mouse-protocol pull request 446).
- PH wrote over part of another macro when the mouse was silent for a moment (`CHANGELOG.md` L67). So: a sector that could not be read counts as used.
- G HUB keeps its own idea of the memory and may write over ours. No report of it was found; the page should say it.

**Build:** `43 44 40 01 02 FF`, later `41 42 45 46 20`. **Not:** `03`, `60`, `61`, more than one sector, a change inside a sector that is in use.

## Razer

**Verdict: needs the owner**, for one command. Reading and storing have separate sources that agree on real mice: OR (own recording) and NS on the Naga
V2 Pro; QD (own recording) and SB on the Basilisk V3; BM on the Basilisk V4 Pro; FN on the Basilisk V2.

The report is the 90 bytes we use now. Numbers are high byte first.

| Command | Bytes after the command | What it does | On our closed list |
|---|---|---|---|
| `06:8E` | none, size `0E` | Answer: most macros (2), memory (4), free (4), used by deleted ones (4) | no |
| `06:80` | none, size `02` | how many | no |
| `06:8B` | start (2) | Answer: start, total, numbers of 32 macros | no |
| `06:88` | number (2) | length (4) | no |
| `06:89` | number (2) offset (4) count (1) | up to 64 bytes | no |
| `06:8C` | number (2) offset (2) | name and id, 250 bytes in parts of 64 | no |
| `06:08` | number (2) length (4) | makes a macro and keeps the room. The number must be free (NS `PROTOCOL.md` L138) | no |
| `06:09` | number (2) offset (4) count (1) data | writes a part, 64 bytes; more is possible (72, 73) | no |
| `06:0C` | number (2) offset (2) 00 FA data | writes the name. **Not needed:** OR never sends it and the mouse plays; QD: "no actual impact on the function" | no, but see below |
| `06:03` | number (2) | deletes one macro | **yes** |
| `06:0A` | `00 00 00 02 00 00` | erases the whole macro memory | **yes** |

**Bind:** `02:0C` with profile, button, layer, then `03 03 number(2) times` (so many times), `04 02 number(2)` (while held), `05 02 number(2)` (on and
off), `0F 02 number(2)` (one step at each press). SB `buttons.rs` L318-L320, QD `cmd_button-en.md` L54-L57, RC L170-L173.

**Steps:** `01 key` down, `02 key` up, `08 buttons` mouse buttons held from now on, `0A 01` or `0A FF` wheel, `11 ms`, `12 ms(2)`, `13 ms(3)`, `14 ms(4)` wait, `05 code(2)`
media (`00 00` lets go), `15 x(2) y(2)` pointer. OR recorded `01 02 11 12`. QD's text says `03` for "key up" (`cmd_macro-en.md` L71); its code says `02`
(`protocol.py` L143), like all others: a slip in the text.

**Limits.** 100 macros. Memory: 90 KB (Basilisk V3), 124 to 372 KB on others. **At most 4,093 bytes a macro:** more is accepted and then fails at the last part
(OR `razermouse_driver.c` L6234-L6235). A tap with two waits is 8 bytes. Every macro takes whole pages of 256 bytes.

**Which devices.** Only the answer to `06:8E` says it, and a mouse without this memory says "not supported" (`05`).
- Yes: Basilisk V3, V3 Pro (00AB: 304 KB, FN issue 9), V4 HyperSpeed, V4 Pro, V2, Naga V2 Pro, Naga Pro, Viper 8KHz.
- No: DeathAdder V3 Pro (00B7), DeathAdder Elite, Viper V3 Pro SE, Pro Click V2 Vertical, Basilisk Mobile, Tartarus V2 and Pro.
- One mouse answered "yes" with zeros everywhere (FN issue 27). That must count as no.
- **Keyboards stay closed:** a Huntsman V3 Pro (02A6) answers with other numbers (65,535 macros, and the same size for "free" and "used by deleted
  ones"; SB issue 27), and nobody shows a macro stored in a Razer keyboard. *Opens:* one macro made in Synapse, and `06:80`, `06:8B`, `06:88`, `06:89` before and after.

**Can the old content come back?** We never need to touch it: a new macro takes a free number, and the button's old bytes are kept as today. Every macro can also be read
in full (`06:88`, `06:89`, `06:8C`).

**If it stops halfway.** The new macro is there with a part of its bytes, and no button plays it. Old macros and buttons are unchanged. The room is lost until it is
deleted, and even then until Synapse clears the memory.

**Known harm**
- *Our note on the damaged profile* is about the name of a **profile** (`05:08`), sent in part (OS `USB_PROTOCOL.md` L738); writing the whole name repaired it. `06:0C`
  is the same kind of command for macros, so we should not send it.
- While it stores a macro the mouse answers "busy" and **drops** what comes next: a button change right after was lost 2 times in 3 (OR, text of the pull request).
  Wait until `06:88` answers with the right length.
- A write is confirmed and the memory stays empty, about 1 time in 4 on a Basilisk V3 (SB `macros.rs` L448-L449). Only reading it back shows it.
- After a delete the list `06:8B` can leave out macros that exist (OR `razerchromacommon.c` L1794). So a number is free only if `06:88` fails for it too, and
  the count `06:80` agrees with the list.
- A button bound to a deleted macro keeps the binding (OR).
- `06:0A` erases everything, and profile names then point to pages that are used again (NS `PROTOCOL.md` L145-L146). Leave it closed.

**For the owner: `06:03`, delete one macro**

| | |
|---|---|
| What we would send | `06:03` with the two bytes of the number, only for a macro that **our app made**, whose number and bytes we kept and have just read again as the same, and that no button in any profile or layer plays |
| What for | Removing a half-written macro, and "delete" on our page. Without it every try uses up one of 100 numbers until Synapse is run |
| Limits | One number at a time, never one that was there before |
| Worst case | We delete a macro that is not ours, for example if Synapse reused the number between our reading and our command. That macro is gone; with our copy it can be stored again. The other macros are not touched |
| Stays closed | `06:0A` (erase everything), `06:0C` (name) |

### Three facts asked for later

Only OR, BM, FN and NS were used for these three. BM keeps a copy of the maker's own program (`captures/v4pro/obm_base.js`, one line, so the place is given as a
character). FN took its facts from the traffic of the maker's program and its own Basilisk V2 (`NOTICE.md` L23-L29). Both lead back to the maker, by two ways. NS built its
format on another project, so it only counts for what its test does on a real mouse.

| Question | Answer | Separate sources |
|---|---|---|
| **1. Ctrl, Shift, Alt, Win** | As ordinary keys, `01 E0` down and `02 E0` up. Left Ctrl `E0`, Shift `E1`, Alt `E2`, Win `E3`; right Ctrl `E4`, Shift `E5`, Alt `E6`, Win `E7`. There is no byte for modifiers in a step | **Two.** BM: the maker's list of keys, from character 17,991 on; FN `src/macros.rs` L52-L54, L309-L310, L526. NS stores Ctrl+A and Shift this way and reads the same back (`macros.py` L205-L216, `tests/test_device.py` L65-L72). OR says only "usage" and does not name modifiers |
| **2. Bits of `08`** | The byte is the state of *all* buttons after the step: left `01`, right `02`, middle `04`, back `08`, forward `10`. `08 00` lets all go | **Two for the bits.** BM `PROTOCOL.md` L235 and the maker's reader, from character 14,885 on; FN `src/macros.rs` L311-L318, L534-L538, `FEATURES.md` L366-L367. NS the same (`macros.py` L37, L106-L109, L132-L134). For `00` they agree as well, because it is a state. OR says nothing |
| **3. What a reserved, never written part reads as** | **Not known** | **None.** Nobody of the four describes it |

**What is still missing**
- *1 and 2:* no text says that a macro with a modifier or a click was *played* and what arrived at the computer. FN says in general that macros were verified on the
  Basilisk V2 (`CHANGELOG.md` L250-L251); BM's own test macro held only the letter A (`PROTOCOL.md` L240).
- *2, middle button:* the maker's *writer* sets bit `04` and takes it away in the same step (BM, from character 17,597 on), so the maker's program seems never to store a middle
  click. Its reader knows the bit. Show the middle button as "not tried".
- *3:* BM asked `06:89` once and got zeros with the count 0 (`captures/v4pro/sweep_out.txt` L91). That was no reserved macro, and BM itself says that class 06 answers "good" to everything
  (`PROTOCOL.md`, "Firmware command space"). It proves nothing.

**What follows for 3.** Do not build on a value. Zeros can also mean "busy": while busy the mouse answers with zeros (OR `razermouse_driver.c` L6093-L6095). So a part counts as
written only if the answer says "done", repeats the number, the offset and the count, and all bytes are those that were sent. *Opens:* on one mouse `06:08` for 128 bytes, `06:09` for the
first 64, then `06:89` for both halves. That leaves a macro behind, so it needs `06:03`.

**Also found:** FN writes the name with `06:04` and reads it with `06:84` (`src/macros.rs` L482, L488); OR never sends a name, and BM and NS use `06:0C`. One more reason not to send one.

## VIA

**Verdict: needs the owner.** The commands are the firmware's own (QM), a second firmware has the same (RM `via/mod.rs` L172-L199), VA and NZ use them, and NZ stored and read
back on a real Concordia. Vial's are the same.

| Command | Bytes | What it does | On our closed list |
|---|---|---|---|
| `0C` | none | how many macros, usually 16 | no |
| `0D` | none | size of the memory for all of them (2). 1,130 bytes on a Keychron Q3 Pro (via-app pull request 436) | no |
| `0E` | offset (2) count (1) | up to 28 bytes, from byte 4 of the answer | **yes** |
| `0F` | offset (2) count (1) data | up to 28 bytes | **yes** |
| `10` | none | sets the whole memory to zero | **yes** |

**Format, version 11 and later.** All macros lie one after another, each ended by `00`. Letters are plain text. `01 01 key` tap, `01 02 key` down, `01 03 key` up,
`01 04 digits 7C` wait in ms. Older versions write the same things without the first `01`, so they stay out.
**Bind:** key code `7700` and the number, from version 12 on (QM `keycodes.h` L81); before that the code differs. So: **version 12 only**.
**Limits:** the size from `0D`, shared; VA stops at 9,999 ms for a wait.

**Can the old content come back?** Yes, byte for byte: the whole memory can be read and written. But it is *one* memory: a mistake can hit every macro.

**If it stops halfway.** The firmware has a guard: if the **last byte** of the memory is not `00`, no macro plays (QM `dynamic_keymap.c` L145-L151). So: last byte to
`FF`, write, last byte to `00`. After a stop nothing plays, the keys work, and the copy can be written again. VA does it that way (`keyboard-api.ts` L609-L651), but sends `10`
first, which loses everything if it stops there. We do not need `10`.

**Known harm**
- **Passwords.** Any program may ask `0E`. People do store passwords there. One owner left the macro out of a public report "for privacy" (SF issue 166, another
  family, the same problem).
- QM does not check that the count is at most 28 (`via.c` L441-L445): a larger one would store bytes from beside the message. VQ and RM check it. Ours must never exceed 28.
- An answer can belong to an earlier question when two programs talk to the keyboard (via-app pull request 436). Compare command, offset and count of the answer.
- Changing one macro moves all later ones. If one is saved while another program has an old picture of the memory, the later save wins.

**Vial: closed.** While the keyboard is locked, `0F` is dropped and the answer looks the same (VQ `via.c` L400-L405). `10` is **not** locked (L412), so a locked keyboard
can lose all macros and then not take them back. `0E` works in both states. Vial also has three more codes (`01 05`, `01 06`, `01 07`) and another way to store waits
(VG `macro.py` L43-L107). *Opens:* the owner allows `FE 05` (is it locked?), and a person unlocks it in Vial's own program.

**For the owner: `0E` and `0F` on VIA keyboards of version 12 and later**

| | |
|---|---|
| What we would send | `0E offset(2) count`, count 1 to 28, inside the size that `0D` gave. `0F offset(2) count data`, the same limits, and only the parts that change |
| Order | Read everything, twice, equal. Keep the copy. Last byte `FF`. Write. Read back. Last byte `00`. Read everything again |
| When | Only after the person presses "Show macros" on that keyboard. Never on its own, never in a report, a log or `dcx` output without a flag |
| Worst case, reading | A password stored in the keyboard is shown on the screen, or lies in our copy on the disk. Proposal: text is hidden until "Show" is pressed, and the copy is a file that only this user can read and that is deleted when the change is confirmed |
| Worst case, writing | The cable is pulled halfway: no macro plays until our app writes the rest or the copy. If the computer is lost at that moment too, the old macros are gone. Typing is not affected |
| Stays closed | `10` |

## RongYuan (MonsGeek, Akko, Attack Shark, Ajazz)

**Verdict: needs the owner**, keyboards only, **slot 0 only**, and only the boards on which it was seen. A keyboard's macros take 64-byte reports; byte 7 is `FF` minus the sum of
bytes 0 to 6.

| | Older set | Newer set (magnetic) |
|---|---|---|
| Read | `8B slot page`, pages 0 to 3, 64 bytes each without a header | the same |
| Write | `16 slot page 38 last 00 00 check`, then 56 bytes | `0B slot page 38 last 00 00 check`, then 56 bytes |
| Bind | the key's four bytes `09 mode slot 00`; mode 0 so many times, 1 on and off, 2 while held | the same |
| Seen on real ones | SF (X86, slot 49), K8 (K86, slots 0, 19, 49, **played**), BY (Nia87, **played**, and the maker's program recorded), BK (X80) | PB (M1 V5 TMR), X6 (X65HE, **played**), HB (TK75 V5, slot 0), OF (FUN60 Ultra) |
| Does not work | KN: NJ81 with firmware `0513` ignores it and answers old data | |

**Format:** how often (2, low byte first); then `key, 80 if down + wait` for 1 to 127 ms, or `key, 80 or 00, wait (2)` for any other wait; `F0` to `F4` mouse buttons; `F9` pointer; four
`00` at the end. Mode 1 and 2 ignore the number.
**Limits.** 256 bytes a slot, but **write at most 4 pages, 224 bytes** (about 54 taps): see below. A wait is up to 65,535 ms. 50 slots by the maker's program; one real board
has 8 (BK L473).

**Why only slot 0**
- MA read in firmware 4.07 that `8B` jumps 512 bytes for each slot, while `0B` and playing jump 256 (`get_macro_stride_bug.txt` L7-L10). Then a reading of slot 1 shows slot 2, and odd slots
  cannot be read at all.
- That explains, without contradiction, HB ("slots 1 to 49 are gone when read back"), OF ("the write halves the number") and M6 ("reads at twice the
  distance"). **This is our conclusion, not a test.** PB's firmware (V501) uses 256 for both.
- Where it is so, a "copy" of slot 1 would be slot 2, and putting it back would damage slot 1. We cannot tell which firmware it is without writing.
- Slot 0 is the same in both. The price: **one macro for each keyboard**. And slot 0 is seldom empty: four boards of owners hold the maker's test there (types "abc " five times; SF issues 59, 169,
  174, 176).

**If it stops halfway.** The keyboard collects the pages in its working memory and stores them when a page has "last" = 1 (PB L212-L215, MA). A stop before that changes nothing. A stop during
the storing can hit the 2 KB block, which holds slots 0 to 7.

**Known harm**
- **Slot too high.** MA: from 56 on, pictures and then the calibration are erased; new calibration by hand is needed (`oob_hazards.txt` L72-L88). PB: from 64 on (L216-L217). Two separate
  readings of two firmwares.
- **Page too high:** from 10 on it writes over the working memory (MA L23-L34).
- **Fifth page.** Five pages of 56 are 280 bytes, 24 more than a slot. BY lost 30 bytes of a stored picture that way (`macro-protocol.md` L33-L35). With four pages it cannot happen (X6 L289).
- **Reading too early.** 0.2 s after the write the keyboard dropped off the USB port, the repair failed, and slot 0 was empty although slot 1 had been written; after 1 s it still gave old
  data; 2 s was good (BY `macro-write-pacing-20260926.md` L30-L47).
- BK asked for slot 99, got an answer, and nearly wrote to it (L286-L296): **the keyboard does not refuse a wrong number.**

**RongYuan mice: closed.** `16 slot page length last` and `96 slot page`, 20 slots, IX on one real mouse; LS (lucasbrito-wdt/attack-shark-configurator `0d4bd653`, `family-c.md` L343) has the same from the maker's program. *Opens:* a second real mouse
on which `16` was read back with `96`. Attack Shark's X11 is another family: its macros (`09`) cannot be read back at all.

**For the owner: `0B` (newer set) and `16` (older set), slot 0**

| | |
|---|---|
| What we would send | `0B 00 page 38 last 00 00 check` or `16 00 page ...`, page 0 to 3, 56 bytes. The slot is a fixed `00` in the code, not a value that something could change |
| Which boards | K86, Nia87, X86, X80 (older); M1 V5 TMR V501, X65HE 3.09, TK75 V5 V505, FUN60 Ultra v306 (newer). For a yes without conditions I would take the five on which slot 0 was written and read back or a macro was played: K86, Nia87, X65HE, TK75 V5, FUN60 Ultra. All others: not offered |
| Order | Read slot 0 twice, equal. Refuse if a key already plays it, unless the person agrees to replace it. Keep the copy. Write. Wait 2 s. Read back. Then bind the key |
| Trap | On older boards `0B` and on newer ones `16` is not the macro command. The guard must tie each to its set |
| Worst case | The cable is pulled in the split second of storing: slots 0 to 7 may be lost, and seven of them we could not have copied safely on some firmware. The keyboard keeps typing. If our guard were wrong and sent a high slot, the magnetic keys would need a new calibration |

## SteelSeries

**Verdict: closed.** None of these commands is on `NEVER_SENT` by name; they are simply not on the list of what may be sent.

| | |
|---|---|
| Who has it | Apex 7, Apex Pro and Apex 9 keyboards; by GG `README.md` L186-L188 also the Prime mice, without details. Rival 500, 600, 700: only a wish (rivalcfg issue 171) |
| Read | Apex Pro TKL 2023: `B7 offset(2) count(2)`, 2,400 steps of 4 bytes, in the working memory (SG `firmware-notes.md` L230-L234). Apex 7: inside the whole profile |
| Write | `37 offset(2) count(2) data` (2023); on the Apex 7 the whole profile, 40,960 bytes in 122 messages, with a checksum (AK `README.md` L215-L217) |
| Bind | `71` and a position in the key's bytes |
| Format | `77`, way of playing, number of steps (2), 4 more bytes, then steps of 4 bytes: `02 key page down`, `04 00 ms(2)`, `00` mouse button, `01` wheel |
| Sources | The description has **one origin, the maker's program** (SG by reading it, GG by reading it). They disagree on the position in the binding: number of the macro times 7 (SG L244) or place divided by 4 (GG `macros.go` L24). SG could not take apart some real macro blocks and does not know where macros after the fifth are (L350-L351) |
| Old content back | The Apex 7's profiles came back byte for byte (AK, all five slots). For `37` nobody shows it |
| Stops halfway | Apex 7: the profile fails its checksum and is refused until it is written again; AK repaired one that way |
| Harm | `37` first resets the keyboard's own recorder, and the keyboard may store the whole profile by itself afterwards (SG L214-L224). SG, AK, OG and MD all refuse to make a macro |

*Opens:* on an Apex 7 or Apex Pro TKL 2023, one short macro made in GG and bound to one key, with the profile before and after, from **two** people; for `37` also a reading with `B7` after
unplugging.

## Corsair, hardware mode only

**Verdict: closed.**

| | |
|---|---|
| Newer ones ("Bragi") | Macros exist (recorded with Fn+M on a K65 PLUS, stored by iCUE on a K100), but no public project can write or read them; HC looked through ckb-next, OpenLinkHub and OpenRGB (`onboard-hardware-mode.md` L35-L38, L299-L303). We found nothing either |
| What the others call macros | Software mode: the program plays them. `01 03` stays closed ([unblock.md](unblock.md)) |
| Memory commands | `0D 00`, `06 00`, `07 00`, `05 01` are on `NEVER_SENT`. There is nothing to propose: nobody knows what to write |
| K90 (1B02), K40 (1B0E) | USB control requests 16 (bindings), 18 (data), 22 (keys), for profiles 1 to 3 (CU `CorsairDevice.h` L104-L110, `.cpp` L95-L189). Steps `84 key down`, `87 ms(2)`, `86` end and how often. **There is no request to read them**, a write replaces a whole profile in three parts, and it fails when it is too fast. One source |

*Opens:* a USB recording of iCUE storing one hardware macro on a Bragi mouse or keyboard, and one of iCUE reading it.

## Public USB recordings

| Family | Found |
|---|---|
| Logitech | Memory of a real G Pro Wireless after G HUB stored a macro (GL `docs/macros-plan.md` L35, and `docs/reports/`); 20 transcripts of real devices (PH `crates/perihub-core/tests/fixtures/transcripts/`) |
| Razer | None public with a macro. OR and QD say that they recorded; the files are not there. OS has recordings, without macros (`captures/README.md` L39). Answers to `06:8E` are in the issues of FN and SB |
| RongYuan | The maker's program storing "ab", as bytes in the text (BY `macro-write-pacing-20260926.md` L14-L17); answers of real boards to `8B` for slot 0 in SF's issues |
| Attack Shark X11 (another family) | Real `pcapng` files: blak0p/attack-shark-linux `fdfd719d`, `captures/0x09-macro/` |
| VIA, SteelSeries, Corsair | None with a macro |

## Where was looked

GitHub code, issues and pull requests by bytes, function names and product ids, in English; further searches in Chinese, Japanese, German and Russian for Razer, Logitech, RongYuan and VIA, and in Chinese for
SteelSeries. They found no further source with a real device. About 90 public repositories were cloned and read, none was run. Issue and pull request texts came through the search; **the comments under them were not read.**

**Refused by the network, not worked around:** gitee.com, lore.kernel.org, reddit, grep.app, sourcegraph, searchcode. GitHub's own pages and the interface for other people's
repositories answer 403; codeberg.org answered 429 (too many requests).

## Recommended order

1. **Logitech.** Most real evidence, nothing old is touched, and we already have the reading, writing, checksum, copy and read-back. New: finding a free sector, and the steps. First the G502 HERO and the G502
   LIGHTSPEED, the others as "not tried".
2. **Razer.** The next best: new numbers, clear limits, the mouse says itself whether it can. Models with two sources: Basilisk V3 and Naga V2 Pro. Then Basilisk V3 Pro as "not tried": **the owner has one.** Good
   first step without any risk: ask it `06:8E`, `06:80` and `06:8B`. Without `06:03` it can be built too, but a failed try then stays in the mouse, so I advise to decide that first.
3. **VIA, version 12 and later.** Technically the simplest, and the way back is complete. It waits for the page that hides text and for the decision on the copy on the disk.
4. **RongYuan, slot 0, five boards.** One macro for each keyboard, and the highest price of a mistake. Only if people ask for it.
5. **Nothing** for Vial, RongYuan mice, SteelSeries and Corsair until the records named above exist.

**What the owner decided (2026-12-25):** 1 and 2 are allowed, for mice, and built; an own macro that no button plays may be emptied on a Logitech mouse too. 3 and 4 are not
built. What the app does is in [input-id-audit.md](../input-id-audit.md).

**What the owner was asked**

| # | Question | Advice |
|---|---|---|
| 1 | Logitech: may macros be written into empty sectors, although our text says "never"? | yes |
| 2 | Razer: may `06:03` delete a macro that our app made itself? | yes; `06:0A` and `06:0C` stay closed |
| 3 | VIA 12 and later: may the app read (`0E`) and write (`0F`) macros, after a press on "Show macros"? | yes, with hidden text; `10` stays closed |
| 4 | RongYuan: may slot 0 be written on the five boards? | not now |

**The same for every family**
- The macro first, then read it back, then the button. Never the other way round.
- Something that could not be read counts as used.
- Every key that goes down must come up inside the macro. A Logitech mouse does not let go by itself (LR 1919).
- The page says that the maker's program may write over our macro, and that some games forbid macros.

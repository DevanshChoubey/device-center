# What keys and buttons do: changing, keeping, putting back

Research for `dc_protocol::input::keys`. Read on 2026-12-23 from clones at the commits in the links. Facts only, in our
words. Nothing was sent to a device by us.

## In short

| Device | Read | Change and put back |
|---|---|---|
| Razer Basilisk V3 Pro (00AA, 00AB) | 13 buttons | wheel click, back, forward, thumb, both tilts, DPI |
| Razer Basilisk V3 Pro 35K (00CC, 00CD) | 13 | wheel click, back, forward, thumb, both tilts |
| Razer Naga Pro (008F, 0090) | 30 | wheel click, both tilts, all plates |
| Razer Naga V2 Pro (00A7, 00A8) | 30 | wheel click, both tilts, all plates |
| Razer Naga V3 Pro (00E7, 00E8) | 33 | wheel click, both tilts, the 12-button plate |
| Razer Naga V2 HyperSpeed (00B4) | 21 | both tilts, the two buttons at the left button |
| Razer Viper V3 Pro (00C0, 00C1) | 8 | wheel click, back, forward |
| The other Razer mice whose buttons the maker's list knows, "Other Razer mice" below | all but a few | what two sources agree on |
| Razer DeathAdder V4 Pro (00BE, 00BF), Naga Trinity (0067) | all | no: seen not to work |
| 126 newer RongYuan keyboards (MonsGeek, Akko, Attack Shark, EPOMAKER, AJAZZ and others), on their cable | keys; press depth on 120 of them, firmware 3.00 to 5.FF | every key but Fn; press depth |
| 32 older RongYuan keyboards, on their cable | keys | every key but Fn |
| Keychron and Lemokey keyboards with magnetic keys, 175 pairs of USB ids, on their cable | keys as every VIA keyboard; press depth, rapid trigger, last key wins and stays on, version 4 of their protocol | the same; `docs/input-id-audit.md`, "Magnetic keys of Keychron and Lemokey" |
| Razer Huntsman V3 Pro family with analog keys, eight models (`razer/hall.rs`) | what the keys do now; press depth, rapid trigger, one pair | the last three, only in what the keyboard does now, which it forgets; `docs/input-id-audit.md`, "Analog keys of the Razer Huntsman V3 Pro" |
| Mice on RongYuan hardware | no | no: `50`, which sets a button, is on the list of what is never sent (`docs/input-id-audit.md`) |
| Razer Huntsman V2 (026C) | 104 keys | every key but Fn |
| Razer BlackWidow V4 Pro 75% (02B3), on its cable | 79 keys | those 79; Fn and left Win have no known number |
| Razer Huntsman Mini (0257), BlackWidow V3 Pro (025A), BlackWidow V3 Mini HyperSpeed (0258, 0271), DeathStalker V2 Pro (0292, 0290) and its Tenkeyless (0298, 0296), BlackWidow V4 Tenkeyless HyperSpeed (02D7, 02D5), V4 Low-profile Tenkeyless HyperSpeed (02D4, 02D2), V4 Low-profile HyperSpeed (02C9) | the keys in the maker's list | every key but Fn |
| Everything else | no | no |

On every mouse the two main buttons and the wheel's steps are never written. Only the normal layer is written.

**The rule** is in `docs/input-id-audit.md`, "When something can be changed" (2026-12-24): two sources that do not depend on each other agree
on the command and on the number of the button or key, for the model or for a family it demonstrably belongs to. When nobody was seen to do
it on that model, the page and `dcx` say so. **For a depth** of a keyboard: two projects send that command and read it back on
real keyboards, one of them on that very model.

**The rule for a key or a depth** of a keyboard, since 2026-12-24. Two projects that do not depend on each other send that command to keyboards
of that command set. Where a key is needs two sources too; the keyboard's own map can be one of them ("Where the keys are"). Models: `rongyuan-models.md`.

MonsGeek and Akko keyboards are reached only on their cable, and only when their id is in our list of models. Razer keyboards also by receiver.

## Razer Basilisk V3 Pro

Sources. **OS** gh123man/OpenSnek (Apache-2.0): its own probes on 1532:00AB. **BH** bhattyash32/razer-basilisk-v3-pro
(no licence: facts only): write and read-back on the receiver, 2026-12-05. **FD** freddirty/basilisk-profiler
(GPL-2.0): USB capture of the maker's app writing to a V3 Pro on a Mouse Dock Pro (1532:00A4), 2026-11-01. **QD**
geezmolycos/razerqdhid (MIT): captures on the wired Basilisk V3. BH took the layout from QD and then tried it. FD made
its own capture. OS and FD do not name each other. So FD and BH, or FD and OS, are two sources.

### Commands

| Command | What | Arguments | Sources, all on a real V3 Pro |
|---|---|---|---|
| `02/8C` | what a button does | profile, button, layer, 7 zeros | [OS USB_PROTOCOL.md:195-208](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L195-L208), [BH PHASE3.md:42-77](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md?plain=1#L42-L77) |
| `02/0C` | set it | profile, button, layer, function, length, 5 bytes | [BH PHASE3.md:81-95](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md?plain=1#L81-L95), FD capture [session2_cmds.txt](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/data/session2/session2_cmds.txt#L106-L191), [OS USB_PROTOCOL.md:195-208](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L195-L208) |
| `05/84` | stored profile in use | none | [OS USB_PROTOCOL.md:630-641](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L630-L641), [FD basilisk-v3-pro-protocol.md:131-132](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md?plain=1#L131-L132) |

- **Profile.** 0 is what the mouse does now, not stored. 1 to 5 are stored in flash. Writing the stored profile in use
  changes 0 as well; writing 0 does not change the stored one ([BH PHASE3.md:87-95](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md?plain=1#L87-L95); the same on the 35K,
  [OS USB_PROTOCOL.md:300-312](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L300-L312)). Writing a stored profile that is not in use changes nothing you can feel
  ([FD basilisk-v3-pro-protocol.md:127-132](https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/basilisk-v3-pro-protocol.md?plain=1#L127-L132)).
- **Layer.** 0 is normal, 1 is while a layer button is held.
- **Answer.** Profile and button come back. The third byte is **not** the layer that was asked: it is a mark of the
  button, with an unknown meaning ([BH PHASE3.md:48-52](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md?plain=1#L48-L52)). OS warns of answers that belong to an earlier question
  ([OS USB_PROTOCOL.md:276](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L276)).
- **Functions seen written to a V3 Pro** (FD capture): `00 00` off; `01 01 n` mouse button (3, 4, 5, 9); `02 02 m k`
  key; `06 01 06` and `06 01 01` DPI; `06 05 05 X X Y Y` another DPI while held; `07 01 04` next profile;
  `0A 02 hi lo` media; `0E 03 68/69 00 14` wheel tilt. The other mouse buttons (1, 2, 10) were read on a real one
  ([BH PHASE3.md:54-68](https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md?plain=1#L54-L68)). Key and media numbers are those of the USB HID usage tables.
- **Kept after a power cycle:** yes, as KL (below) saw on a V3 Pro. Profile 0 is lost (BH).

### Buttons

| Number | Button | Written to a V3 Pro by | Here |
|---|---|---|---|
| 03, 04, 05 | wheel click, back, forward | FD, OS | changed |
| 0F | thumb button | FD, OS | changed |
| 34 | wheel tilt left | FD, BH, OS | changed |
| 35 | wheel tilt right | FD, OS | changed |
| 60 | DPI button | FD, OS (its app offers it) | changed |
| 01, 02, 09, 0A | left, right, wheel up, wheel down | OS; FD and BH leave the left one out on purpose | read only, on every mouse |
| 0E | profile button (BH, FD) or wheel mode (OS) | FD | read only: sources disagree |
| 6A | wheel mode (BH, FD) or profile button (OS) | FD; OS saw the mouse stop answering after some writes ([OS USB_PROTOCOL.md:285](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L285)) | read only |

### What can go wrong, and what the code does

| Danger | Rule |
|---|---|
| No left click is left | The left button is never written. A change is refused when afterwards no button among left, right, wheel click, back and forward has the left click. A restore gives a button its left click first and skips a write that would take the last one. |
| The old function is lost | A change needs a backup of the whole map. It is refused when the button's bytes, in the backup or now, are not in a form that was seen written. Macros and system keys are such forms. |
| The other profile is changed | `05/84` is asked first and again right before the write; it must be the profile of the backup. |
| A late answer is taken for another | Profile and button must match. All buttons of layer 0 are asked before layer 1. |
| The write is lost, or the mouse keeps another value | A write is sent once. Then the whole map and profile 0 are read and compared. Without that reading the result is "not confirmed". |
| Flash wears out | One change a second, 100 a day. The times are kept in the backup, so they survive a restart. No source gives the number of writes the flash takes: the limits are our choice. |
| A wrong number is sent | The dialog takes only buttons of the table of the mouse in hand. The guard, which sees only bytes, takes `02/0C` only for profiles 1 to 5, buttons that some table changes, layer 0, or layer 1 for a button of a mouse whose second layer is changed, and the listed forms. |

The limit and the backup hold as long as the caller stores the backup it was given back. `dc-protocol` does no I/O, so
it cannot check that.

### Left out, and what is missing

- **"Try it without saving"** (profile 0): BH showed that it works and is lost without power. It would spare the flash.
  Not built.
- **More forms.** `0E 01 68/69 00 14` was written back to a real Naga V2 HyperSpeed ([OM razer-testing.md:398-412](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/razer-testing.md?plain=1#L398-L412))
  and a Naga V2 Pro (OS); `0C 01 01` was written on the first and tried by hand (OM), and seen from the maker's app on a
  Viper V4 Pro ([FR razer_switch.py:267](https://github.com/JSa25/FreeRazer/blob/8d42e801ed4bae53157e712e410366264bc9812e/razer_switch.py#L267)); `02 01 00 k`, the makers' form of a key, was written back by OS (Naga Pro) and
  [NE ledger.toml:2078](https://github.com/worflor/neuron/blob/7adc2dab4a2333fbce7be6df2d57f1f00adbf86b/crates/neuron-core/protocol/ledger.toml#L2078) (Naga V2 Pro). Not taken: `06 01 05 X X Y Y`, the 35K's own thumb button, and
  `0E 01 09/0A 00 14`, the Naga Pro's own tilt: a button that still has it is shown and not changed.
- **The held layer** is changed since 2026-12-24 on the DeathAdder V2, V2 Pro, V3, V3 Pro and V3 HyperSpeed and the Basilisk V3 Pro, and since 2026-12-25 on most others, but not on most Vipers ([why](../../input-id-audit.md)): four projects wrote it to real mice, two
  of them to one of these (a Viper V3 Pro, a DeathAdder V3 Pro); the others say that nobody has tried it. Sources: [popular-mice.md](../../popular-mice.md). On every other mouse it is read, kept and never written; a Viper Mini
  does not answer for it. The button that holds it, `0C 01 01`, is written in both layers, as MV does; when it does something else again, what it did in the second layer goes back too. No source asked a mouse
  what it does *now* in that layer, so that is not compared, only what is stored.
- **What a button does to the mouse itself** can be chosen on every mouse whose buttons are changed: `06 01 01`, `02`, `06`, `06 05 05 X X Y Y` with 100 to 6400 DPI, `0E 01 68/69 00 14`, and `0C 01 01` where the held layer is changed.
- **Selecting a profile** (`05/04`) is a setting since 2026-12-23: `docs/input-id-audit.md`, "Profiles". After it all buttons are read again.
- **Creating, deleting, naming profiles** (`05/02`, `05/03`, `05/08`). A name written in part
  damaged a profile ([OS USB_PROTOCOL.md:738](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L738)). `05/02`, `05/03`, `05/08` and erasing the macros (`06/0A`) are on
  `NEVER_SENT`.
- **The maker's app running at the same time** can write the buttons again after us.

## Other Razer mice

The commands and forms are the same. Each model has its own table in `razer/buttons/tables.rs`. "Real" is what the source says it
did on that model.

| Mouse | Sources | Not changed, and why |
|---|---|---|
| Basilisk V3 Pro 35K | [SK README.md:11](https://github.com/shreyk273/basilisk-v3-pro-ctl/blob/8433475496d3fd418b6d4597f6ffc1c048ec2e87/README.md?plain=1#L11) (real, cable), [RZ PROTOCOL.md:175-240](https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md?plain=1#L175-L240) (real; writes with `02/0C`, reads with `02/8E`) | 60 and 6A: RZ calls 60 the free-spin button, SK the DPI button. 0E: as on the V3 Pro |
| Naga Pro | [RN PROTOCOL.md:166](https://github.com/Renari/naga-synapse/blob/75329d1f8452076c951751cb9c23ecc7fb9d32e3/PROTOCOL.md?plain=1#L166) (real), OS PARITY (real, a contributor) | DPI buttons 0B, 0C and the profile button: RN only |
| Naga V2 Pro | [RN PROTOCOL.md:80-103](https://github.com/Renari/naga-synapse/blob/75329d1f8452076c951751cb9c23ecc7fb9d32e3/PROTOCOL.md?plain=1#L80-L103) (real), NE (real: 4B by cable, 50 to 55 by receiver), [BM 2026-06-21-naga-button-remap-design.md:356-362](https://github.com/Bmwascher/razer-naga-companion/blob/7e7f69d857504d02e02ed9c1be2a9b2b0348304f/docs/superpowers/specs/2026-06-21-naga-button-remap-design.md?plain=1#L356-L362) (real: 40 to 4B and the wheel click, kept after a power cycle), OS (real, a contributor) | 60, 6D, 0E: OS keeps them read only |
| Naga V3 Pro | [SP PROTOCOL.md:46-65](https://github.com/darkside-dave/Serpentis/blob/5215dcd5d5f60aeeaa948435dc38841507833da0/docs/PROTOCOL.md?plain=1#L46-L65) (real), [OS README.md](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/captures/usb/2026-10-17-naga-v3-pro/README.md) (real), [BM 2026-08-19-naga-v3pro-dual-support-design.md:48-51](https://github.com/Bmwascher/razer-naga-companion/blob/7e7f69d857504d02e02ed9c1be2a9b2b0348304f/docs/superpowers/specs/2026-08-19-naga-v3pro-dual-support-design.md?plain=1#L48-L51) (real: 40 to 4B) | 39 is the pinky button for OS and the one behind the wheel for SP. The other plates and buttons: OS only |
| Naga V2 HyperSpeed | [ON onboard-verification-2026-09-11.md](https://github.com/Zer0codestuff/OpenNaga/blob/10d1a953ca49832fbeda74b55a9c78266c0959d6/Documentation/onboard-verification-2026-09-11.md), OM, FN, [OS README.md](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/captures/usb/2026-12-07-naga-v2-hyperspeed/README.md) (all real) | Side buttons: with transaction id 1F, OS saw them change only after a power cycle, OM and ON at once. Wheel click: no source says that it wrote it |
| Viper V3 Pro | FN (real, both ids), [OM devices.ts:471-476](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/razer/devices.ts#L471-L476) (real, both ids) | DPI button: FN only |
- **More on the V3 Pro.** [KL protocol.md:60-103](https://github.com/kev-landry/basilisk-configurator/blob/2bb8b3c81a201465e2b888bafa46b6cbb05ad9ae/docs/protocol.md?plain=1#L60-L103) (real, 00AB; kept after a power cycle) and FN (real, 00AA) agree with FD and BH on 60, 6A
  and 0E. OS still saw the mouse stop answering after writes to 6A, so 6A and 0E stay read only.

### The mice added on 2026-12-24

More sources. **RT** [Couiz/rztray](https://github.com/Couiz/rztray/tree/6518c4db9ba1) (MIT): the buttons of each model with their numbers, from the maker's own product
files (`crates/rzproto/src/catalog/gen/mice.rs`), and written by its author to a real Viper V4 Pro. **SC** asavs/snakecharmer f3155720: a real
DeathAdder V3. **DE** aknahin/mac-razer-deathadder-essential-fix 96a32f33 and FlintyLemming's driver 1371a6fd: a real DeathAdder Essential. **BB**
MelmacAlpha/basilisk-bridge e19e6258: a real Basilisk V2. **DP** AllGutterNoBarlic 2d9e2acd and thoikochoidau 3272a812: a real DeathAdder V2 Pro. **DX**
unexpectedai29 c91980f7: a real DeathAdder V2 X HyperSpeed. **BP** DhanwanthParameswar 13df8af3: a real Basilisk V4 Pro. **CT** cepheiden 949bcd96: a real Naga
Trinity. FN, FR, OM, OS, RC and JR as above.

**Why they are one family.** Every one of them has the same commands, `02/8C` and `02/0C`, in the maker's files (RT). The numbers mean the same
button on every Razer mouse that somebody read: 03 wheel click, 04 back, 05 forward, 0B and 0C the two DPI buttons (FN on a Basilisk V2), 0F thumb,
34 and 35 the wheel tilt (FD), 06 and 07 the right side (FN on a Viper 8KHz), 40 to 4B the side buttons of a Naga (OM, OS), 60 the one DPI button (FN,
RC, OM). So a button is changed when RT gives it to that model, and its number was read or written on a real one of the family.

| Mouse | Changed beside the wheel click | Seen changed on it by | Not changed, and why |
|---|---|---|---|
| Viper V2 Pro (00A5, 00A6), Viper V3 Pro SE (00DE, 00DF) | back, forward, DPI | FN | |
| Viper Mini SE (009E, 009F) | the same | RC (receiver) | |
| Pro Click V2 Vertical (00C7, 00C8) | the same | FN (receiver) | |
| Viper V3 HyperSpeed (00B8) | the same | OM | |
| Viper V4 Pro (00E5, 00E6) | the same | RT, FR | |
| Viper Mini (008A) | the same | OM | |
| DeathAdder V3 (00B2) | the same | SC (back, forward, wheel click) | |
| DeathAdder V2 Mini (008C), DeathAdder V3 Pro (00B6, 00B7, 00C2, 00C3), DeathAdder V3 HyperSpeed (00C4, 00C5), Cobra (00A3), Basilisk X HyperSpeed (0083), Orochi V2 (0094, 00E0), Pro Click V2 (00D0, 00D1) | the same | nobody | |
| Viper 8KHz (0091) | back, forward, both on the right side, DPI | FN | |
| Viper Ultimate (007A, 007B) | the same | M (back and forward) | |
| Viper (0078) | the same | nobody | |
| DeathAdder V2 Pro (007C, 007D) | back, forward, DPI up and down | FR, DP (receiver) | |
| DeathAdder V2 X HyperSpeed (009C) | the same | DX | |
| DeathAdder V2 (0084), Mamba Wireless (0072, 0073) | the same | nobody | |
| DeathAdder Essential (0098) | back, forward | DE | |
| Cobra Pro (00AF, 00B0), Cobra HyperSpeed (00DA, 00DB) | back, forward | nobody over USB | |
| Basilisk V2 (0085) | back, forward, thumb, both tilts, DPI up and down | FN, BB | 0E, the profile button: sources differ |
| Basilisk Ultimate (0086, 0088) | the same | nobody | |
| Basilisk (0064) | back, forward, thumb, DPI up and down | nobody | |
| Basilisk Essential (0065) | back, forward, thumb, one DPI button | nobody | |
| Basilisk V3 (0099) | back, forward, thumb, both tilts, DPI | FN, QD | |
| Basilisk V3 35K (00CB) | back, forward, thumb, both tilts | OS | 60 and 6A: sources differ which is which |
| Basilisk V3 Pro 35K Phantom Green (00D6, 00D7) | the same | nobody over USB | the same |
| Basilisk V3 X HyperSpeed (00B9) | back, forward, DPI | OS | 39, the thumb button: OS only |
| Basilisk Mobile (00D3, 00D4) | back, forward, both tilts | OS (cable) | 80: OS only |
| Basilisk V4 HyperSpeed (00EA) | back, forward, front side, thumb, both tilts | OS | 0E: sources differ |
| Basilisk V4 Pro (00E2, 00E3) | the same, and DPI | OM, BP | |
| Naga Chroma (0053) | back, forward, both tilts, DPI, 12 side buttons | nobody | |
| Naga Hex V2 (0050) | both tilts, 6 side buttons | nobody | |
| Naga Left Handed Edition (008D) | both tilts, DPI up and down, 12 side buttons | nobody | |
| Lancehead (0059, 005A), Tournament Edition (0060), Wireless (006F, 0070) | back, forward, both on the right side, DPI up and down | nobody | |
| Mamba Tournament Edition (0046), Mamba Elite (006C) | back, forward, both tilts, DPI up and down | nobody | |
| Atheris (0062) | back, forward, one DPI button (0B) | nobody | |
| Pro Click (0077, 0080) | back, forward, both tilts, DPI | nobody | |
| Pro Click Mini (009A) | back, forward, both tilts | nobody | |

- **Which profile.** Mice with one stored profile refuse `05/84` and `05/81` (FN `FEATURES.md` L355, on a Viper V3 Pro). RT says which models can store more
  than one. So: the mouse is asked. If it says a number, that is used. If it refuses, a model with one by RT uses profile 1; one with
  several is asked for its list, and only a list with profile 1 alone settles it. Otherwise the page shows what the mouse does now (profile 0), nothing can
  be changed, and it says why.
- **A mouse that is not what we think.** On a model nobody tried, a button the mouse refuses twice is left out. When it refuses the first
  button, or no button has the left click, nothing is shown.
- **The transaction id** is the one of the battery question. The DeathAdder V2 Pro is asked with 1F, as FR and DP did.
- **More forms:** the wheel tilt as a mouse button, `01 01 68` and `01 01 69` (RT, OM).

### Razer mice that stay as they are

| Device | Why |
|---|---|
| DeathAdder V4 Pro (00BE, 00BF) | **Known not to work.** [JR buttons.go:105-120](https://github.com/JohnsonRan/OpenSynapse/blob/a7986f14475cb7338a0047955fa605b3a1634f9c/internal/razer/buttons.go#L105-L120), real: a change stored in profile 1 is accepted and **has no effect**, only profile 0 works, which is lost without power. Read only |
| Naga Trinity (0067) | **Known not to work.** CT: a change of slot 1 alone is accepted and dropped; it needs slot 2 and then slot 1, in one source. Read only |
| DeathAdder Elite (005C) | the maker's list stores no buttons for it, and SC says the maker's app does it in the computer |
| DeathAdder Essential of 2018 and White Edition (006E, 0071), Abyssus Essential (006B) | the maker's list stores no buttons for them |
| Naga Epic (001F), Mamba 2012 (0024, 0025), Ouroboros (0032), Taipan (0034), Orochi 2013 (0039), Naga Epic Chroma (003E, 003F), Naga 2014 (0040), DeathAdder Chroma (0043), Mamba Chroma (0044, 0045), Diamondback Chroma (004C), DeathAdder 2000 (004F) | no source names their buttons |
| HyperPolling dongle (00B3) | the mouse on it answers, and it does not say which |

## Razer keyboards

Sources. **RP** [xp3z41x/OpenRazerProfiler](https://github.com/xp3z41x/OpenRazerProfiler/blob/d7ac6710d7df47a797f02c4b48ebe02619ad6394/docs/PROTOCOLO.md): a Huntsman V2, 1532:026C, firmware 1.00, each command marked with how it was
checked. **UN** [justinthevoid/uncoil](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md?plain=1#L243-L304): a BlackWidow V4 Pro 75%, 1532:02B3. **TS** Jenari-Dev/tsuba: a BlackWidow V4 Pro, 1532:028D.
They do not name each other.

| Command | What | Sources |
|---|---|---|
| `02/8D` | what a key does: profile, key, layer | [RP line 70](https://github.com/xp3z41x/OpenRazerProfiler/blob/d7ac6710d7df47a797f02c4b48ebe02619ad6394/docs/PROTOCOLO.md?plain=1#L70), [UN line 253](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md?plain=1#L253), TS |
| `02/0D` | set it: profile, key, layer, function, length, 5 bytes | the same; written and read back by all three |
| `05/84` | stored profile in use | RP line 62: seen to follow a change. UN: 1, on a keyboard with one profile |

- The functions are those of the mice. New: Fn is `11 01`; a modifier can be a mask (`02 02 01 00`) or a key (`02 02 00 E0`), and
  both work (RP). We write the mask and keep the other form when it is in the backup.
- **How many bytes are announced:** 10 for the Huntsman V2 (RP), 80 for the BlackWidow (UN). Each gets what was tried on it.
- **Where the keys are.** The numbers are those of the first PC keyboards. RP read all 104 from the keyboard's own map; UN's list
  of the maker's names has the same number for each, and all 79 of the BlackWidow are among them. Compared by a script.
- **Weaker point.** UN wrote to the BlackWidow in its Fn layer and only read the normal one, which we write. The report differs in
  that one byte, and RP and TS wrote the normal layer of theirs.
- **The keyboards added on 2026-12-24** (0257, 0258, 0271, 025A, 0292, 0290, 0298, 0296, 02C9, 02D4, 02D2, 02D7, 02D5). Their keys and numbers are from RT, the maker's
  product files, which has the same two commands for all of them. Its list for the 02B3 is equal to ours, all 79 keys, which came from UN. RT's author changed keys on a real
  **025A**. On a **02D2** an owner's report to [secbird](https://github.com/infinityInfinite/secbird) 9353e237 (#133) read the key table with `02/8D`; nobody was seen to change it
  there. On the others nobody was seen to change a key, and the page says so. The family: one command and one
  numbering in the maker's files, and four real keyboards of it (026C, 02B3, 028D, 025A) by four separate projects.
- **How many bytes** the new ones announce: 10, as RT and RP do; 80 on the V4 ones, as UN.
- **By receiver** the transaction id is 9F (O, RT), by cable 1F.
- As on the other keyboards: Fn is never written, the keyboard's own map must agree with our table, no macro and no mouse button.
  Of the stored profile in use only the normal layer is read, kept and changed, but for the next point.
- **What a key does while Fn is held** (since 2026-12-28): the third byte is 1. On the **02B3**: UN changed Fn and P of a real one, `02/0D 01 1A 01 02 02 00 46`, read it back and has the
  way back, `02 02 00 00` (46055f5e, `docs/PROTOCOL.md` L275 and L322-L328, `tools/reference/obm_set_fnp.py`). On the **026C**: RP read both layers and wrote them back with this
  command on a real one (d7ac6710, `docs/PROTOCOLO.md` L68-L70), and did not try its page for Fn (L135). On the **025A**: RT's author has a real one and their app has both layers
  (6518c4db, `docs/protocol.md` 3.7); no line says that the second was read or written there, so it stays closed (the coordinator, 2026-12-28). On the 026C the page says that nobody is known to have tried it. **Not** on the others: only RT's list
  has it for them. A key code of nothing (`02 02 00 00`) is shown as "nothing" and can go back. Functions of the firmware (`11 ..`), such as the light keys, cannot go back and stay.
  A copy made before this has only the normal layer; the next reading adds the second, unless another copy of such a keyboard says something else.

### Razer keyboards that stay as they are

| Device | Why |
|---|---|
| Cynosa Chroma (022A), Cynosa Lite (023F), Ornata V3 (028F, 02A1), V3 X (02A2), V3 Tenkeyless (02A3) | the maker's list stores no keys for them; an owner's Ornata V3 X refused the command (secbird) |
| Tartarus Pro (0244) | the same; an owner's change did not work (secbird). Its analog keys have another command |
| BlackWidow V4 Pro (028D) | [tsuba STATUS.md:24-26](https://github.com/Jenari-Dev/tsuba/blob/9f3e38a44157f0a454bd6e8225c6905daef580d8/docs/STATUS.md?plain=1#L13-L26) changed keys on a real one, but the model is not in our list: its interface needs its own evidence there |
| Huntsman V3 Pro and other analog keyboards | what their keys do is only shown; how deep they must go is changed (`docs/input-id-audit.md`, "Analog keys"). [OpenMouse razer-support.md](https://github.com/OpenMouse-Project/keyboard-protocol/blob/93160d9/docs/razer-support.md?plain=1): another command, `02/12`, which also carries the depth; "no Razer keyboard has been exercised" |

## MonsGeek, Akko and other RongYuan keyboards

Sources: **OF** inarisound/OpenFun60 (MIT), written and read back on a FUN60 Ultra, id 2307, firmware v306. **SF**
dniminenn/sharkfin (GPL-3.0-or-later), marks what it saw on hardware. **EP** ravileal/epomaker-linux (MIT), an Epomaker
HE65 V2. **HB** GKihlstadius/hallboard (MIT), a Gamakay TK75 V5. **MA** echtzeit-solutions/monsgeek-akko-linux (facts only), a
MonsGeek M1 V5. **HJ** PashOK7/HallJoy: reads how deep each key is pressed, with logs of testers on many boards. **PB** [PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md) (GPL-3.0): a
MonsGeek M1 V5 TMR ISO, 38EE:0040, firmware 5.01; also read that firmware itself. All of them
started from the maker's software (`rongyuan-settings.md`).

### Read

| Command | What | Sources |
|---|---|---|
| `8F` | model id and firmware, always first | [SF PROTOCOL.md:168-170](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L168-L170), [OF PROTOCOL.md:26](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L26) |
| `84` | profile in use, 0 to 3 | [OF PROTOCOL.md:27](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L27), [SF PROTOCOL.md:414-425](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L414-L425) |
| `8A` profile FF page layer | 8 pages of 16 keys, 4 bytes a key | [OF PROTOCOL.md:35](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L35), [SF PROTOCOL.md:213-219](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L213-L219) (seen on hardware), [EP README.md:158](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L158) |
| `E5` table 1 page | table 0 press depth (4 pages), table 7 mode (2 pages); the others are named below | [OF PROTOCOL.md:70-80](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L70-L80), [SF PROTOCOL.md:648](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L648) |

- **A wrong layer byte in `8A` hung a keyboard**, an Epomaker HE65 V2 (3151:5030), until it was replugged, seen by ravileal ([EP README.md:158](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L158)). It was a
  length in the place of the layer, which goes from 0 to 3. The guard takes layer 0, and since 2026-12-27 layer 1, which has what a tap types: PB wrote and read it back on a real 4211
  ([PROTOCOLLO.md:157-163](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L157-L163)). Layers 2 and 3 are never asked for, and a length never
  stands there. It is asked for only on the models with second jobs and in a trial of one, and a keyboard that does not answer is asked nothing further about them.
- **Table FE of `E5` is how deep each key is pressed now.** That is what a person types. The guard refuses it.
- **Pages have no mark.** A busy keyboard gives the question back; an unknown question can give the old answer
  ([SF PROTOCOL.md:1299-1301](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L1299-L1301)). So `84` is asked before each page, with EE as its argument: OF uses that to
  tell an answer from an echo ([OF PROTOCOL.md:18](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L18)).
- **Unit of the depth**, by firmware: below 3.00 tenths of a millimetre, below 5.00 hundredths, from 5.00 halves of a
  hundredth ([SF PROTOCOL.md:640](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L640), HB on v505; hundredths seen by OF on v306). We read 3.00 to
  5.FF. A depth that is not a whole hundredth is left out, not rounded.
- **Limits:** 0.10 to 3.30 mm, what the maker's list has for 4211 ([PB line 107](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md?plain=1#L107)) and hallboard for all boards of this
  kind; to 3.40 mm for the FUN60 Ultra, from OF's reading of the maker's software. 0.10 mm was set and felt on two keyboards. 0, or more than 4 mm, is an error.
- **Rapid trigger** is bit 80 of table 7, one byte a key: `65, 7, 0, key, commit`, the byte at 8. Turned on and off on real keyboards by OF on a FUN60 Ultra
  ([PROTOCOL.md:70-80](https://github.com/inarisound/OpenFun60/blob/fb385b95b139ba57133b5ab3fd6e9c90542b6f17/docs/PROTOCOL.md?plain=1#L70-L80), [Keyboard.cs:214](https://github.com/inarisound/OpenFun60/blob/fb385b95b139ba57133b5ab3fd6e9c90542b6f17/src/Core/Keyboard.cs#L214), [Tools.cs:210](https://github.com/inarisound/OpenFun60/blob/fb385b95b139ba57133b5ab3fd6e9c90542b6f17/mcp/Tools.cs#L210)) and
  by HB on a TK75 V5: set for one key, read back and restored ([gui_real.py:92-104](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/tools/gui_real.py#L92-L104)). PB has the same table for the 4211 ([PROTOCOLLO.md:87](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md?plain=1#L87)).
  MA's second table (1 is rapid trigger, 5 is snap) contradicts its own text ([PROTOCOL.md:515-518](https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/docs/PROTOCOL.md?plain=1#L515-L518)). We write 00 or 80, and only to a key that does one thing.
- **How far a key moves for rapid trigger** is table 2 (down) and table 3 (up), two bytes a key in the unit of the depth: `65, 2 or 3, 0, key, commit`, the count from byte 8. Written and read back on real keyboards by OF on a FUN60 Ultra
  ([PROTOCOL.md:3 and 70-76](https://github.com/inarisound/OpenFun60/blob/fb385b95b139ba57133b5ab3fd6e9c90542b6f17/docs/PROTOCOL.md?plain=1#L70-L76)); HB's check script writes 0.15 and 0.25 mm to one key of a TK75 V5 and compares the first ([gui_real.py:92-104](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/tools/gui_real.py#L92-L104)). 0.01 to 2.00 mm in the maker's software by OF, HB and PB;
  we set 0.10 to 2.00 mm. With anything else rapid trigger is not turned on, so that a key that is let go always works again. The distances are written and read back first, and only then the mode.
- **A distance of 0** (2026-12-25). HB writes 0 for a key without rapid trigger and says that the maker's app does, too ([magnet.py:194 and 230-240](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L230-L240)); SF has the firmware take a step of 0 as 1 ([PROTOCOL.md:690](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L690)). So 0 is not a distance
  rapid trigger is turned on with, and it is put back only to a key that was seen to be without it. Any other number outside 0.01 to 2.00 mm stays: no source shows one being written.
- **Several keys at once, and the memory of the keyboard** (2026-12-27). A report with the store byte makes the firmware erase and write the whole block of the profile, whatever key it is about; one without it stays in the working memory,
  "unapplied and unsaved" ([SF PROTOCOL.md:700-714](https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L700-L714), from the firmware). PB says the same: only the last report of a group stores ([PROTOCOLLO.md:98](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L98)),
  and so does the maker's app by HB (`setMultiMagnetismInfo`, [magnet.py:228-290](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L228-L290)). So a change of many keys is one store for the depths, one for the modes and one for the distances. The maker also has a form for a
  whole table. We do not use it: its last bytes belong to the firmware ([OF PROTOCOL.md:136](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L136)).
- **Not known: whether a value that is not stored yet can be read.** So a round that was cut off is remembered on disk, the page says that the values may not be in effect, and the next change stores again.
- **Second jobs of a key** (2026-12-27). The low bits of table 7 say which one: 3 tap and hold, 4 stays on, 5 the same and pressed again and again, 7 the last of two keys wins (Snap Tap, SOCD). SF from three firmwares ([PROTOCOL.md:676-697](https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L676-L697)), HB from the
  maker's app ([magnet.py:371-401](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L371-L401)), OF ([PROTOCOL.md:70-86](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L70-L86)) and PB ([PROTOCOLLO.md:79-103](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L79-L103)) say the same. Table 9 has the place of the other key, 255 for none; table 5 how long a tap is, in 10 ms; layer 1 of the keys what a tap types. Layer 0 is what
  the key does while it is held.
- **On which models.** Four are named: 2949 with firmware 4.x (MA, [PROTOCOL.md:500-526](https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/docs/PROTOCOL.md?plain=1#L500-L526), 4.07), 2307 with 3.x (OF, on a real one, 3.06: stored and read back, and "nobody has confirmed the result by hand yet", [README.md:187](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/README.md?plain=1#L187)), 4211 with 5.x (PB, 5.01) and 2268
  with 3.x (SF, 3.09). For every other newer magnetic board only the maker's app, one class for all, says that it has them: these can be tried (`docs/try-it.md`), without "stays on".
- **The order.** The firmware turns the place in table 9 into a row and a column without asking whether there is such a key ([SF PROTOCOL.md:773-779](https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L773-L779)), and 255 stands there at first. So what belongs to a job is stored and read back first, and the mode after it; taken off, the mode goes first.
  The maker's app sends the modes first and stores all at the end.
- **What is refused:** a key that has a job already, as the first or the second; Fn; for a pair a key that types something else than what is printed on it, because no source says what the firmware does then; for the other two a key that types no key.
- **How a key is let go that stays on:** by the next press; held longer than 60 ticks it works as usual ([SF PROTOCOL.md:768-769](https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L768-L769), the firmware of the 2268 alone).
- **Several actions by how deep the key is (DKS, mode 2)** (2026-12-29), on two models only: 2949 with firmware 4.x (MA, [PROTOCOL.md:772-812](https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/docs/PROTOCOL.md?plain=1#L772-L812)) and 2268 with 3.x (SF, [PROTOCOL.md:735-756](https://github.com/dniminenn/sharkfin/blob/717b5fc3ddbe73aa04d1ce75c3608d7462f05b56/docs/PROTOCOL.md?plain=1#L735-L756),
  from the firmware). The first point is table 4 (two bytes a key, 0.5 to 2.5 mm in the maker's app), the second one the depth of the key, table 0. `65, 8` sets four bytes, one for each of the four layers of the keys, two bits for each moment from the lowest up: 0 nothing, 1 tap, 2 pressed until the
  next moment, 3 pressed past it; `E5, 0A` reads them, 128 of the first layer, then of the next. At the last moment every key is let go. HB packs them the same way and writes the layers first, the mode last ([magnet.py:118-131 and 437-446](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L118-L131)).
- **Where the readings differ on it.** SF: a travel of 320 counts is the second point when table 0 says more. HB: the maker's app shows a fixed bottom of 3.2 mm that cannot be set ([magnet.py:78](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L78)). So we set 3.2 mm at most, and no other model has it.
  A real keyboard would have to show: with table 0 at 1.00 mm and an action at the second point, whether that action comes at 1.0 or at 3.2 mm. PB calls the four blocks of `0A` the four moments and not the four keys; SF, MA, HB and OF have it the other way round, SF from the firmware.
- **A simpler form counts only when it does the same.** The keyboard knows for each moment only whether a key is pressed after it. What is asked for is refused when that would do something else on some way of the key, such as passing the second point twice; it comes back said with the fewest things. Tested for all 256 combinations against the
  engine of the 2268 as SF describes it.
- **What we keep to.** Layer 0, what the key itself types, is never written: its own key is the first of the four, or none of them, so three others are left. Everything of a job is stored and read back before the mode, and taken off the mode goes first; so it is never changed while it is in use. A byte that holds a key at the last moment is never sent. A key that is asked for alone always says 0.50 mm for table 4 (OF,
  [PROTOCOL.md:135](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L135)): the whole table is read.
- **Not known: what an M1 V5 TMR answers.** On a real one rapid trigger was refused on key 1 (2026-12-25, by cable, version 0.1.26), so a distance was 0 or more than 2.00 mm; that version did not say which. "Check my device" lists the mode and both counts of every key with the firmware since.
  Its report settles it.
- **The dead zone at the bottom** (2026-12-29) is table 6, two bytes a key in the unit of the depth: `65, 6, 0, key, commit`, the count from byte 8; `E5, 6` reads it. 0 to 1.00 mm, 0.30 as it comes. HB has it from the maker's app, function by function
  ([magnet.py:50-73](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L50-L73)), and OF ([PROTOCOL.md:79 and 107](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L79-L107), [Tools.cs:219](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/mcp/Tools.cs#L219)) and PB ([PROTOCOLLO.md:86 and 108](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L86-L108)) say the same. SF has it from the firmware of the 2268: table 6 is
  the bottom dead zone, and more than 3.40 mm becomes 0.30 ([PROTOCOL.md:681 and 712](https://github.com/dniminenn/sharkfin/blob/717b5fc3ddbe73aa04d1ce75c3608d7462f05b56/docs/PROTOCOL.md?plain=1#L681-L712)). Nobody says that they changed it on a real keyboard and felt it, so the app says that nobody is known to have tried it.
- **It never meets the number for letting go.** The maker's app keeps that number to 3.3 mm less the dead zone (HB, [magnet.py:70 and 174-175](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L174-L175)). We keep the dead zone to 3.3 mm less that number: with 2.80 mm, as it comes, to 0.50 mm. A key whose numbers already
  break this stays as it is.
- **Table 1** (the number for letting go) is read for that, and set only after a trial of the person (`docs/try-it.md`). OF says that its exact meaning is not known; hallboard's text counts it from
  the bottom, PB from the top. Table FB, the dead zone at the top, is read and set only in and after its own trial. One reading of the maker's app has two bytes a key there (MA, `docs/PROTOCOL.md` L370), three have one; so a table in which every second byte is 0 and some other is
  not is left alone. Where all of it is 0 nobody can tell before the change: if F's value then stands where it is with two bytes a key, it goes back to 0 there and counts as not taken.
- A keyboard that does not answer for the tables 1 and 6 is read and changed as before, without a dead zone.
- **Mouse buttons on a key** (2026-12-29), newer boards only: `1, 0`, 240 to 244 for left, right, middle, back and forward, then 0; `1, 0, 245` with 1 for a step of the wheel up and 255 for one down. Three readings have the buttons (OF `docs/PROTOCOL.md` L57, HB `tests/test_keys.py` L81-L82, PB
  `ui/PROTOCOLLO.md` L138), the last two the wheel. MA names the form without the numbers. Nobody is known to have tried one on a key.
- **Several keys at once** (2026-12-29), newer boards only: `0` and up to three numbers; Ctrl+Shift+Esc is `0, E0, E1, 29` (PB L137, OF L56). Two of them are held, one is typed. What a tap types stays one key with one held at most.

### Where the keys are

| Board | Places from | On a real one |
|---|---|---|
| 2307 FUN60 Ultra | [OF LayoutData.cs](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/src/Core/LayoutData.cs#L4-L66) and HJ, equal for all 61 keys | OF; [HJ RONGYUAN_MARS68_SK75_FUN60_2026-10-21.md:9-16](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/current/RONGYUAN_MARS68_SK75_FUN60_2026-10-21.md?plain=1#L9-L16) |
| 2352 FUN60 Ultra | OF ("as on 2307") and HJ, equal | [HJ FUN60_ULTRA_2352_2026-10-10.md](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/current/FUN60_ULTRA_2352_2026-10-10.md), a tester's third log |
| 2387 FUN60 Ultra | OF ("shifted") and HJ, equal | [HJ SUPPORTED_HARDWARE.md:65](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/SUPPORTED_HARDWARE.md?plain=1#L65) |
| 2949 M1 V5 TMR | MA `builtin.rs`, SF (firmware v410) and HJ, equal | MA; [HJ MONSGEEK_M1V5_TMR_LAG_2026-10-16.md:14-20](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/current/MONSGEEK_M1V5_TMR_LAG_2026-10-16.md?plain=1#L14-L20) |
| 3163 MOD68 HE | MA `device_matrices.json` (exact name) and HJ, equal but for Fn, which MA leaves empty | [HJ SUPPORTED_HARDWARE.md:163](https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/docs/SUPPORTED_HARDWARE.md?plain=1#L163) |

MA's table for 2307 differs in four places (right Alt, Fn, Menu, right Ctrl). It is marked there as a fallback by layout name; OF
and HJ, each with a real keyboard, agree against it.

For the models added later, every place was compared by a script: our table with each of the lists. All keys were equal.

| Board | Places from |
|---|---|
| 4211 | PB `ui/js/layout.js`, from the factory map in the flash of the real keyboard; HJ; ItsTatsuya/monsgeek-app. MA has another keyboard's map for it ("similar name"), wrong in 80 places |
| 2785, 2304 | MA (exact name for 2785), ItsTatsuya/monsgeek-app; HJ for 2785 |
| 2819 | MA (exact name), ItsTatsuya/monsgeek-app; enthru/monsgeek draws the same |
| 2924 | neotheman/ray68-studio, HJ, MA |
| 2704, 3417, 3518 | HJ, MA (exact name) |
| 3123 | MA (exact name) and yokyznt/yokeyz, both from the maker's software |
| 3013 | GhadiSaab/akko-air01-linux, checked against the map of the real one; MA (exact name) |
| 4010, 2403, 2744, 4258 | SF, from the map the owner's keyboard gave, laid over the maker's picture; the owner confirmed it. MA has the map of 3013 for 4010 |

**Models known from the maker's lists only.** For 134 models the places come from ItsTatsuya/monsgeek-app f3f15906
(`assets/monsgeek.json`, by model id) or MA (`data/device_matrices.json`), where MA found the model by its exact name or driver, or by the
layout the maker names for it. Both lists are the maker's: **one source**. The second is the map the keyboard itself gave when it was
first read, in its own memory, before we changed anything:

- three of four keys must have typed what is printed on them according to the list, or no key can be changed;
- a key that did not is read only, and the page says why. So one wrong place in a list closes that key and no other;
- the backup keeps that first map, so a key we changed later stays open.

A key the owner had changed before with another program is closed for that reason too. That is the price.

- Weaker are the models whose list goes by the layout name: 1395, 2270, 3640, 3656, 3773, 3779, 3782, 3785, 3791, 3800, 3815, 3820, 3951, 4049, 4341. Such a table was wrong in the
  bottom row for 2307 and 3951. The check of each key is what protects them.
- MA's tables by a similar name are not used. The one for 4211 is wrong in 80 places.
- Left out: the knob, media keys, second places of the same key and keys only Japanese keyboards have.
- Fn is known only from the first list. Where it is not known no key is called Fn; what Fn does is not something we write, so its place stays closed.

**The keyboard has the last word.** Before anything is written the dialog compares the keyboard's own map with our table: for the models of the tables above more
than half of the keys must still type what is printed on them. With a wrong table hardly one would.

### Who changed what on which model

On every other model nobody was seen to do it, and the page and `dcx` say so.

| Model | Keys (`0A`) | Depth (`65`, table 0) |
|---|---|---|
| 4211 | PB [lines 121 to 163](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md?plain=1#L121-L163): written, read back, put back, 5.01 | PB [traffic.rs:300-301](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/crates/m1c-web/src/traffic.rs#L300-L301): 1.0 mm is 200 |
| 2307 | OF [line 35](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L35), 3.06 | OF [lines 70 to 74](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L70-L74) |
| 2924 | [ray68-studio selftest.rs](https://github.com/neotheman/ray68-studio/blob/ca5f5fdea5d35b3fc225b814d8ff1954694e0443/src/selftest.rs#L111-L118): writes, compares, puts back; "tested on one RAY68", 5.03 | the same file, 0.25 mm |
| 2704 | [gauss COMPATIBILITY.md:12-27](https://github.com/ItzBrooksFTW/gauss/blob/29172065536d2d0f4ef4a152fc7a4ea2ea253a10/COMPATIBILITY.md?plain=1#L12-L27): "proven", 5.09 | the same |
| 3123 | [attackshark-r85he-linux README.md:55-63](https://github.com/TarikTopalovic/attackshark-r85he-linux/blob/0a57d2081844e601c3bac74883dc45d0498e766b/README.md?plain=1#L55-L63); yokeyz, tried on the same model, 5.11 | the same |
| 3163, 4010 | SF [devices.extra.json](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/app/src-tauri/data/devices.extra.json), `_evidence`: an owner's setup wrote a key, read it back, felt it and undid it | not tried |
| 2744, 4258 | the same; the firmware is not told | the same: Space to 0.1 mm, read back, felt, put back |
| 2403 | the same file: the owner's own tool wrote and read back, 3.03 | the same |
| 2785 | [fun60ctl README.md:13 and 181](https://github.com/parMaster/fun60ctl/blob/a904101f6626506fdcf1eae0c285484845e5931a/README.md?plain=1#L163-L181), 4.07 | not tried |
| 2819 | [enthru PROTOCOL.md:26-30](https://github.com/enthru/monsgeek/blob/d46f207f40e543174f3b2a1909a1d46bc5e7fdfb/PROTOCOL.md?plain=1#L26-L30), 5.08, **through its receiver only**: the same report, which the receiver passes on. The weakest of these | from the maker's software only |
| 3417 | EP, 4.09 | not tried |
| 3013 | [akko-air01-linux PROTOCOL.md:12-20](https://github.com/GhadiSaab/akko-air01-linux/blob/e70559dcde2ede541e36a1cd56afd39bff70ca5d/docs/PROTOCOL.md?plain=1#L12-L20), 1.10 | none |
| 3518 | not told | [he75-toolkit README.md:8-11](https://github.com/masternazz/he75-toolkit/blob/a057e151fec2f3e7a6127a5d370f0285decc7ccf/README.md?plain=1#L8-L11), 5.04 |
| 2304 | writes that changed nothing | [monsgeek-app README.md:108-109](https://github.com/ItsTatsuya/monsgeek-app/blob/f3f159067f6fbe56e9285219512ce60613190b2a/README.md?plain=1#L108-L109), 3.09 |

2505 (FUN60 PRO UK) had its depth changed too (SF), but only one list has its places.

### Change one key

`0A`, profile, key, 0, 0, store, layer, and the value from byte 8. Not answered. OF wrote and read it back on this model
([PROTOCOL.md:35](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L35)); EP did on another board of the same family, with the same bytes
([README.md:159](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L159)).

The guard takes this report only for a place that is a key, not Fn, on one of the keyboards we have a table for. It does not know which
keyboard is there, so the dialog asks once more right before each report: this model, this firmware, this key.

- **Screen, browser, mail, calculator, sleep and wake** (2026-12-29), newer boards only. The tables of the maker's web app have each of them: `3, 0` and the number on the consumer page, low byte first (screen brighter 6F, darker 70, browser 0223, mail 018A, calculator 0192),
  and `2, 0, 82` for sleep, `83` for wake ([protocol.js:669-689](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/js/protocol.js#L669-L689), [PROTOCOLLO.md:133-139](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L133-L139)). `2, 0, 81` switches the computer off and is never offered.

### Change one depth

`65`, 0 (the table), 0 (one key), key, store, and from byte 8 the depth, low byte first. Sources: the table above. Nothing else of
`65` is ever sent: not another table, not all keys at once. **The release point stays as it is.** SF's owners set only this table
and felt the change, with the release point at its factory value.

| Danger | Rule |
|---|---|
| The number means something else on another board | The dialog asks `8F` first, every time, and goes on only for the model of the backup, with a firmware whose unit is known (3.00 to 5.FF) |
| Our table is wrong, or the maker moved keys | The keyboard's own map must agree with it (above) |
| Another unit after a firmware update | A backup keeps the unit with each depth. In another unit it is left out of a restore and said so |
| A depth so small that the key goes off by itself, or so large that it never does | 0.10 to 3.30 mm. SF read in one firmware that fewer than 10 counts become 15 |
| A key of several steps (tap and hold, and so on) | Its depth means something else there; it is not changed |
| A person holds the key while it changes | The firmware looks up what a key does when it is let go as well (PB line 174), so it could hang until it is pressed again. The app should say so |
| Another program muted keys in the memory that is not stored | Storing one key stores all of them (PB lines 165 to 169). Every key is compared afterwards, so it is seen |
| Keys written to a profile that is not in use copy the one in use over it (OF) | The profile is asked right before the write and must be the one of the backup |
| The keyboard's own functions are out of reach | Fn is never written |
| A restore is broken off | Only the last write says "store". Before it, nothing is used or stored |
| The old function is lost | As for the mice: a backup, and no change of a macro or an unknown function |
| A write is lost | It is sent once, then every key is read and compared |

A key takes two modifiers at most here, on older boards one, and there no mouse button.

**Opened on 2026-12-25:** the keys of 24 more boards (`rongyuan/keymap/listed.rs`), from sharkfin 5402ec28. Ten from the map in the board's own firmware, which is official: 391, 606, 768, 946, 957, 1151, 1259, 1549, 1768, 3098. Fourteen from the
map of an owner's board, an ordinary source: 762, 840, 1087, 1265, 1721, 1855, 2045, 2303, 2379, 3288, 3391, 3488, 3489, 3813; the second is what the board itself says: a key is offered only where its first answer is the key of the list. 391 and 606 are
known to the maker's list by cables we do not open (05AC:024F, 3151:4003), so they are reached only through a receiver of ours, if at all.

### Keyboards: what is missing for the rest

| Board | Missing |
|---|---|
| Newer: 2505, 3599, 3643, 3827, 3842, 3869, 3900, 3956, 3964, 4031, 4060, 4176, 4177, 4208, 4372 | where the keys are: no list has the model, or only one by a similar name |
| Older: 524, 1025, 1074, 1192, 1478, 1694, 1748, 1778, 1951, 2254, 2399, 2570 | the same; 524 takes another command, 1478 has magnetic keys of the old set |
| 69, 138, 447, 594, 909, 1033, 1386: older boards such as the Akko 3098B | **known not to work:** their firmware drops `13`; a whole layer would have to be written |
| 1466, 1604, 1637, 1674, 3160, 3161: older boards with magnetic keys | how their magnetic keys react has one source |
| Press depth with a firmware below 3.00 or from 6.00 | the unit |
| Any keyboard by its receiver | the sources differ on how to pick the keyboard and read the status |

## Older RongYuan keyboards

They have other commands (SF calls the set yc500). `89` and `13` mean something else on the newer ones, so the model decides,
and `8F` is asked first as always.

| Command | What | Sources |
|---|---|---|
| `85` | profile in use | [SF PROTOCOL.md:421](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L421) |
| `89` profile page | 8 pages of 16 keys, 4 bytes a key | [kuaner protocol-notes.md:126-151](https://github.com/kuaner/monsgeek-webdriver/blob/8f396ccf4410ffdfa643db2c0de7c31e005a0176/docs/protocol-notes.md?plain=1#L126-L151), [sherlockholmese PROTOCOL.md:99-105](https://github.com/sherlockholmese/monsgeek-linux/blob/ab98cd2c31f2c447781d465b6bb5759977262725/docs/PROTOCOL.md?plain=1#L99-L105), [SF PROTOCOL.md:181](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L181) |
| `13` profile key, value at byte 8 | set one key; stored at once | the same three; written and read back on real ones |

The two sources of `13` hold for the whole set: kuaner and sherlockholmese. 27 more models have their places from the lists above.

| Model | Who changed a key and read it back | Places from |
|---|---|---|
| 983 MonsGeek M1W | kuaner (F12 and a combination, put back) and sherlockholmese, each on a real one by cable, 1.04 and 1.08 | both |
| 742 EPOMAKER TH80 | SF [devices.extra.json](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/app/src-tauri/data/devices.extra.json), `_evidence`: an owner's Caps Lock to Esc, read back, felt, undone | SF: the keyboard's own map; two owners |
| 655 Keydous NJ80 AP500 | the same, Caps Lock to Esc | SF: the keyboard's own map; the owner agreed with the picture |
| 1819 Gamakay TK75-PRO | the same, Caps Lock to Esc | the same |
| 1798 Akko MU01, European | the same, right Ctrl to Menu | the same |

- The keyboard itself shows that it has this set: `89` gives a map that agrees with our table. On a newer one it gives options.
- **No mark in an answer.** The page has none, and the answer about profile 0 is the same as the question. So `8F` is asked before
  every page, and the profile is asked twice with `8F` between. If the two differ, nothing is read or written.
- **No "store" flag.** Every write is stored at once. A restore that breaks off leaves some keys changed; the app says how far
  it came, and the backup can be used again. kuaner waits 500 ms after a write; we wait as long as for a stored key.
- **Only the profile in use.** sherlockholmese asked a real M1W for a change in profile 3 while 0 was in use: the keyboard
  changed 0 instead ([VALIDATION.md:161-165](https://github.com/sherlockholmese/monsgeek-linux/blob/ab98cd2c31f2c447781d465b6bb5759977262725/docs/VALIDATION.md?plain=1#L161-L165)). So the profile is asked right before the first write, and all keys are read
  afterwards. A person who changes the profile with keys in that moment can still get one key changed in the other one; the
  read-back then says that it is not confirmed.
- SF could not find `13` in every firmware. A keyboard without it drops the write; the read-back shows that.
- An all-zero write (place 0, profile 0, off) looks like an empty report. It is refused before anything is sent.

## Logitech keyboards

Mice are different: `logitech.md`, "Stored profiles".

**Nothing is changed.** Two ways exist:

| Way | Keyboards | What is missing |
|---|---|---|
| Feature `1C00`, keys remapped in the keyboard | Craft, K600 TV, K780, K850 | [Solaar](https://github.com/pwr-Solaar/Solaar) is the only source we found. The keyboards connect by a Unifying receiver, which we do not open, or by Bluetooth |
| Feature `8100`, profiles in the memory of G keyboards | G keyboards | Only the G keys are in it, not the others. We found no one who wrote a keyboard's profile and read it back; it is written as a whole sector of flash |

Keys that only send an event to the computer (`1B04`) need a program that runs and types for them. That is not a stored change.

## The smallest trial, for the owner's 38EE:0040

Part 4 of `crates/dc-transport/examples/rongyuan_trial` does these steps. It asks for them on their own, saves to
`rongyuan-keys-saved.txt` and can put that file back with `restore FILE`.

By the rule this model needs no trial: PB changed keys and depth on one and read them back. It is still wise once, because we
never sent anything ourselves. Only if `8F` says 4211 and firmware 5.xx:

1. Read everything (`8F`, `84`, `8A` pages 0 to 7, `E5` tables 7 and 0), twice. Both must be equal. Save the first to a file.
2. Write key 3 (Caps Lock) with **the same** four bytes it has: `0A p 03 00 00 01 00 ck`, value at byte 8. Wait 0.6 s. Read all
   keys: nothing may differ.
3. Write key 78 (Delete) as F24: `00 00 73 00`. Wait, read: only place 78 differs. Press it.
4. Write key 78 with its saved bytes. Wait, read: equal to the file.
5. The same three steps for the depth of key 78: `65 00 00 4E 01 00 00 ck`, depth at byte 8: the same value, then 1.50 mm
   (`2C 01`), then the saved one; after each, read `E5` table 0 and compare every key.
6. Unplug, plug in, read everything once more: equal to the file.

At the first difference: stop, write back the saved value of that one key, read, and send nothing more. Keep a second keyboard
connected.

## Not checked

No hardware was used. Whether an older RongYuan board minds `8F` between all pages. Whether a mouse accepts 26 to 60 questions in a row at our pace. How the FUN60 Ultra answers 14 pages in a row at
ours, and whether 0.35 s is always enough after a write. The Basilisk V3 Pro 35K through its own receiver was tried by SK only a little.

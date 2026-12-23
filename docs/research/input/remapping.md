# What keys and buttons do: changing, keeping, putting back

Research for `dc_protocol::input::keys`. Read on 2026-12-23 from clones at the commits in the links. Facts only, in our
words. Nothing was sent to a device by us.

## In short

| Device | Read | Change one | Put back |
|---|---|---|---|
| Razer Basilisk V3 Pro, 1532:00AA and 00AB | 13 buttons, 2 layers | 7 buttons, normal layer | the same 7, then all 26 compared |
| MonsGeek FUN60 Ultra, model id 2307, firmware 3.00 to 4.FF, on its cable | 57 of 61 keys and their press depth | no | no |
| Every other Razer mouse, MonsGeek and Akko keyboard | no | no | no |

The cable of the FUN60 Ultra (3151:5030) is not in our list of models yet, so its reader is written and tested, and
the app cannot reach it until that id is added.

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
- **Kept after a power cycle:** no source shows it for buttons. BH says that 0 is lost and 1 is stored.

### Buttons

| Number | Button | Written to a V3 Pro by | Here |
|---|---|---|---|
| 03, 04, 05 | wheel click, back, forward | FD, OS | changed |
| 0F | thumb button | FD, OS | changed |
| 34 | wheel tilt left | FD, BH, OS | changed |
| 35 | wheel tilt right | FD, OS | changed |
| 60 | DPI button | FD, OS (its app offers it) | changed |
| 01 | left | OS only; FD and BH refuse on purpose | read only |
| 02, 09, 0A | right, wheel up, wheel down | OS only | read only |
| 0E | profile button (BH, FD) or wheel mode (OS) | FD | read only: sources disagree |
| 6A | wheel mode (BH, FD) or profile button (OS) | FD; OS saw the mouse stop answering after some writes ([OS USB_PROTOCOL.md:285](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L285)) | read only |

### What can go wrong, and what the code does

| Danger | Rule |
|---|---|
| No left click is left | The left button is never written. A change is refused when afterwards no button among left, right, wheel click, back and forward has the left click. A restore gives a button its left click first and skips a write that would take the last one. |
| The old function is lost | A change needs a backup of the whole map. It is refused when the button's bytes, in the backup or now, are not in a form that was seen written. Macros, the layer button (`0C`) and `0E 01` are such forms. |
| The other profile is changed | `05/84` is asked first and again right before the write; it must be the profile of the backup. |
| A late answer is taken for another | Profile and button must match. All buttons of layer 0 are asked before layer 1. |
| The write is lost, or the mouse keeps another value | A write is sent once. Then the whole map and profile 0 are read and compared. Without that reading the result is "not confirmed". |
| Flash wears out | One change a second, 100 a day. The times are kept in the backup, so they survive a restart. No source gives the number of writes the flash takes: the limits are our choice. |
| A wrong number is sent | The guard takes `02/0C` only for profiles 1 to 5, the seven buttons above, layer 0 and the listed forms. |

The limit and the backup hold as long as the caller stores the backup it was given back. `dc-protocol` does no I/O, so
it cannot check that.

### Left out, and what is missing

- **"Try it without saving"** (profile 0): BH showed that it works and is lost without power. It would spare the flash.
  Not built.
- **Tilt and thumb button in some states.** BH read `0E 01 68 00 14` and `0C 01 01`. Missing: a second source that
  writes these forms to a V3 Pro. Until then such a button is shown and cannot be changed.
- **The held layer.** Read and kept, never written. Missing: a second write on a real V3 Pro.
- **Selecting, creating, deleting, naming profiles** (`05/04`, `05/02`, `05/03`, `05/08`). A name written in part
  damaged a profile ([OS USB_PROTOCOL.md:738](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md?plain=1#L738)). `05/02`, `05/03`, `05/08` and erasing the macros (`06/0A`) are on
  `NEVER_SENT`.
- **Other mice.** OS lists buttons for the Naga Pro, Naga V2 Pro, Basilisk V3 35K, V3 X HyperSpeed and V4 HyperSpeed. For
  those we have it alone. The wired V3 has QD and [RB PROTOCOL.md:149-161](https://github.com/tactical-snacks/razbaswin/blob/f31b3d514b67649d4d84d36cba6a7609a77e46f7/docs/PROTOCOL.md?plain=1#L149-L161), and no battery, so it is not
  in our list.
- **The maker's app running at the same time** can write the buttons again after us.

## MonsGeek FUN60 Ultra and other RongYuan keyboards

Sources: **OF** inarisound/OpenFun60 (MIT), written and read back on a FUN60 Ultra, id 2307, firmware v306. **SF**
dniminenn/sharkfin (GPL-3.0-or-later), marks what it saw on hardware. **EP** ravileal/epomaker-linux (MIT), an Epomaker
HE65 V2. **HB** GKihlstadius/hallboard (MIT), a Gamakay TK75 V5. **MA** echtzeit-solutions/monsgeek-akko-linux (facts
only). All of them started from the maker's software (`rongyuan-settings.md`).

### Read

| Command | What | Sources |
|---|---|---|
| `8F` | model id and firmware, always first | [SF PROTOCOL.md:168-170](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L168-L170), [OF PROTOCOL.md:26](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L26) |
| `84` | profile in use, 0 to 3 | [OF PROTOCOL.md:27](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L27), [SF PROTOCOL.md:414-425](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L414-L425) |
| `8A` profile FF page layer | 8 pages of 16 keys, 4 bytes a key | [OF PROTOCOL.md:35](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L35), [SF PROTOCOL.md:213-219](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L213-L219) (seen on hardware), [EP README.md:158](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L158) |
| `E5` table 1 page | table 0 press depth (4 pages), table 7 mode (2 pages) | [OF PROTOCOL.md:70-80](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L70-L80), [SF PROTOCOL.md:648](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L648) |

- **A wrong layer byte in `8A` hung a keyboard** until it was replugged ([EP README.md:158](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L158)). The guard takes only
  layer 0.
- **Table FE of `E5` is how deep each key is pressed now.** That is what a person types. The guard refuses it.
- **Pages have no mark.** A busy keyboard gives the question back; an unknown question can give the old answer
  ([SF PROTOCOL.md:1299-1301](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L1299-L1301)). So `84` is asked before each page, with EE as its argument: OF uses that to
  tell an answer from an echo ([OF PROTOCOL.md:18](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L18)).
- **Unit of the depth**, by firmware: below 3.00 tenths of a millimetre, below 5.00 hundredths, from 5.00 halves of a
  hundredth ([SF PROTOCOL.md:640](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L640), [HB protocol.py:170-173](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/protocol.py#L170-L173); hundredths seen by OF on v306).
  We read only 3.00 to 4.FF.
- **Limits:** up to 3.40 mm, from OF's reading of the maker's software
  ([OF PROTOCOL.md:107](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L107)); not seen on hardware. The least we show is 0.01 mm. A value outside is an error.
- **Table 1** (release) is not read: OF, the one who tried it, says its exact meaning is not known.
- **Places.** 57 keys have the same number in OF ([LayoutData.cs](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/src/Core/LayoutData.cs#L4-L66)) and in MA
  (`data/device_matrices.json`, entry `12625:20528:2307`). Right Alt, Fn, Menu and right Ctrl do not: OF has 59, 65, 71, 77
  and says that some sister models are one column further; MA has 65, none, 77, 83 and marks its table as a fallback by
  layout name. These four are not shown.
- **Mouse buttons on a key:** OF numbers them 240 to 244, MA from 1. They are shown as unknown.

### Why nothing is written

| Missing | Why it matters |
|---|---|
| A second source for the traps of `0A` | OF: writing keys of a profile that is not in use first copies the one in use over it. SF saw no such thing over the receiver. |
| The four unsettled places | Fn is one of them. A wrong place is a wrong key. |
| A guard that knows the family | `0A` and `65` are on `NEVER_SENT`: on older boards the numbers mean something else. The guard sees only bytes, not which board they go to. |
| A second FUN60 Ultra | Only OF tried this model. EP and HB wrote to other makers' boards. |
| Limits of the depths from hardware | SF read in one firmware that values under 10 become 15: the read-back would differ. |

All-zero bytes on the base layer make a key dead, with no way back but a write
([MA PROTOCOL.md:520-523](https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/docs/PROTOCOL.md?plain=1#L520-L523)). That is why this stops at reading.

**M1 V5 HE** (id 2949) is not read: MA has a full table from a real one, and SF gives that id another layout name.

## Not checked

No hardware. Whether a V3 Pro keeps its buttons without power. `02/0C` through the cable id 00AA was tried by OS only.
How the FUN60 Ultra answers when it is asked 14 pages in a row at our pace.

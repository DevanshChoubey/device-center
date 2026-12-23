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
| Razer Viper V2 Pro (00A5, 00A6), Viper V3 Pro SE (00DE, 00DF), Viper Mini SE receiver (009F), Pro Click V2 Vertical receiver (00C8) | all | no: one source each |
| Razer Basilisk V4 HyperSpeed receiver (00EA), Basilisk V3 X HyperSpeed (00B9), Basilisk Mobile (00D3, 00D4) | all | no: one source each |
| MonsGeek FUN60 Ultra 2307, on its cable | 61 keys and press depth | every key but Fn, firmware 3.00 to 4.FF |
| MonsGeek FUN60 Ultra 2352 and 2387, M1 V5 TMR 2949, Akko MOD68 HE 3163, on the cable | keys and press depth | no: nobody changed one |
| Everything else, and every Razer keyboard | no | no |

On every mouse the two main buttons and the wheel's steps are never written. Only the normal layer is written.

**The rule for a mouse button.** Two projects that do not depend on each other change it on that model, or list it as one to
change, and one of them did so on a real mouse and read it back. **The rule for reading.** The command has two sources, and
someone read that very model.

Keyboards are reached only when their cable id is in our list of models: 3151:5029 and 3151:5030 for these.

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
| A wrong number is sent | The dialog takes only buttons of the table of the mouse in hand. The guard, which sees only bytes, takes `02/0C` only for profiles 1 to 5, buttons that some table changes, layer 0 and the listed forms. |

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
- **The held layer.** Read and kept, never written. Missing: a second write on a real V3 Pro.
- **Selecting, creating, deleting, naming profiles** (`05/04`, `05/02`, `05/03`, `05/08`). A name written in part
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
| Viper V2 Pro | [FN FEATURES.md:161](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L161) (real, both ids). Its wheel answers with nothing stored | all |
| Viper V3 Pro SE | [FN FEATURES.md:117](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L117) (real, both ids) | all |
| Pro Click V2 Vertical | [FN FEATURES.md:224](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L224) (real, receiver) | all |
| Viper Mini SE | [RC onboard-button-protocol.md:60-85](https://github.com/Dromares/razerctl/blob/e27bd93282c7be9ac52ec0bf39e41c5da00468e2/docs/onboard-button-protocol.md?plain=1#L60-L85) (real, receiver; kept after a replug) | all |
| Basilisk V4 HyperSpeed | [OS BASILISK_V4_HYPERSPEED_USB.md:35](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/BASILISK_V4_HYPERSPEED_USB.md?plain=1#L35) (real, all 12 written and put back) | all |
| Basilisk V3 X HyperSpeed | [OS README.md](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/captures/usb/2026-11-30-basilisk-v3x-slot57/README.md) (real) | all |
| Basilisk Mobile | [OS README.md](https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/captures/usb/2026-11-23-basilisk-mobile/README.md) (real, a contributor; the buttons by cable) | all |

- **More on the V3 Pro.** [KL protocol.md:60-103](https://github.com/kev-landry/basilisk-configurator/blob/2bb8b3c81a201465e2b888bafa46b6cbb05ad9ae/docs/protocol.md?plain=1#L60-L103) (real, 00AB; kept after a power cycle) and FN (real, 00AA) agree with FD and BH on 60, 6A
  and 0E. OS still saw the mouse stop answering after writes to 6A, so 6A and 0E stay read only.
- **Mice with one stored profile** (Vipers, Naga V2 HyperSpeed, Pro Click) do not answer `05/84` (RC, OS). Profile 1 is read and written, and
  what the mouse does now is not checked apart.
- **V4 HyperSpeed, V3 X and Mobile** are read at profile 0, what the mouse does now, because no source says which stored profile is
  in use there.

### Razer: what is missing for the rest

| Device | What there is | What is missing |
|---|---|---|
| DeathAdder V4 Pro (00BE, 00BF) | [JR buttons.go:105-120](https://github.com/JohnsonRan/OpenSynapse/blob/a7986f14475cb7338a0047955fa605b3a1634f9c/internal/razer/buttons.go#L105-L120), real: a change stored in profile 1 is accepted and **has no effect**, only profile 0 works | a way to store it; a list of its buttons |
| DeathAdder V2 Pro (007D), Viper V4 Pro (00E6) | FR, real, profile 1 | which stored profile is in use |
| DeathAdder V2 X HyperSpeed (009C) | FR, one owner's reading | the same |
| Viper V3 HyperSpeed (00B8) | [OM razer-testing.md:131-171](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/razer-testing.md?plain=1#L131-L171), real, written and kept | the same. The next best candidate |
| DeathAdder V3 Pro (00B6, 00B7) | FN lists it "being tested by its owner" | a reading of its buttons |
| Basilisk V3 Pro 35K Phantom Green (00D6, 00D7) | OS over Bluetooth only | a reading over USB |
| Basilisk V4 Pro, Cobra Pro, Cobra HyperSpeed, Orochi V2, Basilisk Ultimate, Viper Ultimate, Mambas, Lanceheads and others in our list | nothing that names their buttons over USB | everything |
| Wired Basilisk V3 (0099) | QD, real: captures of its commands | a second source that tried it on this mouse; the V3 Pro sources do not count for it |
| Cable of the Viper Mini SE, Pro Click V2 Vertical, Basilisk V4 HyperSpeed | their receiver only (the last cable is not in our list) | a reading by cable |
| Razer keyboards | `02/8D` and `02/0D` on one BlackWidow V4 Pro 75%, by [uncoil](https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md?plain=1#L253-L255) | a second source: uncoil is the only one, and only for that keyboard (02B3). Nothing for the other keyboards in our list |

## MonsGeek, Akko and other RongYuan keyboards

Sources: **OF** inarisound/OpenFun60 (MIT), written and read back on a FUN60 Ultra, id 2307, firmware v306. **SF**
dniminenn/sharkfin (GPL-3.0-or-later), marks what it saw on hardware. **EP** ravileal/epomaker-linux (MIT), an Epomaker
HE65 V2. **HB** GKihlstadius/hallboard (MIT), a Gamakay TK75 V5. **MA** echtzeit-solutions/monsgeek-akko-linux (facts only), a
MonsGeek M1 V5. **HJ** PashOK7/HallJoy: reads how deep each key is pressed, with logs of testers on many boards. All of them
started from the maker's software (`rongyuan-settings.md`).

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
  hundredth ([SF PROTOCOL.md:640](https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L640), HB on v505; hundredths seen by OF on v306). We read 3.00 to
  5.FF. A depth that is not a whole hundredth is left out, not rounded.
- **Limits:** up to 3.40 mm for the FUN60 Ultra, from OF's reading of the maker's software; not seen on hardware. For the
  others no limits are given. 0, or more than 4 mm, is an error.
- **Table 1** (release) is not read: OF, the one who tried it, says its exact meaning is not known.
- **Mouse buttons on a key:** OF numbers them 240 to 244, MA from 1. They are shown as unknown.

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

### Change one key: FUN60 Ultra 2307

`0A`, profile, key, 0, 0, store, layer, and the value from byte 8. Not answered. OF wrote and read it back on this model
([PROTOCOL.md:35](https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/docs/PROTOCOL.md?plain=1#L35)); EP did on another board of the same family, with the same bytes
([README.md:159](https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L159)).

`0A` was on `NEVER_SENT` and is now on `SENT`, for exactly these bytes and these 60 keys. That is a safety decision to review.

| Danger | Rule |
|---|---|
| The number means something else on another board | The dialog asks `8F` first, every time, and goes on only for 2307 with firmware 3.00 to 4.FF |
| Keys written to a profile that is not in use copy the one in use over it (OF) | The profile is asked right before the write and must be the one of the backup |
| The keyboard's own functions are out of reach | Fn is never written |
| A key does two things (tap and hold, and so on) | It is shown and not changed |
| A restore is broken off | Only the last write says "store". Before it, nothing is used or stored |
| The old function is lost | As for the mice: a backup, and no change of a macro or an unknown function |
| A write is lost | It is sent once, then every key is read and compared |

A key takes one modifier at most here, and no mouse button.

### Keyboards: what is missing for the rest

| Board | Missing |
|---|---|
| 2352, 2387, 2949, 3163: to change them | someone who changed a key on one and read it back |
| Press depth, to change it (`65`) | limits from hardware. SF read in one firmware that values under 10 become 15: the read-back would differ. `65` stays on `NEVER_SENT` |
| 2845 M2 V5 HE | HJ has one line that it works; the kind of trial is not told |
| 3951 Akko 5075 V5 HE-B, 4088 FUN87 HE (38EE:0001) | the cable id in our list, and a second table that agrees. MA's for 3951 is a fallback and differs |
| 2811, 3091 FUN68 HE; 2306, 2600, 2785, 2304 FUN60 Max and Pro | 3091: MA's table is a fallback and differs. The others: a tester who tried the keys |
| 1674 MG75S HE, 5075B Plus, 3098B, 5108B Plus and other older boards | another command set (`89`, `13`). SF changed keys on an Attack Shark X86 and an Akko 3098B; MonsGeek and Akko places with a second source are missing. Some firmware drops single writes |
| Any keyboard by its receiver | the sources differ on how to pick the keyboard and read the status |
| Other ids (about 1,400 in SF's list) | places tried on a real one. Lists made from the maker's data are one source |

## Not checked

No hardware was used. Whether a mouse accepts 26 to 60 questions in a row at our pace. How the FUN60 Ultra answers 14 pages in a row at
ours, and whether 0.35 s is always enough after a write. The Basilisk V3 Pro 35K through its own receiver was tried by SK only a little.

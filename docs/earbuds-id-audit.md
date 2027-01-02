# Earbuds audit: SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, QCY, TOZO, older Pixel Buds, Beats, JBL with Airoha's chips

Every frame that the shared earbuds module sends or reads, with its sources. Written 2026-12-28. The lists are in
`crates/dc-protocol/src/earbuds/`: `commands.rs` (sent, each with its source), `guard.rs` (`NEVER_SENT`), `models/` (what each model has). Those
files are the authority and their tests check them.

**Result.** 69 SOUNDPEATS and TRUEFREE models, 17 of EarFun, 46 of 1MORE, 9 of Technics, 7 of Moondrop, 8 of Motorola, 56 of Baseus, one of Haylou, 133 of QCY, 63 of TOZO, two of Google's, 11 Beats and 11 of JBL. What each one has is below.
The first sections are about SOUNDPEATS, TRUEFREE and EarFun and about what holds for all; the others have a section each.
**Nothing here has been tried on a real device by us.** Others changed settings on a real SOUNDPEATS H3 and Air5 Pro+, 1MORE PistonBuds PRO Q30, Technics EAH-AZ100, and
Moondrop Space Travel, Space Travel 2 and EDGE, Haylou S40, QCY H3, H3 Pro, HT05 and MeloBuds N70, and TOZO AeroSound6 Pro and AeroSound3 (not every setting on each). On every other model nobody is known to have tried a change, and the app and `dcx` say so.

## Sources

Read on 2026-12-28, for facts only (`docs/upstream-sync.md`). No code was copied, and no maker's app or firmware was opened by us.

| Short | Where | Commit | Licence | What it is |
| :--- | :--- | :--- | :--- | :--- |
| P | Omega-Destroyer/PairFree: `docs/soundpeats/PROTOCOL.md`, `data/soundpeats/`; `docs/earfun/PROTOCOL.md`, `data/earfun/` | `67877f47` | GPL-3.0 | A reading of the makers' apps (PeatsAudio 1.9.45, SOUNDPEATS 2.5.3, EarFun Audio 20.1.61) that names each class it is from: **official** under rule H2 |
| R | The same, `data/soundpeats/reports/` | the same | the same | Answers of nine real models: H3, Air5 Pro+, Air4 Pro, C30, POP Clip2, Clip1, Aura Nebula, T3 Pro and the TRUEFREE Clip C10 |
| V | The same, `data/earfun/emulator_vectors.json` | the same | the same | What EarFun's own app sent for an Air Pro 4 that was only imitated: the bytes of a change, no proof that earbuds obey |

A real device beats the app. The server's list gives the H3 a movie mode, and a real H3 on the same firmware says nothing to that question: it is not
offered. The Clip C10 is on no list, and a real one answered the questions it is asked here.
Gadgetbridge has newer support for some EarFun models. Its repository could not be reached from here and the copy we could read is older, so it is
**not** counted.

## Frames

- **SOUNDPEATS and EarFun's Qualcomm models:** `FF 04 00 length 00 0A command payload` on the serial port (`1101`). A question is `03xx`, its
  answer `83xx` with a status byte and the value. Some SOUNDPEATS models leave the status byte out of the firmware and the gestures (R, C30).
- **EarFun's others:** `EF command length payload sum FE`; the answer has the number of the question and no status byte.
- A battery is a percentage as sent (P: the apps show the number). 0, FF and anything over 100 is "not reported".

## Sent

| Setting | SOUNDPEATS read, write | EarFun GAIA | EarFun own |
| :--- | :--- | :--- | :--- |
| Firmware | 0309 | 0309 | 1010 |
| Batteries | 0306, 0307, case 0323 | 0306, 0307, case 0317 | 1014, case 1018 |
| Noise control | 0310, 0311 | 0315, 0314 | 2080, 2085 |
| Kind of noise cancelling | 0324, 0325 | 033B, 033A | 2310, 2315 |
| Transparency | 034C, 034D | 033D, 033C | 2300, 2305 |
| Game mode | 030E, 030F | 0313, 0312 | 2030, 2035 |
| Two devices (read) | 0314 | 0326; written on two models: 0327 | 2140; written on three: 2145 |
| In-ear detection | 030C, 030D | 034A, 0349 (Air Pro 4 only; 0 is on) | |
| Touch controls | 0312, 0313 (the byte says "off") | | |
| Gestures | 03AA, 03AB: one per change | 030B, 030A: one per change | 2070, 2075: all eight at once, the other seven as they were told |
| Movie mode, spatial audio, dynamic equalizer, bass | 0327/0328, 0357/0358, 0331/0332, 033C/033D | | spatial 2190/2195, bass 2340/2345 |
| Microphone, automatic power off | | 0331/0330, 0348/0347 | 2130/2135 |

The bytes of each value differ per model; they are in `models/`.

## Own equalizer

Since 2027-01-01, SOUNDPEATS, TRUEFREE and EarFun take a curve of the person's own, through "Send" only (rule H2): the earbuds cannot be asked for their
equalizer, so no curve is shown as theirs, nothing is confirmed and no older curve can be put back. The code is `crates/dc-protocol/src/earbuds/eq.rs`, the
numbers per model `eq/table.rs`, both from PairFree `67877f47` (`docs/soundpeats/PROTOCOL.md` section 4 and `data/soundpeats/devices.json`;
`docs/earfun/PROTOCOL.md` section 6 and `data/earfun/`), which reads the makers' apps and names the classes. The tests compare our frames with the apps' own
writes (`eq/tests.rs`).

- **Sent:** one frame per band, on the Qualcomm models under GAIA vendor `001D` command `0E 01` or `0E 02`, on EarFun's own frame `20 95`; about 50 ms apart.
- **Range:** the maker's sliders, -6 to +6 dB on the makers' starting curve, -10 to +10 dB on the six-band EarFun models. PairFree offers 12 dB on some models; both SOUNDPEATS
  apps stop at 6, so it is not done here. The master gain is the one the app sends, so nothing is louder than the app makes it.
- **SOUNDPEATS goes by the firmware code** the earbuds told. The H3 (`S5`) has the starting curve that its real pair was sent, not the one of the server's data, which differs
  (a real device beats the official source). Nine codes have no curve in the data or one that the write cannot carry, among them the Echo headphones.
- **Tried:** the app's writes to a real `S2`, `S5`, `S7`, `T2`, `S19` and `S22` were recorded. On every other model nobody is known to have tried it, and the app and `dcx` say so.
- **Not done:** the makers' named presets, the hearing test's curve (never), and switching their sound effects off with a curve of the own, which the app does.

### TOZO

Since 2027-01-01, 31 TOZO models take the ten-band curve (`000B` read, `100B` written) and six the "senior" curve with frequencies of its own (`0018`,
`1018`): `earbuds/tozo_eq.rs`, from PairFree's reading of TOZO 5.5.2 (`docs/tozo/PROTOCOL.md` section 7; the app's function table and the marks that
the maker's server gives each name, `data/tozo/`). The earbuds say their curve, so a change counts when they say the new one, and the curve from before the first change
can be put back ("Old copies", below). Only the bands that are moved change, in the app's steps of 0.5 dB between -5 and +5; gains, Qs and frequencies that are not
moved go back as told. The app's own numbers are not always such steps. A real AeroSound6 Pro's read, write and read-back were recorded (the tests use
them); on every other model nobody is known to have tried it. Closed: every name that the server also puts on an Airoha or JuXin mark (their write
carries filter coefficients, or another stack), the four that take only presets (`eq1`), and the NC9 Pro, which has no row.
Checked name by name on 2027-01-01 against `server_products.json` and the function table of `commands.json`: each of the 31 has `custom_eq` and no `eq1` or
`eq3` on every mark the server gives its name, each of the six has `eq3`, and none of those marks is on an Airoha or JuXin stack.

### Old copies (TOZO, 1MORE, Motorola)

The curve is read right before every write: where it is not the one shown, nothing is sent, and the new one is kept and shown. Two curves are one where
gains, frequencies and Qs are the same. Before the first change the curve's answer, byte for byte, is kept on this computer (`saved-curves.json`); nothing is sent where it cannot be. It stands
over links and restarts while the earbuds hold what this app sent; another curve was made elsewhere and becomes the new old copy. "Put back" writes those very
bytes, whatever the app's step, within the maker's range, and counts only when the earbuds say the same gain bytes.

### 1MORE

Since 2027-01-01, 17 1MORE models with a custom curve in the maker's app take it (`0054` read, `0053` written; `earbuds/onemore_eq.rs`, from PairFree
`docs/1more/PROTOCOL.md`, "Custom EQ", and `data/1more/devices.json`). -3 to +3 dB; a moved band goes in whole dB, one left alone goes back as told. It is
changed only while the earbuds say that the Custom preset is on, where the model has presets. The Q12 is left out (twelve bands, and the app's read writes
a fixed length). Nobody is known to have tried it.

### Closed, looked at 2027-01-01

| Brand | Why no curve of the person's own | What would open it |
| :--- | :--- | :--- |
| QCY | QCY's app adds a base gain of the model's panel to the curve it writes (`basedb`: 0 in most of the bundled panels, -5 in two), and no source says which model has which (PairFree `docs/qcy/PROTOCOL.md` section 7). Without it a curve could be louder than the app makes it. The parametric form has a master gain that the app computes from the summed response | the panel's `basedb` for each model |
| Technics | the custom curve is a write to the chip's memory (`0A01`), which is never sent | the owner's yes |
| Moondrop, Baseus | the writes of a curve are on the never-sent list (`0A06` to `0A08`; Baseus `31`, "cannot be read back", from before "Send") | the owner's yes |
| Edifier, Haylou | no source for a curve of the person's own | a source |
| Motorola | built 2027-01-01 (section "Motorola") | nothing |

## Recognised by

The **whole** Bluetooth name (upper and lower case aside) and the serial port. That is not enough for a change:

- A SOUNDPEATS model must then tell a firmware code of its own list. With another code only the batteries are read. Until it told one, no setting is
  asked for.
- EarFun has no code. The answer must have the maker's frame, and each setting must answer its own question before it is shown.
- A value that is on no list is shown as unrecognised, and is not replaced, because the app could not put it back.

## How a change counts

It is sent once. It counts when the earbuds then tell the new value, by themselves (a real H3 does so after about two seconds) or when asked, within ten
seconds. An acknowledgement alone counts for nothing. A real H3 is silent for 6 to 15 seconds after a touch: a change in that time can end as "not
confirmed" although the earbuds make it later; the value that comes then is shown.

## Never sent

`NEVER_SENT` in `guard.rs` has each with its number: factory reset, restart, power off, renaming, find and other sounds, connecting, disconnecting and pairing, the
lists of paired phones (names and addresses), the serial number, volume limits, voice prompt language (a real T3 Pro restarted for ever after it),
codecs, LE Audio and Auracast (they drop the link), the fit test and draining water with sound, firmware.

## Closed, and why

| What | Why |
| :--- | :--- |
| The makers' equalizer presets, and any equalizer as a state on SOUNDPEATS and EarFun | The earbuds cannot be asked for it (P); a curve of the own is only sent (above) |
| Two devices, on SOUNDPEATS and most EarFun models | Shown only: the change drops the link and on some models switches the codec or restarts the earbuds |
| Scenes on the C30 | Its firmware answers and takes them differently (P, section 3.1) |
| Movie mode on the Air5 Lite and Chasers | Works only together with two devices |
| Touch controls on some older SOUNDPEATS models | The app shows this switch the other way round there, and P could only infer that it writes it so too |
| Pausing and answering bits, Air Pro 4+ and 5 | One byte with other bits in it whose meaning is not known |
| Gestures of the Clip 2; buttons of the headphones; gestures during calls | The Clip 2 takes twelve at once; the rest is not built |
| Air Pro 4+, 5, Free Pro 3 and others: an opening on another vendor | EarFun's app sends one before it asks (P). We do not. If these models need it, they will not answer and the app shows nothing for them |

## SOUNDPEATS and TRUEFREE

| Model | Firmware codes | Batteries | Settings |
| :--- | :--- | :--- | :--- |
| SOUNDPEATS GoFree 2s | S29 | left, right, case | game mode, spatial audio, dynamic equalizer, two devices (shown), touch controls, gestures |
| SOUNDPEATS Air3 Deluxe HS | BS519W2D, AIR3DELUXEHSW53D | left, right, case | game mode, in-ear detection, gestures |
| SOUNDPEATS Air3 | BS390RB | left, right, case | game mode, in-ear detection |
| SOUNDPEATS Air3 Pro | Air3Pro | left, right, case | noise control, game mode |
| SOUNDPEATS Air4 | AIR4-BS590R2E | left, right, case | noise cancelling on or off, game mode, touch controls |
| SOUNDPEATS Air4 Lite | WUQIAIRLITE | left, right, case | game mode, two devices (shown), gestures |
| SOUNDPEATS Air4 Pro | AIR4PRO-BS588R2E | left, right, case | noise control, game mode, in-ear detection, touch controls, gestures |
| SOUNDPEATS Air5 | QCC3091AIR5 | left, right, case | noise cancelling on or off, game mode, touch controls, gestures |
| SOUNDPEATS Air5 Lite | ZKLXAIR5LITE | left, right, case | game mode, bass boost, two devices (shown), touch controls, gestures |
| SOUNDPEATS Air5 Pro | S1 | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS Air5 Pro+ | S2 | left, right, case | noise control, kind of noise cancelling, transparency, game mode, touch controls, gestures |
| SOUNDPEATS Air6 HS | S14 | left, right, case | game mode, spatial audio, dynamic equalizer, two devices (shown), touch controls, gestures |
| SOUNDPEATS Air6 Lite | S36 | left, right, case | game mode, spatial audio, dynamic equalizer, two devices (shown), touch controls, gestures |
| SOUNDPEATS Air6 Pro | S27, S32 | left, right, case | batteries and firmware only |
| SOUNDPEATS AirClip | S11 | left, right, case | game mode, movie mode, dynamic equalizer, gestures |
| SOUNDPEATS Arc | S9 | left, right, case | game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS Aura Nebula | S30 | left, right, case | noise control, kind of noise cancelling (with wind), transparency, game mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS Breezy | ZKLXBREEZY | left, right, case | game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS C30 | S22, S15 | left, right, case | noise control, game mode, movie mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS CC3 Pro | S25 | left, right, case | game mode, spatial audio, dynamic equalizer, two devices (shown), gestures |
| SOUNDPEATS Chasers | ZKLXCHASERS | left, right, case | game mode, dynamic equalizer, two devices (shown), touch controls, gestures |
| SOUNDPEATS ChatFree | JLChatFree | left, right, case | game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS Clear | JL6973Clear | left, right, case | game mode, touch controls |
| SOUNDPEATS Clear Dot | JEILIClearDot | left, right, case | game mode, touch controls, gestures |
| SOUNDPEATS Clear-Pods | JL6973D8ClearPods | left, right, case | game mode, touch controls, gestures |
| SOUNDPEATS Clip1 | S7 | left, right, case | game mode, dynamic equalizer, two devices (shown), in-ear detection, touch controls, gestures |
| SOUNDPEATS Cove Pro | S21 | one | noise control, kind of noise cancelling (with wind), transparency, game mode, spatial audio, two devices (shown) |
| SOUNDPEATS CyberGear | ATS3019DK12 | left, right, case | game mode |
| SOUNDPEATS A8 | ECHO7018 | one | noise control, game mode |
| SOUNDPEATS Engine 4 | WuQiEngine4 | left, right, case | game mode, two devices (shown), touch controls |
| SOUNDPEATS Force Pro | QCC3046FORCEPRO | one | batteries and firmware only |
| SOUNDPEATS GoFree | 3007AGOFREE, 7034MXGOFREE | left, right, case | game mode, two devices (shown), touch controls |
| SOUNDPEATS GoFree 2 | NEW-WQ7034MXGoFree2, WQ7034MXGoFree2, 7034MXGoFree2S | left, right, case | two devices (shown), touch controls |
| SOUNDPEATS GoFree 2+ | WUQIGoFree2J | left, right, case | game mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS H1 | BT5107 | left, right, case | game mode |
| SOUNDPEATS H3 | S5 | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS HearFit | JULIATS3025HearFit | left, right, case | game mode, touch controls, gestures |
| SOUNDPEATS Life | T57 | left, right, case | noise control, game mode |
| SOUNDPEATS Life3 | JIELILIFE3 | left, right, case | game mode, touch controls, gestures |
| SOUNDPEATS LinkFree | JLLinkFree | left, right, case | game mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS Mini HS | WUQIMINIHS | left, right, case | game mode, two devices (shown), touch controls |
| SOUNDPEATS Mini Pro | QCC3040 | left, right, case | noise control, game mode, in-ear detection |
| SOUNDPEATS Mini Pro HS | WQT7033 | left, right, case | noise control, game mode |
| SOUNDPEATS Opera03 | OPERA03 | left, right, case | noise control |
| SOUNDPEATS Opera05 | OPERA05 | left, right, case | noise control |
| SOUNDPEATS PearlClip | BT893X | left, right, case | game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS PearlClip Pro | BT893XPro, S13 | left, right, case | game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS POP Clip | S6, S24 | left, right, case | game mode, movie mode, dynamic equalizer, gestures |
| SOUNDPEATS POP Clip2 | S19, S33 | left, right, case | game mode, spatial audio, dynamic equalizer, gestures |
| SOUNDPEATS Q3 Pro | S12 | left, right, case | noise control, game mode, movie mode, two devices (shown), touch controls, gestures |
| SOUNDPEATS Q30 HD+ | QCC3040Q30HD, QCC3046Q30HD | one | batteries and firmware only |
| SOUNDPEATS Q35 HD+ | Q35HD, QCC3046Q35HD | one | batteries and firmware only |
| SOUNDPEATS Q40 HD | S8, S23 | one | game mode, movie mode, dynamic equalizer, two devices (shown) |
| SOUNDPEATS RunFree | JULIRUNFREE | one | game mode |
| SOUNDPEATS RunFree HS | RUNFREEHS | one | game mode |
| SOUNDPEATS RunFree Lite | FREELITE | one | game mode, two devices (shown) |
| SOUNDPEATS RunFree Lite2 | JULI3025Lite2, WUQIRFLite2 | one | batteries and firmware only |
| SOUNDPEATS Sonic | T28 | left, right, case | game mode |
| SOUNDPEATS Sonic Pro | T28Pro, T28_Pro | left, right, case | batteries and firmware only |
| SOUNDPEATS Space | R1292A7018F | one | noise control, game mode |
| SOUNDPEATS Space Lite | JLSPACELITE | one | noise control, game mode, movie mode |
| SOUNDPEATS Space Pro | ZKLXSPACEPRO | one | noise control, game mode, movie mode, two devices (shown) |
| SOUNDPEATS T3 Pro | ZKLXT3PRO, S28 | left, right, case | noise control, game mode, movie mode, dynamic equalizer, touch controls, gestures |
| SOUNDPEATS TrueAir2 | BS343RB | left, right, case | game mode |
| SOUNDPEATS Truengine 3 SE | BT5106-3040 | left, right, case | game mode |
| SOUNDPEATS Wings2 | TS03WINGS2 | left, right, case | game mode, touch controls |
| TRUEFREE Clip C10 | T2 | left, right, case | game mode, movie mode, dynamic equalizer, two devices (shown), touch controls, gestures |
| TRUEFREE F2 | WuQi7034MXF2 | left, right, case | batteries and firmware only |
| TRUEFREE C1 | JL6973D8C1 | left, right, case | batteries and firmware only |

"One" battery: what the product is, not something the app's data says.

## EarFun

| Model | Frames | Batteries | Settings |
| :--- | :--- | :--- | :--- |
| EarFun Free Pro 3 | GAIA | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices, microphone, gestures |
| EarFun Air Pro 3 | GAIA | left, right, case | noise control, kind of noise cancelling, game mode, two devices, microphone, gestures |
| EarFun Air Pro 4 | GAIA | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), in-ear detection, microphone, automatic power off, gestures |
| EarFun Air Pro 4+, EarFun Air Pro 4+AI | GAIA | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), microphone, automatic power off, gestures |
| EarFun Air Pro 5 | GAIA | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), microphone, automatic power off, gestures |
| EarFun Air S | GAIA | left, right | noise control, game mode, gestures |
| EarFun Free 2S | GAIA | left, right | game mode, gestures |
| EarFun Wave Pro X | GAIA | one | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), automatic power off |
| EarFun Air 2 NC | own | left, right, case | noise control, game mode, spatial audio, two devices (shown), automatic power off, gestures |
| EarFun Air Life | own | left, right | game mode, automatic power off, gestures |
| EarFun OpenJump | own | left, right, case | game mode, spatial audio, two devices (shown), automatic power off, gestures |
| EarFun Clip | own | left, right, case | game mode, bass boost, two devices (shown), automatic power off, gestures |
| EarFun Clip 2 | own | left, right, case | game mode, bass boost, two devices (shown), automatic power off, gestures (shown) |
| EarFun Air Pro 4i | own | left, right, case | noise control, kind of noise cancelling, transparency, game mode, two devices (shown), automatic power off, gestures |
| EarFun Wave Life | own | one | noise control, game mode, two devices, automatic power off |
| EarFun Tune Pro | own | one | noise control, game mode, spatial audio, two devices, automatic power off |
| EarFun Wave Pro 2 | own | one | noise control, game mode, spatial audio, two devices, automatic power off |

Not opened, because their chips speak other protocols: EarFun Air, Air 2, Air Pro 2, Air Pro SV, Free 1S, Free Pro 2 and Wave Pro. SOUNDPEATS
Capsule3 Pro and Pro+ speak QCY's protocol over Bluetooth LE. The Free 2S also exists with another chip under the same name; that one does not answer.

## 1MORE

- **Source:** PairFree `67877f47`, `docs/1more/PROTOCOL.md` and `data/1more/`: a reading of 1MORE 2.0.0 and 2.1.3 and of 1MORE Life 5.0.3 that names files and classes, and
  1MORE's own product list. **Official.** An owner of a PistonBuds PRO Q30 says that battery, noise modes, equalizer, gestures and game mode work with that program (its issue 63).
- **Frames:** `11 01 command(2) length(2) sequence(2) xor payload` on the serial port; answers begin with `01 00` or `01 01`. PairFree found it better not to insist on the XOR of an
  answer, and 1MORE's apps do not look at it. We take an answer with a wrong XOR only when it is short and to a question that we ask.
- **Sent:** greeting 004D, batteries and firmware 004E, noise control 005F/005E, equalizer preset 006A/0069, connection 006C/006B, spatial audio 0083/0082, taking an earbud out 0063/0062,
  gestures 0087/0084; read only: two devices 0077 (a change restarts the earbuds).
- **Recognised by** the whole name and the serial port, then by the greeting's frame. "1MORE PistonBuds Pro" and "1MORE PistonBuds PRO" are two models, so there upper and lower case count.
- **Closed:** the 22 numbered presets of the ColorBuds 2 and ComfoBuds Pro and gestures for both earbuds at once (not built); own curves, lights, sleep detection, the wake word, hearing one's own voice;
  the S52 and S22Ultra (1MORE's app reaches them over another platform). Better sound (LDAC) may end when the earbuds are put away: the maker's app says so.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| 1MORE Aero | left, right, case | noise control, equalizer preset, spatial audio, what happens when an earbud is taken out, two devices (shown), gestures |
| 1MORE AERO Q32 | left, right, case | noise control, equalizer preset, connection, spatial audio, two devices (shown), gestures |
| 1MORE ColorBuds 2 | left, right, case | noise control, spatial audio, what happens when an earbud is taken out |
| 1MORE ComfoBuds 2 | left, right, case | equalizer preset, game mode, spatial audio, what happens when an earbud is taken out |
| 1MORE ComfoBuds Mini, 1MORE ComfoBuds Mi | left, right, case | noise control, what happens when an earbud is taken out |
| 1MORE ComfoBuds Pro | left, right, case | noise control, spatial audio, what happens when an earbud is taken out |
| 1MORE EVO | left, right, case | noise control, equalizer preset, connection, what happens when an earbud is taken out, two devices (shown) |
| 1MORE Fit | left, right, case | equalizer preset, game mode, spatial audio, what happens when an earbud is taken out, two devices (shown), gestures |
| 1MORE Fit SE | left, right, case | spatial audio, gestures |
| 1MORE G50 | one | equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE HQ20 | one | equalizer preset, game mode, two devices (shown) |
| 1MORE HQ31 | one | noise control, equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE HQ36 | one | noise control, equalizer preset, connection, two devices (shown) |
| 1MORE HQ51 | one | noise control, equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE HQ60 | one | noise control, equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE NANO | one | equalizer preset, two devices (shown) |
| 1MORE PistonBuds Pro | left, right, case | noise control, equalizer preset, game mode, spatial audio, what happens when an earbud is taken out |
| 1MORE PistonBuds PRO Q30, 1MORE PistonBuds PRO | left, right, case | noise control, equalizer preset, game mode, spatial audio, two devices (shown), gestures |
| 1MORE Q12 | left, right, case | equalizer preset, game mode, two devices (shown), gestures |
| 1MORE Q21 | left, right, case | noise control, equalizer preset, connection, two devices (shown), gestures |
| 1MORE Q22 | left, right, case | noise control, equalizer preset, connection, two devices (shown), gestures |
| 1MORE Q50 | left, right, case | noise control, equalizer preset, connection, what happens when an earbud is taken out, two devices (shown), gestures |
| 1MORE S-31 | left, right, case | equalizer preset, gestures |
| 1MORE S10AI | left, right, case | equalizer preset, game mode, gestures |
| 1MORE S10S | left, right, case | equalizer preset, game mode, gestures |
| 1MORE S11 | left, right | equalizer preset, game mode, gestures |
| 1MORE S12 | left, right | equalizer preset, game mode, gestures |
| 1MORE S15 | left, right, case | equalizer preset, connection, spatial audio, two devices (shown), gestures |
| 1MORE S20 | left, right, case | equalizer preset, connection, gestures |
| 1MORE S20NOVA | left, right, case | equalizer preset, connection, two devices (shown), gestures |
| 1MORE S20PRO | left, right, case | equalizer preset, connection, two devices (shown), gestures |
| 1MORE S20Ultra | left, right, case | equalizer preset, connection, two devices (shown), gestures |
| 1MORE S21 | left, right, case | equalizer preset, connection, spatial audio, two devices (shown), gestures |
| 1MORE S21Air | left, right, case | equalizer preset, connection, two devices (shown), gestures |
| 1MORE S22 | left, right, case | equalizer preset, connection, two devices (shown), gestures |
| 1MORE S25 | left, right, case | equalizer preset, connection, spatial audio, two devices (shown), gestures |
| 1MORE S31 | left, right, case | equalizer preset, spatial audio, gestures |
| 1MORE S32 | left, right, case | equalizer preset, game mode |
| 1MORE S51, 1MORE Fit S51 | left, right, case | equalizer preset, game mode, two devices (shown), gestures |
| 1MORE S70 | left, right, case | equalizer preset, game mode, two devices (shown), gestures |
| 1MORE S90 | left, right, case | noise control, equalizer preset, connection, what happens when an earbud is taken out, two devices (shown), gestures |
| 1MORE SonoFlow | one | noise control, equalizer preset, two devices (shown) |
| 1MORE SonoFlow QC30 | one | noise control, equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE SonoFlow S | one | noise control, equalizer preset, connection, spatial audio, two devices (shown) |
| 1MORE SonoFlow SE | one | noise control, equalizer preset, two devices (shown) |
| 1MORE Z30 | left, right, case | batteries and firmware only |

## Technics

- **Sources:** PairFree `67877f47`, `docs/technics/PROTOCOL.md` (Technics Audio Connect 5.0.1, classes named: **official**), and benk7557/technics-az100-windows-app `fe4ce85` (MIT), which recorded that
  app with a **real EAH-AZ100E** and changed noise control, adaptive noise cancelling, the ambient style and the delay on it, each read back (2026-10-20 and 21).
- **Frames:** `05 5A length(2) command(2) payload`, lowest byte first; `5B` answers, `5D` reports. On the serial service of Airoha's chips (`00000000-0000-0000-0099-aabbccddeeff`), which many makers use, and where
  the same numbers mean other things.
- **So the model id comes first** (command 0). With an id that is not the model's nothing else is asked, not even a battery.
- **Sent:** model id 0000, which earbud leads 0CD4, batteries 0CD6 and 0040, noise control 000A/000B (with both strengths as they were told), adaptive 0067/0068, ambient style 0021/0022, equalizer 0901/0900, delay 003A/003B
  (AZ100), automatic power off 0006/0007.
- **Firmware** is not shown: the question for it has a number of the firmware updates.
- **Not sent on purpose:** 0030, "keep the noise control change". The real AZ100 kept changes without it, also in its case.
- **Closed:** noise control of the AZ40 and AZ40M2 (what a change carries is not known there); the delay on other models (a capability byte decides); LDAC, LE Audio (clears all pairings), two devices, wearing
  detection, gestures, the ear tip test.

| Model | Ids | Settings |
| :--- | :--- | :--- |
| EAH-AZ100 | A0 to A3 | noise control, adaptive noise cancelling, ambient style, delay (each tried by another project), equalizer preset, automatic power off |
| EAH-A1000 | C0 to C2 | noise control, adaptive noise cancelling, ambient style, equalizer preset, automatic power off |
| EAH-A800, AZ60, AZ60M2, AZ80 | 41 and 42; 50 to 53; 80 to 83; 70 to 73 | noise control, ambient style, equalizer preset, automatic power off |
| EAH-AZ70W | 10, 13, 14 | noise control, equalizer preset, automatic power off |
| EAH-AZ40, AZ40M2 | 60 to 63; 90 to 93 | ambient style, equalizer preset, automatic power off |

## Moondrop

Real earbuds, seen by projects that do not build on each other. Licences: MIT, GPL-3.0, MIT or Apache-2.0; facts only.

| Short | Project | What it saw |
| :--- | :--- | :--- |
| M1 | herikk04/moondrop-pc `4198d9a` | A Space Travel 2 over the serial port: batteries, modes and presets, each change read back |
| M2 | guwen777/Mooncontroller `681c2bb` | A Space Travel 2 and a Golden Ages 2 over Bluetooth LE: the same bytes for the modes |
| M3 | shitodcy/moondrop-space-travel-linux `2e1c917` | A recording of Moondrop's app with a first Space Travel; its three presets changed from Linux |
| M4 | ARelaxedScholar/jericho-falls `ab7bd18` | Answers of an EDGE (1.4.0), EVO 2 (1.2.0) and MIRAGE (3.5.2) over the serial port |
| M5 | huime180/MiuixMoondrop `7ef7b02` | An EDGE: one battery, and the modes set and heard |
| P | PairFree `67877f47`, `docs/moondrop/`, `data/moondrop/reports/` | Moondrop's app 2.28.0 (**official**; its names are shortened), and reports of a Space Travel 2 and a PILL (1.6.0) |

- **Frames:** GAIA as for SOUNDPEATS, vendor `001D`; the number is feature, kind and command. A greeting `FF 01 00 00 00 0A 03 00` comes first, as in the app.
- **Sent:** the greeting 0300, firmware 0005, batteries 1A01, noise control 1003 and 1004, equalizer preset 0A02 and 0A03.
- **Noise control is told as 0, 1, 2 and set as 1, 2, 4** (M1, M2 and M5 agree).
- **The presets of the Space Travel 2 and PILL have no names** in the app (its server has them), so they are "Preset 1" to "Preset 5" and "Custom" here. Those of the first Space Travel are named as in M3 and Gadgetbridge (`a0948ee`).
- **Closed:** noise control of the Pudding and MIRAGE (M4 and M5 give 1 and 4 opposite meanings; a person could settle it by listening); the Golden Ages 2 (only seen over Bluetooth LE);
  gestures (one change carries all of them, and P warns of a serial number in the answer); output level, codecs, two devices, curves; about 40 more names of the maker's catalogue whose answers nobody has shown.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| Space Travel | none told: its features do not have them (M3) | equalizer preset |
| Space Travel 2 | left, right | noise control, equalizer preset |
| PILL | left, right | equalizer preset (its list was read, a change was not tried) |
| EDGE | one | noise control |
| EVO 2 | left, right | none |
| Pudding, MIRAGE | left, right, case | none |

## Motorola

- **Source:** PairFree `67877f47`, `docs/motorola/PROTOCOL.md`: Moto Buds 2.001, classes named: **official**. An owner's report of moto buds 2 shows batteries and settings being answered; it does not say that a change worked.
- **Frames:** `HEAD length command type result length sequence payload CRC-32 TAIL` on Motorola's own service `fc9d9fe0-4899-11ee-be56-0242ac120002`.
- **Sent:** protocol version 0000, batteries 0005 (they also tell charging), noise control 0200/0201, equalizer preset 0302/0303, spatial audio 030A/030B, game mode 030E/030F, bass boost 031C/031D, in-ear detection 0402/0403.
- **Firmware** is not shown: it comes in one answer with three serial numbers.
- **Own curve (2027-01-01):** the preset "Manual" (63, shown as Custom) and its curve, read with 0305 (773) and written with 0306 (774), the report 0309 (777) read as the answer. Left and right gain, each band's type, frequency and Q go back as told;
  only a moved band's gain changes, in whole dB, -10 to +10 with five bands (moto buds 2 ultra, `five_band`) and -3 to +3 with ten. The change is refused while another preset is on. Nobody is known to have tried it. The list of sets (769) is not
  asked: earbuds without set 63 do not answer 773, and nothing is written without that answer.
- **Closed:** head tracking, high-resolution sound (excludes game mode), gestures, two devices, volume boost, volume protection, everything that measures the ear.

| Model | Settings |
| :--- | :--- |
| Moto Buds, moto buds bass, moto buds 2 | noise control, equalizer preset, game mode, bass boost, in-ear detection |
| Moto Buds +, moto buds 2 plus, moto buds 2 ultra | the same, and spatial audio |
| moto buds 2 fusion | noise control, equalizer preset, game mode, in-ear detection (an owner has no bass boost, though the app's list has it) |
| moto buds loop | equalizer preset, game mode, in-ear detection |

## Baseus

- **Source:** PairFree `67877f47`, a published reading of Baseus 2.18.0 for Android (`com.baseus.intelligent`, **official**), read 2027-01-01. `data/baseus/catalogue.json` has each model's transport, form, panel rows and other names
  (`DeviceManager.t`, `H0`, `Q0`); `docs/baseus/COMMANDS.md` the commands (`EarphoneFunctionShowFragmentNewUI.Query/Setting/ResultHandle`, `NoiseReduceDataModel`); `BaseusAnc.kt` the scenes and strengths of each
  model's noise control (`NoiseReduceDataModel.f`, `DeviceManager.l`); `docs/baseus/TRANSPORT.md` the two serial framings (`BluetoothDataWriteManager.c`, `HeadPhoneDataResolveManager.b`, `d` and `f`).
  Recordings of the app with a **real Bowie MH1**, firmware 1.0.18, are in `docs/baseus/PROTOCOL.md`.
- **Tried on a real one:** the Bowie MH1 alone, by somebody with the vendor's app, not with ours. The app and `dcx` say so for every model.
- **Frames:** `BA number payload` asks, `AA number payload` answers, on the serial port. The unwrapped models say nothing about the length, so only the answers whose length the app's handlers use are read
  (PairFree takes them from the MH1 for every model, which is an assumption); what comes with another is dropped and asked again. The wrapped models: `78 9C`, the length of the whole, `02`, a category, the
  length of the message, the message, and CRC-16/MODBUS of all before it, high byte first.
- **Sent:** firmware 19, battery 02, noise control 33/34, game mode 23/24, bass boost 53/54.
- **Earbuds' two batteries:** `docs/baseus/COMMANDS.md` says that the panel and the product decide which position of the `02` answer is which ear. No source says it
  for a model, so they are shown as earbud 1 and earbud 2, with no side. The `27` answer is the case or the main unit "where that panel consumes it", and no source
  says which panels do, so it is not asked for and no case battery is shown.
- **Noise control:** off `00 ff`, transparency `02 ff` (or the kind the earbuds last told), noise cancelling `01 scene`: adaptive 68, indoor 66, outdoor 67, commuting 65, travelling 6C, or a strength 1 to 10 where the
  app has a slider. A model for which the app has no list of scenes has one "noise cancelling", sent with `ff`. A value the model does not offer is shown as unrecognised and not replaced,
  as is noise cancelling reported with scene or strength `00`.
- **Closed:** the equalizer (a preset is written with its whole curve, and the curve cannot be read back), spatial audio, wind noise and buttons (not built), LDAC (drops the link), two devices, the volume limit,
  sleep mode, find sound, resets and pairing. The Sleep SK1 (other frames) and the test model are not listed. Bass BH1 NC and EH10 NC get "adaptive" from firmware 1.1.16 in the app; it is not offered, so one
  that reports it shows an unrecognised value.
- **Bluetooth LE models are not built** (83, of which 29 have noise control and 5 game mode). The app finds them in a Bluetooth LE scan by name; their address there is not the paired one, and no answer
  that may be read tells it (`AA80`, which holds an address, is on the never-sent list). device-center opens a second address only when something proves whose it is.

| Model | Form | Settings |
| :--- | :--- | :--- |
| Baseus AS01 | earbuds | batteries and firmware only |
| Baseus Bass 1+ | earbuds | batteries and firmware only |
| Baseus Bass BC1 | earbuds | batteries and firmware only |
| Baseus Bass BD1 | earbuds | batteries and firmware only |
| Baseus Bass BF1 | earbuds | batteries and firmware only |
| Baseus Bass BH1 | headphones | batteries and firmware only |
| Baseus Bass BH1 Air | headphones | noise control, game mode |
| Baseus Bass BH1 Lite | headphones | batteries and firmware only |
| Baseus Bass BH1 NC | headphones | noise control, game mode |
| Baseus Bass BP1 Pro | earbuds | noise control, game mode |
| Baseus Bass BS1 | earbuds | batteries and firmware only |
| Baseus Bass BS1 Lite | earbuds | batteries and firmware only |
| Baseus Bass BS1 NC | earbuds | noise control, game mode |
| Baseus Bass BS2 Lite | earbuds | batteries and firmware only |
| Baseus Bass E19s | earbuds | batteries and firmware only |
| Baseus Bass EH10 NC | headphones | noise control, game mode |
| Baseus Bass EP10 Pro | earbuds | noise control, game mode |
| Baseus Bass TWS 1 | earbuds | batteries and firmware only |
| Baseus Bowie E3 2025 | earbuds | batteries and firmware only |
| Baseus Bowie M3s | earbuds | noise control, game mode |
| Baseus Bowie MA10s | earbuds | noise control, game mode |
| Baseus Bowie MC1 | earbuds | batteries and firmware only |
| Baseus Bowie MC1 Pro | earbuds | batteries and firmware only |
| Baseus Bowie MC2 Air | earbuds | game mode |
| Baseus Bowie MC2 S | earbuds | game mode |
| Baseus Bowie MC2 S 先锋版 | earbuds | game mode |
| Baseus Bowie MF1 | earbuds | batteries and firmware only |
| Baseus Bowie MH1 | headphones | noise control, game mode, bass boost |
| Baseus Eli 15i Fit | earbuds | batteries and firmware only |
| Baseus Eli Sport2 | earbuds | batteries and firmware only |
| Baseus NoraClip Air | earbuds | game mode |
| Baseus AS01 Air | earbuds | batteries and firmware only |
| Baseus Bass BC1 Lite | earbuds | batteries and firmware only |
| Baseus Bass BC1 星光版 | earbuds | batteries and firmware only |
| Baseus Bass BC2 | earbuds | batteries and firmware only |
| Baseus Bass BC2s | earbuds | batteries and firmware only |
| Baseus Bass BF1 Lite | earbuds | batteries and firmware only |
| Baseus Bass BP1 NC | earbuds | noise control, game mode |
| Baseus Bass BP1 Ultra | earbuds | noise control, game mode |
| Baseus Bass BS2 NC | earbuds | noise control, game mode |
| Baseus Bass EP10 NC | earbuds | noise control, game mode |
| Baseus Bass EP10 Ultra | earbuds | noise control, game mode |
| Baseus Bass GH03 | headphones | game mode, bass boost |
| Baseus Bass W04 | earbuds | batteries and firmware only |
| Baseus Bass WM01s | earbuds | game mode |
| Baseus Bass WM02s | earbuds | game mode |
| Baseus BH1 NC Lite | headphones | noise control, game mode |
| Baseus Bowie M4s | earbuds | noise control, game mode |
| Baseus Bowie MC2 | earbuds | game mode |
| Baseus Bowie MC2 NC | earbuds | noise control, game mode |
| Baseus Bowie MP1 | earbuds | noise control, game mode |
| Baseus Bowie MS1 | earbuds | noise control, game mode |
| Baseus EH10 NC Lite | headphones | noise control, game mode |
| Baseus Inspire XC1 | earbuds | game mode |
| Baseus Inspire XH1 | headphones | noise control, game mode |
| Baseus Inspire XP1 | earbuds | noise control, game mode |

## Haylou

- **Sources:** two people who each have a **real S40** and do not take from each other (rule H2, two separate sources): Flopster101/HLControl `5066d36` (GPL-3.0; over the serial link on Linux, "confirmed
  working") and santiagorelancio/haylou-s40-windows `a2a335e` (MIT; over Bluetooth LE on Windows, each value written and read back). revolutedigital/haylou-s30-pro-windows `b87d65c` (MIT) has whole answers
  of a real S30 Pro in the same frame.
- **Frames:** `AA BB CC type operation length(2) sequence values DD EE FF`; an answer has a status before the sequence. A question carries a mask with one bit per value; we ask for one value at a time, because the
  whole state begins with the headphones' Bluetooth address.
- **Recognised by** the whole name "Haylou S40" and the serial service `FD3D`, which HL Control names as that of Haylou's maker. **Weak point:** HL Control opens the serial channel by its number, 10, and only then
  tries `FD3D` and the serial port. Nobody wrote down which service an S40 lists for channel 10. Without `FD3D` in its list the S40 is not opened.
- **Sent:** battery 02 (value 2); noise control 09 (value 9), written with 08 04; game mode 0B, 08 05; two devices 11, 08 09; wind noise reduction 14, 08 0C. Reported by itself: battery 0E 05, noise control 0E 08.
  An answer to a change is the same when the S40 ignores it, so only the value read back counts.
- **Closed:** LDAC (restarts the headphones), the equalizer (what is read back is not what was written), spatial audio (two kinds, and nobody says what they do), the strength of noise cancelling, wear detection and
  "anti-leak" (taken without any effect on a real S40), renaming, and HL Control's 16 other models, which its author does not have.

## QCY

- **Source:** PairFree `67877f47`, `docs/qcy/PROTOCOL.md`, `data/qcy/`: a reading of QCY 4.0.7 and QCY Audio 1.2.2 that names classes, and QCY's own control panels per model (**official**). Its reports hold what a
  **real** H3 Pro, T13 ANC2, MeloBuds N30 and N65 answered. lucianothesilva/qcy-menubar `645e6c1` and GMarzochi/QCY_H3_WIndowsEdition `0f98016` (both MIT) change noise control on their authors' own H3 and H3 Pro with
  the same bytes, the first also game mode.
- **Models with JieLi's chips** here; the others are below.
- **Link:** Bluetooth LE, Linux only: service `A002`, written on `0001`, told on `0002`. The LE address is taken only when its advert, under QCY's company number `521C`, holds the paired device's address; two more
  projects read that place from their own earbuds (hamidriaz1998/qcy `bf2ffa8`, Samakz777/qcy-pc `90c67ed`).
- **Frames:** the chip maker JieLi's: `FE DC BA flags operation length(2) sequence values EF`; an answer has a status before the sequence. QCY's own items go inside operation FF: `FE 01 item` asks, `item length value`
  changes. On the older models the battery and game mode are attributes of JieLi's (C1 asks, C0 changes).
- **Sent:** firmware 03 (older) or item 30; batteries attribute 0 or item 2F; noise control item 17 (mode, scene, strength); game mode attribute 5 or item 09; two devices item 24; dynamic equalizer 27; wind noise 2A;
  gestures item 2B, one per change. The scenes for noise, for the way to work and for indoors are all shown as "Noise cancelling"; choosing it sends back the scene (1 to 3) and strength
  (0 to 2) that the earbuds last told for it on this link, and the ones that QCY's panel begins with only when they told none. The level of transparency (up to 7) the same. So after a new
  connection with noise cancelling off, a strength chosen in QCY's app is not known and is replaced.
- **Closed:** the names that exist with two kinds of chip (among them
  QCY T13, T5, T7, T8, MeloBuds A30); LDAC, and two devices where a panel says that it switches LDAC (restarts); "sleep mode" (QCY's two apps read its byte the opposite way); noise control of the T13 ANC,
  T13 ANC2 and DT10 (goes with gains); gestures of the older models; every equalizer curve. **Weak point:** the earbuds ask questions of their own, and we do not answer them.

| Model | Items | Batteries | Settings |
| :--- | :--- | :--- | :--- |
| QCY AT02 | older | left, right, case | batteries and firmware only |
| QCY AilyBuds Clear | older | left, right, case | game mode |
| QCY AilyBuds E10 | older | left, right, case | game mode |
| QCY AilyBuds E20 | older | left, right, case | noise control (off and adaptive), wind noise reduction, game mode |
| QCY AilyBuds Lite | older | left, right, case | game mode |
| QCY AilyPods | older | left, right, case | game mode |
| QCY Ailypods Neo | older | left, right, case | batteries and firmware only |
| QCY Air | older | left, right, case | game mode |
| QCY ArcBuds Lite | older | left, right, case | game mode |
| QCY Buds | older | left, right, case | game mode |
| QCY Buds ANC | newer | left, right, case | noise control, game mode, gestures, two devices |
| QCY CT01 APP | older | left, right, case | game mode, two devices |
| QCY Crossky C10 | older | left, right, case | game mode, two devices |
| QCY Crossky C50i | newer | left, right, case | game mode, gestures |
| QCY Crossky GTR | older | left, right, case | game mode |
| QCY Crossky GTR2 | older | left, right, case | game mode |
| QCY DT08 | older | left, right, case | game mode |
| QCY DT10 | older | left, right, case | game mode |
| QCY Era 7 | older | one | game mode |
| QCY FairyBuds | older | left, right, case | game mode |
| QCY H2 | older | one | game mode |
| QCY H2 Pro | older | one | game mode |
| QCY H2APP PRO HEADSET | older | one | game mode |
| QCY H3 | older | one | noise control, game mode |
| QCY H3 ANC HEADSET | older | one | noise control, game mode |
| QCY H3 Lite | older | one | noise control, game mode |
| QCY H3 Lite ANC APP | older | one | noise control, game mode |
| QCY H3 PRO ANC | older | one | noise control, game mode |
| QCY H3 Pro | older | one | noise control, game mode |
| QCY H3S | older | one | noise control |
| QCY H3S EXTREME ANC | older | one | noise control |
| QCY HT12 MeloBuds N50 | older | left, right, case | noise control, game mode, two devices |
| QCY HT16 MeloBuds | newer | left, right, case | noise control, game mode, gestures, two devices |
| QCY HT20 MeloBuds NEO BT6 | newer | left, right, case | noise control, gestures, two devices |
| QCY M18 | older | left, right, case | batteries and firmware only |
| QCY MeloBuds N20 | newer | left, right, case | noise control, game mode, gestures, two devices |
| QCY MeloBuds N20 Pro | newer | left, right, case | noise control, gestures |
| QCY MeloBuds N30 | newer | left, right, case | noise control, game mode, gestures, two devices |
| QCY MeloBuds N50 | older | left, right, case | noise control, game mode, two devices |
| QCY MeloBuds N65 | newer | left, right, case | noise control, dynamic equalizer, gestures |
| QCY MeloBuds Neo | older | left, right, case | game mode |
| QCY T13 ANC | older | left, right, case | game mode |
| QCY T13 ANC2 | older | left, right, case | game mode |
| QCY T13 ANC2 APP | older | left, right, case | game mode |
| QCY T13 PRO ANC BT6 | newer | left, right, case | noise control, gestures, two devices |
| QCY T13 Plus | newer | left, right, case | noise control, game mode, gestures, two devices |
| QCY T13X | older | left, right, case | game mode |
| QCY T13X APP | older | left, right, case | game mode |
| QCY T17 | older | left, right, case | batteries and firmware only |
| QCY T19 | older | left, right, case | game mode |
| QCY T1C Pro | older | left, right, case | batteries and firmware only |
| QCY T29 APP | older | left, right, case | game mode |
| QCY T30 AIR | older | left, right, case | game mode |
| QCY T31 MeloBuds Neo | older | left, right, case | game mode |
| QCY T41 Motif | older | left, right, case | game mode |
| QCY T43 Buds | older | left, right, case | game mode |
| QCY TWS QT26 | older | left, right, case | game mode |
| QCY TWS QT27 | older | left, right, case | game mode |
| QCY TWS QT29 | older | left, right, case | game mode |
| QCY-T35 AilyBuds | older | left, right, case | game mode |
| QCY-T37 ANC AilyBuds | older | left, right, case | noise control (off and adaptive), wind noise reduction, game mode |

### QCY with other chips (2026-12-29)

- **Source:** the same reading of QCY's app and panels (**official**), sections 1 to 5. It names the chips as the app does; the app speaks to all of them like this except JieLi's. Beside it real devices: PairFree's reports of a
  MeloBuds Pro (2.0.6) and a T18 (1.0.98); GiorgioRafael/OpenQCY-Desktop `ee7e849` (MIT, `docs/protocol-research.md`) and hamidriaz1998/qcy `bf2ffa8` (MIT), each a MeloBuds N70 (3.0.13); Samakz777/qcy-pc `90c67ed` (MIT,
  `docs/PROCESSO-QCY-PC.md`), an HT05 (5.0.3). All three have the same service, characteristics and frames.
- **Link:** Bluetooth LE, Linux only: service `A001`, written on `1001`, told on `1002`. Three values are on characteristics of their own in that service: the firmware on `0007` (read), the batteries on `0008` (read, and told when they
  change), the gestures on `000D` (read, and written one at a time: a real T18 ignored a whole table). Our link carries them beside its own messages as number, length, value (`dc_protocol::address::Aside`). WuQi's update service has `1001` and `1002`
  too, so the service must be `A001`. Nothing is ever written on `0007` or `0008`, and no other characteristic is touched. The address is found as above.
- **Frames:** `FF length`, then `item length value`, one or more; `FE 01 item` asks.
- **Sent:** noise control item 17 (three bytes, as above) or, on the four oldest with noise control, item 0C with one byte: `02` off, `41` to `43`, `51` to `53` and `61` to `63` the scenes with their strength, `71` wind, `A0` to `A6` transparency. The scene and
  strength of a mode go back as the earbuds last told them on this link; without that, the panel's first. Game mode 09, two devices 24 and in-ear detection 06 (on 1, off 2), dynamic equalizer 27, wind noise 2A and spatial audio 2D (on 1, off 0).
- **Tried by others:** an HT05 took noise control, game mode and gestures and told each back (qcy-pc, section 7); noise control on an N70 (OpenQCY). On every other model nobody is known to have tried a change. The N70 takes a new noise control mode only
  1.5 to 2.5 s after the last one (hamidriaz1998); a change that comes too early is "not confirmed".
- **Closed:** QCY T5, QCY Crossky Link2, QCY MeloBuds A30, QCY T8S, QCY QT12, QCY T7, QCY T1C, QCY T2C, QCY T13, QCY T8: a product with JieLi's chip has the same name, or, for the Crossky Link2, one is a headset and one a pair of earbuds. LDAC; two devices on the MeloBuds Pro, HT08 MeloBuds Pro Plus, AilyBuds Pro+, HT10 Hires, Crossky
  R70 and C50S, where the panel says that LDAC ends it (restarts); "sleep mode"; the newer in-ear detection 2C (carries what the music and noise control do); balance, adaptive volume, touch sensitivity, lights; the gestures of the models with ZR's chips (a
  table of their own) and of names whose products differ in them; every equalizer curve (`000B`). What is never sent is the list of the newer JieLi models, checked by a test.
- **Weak point:** which chip an address has is also in its advert, and is not compared: the name decides. A model whose name is in the list and that answers in another form shows nothing.

| Model | Noise control in | Batteries | Settings |
| :--- | :--- | :--- | :--- |
| QCY AilyBuds E50 | three bytes | left, right, case | noise control (off/transparency/adaptive), wind noise reduction, game mode, spatial audio, gestures, two devices |
| QCY AilyBuds Pro | three bytes | left, right, case | noise control (off and adaptive), wind noise reduction, game mode, gestures |
| QCY AilyBuds Pro+ | three bytes | left, right, case | noise control (off and adaptive), wind noise reduction, game mode, gestures |
| QCY AilyPodsBuds Lite | three bytes | left, right, case | batteries and firmware only |
| QCY ArcBuds | one byte | left, right, case | noise control (not adaptive), game mode, gestures |
| QCY BARAM | three bytes | one | game mode, two devices |
| QCY C1 | three bytes | one | game mode |
| QCY C1 CANAL | three bytes | one | game mode |
| QCY C1 OPEN | three bytes | one | game mode |
| QCY C2 | three bytes | one | game mode |
| QCY CT03 | three bytes | left, right, case | batteries and firmware only |
| QCY CT06 BlueTooth 6.0 | three bytes | left, right, case | game mode, dynamic equalizer, gestures, two devices |
| QCY Crossky C30 | three bytes | left, right, case | game mode, spatial audio, gestures |
| QCY Crossky C30S | three bytes | left, right, case | game mode, spatial audio, gestures |
| QCY Crossky C50 | three bytes | left, right, case | game mode, dynamic equalizer, gestures, two devices |
| QCY Crossky C50S | three bytes | left, right, case | game mode, dynamic equalizer, gestures |
| QCY Crossky Link | three bytes | one | game mode |
| QCY Crossky R50 | three bytes | left, right, case | game mode, gestures, two devices |
| QCY Crossky R70 | three bytes | left, right, case | game mode, gestures |
| QCY DT06 | three bytes | left, right, case | game mode, gestures |
| QCY Era 5 | three bytes | one | noise control (off and transparency), game mode, spatial audio, two devices |
| QCY G1 | three bytes | left, right, case | game mode, gestures |
| QCY H2S Lite | three bytes | one | game mode, two devices |
| QCY H4 | three bytes | one | noise control (not adaptive), game mode |
| QCY H4 ANC HEADSET | three bytes | one | noise control (not adaptive), game mode |
| QCY HEROAD GT2 | three bytes | one | batteries and firmware only |
| QCY HT01 | three bytes | left, right, case | game mode, in-ear detection, gestures |
| QCY HT01C | three bytes | left, right, case | game mode, in-ear detection, gestures |
| QCY HT02 | three bytes | left, right, case | gestures |
| QCY HT03 | three bytes | left, right, case | game mode, gestures |
| QCY HT03S | three bytes | left, right, case | game mode, gestures |
| QCY HT07 ANC APP | one byte | left, right, case | noise control (not adaptive), game mode, gestures |
| QCY HT08 | three bytes | left, right, case | noise control, game mode, in-ear detection, gestures, two devices |
| QCY HT08 MeloBuds Pro Plus | three bytes | left, right, case | noise control, game mode, gestures |
| QCY HT10 Hires ANC APP | three bytes | left, right, case | noise control (off and adaptive), wind noise reduction, game mode, gestures |
| QCY HT10ANC APP | three bytes | left, right, case | noise control (off and adaptive), wind noise reduction, game mode, gestures |
| QCY HT19 MeloBuds DUAL BT6 | three bytes | left, right, case | noise control, wind noise reduction, game mode, gestures, two devices |
| QCY HT27 | three bytes | left, right, case | batteries and firmware only |
| QCY Heroad V200 | three bytes | one | batteries and firmware only |
| QCY Heroad VT200 | three bytes | one | batteries and firmware only |
| QCY M10 | three bytes | left, right, case | batteries and firmware only |
| QCY MeloBuds HT18 Lite | three bytes | left, right, case | noise control, wind noise reduction, game mode, gestures, two devices |
| QCY MeloBuds N60 | three bytes | left, right, case | noise control, wind noise reduction, game mode, gestures, two devices |
| QCY MeloBuds N70 | three bytes | left, right, case | noise control, wind noise reduction, game mode, gestures, two devices |
| QCY MeloBuds N70i | three bytes | left, right, case | noise control, wind noise reduction, game mode, gestures, two devices |
| QCY MeloBuds Pro | three bytes | left, right, case | noise control, game mode, gestures |
| QCY Melobuds ANC | one byte | left, right, case | noise control (neither adaptive nor wind), game mode, gestures |
| QCY QT10 | three bytes | left, right, case | gestures |
| QCY QT10 Pro | three bytes | left, right, case | game mode, gestures |
| QCY QT10S | three bytes | left, right, case | gestures |
| QCY QT11 | three bytes | left, right, case | game mode, gestures |
| QCY QT12S | three bytes | left, right, case | batteries and firmware only |
| QCY QT16 | three bytes | left, right, case | game mode, gestures |
| QCY RACE | three bytes | left, right, case | game mode, gestures, two devices |
| QCY T11S | three bytes | left, right, case | game mode, in-ear detection, gestures |
| QCY T17S | three bytes | left, right, case | game mode, gestures |
| QCY T18 | three bytes | left, right, case | batteries and firmware only |
| QCY T1S | three bytes | left, right, case | batteries and firmware only |
| QCY T1X | three bytes | left, right, case | gestures |
| QCY T3 | three bytes | left, right, case | gestures |
| QCY T33 APP | three bytes | left, right, case | game mode, spatial audio, gestures |
| QCY T4 | three bytes | left, right, case | batteries and firmware only |
| QCY T4S | three bytes | left, right, case | gestures |
| QCY T5 Pro | three bytes | left, right, case | gestures |
| QCY T5S | three bytes | left, right, case | gestures |
| QCY T6 | three bytes | left, right, case | batteries and firmware only |
| QCY T7S | three bytes | left, right, case | gestures |
| QCY T9 | three bytes | left, right, case | batteries and firmware only |
| QCY T9S | three bytes | left, right, case | gestures |
| QCY TWS HT05 | one byte | left, right, case | noise control (neither adaptive nor wind), game mode, gestures |
| QCY TWS HT07 | three bytes | left, right, case | game mode, gestures |
| QCY-T22APP | three bytes | one | game mode |

## TOZO

- **Source:** PairFree `67877f47`, `docs/tozo/PROTOCOL.md`, `data/tozo/`: a reading of TOZO 5.5.2 and 5.5.3 that names classes (**official**), TOZO's own product list, and recordings of the maker's app with a **real
  AeroSound6 Pro**; a report of a real NC9 Pro. OurKode/tozo-control `edb421b` (GPL-3.0; its author's AeroSound3) sends the same bytes for noise control and game mode; vvr3ddy/tozo-eq `4908681` (MIT) has frame and
  advert from a real Open EarRing.
- **Link:** Bluetooth LE, Linux only: written on `B611`, told on `B612`, in whatever service holds them. The LE address is taken only when its advert holds the paired device's address and the letters `WR` or `WOER`.
  The charging case adverts in the same way and has the same two characteristics; the maker's app knows it by a byte of 09 to 0C after `WR`, and such an address is not opened.
- **Frames:** `command(2) length payload sum`. 00xx asks, 10xx changes (answered with a status), 20xx is told by itself.
- **Sent:** firmware 0001, batteries 0002, noise control 0030 with a command per mode (1004 off and noise cancelling, 1005 transparency, 1007 against wind, 1011 adaptive), game mode 0006/1006, in-ear detection
  0016/1016, two devices 0025/1025, gestures 0003/1003 (all eight at once, the other seven as they were told).
- **On Airoha's SDK** (TOZO-NC2, -NC7, -T20 and their Pro, Plus and Max forms of the NC7 and NC9; section 10.1, `AirohaBlemanager`, `HeadsetAirohaControl`): opened only with Airoha's serial service listed. Sent: which earbud leads 0CD4 and that earbud's battery 0CD6. The other earbud's battery is not asked for (it needs a command that passes others on), and the page says that the model does not report it. Nobody that we know of has tried one.
- **Noise control of these is closed (2027-01-01).** TOZO's app writes `0E06 00 0A <filter> 00 01` for noise cancelling (mode byte 0), and all its 25 products on this SDK are on AB1562 chips (`data/tozo/server_products.json`). The same project's reading of JBL's app has mode 1 on the AB1562 (`docs/jbl/PROTOCOL.md`, "Noise on"), and a real Wave Beam 2 dropped its link on 0 (issue 317). Known harm stays closed (H2); the off and transparency writes of the same command are closed with it, as one noise control is not offered by halves. Open it only with a source that says what mode byte a TOZO AB1562 takes.
- **`0CD6` has two readings.** TOZO's says the agent's level and then its partner's; Airoha's own SDK stage as read in JBL's, Denon's, Dell's and Fairbuds' apps says status, the role that was asked about, and its level, which also matches the question having a role byte. The second is followed, and only an answer about the asked role (0) is taken, as TOZO's reading would put another level there.
- **`TOZO-NC9`, `-NC9 Pro`, `-T10`, `-T10S`, `-T6`, `-T6S` are closed altogether:** each name is sold on TOZO's own protocol and on Airoha's SDK, which the advert's mark tells apart, and our link does not pass the mark on.
- **Closed:** the models on JuXin's protocol (Gaming Pods, T9, T9S); names that exist with both; cases and speakers; noise control of the NC9 Pro and
  Open X2 Pro (their mark "only anc normal" is explained nowhere) and the modes "leisure" and "custom pattern"; gestures of the models that keep some of theirs fixed; spatial audio and LDAC (may restart the
  earbuds); the equalizer's presets (the curve of the person's own is above).
- **Weak points:** a real NC9 Pro did not advertise while it was connected, and was reached on its classic address; our link does not try that, so it will find no channel there. Older earbuds have the two characteristics
  under a long number of the maker's own, which we do not look for. The TOZO HT3 also talks over a serial channel (PatrickFanella/tozo-control `56a3891`); not built, because the service is not named.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| TOZO NC9 Pro | left, right | game mode, gestures, two devices |
| TOZO A1 | left, right | game mode, gestures |
| TOZO A3 | left, right | batteries and firmware only |
| TOZO A5 NC | left, right | noise control, game mode, gestures, two devices |
| TOZO AeroSound | left, right | noise control, game mode |
| TOZO AeroSound Pro | left, right | noise control, game mode, gestures, two devices |
| TOZO AeroSound2 | left, right | noise control, game mode |
| TOZO AeroSound3 | left, right | noise control, game mode, gestures |
| TOZO AeroSound4 | left, right | noise control, game mode, gestures |
| TOZO AeroSound6 Pro | left, right | noise control, game mode, in-ear detection, gestures, two devices |
| TOZO Agile Dots | left, right | batteries and firmware only |
| TOZO Agile Dots 2 | left, right | batteries and firmware only |
| TOZO Agile Nova | left, right | game mode |
| TOZO Agile Solo | left, right | game mode |
| TOZO Agile Vela | left, right | game mode, gestures |
| TOZO Anybuds Fits | left, right | batteries and firmware only |
| TOZO Anybuds Pro | left, right | noise control |
| TOZO Color Pods | left, right | noise control, game mode |
| TOZO Crystal Buds | left, right | batteries and firmware only |
| TOZO Crystal Pods | left, right | noise control, game mode, gestures |
| TOZO E1 | left, right | game mode |
| TOZO E2 | left, right | game mode |
| TOZO E20 | left, right | batteries and firmware only |
| TOZO E21 | left, right | batteries and firmware only |
| TOZO E3 | left, right | game mode, gestures |
| TOZO Golden X1 | left, right | noise control |
| TOZO H10 | one | noise control |
| TOZO H100 | one | batteries and firmware only |
| TOZO H20 | one | noise control, game mode, two devices |
| TOZO HA1 | one | batteries and firmware only |
| TOZO HT1 | one | batteries and firmware only |
| TOZO HT2 | one | noise control |
| TOZO HT3 | one | noise control, game mode |
| TOZO NC11 | left, right | noise control, game mode, gestures |
| TOZO NC20 | left, right | noise control, game mode, in-ear detection, gestures, two devices |
| TOZO NC20 Pro | left, right | noise control, game mode, in-ear detection, gestures, two devices |
| TOZO NC3 | left, right | noise control, game mode |
| TOZO NC9 | left, right | noise control, game mode |
| TOZO O2 | left, right | batteries and firmware only |
| TOZO Open EarRing | left, right | game mode |
| TOZO Open EarRing 2 | left, right | game mode, gestures |
| TOZO Open X2 Pro | left, right | game mode, gestures, two devices |
| TOZO OpenBuds | left, right | batteries and firmware only |
| TOZO OpenEgo | left, right | batteries and firmware only |
| TOZO OpenReal | one | batteries and firmware only |
| TOZO OpenRhyme | left, right | game mode |
| TOZO OpenRhyme 2 | left, right | game mode, gestures |
| TOZO OpenWear | left, right | game mode, gestures |
| TOZO OpenZeo | left, right | game mode |
| TOZO QuietFit | left, right | noise control, game mode, gestures |
| TOZO T10 | left, right | batteries and firmware only |
| TOZO T10S | left, right | game mode |
| TOZO T12S | left, right | batteries and firmware only |
| TOZO T20 | left, right | batteries and firmware only |
| TOZO T21 | left, right | batteries and firmware only |
| TOZO T6 | left, right | batteries and firmware only |
| TOZO T6S | left, right | game mode |
| TOZO Tonal Dots | left, right | batteries and firmware only |
| TOZO Tonal Fits | left, right | batteries and firmware only |
| TOZO Tonal Pods | left, right | batteries and firmware only |
| TOZO Z6 | left, right | batteries and firmware only |
| TOZO-A1 | left, right | batteries and firmware only |
| TOZO-T12 | left, right | batteries and firmware only |
| TOZO-NC2 | leading earbud | batteries and firmware only |
| TOZO-NC2 Pro | leading earbud | batteries and firmware only |
| TOZO-NC7 | leading earbud | batteries and firmware only |
| TOZO-NC7 Pro | leading earbud | batteries and firmware only |
| TOZO NC7 | leading earbud | batteries and firmware only |
| TOZO NC7 Pro | leading earbud | batteries and firmware only |
| TOZO-NC9 Plus | leading earbud | batteries and firmware only |
| TOZO-NC9 Pro Max | leading earbud | batteries and firmware only |
| TOZO-T20 | leading earbud | batteries and firmware only |

## Older Pixel Buds

- **Source:** PairFree `67877f47`, [`docs/pixel/PROTOCOL.md`](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L172), sections 2.2, 3, 4, 5.2, 5.3 and 7: a
  reading of Google's Pixel Buds app 1.0.990706425 that names its classes (**official**). shu-vro/openbuds `db6d2ca` reads the same app the same way. No recording of a real pair is known to anyone.
- **Link:** a serial channel of their own, service `3a046f6d-24d2-7655-6534-0d7ecb759709`; the later Pixel Buds have another one ([pixel-id-audit.md](pixel-id-audit.md)). The earbuds say their device type (1 or 2), and
  nothing more is asked when it is not the one that goes with the name.
- **Frames:** `group code length(2) protobuf`. Group 135 has the settings: code 8 asks, 9 changes, 10 is the value.
- **Sent:** the opening 4; the questions and changes of settings 1 in-ear detection, 5 Adaptive Sound, 11 touch controls and 12 bass boost on both, 6 sharing detection and 9 attention alerts on the 2020 model, 13 loudness compensation and
  14 bass level (-1 to 4, sent as one more, as Google's slider does) on the A-Series. A kind of alert is sent together with the alerts on, as Google's app does.
- **Closed:** the touch actions of the 2020 model (Google's app writes back only what is there), settings 2, 3 and 7 (read there, never written), "setup finished", diagnostics, and the groups for updates, crash reports and statistics.
- **Weak points:** device type 1 is the 2020 model only by elimination. Without this channel the earbuds stay a Fast Pair device with their battery.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| Pixel Buds (2020) | left, right, case | Adaptive Sound, bass boost, in-ear detection, touch controls, sharing detection, attention alerts (crying baby, barking dog, sirens) |
| Pixel Buds A-Series | left, right, case | Adaptive Sound, bass boost, bass level, loudness compensation, in-ear detection, touch controls |

## Beats

- **Source:** PairFree `67877f47`, [`docs/apple/B2P.md`](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/apple/B2P.md#L30) and `data/apple/devices.json`: a reading of the Beats app 2.12 that names
  the functions of `libB2pAdapter.so`, and what each model has from the app's `products_descriptor.json` (**official**). Nobody is known to have tried it on a real one.
- **Link:** the serial port (`1101`). On Linux the link of the AirPods comes first ([airpods-id-audit.md](airpods-id-audit.md)): it has more, and real devices were seen on it. Windows and macOS have no such link here, so Beats are read over the
  serial port there. They are recognised by their whole name or by Apple's product id, and the product id that they answer must be the model's.
- **Frames:** `FF B2 length 00 sequence command(2) payload CRC-32`, the low byte first. An answer has the command's number and one more.
- **Sent:** product id 013A; battery 0152; noise cancelling with one earbud 047C, changed with 047E; the sounds of the case 050C, changed with 050A; the question for in-ear detection 014C.
- **Closed:**
  - *Noise control* (015A): the document guesses how the headphones' two answers to the question 0158 are to be read, so no change could be confirmed. It needs a recording.
  - *Changing in-ear detection* (014A): the document gives off as 0 in one place and as 1 in another; 2 is on in both. So 2 is shown as on, any other value as not recognised and never as off, and it is not changed. A wrong value here does little harm, so "Try it" is possible later; a recording is better.
  - *The microphone* (014E): three values that nobody names.
  - Restart, factory reset, the name, the block with the serial numbers; the press-and-hold modes and the end of a call, whose layouts are not known.
- **Not built:** Powerbeats 3, Solo 3, Studio 3, Beats X and Flex, which have another frame, and Beats 360.
- **Late answers:** no source says that an answer has the sequence number of its question. So when a question from before a change got no answer, the next answer to the same one confirms nothing, and the question goes out
  once more. The same holds for every brand on this page.
- **Weak points:** the battery is one level for both earbuds; what the other bytes say is not known.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| Beats Fit Pro | one | noise cancelling with one earbud |
| Beats Solo 4 | one | battery only |
| Beats Solo Buds | one | sounds of the case |
| Beats Solo Pro | one | battery only |
| Beats Studio Buds | one | battery only |
| Beats Studio Buds Plus | one | battery only |
| Beats Studio Pro | one | battery only |
| Powerbeats 4 | one | battery only |
| Powerbeats Fit | one | noise cancelling with one earbud |
| Powerbeats Pro | one | battery only |
| Powerbeats Pro 2 | one | noise cancelling with one earbud, sounds of the case |

## JBL with Airoha's chips

The other JBL models are in [jbl-id-audit.md](jbl-id-audit.md).

- **Source:** gijogadds/JBL-Headphones `797cb5a`: files of JBL Headphones 5.38.2, `data/product_list.json` (names, product ids, control classes) and `data/models/*.json` (what each model has) (**official**). PairFree `67877f47`,
  [`docs/jbl/PROTOCOL.md` section 10](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jbl/PROTOCOL.md#L769): the commands, read from JBL Headphones 5.37.10 by class (**official**).
- **Real devices of others** (PairFree, `data/jbl/reports`): a Live Buds 3 with firmware 8.1.5, a Tour Pro 3 with 6.0.1 and a Wave Beam 2 with 0.4.6.0 answered what is asked here. The owner of the Wave Beam 2 changed noise cancelling; with the
  form of the later chips the earbuds had dropped the link. On every other model, and for every other setting, nobody is known to have tried a change.
- **Link:** a serial channel of the chip maker's, service `00000000-0000-0000-0099-AABBCCDDEEFF`, on Linux, Windows and macOS. A device that does not list it stays a Fast Pair device: an owner's Tune 770NC did not (PairFree issue 247).
- **Frames:** `05 type length(2) command(2) payload`, the low byte first, as Technics.
- **Order:** the name of the chip first (`0A00`, key 1002), then the product id in the place where that chip has it (key 1003 or F500; `1C09` on the AB1562), which must be the model's. Before both are known no setting is asked for, and with a chip that
  nobody knows none ever. The question for the chip is the first of the app's own connector for every model with a class of `u3.airoha` or `LeaAhBaseControl`; PairFree names all eleven of these (L771-L778, L833-L837).
- **Model and chip decide together.** Real ones have an AB1577S (Live Buds 3), an AB1585 (Tour Pro 3) and an AB1562E (Wave Beam 2): with another chip nothing is asked for and nothing changed. For the other eight neither the maker's list nor a report names
  the chip; the app asks each device and uses the form of the chip it finds, and so do we.
- **Harm seen, never sent:** noise control in the form of the later chips to a Wave Beam 2. No form of that model has it, and a test names it.
- **Sent:** firmware 1C07, which earbud leads 0CD4, batteries 0CD6, case 000B; noise control 0901 (read) and 0E06, in the form of the chip; the chip's settings 2C83 (read) and 2C82: 9 voice prompts, 7 VoiceAware, and on the Live Buds 3 and Tour
  Pro 3 1 automatic power off; spatial sound 0013 and 0012 on the Live Buds 3.
- **Closed:**
  - *Touch controls and the equalizer*: they are written to the keys that the chip stores (0A01, 0A0A), and passed on to the other earbud with 0D01. The same commands reach every other key of the chip. PairFree's list for these models has them under what it never sends by itself.
  - *Smart Audio & Video* (1101): the command is that of the keys, which also turns the device off and resets it.
  - *Adaptive noise cancelling* (0E17): the answer to a change looks like the answer to the question.
  - *In-ear detection* (setting 2): the Live Buds 3 and Tour Pro 3 answer for it, but their files have no card of it.
  - *SafeSound, the sound limiter, Personi-Fi*: hearing. *Hi-Res, LE Audio*: they drop the link. *Finding the earbuds*: a sound in the ear.
- **Not built yet:** balance and the levels of noise cancelling and Ambient Aware (sliders, which this page does not have).
- **Left out:** the Quantum models (a dongle, and settings of their own), Club Pro+, Reflect Mini NC and Live Free NC+ (no file says what they have).
- **Weak points:** on a model with an AB1562 or AB1563 (the Wave Beam 2 has one) only the leading earbud's battery is shown, and the other one says that the model does not report it, because it is reached only with 0D01; over Fast Pair it was shown before. Which chip the Tune models have is not known.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| JBL Tune 670NC | one | noise control, VoiceAware, voice prompts |
| JBL Tune 770NC | one | noise control, VoiceAware, voice prompts |
| JBL Tune 775NC | one | noise control, VoiceAware, voice prompts |
| JBL Tune 777NC | one | noise control, VoiceAware, voice prompts |
| JBL Live Buds 3 | left, right, case | noise control, spatial audio, VoiceAware, voice prompts, automatic power off |
| JBL Tour Pro 3 | left, right, case | noise control, VoiceAware, voice prompts, automatic power off |
| JBL Endurance Race 2 | left, right, case | noise control, VoiceAware, voice prompts |
| JBL Wave Beam 2 | leading earbud, case | noise control, VoiceAware, voice prompts |
| JBL Vibe Beam 2 | left, right, case | noise control, VoiceAware, voice prompts |
| JBL LIVE FREE 2 TWS | left, right, case | noise control, VoiceAware, voice prompts |
| JBL Reflect Aero | left, right, case | noise control, VoiceAware, voice prompts |

## Shokz

- **Source:** the maker's app, Shokz 6.3.0 for Android, as read by PairFree `67877f47` (`docs/shokz/PROTOCOL.md`, `data/shokz/research/FINDINGS.md`, sections 1, 2, 3 and 5), which names the classes and screens (rule H2, one official
  source). Gadgetbridge `a96c488` (`service/devices/shokz`) asks the batteries the same way and reads a level the same way. Read 2027-01-01.
- **Tried on a real one:** by nobody that we know of. The app and `dcx` say so.
- **Link:** the serial service the model's app takes: the serial port for the OpenFit and OpenFit SE, `FC4A` for the newer ones, `FEF0` for the rest. Recognised by the whole Bluetooth name.
- **Frames:** `A5 5A`, the length, a CRC-16/MAXIM and fields of four bytes: the direction (1 set, 2 get, 3 told by the earbuds), the command and the value.
- **Sent:** firmware 02, batteries 03, case 0B; for each setting its own read, and a change (the command with bit `0x4000`) with one byte and three bytes of 0. A change counts when the value is read back.
- **Battery:** the earbuds tell a level of 1 to 9, which is 20 to 100 percent; the case a percentage. The app's formula makes 0 into 10 percent, but the same project's session takes 1 and above alone, so 0 is shown as not known.
- **Never sent:** what resets, renames, finds the earbuds by sound, erases what is stored, sets up Wi-Fi or updates the firmware. Each has its reason in `guard.rs`.
- **Not built:** the button controls (one choice writes two messages), the equalizers (another page), automatic power off, and two devices at once (turning it off needs this computer's address).
- **Left out:** the original OpenRun Pro, which speaks another protocol, and names too short to be told from another device. The case of the OpenFit 2 AI is read on another scale, so it is not shown.
- **Needed from an owner:** a recording of the app with one model, with its firmware: the opening answers, and one change of each setting with the value read back.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| OpenFit by Shokz | left, right, case | batteries and firmware only |
| OpenFit SE by Shokz | left, right, case | batteries and firmware only |
| OpenFit Air by Shokz | left, right, case | volume on hold, ignoring touches while fitting |
| OpenFit Air SE by Shokz | left, right, case | volume on hold, ignoring touches while fitting |
| OpenFit 2 by Shokz | left, right, case | spatial audio |
| OpenFit 2+ by Shokz | left, right, case | spatial audio, call noise reduction |
| OpenFit 2 SE by Shokz | left, right, case | spatial audio |
| OpenFit Pro by Shokz | left, right, case | noise control, spatial audio, in-ear detection, audio delay |
| OpenFit 2 AI by Shokz | left, right | batteries and firmware only |
| OpenFit Air 2 by Shokz | left, right, case | call noise reduction, audio delay |
| OpenDots ONE by Shokz | left, right, case | spatial audio, in-ear detection, call noise reduction |
| OpenDots ONE SE by Shokz | left, right, case | spatial audio, in-ear detection, call noise reduction |
| OpenDots 2 by Shokz | left, right, case | spatial audio, in-ear detection, drop alert, both channels in one earbud, either earbud in either ear |
| OpenDots Air by Shokz | left, right, case | spatial audio, in-ear detection, call noise reduction, either earbud in either ear |
| OpenRun Pro 2 by Shokz | one | batteries and firmware only |
| OpenRun Pro 2s by Shokz | one | spatial audio |
| OpenRun Air 2 by Shokz | one | call noise reduction |
| OpenSwim Pro by Shokz | one | batteries and firmware only |
| OpenSwim Pro 2 by Shokz | one | batteries and firmware only |
| OpenTri by Shokz | one | batteries and firmware only |
| OpenMeet by Shokz | one | button sounds, busy light, refusing calls, mute reminder |
| OpenMeet2 by Shokz | one | button sounds, busy light, refusing calls, mute reminder, lift to mute |
| OpenComm2 by Shokz_II | one | batteries and firmware only |
| OpenComm2 by Shokz_MER | one | batteries and firmware only |

## Skullcandy

- **Source:** the maker's app, Skullcandy 5.0.6 for Android, as read by PairFree `67877f47` (`docs/skullcandy/PROTOCOL.md`, sections 9, 14 and 16), which names the classes (rule H2, one official source). Read 2027-01-01.
- **Tried on a real one:** by nobody that we know of. The app and `dcx` say so.
- **Link:** Airoha's serial service as the SDK has it for the Rail, `FFEEDDCC-BBAA-9988-7766-554433221100`. The Rail ANC's entry cannot be read and is taken to be the same: a Rail ANC that does not list it is not opened. The name alone ("Rail") opens nothing.
- **Frames:** Airoha's RACE, as JBL's models with these chips.
- **Sent:** which earbud leads 0CD4, its battery 0CD6, the case 000B.
- **Noise control is closed (2027-01-01).** The reading writes filter 4 for transparency and reads 9 to 11 as it. On Airoha's chips 4 is a noise cancelling filter, so the reading contradicts itself; and it writes mode byte 0, which a real AB1562 of another maker dropped its link on.
- **Battery:** the leading earbud and the case. The other earbud's comes only after asking to be told of changes, which is not sent; the page says that the model does not report it.
- **Not built:** the strength sliders, multipoint (no read of it), buttons, equalizer, voice control.
- **Left out:** the other models of the app: Grind, Grind Fuel, Push Active and Crusher ANC 2 speak text lines (`AT.UIAUDIO`) whose reply lines do not say which setting they answer; Method 360 and 540 ANC and Crusher 1080 ANC speak Skullcandy's own remote calls, some behind a second pairing; the Qualcomm and BES models and the rest have no service named for them.
- **Needed from an owner:** a recording of the app with one of them: the service it opens, the battery answers, and noise control switched once each way.

| Model | Batteries | Settings |
| :--- | :--- | :--- |
| Rail | leading earbud, case | batteries and firmware only |
| Rail ANC | leading earbud, case | batteries and firmware only |

## Looked at and not built

| Brand | What is missing |
| :--- | :--- |
| boAt | One reading of its app exists (PairFree, `docs/boat/PROTOCOL.md`), for five chip families. BES models need a key agreement and encryption; JieLi models a key inside the maker's app, which we do not take. The simple family (WuQi) names a service that a real Nirvana Ion does not list (its issue 336). Needed: a recording of the app with one WuQi or Bluetrum model |

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **Baseus: the serial models are built (2027-01-01), see above; the Bluetooth LE ones are not.** What was found first (PairFree, `docs/baseus/`): Noise control on about 50 models and game mode on about 36: models whose serial frames carry a length and a CRC (`TRANSPORT.md` L16-L45), models over Bluetooth LE, and direct serial ones (whose message lengths that reading takes from the MH1, an assumption). Commands in `COMMANDS.md`. Gadgetbridge also has the Bowie MC1 from a recording.
- **QCY: nothing new.** The 10 shared names need the advert's maker id, which our link does not pass on (`docs/qcy/PROTOCOL.md` L27-L56). The T13 Pro is an eleventh such name.

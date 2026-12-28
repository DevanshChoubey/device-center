# SOUNDPEATS, TRUEFREE and EarFun audit

Every frame that the shared earbuds module sends or reads, with its sources. Written 2026-12-28. The lists are in
`crates/dc-protocol/src/earbuds/`: `commands.rs` (sent, each with its source), `guard.rs` (`NEVER_SENT`), `models/` (what each model has). Those
files are the authority and their tests check them.

**Result.** 69 SOUNDPEATS and TRUEFREE models and 17 EarFun models. All tell their batteries and firmware; what else each one has is below.
**Nothing here has been tried on a real device by us.** The owner of PairFree changed the settings of a real SOUNDPEATS H3 and Air5 Pro+; on every
other model nobody is known to have tried a change, and the app and `dcx` say so.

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
| Equalizer, all of them | The earbuds cannot be asked for it (P), so the old curve cannot be kept and no change can be confirmed |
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

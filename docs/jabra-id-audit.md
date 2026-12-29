# Jabra frame audit

Every frame the Jabra port sends or reads, with its sources. Written 2026-12-21. The lists are in
`crates/dc-protocol/src/jabra/guard.rs` (`SENT`, `NEVER_SENT`) and `jabra/models.rs` (`JABRA_MODELS`); those files are
the authority and their tests check them.

**Result.** 26 models are read and can be changed, each by the settings form that the vendor's app has for its product id (since 2026-12-29); real devices of five of them are in public projects. The seven models that
speak Qualcomm's frames list their features themselves, and only those are asked and changed ("Qualcomm's frames", below). What each change rests on is in `BASES` (`jabra/models.rs`), `FORMS` (`jabra/forms.rs`) and `Extra::rests_on` (`jabra/extra.rs`), with its kind,
and a test fails without it. The owner has no Jabra device, and nothing here has been tried on a real device by us.

## Sources

All read on 2026-12-21, for facts only (`docs/upstream-sync.md`, "New brands"). No code was copied.

| Short | Repository | Commit | Licence | Hardware |
| :--- | :--- | :--- | :--- | :--- |
| K | Kindleshard/unofficial-jabra-elite-8-active, `jabra-protocol-notes.md` | `cb19218` | GPL-3.0-or-later | A real Elite 8 Active, firmware 4.6.0: captures of the vendor's app (Sound+ 5.21.0), that app driven switch by switch on the pair with what it wrote (L338-L355: official by H2), and its own changes with the value read back |
| J | pLum0/JabraLibre, `README.md` and `JabraRfcomm.kt` | `0abedd6` | GPL-3.0-or-later | A real Elite 10, firmware 4.6.0 (capture, mode changes); a user's capture of an Elite Active 75t, firmware 2.0.0 |
| E | undone37/EarCtl, `src/jabra.rs` | `8ea6751` | MIT | A real Elite 10 on Linux: battery, mode and equalizer changes |
| P | Omega-Destroyer/PairFree, `docs/jabra/PROTOCOL.md`, `MODELS.md`, `data/jabra/`, and `SETTINGS.md` | `0ebba78`; `67877f4` for the settings of each model | GPL-3.0-or-later | None of its own: the vendor's app, read. Two user reports of reads: Elite Active 75t (2.0.0) and Elite 7 Active (2.2.0) |

| H | dmitthedazed/hush, `docs/JABRA.md` | `6c6eadd` | MIT | A real Elite 85t, firmware 2.0.0, and an Elite 10: modes, equalizer, pause, each read back (2026-10-29). Read 2026-12-25 |
| B | SeiyaFunaokaJP/BlueCaster, `vendor-control/src/jabra.rs` | `9907ae8` | MIT or Apache-2.0 | None: it reads the vendor's app, so B and P count as **one** source. It lists the product ids that take the noise mode. Read 2026-12-25 |
| G | Gadgetbridge (mirror pschmitt/Gadgetbridge), `JabraEvolve255Support.kt` | `a96c488` | AGPL-3.0 | Recordings of the vendor's app with an Evolve2 55. Read 2026-12-25 |

H names the app it read (Jabra Sound+ 5.21.0) and the places in it (`docs/JABRA.md` L7), and K names the same app and recorded it with a real pair: for the models they name, both are
**official** under the rule of 2026-12-25 (one official source is enough). B names no place in the app, so it is an ordinary source.

Independence: K, J and E each saw their own earbuds, and P read the vendor's app. K read that app too, but the rows
cited here are its captures and read-backs.

Also read, and not used as evidence for any frame:

- nvaert1986/plasma-jabra-headphone-support (`467309a`, MIT): Evolve2 85 over **USB** only.
- Watchdog0x/jabridge (`599d1c7`, Apache-2.0): USB and the dongle only.
- RodiAda/kde-headphones (`b13e2a4`, MIT): Evolve2 55, 65, 85 and Evolve 65 over Bluetooth, marked untested there.
- mormegil6/jabra-elite10-re (`49fea67`, MIT): Elite 10 Gen 2, head tracking over GATT only.
- Gadgetbridge (mirror `a0948ee`, 2024-12-22) had no Jabra support; the newer one above has. The issue pages of J and P could not be read.

## Models

| Model | Product id | Read | Changed | Evidence |
| :--- | :--- | :--- | :--- | :--- |
| Elite 8 Active | 11847, answered by a real one (K L124) | Batteries, firmware, noise mode, HearThrough level, equalizer, in-ear detection, pause, wind, and the table "smaller settings" | The same but batteries and firmware | K: each change read back; J, E, P agree. In-ear detection and wind: official, K recorded the app switching each on a real pair and read it back (L255-L280) |
| Elite 10 | 11846, from the vendor's app (P) | The same without wind | Everything but batteries and firmware | J and E: the mode and the presets on two real ones. The level: H set it on a real one, 0 to 4 with 0 the most (L33-L46). The pause: official, H names the app's `res/raw/device_info.zip`, and changed it on a real one. The rest: its form (F2 L9) |
| Elite 85t | 9421 (H, a real one) | Case battery, firmware and its settings | Noise mode, equalizer, pause when apart, and the rest of its form (F2 L670) | H set the mode, the equalizer and the pause on a real one and read them back |
| Elite Active 75t | 9420, in a user's report (P) | The same | The rows of its form (F2 L631) | J: a recording of the vendor's app with a real one, the same topic and mode event. **Nobody was seen to try a change with another program**, and the app and `dcx` say so |
| Evolve2 55 | 9461 (G); 9459, 9462, 9464, 9490, 9492 (forms) | Battery, firmware and its settings | Off and noise cancelling, and the rows of its forms (F2 L985-L1236, all six the same) | G: recordings of a real one. The form has no HearThrough |
| Elite 7 Active, 7 Pro, 7 Sport | 9447, 9439, 9494 | Case battery, firmware and their settings | Their forms (F2 L894, L851, L1311) | A real 7 Active answered that it has the three modes (P PROTOCOL.md L75-L77) |
| Elite 10 Gen 2, 8 Active Gen 2 | 11865, 11866 | The same | Their forms (F2 L133, L177), with wind, one earbud and adaptive call volume | Official alone |
| Elite 75t; 65t, Active 65t | 9383; 9342, 9353 | The same | Their forms (F2 L431; L241, L275) | Official alone. The 65t pair has `76` and `81` in place of the noise mode |
| Elite 85h, 45h, Flex; 65e, 45e, Active 45e | 9355, 9381, 9520; 13655, 9347, 9362 | One battery, firmware and their settings | Their forms (F2 L294, L413, L1502; L221, L260, L345) | Official alone |
| Evolve2 Buds, 65, 65 Flex, 75, 85; Evolve 65t, 65e | two to four ids each | The same | Their forms (F2 L1113, L382, L1354, L707, L563; L359, L317) | Official alone. All variants of a name have the same rows |
| Elite 2, 3, 3 Active, 4, 4 Active, 5, Connect 5t | Which features they have, then those | Noise mode or HearThrough, its level, music during HearThrough, what the button goes through, own voice, in-ear detection, pause, answer, mute; each only where the earbuds list it | Nothing | Official, see "Qualcomm's frames"; nobody is known to have tried it |

**F2** is P's `docs/jabra/SETTINGS.md` at `67877f4` ([L1](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/SETTINGS.md#L1)): the settings forms in `res/raw/device_info.zip` of Jabra Sound+ 5.22.0.0, one per product and firmware, with the
command, the fixed bytes and the values of every row. That is official for exactly these products (rule H2). The noise mode, the equalizer and the button's modes are no rows but capabilities that a form reports
(`ambiencemodes`, `music_equalizer`, `loopmodessupport`); their commands are in P's `PROTOCOL.md` ([L60-L97](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/PROTOCOL.md#L60)). Codes that a form leaves blank come from the command's layout
([L197-L199](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/PROTOCOL.md#L197)).

**Addresses.** Many rows of the forms name the address `08`, and this app writes to `04`. K recorded the vendor's app itself writing rows of `08` to `04` on a real Elite 8 Active, and P found the place in the app that
turns every address into `04` (PROTOCOL.md L50). A device that does not answer there shows no value, and a setting without a value cannot be changed.

The Evolve headsets' USB and dongle protocol is not assumed to be what they speak over Bluetooth.

## Recognition

The control link is the plain serial port (`1101`), which says nothing about the maker. So the **whole** Bluetooth name
decides: "Jabra Elite 8 Active" with the serial port listed is opened, "Jabra Elite 8 Active Gen 2" is another device,
and a renamed device is not recognised. The product id is asked first; any id but the model's own, a refusal or a
length we do not know ends all requests, and the device is shown as "Jabra headphones or earbuds" with the reason.
A readable model wins over Fast Pair. A name-only model that lists Fast Pair is a Fast Pair device, whose batteries
can then be read.

K L93-L97: the Elite 8 Active lists two serial port records, channel 21 (another protocol) and 29 (this one). If the
system opens 21, the product id goes unanswered: every reading is "no reply" and nothing else is sent.

On Linux BlueZ probably skips channel 21. It looks the port up by service class and keeps only a record whose first class
is `1101` itself (BlueZ `src/sdp-client.c`, `bt_search_service` with its filter on, called from `resolve_service` in
`src/profile.c`; read 2026-12-22). K calls channel 21 "Airoha_APP", which suggests a class of its own, but its raw record
is in no source. On an Elite 10, EarCtl connects through the same lookup. Windows opens the first port the system lists
and macOS takes one record: which one they get is not known.

## Frames

`destination source sequence kind<<6|length command payload`, no checksum, whole length 5 to 63. To the earbuds
`04 09`, back `09 04`. Kinds: 0 event, 1 question, 2 change, 3 reply. A reply repeats the sequence number; events have 0
(J L72-L88, K, P).

| Request | Payload | Answer | Two sources |
| :--- | :--- | :--- | :--- |
| `02` ask product id | `11` | `11`, two bytes, low first | K L124; P L193 |
| `02` ask firmware | `03` | `03`, length, ASCII | K L123; P L193; J L127 |
| `0D` ask for events | `4C 00 00 02 96` | acknowledgement, then the link event | K L251; J kt:263. Elite 8 Active and Elite 10 only |
| `12` ask battery | `02` | flags, level, 2 raw bytes, count, then id, flags, level each; `15` is the case; 0 is "not reported" | K L209-L229; J L109-L124, kt:284; E L275-L286; P L201 |
| `13` ask noise mode | `BE 01` | `BE`, 1 off, 2 HearThrough, 4 noise cancelling | K L132; J kt:278; P L67 |
| `13` ask level | `BE 02` | `BE`, 0 most to 4 least | K L149-L155; P L68 |
| `13` ask equalizer | `7D 00` | `7D 05`, 5 bands with highest gain, centre, gain, width | K L165; P L90 |
| `13` change noise mode | `BE 01`, mode | acknowledgement | K L133; J kt:271; E L237-L244 |
| `13` change level | `BE 02`, 0 to 4 | acknowledgement | K L149-L155 (read back); P L68; H L33-L46 on the Elite 10 |
| `13` turn equalizer on | `7E 01` | acknowledgement | K L164; P L210 |
| `13` change equalizer | `7D 05 00 00 00`, 5 bands with centre, gain, width | acknowledgement | K L166, GnpTest `buildsCapturedEqWrite`; P L95; E L56 (Elite 10) |
| `13` ask in-ear detection | `92` | `92`, 0 off, 1 on | K L272-L277; F L81. Elite 8 Active only, as wind; the pause also on the Elite 10 (H L39) |
| `13` ask the pause | `8E` | `8E 00`, 0 off, 1 on | K L339-L346, L398; F L56 |
| `13` change it | `8E 00`, 0 or 1 | acknowledgement | K L339-L346 (read back); F L56 |
| `13` change in-ear detection | `92`, 0 or 1 | acknowledgement | K L272-L280 (read back); F L81 (another address) |
| `13` change wind noise reduction | `EF 00`, 0 or 1 | acknowledgement | K L255-L264 (read back) |
| `13` ask wind noise reduction | `EF 00` (without the `00` no answer comes) | `EF 00`, 0 off, 1 on | K L255-L264; F L209 |

### The Elite 8 Active's smaller settings (2026-12-28)

All are command `13` with one setting byte, asked with that byte alone. K recorded the vendor's app writing each to a real pair (firmware 4.6.0), one change at a time, and
read each value back: evidence from a real device, so they need no second source. The other models have those of these rows that their form has, and the ones in the next table. `jabra/extra.rs` has the bytes and the line of each.

| Setting | Change | Values | K |
| :--- | :--- | :--- | :--- |
| Music during HearThrough | `76` | 1 plays on, 2 muted | L347 |
| HearThrough with one earbud | `F0` | 0, 1 | L273 |
| Noise control button | `BF`, count, modes | `03 00 01 02`, `02 00 01`, `02 01 02` | L353 |
| Hear your own voice in calls | `7C`, 0 on or 1 off, level | `F7`, `FA`, `FD`, `00`, `03`, `06`; off sends the level that was read | L274 |
| Sound of calls | `15` | 0 neutral, 1 bass, 2 treble | L352 |
| Adaptive call volume | `F1` | 0, 1 | L351 |
| Answer by putting an earbud in | `91 01` | 0, 1 | L348 |
| Mute by taking an earbud out | `8F 00` | 0, 1 | L349 |
| Reminder while muted | `1E` | 0 off, `14` on | L350 |
| Turn off when not used | `90` | 0 never, `03`, `06`, `0C`, `18`: 15 and 30 minutes, 1 and 2 hours | L354 |
| Announcements | `3A` | 1 voice, 0 tones, 2 none | L355 |

A value that is not in the table is shown as not recognised and is never written.

Settings of the other models, from the forms (F2). Two lists of values for one byte are two settings in the code, and no model has both:

| Setting | Change | Values | Models |
| :--- | :--- | :--- | :--- |
| Noise control, the older kind | `87` | 0 off, 1 noise cancelling, 2 HearThrough, 3 HearThrough with music | Elite 85h, Evolve2 85 |
| Noise cancelling | `87` | 0, 1 | Elite 65e |
| Noise cancelling level | `BE 03` | 0 the most to 4 the least | Evolve2 Buds, 65 Flex, Elite Flex |
| HearThrough, the older kind | `76`, 0 or 1, then 0 with music or 1 without | off sends the second byte that was read | Elite 65t, Active 65t, Evolve 65t, 65e |
| Its level | `81` | six steps `FA` to `04`, or seven `00` to `F4`, numbered as in the app | the same; Elite 85h, Evolve2 85 |
| Pause when the earbuds are apart | `83` | 0 on, 1 off | Elite 65t, Active 65t, 75t, Active 75t, 85t |
| Voice prompts | `3A` | 0, 1 | Elite 75t, Active 75t, 85h, 65e, Active 45e, Evolve 65t |
| Hear your own voice, in smaller steps | `7C` | `FA`, `FC`, `FE`, `00`, `02`, `04` | Elite 65t, Active 65t, 75t, Active 75t, Evolve 65t |
| Turn off when not used, longer | `90` | also `30`, `48`, `60`: 4, 6 and 8 hours | the headsets, Evolve2 Buds |
| Say who is calling | `77` | 0, 1 | Elite 65t, Active 65t, 45e |
| Vibration | `58` | 0, 1 | Elite 65e |
| Button sounds, busy light, ring in the headset | `3F` (0, `FF`); `39`; `13 00` | off, on | Evolve2 headsets, Elite Flex; button sounds also Elite 45h and Evolve 65e, the light also Evolve 65e |

- **F** is `docs/jabra/SETTINGS.md` of P (`0ebba78`): the settings forms of the vendor's app, one per model. L49-L87 is the Elite 8 Active's. The pause (L56) has the same bytes and the same address
  there as K saw, so it can be changed.
- **In-ear detection** is changed with `92` and the value at the address `04`. F has the address `08`; K recorded the app itself writing it to `04` on a real one and read it back, and a real device beats a reading.
- **Wind noise** is changed with `EF 00` and the value. The form F has for this model does not have it (L209 is the Gen 2's); K recorded the app switching it on a real first one.
- An acknowledgement is a reply `FF` with the first five bytes of the request (K L113); a refusal is `FE` and a code (K
  L115: `FA` illegal; L171: `FD` denied).
- The reply to a noise question does **not** say whether it is the mode or the level (P L74-L79), so replies are matched
  by sequence number.
- The six presets' gains agree between K L188-L197 (captured) and P L99-L108 (percent of each band's highest gain).
  Only these six curves and own gains are written.
- **Own gains (2026-12-29).** K (`cb19218`) recorded the maker's app writing curves with its widget "Music equalizer" to a real one, and its own programs write any curve and read it back
  (notes L159-L181, L358). The app went to 450 and -450 in the lowest band, the only one that was moved to its ends. The earbuds report 7.5 decibels as the highest gain of that band, 6 of the next three and
  10 of the last, so one step is a sixtieth of a decibel, and this app allows 450, 360, 360, 360 and 450 (`GAIN_LIMITS`): the lower of the two. The decibels were not measured by ear or instrument.
  The vendor's app has its own equalizer on every model (P MODELS.md L63), and its setter compares each gain with the highest one of the band (PROTOCOL.md L93-L97). This app shows and writes a curve only when the device reports
  exactly these five bands and no overall gain; any other is one row with the reason.
- `7E` cannot be read back (K L171), so the app says that the earbuds do not say whether the equalizer is on. EarCtl
  wrote `7D` on an Elite 10 without `7E`; that this model takes `7E` rests on the protocol generation it shares with the
  Elite 8 Active (the same frames, commands and firmware 4.6.0), not on a capture. So an Elite 10 that refuses `7E` is
  still sent the curve.

## Which earbud a level belongs to

The first level is that of the earbud that holds the phone link, not of a side (K L227), and the sources disagree on
which of the ids `04` and `05` is left, so the id is not used. The link event `0D 4C 07 OO PP` (K L231-L244) says it: `PP`
1 the right one, 0 the left; `OO` 0 the earbuds are apart, and the other one's level is an old one. So:

- A battery report can come just before the link event of the same change. So its levels get sides only when the link
  events before and after it agree. Every new report writes the subscription again, which the earbuds answer with a
  link event (K L244); until that event both sides are not reported. If it differs, the levels are dropped and asked
  for again. The same report sent again changes and asks nothing.
- While apart, the other earbud has no level.
- Only the Elite 8 Active and the Elite 10 are sent the subscription; on every other pair both sides are `Unsupported`. A real Elite 85t refused the mask `00000296` and took `00000292` (H): the
  sources do not agree on one. A mode changed on the earbuds is seen at the next reading.
- The Evolve2 55 has one battery, and its answer has no count: flags, level and two bytes (G), with bit 7 of the flags clear (H names that bit).
- The link event was not seen on an Elite 10; without it its sides stay "not reported".

Charging is not read: no source shows its flag set on real earbuds.

## What confirms a change

Only the value read back, asked for after the acknowledgement and again each second, within 5 s (rule H5). A mode event
(`0D 4C 09 01 xx`) can still carry the old mode, so it confirms nothing: the settings are asked for 600 ms later, as
JabraLibre does (J L105-L107). A preset is two changes. If the first is refused, an Elite 8
Active is sent nothing more, and an Elite 10 is still sent the curve. If it goes unanswered, both are sent nothing more.
There is no silence check (rule H6).

## Never sent

From P `data/jabra/research/gnp_commands.json`: file access (`03`), tests (`04`, `0C`), debug data (`06`), firmware update
(`07`, `0F`), factory setup (`10`), and the pairing, reset and similar settings listed in `NEVER_SENT`.

## Left out

- P's report files list answers under their first byte, not the selector asked for: do not read them as selectors.
- The Elite 85t's pause (`83`, 0 is on): H changed it on a real one, where it follows the distance between the earbuds (more than 50 cm) and not the ear. So it is a setting of its own, "Pause when the earbuds are apart".
- **What each press does** (`9A`): the forms name every press and its actions, but `9A` is on `NEVER_SENT` with the reason "one source only". Only the owner opens that list.
- Voice language (`08`), names, hearing profiles (`9C`), the volume protection (`01`), the pairing list and the firmware lock: never sent, or not looked into, by the rules.
- `98`: two rows of the forms (answer by turning the microphone arm, mute by raising it) have the same byte and nothing that tells them apart.
- `88`, `99`, `3C`, `45`, `4C`, `97`, `AC`, `BC`, `DB`: rows about connections, calls on a computer or the arm, whose effect the forms do not explain.
- `76` on the models with the noise mode: a real Elite 8 Active took another form of it than the form has (K L347).
- The HearThrough and noise cancelling levels of the models whose form has no row for them: their highest level is not known.
- The Evolve 65t's pause and caller names have the values the other way round.
- Spatial sound (`E4`) and the Spotify button (`E5`): P does not know what the first answer means; the second needs a phone.
- The models with Qualcomm's frames: a `dcx record` capture of a real pair, which would settle the levels and whether a changed equalizer is heard.

## Captures

`dcx record` uses the Jabra scrubber: payloads this app reads or sends pass when their length is the known one; every
other payload (names, addresses and serial numbers are among them, K L119-L125) is set to zero and counted as masked.

## Qualcomm's frames (added 2026-12-29)

The Elite 2, 3, 3 Active, 4, 4 Active and 5 and the Connect 5t speak GAIA version 3 with Jabra's vendor id `0067`: `FF 03 00 length 0067 command payload`, the command is feature << 9 | kind << 7 | operation.
`crates/dc-protocol/src/jabra/gaia.rs`, `SENT`: every command with its line; nothing else can be built (a test types the list out).

- **Source, official:** Jabra Sound+ 5.22.0, its plugins (`V3*Plugin`) and their enumerations, as Omega-Destroyer/PairFree `67877f4` (GPL-3.0, facts only) read them: `docs/jabra/PROTOCOL.md` L135-L168 and L222-L226,
  `data/jabra/research/gaia_commands.json`. **PairFree tried them on no real pair, and its virtual pair was written from the same reading.** No recording of a real one is known. The app and `dcx` say that nobody is known to have tried it.
- **The channel:** the service `00001107-d102-11e1-9b23-00025b00a5a5` where the earbuds list it, else the serial port, as the vendor's app does. The whole Bluetooth name decides, and the first question is which features there are;
  without an answer nothing more is sent. There is no product id to check.

| Feature | Operations | What | Values |
|---|---|---|---|
| 1 | 1 | the features | a byte, then each feature and its version |
| 2 | 1 | be told about changes | the feature |
| 5 | 1 | batteries | left, right, and the case when it is 0 to 100 |
| 10 | 4, 5 | noise mode | 0 off, 1 noise cancelling, 2 HearThrough |
| 10 | 6, 7 | what the button goes through | one to three of these modes; offered are the three lists that the vendor's app has |
| 4 | 1, 2 | HearThrough, on a pair without feature 10 | 1 on, 2 off |
| 4 | 3, 4, 7 | its level, and the highest one | 0 is the most; offered only where the highest is 4, whose steps the source gives |
| 4 | 5, 6 | music during HearThrough | 1 with, 2 without |
| 3 | 1, 2 | own voice in calls | 1 on, 2 off |
| 16 | 1 to 8 | in-ear detection, answer, mute, pause | 1 on, 2 off |
| 7 | 2 | how far each band of the equalizer goes | the first and the last band, then whole decibels, one byte a band |
| 5 of vendor `001D` | 5, 6 | the bands and their gains, and a change of the gains | the first and the last band; read: hertz, width, filter and gain for each, seven bytes; changed: the gains alone, signed, a sixtieth of a decibel |

A 0 as the value of a switch means that the earbuds do not have it: then it has no row. An answer has no sequence number and is told by its command: after a question
without an answer the next one to it may be the late one, so it confirms no change, and the question is asked once more.

**The equalizer** (`jabra/bands.rs`; PairFree `docs/jabra/PROTOCOL.md` L155-L161, L224-L226, and L96-L108 for the presets). The page has the bands that the earbuds report, each as far as they say and never further. A preset is the vendor app's
part of each band's highest gain, cut off towards 0. Shown only with five bands (0 to 4) whose centres rise and whose highest gains are 1 to 12 decibels: the presets have five numbers, and a larger number is more likely another unit.
Anything else is one row with the reason. A change is the gains alone, read back whole. **Not known:** whether the earbuds must be told to use their own curve instead of a built-in one; Qualcomm's part has a selected preset (operations 2 and 3),
but no source says that the vendor's app sends it, so nothing is sent, and the page says that it cannot tell whether the equalizer is on. A change made in another app is seen at the next reading, because reports of this part are not asked for.

- **Closed:** what a press does (features 9 and 13; the buttons of Jabra are for the owner); the strength of noise cancelling (12) and of the own voice (3, operation 3), because no source says which end is the stronger one; the
  reminder while muted (16, operation 10), for which the vendor's app itself sends the command of another setting; the noise test for fitting (10, operations 8 and 9).
- **Not built:** the firmware version: no command for it is known.

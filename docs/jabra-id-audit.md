# Jabra frame audit

Every frame the Jabra port sends or reads, with its sources. Written 2026-12-21. The lists are in
`crates/dc-protocol/src/jabra/guard.rs` (`SENT`, `NEVER_SENT`) and `jabra/models.rs` (`JABRA_MODELS`); those files are
the authority and their tests check them.

**Result.** Six models are read: Elite 8 Active, Elite 10, Elite Active 75t, Elite 85t, Evolve2 55 and Elite 7 Active. On the first two the
noise mode, the equalizer preset, the HearThrough level and the pause when an earbud is taken out can be changed, and on the Elite 8 Active in-ear detection, wind noise and eleven smaller settings too. On the Elite Active 75t, the Elite 85t
and the Evolve2 55 the noise mode can be changed, and on the Elite 85t the equalizer preset. What each change since 2026-12-25 rests on is in `BASES` and `Extra::rests_on`, with its kind, and a test fails without it. 27 more
models are recognised by name and are sent nothing. The owner has no Jabra device, and nothing here has been tried on
a real device by us.

## Sources

All read on 2026-12-21, for facts only (`docs/upstream-sync.md`, "New brands"). No code was copied.

| Short | Repository | Commit | Licence | Hardware |
| :--- | :--- | :--- | :--- | :--- |
| K | Kindleshard/unofficial-jabra-elite-8-active, `jabra-protocol-notes.md` | `cb19218` | GPL-3.0-or-later | A real Elite 8 Active, firmware 4.6.0: captures of the vendor's app, and its own changes with the value read back |
| J | pLum0/JabraLibre, `README.md` and `JabraRfcomm.kt` | `0abedd6` | GPL-3.0-or-later | A real Elite 10, firmware 4.6.0 (capture, mode changes); a user's capture of an Elite Active 75t, firmware 2.0.0 |
| E | undone37/EarCtl, `src/jabra.rs` | `8ea6751` | MIT | A real Elite 10 on Linux: battery, mode and equalizer changes |
| P | Omega-Destroyer/PairFree, `docs/jabra/PROTOCOL.md`, `MODELS.md`, `data/jabra/` | `0ebba78` | GPL-3.0-or-later | None of its own: the vendor's app, read. Two user reports of reads: Elite Active 75t (2.0.0) and Elite 7 Active (2.2.0) |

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
| Elite 8 Active | 11847, answered by a real one (K L124) | Batteries, firmware, noise mode, HearThrough level, equalizer, in-ear detection, pause, wind | The same but batteries and firmware | K: each change read back; J, E, P agree. In-ear detection and wind: official, K recorded the app switching each on a real pair and read it back (L255-L280) |
| Elite 10 | 11846, from the vendor's app (P) | The same without in-ear detection and wind | Noise mode, equalizer preset, HearThrough level, pause | J and E: the mode and the presets on two real ones. The level: H set it on a real one, 0 to 4 with 0 the most (L33-L46), and P has the same command and values: two separate sources. The pause: official, H names the app's `res/raw/device_info.zip` for the Elite 10's command, and changed it on a real one |
| Elite Active 75t | 9420, in a user's report (P) | Case battery, firmware, noise mode, equalizer | Noise mode | J: a recording of the vendor's app with a real one, the same topic and mode event; B lists the product id. **Nobody was seen to try a change with another program**, and the app and `dcx` say so |
| Elite 85t | 9421 (H, a real one) | The same | Noise mode, equalizer preset | The mode: H set and read it back on a real one; B lists the product id. The equalizer: official, H names `libjabralib.so` of the app, and changed and restored it on a real one (L35-L48, L62). A preset is offered only when the curve that is read has the five bands we know |
| Evolve2 55 | 9461 (G) | Battery, firmware, noise mode | Off and noise cancelling | G: recordings of a real one; B lists the product id. HearThrough and the equalizer: one source names the model. Other product ids of the Evolve2 55 (B has six) end the requests |
| Elite 7 Active | 9447, in a user's report (P) | As the Elite Active 75t | Nothing | P's report: reads only. For the mode only B names this product, and no place in the app, so nothing official that we can follow and one ordinary source. A person can try noise cancelling (`docs/try-it.md`) |
| Elite 10 Gen 2, 8 Active Gen 2, 7 Pro, 7 Sport, 75t, 65t, Active 65t, 85h, 45h, Flex, 65e, 45e, Active 45e; Evolve2 Buds, 65, 65 Flex, 75, 85; Evolve 65t, 65e | Not asked | Nothing | Nothing | Name only (P): no source shows a frame of a real one over Bluetooth |
| Elite 2, 3, 3 Active, 4, 4 Active, 5, Connect 5t | Not asked | Nothing | Nothing | Name only: they speak Qualcomm's GAIA with Jabra's vendor id (P L135-L161), which only the vendor's app shows |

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
read each value back: evidence from a real device, so they need no second source. No other model is offered them. `jabra/extra.rs` has the bytes and the line of each.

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

- **F** is `docs/jabra/SETTINGS.md` of P (`0ebba78`): the settings forms of the vendor's app, one per model. L49-L87 is the Elite 8 Active's. The pause (L56) has the same bytes and the same address
  there as K saw, so it can be changed.
- **In-ear detection** is changed with `92` and the value at the address `04`. F has the address `08`; K recorded the app itself writing it to `04` on a real one and read it back, and a real device beats a reading.
- **Wind noise** is changed with `EF 00` and the value. The form F has for this model does not have it (L209 is the Gen 2's); K recorded the app switching it on a real first one.
- An acknowledgement is a reply `FF` with the first five bytes of the request (K L113); a refusal is `FE` and a code (K
  L115: `FA` illegal; L171: `FD` denied).
- The reply to a noise question does **not** say whether it is the mode or the level (P L74-L79), so replies are matched
  by sequence number.
- The six presets' gains agree between K L188-L197 (captured) and P L99-L108 (percent of each band's highest gain).
  Only these six curves are written.
- **Own gains (2026-12-29), Elite 8 Active only.** K (`cb19218`) recorded the maker's app writing curves with its widget "Music equalizer" to a real one, and its own programs write any curve and read it back
  (notes L159-L181, L358). The app went to 450 and -450 in the lowest band, the only one that was moved to its ends. The earbuds report 7.5 decibels as the highest gain of that band, 6 of the next three and
  10 of the last, so one step is a sixtieth of a decibel, and this app allows 450, 360, 360, 360 and 450 (`GAIN_LIMITS`): the lower of the two. The decibels were not measured by ear or instrument. The
  other models that take presets keep to them: nobody has shown another curve on one.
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
- The Elite Active 75t, Elite 85t and Elite 7 Active are not sent the subscription, so both sides are `Unsupported`. A real Elite 85t refused the mask `00000296` and took `00000292` (H): the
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

- The Elite 8 Active's own five bands: K measured one band only, and the values may come back rounded (see `docs/vendor-parity.md`).
- P's report files list answers under their first byte, not the selector asked for: do not read them as selectors.
- The Elite 85t's pause (`83`, inverted: 0 is on): H changed it on a real one, where it follows the distance between the earbuds (more than 50 cm) and not the ear. That is another setting than our row says.
- The Elite 85t's HearThrough and noise cancelling levels: H names no range for this model.
- Elite 7 Active, 7 Pro, 7 Sport, 75t, Elite Flex, Evolve2 Buds and 65 Flex: only B names their product ids for the noise mode. A place in the app, or one recording, would open them.
- GAIA models, the other Evolve headsets and every model without a capture: a `dcx record` capture or an open-source client
  that shows answers of a real one over Bluetooth is what is missing.

## Captures

`dcx record` uses the Jabra scrubber: payloads this app reads or sends pass when their length is the known one; every
other payload (names, addresses and serial numbers are among them, K L119-L125) is set to zero and counted as masked.

# Sennheiser message audit

Every message the Sennheiser port sends or reads, checked against a second source. Written 2026-12-05, extended 2026-12-21. The lists are
in `crates/dc-protocol/src/sennheiser/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests check
it.

**Result.** 36 commands are sent, each with a fixed set of payloads. Nine models are recognised from the model id they
report. Their batteries are read, and all have settings, changed in the app and `dcx`. What each has is under "Models". A setting is on for a
model when a real one was seen to take it, or the maker's own file for the model has it (`docs/engineering-rules.md`, H2). The owner has
tested none of this.

## Facts only

BudsLink's Sennheiser ids trace to a file taken out of Sennheiser's app and published in a repository with no licence
(the `gaiaV3/m4.json` of the zaval/nikita36078 `sennheiser-desktop-client` forks, which BudsLink credits in
`senhBudsSocket.js:13-18`). The owner's ruling (2026-12-05): use the command numbers and values only, as facts. So:

- No code, structure, names or comments were copied from that file, and it was not opened for this port. Our code
  carries no BudsLink identifiers either: the guard names each command in our words and points at BudsLink's line.
- From BudsLink, which is GPL-3.0-or-later, only numbers and values were taken. The code is written fresh: the guard,
  the messages, the session and its tests have our own names and shape.
- Every id we send has a second source that saw it on a real device (below).

## Sources

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `senhBuds/` | `c7d169b` | GPL-3.0-or-later | The vendor-app file above, and captures (`hatemosphere/hdb630-control-macos`) |
| skurtz97/momentum-anc, `docs/protocol.md` | `cc9d4a1` | MIT | Probes of a real Momentum 4 (model id `M4AEBT PRIDE`, firmware 3.38.3) on Linux, with frames copied verbatim |
| sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol, `README.md` | `63021b5` | None (numbers only) | Bluetooth captures of the official app with a real Momentum True Wireless 4, and tests on it |
| rohit746/sennheiser-control-mac, `docs/PROTOCOL.md` | `9024a8b` | MIT | Reads of a real Accentum (model id `ACAEBT Black`); it says its writes were never tried |
| xndbogdan/sennheiser-control, `crates/protocol/src/product.rs` | `f96ff51` | MIT (declared in its manifest) | The model ids in Sennheiser's app (vendor-derived; the author owns a Momentum 4 only) |

Read on 2026-12-21, for the settings and the newer models:

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `senhBuds/` | `a7fce99` | GPL-3.0-or-later | As above; the numbers, now with configs for the HDB 630 and the Momentum 5 |
| Ariazonaa/momentum-control, `tests/CapturedPackets/` | `dee4ab1` | MIT | Frames of a real Momentum 4 (3.37.3, 3.38.3) and a real Momentum 5 (6.21.5), changes with their read-back |
| innerpulsenet/mo4, `docs/PROTOCOL.md` | `c1ab451` | MIT | A real Momentum 4 (3.38.3): anti-wind changed alone and read back (L451-L453) |
| DanSmith888/omarchy-momentum4, `PROTOCOL.md` | `3710f15` | MIT | A real Momentum 4 (3.38.3): changes, read-back, restore; the commands that take it offline (L112, L193) |
| Asfax03L/momentum-5-control, `docs/MOMENTUM5.md` | `ec29ea8` | Apache-2.0 | Captures of the official app with a real Momentum 5, each change then made from a computer |
| hatemosphere/hdb630-control-macos, `docs/02-gaia-v3-commands.md` | `af0a230` | None (numbers only) | A real HDB 630 (3.33.3): "verified by write + readback" (`README.md` L146). BudsLink credits it |
| jeffsmith82/sennheiser-controls, `core/src/gaia.rs` | `6a16264` | GPL-3.0 | Captures of the official app with a real HDB 630: `1A04`, `1A00`, `1A02`, `1008` |
| gabors0/smartcontrol-linux, `docs/PROTOCOL.md` | `786b396` | None (numbers only) | A real Momentum True Wireless 4 (5.22.1): "verified" is sent and seen, "read" is read only (L56-L86) |
| onlyilkr/sennsei, `docs/PROTOCOL.md` | `d1f4165` | MIT | A real Accentum Wireless SE (3.12.14): `1A04`, `1804` changed and read back (L112-L114, L142) |
| krishnakorambil-11 (Accentum control for Windows), `README.md` | `e956c6e` | None (numbers only) | An Accentum: `1A04`, `1804` in its "verified command map" |
| Mefgner/SennheiserControl, `README.md`, `control.py` | `5ca1ad1` | None (numbers only) | Its own capture of the official app with an Accentum Plus (L196-L205) |
| andr3-santos/momentum-menu, `README.md` | `4dbe1c4` | MIT | A real Momentum 4 on 2.13.42: `1000` and `1003` are refused there (L101) |
| xndbogdan/sennheiser-control | `37d0c24` | MIT (declared in its manifest) | The id `MSPORT1` (`product.rs` L81), and that the CX models are BLE only (`PROTOCOL.md` L590) |
| isg32/openhd350b, `docs/devices/` | `316ef54` | MIT | Command tables of the official app: the CX 400 and Momentum True Wireless 2 use vendor `0494` |

Several of these projects read one another, so a shared number is not counted as two sources; what counts is that each
one made the change on its own device and read it back, or captured the official app making it.

All of the first table were read on 2026-12-05. Only numbers, names and single frames were taken, no code. Oein/sennheiser-desktop-client
was read but does not count: it shares the vendor-app origin and has no licence. PairFree and powerdock were not used;
powerdock vendors xndbogdan's crate.

## Frames

GAIA v3: `FF`, version, flags, length, vendor `0495`, command (2 bytes), payload. Requests go out as version `03`, as
in every captured request; the Momentum True Wireless 4 answers as version `04` (sandrolucy L241-L243), so any version
decodes. The decoder is the Cambridge Audio one, shared in `crates/dc-protocol/src/gaia.rs`. Answers are the request
plus `0100`, errors plus `0180`, reports plus `0080` (skurtz L41-L44, BudsLink `senhBudsSocket.js:97`).

The link opens on the control service `a2129ff3-081b-4c45-8afe-469d9c4842ec` only (BudsLink `senhBudsDevice.js:19`,
skurtz L12), never on a channel number: skurtz reports, from another author, that GAIA frames on the headset's iAP2
channel power it off.

## Sent

| Command | BudsLink line (`senhBudsConfig.js`) | Payloads | Second source (a real device) |
| :--- | :--- | :--- | :--- |
| `1206` | 32 | none | skurtz L80: `M4AEBT PRIDE` |
| `0007` | 35 | `03` battery, `0D` noise control, `0C` transparency, `08` equalizer and bass boost | sandrolucy L241 (`00 07 03`), L112-L115; Ariazonaa `register-features-2-12.json` (`0C`), `stage5-notifications.json` (`08`) |
| `0603` | 41 | none | skurtz L72 |
| `0602` | 45 | none; earbuds only | sandrolucy L121 |
| `1A05` | 53 | none; models with noise cancelling | skurtz L74 |
| `1A04` | 54 | `00`, `01`; models with noise cancelling | skurtz L73: sent and acknowledged, read back after |
| `1A01` | 59 | none; models with noise cancelling | skurtz L76 |
| `1A00` | 60 | `03 00`, `03 01` (adaptive); `01 00`, `01 01`, `01 02` (anti-wind) | skurtz L75: `1A 00 03 01`; Ariazonaa `stage6-8-anc-writes.json` L45: `1A 00 01 01`; innerpulsenet L451 |
| `1A03`, `1A02` | 65, 66 | none; `00` to `64` | Ariazonaa `stage4-state.json` L27, `th-tw-level.json` L21-L61 (`1E`, `46`, read back) |
| `1805`, `1804` | 71, 72 | none; `00`, `01` | Ariazonaa `stage4-state.json` L34, `stage6-8-anc-writes.json` L92; gabors0 L59 |
| `1803`, `1802` | 77, 78 | none; `00` to `64`; True Wireless 4 only | gabors0 L60 |
| `1801`, `1800` | 110, 111 | none; `00`, `01` | Ariazonaa `autopause.json` L13-L21, `M5/m5-6.21.5-parity.json` L140-L150 |
| `0401`, `0400` | 115, 116 | none; `00`, `01` | Ariazonaa `behavior-setters.json` L13-L37 |
| `080D`, `080C` | 120, 121 | none; `00`, `01` | Ariazonaa `behavior-setters.json` L45-L69 |
| `080B`, `080A` | 125, 126 | none; `00`, `01` | Ariazonaa `behavior-setters.json` L77-L101 |
| `0815`, `0814` | 105, 106 | none; `00`, `01` | Ariazonaa `behavior-setters.json` L109-L133 |
| `1009`, `1008` | 89, 90 | none; `00`, `01` | Ariazonaa `eq-band-bass-boost.json` L37-L53 |
| `0601`, `0600` | 130, 131 | `00`; `00` and 0, 900, 1800 or 3600 seconds | Ariazonaa `auto-power-off.json` L13-L69 |
| `1003` | not in BudsLink | `00` | Ariazonaa `eq-band-bass-boost.json` L21; DanSmith888 L157 |
| `1001` | 146 | band `00` to `04`, gain `C4` to `3C` (-6.0 to 6.0 dB); Momentum 4 only | Ariazonaa `eq-band-bass-boost.json` L13, `sound-mode-preset-curve.json`; the limits from `1000` (`stage4-state.json` L62) |
| `0806`, `0805` | 100, 101 | none; `00` to `04` | Asfax03L `docs/MOMENTUM5.md` L548, L549; Scharkenberg `frames.json` L2968-L3121 |
| `0804`, `0803` | 83, 84 | none; `00 01`, `00 02`; Momentum 5 only | Asfax03L L140, L270-L271; Ariazonaa `M5/m5-6.21.5-hardware.json` L725-L740 |
| `1400`, `1401` | 181, 190 | none; an index `00` to `0F` | Ariazonaa `stage4-state.json` L153-L190 |

The `1A03` dispute is settled: skurtz found it always `00`, but with adaptive on, when the headphones ignore the dial
(innerpulsenet L289, hatemosphere `docs/02` "Transparency"). Three other authors changed it and read it back.

`1A00` with mode `02` is refused: it
means something different in each source (transparency in skurtz, "comfort" in BudsLink, unknown in xndbogdan).
Qualcomm's vendor (`001D`), which has the serial number and firmware update, cannot be built at all.

## Never sent

| Command | What | Why |
| :--- | :--- | :--- |
| `2C02`, `2C01` | Ring an earbud, stop ringing | A sensitive action this app does not offer |
| `1402`, `1403`, `1405` | Connect, disconnect, remove a paired device | Changes the device's connections or deletes data |
| `0040` | Factory reset | Deletes every setting |
| `1002` | Equalizer band | A question on newer firmware, a change on older firmware (xndbogdan `PROTOCOL.md`, onlyilkr L124); `1003` asks for the whole curve instead |
| `0607`, `0613` | Power commands | They took a real Momentum 4 offline (DanSmith888 L112-L113, L193) |

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| `1306` | Text up to a NUL; the first word is the model id | skurtz L80, rohit L138 |
| `0703`, `0683` | Headphones: one percent. Earbuds: left, right, case; `FF` none | skurtz L72; sandrolucy L123-L134 |
| `0702`, `0682` | Earbuds: left, right; `01` charging | sandrolucy L125, L201 |
| `1B05`, `1A85` | `00` off, `01` on | skurtz L74; sandrolucy L144-L145 |
| `1B01`, `1A81` | `(mode, state)` pairs: mode `01` anti-wind (`00` off, `01` max, `02` auto), mode `03` adaptive | skurtz L76, L96-L112 |
| `1B03`, `1A83` | One percent: 0 full noise cancelling, 50 neutral, 100 full transparency | Ariazonaa `th-tw-level.json`. The ends: DanSmith888 `PROTOCOL.md` L125 (Momentum 4). With the middle: Asfax03L `docs/COMPATIBILITE.en.md` L32, L37 (Momentum 5); Mefgner `README.md` L205 (Accentum Plus: transparency starts at `32`). No source names the middle on a Momentum 4 or HDB 630, which have the same dial |
| `1903`, `1883` | One percent, of transparency alone | gabors0 L60 |
| `1905`, `1901`, `0501`, `090D`, `090B`, `0915`, `1109`, and the reports `1885`, `1089` | `00` off, `01` on | The captures under "Sent"; `stage5-notifications.json` |
| `0701` | Timer `00`, then seconds (big-endian) | Ariazonaa `auto-power-off.json` |
| `1103`, `1082` | One signed gain per band, in tenths of a decibel | Ariazonaa `eq-band-bass-boost.json` |
| `1500` | A count (2 bytes) | Ariazonaa `stage4-state.json` L153 |
| `1501` | Index, priority, `01` connected, the name up to a NUL | Ariazonaa `stage4-state.json` L160-L190 |
| Every change's acknowledgement (its number plus `0100`) | Empty | The same captures |

A mode an answer leaves out is "not reported"; a report may carry only what changed, so a mode it leaves out keeps
its value. A level of `00` is taken for "not reported" too, to be safe. Charging `02` ("charged" in xndbogdan only) is unknown.
Charging of headphones and of the case is not read: only BudsLink and a vendor-derived source say how. The firmware is
not read: BudsLink asks `1202`, the other sources `1201`.

## Models

| Model id | Name | Batteries | Settings changed | Read only | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `M4AEBT` | Momentum 4 Wireless | one | noise cancelling, adaptive, anti-wind, transparency and its level, pause in transparency, on-head detection, smart pause, auto answer, comfort call, bass boost, auto power off, equalizer | paired devices | Ariazonaa, innerpulsenet, DanSmith888, skurtz |
| `M5AEBT` | Momentum 5 Wireless | one | as the Momentum 4; anti-wind has no "auto", and the equalizer has eight bands | paired devices | Ariazonaa `M5/`, Asfax03L L194-L313 |
| `HDBT` | HDB 630 | one | as the Momentum 4 but the transparency switch | paired devices | hatemosphere `docs/02` L49-L173, jeffsmith82, BudsLink `HDB630.js` |
| `ACAEBT` | Accentum Wireless | one | noise cancelling, transparency, pause in transparency, and see "One official source" | none | onlyilkr L112-L113, krishnakorambil-11 |
| `ACPAEBT` | Accentum Plus Wireless | one | noise cancelling, adaptive, transparency level, bass boost, equalizer, auto power off, and see "One official source" | none | Mefgner L200-L205 (captured), BudsLink `AccentumPlusWireless.js` |
| `MTW4` | Momentum True Wireless 4 | left, right, case | noise cancelling, transparency and its level, anti-wind (off, max), bass boost, auto power off, equalizer, and see "One official source" | on-head detection | gabors0 L58-L81, sandrolucy L144-L151 |
| `MTW3` | Momentum True Wireless 3 | left, right, case | see "One official source" | none | xndbogdan (vendor-derived) |
| `ATW1` | Accentum True Wireless | left, right, case | see "One official source" | none | xndbogdan (vendor-derived) |
| `MSPORT1` | Momentum Sport | left, right, case | noise cancelling, transparency, anti-wind (off, max), and see "One official source" | transparency level | fagostini/Budkeeper `11046fc` (a real one), xndbogdan L81 |

The ids of the Accentum Plus, Accentum True Wireless, Momentum True Wireless 3, Momentum Sport and HDB 630 have one
origin (the vendor's app). This is accepted because a wrong id would only leave a model unrecognised or misnamed. The
Momentum 4, Momentum 5, Accentum and Momentum True Wireless 4 ids were seen on real devices.

Why something is off:

- **HDB 630 transparency switch** (`1804`): in no source for this model.
- **Momentum Sport.** For the touch lock the sources disagree.
- **Momentum 5 anti-wind "auto".** It is acknowledged and reads back as "max" (Ariazonaa `m5-6.21.5-hardware.json`).
- **Momentum True Wireless 4.** Its on-head detection was read and never changed, and the maker's file for it does not have it. Its list of
  paired devices has two readings of the count.
- **Finding an earbud (`2C02`).** Not offered. The equalizer and bass
  boost are heard only while the sound mode is the equalizer.

### Opened on 2026-12-25

"Real" is an owner who changed it on that model and saw it reported back; "app" is a reading of the maker's own app; "program" is
another program's code for that model that nobody says was tried. Two readings of the same app count as one source. Every program that has its numbers from Smart Control (BudsLink, xndbogdan, Oein, PairFree and others)
counts as one source, "app"; the file of each model is in Omega-Destroyer/PairFree `629c134`, `data/sennheiser/devices.json`. Nothing was tried by us.

| Model | Setting | Request | Source A | Source B |
| :--- | :--- | :--- | :--- | :--- |
| Momentum 5 | equalizer, 8 bands | `1001 band gain` | Asfax03L/momentum-5-control `ee40f99` `docs/MOMENTUM5.md` L261 (real) | Ariazonaa/momentum-control `48e6dee` `M5/m5-6.21.5-hardware.json` L830-867 (real) |
| HDB 630 | equalizer, 5 bands | the same | jeffsmith82/sennheiser-controls `6a16264` `core/src/gaia.rs` L312-350 (real, and a capture) | hatemosphere/hdb630-control-macos `af0a230` `docs/02` L79-82 (real) |
| Momentum True Wireless 4 | equalizer, 5 bands | the same | gabors0/smartcontrol-linux `786b396` `docs/PROTOCOL.md` L64 (real) | app, L1087, from firmware 5.0.0 |
| Accentum Plus | equalizer, 5 bands | the same | Cat-Ling/accentum-plus-linux `ef78125` `tests/test_protocol.py` L58-71 (real answers to the reading); Mefgner/SennheiserControl `5ca1ad1` `eq.py` L186 | app, L118. **Weaker:** nobody says that a change was read back |
| Accentum Plus | auto power off | `0600 00`, seconds | Cat-Ling `transport.py` L618-621, the same tests | app, L110. **Weaker**, as above |
| Accentum | pause in transparency | `1800 on` | onlyilkr/sennsei `d1f4165` `docs/PROTOCOL.md` L114, L156-159 (real) | app, L31 |
| Momentum Sport | noise cancelling, transparency, anti-wind | `1A04`, `1804`, `1A00 01` | fagostini/Budkeeper `11046fc` `docs/SPEC.md` L138, L155, L268-269 (real: read back and listened to) | app, L798-800 |

**Where only a report tells the curve.** On the Momentum 5 and HDB 630 `1003` answers zeros, and on the Momentum True Wireless 4 nobody has shown it.
There the device sends the whole curve (`1082`) when its reports are asked for and after every change (jeffsmith82 L324-332, gabors0 L31-32, L64;
Scharkenberg/Momentum5 `0f02671`, `frames.json` L1913, a real Momentum 5). So for these three the report with the whole wanted curve confirms the change. If it is
lost, the change ends as not confirmed. A device that has not sent its curve is not changed. `1002` stays never sent.

### One official source, 2026-12-26

One official source is enough since the owner's decision of 2026-12-25 (`docs/engineering-rules.md`, H2). Here it is Smart Control 4.9.4, which keeps a
product file for each model (`assets/app/<model>.json`) with the properties it reads and writes there. Omega-Destroyer/PairFree `629c134`
publishes them (`data/sennheiser/devices.json`; commands and values in `commands.json`). `sennheiser/rests_on.rs` has a row for each model and
setting with the line, and a test fails for a row without a source. Each is read first and confirmed by reading it back.
**Nobody is known to have tried these on the model**, and the app and `dcx` say so.

| Model | Settings |
| :--- | :--- |
| Momentum 4 | sidetone (0 to 4) |
| Accentum | on-head detection, auto answer, comfort call, sidetone (0 to 2), auto power off |
| Accentum Plus | pause in transparency, on-head detection, smart pause, auto answer, comfort call, sidetone (0 to 4) |
| Accentum True Wireless | noise cancelling, transparency and its pause, smart pause, auto answer, sidetone (0 to 2), auto power off |
| Momentum True Wireless 3 | noise cancelling, transparency and its pause, smart pause, auto answer, auto power off |
| Momentum True Wireless 4 | pause in transparency, smart pause, auto answer, sidetone (0 to 2) |
| Momentum Sport | pause in transparency, smart pause, auto answer, sidetone (0 to 2), auto power off |

**Seen on real ones, the Momentum 5:** sidetone (`0805`, 0 to 4; read with `0806`: Asfax03L/momentum-5-control `ee40f99` `docs/MOMENTUM5.md` L548-550,
and Scharkenberg/Momentum5 `0f02671`, `frames.json` L2968-3121, each level with its report) and the sound mode (`0803 00 mode`, read with `0804`:
Asfax03L L270-271; Ariazonaa `48e6dee`, `m5-6.21.5-hardware.json` L725-740). Modes: 1 the equalizer, 2 speech clarity. 0 (nothing) and 3 (a profile of
the maker's app) are shown; from those the mode is not changed, because this app could not put it back.

**In the files and left closed on that day:** the touch lock of the Momentum Sport (a real one does it otherwise), the anti-wind of the Accentum True Wireless and
the Momentum True Wireless 3, which nobody has shown, and finding an earbud. The rest was opened on 2026-12-29:

### The smaller settings, 2026-12-29

Two kinds of source, read 2026-12-29. **Captures** of real ones: Ariazonaa/momentum-control `d838ebb` (MIT), `tests/CapturedPackets`, a Momentum 4 on 3.37.3 and 3.38.3 and
a Momentum 5 on 6.21.5; Scharkenberg/momentum5 `212e009` (a Momentum 5). **The maker's app**: hellzyeahh/earshot `2da98aa` (MIT), `docs/research/research_notes/Top brand
headset protocols/sennheiser.md`, notes of Smart Control 4.9.3 that name the file of each model; the table is L371-L410. Facts only.

| Setting | Request | Models by capture | Models by the app (nobody is known to have tried it) |
| :--- | :--- | :--- | :--- |
| Voice prompts | `0801 0..2`, read with `0802` | Momentum 4 (`prompts-set.json`, each listened to), Momentum 5 (`m5-6.21.5-hardware.json` L193-L215) | Accentum, Plus, True Wireless; Momentum True Wireless 3, 4; Sport (L388) |
| Touch controls | `1606`, read with `1607`; 1 is **off** | Momentum 4 (`touch-wear-podcast.json` L29-L58), Momentum 5 (hardware L93-L118) | the same but the Sport (L398) |
| Sound mode 1 or 2 | `0803 00 mode` | Momentum 4 (`touch-wear-podcast.json` L61-L91), Momentum 5 | the same six (L390). Mode 3 is a flat sound on older firmware and a profile on newer: only shown |
| Codec, only read | `0800` | Momentum 4 (`codec.json`: `05`, aptX HD), Momentum 5 (`frames.json` L989-L999: `FF`, nothing in use) | the same six (L391) |
| Battery protection | `060A`, read with `060B` | Momentum 5 (`m5-6.21.5-battery-protection.json`) | Accentum True Wireless, Momentum True Wireless 4, Sport (L397) |
| Immersive audio, head tracking | `3604`/`3605`, `3602`/`3603` | Momentum 5 (`m5-6.21.5-immersive.json`) | none |
| Low latency | `0817`, read with `0818` | none | Accentum, Accentum True Wireless, Momentum True Wireless 3, 4 (L393). The app hides it on the Momentum 4, Accentum Plus and Sport, and momentum-control never sends it: closed there |
| Tap sensitivity | `2600 0..2`, read with `2601` | none | Sport (L400) |
| Transparency level in three steps | `1802` 1, 50, 100 | none | Accentum True Wireless, Momentum True Wireless 3, Sport (L377) |
| Equalizer and bass boost | first `1000`; then `1001`, `1008` | none | Accentum, Accentum True Wireless, Sport (L451-L460) |

**`1000` first.** The older equalizer has the same numbers for other things (L472-L480), and firmware tells them apart: 3.16.4 on the Accentum and the Sport, 5.0.26 on the Accentum True
Wireless. So nothing of the equalizer is asked for or changed there before the device has answered `1000` with five bands of 6 dB either way (a Momentum 4: `05 C4 3C 00 00`). Refused, another
answer or none: no equalizer. The curve is known from `1082` alone, and only the report of the whole wanted curve confirms a change.

**What a tap does (2026-12-29).** `1601 [button, tap]` asks and answers `[button, tap, function]`; `1600` with the same three bytes changes. Button 0 is the right earbud, 1 the left; taps are 1, 2, 3 and 4 for touch and hold. The form was
recorded on a real Momentum 4, which has no taps to choose and took it all the same (Ariazonaa/momentum-control `d838ebb`, `2026-09-19_fw3.38.3_gesture-write.json` L12-L34). Which function a model offers for which tap is in the maker's app,
Smart Control 4.9.4, the class of each product (Omega-Destroyer/PairFree `67877f4`, `docs/sennheiser/PROTOCOL.md` section 4.3, `data/sennheiser/devices.json` L205, L846, L982, L1110; `touch.json` has the numbers): Accentum True Wireless,
Momentum True Wireless 3 and 4, Momentum Sport. The headphones have none. `sennheiser/taps.rs` has the lists. Functions 8 (power off) and 19 (disconnect) have no name in the code and cannot be sent. Bass boost and
the sound mode on the Sport need firmware 3.17.3, which this app does not read: they are shown, never chosen, and a tap that has one is not changed. momentum-control's own list gives 6, 9 and 10 other meanings,
from the app of the newer headphones; no earbuds here use it. Nobody is known to have tried a change on these four.

**Left closed:** aptX Lossless (`0407`), the compatibility mode (`0405`) and the eco mode (`0608`), which change the link itself or what it can carry; the language of the prompts, which the app does not
set; the room effect of the Momentum 5; health sensors of the Sport; the fit test and the hearing profile, which play sounds in the ear.

### The older headphones (2026-12-29)

CX 350BT, HD 250BT, HD 350BT, HD 450BT, HD 450SE, HD 458BT and IE 80S BT have a service of their own, `a2129ff3-081b-4c45-8afe-469d9c4842eb` (the newer ones end in `ec`), the same frame with version 1, the vendors `0494` and `000A`, and
other numbers. An answer is the number of the question with the top bit set, and begins with a status, 0 for success. The source is the maker's app, Smart Control 4.9.4, whose product file for each model
Omega-Destroyer/PairFree `67877f4` publishes as data: `data/sennheiser/gaia2.json` (L10, L165, L320, L506, L692, L878, L1064) and `docs/sennheiser/PROTOCOL.md` section 4.9. Official, and alone: nobody is known to have tried a
change on one, and no recording of one was found. The commands are in `sennheiser/older.rs`, what each change rests on in `rests_on.rs`.

| Setting | Question, change | Values | Models |
| :--- | :--- | :--- | :--- |
| Battery | `0182` | percent | all but the IE 80S BT, whose file has none |
| Sound mode | `0786`, `0706 00 mode` | 1 equalizer, 2 speech clarity | all but the IE 80S BT |
| Sidetone | `0787`, `0707` | 0 off, 1, 2 | HD 350BT, 450BT, 450SE, 458BT |
| Smart pause, auto answer | `0682`/`0602`, `0684`/`0604` | 0, 1 | IE 80S BT |
| Voice prompts | `0781`, `0701` | 0 off, 1 tones, 2 voice and tones | IE 80S BT |
| Auto power off | `000A:0189 00`, `000A:0109 00` | seconds: 0, 900, 1800, 3600 | IE 80S BT |
| Codec | `0184` | as on the newer ones | IE 80S BT, only read |

They never say which model they are, so the whole Bluetooth name has to be the model's; with another name nothing is opened. **Left closed:** their equalizer (bass, middle, treble: the app computes a set of filters, `000A:021B`,
which cannot be read back; only two numbers that the app stores beside it can), power off (`000A:0204`), the language of the prompts and the button of the IE 80S BT. CX 400BT, Momentum True Wireless 1 and 2 speak the
same over Bluetooth Low Energy alone, after a step of pairing that no source saw working.

### Packets of their own (2026-12-29)

The Momentum 3 (its Bluetooth name is "MOMENTUM 3"), PXC 550 and PXC 550-II have a third service, `1ddce62a-ecb1-4455-8153-0743c87aec9f`, and packets of their own: `2A`, then `EB FE 01 00 01 00 00 00`, the length, a CRC-8 (`07`, from `FF`),
module, sometimes a submodule, command and payload, all with the low byte first, then `2A`; inside, `2A` is written `3F 2F` and `3F` is `3F 3F`. The source is the maker's app, Smart Control 4.9.4 (`m3.json`, `pxc550.json`, `pxc550II.json`), as
Omega-Destroyer/PairFree `67877f4` published it: `data/sennheiser/nautilus.json` and `docs/sennheiser/PROTOCOL.md` section 4.10. Four packets in the test were made with the app's own check function, says PairFree. Official, and alone: nobody
is known to have tried a change on one, and no recording was found. The commands are in `sennheiser/nautilus.rs` and `picks.rs`, what each change rests on in `rests_on.rs`.

| Setting | Question, change (module:command) | Values | Models |
| :--- | :--- | :--- | :--- |
| Battery | `12:03`; `12:01` | percent; a voltage and one of five steps, shown as 20 to 100% | Momentum 3; PXC 550s |
| Noise cancelling | `17:09`, `17:08` | 0 off, 1 airplane, 3 outdoors, 4 home | Momentum 3, only while its switch is on |
| Noise cancelling | `17:04`, `17:03` | 0 off, 1 on, 2 adaptive | PXC 550s |
| Smart pause | `08/EF:01` with 2, with 0 or 1 | 0, 1 | all three |
| Voice prompts | `07:05`, `07:01` | 0 off, **1 voice, 2 tones** (the other way round than on the others) | all three |
| Language of the voice | `07:03`, `07:02` | 0 to 7: English, German, French, Spanish, Chinese, Japanese, Russian, Korean | all three |
| Codec | `0A:10` | 0 SBC, 6 aptX, 10 AAC, 90 aptX LL | Momentum 3, only read |
| Sound | `0A:08`, `0A:07` | 0 neutral, 1 club, 2 movie, 3 speech, 4 director | PXC 550s |
| Boost, virtual speakers, reverb, dynamic loudness of the director's sound | `0A/FF:08`, `02`, `04`, `0A` with 4; `07`, `01`, `03`, `09` with 4 and the value | 0 off, then up to 3 in the order of the app's list | PXC 550s, only while that sound is on |
| Call enhancement | `0A:04`, `0A:03` | 0, 1 | PXC 550s |

A question and a change of smart pause have the same numbers, so what was asked decides how the answer is read, and only a question after the change confirms it. No answer
has a number of its own: the first one after such a change may still be about the change, so it counts for nothing and the question goes out once more. The same for any question of these models that got no answer in time. The answers to other changes hold nothing, or a number that no source
explains; it is not used. An unknown value is not shown as one of these.

**Left closed:** transparency of the Momentum 3 (`17:11` only turns it over: there is no command for on or off, so a change could do the opposite of what was chosen); what it does with the music meanwhile (`17:0A`: the maker's word is
"ambient audio on", PairFree reads it as "pauses"); its equalizer (`0A:0D`: raw filters, which cannot be checked for loudness and are not read back as gains); the strength of the adaptive mode (`17:05`, 0 to 8) and the middle of the switch
(`17:12`), whose values no source explains; the voice assistant (`06:41`); the firmware version (`01:17` would write it).

Not supported, and not recognised:

| Models | Why |
| :--- | :--- |
| CX 400BT, Momentum True Wireless 1 and 2 | The older protocol over Bluetooth Low Energy (see above; isg32 `docs/devices/`; WhiteAls/bt-gaia-control `4caa872`) |
| CX True Wireless, CX Plus True Wireless, Sport True Wireless | Bluetooth Low Energy only (xndbogdan `PROTOCOL.md` L590); no public capture |

A device with another model id is listed as "Sennheiser headphones or earbuds" and nothing more is sent: the battery
layout of an unknown model is not known.

**Two switches.** On the Momentum True Wireless 4, the Momentum Sport (Budkeeper L155) and the Accentum, noise cancelling and transparency are two switches,
and transparency wins: a real Accentum read back `1A05` = 1 and `1805` = 1 after `1804 [01]` (onlyilkr L139-L147),
gabors0 L59 says the same of a real Momentum True Wireless 4, and sandrolucy (3.6) keeps the two apart and shows
transparency first. So transparency is asked before noise cancelling, the mode shown is transparency when it is on,
noise cancelling that is on is not shown while transparency is not known (rule A1), and turning noise cancelling on
under transparency is refused.

## What confirms a write

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
| Noise cancelling | Reading `1A05` back after the acknowledgement, within 5 s | The acknowledgement is empty, and a report (`1A85`) may be lost (sandrolucy L145), so neither counts |
| Adaptive, anti-wind | Reading `1A01` back, the pair `03` or `01` | As above |
| Every switch, level, time and the equalizer | Its own question, from "Sent" | As above. The equalizer needs the whole curve to match; on three models its report confirms, see "Opened on 2026-12-25" |

A change can move other settings. These are read again once it is confirmed: transparency and noise cancelling after
each other on the models with two switches (sandrolucy: a change of transparency is not reported as a change of noise
cancelling), the level and transparency after each other and after anti-wind on the headphones (Ariazonaa
`stage6-8-anc-writes.json`: both went to 0), and smart pause, auto answer and auto power off after on-head detection
(hatemosphere `docs/02` L165). The level is ignored while adaptive is on, so that change ends as not confirmed.

A change is sent once, after the request in flight. The value is read back after the acknowledgement; without an
acknowledgement the change runs out, and nothing more is sent. An answer with the old value asks again a second later; an error
answer (`1B84`, `1B80`) ends the change as not confirmed. An answer that may belong to an earlier question that went
unanswered confirms nothing. A change is refused unless the device reported the value on this link. The tests in
`crates/dc-api/src/session/sennheiser/tests.rs` cover devices that only acknowledge, refuse, keep the old value,
answer late and send reports nobody asked for.

## Open

- **Recognition.** skurtz says the control service is not in `bluetoothctl info` of their Momentum 4, which contradicts
  BudsLink, which matches it there. If BlueZ does not list it, the device is not recognised (it fails safe); no
  name-only match was added.
- **Silence check.** None (rule H6): nobody has shown that an idle device answers a request.
- **Reports.** The app asks for reports of the battery and of the noise control, transparency and equalizer a model
  has. The other settings are not reported and are read at connecting and on a refresh. A change made on the
  device shows when a report comes; sandrolucy saw reports get lost, so `dcx status` shows when each value was read.
- **Older Momentum 4 firmware.** `1003` is refused on 2.13.42 (andr3-santos L101), so the equalizer has no value there and
  a change of it is refused before anything is sent. Between that and 3.18.0 nobody has said what `1003` answers.

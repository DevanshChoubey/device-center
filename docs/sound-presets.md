# Sound presets in the headphones

Written 2026-12-24. **Not tested on hardware by us.** Offered on the Sony WH-1000XM4 only.

`dc_api::sound_preset` stores a preset in the headphones' own equalizer slot, so it does not depend on this
computer, and puts back what was there. In the app: the headphones' page, Sound, "Sound presets". In a terminal:
`dcx sound-preset show|open|store|undo`.

## Which slot keeps a curve

The headphones have three presets with values of the person's own: Manual (`A0`), Custom 1 (`A1`) and Custom 2
(`A2`). A curve is written with `58 01 FF 06 <six values + 10>`, which names no preset.

| What is sent | What a WH-1000XM4 does | Source |
|---|---|---|
| `58 01 <preset> 00` | chooses the preset and answers with its curve | mos9527 `d9f7a61`, frames in the commit message, "Confirmed on that headset" |
| `58 01 FF 06 …` while Bass Boost (`16`) is in use | applies the curve and reports **Manual** (`A0`) | mos9527 `d9f7a61`, `59 01 A0 06 …`; chikirao/sony-device-center pull request 39 (macOS, read back in a new session) |
| `58 01 FF 06 …`, preset before not stated | reports Manual with the new values, "remained applied, including after noise-control testing" | marconvcm/sony-device-center pull request 69 (Windows 11), merged as `c4a4f99a` |
| `58 01 A0 00`, then `58 01 FF 06 …` | the values stay and read back | marconvcm/sony-device-center issue 81 (firmware 3.0.1) |
| `58 01 A0 06 …` (preset and curve together) | acknowledged and dropped: Bass Boost stays | mos9527 `d9f7a61`; pull requests 39 and 69 |
| `58 01 A0 06 …` | on firmware 3.0.1: heard at first, and **about 2 s later the stored Manual values are back** | issue 81 |
| `58 01 FF 06 …` while Custom 1 or Custom 2 is in use | **not known** | no source or recording found |
| `58 01 A1 06 …`, `58 01 A2 06 …` | **not known**; a preset with a curve is dropped for `A0` | none |

Read 2026-12-24: https://github.com/marconvcm/sony-device-center/issues/81 , `/pull/69` , `/issues/55` ;
https://github.com/chikirao/sony-device-center/pull/39 ; that repository at `3510c9ae` (MIT);
https://github.com/mos9527/SonyHeadphonesClient/commit/d9f7a61deafd837f267d26068e93321de8f089a2 (MIT).

So:

- Presets are stored in **Manual** only. Custom 1 and Custom 2 are named on the page as not offered.
- Nothing is written unless Manual is in use. With Custom 1 in use the curve could land in Custom 1, over values
  nobody was shown.
- The headphones report a slot's values only while it is in use. The page therefore asks to switch to Manual first.

## Writes used, and their proof

No command was added and the guard's lists are unchanged. Two payloads that were already sent are used:

| Bytes | For | Real hardware | Second, independent source |
|---|---|---|---|
| `58 01 <preset> 00` | choose Manual; choose the preset used before | mos9527 `d9f7a61` | Gadgetbridge `SonyProtocolImplV1.java` and its test (`58:01:a0:00`), mirror `a0948ee` |
| `58 01 FF 06 <b0..b5>` | the curve | mos9527 `d9f7a61`; pull requests 39 and 69 | Gadgetbridge `SonyProtocolImplV1.java` L409-426 and its test |

Each is followed by the read-back `56 01`, as before.

## The steps

1. Choose Manual, if it is not in use. The preset that was in use is noted.
2. Show what is in Manual. The person confirms that it is replaced.
3. Write the old values to `sound-originals/<keyed device id>.json` in the app's data folder. If that fails, nothing is
   sent. The file has no address and no name.
4. Send the curve. The headphones must report Manual with exactly these values.
5. Wait 3 s and choose Manual again, so they load what they stored (issue 81: about 2 s). They must report the same
   values. Only then is the preset called kept.

"Put the original back" runs steps 4 and 5 with the old values, then chooses the preset that was in use before, and
removes the file. The first original stays when one preset of ours is stored over another. If the person changed
Manual themselves meanwhile, those values become the original.

What we say: it is stored in the headphones. Pull request 39 read it back in a new session. No source was found that
says it is there on a phone or after the headphones were switched off, so the app does not say so.

## The presets

Steps of Clear Bass, 400 Hz, 1 kHz, 2.5 kHz, 6.3 kHz and 16 kHz. They are our own choice, by no measurement, with no
claim about health or hearing. All are cuts: an equalizer that raises a band can push a loud passage past full scale,
one that only lowers cannot.

| Preset | Values |
|---|---|
| Voices | -3 -1 0 0 -1 -3 |
| Less boom | -4 -1 0 0 0 0 |
| Night | -3 0 0 -1 -2 -3 |

The band names are from BudsLink `configureWindow.js:257` (`c7d169b7`) and marconvcm/sony-device-center's README.
**How many decibels one step is, how wide a band is and what Clear Bass does are not known.** One client's screen writes
"dB" beside the values, without a source. We say "steps". Sony's help pages could not be reached from where this was
written.

## Closer to neutral: not offered

`sound_preset::closest` fits the few whole steps to a wanted curve and returns what stays different. It is tested with
made-up bands. No model uses it, because two things are missing:

1. **How much one step of each band changes at each frequency.** It can be measured on the owner's headphones: the same
   signal with one band at 0, -5 and -10.
2. **A measurement of the WH-1000XM4 that we may distribute.** None is in this repository.

| Data | Licence found (read 2026-12-24) | Use |
|---|---|---|
| AutoEq, `jaakkopasanen/AutoEq` | MIT, "this software"; nothing about the measurements, which are others'. Issues 1107 and 1112 ask; no answer from the maintainer | not used |
| oratory1990, crinacle, Rtings, Innerfidelity | not read: their sites could not be reached from where this was written. None is quoted by AutoEq | not used |
| OPRA, `opra-project/OPRA` | README: CC BY-SA 4.0 for the data, which it says was taken in from AutoEq | not used: it cannot give more rights than its source had |

Nothing was taken from any of them. Needed: written permission from whoever **measured** the WH-1000XM4 to distribute
that curve (or values computed from it) under AGPL-3.0-or-later or a licence that fits it, for instance CC BY 4.0 or
CC0, and the same for the target curve if it is not our own. Or a measurement made for this project. AutoEq's
permission alone is not enough.

## Another model

Add a row to `OFFERS` in `sound_preset.rs` with its slot and values, once two sources, one of them real hardware, show
which slot keeps a curve. The module takes six values, so a ten-band model needs more than a row.

## To find out about Custom 1 and Custom 2

On the owner's headphones, noting the values first, because this may replace what is in Custom 1:

1. `dcx set <device> eq custom1`, then `dcx status <device>`: write the values down.
2. `dcx set <device> eq-bands` with other values, then `dcx status <device>`. Does it say Custom 1 or Manual?
3. `dcx set <device> eq bright`, then `custom1` again, and `dcx status <device>`. Are the new values there?
4. Set the old values again in the same way, or in Sony's app.

If step 2 says Custom 1 and step 3 has the new values, Custom 1 can be offered.

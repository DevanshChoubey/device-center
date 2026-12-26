# JBL frame audit

Every frame the JBL port sends or reads, checked against independent sources. Written 2026-12-21. The lists are in
`crates/dc-protocol/src/jbl/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests check it.

**Result.** Five models are supported over their own control link: the Live 770NC, the Tune Flex 2, the Wave Buds 2, the TUNE BUDS and the Tune Buds 2, all with
settings. Seven reads and six kinds of change are sent. Each change of a model has two owners' programs or captures, or the maker's app with the place in it (`BASES` in `jbl/models.rs`; a test
fails without either). Every other JBL model keeps the generic Google Fast Pair support. Nothing here has been tried on a real device by us.

## Sources

BudsLink has no JBL support. The projects below are used for facts only (`docs/upstream-sync.md`, "New brands"); no code was
copied from any of them. All were read on 2026-12-20, the last two rows on 2026-12-22.

| Source (github.com) | Commit | Licence | What it gives |
| :--- | :--- | :--- | :--- |
| Limplom/jblcli | `0376a54` | Unlicense | A Live 770NC: an HCI capture of JBL's Android app (2026-12-14, firmware 4.9.0) and its owner's program |
| mauricioprado00/jbl-ctl | `0927c9f` | MIT | A Live 770NC: another owner's captures and program, with a read-back after each change |
| duskyme/jbl-tune-flex-ctrl | `b8bb0ed` | none: facts only | A Tune Flex 2: its owner's program and tests |
| edsuuu/OpenHeadphones | `dfb48e8` | MIT | A Tune Flex 2: notifications of the earbuds in its tests |
| AhmadRun/jbl-control | `a276b85` | MIT | A Wave Buds 2, firmware 2.7.0: a log of the link (`tests/fixtures/wave-buds-2.txt`) and its owner's program |
| Omega-Destroyer/PairFree | `0ebba78` | GPL-3.0-or-later | A reading of JBL's app (`docs/jbl/PROTOCOL.md`) and users' device reports (`data/jbl/reports`) |
| NeoHBz/JBLProtocol4 | `e7a5a50` | MIT | Another protocol, of the Tune 780NC; it only shows that the model is not one of these |
| ncr/omarchy-headphones | `a342576` | MIT | Another owner's Wave Buds 2: a capture of 2026-09-17 (`docs/captures/jbl-wave-buds-2.txt`), used here for the four modes |
| gijogadds/JBL-Headphones | `797cb5a` | MIT | **Official** for what a model has: files of JBL Headphones 5.38.2, one per model (`data/models/*.json`, `data/product_feature.json`, `data/product_list.json`), and a reading of the app that names its classes (`REA.md`). Owners report the Tune Buds 2: modes, equalizer, balance (`docs/model-compatibility.md:118`). Read 2026-12-25 |
| HellzYeahh/earshot | `2da98aa` | MIT | **Official** for the commands: a reading of JBL Headphones 5.37.10 that names the class of each command and the control class of each product id (`docs/research/research_notes/Top brand headset protocols/jbl.md` L88-L135, L322-L360). Its driver derives from jbl-control and is not used. Read 2026-12-25 |
| Gadgetbridge (mirror pschmitt/Gadgetbridge), `JblTwsSupport.java` | `a96c488` | AGPL-3.0 | The Tune Buds 2 and the Tune Flex 2: the same modes, level, balance and voice prompts. Read 2026-12-25 |
| emperorbug46/JblTray | `5ccf929` | MIT | The name of a Tune Flex 2 (`src/Startup.cs:35-49`), no frames |

c8dhjp4tyv-bit/jbl-wave-buds2-firmware-research has no licence that we found and is no source here. PairFree's noise control table names duskyme's work, so on the Tune Flex 2 the two count as one; there the
second source is OpenHeadphones.

## Evidence by model

| Bluetooth name (exact) | Product id | Read | Changed | Not offered, and why |
| :--- | :--- | :--- | :--- | :--- |
| JBL Live 770NC | `20CE` | battery, firmware, noise control, equalizer, spatial sound, low-volume equalizer, balance, VoiceAware, voice prompts, automatic power off | the four modes, the six presets, spatial sound, low-volume equalizer (jblcli and jbl-ctl); balance, VoiceAware, voice prompts, automatic power off (jbl-ctl and PairFree) | equalizer off: jbl-ctl alone. Noise cancelling level: no source on this model |
| JBL Tune Flex 2 | `210E` | batteries, firmware, noise control, its level, equalizer, voice prompts, balance | the four modes, the level 1 to 7, the six presets (duskyme and OpenHeadphones); voice prompts and balance (official: `jbl_tune_flex_2.json`, and Gadgetbridge has both) | equalizer off: the two send different payloads. Spatial sound, VoiceAware and automatic power off: this family has another command for them (`06` with a number), which this app does not build, and the readings differ on VoiceAware |
| JBL Wave Buds 2 | `2100` | batteries, firmware, noise control, voice prompts, balance | the four modes (omarchy-headphones' capture, each reported back; jbl-control `README.md:33` on hardware). Off is `10 01 00 02 00 03 00` in both (capture L65, `bin/jbl/protocol.py:138`) and not the `13` of the others, which no source shows on this model. Voice prompts and balance (official: `jbl_wave_buds_2.json`; jbl-control switched the prompts on a real one) | VoiceAware: jbl-control sends another last byte. Equalizer: the answer in the log is cut off, and jbl-control sends a calibration of -1 where the others send 0; a user's report (`2100_2.9.0_0.24.2.txt`) shows a stored curve with -1. The level: the earbuds left the question unanswered in the log |
| JBL TUNE BUDS | `20B9` | batteries, firmware, noise control (one user's report, `20B9_6.1.0.txt`), voice prompts, balance | the four modes, voice prompts, balance (official: `jbl_tune_buds.json`, class `u3.bes.TuneBudsControl`). **Nobody is known to have tried a change** | equalizer: the app has other curves for this model (`jbl_tune_buds_tws.json`), which nobody published. VoiceAware and automatic power off: the readings give two forms |
| JBL Tune Buds 2 | `210C` | batteries, firmware, noise control, its level, equalizer, voice prompts, balance | the four modes, the level, the six presets, voice prompts, balance (official: `jbl_tune_buds_2.json` and `product_feature.json:57-61`, class `u3.protocol3.TuneBuds2Control`) | as the Tune Flex 2 |

Not supported, and never sent anything of this protocol: the models on Airoha chips (Live Buds 3, Tour Pro 3, Wave Beam 2), those of
"protocol 4" (Tune 780NC, Endurance Peak 4), other models of this protocol without a report of their own (Tune 720BT), and the Chinese
Live 770NC (`20CF`).

## Not supported

A name that is not one of the five in the table is not recognised as JBL here (one `-LE` at its end is left out, see "Recognition"). JBL sells several protocols under similar
names, so nothing is guessed from "JBL" alone. Such a device is read over Fast Pair if it lists that service, as before.

## Recognition

The whole Bluetooth name decides, with at most one `-LE` at its end left out. JblTray saw a Tune Flex 2 that once presented itself
with that ending (on Windows). BlueZ can do the same, from its source only: it holds an LE address and a classic one that are equal
as one device (`src/device.c`, `device_addr_type_cmp`) and takes the name the LE side advertises (`src/adapter.c`). The LE address is
then looked for under the same name, never under one with `-LE-LE`. The session's check of the product id and address is unchanged.

## Link

The frames travel over GATT: notifications of characteristic `65786365-6c70-6f69-6e74-2e636f6d0001` ("excelpoint.com", `0001`) and
writes with response to `...0002` (jblcli `src/jblcli/frames.py:18-19`, jbl-ctl `jbl.py:17-18`, OpenHeadphones
`src/protocol/jbl.rs:12-14`). They are not on the classic (audio) address but on a second, LE one, often random and changing, named
after the classic device with `-LE` at the end (duskyme `README.md:95`, jbl-control `bin/jbl/fastpair.py:42-51`).

`dc-transport` (`LinkProfile::GattNamed`, Linux) looks for that name among the addresses BlueZ hears, and once per connection of the
classic device (and for a lost link, below) by LE discovery of up to 30 s. **A name proves nothing**: a neighbour's headphones of the same model have the same one.
So the session waits for the device information, which the device sends by itself when notifications are switched on (jblcli waits
2.5 s for it, then asks), and reads, shows and changes nothing until it holds the paired device's own address and the product id of
the model. The only frame such a foreign device can get from us is the request for that information, `AA 11 00`.

**The control link or Fast Pair.** When there is no such link, it cannot be opened (Windows and macOS have no GATT link yet), it drops
before it said whose it is, or it is not this device's, the device is read over Fast Pair until it connects again, if it lists that
service; the reason is shown in the app, in `dcx` and in the JSON. Without Fast Pair every reading has that reason.

**A control link that worked and drops** is opened again on the address it had (15 s limit). If that does not bring it back, one more
discovery looks for it, never within 60 s of the last one; the page says "Reconnecting" meanwhile. Only then is the device read over Fast Pair
(the coordinator's decision, 2026-12-22; `dc-api` `manager/discovery.rs`). Not tried on a real device.

Known limits:

- jblcli blanked the address in its Live 770NC capture, so it is not shown that this model reports its classic address in the
  information. If it does not, the control link is refused and the device keeps Fast Pair: safe, and a report would settle it.
- One program at a time can hold the control link. While the JBL app on a phone has it, the address is not advertised.
- jbl-control found that BlueZ's own GATT client was refused by a Wave Buds 2 and used a socket of its own. Ours is BlueZ's, so this
  model may only ever reach Fast Pair here, without its settings. `docs/devices.md` and the changelog say so.
- PairFree says that a Tune Flex 2 also answers on its classic address (`docs/jbl/PROTOCOL.md` section 3), which BlueZ keeps as one device
  with the audio one; duskyme found that address unreachable. The transport does not use that address; without an address named `-LE` the device keeps Fast Pair.
- The search can take 30 s before Fast Pair takes over.
- `dcx record` keeps the first link only. Recorded while the device is read over Fast Pair, the file says `protocol: gfps`.

## Frames

`AA`, the command, the payload length, the payload. There is no checksum, so a frame whose length does not fit in its notification is
dropped whole. The length is one byte; it is two, low byte first, for `06`, `13` and every `A2` but the request `AA A2 02 01 FF` (jblcli
`src/jblcli/frames.py:24-84`, OpenHeadphones `src/protocol/jbl.rs:192-205`). One notification can hold several frames, and a frame is never
continued in the next one. The firmware drops frames written back to back (jbl-control waits 0.45 s, `bin/jbl/device.py:21`), so the session
sends one request at a time and at least 450 ms apart.

| Command | Sent | Read as |
| :--- | :--- | :--- |
| `11` | empty | `12`: name (16 bytes, not kept), product id (low byte first), colour, a battery byte (not read), address (last byte first), firmware `a.b.c` |
| `25` | `00` | `01`, left and right charging, left and right level, case charging, case level. `7F`, `FF` and 0 are "not reported", others above 100 invalid. Headphones repeat one level on both sides; two different ones are an error |
| `91` noise control | read `11`; set `10 01 a 02 b 03 c` with one of the three on; off `13`, on the Wave Buds 2 the same pairs with none on | `12` and the same pairs: `01` noise cancelling, `02` Ambient Aware, `03` TalkThru, none of them off; anything else is an error |
| `91` level | read `21`; set `20 04 n`, n from 1 to 7 | `22` and pairs, of which `04` is read |
| `A2` equalizer | read `01 FF`; set `03`, the preset's number and its whole curve | `04` and a curve. A preset is named only when its number and all ten gains match; another curve is "custom", number 0 is off. `C9` and `CA` are the device's own curves and are not read |
| `9D` spatial sound | read `01`; set `00 on kind` | `02 on kind`: `01` music, `02` films, `03` games |
| `9E` low-volume equalizer | read `01`; set `00 on` | `02 on` |
| `93` voice prompts | read `04`; set `03 on` | `05 on`: 1 spoken, 0 tones. `02` is the language and is not read |
| `98` VoiceAware | read `01`; set `00 level on` | `02 level on`, level 1 to 3. The level stays while it is off, so it goes along as last reported |
| `A8` balance | read `01`; set `00 01 on 02 n` | `02 01 on 02 n`: 100 is the middle, less is left. This app sends 85 to 115, always on |
| `21` status | `30`, the whole of it | `22`, `30`, nine values that are not read, then the automatic power off: on, minutes (low byte first; `FFFF` is absent) |
| `33` automatic power off | set `on`, minutes (low byte first): 30, 60 or 120, or off with 120 | the status |
| `00`, `EE` | never | The device acknowledges, or refuses, a command (jbl-ctl `jbl.py:113`; one source, so an acknowledgement confirms nothing) |

The six preset curves are byte for byte those of JBL's app in jblcli's capture, and the numbers and gains are the same in jbl-ctl,
duskyme and jbl-control. On the Tune Flex 2 the calibration is 0 for them: OpenHeadphones always sends 0, and duskyme's program, which
calculates it, gets 0 for these six (its test `Calibration_is_zero_when_design_eq_headroom_covers_the_boost`). A curve of the user's
own could need another, so none is offered.

### Balance, VoiceAware, voice prompts and the automatic power off (Live 770NC, 2026-12-25)

jbl-ctl `0927c9f` (MIT) `jbl.py:148-181` and `:221-278` reads each, changes it and reads it again; its README (lines 8 to 24) shows the values of its owner's headphones. PairFree `0ebba78`
`docs/jbl/PROTOCOL.md:119-135`, `:197` and `:211-213` has the same bytes from the maker's app, and its `data/jbl/devices.json:817-843` (`629c134`) lists all four for this model, with 30, 60 and 120
minutes. They differ in two small things, and this app does what the real headphones took: jbl-ctl goes to 15 steps on each side and PairFree to 16 (sent: 15; shown: 16 as well), and PairFree writes
the middle as "off" where jbl-ctl writes 100 and on.

## What confirms a change

A report of the value asked for, within 5 s of the change. When the device acknowledges the change, reports another value or stays silent
for 1.5 s, the setting is read once more. Another value reported leaves the change waiting; at 5 s it is not confirmed and the
reported value is shown. That happens on the Wave Buds 2 with one earbud in the case: they answer with the mode they stay in
(jbl-control). A change is refused when the setting was not reported on this link, or while another change waits.

Every value is a `Snapshot`: it is not shown for every model that the device reports a change by itself. There is no silence check
(rule H6).

## Never sent

The guard has these on its denylist: `95` factory reset, `97` power off, `F0` firmware update, `AA` preserve settings, `13` and `15` the
usage statistics (PairFree section 8; jblcli blocks the first two as well, jbl-control the first), `23` and `36` make the earbuds ring (a hearing risk,
and one user reported that it does not work on the TUNE BUDS), `34` voice assistant (restarts the device), `80` and `81` audio and
video mode (drops the link). It builds nothing that is not on its allowlist.

## Opened under the rule of 2026-12-25

One official source is enough (H2 in `engineering-rules.md`). The files of the maker's app say which settings a model has, and two readings name the commands:

- **The device decides.** A setting is offered only once the earbuds answered its question in the form we know; each change is read back.
- **The presets.** `REA.md` has other numbers for two of them than the app's own file next to it (`data/presets/standard_preset_eq.json`). The file, and jblcli's capture, are ours.
- **What nobody is known to have tried** is said under the page and in `dcx`: every change of the TUNE BUDS, the balance of the Wave Buds 2, the voice prompts and the balance of the Tune Flex 2, and the
  level and the voice prompts of the Tune Buds 2.
- **Off for the equalizer** of the Live 770NC and the Tune Flex 2 stays closed: one source, or two that differ.
- **Other models of this protocol** are in the same files (Tune Beam 2, Vibe Buds 2, Vibe Flex 2, Wave Flex 2, Tune Beam, Tune Flex, Live Pro 2, Live 670NC and more). None is added here: each needs its own check
  and the coordinator's word.

## Left out

Possible later, with two sources for the Live 770NC (jbl-ctl and PairFree): the volume limiter `A5` (a hearing safety feature, so it would need a confirmation). Touch controls `77`, the serial
number `94` and the "feature" command `06` are not read.

## Captures

`dcx record` on a JBL link uses the JBL scrubber. The device information keeps its product id and firmware; the name becomes `*`, the
paired address the recording's own (so the recording still replays), any other address zeros. The other frames in the table pass; every
other payload, such as a serial number, is set to zero and counted as masked. Bytes that are no whole frame are zeroed and counted as
not masked.

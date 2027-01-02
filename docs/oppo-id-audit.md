# OPPO, OnePlus and Realme message audit

Every command the OPPO-family port sends, checked against a second source: the number, the payload and the values.
Written 2026-12-05. The lists are in `crates/dc-protocol/src/oppo/guard/lists.rs` (`SENT`, `SWITCHES`, `NEVER_SENT`,
`OFF`); that file is the authority and `oppo/guard/tests.rs` checks it.

**Result.** Eighteen commands are sent as requests, nine switches changed and eight gesture functions written, all with a second source.

The init of the two Nord rows also sends `0200`, `0201`, `012F` and its own form of `0205`, on a list of its own (section "The Nord rows' session"). Each id has a second source; that section says which payloads have one source.

The earbuds' own requests are answered, with one source each (section "Answers").

A saved custom equalizer curve can be changed, never added or deleted (section "Custom equalizer"); the hearing profile is changed only on the confirmed rows whose owner line names it (section "Hearing profile"). High-res audio (`18`) and, on the rows no owner line names for it, dual connection (`11`), every
setting of the Buds Wireless 3, the dynamic bass of the Nord Buds 4, parts of the added OnePlus, OPPO and
realme rows, and most settings of the unconfirmed rows (sections below) are read but not changed. Since 2026-12-25 a setting is also changed where two separate public sources agree on it for the model (section "Opened with two public sources"), or the maker's own list has it for the model ("Opened by the maker's own list"); where another section says that such a setting is read only, that section is older. Game mode and 3D audio of some confirmed rows are changed only on a link whose command bitmap settles them (section below). Sixteen commands or ranges are never sent, and anything
else is refused. The owner has tested none of this.

## Sources

BudsLink is the first source: `opoBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were read
on 2026-12-05. Only names, numbers and single captured frames were taken, no code.

| Source | Commit | Licence | Used for |
| :--- | :--- | :--- | :--- |
| Private protocol notes (owner-held), PN-OPPO-24 to PN-OPPO-47 | in the notes | in the notes | Until 2026-12-17 the second source of every number sent (PN-OPPO-42), the denylist (PN-OPPO-43), and the first source of the Nord Buds 4 and Nord Buds 4 Pro rows (section below; read 2026-12-12) |
| utkarshhxd/realme-buds-control, `buds/protocol.py` | `e095201` | MIT | Captured answers of Buds Air 8 (firmware 1.1.0.104). Since 2026-12-17, the second source of every command and switch sent except `0103` and `0205` (read 2026-12-17) |
| Omega-Destroyer/PairFree | `46e760b` | GPL-3.0 | Noise control and equalizer values of the Buds 4. Since 2026-12-17, the second source of `0103` (`docs/oneplus/PROTOCOL.md`), `0205` and `0401` (`data/oneplus/commands.json`), of `0200` and `0201` (`docs/oneplus/CATALOG_MAPPING.md`) and of the gesture function bytes (`docs/oneplus/CATALOG_MAPPING.md`, the maker's own table), and the maker's app's own gesture writes and read (`data/oneplus/emulator_vectors.json`, frames HeyMelody 117.6.6 sent to a made-up Buds Pro 2), read 2026-12-17 |
| hakimifr/realme-buds | `b8122f9` | GPL-3.0 | Captures of Buds Air 7 Pro |
| hrithikvish/OnePlusBuds4-ANC-Quick-Toggle | `0e50696` | none | Noise control values of the Buds 4 |
| OP22007/Sony-Sound-Studio | `c089ec8` | MIT | Bass level of the Buds 4. Since 2026-12-17, the reading order of the command bitmap and its bits 38, 47 and 49 (`src-tauri/src/oneplus.rs` L221-224, L259, L422, L1195) |
| Logs in BudsLink issues 85, 94, 95 and 112, and the logs of PN-OPPO-24 | | | What real earbuds answer. In the BudsLink logs, BudsLink sent the requests |

Sony-Sound-Studio's `src-tauri/src/oneplus.rs` (`c089ec8`) has been read for `041B`, `0403`, `0404` and `0406` since
2026-12-21: it agrees on each number and payload (next section).

## Extra sources

Read 2026-12-21, because most rows rested on realme-buds-control as their only public second source. The rows are
`MORE_COMMANDS` and `MORE_SWITCHES` in `oppo/guard/lists.rs`, each with its file, its line, where the source has its
facts from (`Origin`) and whether it gives our payload too (`Gives`). PairFree was read at `0ebba78` for these.

**No source contradicts a byte this app sends.** Two differences are noted below: the bass range, and the name of one
preset of the Buds T01, which is not written.

**What is independent of what.**

| Source | Has its facts from | Counts as |
| :--- | :--- | :--- |
| Sony-Sound-Studio `oneplus.rs`, `oneplus_models.json`, `docs/research/` | Its own reading of HeyMelody 117.6.6 (`docs/research/oneplus-heymelody.md` L5-14). It names no other client | HeyMelody |
| PairFree `docs/oneplus/PROTOCOL.md` sections 1 to 13, `data/oneplus/commands.json`, `devices.json` | Its own reading of the same HeyMelody file: both give the package hash `c646b6f6…` | HeyMelody. With Sony-Sound-Studio it is one source read twice: that rules out a misreading, not an error of the app |
| PairFree `data/oneplus/emulator_vectors.json` | The frames the unmodified HeyMelody 117.6.6 sent to a made-up Buds Pro 2. The app's bytes, not a reading of its code; no real earbuds | HeyMelody |
| PairFree `docs/oneplus/PROTOCOL.md` section 14, `data/oneplus/realme.json` | Its own reading of realme Link 5.8.811 | realme Link |
| hakimifr/realme-buds `docs/PROTOCOL.md` L36-51, level `app` | Its own reading of realme Link 5.8.811 | realme Link |
| The same file, level `reported` | A real Buds Air 7 Pro, as its notes say; only the frames of `tests/test_real_capture.py` are published | A real device, by report |
| The same file, level `family`, and its generated profiles | Other clients, realme-buds-control among them (its `NOTICE.md`) | **Not** a source of its own: not used here |
| realme-buds-control `buds/protocol.py` | Made against a real Buds Air 8; it does not say where the numbers come from | Its own |

HeyMelody and realme Link are two apps by related makers that share this protocol's code (class `OPPOv1Wrapper`, PairFree
`docs/oneplus/PROTOCOL.md` L238), so they are two origins, not strangers. The model data of HeyMelody is one origin
however many projects list it.

**The commands.** SSS is Sony-Sound-Studio `src-tauri/src/oneplus.rs`, frames are PairFree
`data/oneplus/emulator_vectors.json`, hakimifr is `docs/PROTOCOL.md`.

| Command | HeyMelody | realme Link | Other | Payload agrees |
| :--- | :--- | :--- | :--- | :--- |
| `0406` | frames L156-181: `03`, `02`, `01`, `00`; SSS L1260 `[value]` | hakimifr L42 `[preset id]` | | Yes, all of 0 to 3 |
| `041B` | SSS L24, L251-256, L1310 `[min, max, current]` | hakimifr L45; PairFree `PROTOCOL.md` L255 | | Yes, where the earbuds report -5 to 5 (below) |
| `0404` | frames L135-146: `01 01 04`, `01 01 02`; SSS L1029-1034 | hakimifr L41 | | Yes |
| `0403` | frames L191-202: `06 01`, `06 00`; SSS L1360-1365 | hakimifr L40 | | Yes |
| `0401` | frames L114-125 | hakimifr L43 | rbc L108 (number only) | Yes |
| `0400` | hakimifr L262 (number only, `1024 find`) | | rbc L108 (number only) | No extra source. The byte is BudsLink's, PairFree's (L121 at `0ebba78`) and the private notes' |
| `0100`, `0103`, `0105`, `0106` | frames L37, L65, L107, L51; SSS L1523, L1515, L1540, L1546 | | | Yes, empty |
| `0108` | frames L128 sends `02 03 01` | | hakimifr L137, a real Buds Air 7 Pro | Empty: hakimifr only (section "Gestures") |
| `010C`, `010D`, `010F` | frames L86, L205, L184; SSS L1008, L1741, L1660 | | | Yes |
| `0122`, `0124` | SSS L1403, L22 | | | Yes, empty |
| `0112`, `0205` | (their second source) | | rbc L113, L112 (number only) | No extra source |

Switches: `04`, `06`, `1B` and `1D` from both apps (SSS L1350, frames L191, SSS L1128, L1353; hakimifr L47, L49-50);
`08`, `09`, `0B`, `11` and `1A` from realme Link (hakimifr L47-49, L226).

**The bass level.** Since 2026-12-29 every model whose maker lists a bass has it, 47 of them (`oppo/models/bass.rs`, a row per model with its
line): 24 by HeyMelody's `bassEngineSupport` and 7 by realme Link's screen with one level (`ITEM_DYNAMIC_LOW_SOUND`), read with `0124` (`status, lowest,
highest, level`), and 16 by its screen with three (`ITEM_DYNAMIC_SOUND_EFFECT`), read with `012C` (`status, 3`, then `lowest, highest, level, tone`
for the low (1), middle (2) and high (3) tones). `041B` changes one: `lowest, highest, level`, and the tone on the models with three (PairFree
`629c134` `docs/oneplus/PROTOCOL.md` L255; realme-buds-control `buds/protocol.py` L301-303). A change on the phone comes as `0508` with the same bytes
(BudsLink issue 85 shows one of a real realme Buds Air 7, right after a change of its equalizer).

- **The range is the earbuds' own.** Both apps send the range that the earbuds reported, and Sony-Sound-Studio warns that none is fixed
  (`docs/research/bass-controls.md` L36); BudsLink always sends `FB 05`, as this app did before. Now the write carries what was read on the link. A range that makes
  no sense (the lowest above 0, the highest below 0, or wider than -10 to 10, the widest that a source has seen) leaves the level shown and not changed.
- **The switch.** Where the model has dynamic bass (`1D`), the level is changed only while it is on, as BudsLink does. realme-buds-control
  switches `1D` with the three levels too (`buds/device.py` L283). The realme Buds Air 8 is listed with three levels and no source gives it the switch: there none is asked for.
- **Tried by others on a real pair**, by their own word: the OnePlus Buds 4, Buds Pro 2, Buds Pro 4 and Nord Buds 3 Pro, and the realme Buds Air 5, T310, Air 7 Pro and T500 Pro
  (`TRIED` in the same file has each place). On the other 39 the app and `dcx` say that nobody is known to have tried it.
- Shown only on the realme Buds Wireless 3 `200005`, which is not in the maker's list.

**The bass belongs to the equalizer in use** (2026-12-29). A recording of realme Link with a real realme Buds Air 5 (rorcoder999/budtune
`3c1c12f` `docs/protocol-vectors/air5-realmelink-capture1.jsonl`) has the level after every change of the equalizer: +4 with the owner's own
equalizer 4 (lines 37, 131, 737), 0 with a new own one, 5 (lines 124, 746), -1 with each of the four ready-made presets (lines 716 to 733), and +4 again
back on the first. All five writes of `041B` in it went out while the own equalizer 4 was in use (lines 853 to 862). Its curve, read with `0122`, does not
hold the level and was the same before and after; it was not read between the writes. TheMridul/LeyMelody `4f88c54` `reference/docs/OPPO-PROTOCOL.md`
section 17 says the same of the three bands of a realme Buds T310: the preset Bass Boost set them to +3, -2 and +2. That is a document that calls it a recording; the
frames are not published. So a write of `041B` while a person's own equalizer is in use changes what the earbuds keep with it, which is kept with the curve `0418` changes (section "Custom equalizer").
The app asks `010F` right before the write and refuses where the answer is not a preset of the model's table; it asks again after the write, and another answer
means "not confirmed". After a change of the preset the level is read again and never carried over. No harm is known: this is care.

**The models.** The set bytes of every noise mode, the preset ids and the switches of our rows were compared, by a script
on 2026-12-21, with `oneplus_models.json` (18 OnePlus rows) and PairFree's `devices.json` and `realme.json` (all confirmed rows
but the realme Buds Wireless 3 `200005` and the Buds T100, which PairFree lists only by its second id `061412`). They
agree, with these notes:

- **Buds T01, equalizer: disputed name.** Our row calls id 1 Balanced (PN-OPPO-114); PairFree gives 0 Balanced, 1 Bass Boost+,
  2 Bright (`realme.json`, `PROTOCOL.md` L250). Checked again on 2026-12-21: no public repository or issue shows a reading
  (PairFree issue 362: its maintainer has not tried a T01). So since then the app names no preset of this model: a reading
  shows the preset's number. The equalizer stays read only. Needed to settle it: a reading of `010F` next to
  what realme Link shows, for each of the three presets.
- **Buds Air 3S, Air 3 Neo and T100: another noise form.** realme Link writes their noise mode as `01 02 <mask>`, not `01 01`
  (PairFree `PROTOCOL.md` L248, `noise_write_type` 2). Our rows have no noise control, so nothing is sent; a row that
  gains it must not use `01 01`.
- **These lists are the makers' data**, and so are the private notes' entries: they show that our rows copy it
  correctly, not that a model does what it says.

## Sent

"Second source" is the file and line that gives the number, read 2026-12-17 (`oppo/guard/lists.rs` has the links):
`rbc` is realme-buds-control `buds/protocol.py` at `e095201`, PairFree is at `46e760b`. Until 2026-12-17 the second
source of every row was the private protocol notes (PN-OPPO-42), which also give the payloads.

| Command | Name | Second source | Payload |
| :--- | :--- | :--- | :--- |
| `0100` | Handshake | rbc L33 `CMD_CAPABILITY` | none |
| `0103` | Product id | PairFree `docs/oneplus/PROTOCOL.md` L58 | none |
| `0105` | Firmware version | rbc L34 `CMD_FIRMWARE` | none |
| `0106` | Battery | rbc L35 `CMD_BATTERY` | none |
| `0108` | Read the gesture table | rbc L36 `CMD_KEY_FUNCTIONS` | none (section "Gestures") |
| `010C` | Read noise control | rbc L37 `CMD_ANC_STATE` | `01 01` |
| `010D` | Read switches | rbc L38 `CMD_GET_FEATURE` | a count, then the switches of the model |
| `010F` | Read the equalizer | rbc L39 `CMD_GET_EQ_PRESET` | none |
| `0112` | Read the dual connection device list | PairFree `data/oneplus/commands.json` L36 `MULTI_CONNECT` (274); its layout PairFree `docs/oneplus/CATALOG_MAPPING.md` L49; rbc L113 (bit 29). BudsLink `GET_MULTI_CONNECT_INFO` (opoBudsConfig.js L81), first source with PN-OPPO-415. Off the denylist since 2026-12-17: the scrubber masks every name and address in it, and no address is kept (section "Dual connection") | none |
| `0122` | Read the custom equalizer presets | rbc L41 `CMD_GET_EQ_LIST`; PairFree `data/oneplus/commands.json` L30 `CUSTOM_EQ` (290). BudsLink `GET_ALL_EQ_INFO` (opoBudsConfig.js L44), first source with PN-OPPO-368 | none (section "Custom equalizer") |
| `0124` | Read the bass level | rbc L42 `CMD_BASS_ENGINE` | none |
| `012C` | Read the three bass levels | rbc L43 `CMD_MULTI_BASS`; PairFree `docs/oneplus/PROTOCOL.md` L255 | none |
| `0400` | Find my earbuds: start or stop | PairFree `data/oneplus/commands.json` L35 `FIND` (1024) and `docs/oneplus/PROTOCOL.md` L122 ("one boolean byte"); rbc L108 (bit 5). BudsLink `FIND_BUDS` (opoBudsConfig.js L55, `setFindBuds` opoBudsSocket.js L987-994), first source with PN-OPPO-420. Off the denylist since 2026-12-17: a start is sent only after a confirmation (rule A4), a stop needs none (section "Find my earbuds") | `01` start or `00` stop, both buds; no side byte exists |
| `0205` | Subscribe | PairFree `data/oneplus/commands.json` L46 `SET_EVENTS` (517) | `03 01 02 03` |
| `0401` | Change a gesture | PairFree `data/oneplus/commands.json` L29 `SET_KEYS` (1025) | a count, then that many entries `<bud> <button> <gesture> <function>` that set one gesture of one bud (section "Gestures") |
| `0403` | Change a switch | rbc L45 `CMD_SET_FEATURE` | the switch, then 0 or 1 |
| `0404` | Change noise control | rbc L46 `CMD_SET_ANC` | `01 01`, then the bytes of a mode in the model table |
| `0406` | Select an equalizer preset | rbc L47 `CMD_SET_EQ_PRESET` | 0 to 3 |
| `041B` | Change the bass level | rbc L49 `CMD_SET_BASS_ENGINE` (its payload is that of three levels, section "Extra sources") | the lowest and highest level the earbuds reported, the new one between them, and on models with three the tone, 1 to 3 |

Switches changed (rbc `FEATURES`, decimal ids there): in-ear detection `04` (L74), game mode `06` (L76), auto answer
`08` (L77), vocal enhancement `09` (L78), dual connection `11` (17, L80, "Dual device connect"; also PairFree
`docs/oneplus/CATALOG_MAPPING.md` L43; BudsLink `DUAL_DEVICE`; written since 2026-12-17), the hearing profile `0B` (11, L79, "Hearing enhancement"; also PairFree
`docs/oneplus/PROTOCOL.md` L201, "`0403` | `11, 1` the enhancement switch"; first source PN-OPPO-372, BudsLink has no
`0B`), wind noise reduction `1A` (26, L83), spatial audio `1B` (27, L84) and dynamic bass `1D` (29, L85). The hearing
profile is read with its own `010D 01 0B`, after the gestures (section "Hearing profile").

Gesture functions written (`FUNCTIONS`; PairFree `docs/oneplus/CATALOG_MAPPING.md`, the maker's own table, decimal
there; first source PN-OPPO-249, measured on Buds 4): none `00` (L27), play/pause `01` (L27), previous `05` (L27),
next `06` (L28), noise control cycle `08` (L28), volume up `0B` (11, L28), volume down `0C` (12, L28), game mode `11`
(17, L29). Not written: voice assistant (its byte is disputed, below), switch device (the same), the
slide's `07` and `0A`, the older previous and next `04` and `05`, and the call functions `1C` and `1D`.

Disputed bytes. A byte the sources disagree on is never written:

- **Voice assistant.** Read as `03`; the write is refused before any byte goes out, saying the sources disagree.
  Three sources give `03`: the private notes' capture on Buds 4, which also says `04` is not an alias (PN-OPPO-249);
  the maker's table (PairFree `docs/oneplus/CATALOG_MAPPING.md` L27, 46e760b); and hakimifr/realme-buds
  `docs/PROTOCOL.md` L183 (b8122f9, "family" tier). BudsLink writes `04` (below).
- **Switch device.** A reported `0D` has no name: it shows as "function 0x0d", like any byte the app does not know,
  and no menu offers it (the masks' bit 4096 is dropped). The maker's table gives 13 (L29) and hakimifr/realme-buds
  marks `0D` a guess (`docs/PROTOCOL.md` L186); BudsLink writes `0A`, the switch-track byte.

## What confirms a write

The earbuds acknowledge a write without the new value. The app then reads the setting, and reads it again a second
after an answer with another value. Only the wanted value, in an answer or a report, confirms the write. After 5 s it
is "not confirmed". A write is sent once.

| Earbuds | Evidence |
| :--- | :--- |
| Buds Air 7, 1.1.0.62 (BudsLink issues 85 and 94) | Noise control, equalizer and game mode changes are followed by a report of the new value. The next connection read the switches as they were set |
| Buds Air 7 Pro, 1.1.0.84 (PN-OPPO-24) | Reading `06`, `09`, `1A` or `1B` after changing it gave the new value, many times. Game mode can show the old one for about a second |
| Buds Wireless 5 ANC, 1.1.0.63 (BudsLink issue 85) | Changes are reported only to other devices. The next connection read the changed values of `11` and `1A` |
| Buds Air 8, 1.1.0.104 (realme-buds-control) | Answers `010D` and acknowledges writes. No capture has a read-back after a write |
| Buds 4 (PN-OPPO-44) | The private protocol notes describe a noise control report and the read-backs |
| Nord Buds 4 (PN-OPPO-34) | The owner's model test on Windows passed noise control, equalizer, 3D audio and wear detection. The test marks noise control and the equalizer from the log (an ANC event line, an `EQ: current=` line); 3D audio and wear detection are the owner's word. The frames of issue 207 (section "Owners' recordings") hold no change and no noise report |
| Nord Buds 4 Pro (PN-OPPO-34, PN-OPPO-29) | As the Nord Buds 4, on Android and Windows. Its firmware answers a switch write with `01` when it lacks the switch and `02` when it refuses the change, and a `0x010D` read leaves out a switch it does not have (`[FIRMWARE]`). No frame of this model is published |

A refusal has a status: `0E` for noise control means that no earbud is worn, `01` for a switch that the earbuds do not
have it. The app shows that reason. `session/oppo/tests/confirm.rs` covers earbuds that only acknowledge, that repeat
old messages, that answer late and that send updates nobody asked for.

## Command bitmap

The answer to the handshake (`0100`, already sent) is a zero status, then a bitmap read least significant bit first:
bit `n` is bit `n % 8` of byte `n / 8`, and a bit past the end is off (PN-OPPO-245, PN-OPPO-247). `oppo/bitmap.rs` decodes it; no
command is added. Its bits are device state: they hold for the link they were read on, and a link where the answer did
not come, or came with another status, has no bitmap. Nothing is assumed in its place for a change (the private notes'
source assumes every command until the answer comes; only the Nord rows' reads do, section "The Nord rows' session").

| Bit | Commands | Sources |
| :--- | :--- | :--- |
| 0, 8, 10, 22, 56 | `0105`; `010C`, `0404`; `010F`, `0406`; `0205`; `012F`. They pick the Nord rows' reads | PN-OPPO-410; PairFree `docs/oneplus/CAPABILITIES.md` L61 |
| 3 | `0108`, `0401` (gestures) | PN-OPPO-248; PairFree `docs/oneplus/CAPABILITIES.md` L10 |
| 29 | `0112` (the dual connection device list; `040B` is never sent) | PN-OPPO-418; rbc L113; PairFree `docs/oneplus/CAPABILITIES.md` L36 |
| 5 | `0400` (find my earbuds) | PN-OPPO-421; rbc L108 `5: [0x0400]`; PairFree `docs/oneplus/CAPABILITIES.md` L12 |
| 7 | `0403` (switch changes) | PN-OPPO-247; Sony-Sound-Studio `oneplus.rs` L424, its notes L110; rbc L109 |
| 34 | `0122`, `0418` (custom equalizer) | PN-OPPO-369; rbc L115; PairFree `docs/oneplus/PROTOCOL.md` L117 |
| 38 | `0124`, `041B` (bass level) | PN-OPPO-245; Sony-Sound-Studio `oneplus.rs` L259 |
| 54 | `012C`, `041B` (three bass levels) | rbc L117 and the bit in the captured answer of a realme Buds Air 7 Pro; PairFree `docs/oneplus/CAPABILITIES.md` |
| 43 | `EF03`, `041E` (the earbuds make the 3D effect) | PN-OPPO-245 only |
| 47 | `0422`, `012A` (3D audio by type) | PN-OPPO-245; Sony-Sound-Studio `oneplus.rs` L422 |
| 41 | `EF01` in the private notes (PN-OPPO-247); `0423` in Sony-Sound-Studio's notes (L116). Disputed | PairFree `docs/oneplus/CAPABILITIES.md` L48 (`0ebba78`, read 2026-12-21) also gives `EF01`, and `0423` at bit 49 (L56) |
| 49 | `0423`, `012B` (game sound) | PN-OPPO-245; Sony-Sound-Studio `oneplus.rs` L1195 and L1909. The same project's notes (`docs/research/oneplus-heymelody.md` L116) and a test name (`oneplus.rs` L3689) put `0423` at bit 41 instead |

Tests check the decoder against two captured answers: Buds Air 7 Pro (hakimifr/realme-buds
`tests/test_real_capture.py` L17-19, with the bits its own test names) and Buds 4 (PN-OPPO-104).

## Changed only where the link's bitmap settles it

Since 2026-12-17, three switches of some confirmed rows are changed only on a link
whose command bitmap was read (section "Command bitmap") and settles which way the earbuds take them
(`BY_LINK` in `oppo/guard/lists.rs`, `guard::write_off_on_link`). The session keeps that link's bitmap and checks it
before any byte; `dcx set` gets the reason. The snapshot carries the same answer
(`OppoReadings::link_switches`, emptied when the link ends), so since 2026-12-21 the app's page
has the usual switch where the session accepts the change, and the guard's reason elsewhere
(`dc_api::oppo::switch_refusal`). Before the bitmap is read, and where no link is at hand (`guard::write_off`), the reason is
that the earbuds have not said yet how they switch it. The app has offered dual connection the same way
since 2026-12-22, with no prompt (owner ruling 3 of 2026-11-30, `docs/superpowers/plans/2026-11-30-brand-oppo.md`). Turning it off
can end this computer's own link: the change is then not confirmed, the old value is kept as stale, nothing is sent again,
and the next link's switch read says what holds.

| Switch | Rows | Changed when the link's bitmap has | Refused, before any byte, with |
| :--- | :--- | :--- | :--- |
| Game mode `06` | `OnePlus` Nord Buds 3 Pro, Nord Buds 3, Buds Ace, Buds Clip, Nord Buds 2, Nord Buds 2r, Nord Buds 3r; OPPO Enco Air3i, Air3 Pro, Buds2, Free3; realme Buds Air 5, Air6, Air6 Pro, Air8 Pro, T01, T100, T110, T200, T200x, T300, T310, T500, T500 Pro, Wireless 3 `050812`. Each owner line names low latency (PN-OPPO-8, PN-OPPO-9, PN-OPPO-72, PN-OPPO-73, PN-OPPO-79 to PN-OPPO-81, PN-OPPO-83, PN-OPPO-84, PN-OPPO-88, PN-OPPO-92, PN-OPPO-126, PN-OPPO-128 to PN-OPPO-136, PN-OPPO-138 to PN-OPPO-141, PN-OPPO-148; the T01's works on Windows, not on Android) | bit 7 (`0403`), and neither bit 49 nor bit 41, both read (not needed on the Nord Buds 3 Pro and Buds Air 5, below) | "the earbuds have not said yet how they switch it" (no bitmap, or one too short to hold bit 7, 41 or 49); "these earbuds do not list switch changes" (bit 7 clear); "not confirmed on this model yet" (bit 41 or 49 set) |
| Dual connection `11` | `OnePlus` Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Clip, Buds Pro 4, Nord Buds 3r, Nord Buds 4, Nord Buds 4 Pro; OPPO Enco Air3 Pro, Air5, Air5 Pro, Buds3 Pro, Free2, X4; realme Buds Air6 Pro, Air8 Pro, T200, T200x, T310, T500 Pro, Wireless 3 `050812`, Air 7, Air 7 Pro, Air 8 (`DUAL_WRITES`). Each owner line names dual connection (PN-OPPO-6 to PN-OPPO-9, PN-OPPO-73, PN-OPPO-74, PN-OPPO-81, PN-OPPO-255, PN-OPPO-256, PN-OPPO-84 to PN-OPPO-86, PN-OPPO-90, PN-OPPO-91, PN-OPPO-93, PN-OPPO-129, PN-OPPO-130, PN-OPPO-135, PN-OPPO-136, PN-OPPO-139, PN-OPPO-141, PN-OPPO-148, PN-OPPO-252 to PN-OPPO-254) | bit 7 | as above for no bitmap and bit 7; "not confirmed on this model yet" on every other confirmed row with the switch |
| 3D audio `1B` | Buds 3, Nord Buds 3 Pro, Nord Buds 3, Buds Clip, Bullets Wireless Z3, Nord Buds 3r, Enco Air3i, Air3 Pro, Air5, Air5 Pro. Each owner line names 3D audio (PN-OPPO-6, PN-OPPO-8, PN-OPPO-9, PN-OPPO-73, PN-OPPO-78, PN-OPPO-81, PN-OPPO-83 to PN-OPPO-86) | bit 7 and bit 43 (`EF03`), not bit 47 (`0422`/`012A`) | as above for no bitmap and bit 7; "switch 3D audio another way" (bit 47); "leave 3D audio to the phone" (bit 43 clear) |

- **Game mode.** The private notes' source writes `06` unless the bitmap has `0x0423`, then the main switch `28`
  (PN-OPPO-18, PN-OPPO-245). Which bit means `0x0423` is disputed: bit 49 in the private notes and in
  Sony-Sound-Studio's code (`oneplus.rs` L1195, L1909), bit 41 in Sony-Sound-Studio's notes
  (`docs/research/oneplus-heymelody.md` L116) and a test name (`oneplus.rs` L3689); the private notes call bit 41
  `EF01`. So `06` goes out only where both bits are clear: `0x0423` is absent under either reading. A bitmap too short
  to hold bit 41 or 49 says nothing about them, so game mode is then refused as not read, never taken as clear
  (the source reads a bit past the end as off; this app does not). Two models are the exception since 2026-12-22
  (`GAME_SHORT_BITMAP`), because their real answers always end early and `0403 06` works on them: the Nord Buds 3 Pro
  (`00 FF 27 52 EE C7 14`: S1M0N38/opnb3p `c034d1b`, GazzasaurusRex/oneplus-buds-omarchy `b85229d`
  `docs/devices/oneplus-nord-buds-3-pro.md` L228; the switch: PairFree `0ebba78`
  `data/oneplus/reports/OnePlusNordBuds3Pro_064414_0.30.0.txt`, chirag3082/nordbuds `4eba62d`) and the realme Buds Air 5
  (`00 BF 0F 5A 00` and the switch: linux-pilot/openBuds `57e27b3` `docs/protocol.md` section 10a). Before that their game
  mode could never be changed. The Buds 4's
  captured bitmap has bit 41 set, so earbuds like it keep game mode read only. Sony-Sound-Studio's model list also
  gives `06` for the `OnePlus` rows (`src-tauri/src/oneplus_models.json`, `"game_feature": 6`). `28` is never sent.
- **3D audio.** The source sends 3D audio by type (`0422`) where the bitmap has `012A` (bit 47; Sony-Sound-Studio
  `oneplus.rs` L422 agrees) and, on a `OnePlus` or OPPO model without `EF03` (bit 43), leaves it to the phone
  (PN-OPPO-103). `0422` is not sent. The Nord Buds 3 Pro's entry carries a known issue, `spatial_silent`
  (PN-OPPO-3): the switch is taken on the wire but no 3D effect may be heard. The Nord Buds 4 and 4 Pro keep writing
  `1B` without the bitmap, as shipped: their approved app page has no read-only wording for 3D audio.
- **Dual connection.** Owner ruling 3 (2026-11-30) makes it an ordinary setting, with no prompt. `0403 11 <00|01>`
  goes out once (rbc L45, L80; PairFree `docs/oneplus/CATALOG_MAPPING.md` L43; BudsLink `DUAL_DEVICE`); the switch read
  confirms it, and where the link reads the device list (bit 29) the list is read again after the answer. The maker's
  app also sends the phone state `0413` after the switch (PN-OPPO-419); only the private notes give its bytes, so it
  is never sent, and BudsLink switches without it. Rows no owner
  line names are changed where public sources open them (the sections "Opened with two public sources" and "Opened by the maker's
  own list"). The Air6's line names it (PN-OPPO-128), but its row has no switch `11`. The app's page
  has the switch on the named rows since 2026-12-22.
- **Left as before.** Rows whose owner line does not name the switch or says it fails (table above). The rows with
  game sound or the byte-3 push keep game mode "not supported yet" (`oppo/models/not_ported.rs`).
- **Bass level.** Since 2026-12-29 by the makers' lists, not by an owner line: section "Extra sources", "The bass level".

## The shared service

Since 2026-12-22. 18 rows (20 ids) have no `0000079A` service. The maker's catalog lists them on
`00001107-d102-11e1-9b23-00025b00a5a5`, which belongs to the Bluetooth chip, so before that date they were not recognised.

- **Which.** `OnePlus` Buds (both ids), Buds Z (both ids), Buds Pro, Buds Z2, Nord Buds, Buds N, Nord Buds 2, Buds Ace,
  Nord Buds 2r, Buds V, BulletsWireless Z2 ANC, Bullets Wireless Z3; OPPO Enco Free, W31, W51, Buds2 Pro, M31, M33
  (`SHARED_SERVICE` in `oppo/models.rs`). The catalog as Sony-Sound-Studio `c089ec8` (`src-tauri/src/oneplus_models.json`)
  and chiragverma11/melodyctl `9d15fc5` (`whitelist.json`, `uuid`) copy it: one origin.
- **Real earbuds seen on it.** Enco Buds2 Pro (PairFree `0ebba78`,
  `data/oneplus/reports/OPPOEncoBuds2Pro_068010_0.18.1.txt`, issue 78: it lists `1107` and no `079A`, and its user
  reports every setting working there), Nord Buds 2 (ashishsubedi/nord-buds-2-mac-battery `c840c71`, README), Nord Buds
  2r (kmvishn/nord-buds-companion `d37930f`, `linux/README.md`) and Buds Pro (GazzasaurusRex/oneplus-buds-omarchy
  `b85229d`, `docs/protocols/OPOv1.md` L7). The other 14 rest on the catalog alone.
- **Other makers have it too**: Jabra, Fairphone, Moondrop, beyerdynamic, Teufel and Audio-Technica (PairFree `0ebba78`,
  `docs/<brand>/PROTOCOL.md`). So it is taken for this family only when `079A` is absent, no other brand claims the
  device, and the Bluetooth name is letter for letter that of a listed model. A renamed one is not recognised.
- **Nothing before the answer** (our rule). There the session asks for the product id (`0103`), once more after 5 s, and
  sends nothing else until the reply names a model of the table: no handshake, no answer to the device's own requests,
  no change, whatever model an earlier link named. No reply, or an id outside the table: nothing more is sent. The
  model is the one of the reply, not of the name. No source read here shows a real model answering `0103` before
  `0100`; a Nord Buds 2 answers the battery read without it. A model that does not is shown as not answering.

## Silence check

After 60 s without a message the app reads the switches once more (`010D`), and shows the earbuds as not responding if
nothing comes within 5 s (rule H6). Buds Air 7 Pro answered that request after 80 s and after 106 s of silence (the
logs of PN-OPPO-24). No other model was recorded idle, so earbuds are shown as not responding only if they
answered an earlier such request since they connected. Until then quiet earbuds stay connected.

## Read but not changed

| What | Why |
| :--- | :--- |
| Every setting of the Buds Wireless 3 | Nothing shows how they confirm a change, and they report switches they do not have |
| High-res audio `18`, every model | Changing it drops the connection of the Buds Air 7, and the Buds 4 refuse it from a computer |
| Dual connection `11`, OPPO Enco X2 and Free4 | Turning it on restarted a real Enco X2; nobody has shown it on a Free4 ("What stays closed, and why") |
| Game mode `06`, Buds Pro 2 | Its owner says low latency does not work yet (PN-OPPO-10) |
| Game mode `06`, Buds Pro 2R | Its owner says low latency does not work yet (PN-OPPO-75) |
| Game mode `06`, Enco Free2 | Its owner says the source app shows it off (PN-OPPO-91) |
| 3D audio `1B`, Enco X4 | Spatial types (`spatialModes`, PN-OPPO-70): it may go through `0x0422` (PN-OPPO-98) |
| 3D audio `1B`, Enco Free3 | Its owner confirmation does not name 3D audio (PN-OPPO-92) |
| 3D audio `1B`, Buds Pro 4 | The model has spatial types (`spatialModes`, PN-OPPO-51), so 3D audio may go through `0x0422`, which is not sent (PN-OPPO-98) |
| Dynamic sound `1D`, Buds Air8 Pro, Clip, T200, T500, T500 Pro | The maker's list has a bass page for them and not switch 29; no owner confirmation names it (PN-OPPO-143) |
| Vocal enhancement `09`, Buds T100 | The maker's list does not have it for the model |
| Equalizer, Buds T01 | Its owner confirmation does not name it (PN-OPPO-132), and the sources disagree about its preset names (section "Extra sources") |

`Target::Every` (the Buds Wireless 3 `200005` row of `OFF`) covers noise control too: since noise control has its own
target, a noise control change to these earbuds is refused like every other change.

## Where the app differs from BudsLink

| Finding | What the app does |
| :--- | :--- |
| A frame's length can take two bytes, and a long message comes in pieces | Reads the length as it is, and skips pieces |
| The sources disagree about `041E`, which BudsLink sends with spatial audio | Changes the switch only |
| Earbuds took up to 3.6 s to answer | Waits 5 s |
| BudsLink writes the bass range as -5 to 5 whatever the earbuds report; the makers' apps send the reported range (section "Extra sources") | Sends the reported range |
| BudsLink takes reports `0F` and `10` for spatial and high-res audio, the private protocol notes for something else (PN-OPPO-36) | Does not read them |
| `09` is vocal enhancement, not a volume enhancer | Uses that name |
| BudsLink's gesture configs (Buds 4, Air 7, Air 7 Pro, Air 8, Wireless 5 ANC) write voice assistant as `04` and switch device as `0A`, the switch-track byte. The private notes measured `03` for voice assistant on Buds 4 and say `04` is not an alias (PN-OPPO-249); the maker's table gives 3 and 13 (PairFree `docs/oneplus/CATALOG_MAPPING.md` L27, L29) | Writes neither: both are read only (section "Gestures", "Disputed bytes"); a reported `0D` shows as an unnamed byte. BudsLink's gesture code is not ported: the menus come from the private notes (section "Gestures") |
| BudsLink reads the gesture table with `02 01 02` | Reads it with no payload, as the private notes' capture and hakimifr/realme-buds do (section "Gestures") |

Unlike BudsLink, the app answers the earbuds' own requests (section "Answers" below). Buds Air 7 and Air 7 Pro do not
answer `0205`, and the Air 7 Pro does not answer `0124`.

## Answers

Since 0.1.15 the app answers the requests the earbuds send on their own, on every model, at once and with the
request's sequence number and bit 15 set on its command (`oppo/answer.rs`, `oppo/guard.rs` `encode_answer`, list
`ANSWERED`), whether or not the model is known yet. This is the only path an answer goes out on: the list of requests
(`SENT`) has none, so each request gets one answer. It answers nothing else, and never sends an answer unasked. The source is `derived-private: PN-OPPO-400`
(the table), PN-OPPO-401 (what gets no answer), PN-OPPO-402 (why: a firmware that gets no time answer stops answering
queries and resets the link) and PN-OPPO-403 (the `F4` rules).

| From the earbuds | Answer | Second source |
| :--- | :--- | :--- |
| `0500` time | `00`, then the Unix time in seconds, u32 LE (also PN-OPPO-246); no answer when the clock does not fit 4 bytes | One source (its capture, below, is not a second one) |
| `050C` app list | `00 01 00` | One source |
| `051C` app capabilities | `00 00 00` | One source |
| `051D` phone spatial mode | `01` | One source |
| `0204 F2` connected devices | `00 F2` | One source |
| `0204 F4` diagnostic JSON | `00 F4 {"cmd":"<its cmd>"}`; `00 F4 {}` for JSON with no top-level `cmd` string; `00 F4` when empty; `01 F4` when not JSON | One source |
| A command outside groups `01`-`05` and `0F` | `01` | One source |

"One source": the owner ruled on 2026-12-17 that an answer whose only source is the private facts source goes out
anyway and is marked so here and in `ANSWERED` (rule H2 relaxed for answers only: a command we start still needs a
second source). hakimifr/realme-buds (`b8122f9`, `realmebuds/protocol.py` :250-283) gives the same ids and payloads (its
`F4` answer differs: `01 F4` when empty or when there is no `cmd`), but its `NOTICE.md` names the same source as its
protocol knowledge, so it does not count as a second one. Neither does its capture of the time answer
(`tests/test_real_capture.py` L17-20, `--trace status` on 2026-11-07, a Buds Air 7 Pro): the request
`AA 0B 00 00 00 05 1B 04 00 AC 01 00 00` is the earbuds' own, but the answer `AA 0C 00 00 00 85 1B 05 00 00 BE 6D EF 6A`
was sent by that client, from the same table. It shows the bytes on the air, not that the earbuds take them. No other
client in the second-source set answers these requests, and BudsLink answers none.

The model seen to drop the connection without the time answer is the Nord Buds 3 Pro (PN-OPPO-21: it resets the link 3
to 5 s after connecting when no answer comes). hakimifr's notes, from a Buds Air 7 Pro, say it must be answered or some
firmwares drop the connection. In the log of BudsLink issue 112, Buds Air 7 Pro (1.1.0.85) got no answer on four
connections and still answered reads: one lasted six minutes, and BudsLink's own window closed the three that ended.

In a recording (`dcx record`, `oppo/scrub.rs`) every answer stays, so a replay is true. The `F2` push keeps only its code.
The `F4` text is the earbuds' own JSON and can name anything, so only a `cmd` of `*` as long as the one echoed stays, the
same in the push and in its answer. The time answer is the clock's: it replays true only on the clock of the recording.

The push `0204` with event code `06` (the dual connection device list, section "Dual connection") is not a request: it
is decoded and gets no answer (PN-OPPO-401). `F2` is answered and not decoded: no source gives its layout.

## Gestures

The gesture table is read with `0108` and one gesture of one bud is changed with `0401` (both in "Sent"; first source
PN-OPPO-248, BudsLink names them `KEY_FUNCTION` and `SET_KEY_FUNCTION`, opoBudsConfig.js L32, L58). The answer is a
zero status, a count and that many 4-byte entries `<bud> <button> <gesture> <function>`: bud `01` left, `02` right,
`04` both; button `01` the main gestures, `06` the on-call group; gesture `01` single, `02` double, `03` triple tap,
`04` hold, `05` slide, `06` long hold (PN-OPPO-248; hakimifr/realme-buds `docs/PROTOCOL.md` L177-179 gives the same
numbers).

- **The read has no payload.** The private notes' capture of Buds 4 reads it so (PN-OPPO-248), and hakimifr/realme-buds
  reads a real Buds Air 7 Pro so (`realmebuds/client.py` L479, `docs/PROTOCOL.md` L137, "reported"). The maker's app
  asks with `02 03 01` (PairFree `data/oneplus/emulator_vectors.json` L130) and BudsLink with `02 01 02`
  (opoBudsSocket.js L1105); neither has a second source, and neither is sent.
- **The write sets one gesture of one bud.** A count, then one entry per slot of that bud's gesture in the table read on
  the link, each with the new function; never the on-call group, never both buds, never the slide or the long hold
  (`guard::one_gesture`). The maker's app writes one entry: a left double tap to next is `0401 01 01 01 02 06` and a
  right one to previous `0401 01 02 01 02 05` (PairFree `data/oneplus/emulator_vectors.json` L114-124). BudsLink writes
  one entry, or every slot asked for (opoBudsSocket.js L1125-1153); hakimifr/realme-buds every slot of the bud's
  gesture (`realmebuds/client.py` L700-707); realme Link's `setKeyFunction` takes a count and entries
  (hakimifr/realme-buds `docs/PROTOCOL.md` L43). The private notes' source writes the whole table (PN-OPPO-248); one-entry
  writes are captured landing there too (call control on Buds 4, the realme Buds Air Pro).
- **Functions.** Only the eight of "Sent". The guard refuses any other byte.
- **Not sent.** `0416`, which the bitmap's bit 3 also enables and PairFree calls a "model-selected alternate" write
  (`docs/oneplus/PROTOCOL.md` L112): no source says which models use it, and the private notes call it unused
  (PN-OPPO-248). A model that takes gestures only through it ignores a `0401` without an answer, so the read-back
  shows the old function and the write is "not confirmed".

### Which models, and which functions

Each model's gestures are data (`oppo/gestures/table.rs`, 104 rows, PN-OPPO-258 to PN-OPPO-361): the options mask of its
single, double and triple tap and its hold, from the private notes' model list (PN-OPPO-250, PN-OPPO-251). A gesture
offers only the functions of its mask; the app refuses any other before a byte is sent. A function the earbuds report
that the model does not offer is still shown, as reported.

- **Hold.** A hold with options is a choice like a tap's. A hold that cycles noise control (`08`) is shown and never
  changed: which modes it cycles is another command (`0404 02 …`), not sent. A per-bud hold (the model's hold mask) is a
  choice of none, the noise cycle, voice assistant or game mode, written for one bud. A hold for both buds at once
  (`04 01 04 <fn>`; Buds Air 3S, T01, T110, T200 Lite, T200x) is not one of ours: the T200x's per-bud hold is.
- **Not ported.** The neckbands with one button (Buds Wireless 3 Neo, 5 ANC, 6 Neo, 6, 6 ANC: written as the left bud),
  the realme Buds Air Pro (`200006`: its table answers only a read with a payload of its own, and leaves out a gesture set
  to none; PN-OPPO-248), the on-call group, the slide and the long hold. The Enco M33 and the `OnePlus` `BulletsWireless` Z2
  ANC list only rows this app does not show.
- **Old track bytes.** On the OnePlus Buds and Buds Z previous and next are `04` and `05` (PN-OPPO-249); both are
  unconfirmed, so this is only how their table reads.
- **Voice assistant and switch device are read only** (section "Sent", "Disputed bytes"). Voice assistant reads as
  `03` and is never written: the sources disagree on its byte (`03` as captured, PN-OPPO-249, and in the maker's
  table; BudsLink writes `04`, a different function on Buds 4). A reported `0D` shows as an unnamed function, not as
  switch device: the maker's table gives 13, another source marks `0D` a guess, and BudsLink writes `0A`, which is
  the slide's switch track (PairFree `docs/oneplus/CATALOG_MAPPING.md` L27-29).

### What confirms a change

Only a gesture table read on the link after the write that shows the asked-for function in every entry of that gesture
(`0108`, asked once at once and again a second after each answer with another value, for 5 s). The acknowledgement
(`8401 00`) never does: the Buds 4 acknowledge a function they do not support with `00` and store none, and only a
read of `0108` shows what took (PN-OPPO-248). Nothing is written again. A table nobody asked for is dropped. The
session reads the table last in its init and on refresh, on every model with gestures (ours, not upstream's), except
where the bitmap read on this link has bit 3 clear: there it is not asked for, and the gestures say the earbuds do not
list them. A handshake answer with no bitmap byte for bit 3 is no answer about it, so the table is still
read. The write gate is stricter on purpose: there the
same answer is bit 3 clear (`NO_GESTURE_SET`), so such a link reads its gestures and changes none; a model that ignores the read shows "no reply" on its gestures and the rest is published as usual. The write takes its
buttons from that read, so with no table on the link (none read, a reply with no entry, or one that did not decode)
no gesture is written.

### Who may change them

A gesture is changed only on a confirmed model whose owner names gestures (`guard::GESTURE_WRITES`, 43 models), and
only where the bitmap read on the link sets bit 3 (`NO_GESTURE_SET`, else `CAPS_NOT_READ`). Every other model only
reads them:

| Model | Why it only reads |
|---|---|
| Unconfirmed rows | No owner confirmed the model (`NOT_CONFIRMED`) |
| realme Buds T200 Lite `065052` | Its line names no feature (PN-OPPO-137); its hold is the both-buds one |
| OPPO Enco X4 `06EC10` | Its owner says gestures do not work yet (PN-OPPO-93) |
| Other confirmed rows | Their lines do not name gestures (`GESTURES_NOT_NAMED`): OnePlus Buds Ace, Buds Pro 2, Bullets Wireless Z2 ANC and Z3, realme Buds Air 3 Neo, Air 5 Pro, T100, Wireless 3 |
| realme Buds Wireless 5 ANC `051412` | One button: not ported |

## Custom equalizer

The presets the earbuds keep are read with `0122` and no payload (in "Sent"; PN-OPPO-368; BudsLink
`getCustomEqInfo`, opoBudsSocket.js L706-708). The answer is a zero status, a count, then per preset `<selected>
<min> <max> <id> <name length> <name> <band count>` and per band `<frequency, u16 little-endian> <gain>`; min, max
and gain are signed (PN-OPPO-368; BudsLink `_parseCustomEqInfo` L656-703; rbc L254-282 `parse_eq_list`; PairFree
`docs/oneplus/PROTOCOL.md` L141-142). `oppo/custom_eq.rs` decodes it; a flag other than 0 or 1, a min above the max or
a gain outside the preset's own range is an invalid answer, and a list cut short is too short. The list is decoded
exactly: a byte after the last preset the count names makes it invalid (no source names one), so the scrubber never
leaves a byte it cannot place unmasked; it fills such a list with `ff`. Names that are not
UTF-8 keep a replacement character; BudsLink trims trailing NUL bytes, this app keeps them.

- **Which models.** The rows whose entry has `customEq` (PN-OPPO-371, 43 entries) and BudsLink's Buds Air 7 and Air 7
  Pro (`customEqSupport`, deviceConfigs/RealmeBudsAir7.js L17, RealmeBudsAir7Pro.js L17), which the private source's
  entries leave out. That is a dispute on the row, not on a byte: the list is only read, and only where the link's
  bitmap sets bit 34, so the earbuds settle it themselves (`oppo/models/sound.rs`, `CUSTOM_EQ_MODELS`: these 45 rows,
  and the 21 of realme Link below).
- **Read only where the bitmap lists it.** The private notes' source reads it only where bit 34 is set (PN-OPPO-369,
  PN-OPPO-370). Where the link has no bitmap byte for bit 34 (no answer, another status, a status alone) it is not
  read and says the capabilities were not read; where bit 34 is clear it says the earbuds do not list it. The next
  link asks again. BudsLink reads it with no bitmap; this app does not.
- **Bands and range.** As the earbuds report them, per preset: nothing is assumed. The private source's app shows 10
  bands (31 to 16000 Hz) on 10 entries (`customEqBands`: `066414 066814 067014 067414 067814 06C410 06C810 06D810
  06E810 06EC10`, PN-OPPO-377) and HeyMelody's 6 (62, 250, 1000, 4000, 8000, 16000 Hz) on the rest, and `FA 06`
  (-6 to +6) in every frame seen; the notes also name `FB 05` (-5 to +5) for a preset (PN-OPPO-368, PN-OPPO-376). Gains are shown in the earbuds' own steps with the
  preset's range, never as dB: PairFree warns a byte may not be one dB (`docs/oneplus/PROTOCOL.md` L143); rbc
  found +-6 by probing (L96-99).
- **Changed since 2027-01-01, one action only.** The owner was asked (2027-01-01): "May the app change saved EQ curves on
  OnePlus, OPPO and realme earbuds, but never delete them?" and answered "Open EQ changes". The answer reached the
  builder through the session that coordinates the work. Action `02` (change a saved curve) is sent; `01` (add), `03`
  (delete) and every other action stay never sent: `guard::encode_custom_eq` takes `02` alone, and the general encoder
  takes no `0418` at all. Renaming is not offered: the name goes back byte for byte, and a name that is not UTF-8 keeps
  the curve read only.
- **The sources.** Layout `<action> <min> <max> <id> <name length> <name> <band count>` then `<frequency, u16 LE> <gain>`
  per band: the maker's app as read by PairFree (`docs/oneplus/PROTOCOL.md` L147, 67877f47, HeyMelody 117.6.6), which
  names action 1 "add" and 2 "save and use" (`CATALOG_MAPPING.md`); the private notes (PN-OPPO-368) and BudsLink
  `setCustomEq` (opoBudsSocket.js L710-733, opoBudsConfig.js L103-108: add `01`, modify `02`, delete `03`, request
  `05`) give the same layout. `rbc` L48 names the command only.
- **Which models.** The 66 rows whose list is read, each with `eq.custom` in the maker's own data: 38 in PairFree
  `data/oneplus/devices.json` (HeyMelody's catalogue), 28 realme in `data/oneplus/realme.json` (realme Link 5.8.811),
  67877f47 (`HEYMELODY_CURVES`, `REALME_CURVES`). 21 of those 28 were added on 2027-01-01: neither the private notes nor
  BudsLink gives them a curve, realme Link's own configs do, and the earbuds still have to list bit 34 before anything is
  read. Left out: TechLife Buds T200 Lite (`067C52`), which is no row of the model table. Only with the bands of the
  model's catalogue entry (ten on the ten models of `TEN_BAND_CURVES`; 100, 170, 400, 4300, 9500, 12000 Hz on the Air 5
  Pro and Air6 Pro; else six) and a range inside -6 to +6 (`CURVE_LIMIT`); a list that reports other bands or a wider
  range is shown only.
- **Selection.** The maker's app "saves and uses" and rbc "stores and makes active"; PairFree also says selection is a
  separate operation. The app says that saving selects the curve, does not count the selected flag in the confirmation,
  and reads the preset in use (`010F`) afterwards, so what is shown is what the earbuds say.
- **Order of a change.** Read the list; refuse unless the curve is in it as it was shown (name and gains), the list
  decodes whole and no two curves have one number; keep the curve as it is on this computer; send once; read the list
  until the curve is the new one and every other curve is unchanged, or 5 s. Anything else is "not confirmed". A refusal
  is followed by a read too.
- **The old copy** (`saved-curves.json`, per device and preset number): the gains and the name. It stands while the
  earbuds hold what this app sent, or what it was; a curve with other gains or another name was changed or made elsewhere
  and becomes the new old copy before anything is sent over it. Put back is offered only onto a curve with the same number
  and name that holds what this app left there (the session checks it again for `dcx … eq-custom … --back`). The file is changed under a lock
  (`saved-curves.lock`), as the app and `dcx` both write it. Nothing is sent where it cannot be written.
- **Nobody is known to have tried it** on a real pair, and the app and `dcx` say so.
- **Earbuds with no saved curve** are sent nothing: this app does not add one.
- **Not read.** The push `0506` (a preset changed) is not decoded; the scrubber masks it.
- **Recordings.** The scrubber keeps the list's structure and masks only the preset names (`*`), so a replay reads
  the same presets; a list the decoder does not take becomes all `ff`, an error status, never a list of no preset.
  `dcx` prints a name with its control characters replaced (rule D5).

## Hearing profile

Switch `0B` turns on or off the hearing record the earbuds already hold; it runs no hearing test (PN-OPPO-372). It is
written `0403 0B <01|00>` like every switch, and read with its own `010D 01 0B` after the gestures, so a row's own
switch query stays as it was (PN-OPPO-30, PN-OPPO-375). The hearing test and the stored hearing data (`040D`, `040E`,
`0411`, `0412`, `0415`) stay never sent.

- **Which models.** The rows whose entry's `statusQuery` asks `0B` (PN-OPPO-373, 39 rows; `HEARING_PROFILE_MODELS`).
  An answer without `0B` makes it "not reported"; the row's other switches are untouched.
- **Who may change it.** A confirmed row whose owner line names the hearing profile (`guard::HEARING_WRITES`, 16 rows:
  OnePlus Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Pro 4, Nord Buds 4, Nord Buds 4 Pro; OPPO Enco Air3
  Pro, Air5, Free2, Free3, X4, X; realme Buds Air6 Pro, Air7 Pro, Air8 Pro; PN-OPPO-6 to PN-OPPO-9, PN-OPPO-74,
  PN-OPPO-255, PN-OPPO-256, PN-OPPO-84, PN-OPPO-85, PN-OPPO-91 to PN-OPPO-94, PN-OPPO-129, PN-OPPO-253, PN-OPPO-130),
  and only where the bitmap read on the link sets bit 7 (`NO_SWITCH_SET`, else `CAPS_NOT_READ`: the private notes'
  source sends no command whose bit is clear, PN-OPPO-369). Every other row only reads it: unconfirmed rows
  (`NOT_CONFIRMED`), the Buds 4 (its line names no feature, PN-OPPO-257, as for gestures), and the rows whose line does
  not name it (`HEARING_NOT_NAMED`: OnePlus Buds Pro 2, Buds Pro 2R, OPPO Enco Air5 Pro, realme Buds Air 5 Pro;
PN-OPPO-10, PN-OPPO-75, PN-OPPO-86, PN-OPPO-127, whose "feature switches" are read only for its other switches too).
- **Named but not read.** The realme Buds Air 7, T200, T500 Pro and Buds Wireless 3 owner lines name a hearing
  profile (PN-OPPO-252, PN-OPPO-135, PN-OPPO-141, PN-OPPO-148), but their entries do not ask `0B`, so nothing says how
  their earbuds report it. For the T500 Pro the private notes go further: realme's app lists no hearing profile for
  it, and its earbuds do not answer the hearing test's tones (PN-OPPO-372). This app has no other way to read it, so these rows read "not supported yet", neither
  a value nor "not on" (`oppo/models/not_ported.rs`). BudsLink's Buds Wireless 3 row `200005` has no `0B` and no
  owner line of its own, so it reads "not on".
- **What confirms a change.** Its own read after the write showing the asked value, as for every switch (section "What
  confirms a write"); the private notes' source re-reads the switches after a hearing profile write too (PN-OPPO-375).

## Dual connection

Since 2026-12-17. Switch `11` turns dual connection on or off; the earbuds also list the devices they hold for
it.

- **The device list.** Read with `0112` and no payload (in "Sent"; PN-OPPO-415; BudsLink `_getMultiConnectInfo`,
  opoBudsSocket.js L996-998), last in the init, and only where the link's bitmap sets bit 29 (PN-OPPO-418; rbc L113
  `29: [0x0112, 0x040B]`; PairFree `docs/oneplus/CAPABILITIES.md` L36), on rows with switch `11`; with no bitmap it
  says the capabilities were not read, with bit 29 clear that the earbuds do not list it, and the next link asks again.
  The answer is a zero status, a count, then per device `<address, 6 bytes reversed> <len> <state> <flags> <name
  length> <name>`, where `len` is 3 plus the name length (PN-OPPO-415; BudsLink `_parseMultiConnectInfo` L1000-1065;
  PairFree `docs/oneplus/CATALOG_MAPPING.md` L49). The push `0204` with event code `06` carries the same list after the
  code. `oppo/hosts.rs` decodes it exactly (a `len` that is not its name's, or bytes after the last device, make it
  invalid) and never keeps the address.
- **State and flags.** State `02` is connected and `00` listed but not connected (PN-OPPO-416; PairFree L49). `01` is
  disputed: BudsLink counts it as connected (`isConnected`, L1046), PairFree calls it connecting; only PairFree names
  `04` (disconnecting). Both are kept as the raw byte. Flag bit 0 is the device asking (this computer), bit 1 the
  main audio device, bit 2 playing (PN-OPPO-417; BudsLink L1043-1045; PairFree L49 names bit 0).
- **Recordings.** The scrubber keeps the list's structure and masks each address (the placeholder
  `02:00:00:00:00:01`) and each name (`*`), in the reply and the push; a list the decoder does not take becomes `ff`
  after its status or code, never a list of no device. `dcx` prints a name with its control characters replaced (rule
  D5); `dcx --json` writes `dual_connection_devices` (`docs/json.md`).
- **The switch.** Changed by `dcx` on the rows whose owner line names it (section "Changed only where the link's
  bitmap settles it"); the list is read again after the change.
- **Never sent.** `040B` (unpair a device, bit 29), `0429` and the phone state `0413` stay never sent: this app does
  not change the list.

## Find my earbuds

Since 2026-12-17. Both earbuds play a tone until it is stopped.

- **The frame.** `0400` with one byte, `01` start or `00` stop (PN-OPPO-420; PairFree `data/oneplus/commands.json`
  L35 `"FIND": 1024` and `docs/oneplus/PROTOCOL.md` L122, "one boolean byte"; BudsLink `setFindBuds`,
  opoBudsSocket.js L987-994). Every source agrees: there is no side byte, so one earbud cannot ring alone. `dcx`
  refuses `--part left` and `--part right` before anything is sent, and says why.
- **Where.** Only on the confirmed rows whose owner line names find my earbuds (`FIND_WRITES` in
  `oppo/guard/lists.rs`): `OnePlus` Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Pro 2, Buds Clip, Buds Pro
  4, Buds Pro 2R, Buds Z2, BulletsWireless Z2 ANC, Nord Buds 2, Nord Buds 2r, Nord Buds 3r, Nord Buds 4, Nord Buds 4
  Pro; OPPO Enco Air2 Pro, Air3 Pro, Air5, Air5 Pro, Buds2 Pro, Buds3 Pro, Free2, Free3, X4, X; realme Buds Air 3S,
  Air 5, Air6, Air6 Pro, Clip, T300, T310, T500 Pro, Air 7, Air 7 Pro (the Air 7's list, PN-OPPO-253), Air 8
  (PN-OPPO-6 to PN-OPPO-10, PN-OPPO-73 to PN-OPPO-77, PN-OPPO-79 to PN-OPPO-82, PN-OPPO-84 to PN-OPPO-86, PN-OPPO-89
  to PN-OPPO-94, PN-OPPO-125, PN-OPPO-126, PN-OPPO-128, PN-OPPO-129, PN-OPPO-131, PN-OPPO-138,
  PN-OPPO-139, PN-OPPO-141, PN-OPPO-252 to PN-OPPO-256). Not the realme T200, since 2026-12-22: its line names it
  (PN-OPPO-135), but real T200 earbuds acknowledge `0400` and make no sound (1215chen/realme_buds_watch_controller
  `188523b`, `docs/CALIBRATION.md` L24). Not the Enco Buds (its older line says it plays no sound,
  PN-OPPO-87; the newer line names find my earbuds, PN-OPPO-425, and it is left out on purpose), the T200 Lite ("every feature except find my earbuds", PN-OPPO-137), the T200x (not named; the private
  notes say both play no tone, PN-OPPO-420), the Buds 4 (names no feature, PN-OPPO-257), nor any other confirmed row:
  "no owner confirmation names find my earbuds". Unconfirmed rows only read.
- **The Buds Pro 2** keeps it. Besides its owner line (PN-OPPO-10), the maker's catalog lists it (`heyFindDevice`,
  chiragverma11/melodyctl `9d15fc5` `whitelist.json`), and an owner heard the tone start and stop from the maker's app
  (GazzasaurusRex/oneplus-buds-omarchy `b85229d`, `local-results/2026-11-18-pro2-pr6-6146ac2.md` L198-212). That
  project does not send `0400` itself, because the app's own bytes were not recorded on this model.
- **The link.** Sent only where the link's bitmap has bit 5 (section "Command bitmap"): with no bitmap, "the earbuds
  have not said yet whether they can ring"; with bit 5 clear, "these earbuds do not list find my earbuds". Start and stop have the
  same gates, so a stop is allowed wherever a start was.
- **Confirmation (rule A4).** Starting it is a sensitive action. `DeviceManager::set` refuses a start before it reaches
  the session, and so does the control channel, which hands writes to `set`; only `DeviceManager::find_earbuds` with
  a `Confirmation` naming the device and `FIND_EFFECT` sends it. `dcx set <device> oppo find start` names Device,
  Model, Part ("Both earbuds") and Effect and asks; without a terminal it refuses before the device manager starts.
  The start needs `dcx`'s own device manager: while Device Center runs, `dcx` does not hand the start to it and says
  "Close Device Center and try again.", sending nothing. The sound does not end with the connection: a real realme T310 went
  on ringing after it, until a `00` (krolyxon/budctl `0f2d3e5`, `docs/protocol/realme_t310.md` section 10.5). So after the start `dcx` waits for Enter, the end of input or Ctrl-C and then
  sends the stop. Stopping it from elsewhere asks nothing; it is an ordinary `dcx set`, which
  the running app hands to `DeviceManager::set` (`Call::Set`) like any other change.
- **What confirms it.** The earbuds' acknowledgement `8400` with status `00` (PN-OPPO-420, a capture): confirmed.
  Another status: refused, "the earbuds refused to play the tone". No answer in 2 s: not confirmed. It is sent once and
  never again, and there is no reading: the earbuds report no ringing state. So `dcx` says the earbuds acknowledged
  the start and that this cannot show whether they ring; it never says they play the tone.
- **In the app** (since 2026-12-21, G142). The page of a model on `FIND_WRITES` has "Find My Buds…": its dialog names the
  device, the model, both earbuds and `FIND_EFFECT`, and says that the app cannot tell whether they are worn. Stop asks
  nothing and stays on each page of the device until the earbuds acknowledge a stop. Closing the app,
  disconnecting or forgetting the device while they may ring sends one stop first and waits up to 1 s for its answer. A
  link that drops cannot send it; the next link of the same run still offers Stop.
- **After a restart or a crash of the app** nothing is known: the earbuds report no ringing state and the app keeps none
  on disk, so its page does not say that they may still ring. `dcx set <device> oppo find stop` stops them, and so does a
  new start followed by Stop.

## High-res audio and 3D audio

Since 2026-12-17. The earbuds decide whether high-res audio `18` and 3D audio `1B` may be on together; this app
never turns one off to turn the other on.

- **Read back together.** A write of `1B` (where it is written: section "Changed only where the link's bitmap settles
  it", and the rows that always write it) reads every switch of the model back with `010D` and its switch list, so
  `18` is shown as the earbuds report it after the change, whether they turned it off or kept it on. The session tests
  cover both, and a refusal (`spatial_on_shows_high_res_as_the_earbuds_report_it`,
  `spatial_and_high_res_both_on_are_shown_as_reported`, `a_refused_spatial_write_leaves_high_res_as_read`).
- **`18` stays read only.** An accepted `18` write restarts the link, and the earbuds come back about 4 s later; only
  the realme Buds T500 Pro keep the link up; a model with a codec list refuses `18 01` with status `02` unless the
  phone plays LDAC or LHDC, so a computer is refused (PN-OPPO-423). No public source says what confirms it across the
  restart, so it is not sent (section "Read but not changed").
- **Disputed: who keeps them apart.** The private notes say the maker's app writes the exclusion itself (`1B 01` then
  `18 00`, or `1B 00` then `18 01`) while realme's app never writes one with the other (PN-OPPO-422). This app follows
  realme's: one switch per write, and the read-back shows what the earbuds did.

## OnePlus Nord Buds 4 and Nord Buds 4 Pro

BudsLink has neither model. Their rows come from private protocol notes (owner-held), read 2026-12-12:
PN-OPPO-27 (`067014`, Nord Buds 4) and PN-OPPO-26 (`066814`, Nord Buds 4 Pro). No command, switch or
payload rule is added: every byte these rows send is already allowed for Buds 4 or the Realme models.

The notes tag each fact (PN-OPPO-46). `[VENDOR]` is the maker's app's data, `[FIRMWARE]` a published firmware image,
`[CAPTURE]` a frame from a Buds 4, `[GUESS]` unverified. PN-OPPO-34 says an owner confirmed each model with a model
test. Nord Buds 4 on Windows; Nord Buds 4 Pro on Android and Windows. Their lists name battery, noise control, low
latency, 3D audio, hearing profile, equalizer, dual connection, gestures, wear detection and find my earbuds, and
high-quality audio on the Pro.

| What | Value | Source and tag |
| :--- | :--- | :--- |
| Product id | `067014` and `066814`, the `0x8103` reply `00 14 70 06` and `00 14 68 06` | PN-OPPO-26, PN-OPPO-27 `[VENDOR]`; PN-OPPO-28 `[CAPTURE]` (layout) |
| Noise control SET | Off `01`, Transparency `04`, Deep `10`, Medium `20`, Light `40`, Smart `80` after `01 01` | slots 0, 2, 4, 5, 6, 7 `[VENDOR]` (PN-OPPO-26, PN-OPPO-27), one bit in `bit / 8 + 1` bytes (PN-OPPO-30; PN-OPPO-28 `[CAPTURE]`); the Pro's firmware uses the same bits (PN-OPPO-29 `[FIRMWARE]`) |
| Noise control report | Off `0x08`, Transparency `0x0100`, the levels as their SET bit | the report children slot 3 and 8 `[VENDOR]` (the same tree in PairFree :1353, :1384); PN-OPPO-28 `[CAPTURE]` on Buds 4 |
| Equalizer presets | Nord Buds 4: Balanced 0, Vocal 1, Bass 2. Pro: Balanced 0, Bass 1, Vocal 2 | PN-OPPO-26, PN-OPPO-27 `[VENDOR]`, the same in PairFree `docs/oneplus/MODELS.md` :1352, :1383 (`46e760b`, a second extraction of HeyMelody's data); slot is the `0x0406` id (PN-OPPO-29); mode 11, 14, 12 named in PN-OPPO-33 |
| Switches | `04`, `11`, `1B`, `1D`, and `18` on the Pro, in the models' switch-list order | PN-OPPO-26, PN-OPPO-27 `[VENDOR]`; the Pro's firmware sets and reads all five (PN-OPPO-29 `[FIRMWARE]`) |
| Batteries | left, right and case | no `oneButton` key in either entry (PN-OPPO-41) |

What `dcx` does with them:

- **Changes:** noise control, the equalizer preset, in-ear detection `04` and spatial audio `1B` on both, and dynamic
  bass `1D` on the Pro. Each is in its owner's confirmation or in the Pro's firmware.
- **Reads only:** high-res audio `18` (as on every model), and dynamic bass `1D` on the Nord
  Buds 4. Dual connection `11` was read only too until 2026-12-17; both rows now change it (section "Dual connection").
- **Noise reports are compared by value.** The source reads the mode as a little-endian number of one to four bytes
  (PN-OPPO-31). The width these models send is in no source, so `[08]` and `[08 00]` are both
  Off. BudsLink's rows keep comparing bytes.
- **Off and Transparency by their own bit: only where a recording shows it.** The source also reads a parent's slot as a
  report (PN-OPPO-32: `0x01` Off, `0x04` Transparency, `0x02` noise cancelling with no level). One row with report bits of
  their own reads that form too (`models::OWN_BIT_REPORTS`; section "Owners' recordings"): the Nord Buds 3 Pro, Off `01` and
  Transparency `04` (S1M0N38/opnb3p `c034d1b`, `docs/wire.md` L54, L72). The Buds Pro also report Off as `01`
  (GazzasaurusRex/oneplus-buds-omarchy `b85229d`, `tests/fixtures/opo_sessions.json`), which is the report bit of their own
  table (PN-OPPO-159). On every other row, the Nord Buds 4 and 4 Pro among them, such a report is an invalid value and a
  change read back that way ends "not confirmed" (rule H5). `02` is an invalid value there too: these models have no mode
  without a level. The one public trace of a Nord Buds 4 (issue 207, section "Owners' recordings") has no noise report, so which
  form it sends is not known; a recording with one would settle it.
- **One source per value.** Every per-model value (which bit, which preset id) comes from HeyMelody's data, read
  through the private protocol notes and PairFree. The commands are dual-sourced; the per-model values are confirmed only by the owners'
  model tests and, for the Pro, its firmware notes. The writes stay on so an owner can check them.
- **Spatial audio:** the source sends `0x0422` instead of `1B` when the `0x0100` bitmap has `0x012A`
  (PN-OPPO-40). Since 2026-12-17 `1B` is read only wherever the source picks it by the bitmap and no link's bitmap
  settles it (PN-OPPO-103; section "Changed only where the link's bitmap settles it"). The Nord Buds 4 and 4 Pro are such models, but they still write `1B`: turning it off
  there drops their approved app page (it has no read-only wording for 3D audio), so they keep writing it as shipped. The Buds
  4's captured bitmap has no `0x012A` (PN-OPPO-104), and realme rows with `spatialToggle` use `1B` whatever the bitmap
  says (PN-OPPO-105). The bitmap also picks the reads of these two rows (section "The Nord rows' session"), not this
  switch. A model without the `1B` switch leaves it out of the
  `0x810D` reply, and a write of it is refused with status `01`.

Left out on both models, as follow-ups:

- Game mode. The source writes `28` instead of `06` when the bitmap has `0x0423`. Both models list `27 28` and game
  sound (PN-OPPO-39). Which switch push `05` reports there is
  not in the source.
- The bass level (`0x0124`, `0x041B`) was left out here until 2026-12-29 (section "Extra sources").
- Game sound `27`, Swift Pair `37`, log collection `1E`, the ANC hold cycle, the level Smart chose, codecs. Our family
  code has none of them.

Since 2026-12-17 gestures, the hearing profile, the custom equalizer list (read only), the dual connection device list
and find my earbuds are as on the other rows (their sections).

## Owners' recordings (OnePlus)

Read on 2026-12-21: public repositories whose authors own the earbuds. Facts and frames only. Tests:
`crates/dc-protocol/src/oppo/owner_frames_tests.rs`.

| Fact | Where it was recorded | What the app does |
| :--- | :--- | :--- |
| `8105` is `00 <count>`, then `<component>,<kind>,<version>` records; the phone shows kind 2 of left, right and case joined with dots | Buds 4 `138.138.105`: shashank99928/BudsDesk `995d0bc`, `captures/oneplus-buds-4-2026-10-17/frames.hex`. Buds 3 `127.127.101`: Omraj09/MacMelody `d6d076a`. Nord Buds 3 Pro `155.155.101`: chirag3082/nordbuds `4eba62d`. Buds Pro `541.541.510`, compared with the phone: GazzasaurusRex/oneplus-buds-omarchy `b85229d` | Shows the same text. It showed the first field, `1`, before. A dotted version (realme) still wins |
| Nord Buds 3 Pro report Off as `01` and Transparency as `04`; with no earbud in an ear they read `01` | S1M0N38/opnb3p `c034d1b`, `docs/wire.md` L54, L72 (firmware 155.155); toreluntang/oneplus-nord-buds-3-pro-protocol `3284e79`, `PROTOCOL.md` L71 to L73 | Reads both forms |
| Buds Pro report Off as `01` | GazzasaurusRex, `tests/fixtures/opo_sessions.json` | Reads it: the bit of their own table |
| Buds 4 and Buds Pro 2 report Off as `08 00` and Transparency as `00 01` | GazzasaurusRex, the same file | As before |
| The Buds Pro's `8100` reply counts one payload byte too few; the frame's own length is right | GazzasaurusRex, `docs/protocols/OPOv1.md` L44 | Takes the frame's length, for `8100` alone |
| With Auto on, `010C 01 01` on the Nord Buds 3 Pro answers the level Auto chose; only the push `0204 03` says `80` | S1M0N38, `docs/wire.md` L67 | A read level shows as noise cancelling with no level until a push names the mode; a change to a level is confirmed by the push. The Nord Buds 3 Pro only |
| Nord Buds 3 Pro presets `03`, `04`, `05` were set and read back | GazzasaurusRex, `docs/devices/oneplus-nord-buds-3-pro.md` L118 to L132; S1M0N38, `docs/wire.md` L74 to L81 (ids 0 to 6) | Changes them, since 2026-12-21, by an id list for this model alone (`guard::PRESETS_BY_MODEL`); every other model still takes 0 to 3. Both call `03` Balanced and `05` Bass. `04` is Serenade in one and Clear Vocals in the other, so the app shows its number |
| A Nord Buds 3 Pro link can be up and deliver nothing | S1M0N38, `docs/wire.md` L83 to L90: the author's client asks `0100` and calls the link silent after 3 s; a healthy link answers | The 8 s rule of the Nord Buds 4 ends such a link and opens it again. Any byte within the 8 s keeps it. Known by the name or an earlier link |
| The first query to a Nord Buds 3 Pro sometimes gets no answer | toreluntang, `README.md` L29 (over Bluetooth LE) | Sends the first read, `0100`, once more after 3 s; no write is ever repeated |

**Nord Buds 4 (`067014`).** One raw trace is public: issue 207 of this repository, by an owner, with this app's 0.1.13 on macOS
(read 2026-12-23; this section said until then that none was). It is short, and the reporter removed one incoming frame from it. What it
shows, by command: the earbuds push their battery (`0204 01`: left and right 70, case 0) and ask for the time (`0500`) before
anything is answered; they answer the subscription (`8205`: `00 03`, then six zero bytes) and the version (`8105`: `00 03`, then
`1,2,116,2,2,116,3,2,101`). The handshake `0100` has no answer that is shown, and the product id `0103` was asked twice, with no
answer. 0.1.13 did not answer the time request and sent no other read, so the trace does not say what the earbuds do with either. A second report
(0.1.14, commit 55593ec7; no frames public) had the product id and the version answered and then no read. One client whose author tests on a Nord Buds 4, on Windows
(akashlr92/NordBudsWidget `a40d341`), uses the channel `0000079A`, the reads `0100`, `0105`, `0106`, `010C 01 01`, `010F`,
`010D`, `0112`, `0122`, `0124` and the writes `0400`, `0403`, `0404 01 01`, `0406` with presets 0 Balanced, 1 Serenade, 2
Bass, as our row does. It reads both noise forms. Its notes describe earbuds that connect and send nothing until the link
is reopened, which the 8 s rule covers. Whether the earbuds need the answers of section "Answers" is not shown there.
PairFree issue 408 is a second open report: a realme Buds T500 Pro closes the link 2 to 3 s after it opens, each time after
the same 168 bytes sent and 371 received; no frame is public, so the message it stops at is not known. BudsLink issues 50,
134, 144 and 175 and PairFree issues 413, 417, 427 and 442 (read 2026-12-21) hold no frame.

That client asks `0100` and `0105`, then the battery, noise control, equalizer and switches as single requests about 30 ms apart; it
never asks `0103` and never sends `012F`, and it opens the link again when nothing answers. So these earbuds can be read by single requests
without a product id. Section "Earbuds that never name their model" says what this app does with that.

A third report (a user's screenshot of 0.1.22 on macOS, 2026-12-24; no frame) shows a Nord Buds 4 that does not name its model and is known
by its name. It answers the reads of the battery (80%), the equalizer (Balanced), spatial audio (off), dynamic bass (on), in-ear detection
(on), dual connection (on), the hearing profile (off), the custom presets (none) and the connected devices. The last two are asked for only
where the bitmap lists them, so it answered `0100` too. One card above "Sound", most likely noise control, has "a value Device Center could not read" in it. No change has been seen
on a real Nord Buds 4 yet.

**How a Nord Buds 4 reports its noise mode is not settled.** Our row takes Off as `08`, Transparency as `00 01`, Auto `80`, High `10`, Mid
`20`, Low `40`, with zero bytes after them (PN-OPPO-27). Anything else is an error with the value: the model's own set bits `01` (Off), `04`
(Transparency) and `02`, a second Transparency `00 02`, several bits at once, more than four bytes; and so is an answer with another action
byte than `01`, a status that is not 0, or one that is too short. Read 2026-12-24, all without a captured noise report of this model:

| Source | What it takes | Proof |
| :--- | :--- | :--- |
| akashlr92/NordBudsWidget `a40d341` (its author has a Nord Buds 4) | `01` or `08` as Off, `04` or `00 01` as Transparency, `02`, `10`, `20`, `40`, `80` as noise cancelling; keeps the old mode in silence on anything else | None: nothing says which form these earbuds sent |
| drhack999/nord-buds-4-pro-control `270ac5f`, nirajkhetre/earmark `c51f291` | Both forms too, and `00 02` as Transparency | Another model, the Nord Buds 4 Pro |
| S1M0N38/opnb3p `c034d1b` | `01`, `04` | Recorded, on another model, the Nord Buds 3 Pro: `01` also while no earbud is in an ear |

So `01` is the likely answer and a guess, and the row stays as it is. What the earbuds sent is kept as bytes instead (`OppoReadings::noise_unread`): it is
in the text of "Check my device" and a line of `dcx status`. The first such text of each mode settles it.

**`0103`.** No client of a real Nord Buds 4 was found that gets a product id. The one above has the command in its list and never sends it. The
Nord Buds 4 Pro client of nirajkhetre asks as we do: `0100` first, then `0103` with no payload. With no other form or order in any source, what this app
sends stays as it is.

Needed: the text of "Check my device" from a Nord Buds 4 with each noise mode set on the earbuds or the phone (Off, Transparency, each
level), an earbud in the ear, and Off once more with none in an ear; and a recording from the open of the link, with a change of each noise
mode. It would also show whether these earbuds answer `0103` once their time request is answered, and `012F` at all.

## Earbuds that never name their model

Since 2026-12-23, after issue 207 (section above). Until then one missing answer, `8103`, hid every setting for as long as the link lasted: what is
read depends on the model, and no model was known. No command, payload or guard entry is added. Our rules, not a source's:

| What | Rule |
| :--- | :--- |
| Asking again | `0103` goes out twice in the init, then 15 s and 45 s later on the idle link, then only on a refresh. Never once the model is known |
| A late answer | `8103` counts whenever it comes on the link it was asked on, with the number of one of those questions: it says what the earbuds are, which a wait does not change. Everything is then read as that model's. Not on the shared service, where nothing may go out before an answer in time |
| By name | On the family's own service, a Bluetooth name that is letter for letter the full name of exactly one row (`models::model_by_full_name`) lets the readings be *read* as that row's. The model is not named in the snapshot, and the app and `dcx` say so. A name two rows share, a speaker's, a renamed device or a part of a name finds nothing |
| Changes by name | Since 2026-12-24. Only on a confirmed row, and only a setting whose read these earbuds answered on this very link with a value of that row: the name and the answer then agree. `guard::write_off_on_link`, the allowlists at encode and the read-back are those of a model that named itself, so no byte goes out that its own session would not send. A gesture whose reported action the row does not offer stays off, and so does find my earbuds, which has no read. A row no owner has confirmed is only read, as before |
| Another model after all | A product id that names another row than the name did drops what was read and reads again. A change that still waits is refused and not sent; one that is on its way ends as not confirmed |
| Silent link | A link with no byte at all is ended and opened again: after 8 s on the rows known for it (by an earlier link or the name), and on earbuds nothing names a model of, renamed ones among them, when no question of the init was answered (about 21 s). The next link shows "Not responding" until a byte comes |

**The other rows, looked at for the same trap.** Three missing answers could hide a page:

- `8103`: every row, in either session. The rules above are the session's, so they hold for all of them. Only the Nord Buds 4 has a
  report of it. Left as it was on the 18 rows of the shared service: there the product id is what shows that the device is of this
  family at all.
- `812F`: only the two Nord rows ever send the batch. Every other row reads one request at a time and loses one reading per missing answer.
- `8100`: hides no page on any row. Without it the custom equalizer list and the dual connection devices are not read, and the changes
  that wait for the bitmap stay off, each with its reason.

A name helps only where the device's own name is the table's, letter for letter. The table writes "Realme" with a capital; no source
here says how each of those devices writes its own name, and a name in another case is not taken for the row.

## Added OnePlus rows (derived-private)

Five confirmed OnePlus models, from facts cited by key (`derived-private: PN-OPPO-<n>`; the keys are listed in the
owner's private notes, outside the repo). Read 2026-12-17. Rows in `crates/dc-protocol/src/oppo/models/added.rs`
(`ADDED_MODELS`), tests beside them. No command, switch or payload rule is added: every byte these rows send already
passes the guard. One guard change: an `OFF` row can now name the equalizer alone (`Target::Equalizer`).

**Opened on 2026-12-24**, each written to a real pair by an owner (sources beside the lists in `oppo/guard`, and in
[unblock.md](research/unblock.md)): dynamic bass (`1D`) of the Nord Buds 3 Pro and Buds Pro 3, the equalizer of the Buds Pro 2 and Nord Buds 3, gestures
and find of the OnePlus Buds 4 (`065414`). Not tried by us.

This table predates the writes that depend on the link (Tasks 5 to 8). Where it disagrees, the sections "Changed only where the link's bitmap settles it", "Gestures", "Hearing profile", "Dual connection", "Find my earbuds" and "Opened with two public sources" win.

| Model | Id | Facts used | Changes | Reads only |
| :--- | :--- | :--- | :--- | :--- |
| Buds Pro 2 | `062014` | PN-OPPO-5, owner line PN-OPPO-10 | noise control, equalizer (since 2026-12-24) | `04`, `06`, `11`, `18`, `1D` |
| Buds 3 | `063C14` | PN-OPPO-1, owner line PN-OPPO-6 | noise control, equalizer, `04` | `11`, `18`, `1B`, `1D` |
| Buds Pro 3 | `064014` | PN-OPPO-2, owner line PN-OPPO-7 | noise control, equalizer, `04`, `1D` (since 2026-12-24) | `11`, `18` |
| Nord Buds 3 Pro | `064414` | PN-OPPO-3, owner line PN-OPPO-8 | noise control, `04`, equalizer (since 2026-12-21), `1D` (since 2026-12-24) | `06`, `11`, `18`, `1B` |
| Nord Buds 3 | `065014` | PN-OPPO-4, owner line PN-OPPO-9 | noise control, equalizer with presets 3, 4, 5 (since 2026-12-24) | `06`, `11`, `1B`, `1D` |

- **Tiers.** A write is on only where the owner line names the feature and the command already has a second source in
  this audit. Everything else the row has is read. All five stay Untested.
- **Noise control.** Four rows have the Nord Buds 4 tree: Off `01`, Transparency `04`, levels `10` to `80`; reports
  Off `0x08`, Transparency `0x0100`, compared by value (PN-OPPO-1 to PN-OPPO-3, PN-OPPO-5, PN-OPPO-12, PN-OPPO-15).
  The Nord Buds 3 has a flat tree: noise cancelling `01`, Off `02`, Transparency `04`, no levels; with no report
  children its report is the mode's own bit (PN-OPPO-4, PN-OPPO-13). On that tree the Buds 4 Off bit turns noise
  cancelling on (PN-OPPO-14), so the row has its own table. The flat report rests on the maker's data only; no capture.
- **Equalizer.** Only Balanced, Clear Vocals (`Vocal`) and Bass map to our presets (PN-OPPO-17). Bold (mode 13), the
  firmware-gated Buds 3 slot 3 and the Buds Pro 3 and Buds Pro 2 slot 7 read as an unknown preset. The Nord Buds 3 and
  3 Pro number their presets 3 to 5. `0406` with an id above 3 stays refused by the guard (and a guard test pins it),
  so the Nord Buds 3's equalizer is read only. The Nord Buds 3 Pro has its own id list since 2026-12-21 (section
  "Owners' recordings").
- **Game mode `06`** is in the rows without game sound (Buds Pro 2, Nord Buds 3, Nord Buds 3 Pro), read only. That
  it is `06` and not `28` on those rows is an inference from the missing game-sound flag; the bitmap that decides is
  not read (PN-OPPO-18), so no second source backs a write. It is left out of the Buds 3 and Buds Pro 3, which have
  game sound. Since 2026-12-17 a link's bitmap can settle it on some of these rows: see "Changed only where the link's bitmap settles it".
- **3D audio** on the Buds Pro 3 (and the Buds Pro 2) goes through `0x0422` (PN-OPPO-19, PN-OPPO-20); neither lists
  `1B`. The app does not send `0x0422`, so 3D audio is left out on both.
- **Batteries:** left, right and case on all five.
- **Left out on all five:** hearing profile `0B`, personalised noise cancelling `0C`, zen mode `0F`, sound record `13`,
  smart volume `1C`, gestures, the hold's noise cycle, the level Smart chose, custom EQ, the bass level, codecs. The
  dual connection device list and find my earbuds came on 2026-12-17 (sections "Dual connection" and "Find my
  earbuds"), and so did the hearing profile, gestures and the custom equalizer list, read only (their sections).

## More OnePlus rows (derived-private)

The ten other confirmed OnePlus models that no table had, by the same method and mapping as the section above. Facts
cited by key (PN-OPPO-49 to PN-OPPO-58 for the model data, PN-OPPO-72 to PN-OPPO-81 for the owner lines; the keys
are listed in the owner's private notes, outside the repo). Read 2026-12-17. Rows in
`crates/dc-protocol/src/oppo/models/oneplus.rs` (`ONEPLUS_MODELS`), tests beside them. No command, switch or payload
rule is added. One guard change: an `OFF` row can now name noise control alone (`Target::NoiseControl`), for the
Buds Pro 2R.

This table predates the writes that depend on the link (Tasks 5 to 8). Where it disagrees, the sections "Changed only where the link's bitmap settles it", "Gestures", "Hearing profile", "Dual connection", "Find my earbuds" and "Opened with two public sources" win.

| Model | Id | Facts used | Changes | Reads only |
| :--- | :--- | :--- | :--- | :--- |
| Buds Ace | `062814` | PN-OPPO-49, owner line PN-OPPO-72 | noise control | equalizer, `06`, `1D` |
| Buds Clip | `06E410` | PN-OPPO-50, owner line PN-OPPO-73 | equalizer, `04` | `06`, `11`, `18`, `1B` |
| Buds Pro 4 | `067814` | PN-OPPO-51, owner line PN-OPPO-74 | noise control, equalizer, `04` | `11`, `18`, `1B`, `1D` |
| Buds Pro 2R | `063414` | PN-OPPO-52, owner line PN-OPPO-75 | equalizer | noise control, `04`, `06`, `11`, `18`, `1D` |
| Buds Z2 | `061014` | PN-OPPO-53, owner line PN-OPPO-76 | noise control, `04` | (none) |
| BulletsWireless Z2 ANC | `050C14` | PN-OPPO-54, owner line PN-OPPO-77 | noise control, equalizer | `1D` |
| Bullets Wireless Z3 | `051014` | PN-OPPO-55, owner line PN-OPPO-78 | equalizer | `1B`, `1D` |
| Nord Buds 2 | `062414` | PN-OPPO-56, owner line PN-OPPO-79 | equalizer | noise control (since 2026-12-25), `06`, `1D` |
| Nord Buds 2r | `062C14` | PN-OPPO-57, owner line PN-OPPO-80 | equalizer | `06` |
| Nord Buds 3r | `065854` | PN-OPPO-58, owner line PN-OPPO-81 | equalizer | `06`, `11`, `1B` |

- **Noise control.** The Buds Pro 4 and Buds Pro 2R have the Nord Buds 4 tree. The Buds Ace and BulletsWireless Z2 ANC
  have the Nord Buds 3's flat tree. The Nord Buds 2 has it in the maker's data (`01` noise cancelling, `02` Off), and an owner's program has
  these two the other way round (himanshuxgit/NordBudsMacControl 6e40221, `Main.swift` L15-L21): it is only shown, and neither is named. Opens: `010C`
  after choosing each mode on the earbuds by hand. The Buds Z2 has a flat tree of levels: Off `01`, Transparency
  `02`, Light (our low) `04`, Deep (our high) `08`, each reported as its own bit (PN-OPPO-53, PN-OPPO-97,
  PN-OPPO-13; the tree shape is the maker's data, with no capture). The Buds Clip, Bullets Wireless Z3, Nord Buds 2r
  and 3r have no noise control. The Buds Pro 4's
  Adaptive mode is left out: its report children are modes 11 to 13, which no mode of ours names (PN-OPPO-97).
- **Equalizer.** Balanced, Clear Vocals (`Vocal`) and Bass map as before; Bold (13), mode 30, mode 34 and the Buds
  Clip's firmware-gated slot 1 read as an unknown preset (PN-OPPO-95). Every id written is 0 to 3. The Buds Z2 has
  `eqKind` null, so the source shows no built-in presets (PN-OPPO-96); its row lists none.
- **Game mode `06`** is in the rows without game sound, read only on all of them (PN-OPPO-18). It is left out of the
  Buds Pro 4 (game sound). The Buds Z2's owner names low latency, but its entry has no `06`, so the row has none. Since 2026-12-17 a link's bitmap can settle it on some of these rows: see "Changed only where the link's bitmap settles it".
- **3D audio `1B`** is read only on all of these rows. The Buds Clip, Bullets Wireless Z3 and Nord Buds 3r have no
  `spatialModes`, but the source still picks `0x0422` or `1B` by the link's bitmap (PN-OPPO-103). The
  Buds Pro 4 has `spatialModes`, so it takes `0x0422` (PN-OPPO-98). Since 2026-12-17 a link's bitmap can settle it on some of these rows: see "Changed only where the link's bitmap settles it".
- **Wear detection.** The Nord Buds 2's owner line names it, but its entry has no `04` (PN-OPPO-56), so the row has
  none.
- **Batteries:** left, right and case on eight. The two Bullets models are neckbands, and the source marks a
  neckband's one battery by `oneButton` alone, which neither entry has (PN-OPPO-100), so no source gives their shape.
  Their parts come from the battery reply (`OppoModel::parts_from_reply`; reply layout PN-OPPO-241): one battery
  until a reply or push names two or more parts, then exactly the parts named (left, right, case order), growing,
  never shrinking; a part a later reply leaves out reads "not reported". Before any reply the battery is one reading
  with no value ("not read yet", "no reply"), never a level and never 0%. Every other row keeps its row's parts: a
  closed case leaves the case and the bud in it out of the reply (PN-OPPO-242), so a reply with fewer parts never
  reshapes a two-buds-and-case row.
- **Left out on all ten:** as on the five above, and the ids `16`, `1E`, `27`, `28`, `32`, `37`, `3A`, `3B`.

## OPPO rows (derived-private)

The 13 confirmed OPPO models, brand `OPPO` (`Brand::Oppo`, new; `docs/interface-requests.md`), by the same method and
mapping. Facts cited by key (PN-OPPO-59 to PN-OPPO-71 for the model data, PN-OPPO-82 to PN-OPPO-94 for the owner
lines, PN-OPPO-48 and PN-OPPO-95 to PN-OPPO-102; keys in the owner's private notes, outside the repo). Read
2026-12-17. Rows in `crates/dc-protocol/src/oppo/models/enco.rs` (`ENCO_MODELS`), tests beside them; one session test
(`session/oppo/tests/enco.rs`, Enco Free2). No command, switch or payload rule is added.

This table predates the writes that depend on the link (Tasks 5 to 8). Where it disagrees, the sections "Changed only where the link's bitmap settles it", "Gestures", "Hearing profile", "Dual connection", "Find my earbuds" and "Opened with two public sources" win.

| Model | Id | Facts used | Changes | Reads only |
| :--- | :--- | :--- | :--- | :--- |
| Enco Air2 Pro | `063810` | PN-OPPO-59, owner line PN-OPPO-82 | noise control, `04` | equalizer, `06` |
| Enco Air3i | `067010` | PN-OPPO-60, owner line PN-OPPO-83 | none | equalizer, `06`, `1B` |
| Enco Air3 Pro | `065C10` | PN-OPPO-61, owner line PN-OPPO-84 | noise control, `04` | `06`, `11`, `18`, `1B` |
| Enco Air5 | `06D810` | PN-OPPO-62, owner line PN-OPPO-85, report bytes PN-OPPO-426 | noise control, `04` | `11`, `1B` |
| Enco Air5 Pro | `06C410` | PN-OPPO-63, owner line PN-OPPO-86 | noise control | `04`, `11`, `18`, `1B`, `1D` |
| Enco Buds | `062410` | PN-OPPO-64, owner line PN-OPPO-87, newer owner line PN-OPPO-425 | gestures (see "Enco Buds and Enco Air5, newer owner reports") | (none) |
| Enco Buds2 | `064810` | PN-OPPO-65, owner line PN-OPPO-88 | (none) | equalizer, `06` |
| Enco Buds2 Pro | `068010` | PN-OPPO-66, owner line PN-OPPO-89 | equalizer | `06` |
| Enco Buds3 Pro | `06A850` | PN-OPPO-67, owner line PN-OPPO-90 | (none) | equalizer, `11` |
| Enco Free2 | `062010` | PN-OPPO-68, owner line PN-OPPO-91 | noise control, `04` | equalizer, `06`, `11` |
| Enco Free3 | `066010` | PN-OPPO-69, owner line PN-OPPO-92 | noise control, `04` | `06`, `11`, `18`, `1B` |
| Enco X4 | `06EC10` | PN-OPPO-70, owner line PN-OPPO-93 | noise control, `04` | `11`, `18`, `1B`, `1D` |
| Enco X | `061410` | PN-OPPO-71, owner line PN-OPPO-94 | noise control, `04` | `18` |

- **Noise control.** The Air3 Pro, Air5, Air5 Pro, Free3 and X4 have the Nord Buds 4 tree; the X4's Adaptive is left
  out as on the Buds Pro 4. The Air5 reports each mode with the byte it was set with, not the Buds 4's report bytes
  (PN-OPPO-426; see the last section). The Air2 Pro and Free2 have the Nord Buds 3's flat tree plus transparency with voice
  (mode 6, slot 3), which has no mode of ours and is left out (PN-OPPO-97): a report of that bit reads as an invalid
  value; the source app does not offer it either. The Enco X has the Buds Z2's flat tree of levels. The others have
  no noise control. The tree shapes are the maker's data; that a flat tree reports its mode's own bit rests on that
  data alone (PN-OPPO-13), with no capture on any of these models.
- **Equalizer.** Most OPPO presets have names no preset of ours has (PN-OPPO-95). The Buds2 Pro maps Balanced 0 and
  Bass 2. The Air2 Pro, Air3i, Buds2 and Free2 map only Clear Vocals (mode 3, id 2) and the Buds3 Pro only Clear
  Vocals (mode 32, id 1); their equalizer is read only, so a change cannot leave the earbuds on a preset the app
  cannot select back. The Air3 Pro, Air5, Air5 Pro, Free3, X4 and X map none: their rows list no preset, so the
  equalizer is not read. It is never shown as not on the model, since each has one: it reads as not supported, "this
  model's equalizer presets are not supported yet", and `dcx set` refuses a preset with the same words. Presets of ours
  for the other names are a later task.
- **Game mode `06`** is in the rows without game sound, read only on all of them (PN-OPPO-18); left out of the Air5,
  Air5 Pro, Buds3 Pro and X4 (game sound). It is also left out of the Enco Buds: on that product id the game-mode push
  has the state in byte 3 (PN-OPPO-102), and the push decoder reads byte 1, so a push would show a wrong value. Since 2026-12-17 a link's bitmap can settle it on some of these rows: see "Changed only where the link's bitmap settles it".
- **3D audio `1B`** is read only on every row that has it: on the Air3i, Air3 Pro, Air5 and Air5 Pro the source picks
  `0x0422` or `1B` by the link's bitmap (PN-OPPO-103); the X4 has `spatialModes` and the Free3's owner
  does not name it. The Buds3 Pro's entry hides `1B` on
  purpose: it reports `1B` but no 3D audio is heard (PN-OPPO-99), so the row has none. Since 2026-12-17 a link's bitmap can settle it on some of these rows: see "Changed only where the link's bitmap settles it".
- **High-quality audio.** The Air3 Pro and Free3 pick a codec on that row instead of switch `18` (PN-OPPO-101); `18`
  is read only on every model anyway.
- **Batteries:** left, right and case on all 13. The Air3i's owner says the case level shows 0 (PN-OPPO-83); a level
  of 0 is shown as not reported, not 0%.
- **The `0500` answer** is not known to be needed by any of these 13 (only the Nord Buds 3 Pro is reported to drop); it is sent to every model that asks.
- **Left out on all 13:** as on the OnePlus rows.

## realme rows (derived-private)

The confirmed realme models whose ids were not in the table, brand `Realme`, by the same method and mapping. Facts
cited by key (PN-OPPO-106 to PN-OPPO-123 and PN-OPPO-147 for the model data, PN-OPPO-124 to PN-OPPO-141 and
PN-OPPO-148 for the owner lines, PN-OPPO-142 to PN-OPPO-146 and PN-OPPO-149; keys in the owner's private notes, outside the repo). Read 2026-12-17. Rows in
`crates/dc-protocol/src/oppo/models/realme.rs` (`REALME_MODELS`), tests beside them; one session test
(`session/oppo/tests/realme.rs`, Buds T300). No command, switch or payload rule is added.

This table predates the writes that depend on the link (Tasks 5 to 8). Where it disagrees, the sections "Changed only where the link's bitmap settles it", "Gestures", "Hearing profile", "Dual connection", "Find my earbuds" and "Opened with two public sources" win.

| Model | Id | Facts used | Changes | Reads only |
| :--- | :--- | :--- | :--- | :--- |
| Buds Air 3 Neo | `061812` | PN-OPPO-106, owner line PN-OPPO-124 | (none) | (none); battery only |
| Buds Air 3S | `061012` | PN-OPPO-107, owner line PN-OPPO-125 | equalizer | `06` |
| Buds Air 5 | `062012` | PN-OPPO-108, owner line PN-OPPO-126 | noise control, equalizer, `04` | `06`, `09`, `1A` |
| Buds Air 5 Pro | `061C12` | PN-OPPO-109, owner line PN-OPPO-127 | noise control | equalizer, `04`, `06`, `09`, `11`, `18`, `1A`, `1B` |
| Buds Air6 | `063412` | PN-OPPO-110, owner line PN-OPPO-128 | noise control, equalizer, `04`, `1A` | `06`, `09`, `18` |
| Buds Air6 Pro | `063012` | PN-OPPO-111, owner line PN-OPPO-129 | noise control, equalizer, `04`, `1A`, `1B` | `06`, `09`, `11`, `18` |
| Buds Air8 Pro | `066C12` | PN-OPPO-112, owner line PN-OPPO-130 | noise control, `04`, `1B` | equalizer, `06`, `09`, `11`, `18`, `1A`, `1D` |
| Buds Clip | `065C12` | PN-OPPO-113, owner line PN-OPPO-131 | equalizer, `1B` | `06`, `11`, `1D` |
| Buds T01 | `064412` | PN-OPPO-114, owner line PN-OPPO-132 | (none) | equalizer, `06` |
| Buds T100 | `060020`, `061412` | PN-OPPO-115, owner line PN-OPPO-133 | (none) | `06`, `09` |
| Buds T110 | `062812` | PN-OPPO-116, owner line PN-OPPO-134 | (none) | `06` |
| Buds T200 | `065452` | PN-OPPO-117, owner line PN-OPPO-135 | noise control, equalizer, `1B` | `06`, `11`, `18`, `1D` |
| Buds T200x | `065852` | PN-OPPO-118, owner line PN-OPPO-136 | noise control, equalizer | `06`, `11` |
| Buds T200 Lite | `065052` | PN-OPPO-119, owner line PN-OPPO-137 | (none) | equalizer, `06`, `11` |
| Buds T300 | `062412` | PN-OPPO-120, owner line PN-OPPO-138 | noise control, equalizer, `1B` | `06` |
| Buds T310 | `063C12` | PN-OPPO-121, owner line PN-OPPO-139 | noise control, equalizer, `1A`, `1B` | `06`, `09`, `11`, `1D` |
| Buds T500 | `067052` | PN-OPPO-122, owner line PN-OPPO-140 | equalizer | noise control, `06`, `11`, `1B`, `1D` |
| Buds T500 Pro | `066452` | PN-OPPO-123, owner line PN-OPPO-141 | noise control, equalizer, `04`, `1A`, `1B` | `06`, `09`, `11`, `18`, `1D` |
| Buds Wireless 3 | `050812` | PN-OPPO-147, owner line PN-OPPO-148 | noise control, equalizer, `1B` | `06`, `11` |

- **Owner lines.** The Air 3 Neo's line names the battery only (its model data's own list names more; the line
  wins). The Air 5 Pro's line names noise control and says the switches are read back, so noise control is its only
  change. The T200 Lite's line says "every feature the app offers except find my earbuds"; it is read as the model
  data's list (battery, low latency, equalizer, dual connection, gestures). A write needs a line that names the
  feature, so its equalizer is read only.
- **Switches.** The entry's switch list, then the ids its flags add: `1A` for wind noise reduction, `09` for voice
  boost, `1D` for dynamic sound (PN-OPPO-143); only the ids we handle. The Air 3 Neo has no list (the source then asks a
  default list and lets the reply decide), so its row lists no switch.
- **Noise control.** The levels tree (Off `01`, Transparency `02`, Light `04`, Deep `08`, Medium `10`, Smart `20`)
  is the bits of BudsLink's Air 7 rows; the T310 has it without Smart. The T200, T200x, T300 and T500 have Off `01`,
  Transparency `02` and noise cancelling `08` with no levels, the bits of BudsLink's Buds Wireless 3. A report is the
  mode's own bit (PN-OPPO-13).
- **Equalizer.** realme Link's four presets are modes 101 to 104 at ids 0 to 3. On the four realme rows BudsLink also
  has, the private notes list the same ids, which BudsLink names Balanced, Deep Bass, Vocal and Clear Bass
  (PN-OPPO-142); the new rows use that table. This maps by mode number and slot, not by preset name. The T01 has
  other presets (PN-OPPO-114), and the app names none of them: the sources disagree (section "Extra sources").
- **3D audio `1B`** is changed only where the entry has `spatialToggle` (the source uses `1B` whatever the bitmap,
  PN-OPPO-103) and the owner line names 3D audio.
- **Wear detection.** The T200's and the Buds Wireless 3's lines name it, but their entries have no `04`.
- **Wind noise reduction on the Buds Wireless 3 `050812`** is left out: below firmware `1.1.0.100` the earbuds
  answer `1A=0` for any id (PN-OPPO-149), and the app does not gate a switch on the firmware. It reads "not supported
  yet": the entry lists it.
- **Batteries:** left, right and case on 18: no entry has `oneButton` (PN-OPPO-100). The Buds Wireless 3 `050812`,
  a neckband, takes its parts from the reply (below).
- **Two ids.** The T100 is `060020` and `061412` (PN-OPPO-146); both find the one row.
- **Own sequence numbers.** The T100 and T110 answer with their own sequence number, and the T01 is marked the same
  way (PN-OPPO-144, PN-OPPO-150). `OppoModel::replies_with_own_seq` names these three, and the session pairs their
  replies with the one request in flight by command; before the model is known, it does so only for a product id
  reply that names one of them. Every other model's reply must still carry the request's number. A public client
  pairs every reply by command (realme-buds-control, MIT, `e0952011a13e`, `buds/device.py:190`). The handshake and
  register replies come before the model is known, so the session waits them out: these earbuds are read about 5.5 s
  later than others. The test frames follow the notes' description (own number, `04` in byte 2); no captured bytes
  exist to copy.
- **Two Buds Wireless 3 rows.** The private notes' entry is `050812` (PN-OPPO-147); BudsLink's row is `200005`, which
  the notes do not list. They differ in switches, bass level and batteries, so each is its own row, and BudsLink's
  row stays as it was (read only, one battery). `050812` is a neckband without `oneButton`, so its battery parts come
  from the reply (`OppoModel::parts_from_reply`, PN-OPPO-241), as on the Bullets rows. A name two rows share finds neither (`model_by_label` returns
  nothing); the snapshot keeps the row's product id (`OppoReadings::product_id`), and the model is found by it.
- **Left out: the Cobble Speaker (`49074B`).** It is a speaker, and no source shows what its battery reports: its
  entry has no `oneButton`, which elsewhere means two buds and a case, and that would be false for a speaker. Since
  2026-12-21 it is recognised by name ("The realme speakers" below).
- **Buds Air 8 `066812` keeps BudsLink's row.** The private notes' entry for it also lists voice boost (`voiceBoost`,
  `09`) and `bassBands` 3 (dynamic sound, `1D`), which BudsLink's row does not have (PN-OPPO-424). The row shipped as
  BudsLink's, so the two switches are not read on it: the sources conflict, and the shipped row stays as it was; a model may have switches its row
  leaves out.
- **Left out on all 19:** the hearing profile (`0B`), personalised noise control (`0C`), gestures, custom EQ, the
  bass bands, virtual bass (`36`), codecs, and volume enhancer, which the buds do not report
  (PN-OPPO-145); auto answer came on 2026-12-29 ("Opened by the maker's own list"). The dual connection device list and find my earbuds came on 2026-12-17 (sections "Dual connection"
  and "Find my earbuds"), and so did the hearing profile, gestures and the custom equalizer list, read only (their sections).

## Unconfirmed rows (derived-private)

Every model the private notes list that no owner has confirmed (PN-OPPO-151), by the same method and mapping as the
confirmed rows. Facts cited by key, one per entry of the source's list (keys in the owner's private notes, outside the
repo). Read 2026-12-17. Rows in `crates/dc-protocol/src/oppo/models/unconfirmed/` (one table per brand), and
`unconfirmed/tests/` types out each entry in the source's own terms and checks the row against it.

- **Read, and changed only where a public source opens it** (the next sections, "Opened with two public sources" and "Opened by the maker's own list").
  The tables below are what the private notes list; the presets shown since 2026-12-25 are the maker's (`models/named.rs`). `OppoModel::is_unconfirmed` is true for exactly these rows. The guard turns every other change
  of such a model off (`write_off` gives `NOT_CONFIRMED`, before any `OFF` row), and `dc-api` refuses a write with
  "not confirmed on this model yet, so Device Center only shows its settings" before it looks at the setting,
  so a setting the row lacks is refused with the same words and no byte goes out. Upgrading a model to confirmed is
  moving its row to a confirmed table, with an owner line. No command, switch or payload rule is added: every SET
  byte string of these rows is already a confirmed row's, but for `00 01` of the Enco X3.
- **Reads.** Battery, noise control, switches and equalizer, as far as the entry's data goes; only reads already on
  `SENT`. The bass level is read since 2026-12-29 (section "Extra sources").
- **Switches.** The entry's switch list, then `1A`, `09`, `1D` from its flags (PN-OPPO-143), only the ids we handle.
  `06` is left out where the entry has game sound (PN-OPPO-18) or the product id puts the game-mode state in byte 3
  (PN-OPPO-102); `18` is left out where the entry has `hiRes`, whose row picks a codec (PN-OPPO-101). An entry with no
  list has no switch.
- **Noise control.** A mode's slot is its SET bit; a report child's slot is its report bit, else the mode's own
  (PN-OPPO-12, PN-OPPO-13). Transparency with voice (mode 6) is left out (PN-OPPO-97).
- **Equalizer.** Balanced (11, 17), Clear Vocals (3, 14, 32), Bass (12) and realme Link's four (101 to 104) map
  (PN-OPPO-95, PN-OPPO-142). A preset with a `minFirmware` is left out; one in the firmware lists without it is
  always there (PN-OPPO-152). An entry with presets none of which maps reads "this model's equalizer presets are not
  ported yet"; `eqKind` null has no preset row (PN-OPPO-96).
- **Batteries.** One where the entry has `oneButton`, else left, right and case (PN-OPPO-100), except the neckbands
  below.
- **Neckbands without `oneButton`: parts from the reply.** The source marks a neckband's one battery only by
  `oneButton`; ten neckband entries lack it, so no source gives their battery shape. They were left out while the
  parts came from the row; they are rows again, and their parts come from what the battery reply or push carries
  (`OppoModel::parts_from_reply`, as on the confirmed Bullets rows above; PN-OPPO-241). Test
  `the_neckbands_without_a_battery_shape_take_their_parts_from_the_reply`:

  | Model | Id | Facts |
  | :--- | :--- | :--- |
  | OnePlus Bullets Wireless Z2 | `050414` | PN-OPPO-156 |
  | OPPO Enco Quiet | `050010` | PN-OPPO-172 |
  | OPPO Enco M31 | `050410` | PN-OPPO-173 |
  | OPPO Enco M32 | `050810` | PN-OPPO-174 |
  | OPPO Enco M33 | `050C10` | PN-OPPO-175 |
  | realme Buds Wireless 2S | `050412` | PN-OPPO-217 |
  | realme Buds Wireless 2 | `C1E2B1` | PN-OPPO-234 |
  | realme Buds Wireless 2 Neo | `C70A6D` | PN-OPPO-235 |
  | realme Buds Wireless Pro | `E3009F` | PN-OPPO-236 |
  | DIZO Wireless | `C70A6E` | PN-OPPO-238 |

  Neckband here means a `05xxxx` id (the family's neckband class: every confirmed `05xxxx` row is one) or "Wireless"
  in a realme or DIZO name. The table test checks that rule against the typed entries. That rule lives only in the
  test: the session takes parts from the reply on the 13 ids of `PARTS_FROM_REPLY` (`oppo/models.rs`) and on no
  other row. A one-battery row shows the first part a reply names as its battery, so a reply with only the case would
  show the case's level as "Battery"; no row of the table is known to send one.
- **No own sequence numbers.** No entry here has `seqless` (PN-OPPO-144).
- **No data.** A row with nothing to read but the battery (`OppoModel::has_no_data`: no switch, noise mode or preset
  of ours, no unported equalizer) reads the battery only and asks for nothing else. Every setting reads "no data for
  this model yet", in the app's readings and in `dcx`, never "not on" the model: nothing says the model lacks it. Twenty-seven rows: twenty whose entries carry no such data (`OnePlus` Bullets
  Wireless Z2, Enco Quiet, M32, W11, W31 Lite, O-Free, DIZO Wireless, GoPods, GoPods D, realme Buds Air, Air 2, Air 2
  Neo, Air 3, Air Neo, Q2, Q2s, Buds Wireless 2, 2S, 2 Neo, Pro) and seven whose data maps to nothing of ours
  (`OnePlus` Buds, Buds Z, Enco Free, W31, Air, Air Lite, M31).
- **Not ported yet.** A setting the entry lists and the row leaves out on purpose reads "not supported yet" (in the
  readings and in `dcx`), never "not on" the model: the entry lists it (`OppoModel::switch_not_ported`,
  until 2026-12-29 also `bass_level_not_ported`): game mode `06` with game sound or the byte-3 push (Buds 3V, Buds Ace 3, Flow Buds, Enco
  X3, Air4i, R4, Air5s, Air5s（星光版）, Air Lite, R, Air2), high-res `18` with `hiRes` (Enco X2). The bass level was on the list until 2026-12-29 and is read now. A setting the entry
  does not list keeps "not on"; a row with no data keeps "no data for this model yet" for the rest (the Enco Air
  Lite's game mode reads "not supported yet"). The table test derives both lists from the typed entries.
- **Not ported yet, confirmed rows** (`oppo/models/not_ported.rs`, the same rule): game mode `06` with game sound
  (`OnePlus` Buds 3, Buds Pro 3, Nord Buds 4 Pro, Nord Buds 4, Buds Pro 4; OPPO Enco Buds3 Pro, Air5 Pro, Air5, X4) or
  the byte-3 push (Enco Buds); wind noise reduction on the Buds Wireless 3 `050812` (firmware-gated, PN-OPPO-149). The bass level was a third until 2026-12-29 (22 rows). Their readings say "not
  ported yet" and a change is refused with that reason before any byte, in place of "not on" the model. The Enco Air3
  Pro and Free3 still read `18` as a switch (`hiRes`; parked), so they are not on this list.
- **Known wording gap (app), closed 2026-12-17** (`view/oppo/unconfirmed.rs` now says the settings are not confirmed on
  the model yet, G125). Before that, where the app drew the values of an unconfirmed model, its footnote said the app only
  reads them because "nothing shows how they confirm a change", the Buds Wireless 3's reason. For an unconfirmed
  model the reason is that no owner has confirmed changes. The wording was the owner's mock decision, so it was not
  changed here.

### OnePlus

| Model | Ids | Facts | Noise control | Equalizer (preset id) | Switches read | Batteries |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Bullets Wireless Z2 | `050414` | PN-OPPO-156 | (none) | (none) | (none) | from the reply |
| Buds | `060414`, `068414` | PN-OPPO-157, PN-OPPO-170 | (none) | (none) | (none) | L, R, case |
| Buds Z | `060814`, `068814` | PN-OPPO-158, PN-OPPO-171 | (none) | (none) | (none) | L, R, case |
| Buds Pro | `060C14` | PN-OPPO-159 | Off, Transparency, Light, Deep, Smart | (none) | `04`, `11` | L, R, case |
| Nord Buds | `061414` | PN-OPPO-160 | (none) | Balanced 0, Bass 1, Vocal 2 | `06` | L, R, case |
| Buds N | `061814` | PN-OPPO-161 | (none) | Balanced 0, Bass 1, Vocal 2 | `06` | L, R, case |
| Nord Buds CE | `061C14` | PN-OPPO-162 | (none) | Balanced 0, Bass 1, Vocal 2 | `06` | L, R, case |
| Buds Pro 2（轻享版） | `063014` | PN-OPPO-163 | Nord Buds 4 tree | Balanced 0, Bass 1, Vocal 2 | `04`, `11`, `18`, `06`, `1D` | L, R, case |
| Buds V | `064814` | PN-OPPO-164 | (none) | Balanced 0, Bass 2 | `06` | L, R, case |
| Buds Ace 2 | `064C14` | PN-OPPO-165 | flat (NC, Off, Transparency) | Balanced 3, Vocal 4, Bass 5 | `11`, `06`, `1B`, `1D` | L, R, case |
| Open Buds | `065C14` | PN-OPPO-166 | (none) | Bass 3 | (none) | L, R, case |
| Buds 3V | `066054` | PN-OPPO-167 | (none) | Balanced 0, Bass 1, Vocal 2 | `11`, `1B` | L, R, case |
| Buds Ace 3 | `066414` | PN-OPPO-168 | Nord Buds 4 tree | Balanced 0, Bass 1, Vocal 2 | `04`, `11`, `18`, `1B`, `1D` | L, R, case |
| Flow Buds | `067414` | PN-OPPO-169 | Nord Buds 4 tree without Medium | Balanced 0, Bass 1, Vocal 2 | `04`, `11`, `18`, `1B`, `1D` | L, R, case |

- **Two ids.** The Buds and the Buds Z each have two entries with the same data (PN-OPPO-146); the second id finds the
  first's row.
- **Buds Pro:** `eqKind` null, so no preset row though the entry lists presets (PN-OPPO-96).
- **Buds Ace 2:** preset ids 3 to 5. **Open Buds:** Bass at 3 comes from the firmware list with no `minFirmware`.

### OPPO

| Model | Ids | Facts | Noise control | Equalizer (preset id) | Switches read | Batteries |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Enco Quiet | `050010` | PN-OPPO-172 | (none) | (none) | (none) | from the reply |
| Enco M31 | `050410` | PN-OPPO-173 | (none) | (none) | (none) | from the reply |
| Enco M32 | `050810` | PN-OPPO-174 | (none) | (none) | (none) | from the reply |
| Enco M33 | `050C10` | PN-OPPO-175 | flat (NC, Off, Transparency) | Vocal 3 | `1D` | from the reply |
| Enco Free | `060410` | PN-OPPO-176 | (none) | (none) | (none) | L, R, case |
| O-Free | `060412` | PN-OPPO-177 | (none) | (none) | (none) | L, R, case |
| Enco W31 | `060810` | PN-OPPO-178 | (none) | (none) | (none) | L, R, case |
| Enco W51 | `060C10` | PN-OPPO-179 | (none) | (none) | `04` | L, R, case |
| Enco W11 | `061010` | PN-OPPO-180 | (none) | (none) | (none) | L, R, case |
| Enco Air | `061810` | PN-OPPO-181 | (none) | (none) | (none) | L, R, case |
| Enco Play | `061C10` | PN-OPPO-182 | (none) | (none) | `09` | L, R, case |
| Enco Air Lite | `062810` | PN-OPPO-183 | (none) | (none) | (none) | L, R, case |
| Enco W31 Lite | `062C10` | PN-OPPO-184 | (none) | (none) | (none) | L, R, case |
| Enco R | `063010` | PN-OPPO-185 | (none) | Vocal 2 | (none) | L, R, case |
| Enco Air2 | `063410` | PN-OPPO-186 | (none) | Vocal 2 | (none) | L, R, case |
| Enco X2 | `063C10` | PN-OPPO-187 | Nord Buds 4 tree | not ported yet | `04`, `11`, `06` | L, R, case |
| Enco Free2i | `064010` | PN-OPPO-188 | flat (NC, Off, Transparency) | Vocal 2 | `04`, `11`, `06` | L, R, case |
| Enco Air2i | `064410` | PN-OPPO-189 | (none) | Vocal 2 | `06` | L, R, case |
| Enco Air3 | `064C10` | PN-OPPO-190 | (none) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco R Pro | `065010` | PN-OPPO-191 | flat (NC, Off, Transparency) | Vocal 2 | `04`, `06` | L, R, case |
| Enco R2 | `065810` | PN-OPPO-192 | (none) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco X3i | `066810` | PN-OPPO-193 | Nord Buds 4 tree | Vocal 2 | `04`, `11`, `18`, `06`, `1B`, `1D` | L, R, case |
| Enco Air2（新声版） | `066C10` | PN-OPPO-194 | (none) | Vocal 2 | `06`, `1B` | L, R, case |
| Enco X3 | `067410` | PN-OPPO-195 | Nord Buds 4 tree | not ported yet | `04`, `11`, `18`, `1B` | L, R, case |
| Enco Air3s | `067810` | PN-OPPO-196 | (none) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco Air4 Pro | `067C10` | PN-OPPO-197 | Nord Buds 4 tree | Vocal 2 | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco R3 | `068410` | PN-OPPO-198 | (none) | Vocal 2 | `06`, `1B` | L, R, case |
| Enco Air 3i | `068810` | PN-OPPO-199 | (none) | Vocal 2 | `06` | L, R, case |
| Enco Free4 | `068C10` | PN-OPPO-200 | Nord Buds 4 tree and Adaptive | not ported yet | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco Air4 | `069010` | PN-OPPO-201 | flat (NC, Off, Transparency) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco Air4i | `069850` | PN-OPPO-202 | (none) | Vocal 1 | `11`, `1B` | L, R, case |
| Enco R3 Pro | `069C10` | PN-OPPO-203 | Nord Buds 4 tree | Vocal 2 | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco Buds3 Pro+ | `06A010` | PN-OPPO-204 | flat (NC, Off, Transparency) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco Buds3 | `06A450` | PN-OPPO-205 | (none) | Vocal 1 | `11`, `06`, `1B` | L, R, case |
| Enco R4 | `06AC50` | PN-OPPO-206 | (none) | Vocal 1 | `11`, `1B` | L, R, case |
| Enco Air4（新声版） | `06B050` | PN-OPPO-207 | (none) | Vocal 1 | `11`, `06`, `1B` | L, R, case |
| Enco R5 | `06B450` | PN-OPPO-208 | (none) | Vocal 1 | `11`, `06`, `1B` | L, R, case |
| Enco Clip | `06B810` | PN-OPPO-209 | (none) | Bass 3 | `04`, `11`, `06`, `1B` | L, R, case |
| Enco X3s | `06BC10` | PN-OPPO-210 | Nord Buds 4 tree and Adaptive | not ported yet | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco Free4 Dynaudio | `06C010` | PN-OPPO-211 | Nord Buds 4 tree and Adaptive | not ported yet | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco Air5s | `06C810` | PN-OPPO-212 | Nord Buds 4 tree without Medium | not ported yet | `04`, `11`, `18`, `1B`, `1D` | L, R, case |
| Enco Clip2 | `06E010` | PN-OPPO-213 | (none) | not ported yet | `04`, `11`, `18`, `06`, `1B` | L, R, case |
| Enco Air5s（星光版） | `06E810` | PN-OPPO-214 | Nord Buds 4 tree without Medium | not ported yet | `04`, `11`, `18`, `1B`, `1D` | L, R, case |
| Enco Air4s | `06F010` | PN-OPPO-215 | flat (NC, Off, Transparency) | Vocal 2 | `11`, `06`, `1B` | L, R, case |
| Enco Buds3s | `06F450` | PN-OPPO-216 | (none) | not ported yet | `11`, `06`, `1B` | L, R, case |

- **Enco Air 3i (`068810`)** is in the model list but in neither list of the notes' model page (PN-OPPO-151); it has
  no owner line, so it is unconfirmed. Its name differs from the confirmed Enco Air3i (`067010`) by a space.
- **Game mode** is left out of the Enco Air Lite, R and Air2 (state in byte 3, PN-OPPO-102) and of the game-sound
  entries (Enco X3, Air4i, R4, Air5s, Air5s（星光版）).
- **Enco X2:** `hiRes`, so `18` is a codec row, not a switch, and is left out (PN-OPPO-101). Its transparency with
  voice (mode 6) is left out, as on the Enco X3 and the Free2i and R Pro (PN-OPPO-97).
- **Adaptive.** The Enco Free4, X3s and Free4（丹拿版） list Adaptive (mode 10) at slot 11 with no report children,
  so it is read as its own bit (`00 08`, PN-OPPO-97, PN-OPPO-13), as on the Buds 4. Where Adaptive has children
  (Buds Pro 4, Enco X4) it stays out.
- **Not ported.** Nine rows list presets none of which is ours; their equalizer reads "not supported yet".
  **Enco Clip:** Bass at 3 from the firmware list with no `minFirmware` (PN-OPPO-152).

### realme

| Model | Ids | Facts | Noise control | Equalizer (preset id) | Switches read | Batteries |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Buds Wireless 2S | `050412` | PN-OPPO-217 | (none) | (none) | (none) | from the reply |
| Buds Wireless 3 Neo | `050C12` | PN-OPPO-218 | (none) | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `11` | one |
| Buds Wireless 6 Neo | `051812` | PN-OPPO-219 | (none) | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `11`, `1B`, `1D` | one |
| Buds Wireless 6 | `051C52` | PN-OPPO-220 | (none) | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `11`, `1B`, `1D` | one |
| Buds Wireless 6 ANC | `052052` | PN-OPPO-221 | realme levels | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `09`, `11`, `1B`, `1A`, `1D` | one |
| Buds Air 3 | `060812` | PN-OPPO-222 | (none) | (none) | (none) | L, R, case |
| Buds Q2s | `060C12` | PN-OPPO-223 | (none) | (none) | (none) | L, R, case |
| Buds N1 Pro | `063812` | PN-OPPO-224 | realme levels | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `04`, `06`, `09`, `18`, `1A` | L, R, case |
| Buds N1 | `064012` | PN-OPPO-225 | realme levels without Smart | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `09`, `11`, `1B`, `1A`, `1D` | L, R, case |
| TechLife Buds | `066012` | PN-OPPO-226 | (none) | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `06`, `11`, `1B` | L, R, case |
| Buds T500 Pro Harry Potter Edition | `067452` | PN-OPPO-227 | realme levels | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `04`, `06`, `09`, `11`, `18`, `1B`, `1A`, `1D` | L, R, case |
| TechLife Buds T500 Pro | `067852` | PN-OPPO-228 | realme levels | Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 | `04`, `06`, `09`, `11`, `18`, `1B`, `1A`, `1D` | L, R, case |
| Buds Air 2 Neo | `1B5374` | PN-OPPO-229 | (none) | (none) | (none) | L, R, case |
| Buds Air | `3D59CF` | PN-OPPO-230 | (none) | (none) | (none) | L, R, case |
| Buds Q2 | `693878` | PN-OPPO-231 | (none) | (none) | (none) | L, R, case |
| Buds Air Pro | `200006` | PN-OPPO-232 | Off, Transparency, NC | (none) | `04`, `06` | L, R, case |
| Buds Air 2 | `BA5D56` | PN-OPPO-233 | (none) | (none) | (none) | L, R, case |
| Buds Wireless 2 | `C1E2B1` | PN-OPPO-234 | (none) | (none) | (none) | from the reply |
| Buds Wireless 2 Neo | `C70A6D` | PN-OPPO-235 | (none) | (none) | (none) | from the reply |
| Buds Wireless Pro | `E3009F` | PN-OPPO-236 | (none) | (none) | (none) | from the reply |
| Buds Air Neo | `F85450` | PN-OPPO-237 | (none) | (none) | (none) | L, R, case |

- **One battery** on the Buds Wireless 3 Neo, Wireless 6 Neo, Wireless 6 and Wireless 6 ANC (`oneButton`,
  PN-OPPO-100). The other neckbands (Wireless 2, 2S, 2 Neo, Pro) have no `oneButton`: their parts come from the
  battery reply (above).
- **Buds Air Pro (`200006`):** game mode is `06` by its `gameId` (PN-OPPO-154). The notes say its in-ear detection
  write got no answer in a capture; nothing is written here anyway.
- **Product ids outside the `05xxxx`/`06xxxx` range** (Buds Air, Air 2, Air 2 Neo, Air Neo, Q2, Wireless 2, 2 Neo,
  Pro, Air Pro): the rows follow the notes; whether these earbuds answer this family's product id request at all is
  not shown by any source here.
- **Left out: the speakers** (Cobble `49074B`, Brick `A5FD66`, Pocket `C70A75`, PN-OPPO-153). No source gives a
  speaker's battery shape, so none has a row; they are recognised by name only (next section).

### The realme speakers

Cobble `49074B`, Brick `A5FD66`, Pocket `C70A75` (PN-OPPO-153): `crates/dc-protocol/src/oppo/models/speakers.rs`.

- **Looked for on 2026-12-21, not found:** what their battery reply holds. The three ids are in none of BudsLink
  (`a7fce99`), PairFree (`0ebba78`), realme-buds-control (`e095201`), hakimifr/realme-buds (`b8122f9`) or
  Sony-Sound-Studio (`c089ec8`), and a web search for the ids and the names found reviews only. hakimifr/realme-buds
  names a Pocket Speaker, with the made-up id `06SPKR`, only to test that its importer skips speakers
  (`tests/test_import.py:60`, lines 32-33 of its import script).
- **Recognised, not supported:** the product id gives the name. The snapshot has the brand and name, the class
  "other" (never earbuds), no battery part and `SettingsSupport::NotSupported`, as the Soundcore models that are sent
  nothing; every reading and every refused change says why.
- **What is sent:** only the handshake, the event subscription, the product id and the version, as to every device of
  this family before its id is known (an id outside the table got the same before). Unlike a Soundcore model, a
  speaker cannot be sent nothing: its service names the family, and only the product id reply names the model.
- **To support one:** a capture of its `0106` reply (parts, levels, charging) from a real speaker.

### DIZO

| Model | Ids | Facts | Noise control | Equalizer (preset id) | Switches read | Batteries |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Wireless | `C70A6E` | PN-OPPO-238 | (none) | (none) | (none) | from the reply |
| GoPods D | `C70A6F` | PN-OPPO-239 | (none) | (none) | (none) | L, R, case |
| GoPods | `C70A70` | PN-OPPO-240 | (none) | (none) | (none) | L, R, case |

- **Brand `Dizo`** (`dc-core`), labelled "DIZO": the names start with that word (PN-OPPO-155), though the notes' model
  page lists them under realme (PN-OPPO-151). Battery only. The DIZO Wireless is a neckband without `oneButton`: its
  parts come from the battery reply (above).

### The Nord rows' session

Since 0.1.15 the two Nord rows talk to the earbuds as the derived-private source does (owner ruling 2026-12-17: the
Nord models take that session, all of it; `SessionRules::Paced` in `oppo/models.rs`, `session/oppo/paced.rs`). Every
other row keeps the lockstep session above.

| What | The Nord rows | Source |
| :--- | :--- | :--- |
| When the paced session is used | The model an earlier link named, or a device name equal to a Nord row's label, decided when the link opens. A Nord the product id names first finishes that link in lockstep | the source finds the model by exact name first (PN-OPPO-404) |
| Init | 300 ms, then `0100`, `0103`, `0200` 200 ms apart, then the subscription, then the reads below 200 ms apart (or in one batch), then four more reads one at a time, 200 ms apart, without waiting for replies | PN-OPPO-404 `[CAPTURE]`; the four alone are our rule |
| Subscription | `0205` with the offered ones of `01 02 03`; without `0205` in the bitmap, one `0201` per event, back to back; nothing when none is offered | PN-OPPO-411 |
| Reads | `010D` (switches), `010C 01 01` (noise), `0106` (battery), `0105` (version), `010F` (preset), `0124` (bass level, no Nord row has it), each only for a model that has it and only if the bitmap lists it; a read left out is `NotReported`. These are the reads 0.1.15 sends, byte for byte | PN-OPPO-404, PN-OPPO-410 |
| Reads sent alone | after those, in this order and never in the batch: `0108` (gestures), `0122` (custom equalizer), `0112` (dual connection list), then the hearing profile. Gated as in lockstep when each is due: `0122` and `0112` only where a bitmap lists them, and one left out says why. Their replies are the large ones: if earbuds cut an `812F` with them into pieces, the codec would drop all of it, battery and noise control too. Alone, a cut reply costs its own reading (`NoReply`) | the reads: `0108` and `0122` PN-OPPO-404, `0112` PN-OPPO-415; the bits: PN-OPPO-248, PN-OPPO-369, PN-OPPO-418. Sending them alone after the others is our rule (from the review of the merge with 0.1.15): PN-OPPO-404 has `0108` and `0122` among the batched reads, and its list of the init has no `0112` |
| Hearing profile | `010D 01 0B` alone, last, 200 ms after the read before it, never in the batch and with the counter's number: two `010D` in one batch would carry one sequence number, and their answers could not be told apart | our rule (the source asks `0B` with the other switches, PN-OPPO-404) |
| Batch | only with bitmap bit 56, the reads of the row "Reads" go out in one `012F`; each answer in the `812F` replies counts with the batch's sequence number. Without a bitmap they go one by one (since 2026-12-23; before, a missing bitmap counted as leave, and a batch the earbuds ignored cost every reading). When nothing of a batch is answered within 2 s, its reads go out one by one, 200 ms apart, and late answers to the batch still count | PN-OPPO-412 for the batch; the rest is our rule (issue 207) |
| Bitmap | `8100` = `00` then bytes, least significant bit first (section "Command bitmap", the same decoder); before it arrives, or with no byte, every read but `0122` and `0112` counts as listed (the batch does not). Those two are asked for when it arrives, if the init still waits for a reply then. A change never does: its gate needs this link's bitmap (section "Changed only where the link's bitmap settles it"), and an `8100` that comes once the init is over is not taken | PN-OPPO-410 for the reads, our rule for the changes |
| Sequence numbers | the init's switch read `00`, its battery read `F0`, everything else the counter `01`-`BF` | PN-OPPO-405 |
| Replies | a reply counts only with the command and sequence number of a read that waits; a read not answered in 5 s is `NoReply`; the init ends when every read and the first ask for the product id is answered or given up (the acknowledgements of `0100`, `0200` and the subscription are not waited for); an id outside the table reads nothing; a refresh leaves out what the bitmap does not list | our rule (the source applies a read reply whatever its sequence number, PN-OPPO-413) |
| Battery | read again every 5 minutes after the init | PN-OPPO-407 |
| Silent link | no byte from the earbuds 8 s after the link opened ends the link (`Lost`, readings `NoReply`, a warning in the log); the supervisor reconnects on its back-off | PN-OPPO-408 |
| Transport | RFCOMM `079A` only, on every platform (no Nord row of this session is on the shared service, section "The shared service"); never plain SPP `1101` | PN-OPPO-409 |

Sent only by this session, on the init's own guard list (`guard::INIT_SENT`, `encode_init`):

| Command | Payload | Second source |
| :--- | :--- | :--- |
| `0200` event codes | none | PairFree `CATALOG_MAPPING.md` :53 (`fitDetection` row) for the id and its purpose: it lists the events. Not in it: the empty payload and the layout of `8200` (PN-OPPO-411 alone). realme-buds (`b8122f9`, `realmebuds/protocol.py` :47-50) has the command but names the same source in its NOTICE, so it is not counted |
| `0201` subscribe to one | one of `01 02 03` | The same row of PairFree for the id and its purpose: it registers one event, where `0205` registers several, and the maker's app picks by the model's command support. Not in it: the payload (one byte, the event's code) and the codes `01 02 03` (PN-OPPO-411 alone; the row names only event 4). It says that which of the two a model takes is unconfirmed |
| `0205` subscribe | a sorted, non-empty subset of `01 02 03`, count first | PairFree `CAPABILITIES.md` :29 (bit 22) for the id; the payload is the one already sent to every model |
| `012F` batch | count, then `<cmd LE> <len LE> <payload>` of reads `encode` lets out | PairFree `CAPABILITIES.md` :63 (bit 56) for the id; the layout is one source (PN-OPPO-412) |

Not taken from that session, and why:

- The reads of what this app does not show (`0130`, `0109`, the hold cycle, the level Smart chose, `012A`, `0123`,
  `0114`, `012B`, `0134`, the bass bands) and `041E 00`, which is on the never-sent list.
- The subscription to `04`, `08` and `0B`: nothing here reads those events.
- The full switch query of each row (PN-OPPO-414): only the switches this app has are asked for.
- `00` on a later switch read, and applying a read reply whatever its sequence number (PN-OPPO-413): a late reply
  could then confirm a write (rule A5). Writes, their read-backs and the 60 s silence check use the counter.
- A write counted as done on its acknowledgement: a write still counts only when the earbuds report the value.
- The source's next try skips a silent service. Only one service is ever opened on a device, `079A` or
  the shared one (section "The shared service"), so there is nothing to skip.

## Noise control of three unconfirmed models

Read 2026-12-25. Owners of real pairs published what they set and what the earbuds reported afterwards. That is the source from real hardware; the other one is the maker's
own data for the same product id, in PairFree `629c134` `data/oneplus/devices.json` (GPL-3.0). Rows: `READ_BACK` in `guard/lists.rs`. Every other setting of these models stays read only.

| Model | Id | The owner's record | Opened | Not opened |
| :--- | :--- | :--- | :--- | :--- |
| OnePlus Buds Pro | `060C14` | [GazzasaurusRex/oneplus-buds-omarchy `b85229d`](https://github.com/GazzasaurusRex/oneplus-buds-omarchy/blob/b85229dc650b4ad78a4605d3e61c98b285dad4b7/docs/devices/oneplus-buds-pro.md#L17-L18) (MIT), firmware 541.541.510: each mode set, read in a new session, and heard | Off `01`, Transparency `02`, Deep `08` | Light `04` and Smart `10`: nobody tried them |
| OPPO Enco X3 | `067410` | [JonathanChan-geek/EncoX3-Mac `1aec5e6`](https://github.com/JonathanChan-geek/EncoX3-Mac/blob/1aec5e6f66e3f0545795f84025e823a1d76d956b/docs/evidence/2026-09-23-anc-verified.md#L7-L15) (GPL-3.0) and [the first round](https://github.com/JonathanChan-geek/EncoX3-Mac/blob/1aec5e6f66e3f0545795f84025e823a1d76d956b/docs/evidence/anc-first-cycle.md#L9-L15) | Off `01` (reported as `08`), Transparency `00 01`, Smart `80`, Light `40`, Medium `20`, Deep `10` | the other transparency, `00 02` |
| OPPO Enco Free4 Dynaudio | `06C010` | [biu-ykxl/oppo-enco-controller `4cfd976`](https://github.com/biu-ykxl/oppo-enco-controller/blob/4cfd9767cdf9adfdd30de1f3fefed54d248e3226/docs/VERIFIED.md#L18-L34) (GPL-3.0), firmware 118 | Off `01`, Transparency `04`, the four levels, Adaptive `00 08` | nothing |

- **The Enco Free4 (`068C10`) was read only until later that day.** Since then a record with its product id was found (Xocks/Enco-Free4-Control-for-macOS `0a665dc`), and section "Opened with two public sources" has it. What was known before: Zeno-cc/OPPO-Earbuds-Mac-Controller `ba6917b` `docs/DEVICE_SUPPORT.md` L13 (MIT) shows that the status values are from a real pair, not that a change was read
  back. wang29a/EncoFree4Menu `380b920` `README.md` L34 (GPL-3.0) set Off and Deep on a real "Enco Free4" on 2026-09-24 and saw both reported and Deep read back, but does not give the product id:
  the Dynaudio edition (`06C010`) has the same name and answers. uninner/EncoFree4-Control `59267e5` `docs/PROTOCOL.md` (MIT) says that the answer to the question still has to be confirmed. What would settle it: a pair that answers `0103` with
  `00 10 8C 06`, each mode set with `0404`, and `010C` read after it, with the firmware.
- **The Enco X3 differs from the notes.** The bit of the mode itself, `04`, gave `00 02` on the real pair, another transparency. So this app sends the bit of the report child, `00 01`,
  and only that answer is a confirmation. The row says so (`NOISE_X3`).
- **How separate the sources are.** The authors knew the maker's numbers when they tried them, so the numbers may have one origin. What the earbuds reported is their own.
- **Known harm on the Enco Free4 Dynaudio:** `0403 18 01`, `0403 18 03`, `0403 1B` and `0422` end the link (the same record, sections 4 and 5). None is sent.
- **What is missing for the rest:** each switch set, read with `010D`, and set back, with the product id and the firmware. An acknowledgement alone proves nothing.

## Equalizer of two unconfirmed models

Read 2026-12-25. The same two kinds of source as for noise control. The names and numbers are the maker's own catalogue, in PairFree `629c134` `data/oneplus/devices.json`. Rows: `PRESETS_READ_BACK` in
`guard/lists.rs`. The command is `0406` with the number, read back with `010F`.

| Model | Id | The owner's record | Presets |
| :--- | :--- | :--- | :--- |
| OnePlus Buds Pro | `060C14` | GazzasaurusRex/oneplus-buds-omarchy `b85229d` `docs/devices/oneplus-buds-pro.md` L21-L26 (MIT): each selected, read again and heard, the first put back | 0 Balanced, 1 Bass, 2 Clear Vocals (`Vocal`), 3 Bold; L597-L614. The owner calls 1 to 3 Deep Sea Bass, Pure Vocals and Bright & Crisp, and its `profiles.py` L99-L101 treats those as other names of Bass, Serenade and Bold |
| OPPO Enco X3 | `067410` | JonathanChan-geek/EncoX3-Mac `1aec5e6` `docs/evidence/2026-09-23-audio-verified.md` L9-L16 (GPL-3.0): each set and read back, the first put back | 0 Ultimate sound, 1 HD clarity, 2 Pure vocals (`Vocal`), 3 Thundering bass, 7 Dynaudio featured; L8398-L8419. The owner did not compare names: these are the maker's alone |

- **4 on the Enco X3** is the owner's own curve. It has no name here and cannot be selected here, so while it is in use nothing is offered and nothing is sent.

## Opened with two public sources

Read 2026-12-25. A setting is changed on a model where two separate public sources agree on the command, its values and the model; what one official
source opens is in "Opened by the maker's own list". Rows: `TWO_SOURCES` in `guard/two_sources.rs`; its tests type every byte out from
the sources and compare it with what the encoder writes. **Nothing here was tried by us on a real device.**

What counts as one source:

- **The maker's data.** PairFree's `devices.json` (from HeyMelody) and `realme.json` (from realme Link) and every other
  copy of the two apps' model lists are one source, whoever copied them. It is the first source of every row.
- **An owner's test or record** is the second: it says what was written to a real pair and what it answered.
- **"Tried on a real pair by an owner, in another public project"**: the row rests on the maker's data alone, which is official and enough
  (`Second::TriedElsewhere`). The mark only says that somebody has tried the change, so the app does not say that nobody has.
- **A program that lists the model** is the second for three rows of gestures (Gadgetbridge). Nobody says that it was tried there, so the
  app's Touch Controls page and `dcx status` say "As far as we know, nobody has tried to change a gesture of this model yet."
- The private notes are a source of none of these rows.

Game mode, dual connection, the hearing profile and gestures also wait for what the earbuds list on the link, as on every other model
(sections "Changed only where the link's bitmap settles it", "Gestures", "Hearing profile" and "Dual connection"). Each change is read back.

| Model | Id | What | Maker's data | Second source |
| :--- | :--- | :--- | :--- | :--- |
| OPPO Enco Air2 Pro | `063810` | equalizer: 0 Nature Balance, 1 Bass boost, 2 Clear vocals | PairFree `devices.json` L3435 to L3452 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Air3i | `067010` | equalizer: 0 Nature Balance, 1 Bass boost, 2 Clear vocals | PairFree `devices.json` L7949 to L7966 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Buds2 | `064810` | equalizer: 0 Nature Balance, 1 Bass boost, 2 Clear vocals | PairFree `devices.json` L4847 to L4864 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Buds3 Pro | `06A850` | equalizer: 0 Nature Balance, 1 Clear vocals, 2 Bass boost | PairFree `devices.json` L11362 to L11388 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Air3 Pro | `065C10` | equalizer: 0 Nature Balance, 1 Bass boost, 2 Natural Inspiration | PairFree `devices.json` L6508 to L6525 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Free3 | `066010` | equalizer: 0 Nature Balance, 1 Bass boost, 2 Natural Inspiration | PairFree `devices.json` L6709 to L6726 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Air5 | `06D810` | equalizer: 0 Ultimate sound, 1 Pure vocals, 2 Thundering bass | PairFree `devices.json` L13431 to L13461 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco X | `061410` | equalizer: 0 Default, 1 Dynaudio Simple & Clear, 2 Dynaudio Warm & Soft | PairFree `devices.json` L900 to L917 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Free2 | `062010` | equalizer: 0 Classic, 1 Dynamic bass, 2 Clear vocals, 3 Clear | PairFree `devices.json` L1622 to L1643 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco X4 | `06EC10` | equalizer: 0 Dynaudio original sound, 1 Crisp highs, 2 Pure vocals, 3 Thundering bass, 7 Dynaudio high-resolution | PairFree `devices.json` L14330 to L14368 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Air5 Pro | `06C410` | equalizer: 0 Ultimate sound, 1 Thundering bass, 2 Pure vocals | PairFree `devices.json` L12905 to L12935 | owner's record: OPPO-Earbuds-Mac-Controller `docs/PROTOCOL.md` L36 |
| OPPO Enco Free4 | `068C10` | equalizer: 0 Ultimate sound, 1 Pure vocals, 2 Thundering bass | PairFree `devices.json` L10142 to L10168 | owner's record: Enco-Free4-Control-for-macOS `docs/Feature_Status.md` L16 |
| OPPO Enco Air5s | `06C810` | equalizer: 0 Ultimate sound, 1 Thundering bass, 2 Pure vocals | PairFree `devices.json` L13166 to L13196 | owner's record: HeadBridge `docs/OppoRFCOMM.md` L197 to L221 |
| OPPO Enco Clip2 | `06E010` | equalizer: 0 Ultimate sound, 2 Pure vocals, 3 Vibrant, 4 Dynaudio featured | PairFree `devices.json` L13647 to L13668 | owner's record: OppoPods-Next `…/virtual/x3-clip2-controls.tsv` L421 to L441 |
| realme Buds T200 Lite | `065052` | equalizer: 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L4944 to L4974 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 5 Pro | `061C12` | equalizer: 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L1812 to L1842 | owner's record: Realme-Web-Control `src/components/EQPresetCard.tsx` L10 to L13 |
| OnePlus Buds Pro 2 | `062014` | equalizer: 3 Bold | PairFree `devices.json` L1803 to L1833 | owner's record: oneplus-buds-omarchy `docs/devices/oneplus-buds-pro-2.md` L28 to L35 |
| OnePlus Buds Pro 2R | `063414` | equalizer: 3 Bold | PairFree `devices.json` L3238 to L3268 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus BulletsWireless Z2 ANC | `050C14` | equalizer: 2 Bold | PairFree `devices.json` L146 to L176 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Bullets Wireless Z3 | `051014` | equalizer: 2 Bold | PairFree `devices.json` L246 to L267 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Nord Buds 2 | `062414` | equalizer: 2 Bold | PairFree `devices.json` L2100 to L2130 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Nord Buds 2r | `062C14` | equalizer: 1 Bold | PairFree `devices.json` L2576 to L2602 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Buds Pro 3 | `064014` | equalizer: 1 Bold, 7 Dynaudio featured | PairFree `devices.json` L4239 to L4273 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Buds Pro 4 | `067814` | equalizer: 1 Bold, 7 Dynaudio featured | PairFree `devices.json` L9092 to L9130 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Buds2 Pro | `068010` | equalizer: 1 Bold | PairFree `devices.json` L9592 to L9609 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Free4 | `068C10` | noise control: off `01`, transparency `04`, auto `80`, low `40`, medium `20`, high `10`, adaptive `00 08` | PairFree `devices.json` L10093 to L10141 | owner's record: Enco-Free4-Control-for-macOS `docs/Protocol_Notes.md` L8 |
| OPPO Enco Air5s | `06C810` | noise control: off `01`, transparency `04`, auto `80`, low `40`, high `10` | PairFree `devices.json` L13126 to L13165 | owner's record: HeadBridge `docs/OppoRFCOMM.md` L106 to L122 |
| OPPO Enco Air4 | `069010` | noise control: noise cancelling `01`, off `02`, transparency `04` | PairFree `devices.json` L10369 to L10385 | owner's record: realme_buds_watch_controller `docs/RELEASE_NOTES_v1.2.2.md` L29 |
| realme Buds Air 5 | `062012` | `1A` wind noise reduction | PairFree `realme.json` L1561 to L1567 | owner's record: budtune `docs/protocol.md` L80 |
| realme Buds Air 5 | `062012` | `09` vocal enhancement | PairFree `realme.json` L1561 to L1567 | owner's record: budtune `docs/protocol.md` L79 |
| realme Buds Air 5 | `062012` | `08` auto answer | PairFree `realme.json` L1561 to L1567 | owner's record: budtune `docs/protocol.md` L78 |
| realme Buds Air 5 Pro | `061C12` | `06` game mode | PairFree `realme.json` L1856 to L1859 | owner's record: Realme-Web-Control `src/components/SystemFeaturesCard.tsx` L13 |
| realme Buds Air 5 Pro | `061C12` | `0B` hearing profile | PairFree `realme.json` L1843 to L1853 | owner's record: Realme-Web-Control `src/components/SystemFeaturesCard.tsx` L14 |
| realme Buds Air 5 Pro | `061C12` | `1B` 3D audio | PairFree `realme.json` L1843 to L1853 | owner's record: Realme-Web-Control `src/components/SystemFeaturesCard.tsx` L15 |
| realme Buds Air 5 Pro | `061C12` | `04` in-ear detection | PairFree `realme.json` L1843 to L1853 | owner's record: Realme-Web-Control `src/components/SystemFeaturesCard.tsx` L16 |
| realme Buds Air 5 Pro | `061C12` | `09` vocal enhancement | PairFree `realme.json` L1843 to L1853 | owner's record: Realme-Web-Control `src/components/DynamicBassCard.tsx` L46 |
| realme Buds Air 5 Pro | `061C12` | `1A` wind noise reduction | PairFree `realme.json` L1843 to L1853 | owner's record: Realme-Web-Control `src/components/DynamicBassCard.tsx` L47 |
| realme Buds T310 | `063C12` | `09` vocal enhancement | PairFree `realme.json` L7344 to L7350 | owner's record: sammy-buds-ai `test-runs/2026-12-15_campaign-1/REPORT.md` L72 |
| realme Buds T310 | `063C12` | `1D` dynamic bass | PairFree `realme.json` L7356 | owner's record: sammy-buds-ai `test-runs/2026-12-15_campaign-1/REPORT.md` L75 |
| OnePlus Nord Buds 3 | `065014` | `1D` dynamic bass | PairFree `devices.json` L5833 to L5837 | owner's record: Mybuds `PROTOCOL.md` L14 |
| OPPO Enco Free4 | `068C10` | `04` in-ear detection | PairFree `devices.json` L10347 to L10353 | owner's record: Enco-Free4-Control-for-macOS `docs/Feature_Status.md` L20 |
| OPPO Enco Free4 | `068C10` | `06` game mode | PairFree `devices.json` L10335 to L10346 | owner's record: Enco-Free4-Control-for-macOS `docs/Feature_Status.md` L24 |
| OPPO Enco Free4 Dynaudio | `06C010` | `04` in-ear detection | PairFree `devices.json` L12837 to L12843 | owner's record: oppo-enco-controller `docs/VERIFIED.md` L76 |
| OPPO Enco Free4 Dynaudio | `06C010` | `06` game mode | PairFree `devices.json` L12825 to L12836 | owner's record: oppo-enco-controller `docs/VERIFIED.md` L78 |
| OPPO Enco Free4 Dynaudio | `06C010` | `0B` hearing profile | PairFree `devices.json` L12837 to L12843 | owner's record: oppo-enco-controller `docs/VERIFIED.md` L79 |
| OPPO Enco Free4 Dynaudio | `06C010` | `11` dual connection | PairFree `devices.json` L12837 to L12843 | owner's record: oppo-enco-controller `docs/VERIFIED.md` L80 |
| OPPO Enco Air5s | `06C810` | `04` in-ear detection | PairFree `devices.json` L13362 to L13369 | owner's record: HeadBridge `docs/OppoRFCOMM.md` L200 |
| OPPO Enco Air5s | `06C810` | `0B` hearing profile | PairFree `devices.json` L13362 to L13369 | owner's record: HeadBridge `docs/OppoRFCOMM.md` L200 |
| OPPO Enco Air5s | `06C810` | `11` dual connection | PairFree `devices.json` L13362 to L13369 | owner's record: HeadBridge `docs/OppoRFCOMM.md` L200 |
| OPPO Enco X2 | `063C10` | `06` game mode | PairFree `devices.json` L3772 to L3781 | owner's record: FlymeEars `README.md` L106 |
| realme Buds Air 3 | `060812` | `04` in-ear detection | PairFree `realme.json` L10879 to L10885 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 3 | `060812` | `0B` hearing profile | PairFree `realme.json` L10879 to L10885 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 3 | `060812` | `11` dual connection | PairFree `realme.json` L10879 to L10885 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 3 | `060812` | `06` game mode | PairFree `realme.json` L10887 to L10889 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 3 Neo | `061812` | `06` game mode | PairFree `realme.json` L11172 to L11174 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Buds 4 | `065414` | `0B` hearing profile | PairFree `devices.json` L6106 to L6113 | none needed; tried on a real pair by an owner, in another public project |
| OnePlus Buds 4 | `065414` | `11` dual connection | PairFree `devices.json` L6106 to L6113 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Wireless 5 ANC | `051412` | `11` dual connection | PairFree `realme.json` L7889 to L7896 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds T200 Lite | `065052` | `11` dual connection | PairFree `realme.json` L4975 to L4977 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds T200 Lite | `065052` | `06` game mode | PairFree `realme.json` L4978 to L4980 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco X3 | `067410` | `11` dual connection | PairFree `devices.json` L8610 to L8617 | owner's record: OppoPods-Next `…/virtual/x3-clip2-controls.tsv` L101 to L106 |
| OPPO Enco Clip2 | `06E010` | `11` dual connection | PairFree `devices.json` L13811 to L13817 | owner's record: OppoPods-Next `…/virtual/x3-clip2-controls.tsv` L446 to L452 |
| realme Buds Air Pro | `200006` | `06` game mode | PairFree `realme.json` L10683 to L10684 | none needed; tried on a real pair by an owner, in another public project |
| OPPO Enco Air | `061810` | gestures: double tap, triple tap, hold; functions `00`, `01`, `05`, `06`, `11`, `0B`, `0C`, each where the maker lists it for that gesture | PairFree `devices.json` L1165 to L1244 | program that lists the model: gadgetbridge-webhook `…/devices/oppo/OppoEncoAirCoordinator.java` L52 to L77 |
| OPPO Enco Air2 | `063410` | gestures: double tap, triple tap, hold; functions `00`, `01`, `05`, `06`, `11`, `0B`, `0C`, each where the maker lists it for that gesture | PairFree `devices.json` L3113 to L3181 | program that lists the model: gadgetbridge-webhook `…/devices/oppo/OppoEncoAir2Coordinator.java` L23 to L32 |
| realme Buds T100 | `060020` | gestures: double tap, triple tap; functions `00`, `01`, `05`, `06`, `0B`, `0C`, each where the maker lists it for that gesture | PairFree `realme.json` L11959 to L12199 | program that lists the model: gadgetbridge-webhook `…/devices/realme/RealmeBudsT100Coordinator.java` L49 to L72 |
| realme Buds T200 Lite | `065052` | gestures: double tap, triple tap; functions `00`, `01`, `05`, `06`, `0B`, `0C`, each where the maker lists it for that gesture | PairFree `realme.json` L4982 to L5222 | none needed; tried on a real pair by an owner, in another public project |
| realme Buds Air 5 Pro | `061C12` | gestures: double tap, triple tap; functions `00`, `01`, `05`, `06`, each where the maker lists it for that gesture | PairFree `realme.json` L1863 to L2038 | owner's record: Realme-Web-Control `src/components/TouchControlsCard.tsx` L11 to L17 |
| OPPO Enco Free4 | `068C10` | gestures: single tap, double tap, triple tap; functions `00`, `01`, `05`, `06`, each where the maker lists it for that gesture | PairFree `devices.json` L10169 to L10334 | owner's record: Enco-Free4-Control-for-macOS `docs/Feature_Status.md` L18 |

Projects, commits and licences (facts only, no code was copied):

- 1215chen/realme_buds_watch_controller `188523b`: MIT
- biu-ykxl/oppo-enco-controller `4cfd976`: GPL-3.0
- cnnceart/FlymeEars `c10d596`: GPL-3.0-only
- DuGanTaDa/Realme-Web-Control `83f8914`: MIT
- Galaxy1108/gadgetbridge-webhook `05de261`: AGPL-3.0-or-later (a copy of Gadgetbridge)
- GazzasaurusRex/oneplus-buds-omarchy `b85229d`: MIT
- herenickname/HeadBridge `8b38a1d`: MIT
- Omega-Destroyer/PairFree `629c134`: GPL-3.0
- pnagasaisamith/sammy-buds-ai `8d16c0d`: MIT
- swift-lee/heymelody-windows `47e6274`: Apache-2.0
- TheMridul/LeyMelody `4f88c54`: GPL-3.0
- rorcoder999/budtune `3c1c12f`: no licence file
- Vignesh150606/Mybuds `b3ee419`: no licence file
- Xocks/Enco-Free4-Control-for-macOS `0a665dc`: GPL-3.0
- yoejian233-byte/OppoPods-Next `e778730`: GPL-3.0
- Zeno-cc/OPPO-Earbuds-Mac-Controller `ba6917b`: MIT

Notes on single rows:

- **Names.** "Nature Balance" is Balanced here, "Clear vocals" and "Pure vocals" are Vocal, and realme's "Bass Boost" is Deep bass, as on the rows
  that had them. Every other preset has the maker's name.
- **OPPO Enco Air4.** The second project took its table from another project; what counts is that its user tried the three modes again on a real pair. The bytes
  are in its `DeviceProfile.kt` L47 to L51.
- **realme Buds Air 5.** The record is the maker's app talking to a real pair, which answered each change with `00`. Auto answer was on for some
  seconds only, so no read in the record shows it on; every read lists the switch, as off (`docs/protocol-vectors/air5-realmelink-capture1.jsonl`).
  The private notes say that the earbuds never report it (PN-OPPO-145): this pair does. In the record realme Link also turns auto answer off when
  in-ear detection is turned off; this app does not.
- **realme Buds Air 5 Pro.** The project was made on a real pair and marks the equalizer, dynamic bass, feature switches and touch controls as working
  (`README.md` L1509 to L1516). It gives `0B`, `0C` and `11` other meanings than the maker's data does, so those gesture functions stay out. Its author also read the maker's app, so the numbers may have one origin; that they work on the real pair
  is the author's own record.
- **realme Buds T310, dynamic bass.** The maker's data has the bass page with three bands (`"bass": "bands3"`), and its protocol calls switch 29 (`1D`)
  bass (PairFree `PROTOCOL.md` L253); it does not list 29 among the switches of the model. The owner's record shows it written on and off and read back.
- **OPPO Enco Free4 Dynaudio.** Only "on" was written for the four switches, and each was answered with `00`.
- **OPPO Enco Clip2 and X3.** The frames were recorded from real pairs. The bitmap of the Clip2 there lists 3D audio by type (bit 47), so `1B` stays closed.
- **realme Buds Air Pro and T200 Lite.** Their bitmaps end early (`FF FF`, seen on a real pair by an owner, in another public project; `BF 5C C0 20 45 00`, onlymash/WaveTune `f3294d2` `docs/api/OPPO_BLUETOOTH_API.md` L201 to
  L208, GPL-3.0), so they are on `GAME_SHORT_BITMAP`. The T200 Lite's game mode is also in wergio/GameModeTray `8aa44d5` `profiles/realme-buds-t200-lite.json`, with its answers.
- **OPPO Enco Buds2.** Real pairs answer the question for their product id with `060C12`, the realme Buds Q2s' id (JASSIJAWA/oppo-enco-buds2-windows-dashboard `345bf5c` `opov1_client.py` L41). With that id and the exact Bluetooth name "OPPO Enco Buds2" they are
  read as the Enco Buds2; a renamed pair is still read as the Q2s. Its bitmap is four bytes long (`9B 2C 50 80`), so it is on `GAME_SHORT_BITMAP`.
- **realme Buds Air 3 and Air 3 Neo** had no settings here. Their rows now have what the maker's data lists; wind noise reduction of the Air 3 is
  read, with one source; its noise control is in "Opened by the maker's own list".

### What stays closed, and why

| Model | Setting | Why |
| :--- | :--- | :--- |
| OPPO Enco X2 `063C10` | dual connection | two sources agree, but turning it on restarted a real pair (FlymeEars `README.md` L147) |
| OPPO Enco Free4 `068C10` | dual connection | the maker's list has it, but an owner only wrote the value it already had (Enco-Free4-Control-for-macOS `0a665dc` `docs/Feature_Status.md` L21) and it restarted the sister model Enco X2: closed until somebody shows it on a real pair |
| OPPO Enco Free4, Free4 Dynaudio | 3D audio | it dropped the link of a real Free4 Dynaudio (oppo-enco-controller `docs/VERIFIED.md` L83) |
| OPPO Enco Air5s, Clip2 | 3D audio, game mode of the Air5s | they switch it with `0422` and `0423`, which are not sent |
| realme Buds Air6 `063412` | dual connection | an owner's test and Gadgetbridge name it, but the maker's data does not list it |
| realme Buds Air 5 | dynamic bass | the maker's data does not list switch `1D` for the model |
| OPPO, OnePlus: the 16 models with `controlAutoVolumeSupport` in HeyMelody's list | automatic volume (switch `1C`) | no real pair is known that has it: a real Enco X4 (firmware 116) answers a read of `1C` with an empty list and does not set bit 45 of its command bitmap, without which HeyMelody hides the row (swift-lee/heymelody-windows `47e6274` `docs/research/auto-volume.md`, Apache-2.0, a reading of HeyMelody 17.6.5); its users say the same of the Enco Free4 and X3; a real Buds 4 leaves it out of its answer, and it is not in the firmware of the Buds 4, Buds 3 and Buds Pro 3 (TheMridul/LeyMelody `4f88c54` `reference/docs/OPPO-PROTOCOL.md` L913 to L916 and L1118, GPL-3.0) |
| OPPO, OnePlus: the 26 models with `promptVolume` in HeyMelody's list | voice prompt volume (`0427`, read `0130`) | each write plays a prompt in the ear (LeyMelody `4f88c54`, the same file, L978, marked as a recording): sounds in the ear are never sent without the owner's yes |
| realme Buds T500 Pro `066452` | dynamic bass | an owner's program offers `1D` (codeRisshi25/realme-t500-control `01be41e` `app.js` L49), but no record shows a real pair taking the change |
| OPPO Enco Free2; OnePlus Buds Pro 2, Pro 2R | game mode | their owners say that it does not work, which beats the maker's list |
| OPPO Enco X4 | gestures | its owner says that they do not work yet, which beats the maker's list |
| OnePlus and OPPO models but those in "Changed only where the link's bitmap settles it" | 3D audio | HeyMelody writes `0422` for it, which is not sent |
| OnePlus Nord Buds, Buds N | game mode | the maker's list does not have it for them |
| realme Buds Wireless 6 Neo, 6, 6 ANC, N1, T500 Pro Harry Potter Edition, TechLife Buds T500 Pro | dynamic bass | the list has a bass page for them and not switch 29 |
| OnePlus Bullets Wireless Z3 | gestures | the list does not say which side byte a neckband takes |
| every model | high-res audio | it drops the link or is refused |
| every model not on the list before | find my earbuds | a sound in the ear; no model was added |
| models without data in any list, DIZO included | every setting | no source |

## Opened by the maker's own list

Read 2026-12-25, under the owner's rule of that day (`docs/engineering-rules.md` H2): one official source is enough. The kind of every source here
is **official**: the maker's own app lists the setting for the model. Rows: `official()` in `guard/official.rs`, each with the app, the place in it
and the pinned public reading (`wire::Basis`). Its tests type every byte out from the list and compare it with what the encoder
writes; an entry without an app, a place or a pinned reading fails. **As far as we know, nobody has tried any of these on the model**, and the app and
`dcx status` say so, in other words than for what an owner confirmed.

- **HeyMelody** (OnePlus and OPPO): its bundled model list, the data file itself. "whitelist" is `melody-core/src/main/assets/heymelody_app_whitelist.json` in
  yoejian233-byte/OppoPods-Next `e778730` (GPL-3.0), each model's `function.noiseReductionMode` and `function.equalizerMode`. The English names of the presets are from
  Omega-Destroyer/PairFree `629c134` (GPL-3.0) `data/oneplus/devices.json`, read from HeyMelody 117.6.6.
- **realme Link 5.8.811.2814** (realme): `assets/headsetRusConfig/` and, for older models, `HeadsetLocalRusConfigManager`, as PairFree `629c134`
  `data/oneplus/realme.json` and `docs/oneplus/PROTOCOL.md` L235 to L262 have them, with the classes named.
- **The commands.** `0404 01 01 <1 << protocolIndex>` and `0406 <protocolIndex>`: PairFree `docs/oneplus/PROTOCOL.md` L113, L115 and L122 to L128 (HeyMelody),
  L248 and L250 (realme Link: `TLHeadsetConnectionImp`, `O5` and `T5`). The same frames are recorded from real pairs of sister models.
- **Copies compared.** HeyMelody's list as twelve public projects have it: 1812z/OppoPods, 3295074384/OppoPodsWindows, GalileoNio/OPods-for-Mac, Kyocius/CurryPods,
  SleepyEr1c/OPPO-Pods-Connect, chiragverma11/melodyctl, pzcn/OPods, swift-lee/heymelody-windows, wudongsen937-cell/enco-x4-downgrade-toolkit,
  xiaozhangup/Kashishu and both files of OppoPods-Next, and PairFree's reading. realme Link's: PairFree, TheMridul/LeyMelody and
  shivang-sharma-dev/AeroBuds. For every row below, each copy that has the setting has the same numbers. Where copies differ the setting is closed (the second table).
- **On the link.** The earbuds must answer the read first (`010C`, `010F`). Where they send their list of commands and it leaves the change out (bit 8
  for noise control, bit 10 for the equalizer; PairFree `docs/oneplus/CAPABILITIES.md` L15 and L17), nothing is sent.
- **Not offered:** transparency with voices, adaptive noise cancelling with its own levels, and presets that need a firmware version.

| Model | Id | Noise control | Equalizer | Where |
| :--- | :--- | :--- | :--- | :--- |
| OnePlus Buds Ace | `062814` |  | 0 Balanced, 1 Bass, 2 Bold | whitelist L9264 to L9277 |
| OnePlus Buds Clip | `06E410` |  | 3 Vibrant, 4 Dynaudio featured | whitelist L7568 to L7593 |
| OnePlus Buds Pro 2R | `063414` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` |  | whitelist L7994 to L8037 |
| realme Buds Air8 Pro | `066C12` |  | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L3895 to L3925 |
| realme Buds T500 | `067052` | off `01`, transparency `02`, noise cancelling `08` |  | PairFree `realme.json` L917 to L933 |
| OnePlus Buds Pro | `060C14` | smart `10`, light `04` |  | whitelist L8282 to L8303 |
| OnePlus Nord Buds | `061414` |  | 0 Balanced, 1 Bass, 2 Clear Vocals, 3 Bold | whitelist L10403 to L10420 |
| OnePlus Buds N | `061814` |  | 0 Balanced, 1 Bass, 2 Clear Vocals, 3 Bold | PairFree `devices.json` L1257 to L1287 |
| OnePlus Nord Buds CE | `061C14` |  | 0 Balanced, 1 Bass, 2 Clear Vocals, 3 Gentle | whitelist L10659 to L10676 |
| OnePlus Buds Pro 2（轻享版） | `063014` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` | 0 Balanced, 1 Bass, 2 Clear Vocals, 3 Bold | whitelist L8151 to L8194 and L8195 to L8216 |
| OnePlus Buds V | `064814` |  | 0 Balanced, 1 Bold, 2 Bass | whitelist L10296 to L10309 |
| OnePlus Buds Ace 2 | `064C14` | off `02`, transparency `04`, noise cancelling `01` | 3 Balanced, 4 Clear Vocals, 5 Bass | whitelist L8979 to L8992 and L8993 to L9006 |
| OnePlus Open Buds | `065C14` |  | 0 Default, 1 Vibrant, 2 Pure vocals | whitelist L7712 to L7728 |
| OnePlus Buds 3V | `066054` |  | 0 Balanced, 1 Bass, 2 Clear Vocals | whitelist L10209 to L10222 |
| OnePlus Buds Ace 3 | `066414` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` | 0 Balanced, 1 Bass, 2 Clear Vocals | whitelist L8816 to L8859 and L8860 to L8873 |
| OnePlus Flow Buds | `067414` | off `01`, transparency `04`, smart `80`, light `40`, strong `10` | 0 Balanced, 1 Bass, 2 Clear Vocals | whitelist L6853 to L6894 and L6895 to L6908 |
| OPPO Enco M33 | `050C10` | off `02`, transparency `04`, noise cancelling `01` | 0 Nature Balance, 1 Bass boost, 2 Bold, 3 Clear vocals | whitelist L6647 to L6660 and L6661 to L6678 |
| OPPO Enco R | `063010` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals, 3 Gentle | whitelist L5816 to L5833 |
| OPPO Enco Air2 | `063410` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4776 to L4789 |
| OPPO Enco Free2i | `064010` | off `02`, transparency `04`, noise cancelling `01` | 0 Classic, 1 Dynamic bass, 2 Clear vocals, 3 Clear | whitelist L2723 to L2741 and L2742 to L2759 |
| OPPO Enco Air2i | `064410` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L5029 to L5042 |
| OPPO Enco Air3 | `064C10` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4361 to L4374 |
| OPPO Enco R Pro | `065010` | off `02`, transparency `04`, noise cancelling `01` | 0 Reno Featured (Dawn), 1 Bass boost, 2 Clear vocals | whitelist L5651 to L5669 and L5670 to L5683 |
| OPPO Enco R2 | `065810` |  | 0 Reno Featured (Sunrise Glow), 1 Bass boost, 2 Clear vocals | whitelist L5747 to L5760 |
| OPPO Enco X3i | `066810` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L1978 to L2021 and L2022 to L2035 |
| OPPO Enco Air2（新声版） | `066C10` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4682 to L4695 |
| OPPO Enco Air3s | `067810` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4513 to L4526 |
| OPPO Enco Air4 Pro | `067C10` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L3790 to L3833 and L3834 to L3847 |
| OPPO Enco R3 | `068410` |  | 0 Reno Featured (Purple Galaxy), 1 Bass boost, 2 Clear vocals | whitelist L5575 to L5588 |
| OPPO Enco Air 3i | `068810` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4961 to L4974 |
| OPPO Enco Air4 | `069010` |  | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L4149 to L4162 |
| OPPO Enco Air4i | `069850` |  | 0 Nature Balance, 1 Clear vocals, 2 Bass boost | whitelist L4893 to L4906 |
| OPPO Enco R3 Pro | `069C10` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10` | 0 Galactic Monologue, 1 Bass boost, 2 Clear vocals | whitelist L5457 to L5500 and L5501 to L5514 |
| OPPO Enco Buds3 Pro+ | `06A010` | off `02`, transparency `04`, noise cancelling `01` | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L6137 to L6150 and L6151 to L6164 |
| OPPO Enco Buds3 | `06A450` |  | 0 Nature Balance, 1 Clear vocals, 2 Bass boost | whitelist L6449 to L6462 |
| OPPO Enco R4 | `06AC50` |  | 0 Nature Balance, 1 Clear vocals, 2 Bass boost | whitelist L5351 to L5364 |
| OPPO Enco Air4（新声版） | `06B050` |  | 0 Nature Balance, 1 Clear vocals, 2 Bass boost | whitelist L4036 to L4049 |
| OPPO Enco R5 | `06B450` |  | 0 Nature Balance, 1 Clear vocals, 2 Bass boost | whitelist L5234 to L5247 |
| OPPO Enco Clip | `06B810` |  | 0 Default, 1 Vibrant, 2 Pure vocals | whitelist L1663 to L1679 |
| OPPO Enco X3s | `06BC10` | off `01`, transparency `04`, smart `80`, light `40`, moderate `20`, strong `10`, adaptive `00 08` | 0 Ultimate sound, 1 Pure vocals, 2 Thundering bass, 3 Dynaudio featured | whitelist L1810 to L1857 and L1858 to L1876 |
| OPPO Enco Free4 Dynaudio | `06C010` |  | 0 Ultimate sound, 1 Pure vocals, 2 Thundering bass, 3 Dynaudio featured | whitelist L2380 to L2402 |
| OPPO Enco Air5s（星光版） | `06E810` | off `01`, transparency `04`, smart `80`, light `40`, strong `10` | 0 Ultimate sound, 1 Thundering bass, 2 Pure vocals | whitelist L3404 to L3445 and L3446 to L3459 |
| OPPO Enco Air4s | `06F010` | off `02`, transparency `04`, noise cancelling `01` | 0 Nature Balance, 1 Bass boost, 2 Clear vocals | whitelist L3930 to L3943 and L3944 to L3957 |
| OPPO Enco Buds3s | `06F450` |  | 0 Ultimate sound, 1 Thundering bass, 2 Pure vocals | whitelist L6039 to L6052 |
| realme Buds Wireless 3 Neo | `050C12` |  | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L7555 to L7585 |
| realme Buds Wireless 6 Neo | `051812` |  | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L8054 to L8084 |
| realme Buds Wireless 6 | `051C52` |  | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L15 to L45 |
| realme Buds Wireless 6 ANC | `052052` | off `01`, transparency `02`, smart `20`, light `04`, moderate `10`, strong `08` | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L209 to L242 and L244 to L274 |
| realme Buds Air 3 | `060812` | off `01`, transparency `02`, light `04`, strong `08` |  | PairFree `realme.json` L10834 to L10859 |
| realme Buds N1 Pro | `063812` | off `01`, transparency `02`, smart `20`, light `04`, moderate `10`, strong `08` | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L8520 to L8553 and L8555 to L8585 |
| realme Buds N1 | `064012` | off `01`, transparency `02`, light `04`, moderate `10`, strong `08` | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L8248 to L8277 and L8279 to L8309 |
| realme TechLife Buds | `066012` |  | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L440 to L470 |
| realme Buds T500 Pro Harry Potter Edition | `067452` | off `01`, transparency `02`, smart `20`, light `04`, moderate `10`, strong `08` | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L5547 to L5580 and L5582 to L5612 |
| realme TechLife Buds T500 Pro | `067852` | off `01`, transparency `02`, smart `20`, light `04`, moderate `10`, strong `08` | 0 Nature Balance, 1 Bass Boost, 2 Clear Vocals, 3 Clear Bass | PairFree `realme.json` L1186 to L1219 and L1221 to L1251 |

### Switches

Auto answer since 2026-12-29: it reads "not reported", and no change goes out, where a pair leaves it out of its answer.
Since 2026-12-26. Rows: `guard/official/switches.rs`. `0403 <id> <0|1>`, each read back. HeyMelody's flags and their ids: PairFree
`docs/oneplus/CATALOG_MAPPING.md` L15 and L36 to L43 (`PollCommandManager`, `setSwitchFeature`); the flags of every raw copy that has them agree.
realme Link's ids: `PROTOCOL.md` L253. Game mode, dual connection and the hearing profile go out only on a link that lists switch changes (bit 7), game
mode also only with bits 41 and 49 clear; every other switch not where the earbuds' list leaves the command out. Where only the maker's list opens dual connection, the page and `dcx status` say before a change that the
earbuds may disconnect for a moment (`dc_api::oppo::settings_not_tried`).

| Model | Id | Switches | Where |
| :--- | :--- | :--- | :--- |
| OnePlus Nord Buds 4 | `067014` | `1D` dynamic bass | PairFree `devices.json` L8312 to L8331 |
| OnePlus Buds Pro 2 | `062014` | `04` in-ear detection, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L1948 to L1966 |
| OnePlus Buds 3 | `063C14` | `1D` dynamic bass | PairFree `devices.json` L4006 to L4026 |
| OnePlus Buds Ace | `062814` | `1D` dynamic bass | PairFree `devices.json` L2559 to L2566 |
| OnePlus Buds Pro 4 | `067814` | `1D` dynamic bass | PairFree `devices.json` L9317 to L9347 |
| OnePlus Buds Pro 2R | `063414` | `04` in-ear detection, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L3383 to L3401 |
| OnePlus BulletsWireless Z2 ANC | `050C14` | `1D` dynamic bass | PairFree `devices.json` L229 to L235 |
| OnePlus Bullets Wireless Z3 | `051014` | `1D` dynamic bass | PairFree `devices.json` L348 to L357 |
| OnePlus Nord Buds 2 | `062414` | `1D` dynamic bass | PairFree `devices.json` L2262 to L2269 |
| OPPO Enco Air2 Pro | `063810` | `06` game mode | PairFree `devices.json` L3550 to L3557 |
| OPPO Enco Air5 Pro | `06C410` | `04` in-ear detection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L13087 to L13108 |
| OPPO Enco Buds2 Pro | `068010` | `06` game mode | PairFree `devices.json` L9734 to L9737 |
| OPPO Enco Free3 | `066010` | `11` dual connection | PairFree `devices.json` L6836 to L6854 |
| OPPO Enco X4 | `06EC10` | `1D` dynamic bass | PairFree `devices.json` L14555 to L14585 |
| realme Buds Air 3S | `061012` | `06` game mode | PairFree `realme.json` L2089 to L2095 |
| realme Buds Air 5 Pro | `061C12` | `11` dual connection, `08` auto answer | PairFree `realme.json` L1843 to L1859 |
| realme Buds Air6 | `063412` | `09` vocal enhancement, `08` auto answer | PairFree `realme.json` L2421 to L2432 |
| realme Buds Air6 Pro | `063012` | `09` vocal enhancement, `08` auto answer | PairFree `realme.json` L2706 to L2722 |
| realme Buds Air8 Pro | `066C12` | `1A` wind noise reduction, `09` vocal enhancement, `08` auto answer | PairFree `realme.json` L3926 to L3942 |
| realme Buds Clip | `065C12` | `06` game mode, `11` dual connection | PairFree `realme.json` L4205 to L4213 |
| realme Buds T500 | `067052` | `11` dual connection, `1B` 3D audio | PairFree `realme.json` L966 to L974 |
| realme Buds T500 Pro | `066452` | `09` vocal enhancement, `08` auto answer | PairFree `realme.json` L5304 to L5317 |
| OnePlus Buds Pro | `060C14` | `04` in-ear detection, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L671 to L682 |
| OnePlus Nord Buds CE | `061C14` | `06` game mode | PairFree `devices.json` L1588 to L1590 |
| OnePlus Buds Pro 2（轻享版） | `063014` | `04` in-ear detection, `06` game mode, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L3065 to L3083 |
| OnePlus Buds V | `064814` | `06` game mode | PairFree `devices.json` L5130 to L5133 |
| OnePlus Buds Ace 2 | `064C14` | `06` game mode, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L5463 to L5478 |
| OnePlus Buds 3V | `066054` | `11` dual connection | PairFree `devices.json` L7036 to L7047 |
| OnePlus Buds Ace 3 | `066414` | `04` in-ear detection, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L7280 to L7301 |
| OnePlus Flow Buds | `067414` | `04` in-ear detection, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L8852 to L8873 |
| OPPO Enco M33 | `050C10` | `1D` dynamic bass | PairFree `devices.json` L112 to L118 |
| OPPO Enco W51 | `060C10` | `04` in-ear detection | PairFree `devices.json` L551 to L557 |
| OPPO Enco Play | `061C10` | `09` vocal enhancement | PairFree `devices.json` L1470 to L1475 |
| OPPO Enco X2 | `063C10` | `04` in-ear detection, `0B` hearing profile | PairFree `devices.json` L3772 to L3788 |
| OPPO Enco Free2i | `064010` | `04` in-ear detection, `06` game mode, `11` dual connection | PairFree `devices.json` L4175 to L4184 |
| OPPO Enco Air2i | `064410` | `06` game mode | PairFree `devices.json` L4595 to L4597 |
| OPPO Enco Air3 | `064C10` | `06` game mode, `11` dual connection | PairFree `devices.json` L5263 to L5274 |
| OPPO Enco R Pro | `065010` | `04` in-ear detection, `06` game mode | PairFree `devices.json` L5626 to L5633 |
| OPPO Enco R2 | `065810` | `06` game mode, `11` dual connection | PairFree `devices.json` L6249 to L6260 |
| OPPO Enco X3i | `066810` | `04` in-ear detection, `06` game mode, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L7514 to L7534 |
| OPPO Enco Air2（新声版） | `066C10` | `06` game mode | PairFree `devices.json` L7933 to L7939 |
| OPPO Enco X3 | `067410` | `04` in-ear detection, `0B` hearing profile | PairFree `devices.json` L8596 to L8617 |
| OPPO Enco Air3s | `067810` | `06` game mode, `11` dual connection | PairFree `devices.json` L9008 to L9019 |
| OPPO Enco Air4 Pro | `067C10` | `04` in-ear detection, `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L9560 to L9577 |
| OPPO Enco R3 | `068410` | `06` game mode | PairFree `devices.json` L9867 to L9873 |
| OPPO Enco Air 3i | `068810` | `06` game mode | PairFree `devices.json` L10042 to L10044 |
| OPPO Enco Free4 | `068C10` | `0B` hearing profile | PairFree `devices.json` L10335 to L10353 |
| OPPO Enco Air4 | `069010` | `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L10539 to L10552 |
| OPPO Enco Air4i | `069850` | `11` dual connection | PairFree `devices.json` L10732 to L10743 |
| OPPO Enco R3 Pro | `069C10` | `04` in-ear detection, `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L10954 to L10971 |
| OPPO Enco Buds3 Pro+ | `06A010` | `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L11153 to L11166 |
| OPPO Enco Buds3 | `06A450` | `06` game mode, `11` dual connection | PairFree `devices.json` L11337 to L11348 |
| OPPO Enco R4 | `06AC50` | `11` dual connection | PairFree `devices.json` L11725 to L11736 |
| OPPO Enco Air4（新声版） | `06B050` | `06` game mode, `11` dual connection | PairFree `devices.json` L11910 to L11921 |
| OPPO Enco R5 | `06B450` | `06` game mode, `11` dual connection | PairFree `devices.json` L12096 to L12107 |
| OPPO Enco Clip | `06B810` | `04` in-ear detection, `06` game mode, `11` dual connection | PairFree `devices.json` L12269 to L12284 |
| OPPO Enco X3s | `06BC10` | `04` in-ear detection, `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L12545 to L12563 |
| OPPO Enco Air5s | `06C810` | `1D` dynamic bass | PairFree `devices.json` L13348 to L13369 |
| OPPO Enco Clip2 | `06E010` | `04` in-ear detection, `06` game mode | PairFree `devices.json` L13800 to L13817 |
| OPPO Enco Air5s（星光版） | `06E810` | `04` in-ear detection, `11` dual connection, `1D` dynamic bass, `0B` hearing profile | PairFree `devices.json` L14231 to L14252 |
| OPPO Enco Air4s | `06F010` | `06` game mode, `11` dual connection, `0B` hearing profile | PairFree `devices.json` L14771 to L14784 |
| OPPO Enco Buds3s | `06F450` | `06` game mode, `11` dual connection | PairFree `devices.json` L14964 to L14975 |
| realme Buds Wireless 3 Neo | `050C12` | `06` game mode, `11` dual connection, `08` auto answer | PairFree `realme.json` L7586 to L7593 |
| realme Buds Wireless 6 Neo | `051812` | `06` game mode, `11` dual connection, `1B` 3D audio, `08` auto answer | PairFree `realme.json` L8085 to L8094 |
| realme Buds Wireless 6 | `051C52` | `06` game mode, `11` dual connection, `1B` 3D audio, `08` auto answer | PairFree `realme.json` L46 to L55 |
| realme Buds Wireless 6 ANC | `052052` | `06` game mode, `11` dual connection, `1A` wind noise reduction, `09` vocal enhancement, `1B` 3D audio, `08` auto answer | PairFree `realme.json` L275 to L285 |
| realme Buds Air 3 | `060812` | `1A` wind noise reduction, `08` auto answer | PairFree `realme.json` L10879 to L10889 |
| realme Buds N1 Pro | `063812` | `04` in-ear detection, `06` game mode, `1A` wind noise reduction, `09` vocal enhancement, `08` auto answer | PairFree `realme.json` L8586 to L8597 |
| realme Buds N1 | `064012` | `06` game mode, `11` dual connection, `1A` wind noise reduction, `09` vocal enhancement, `1B` 3D audio | PairFree `realme.json` L8310 to L8320 |
| realme TechLife Buds | `066012` | `06` game mode, `11` dual connection, `1B` 3D audio | PairFree `realme.json` L471 to L479 |
| realme Buds T500 Pro Harry Potter Edition | `067452` | `04` in-ear detection, `06` game mode, `11` dual connection, `1A` wind noise reduction, `09` vocal enhancement, `1B` 3D audio, `08` auto answer | PairFree `realme.json` L5613 to L5626 |
| realme TechLife Buds T500 Pro | `067852` | `04` in-ear detection, `06` game mode, `11` dual connection, `1A` wind noise reduction, `09` vocal enhancement, `1B` 3D audio, `08` auto answer | PairFree `realme.json` L1252 to L1265 |

### Gestures

Since 2026-12-26. Rows: `guard/official/gestures.rs`. `0401` with one gesture of one bud, only on a link that lists gesture changes (bit 3), each read back.
The functions a gesture has in the list, and their numbers: `CATALOG_MAPPING.md` L19 to L33 (`Ha.a`, `N.e`). Left out: the voice assistant and
switching devices (disputed numbers), and a gesture with one function left, since what it did before could not be put back (Enco Free double tap, Enco W51 and Buds Pro
triple tap). Our own menus of these models agree with the list for every gesture here.

| Model | Id | Gestures and functions | Where |
| :--- | :--- | :--- | :--- |
| OnePlus Buds | `060414` | double tap `01`, `05` | PairFree `devices.json` L412 to L438 |
| OnePlus Buds Z | `060814` | double tap `01`, `05` | PairFree `devices.json` L460 to L486 |
| OPPO Enco W51 | `060C10` | double tap `00`, `01`, `05`, `06` | PairFree `devices.json` L499 to L550 |
| OnePlus Nord Buds | `061414` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `05`, `06` | PairFree `devices.json` L1063 to L1152 |
| OnePlus Buds N | `061814` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `05`, `06` | PairFree `devices.json` L1288 to L1377 |
| OPPO Enco Play | `061C10` | double tap `00`, `01`, `05`, `06`; triple tap `00`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L1390 to L1469 |
| OnePlus Nord Buds CE | `061C14` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L1507 to L1587 |
| OnePlus Buds Pro 2 | `062014` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L1834 to L1947 |
| OPPO Enco Air Lite | `062810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L2279 to L2371 |
| OnePlus Buds Ace | `062814` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L2428 to L2558 |
| OPPO Enco R | `063010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L2762 to L2863 |
| OnePlus Buds Pro 2（轻享版） | `063014` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L2951 to L3064 |
| realme Buds N1 Pro | `063812` | double tap `00`, `01`, `06`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11`; hold `00`, `08`, `11` | PairFree `realme.json` L8601 to L8784 |
| OPPO Enco X2 | `063C10` | single tap `00`, `01`, `05`, `06`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `01`, `05`, `06` | PairFree `devices.json` L3633 to L3771 |
| OPPO Enco Free2i | `064010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `11` | PairFree `devices.json` L4082 to L4174 |
| realme Buds N1 | `064012` | double tap `00`, `01`, `06`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11`; hold `00`, `08`, `11` | PairFree `realme.json` L8324 to L8499 |
| OPPO Enco Air2i | `064410` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L4493 to L4594 |
| OnePlus Buds V | `064814` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L5006 to L5129 |
| OPPO Enco Air3 | `064C10` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L5161 to L5262 |
| OnePlus Buds Ace 2 | `064C14` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L5328 to L5462 |
| OPPO Enco R Pro | `065010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`; triple tap `00`, `11` | PairFree `devices.json` L5529 to L5625 |
| OPPO Enco R2 | `065810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L6147 to L6248 |
| realme TechLife Buds | `066012` | double tap `00`, `01`, `06`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11` | PairFree `realme.json` L481 to L606 |
| OnePlus Buds 3V | `066054` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L6894 to L7035 |
| OnePlus Buds Ace 3 | `066414` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L7137 to L7279 |
| OPPO Enco X3i | `066810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L7379 to L7513 |
| OPPO Enco Air2（新声版） | `066C10` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L7831 to L7932 |
| OPPO Enco X3 | `067410` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L8430 to L8595 |
| OnePlus Flow Buds | `067414` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L8701 to L8851 |
| realme Buds T500 Pro Harry Potter Edition | `067452` | double tap `00`, `01`, `06`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11`; hold `00`, `08`, `11` | PairFree `realme.json` L5630 to L5837 |
| OPPO Enco Air3s | `067810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L8906 to L9007 |
| realme TechLife Buds T500 Pro | `067852` | double tap `00`, `01`, `06`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11`; hold `00`, `08`, `11` | PairFree `realme.json` L1269 to L1476 |
| OPPO Enco Air4 Pro | `067C10` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L9425 to L9559 |
| OPPO Enco R3 | `068410` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L9765 to L9866 |
| OPPO Enco Air 3i | `068810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L9940 to L10041 |
| OPPO Enco Air4 | `069010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L10404 to L10538 |
| OPPO Enco Air4i | `069850` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L10590 to L10731 |
| OPPO Enco R3 Pro | `069C10` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L10819 to L10953 |
| OPPO Enco Buds3 Pro+ | `06A010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L11018 to L11152 |
| OPPO Enco Buds3 | `06A450` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L11195 to L11336 |
| OPPO Enco R4 | `06AC50` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L11583 to L11724 |
| OPPO Enco Air4（新声版） | `06B050` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L11768 to L11909 |
| OPPO Enco R5 | `06B450` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L11954 to L12095 |
| OPPO Enco Clip | `06B810` | double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11`; hold `00`, `0B`, `0C` | PairFree `devices.json` L12139 to L12268 |
| OPPO Enco X3s | `06BC10` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L12379 to L12544 |
| OPPO Enco Free4 Dynaudio | `06C010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L12659 to L12824 |
| OPPO Enco Air5s | `06C810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L13197 to L13347 |
| OPPO Enco Clip2 | `06E010` | double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `0B`, `0C`, `11` | PairFree `devices.json` L13669 to L13799 |
| OPPO Enco Air5s（星光版） | `06E810` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L14088 to L14230 |
| OPPO Enco Air4s | `06F010` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L14636 to L14770 |
| OPPO Enco Buds3s | `06F450` | single tap `00`, `01`; double tap `00`, `01`, `05`, `06`, `11`; triple tap `00`, `05`, `06`, `11` | PairFree `devices.json` L14822 to L14963 |

What the maker's list does not settle:

| Model | Setting | Why |
| :--- | :--- | :--- |
| OnePlus Nord Buds 2 `062414` | noise control | the program of an owner of a real pair has off and noise cancelling the other way round (himanshuxgit/NordBudsMacControl `6e40221` `Main.swift` L15 to L21), and a real pair counts for more |
| OPPO Enco X2 `063C10` | noise control | the list has two kinds of transparency under one, and on a real Enco X3 with the same tree the first number turned on the other kind |
| OPPO Enco X2 | equalizer | the copies differ: some have a fourth preset |
| OnePlus Buds Z2 `061014` | equalizer | the list has presets but not the flag that the model has an equalizer |
| OnePlus Open Buds `065C14`, OPPO Enco Clip `06B810` | the preset Bass, 3 | it is in a second list, for newer versions of the app, which one copy lacks for the Open Buds; it is read |
| realme Buds Air Pro `200006` | noise control | realme Link writes it with kind `02`, a real pair took kind `01` |
| realme Buds T01 `064412` | equalizer | two readings name its presets differently |
| realme Buds T110, T100, Air 3, Air 3 Neo, Q2s | equalizer | the same older list of realme Link ("Balanced", "Bass Boost+", "Bright") that is disputed for the T01 |
| realme Buds Wireless 2S `050412`, Wireless 2 Neo `C70A6D` | equalizer | which of two lists they have depends on the firmware (PairFree `PROTOCOL.md` L260) |
| realme Buds Wireless 3 `200005` | every setting | the id is not in the maker's list |

## Never sent

| Command | Why |
| :--- | :--- |
| `0107`, `0300` to `03FF` | firmware update |
| `0117`, `0125` | return identifiers, an account key |
| `0413` | the phone's state, which the maker's app sends after the dual connection switch: only the private notes give its bytes (PN-OPPO-419), and their own code calls it "meaning unknown"; PairFree `docs/oneplus/CAPABILITIES.md` L34 names the command (bit 27), not its bytes. BudsLink switches dual connection without it |
| `0405` | plays test sounds |
| `040B`, `0429` | disconnect or unpair devices |
| `040D`, `040E`, `0411`, `0412`, `0415` | scan the ears or change stored hearing data |
| `0418` | creates, saves (and selects) or deletes stored equalizers. One action, `02` on a saved curve, has its own encoder since 2027-01-01, by the owner's yes (section "Custom equalizer"); every other stays never sent |
| `041C` | binds the earbuds to an account |
| `041E` | the sources disagree about what it changes |
| `042C` | records sound |
| `0F00` to `0FFF` | vendor debug commands |

## Enco Buds and Enco Air5, newer owner reports

Read 2026-12-18 from the private clone's newer tag (PN-OPPO-425 to PN-OPPO-430).

- **Enco Buds `062410`.** Its owner's newer line names battery, low latency, gestures and find my earbuds (PN-OPPO-425;
  the older line named battery only, PN-OPPO-87). Gestures: the model is on `GESTURE_WRITES`, so a gesture is changed
  on a link whose bitmap lists bit 3; its table (`1:516 2:612 3:8705 4:536 12`, PN-OPPO-276) was already read. Low
  latency: **left out**. The only source for the push layout of this product id says the state is in byte 3
  (PN-OPPO-102, the newer tag keeps it); the push decoder reads byte 1, and a push would show a wrong value, with no
  second source to decode it by. The row keeps reading "not supported yet"; `gameConfirm` `read` (PN-OPPO-64) would
  confirm a write by reading it back, which does not help while the push is shown. Find my earbuds: **left out** (not
  supported on this model by this app); `FIND_WRITES` is unchanged.
- **Enco Air5 `06D810`, noise control.** The owner tested firmware `116.116.101` (PN-OPPO-426): SET and the `0x0204 03
  01 01` push use the same one-byte mask, Off `01`, Transparency `04`, Deep `10`, Medium `20`, Light `40`, Smart `80`.
  The row used the Buds 4 report bytes (Off `08`, Transparency `00 01`), which these buds do not send: an Off or
  Transparency push read as an invalid value. The row now has its own table (`NOISE_AIR5`): set and report bytes are the
  same. After Smart the buds also push `03 04 01 <mask>`, the strength Smart chose: skipped, as on the Air 7. The
  tree children of the Buds 4 style tree (Off slot 3, Transparency slot 8, PN-OPPO-62) predict the other bytes; the
  owner's test is an observation and wins, and it is the only one: no report of the old bytes on these buds is known.
- **Enco Air5, `28` and `37`.** The owner tested the game mode main switch `28` and Swift Pair `37` (PN-OPPO-427): each
  `0x0403 <id> <00|01>` is acknowledged `00`, the buds push `0x0503 01 <id> <value>`, and `0x010D 01 <id>` reads the
  written value back. This app has no setting for either id (the row's `features` never list them), so nothing is
  added: the replies' pairs for `28` and `37` are skipped as ids this app does not handle.

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **DIZO:** PairFree `data/oneplus/realme.json` (a reading of realme Link 5.8.811) has settings for the DIZO GoPods and Wireless, so "no settings known" is no longer true. Not built: the GoPods are listed on the plain serial service, which needs checking first. The GoPods D use another protocol that needs a key of the maker's.
- **DIZO Wireless, stays battery only (2027-01-02).** The coordinator allowed its equalizer preset, auto answer, game mode and touch controls if realme Link's own list names the model by product id `C7 0A6E` with that setting, and the earbuds' own answer confirms that id. The reading does not: PairFree `67877f47` `tools/import_realme_link.py` has "DIZO Wireless" in the app's older "Python" family by Bluetooth name alone, with no product id (the only id given in that family is the realme Buds Wireless 2 Neo's `C70A6D`), and says that the name picks the model. So none of the four is opened. Needed: a public reading that gives this model's product id with its settings, or a report from a real one.

# OPPO, OnePlus and Realme message audit

Every command the OPPO-family port sends, checked against a second source: the number, the payload and the values.
Written 2026-12-05. The lists are in `crates/dc-protocol/src/oppo/guard/lists.rs` (`SENT`, `SWITCHES`, `NEVER_SENT`,
`OFF`); that file is the authority and `oppo/guard/tests.rs` checks it.

**Result.** Thirteen commands are sent and seven switches changed, all with a second source. Two switches, every
setting of the Buds Wireless 3 and the dynamic bass of the Nord Buds 4 are read but not changed. Seventeen commands or ranges are never sent, and anything
else is refused. The owner has tested none of this.

## Sources

BudsLink is the first source: `opoBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were read
on 2026-12-05. Only names, numbers and single captured frames were taken, no code.

| Source | Commit | Licence | Used for |
| :--- | :--- | :--- | :--- |
| spizganed/QuickBuds, `docs/OPPO-PROTOCOL.md` | `3f8e25c` | GPL-3.0 | The second source of every number sent. Its author owns OnePlus Buds 4 |
| spizganed/QuickBuds, `app/src/main/assets/models.json`, `docs/MODELS.md`, `core/src/cmd.rs`, `core/src/msg.rs`, `core/src/oppo/types.rs`, `AncModes.kt`; read 2026-12-12 | `3f8e25c` | GPL-3.0 | The first source of the Nord Buds 4 and Nord Buds 4 Pro rows (section below) |
| utkarshhxd/realme-buds-control | `e095201` | MIT | Captured answers of Buds Air 8 (firmware 1.1.0.104) |
| Omega-Destroyer/PairFree | `46e760b` | GPL-3.0 | Noise control and equalizer values of the Buds 4 |
| hakimifr/realme-buds | `b8122f9` | GPL-3.0 | Captures of Buds Air 7 Pro |
| hrithikvish/OnePlusBuds4-ANC-Quick-Toggle | `0e50696` | none | Noise control values of the Buds 4 |
| OP22007/Sony-Sound-Studio | `c089ec8` | MIT | Bass level of the Buds 4 |
| Logs in BudsLink issues 85, 94, 95 and 112 and QuickBuds issue 9 | | | What real earbuds answer. In the BudsLink logs, BudsLink sent the requests |

## Sent

"Line" is the line in `OPPO-PROTOCOL.md` that gives the number.

| Command | Name | Line | Payload |
| :--- | :--- | :--- | :--- |
| `0100` | Handshake | L339 | none |
| `0103` | Product id | L342 | none |
| `0105` | Firmware version | L344 | none |
| `0106` | Battery | L345 | none |
| `010C` | Read noise control | L352 | `01 01` |
| `010D` | Read switches | L353 | a count, then the switches of the model |
| `010F` | Read the equalizer | L354 | none |
| `0124` | Read the bass level | L368 | none |
| `0205` | Subscribe | L397 | `03 01 02 03` |
| `0403` | Change a switch | L417 | the switch, then 0 or 1 |
| `0404` | Change noise control | L418 | `01 01`, then the bytes of a mode in the model table |
| `0406` | Select an equalizer preset | L420 | 0 to 3 |
| `041B` | Change the bass level | L439 | `FB 05`, then -5 to 5 |

Switches changed: in-ear detection `04` (L845), game mode `06` (L847), auto answer `08` (L849), vocal enhancement `09`
(L850), wind noise reduction `1A` (L859), spatial audio `1B` (L860) and dynamic bass `1D` (L862).

## What confirms a write

The earbuds acknowledge a write without the new value. The app then reads the setting, and reads it again a second
after an answer with another value. Only the wanted value, in an answer or a report, confirms the write. After 5 s it
is "not confirmed". A write is sent once.

| Earbuds | Evidence |
| :--- | :--- |
| Buds Air 7, 1.1.0.62 (BudsLink issues 85 and 94) | Noise control, equalizer and game mode changes are followed by a report of the new value. The next connection read the switches as they were set |
| Buds Air 7 Pro, 1.1.0.84 (QuickBuds issue 9) | Reading `06`, `09`, `1A` or `1B` after changing it gave the new value, many times. Game mode can show the old one for about a second |
| Buds Wireless 5 ANC, 1.1.0.63 (BudsLink issue 85) | Changes are reported only to other devices. The next connection read the changed values of `11` and `1A` |
| Buds Air 8, 1.1.0.104 (realme-buds-control) | Answers `010D` and acknowledges writes. No capture has a read-back after a write |
| Buds 4 (`OPPO-PROTOCOL.md`) | QuickBuds describes a noise control report and the read-backs |
| Nord Buds 4 (QuickBuds `MODELS.md`:35) | The owner's model test on Windows passed noise control, equalizer, 3D audio and wear detection. QuickBuds' test marks noise control and the equalizer from the log (an ANC event line, an `EQ: current=` line; `ModelTest.kt` `EVIDENCE` :149-155); 3D audio and wear detection are the owner's word. No frame of this model is published |
| Nord Buds 4 Pro (QuickBuds `MODELS.md`:36, `OPPO-PROTOCOL.md`:908-917) | As the Nord Buds 4, on Android and Windows. Its firmware answers a switch write with `01` when it lacks the switch and `02` when it refuses the change, and a `0x010D` read leaves out a switch it does not have (`[FIRMWARE]`). No frame of this model is published |

A refusal has a status: `0E` for noise control means that no earbud is worn, `01` for a switch that the earbuds do not
have it. The app shows that reason. `session/oppo/tests/confirm.rs` covers earbuds that only acknowledge, that repeat
old messages, that answer late and that send updates nobody asked for.

## Silence check

After 60 s without a message the app reads the switches once more (`010D`), and shows the earbuds as not responding if
nothing comes within 5 s (rule H6). Buds Air 7 Pro answered that request after 80 s and after 106 s of silence (the
logs in QuickBuds issue 9). No other model was recorded idle, so earbuds are shown as not responding only if they
answered an earlier such request since they connected. Until then quiet earbuds stay connected.

## Read but not changed

| What | Why |
| :--- | :--- |
| Every setting of the Buds Wireless 3 | Nothing shows how they confirm a change, and they report switches they do not have |
| High-res audio `18`, every model | Changing it drops the connection of the Buds Air 7, and the Buds 4 refuse it from a computer |
| Dual connection `11`, every model | It can disconnect the other device, and only acknowledgements were seen |
| Dynamic bass `1D`, Nord Buds 4 | Only HeyMelody's data in `models.json` lists it (`bassEngine`); the owner's test does not name it and no firmware note covers it |

## Where the app differs from BudsLink

| Finding | What the app does |
| :--- | :--- |
| A frame's length can take two bytes, and a long message comes in pieces | Reads the length as it is, and skips pieces |
| The sources disagree about `041E`, which BudsLink sends with spatial audio | Changes the switch only |
| Earbuds took up to 3.6 s to answer | Waits 5 s |
| BudsLink takes reports `0F` and `10` for spatial and high-res audio, QuickBuds for something else | Does not read them |
| `09` is vocal enhancement, not a volume enhancer | Uses that name |

Unlike BudsLink, the app answers the earbuds' own requests (section "Answers" below). Buds Air 7 and Air 7 Pro do not
answer `0205`, and the Air 7 Pro does not answer `0124`.

## Answers

Since 0.1.15 the app answers the requests the earbuds send on their own, on every model, at once and with the
request's sequence number and bit 15 set on its command (`oppo/answer.rs`, `oppo/guard.rs` `encode_answer`, list
`ANSWERED`). It answers nothing else, and never sends an answer unasked. The source is `derived-private: PN-OPPO-400`
(the table), PN-OPPO-401 (what gets no answer), PN-OPPO-402 (why: a firmware that gets no time answer stops answering
queries and resets the link) and PN-OPPO-403 (the `F4` rules).

| From the earbuds | Answer | Second source |
| :--- | :--- | :--- |
| `0500` time | `00`, then the Unix time in seconds, u32 LE | One source |
| `050C` app list | `00 01 00` | One source |
| `051C` app capabilities | `00 00 00` | One source |
| `051D` phone spatial mode | `01` | One source |
| `0204 F2` connected devices | `00 F2` | One source |
| `0204 F4` diagnostic JSON | `00 F4 {"cmd":"<its cmd>"}`; `00 F4 {}` for JSON with no top-level `cmd` string; `00 F4` when empty; `01 F4` when not JSON | One source |
| A command outside groups `01`-`05` and `0F` | `01` | One source |

"One source": the owner ruled on 2026-12-17 that these answers may go out without a second source (rule H2 relaxed
for this hotfix). hakimifr/realme-buds (`b8122f9`, `realmebuds/protocol.py` :250-283) gives the same ids and payloads
(its `F4` answer differs: `01 F4` when empty or when there is no `cmd`), but its `NOTICE.md` names the same source as
its protocol knowledge, so it does not count as a second one. No other client in the second-source set answers them.
BudsLink answers none. In the log of BudsLink issue 112, Buds Air 7 Pro (1.1.0.85) got no answer on four connections
and still answered reads.

## OnePlus Nord Buds 4 and Nord Buds 4 Pro

BudsLink has neither model. Their rows come from QuickBuds at `3f8e25c1fc953fd3683fa88a00d6a5ba7d28bf08`, read
2026-12-12: `models.json` :140 (`067014`, Nord Buds 4) and :136 (`066814`, Nord Buds 4 Pro). No command, switch or
payload rule is added: every byte these rows send is already allowed for Buds 4 or the Realme models.

QuickBuds tags each fact. `[VENDOR]` is the maker's app's data, `[FIRMWARE]` a published firmware image, `[CAPTURE]`
a frame from its own Buds 4, `[GUESS]` unverified. `MODELS.md` :35-36 says an owner confirmed each model with a model
test. Nord Buds 4 on Windows; Nord Buds 4 Pro on Android and Windows. Their lists name battery, noise control, low
latency, 3D audio, hearing profile, equalizer, dual connection, gestures, wear detection and find my earbuds, and
high-quality audio on the Pro.

| What | Value | Source and tag |
| :--- | :--- | :--- |
| Product id | `067014` and `066814`, the `0x8103` reply `00 14 70 06` and `00 14 68 06` | `models.json` `id`; `OPPO-PROTOCOL.md`:316 `[CAPTURE]` (layout) |
| Noise control SET | Off `01`, Transparency `04`, Deep `10`, Medium `20`, Light `40`, Smart `80` after `01 01` | `ancModes` slots 0, 2, 4, 5, 6, 7 `[VENDOR]`, one bit in `bit / 8 + 1` bytes (`cmd.rs` `anc_set` :84-91, `OPPO-PROTOCOL.md`:663 `[CAPTURE]`); the Pro's firmware uses the same bits (:687 `[FIRMWARE]`) |
| Noise control report | Off `0x08`, Transparency `0x0100`, the levels as their SET bit | the report children slot 3 and 8 `[VENDOR]` (the same tree in PairFree :1353, :1384); `OPPO-PROTOCOL.md`:690-700 `[CAPTURE]` on Buds 4 |
| Equalizer presets | Nord Buds 4: Balanced 0, Vocal 1, Bass 2. Pro: Balanced 0, Bass 1, Vocal 2 | `eqPresets` `[VENDOR]`, the same in PairFree `docs/oneplus/MODELS.md` :1352, :1383 (`46e760b`, a second extraction of HeyMelody's data); slot is the `0x0406` id (:966); mode 11, 14, 12 named in `types.rs` `eq_builtins` :438, :446-447 |
| Switches | `04`, `11`, `1B`, `1D`, and `18` on the Pro, in `statusQuery` order | `statusQuery` `[VENDOR]`; the Pro's firmware sets and reads all five (:917 `[FIRMWARE]`) |
| Batteries | left, right and case | no `oneButton` key in either entry |

What `dcx` does with them:

- **Changes:** noise control, the equalizer preset, in-ear detection `04` and spatial audio `1B` on both, and dynamic
  bass `1D` on the Pro. Each is in its owner's confirmation or in the Pro's firmware.
- **Reads only:** dual connection `11` and high-res audio `18` (as on every model), and dynamic bass `1D` on the Nord
  Buds 4.
- **Noise reports are compared by value.** QuickBuds reads the mode as a little-endian number of one to four bytes
  (`msg.rs` `le_n` :17, `anc` :354). The width these models send is in no source, so `[08]` and `[08 00]` are both
  Off. BudsLink's rows keep comparing bytes.
- **Only the report children name a mode.** QuickBuds also reads a parent's slot as a report (`AncModes.kt` :64:
  `0x01` Off, `0x04` Transparency, `0x02` noise cancelling with no level). Those are invalid values here, so if a Nord
  reports them, its noise reading shows the raw value and a noise write ends "not confirmed". A capture settles it.
- **One source per value.** Every per-model value (which bit, which preset id) comes from HeyMelody's data, read
  through QuickBuds and PairFree. The commands are dual-sourced; the per-model values are confirmed only by the owners'
  model tests and, for the Pro, its firmware notes. The writes stay on so an owner can check them.
- **Spatial audio:** QuickBuds sends `0x0422` instead of `1B` when the `0x0100` bitmap has `0x012A`
  (`OPPO-PROTOCOL.md` section 18). The bitmap picks the Nord rows' reads (below), not this switch. A model without the `1B` switch leaves it out of the
  `0x810D` reply, and a write of it is refused with status `01`.

Left out on both models, as follow-ups:

- Game mode. QuickBuds writes `28` instead of `06` when the bitmap has `0x0423`. Both models list `27 28` and game
  sound (`types.rs` `game_mode_id` :227-229, `OPPO-PROTOCOL.md`:1172-1173). Which switch push `05` reports there is
  not in the source.
- The bass level (`0x0124`, `0x041B`). Only `bassEngine` `[VENDOR]` lists it; no confirmation or firmware note covers
  it.
- Hearing profile `0B`, game sound `27`, Swift Pair `37`, log collection `1E`, gestures, the ANC hold cycle, the level
  Smart chose, custom EQ, codecs, the dual connection device list. Our family code has none of them.
- Find my earbuds: owner ruling 3.

### The Nord rows' session

Since 0.1.15 the two Nord rows talk to the earbuds as the derived-private source does (owner ruling 2026-12-17: the
Nord models take that session, all of it; `SessionRules::Paced` in `oppo/models.rs`, `session/oppo/paced.rs`). Every
other row keeps the lockstep session above.

| What | The Nord rows | Source |
| :--- | :--- | :--- |
| When the paced session is used | The model an earlier link named, or a device name equal to a Nord row's label, decided when the link opens. A Nord the product id names first finishes that link in lockstep | the source finds the model by exact name first (PN-OPPO-404) |
| Init | 300 ms, then `0100`, `0103`, `0200` 200 ms apart, then the subscription, then the reads 200 ms apart (or one batch), without waiting for replies | PN-OPPO-404 `[CAPTURE]` |
| Subscription | `0205` with the offered ones of `01 02 03`; without `0205` in the bitmap, one `0201` per event, back to back; nothing when none is offered | PN-OPPO-411 |
| Reads | `010D` (switches), `010C 01 01` (noise), `0106` (battery), `0105` (version), `010F` (preset), `0124` (bass level, no Nord row has it), each only for a model that has it and only if the bitmap lists it; a read left out is `NotReported` | PN-OPPO-404, PN-OPPO-410 |
| Batch | with bitmap bit 56, the reads go out in one `012F`; each answer in the `812F` replies counts with the batch's sequence number | PN-OPPO-412 |
| Bitmap | `8100` = `00` then bytes, least significant bit first; before it arrives, everything is listed | PN-OPPO-410 |
| Sequence numbers | the init's switch read `00`, its battery read `F0`, everything else the counter `01`-`BF` | PN-OPPO-405 |
| Replies | a reply counts only with the command and sequence number of a read that waits; a read not answered in 5 s is `NoReply`; the init ends when every read and the product id is answered or given up (the acknowledgements of `0100`, `0200` and the subscription are not waited for); an id outside the table reads nothing; a refresh leaves out what the bitmap does not list | our rule (the source applies a read reply whatever its sequence number, PN-OPPO-413) |
| Battery | read again every 5 minutes after the init | PN-OPPO-407 |
| Silent link | no byte from the earbuds 8 s after the link opened ends the link (`Lost`, readings `NoReply`, a warning in the log); the supervisor reconnects on its back-off | PN-OPPO-408 |
| Transport | RFCOMM `079A` only, on every platform; never plain SPP `1101` | PN-OPPO-409 |

Sent only by this session, on the init's own guard list (`guard::INIT_SENT`, `encode_init`):

| Command | Payload | Second source |
| :--- | :--- | :--- |
| `0200` event codes | none | One source (PN-OPPO-411). realme-buds (`b8122f9`, `realmebuds/protocol.py` :47-50) has it but names the same source in its NOTICE |
| `0201` subscribe to one | one of `01 02 03` | One source (PN-OPPO-411), as above |
| `0205` subscribe | a sorted, non-empty subset of `01 02 03`, count first | PairFree `CAPABILITIES.md` :29 (bit 22) for the id; the payload is the one already sent to every model |
| `012F` batch | count, then `<cmd LE> <len LE> <payload>` of reads `encode` lets out | PairFree `CAPABILITIES.md` :63 (bit 56) for the id; the layout is one source (PN-OPPO-412) |

Not taken from that session, and why:

- The reads of what this app does not show (`0130`, `0109`, `0108`, the hold cycle, the level Smart chose, `012A`,
  `0123`, `0114`, `012B`, `0134`, `0122`, the bass bands) and `041E 00`, which is on the never-sent list.
- The subscription to `04`, `08` and `0B`: nothing here reads those events.
- The full switch query of each row (PN-OPPO-414): only the switches this app has are asked for.
- `00` on a later switch read, and applying a read reply whatever its sequence number (PN-OPPO-413): a late reply
  could then confirm a write (rule A5). Writes, their read-backs and the 60 s silence check use the counter.
- A write counted as done on its acknowledgement: a write still counts only when the earbuds report the value.
- The source's next try skips a silent service. Only `079A` is ever opened here, so there is nothing to skip.

## Never sent

| Command | Why |
| :--- | :--- |
| `0107`, `0300` to `03FF` | firmware update |
| `0112`, `0117`, `0125` | return addresses and names of other devices, identifiers, an account key |
| `0400` | rings the earbuds, which can hurt someone wearing them |
| `0405` | plays test sounds |
| `040B`, `0429` | disconnect or unpair devices |
| `040D`, `040E`, `0411`, `0412`, `0415` | scan the ears or change stored hearing data |
| `0418` | deletes stored equalizers |
| `041C` | binds the earbuds to an account |
| `041E` | the sources disagree about what it changes |
| `042C` | records sound |
| `0F00` to `0FFF` | vendor debug commands |

# OPPO, OnePlus and Realme message audit

Every command the OPPO-family port sends, checked against a second source: the number, the payload and the values.
Written 2026-12-05. The lists are in `crates/dc-protocol/src/oppo/guard/lists.rs` (`SENT`, `SWITCHES`, `NEVER_SENT`,
`OFF`); that file is the authority and `oppo/guard/tests.rs` checks it.

**Result.** Thirteen commands are sent and seven switches changed, all with a second source. Two switches and every
setting of the Buds Wireless 3 are read but not changed. Seventeen commands or ranges are never sent, and anything
else is refused. The owner has tested none of this.

## Sources

BudsLink is the first source: `opoBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were read
on 2026-12-05. Only names, numbers and single captured frames were taken, no code.

| Source | Commit | Licence | Used for |
| :--- | :--- | :--- | :--- |
| spizganed/QuickBuds, `docs/OPPO-PROTOCOL.md` | `3f8e25c` | GPL-3.0 | The second source of every number sent. Its author owns OnePlus Buds 4 |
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

## Where the app differs from BudsLink

| Finding | What the app does |
| :--- | :--- |
| A frame's length can take two bytes, and a long message comes in pieces | Reads the length as it is, and skips pieces |
| The sources disagree about `041E`, which BudsLink sends with spatial audio | Changes the switch only |
| Earbuds took up to 3.6 s to answer | Waits 5 s |
| BudsLink takes reports `0F` and `10` for spatial and high-res audio, QuickBuds for something else | Does not read them |
| `09` is vocal enhancement, not a volume enhancer | Uses that name |

Like BudsLink, the app does not answer the earbuds' own time request (`0500`). The only model seen to drop the
connection over that is the Nord Buds 3 Pro, which is not supported. hakimifr's notes, from a Buds Air 7 Pro, say it
must be answered or some firmwares drop the connection. In the log of BudsLink issue 112, Buds Air 7 Pro (1.1.0.85)
got no answer on four connections. One lasted six minutes, and BudsLink's own window closed the three that ended. Buds
Air 7 and Air 7 Pro do not answer `0205`, and the Air 7 Pro does not answer `0124`.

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

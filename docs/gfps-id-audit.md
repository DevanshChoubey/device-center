# Fast Pair message audit

Every message the Google Fast Pair port sends, checked against a second source: the group, the code and the
bytes after it. Written 2026-12-05. The lists are in `crates/dc-protocol/src/gfps/guard/lists.rs` (`SENT`,
`NEVER_SENT`); that file is the authority and `gfps/guard/tests.rs` checks it.

**Result.** Two messages are sent, both with a second source. Three whole groups are never sent, and anything
else is refused. The owner has tested none of this.

**Only Pixel Buds were ever seen answering the noise control messages**, and this module leaves those out (they
get their own). Other devices may show a battery and no noise control, or refuse the change.

## Sources

BudsLink is the first source: `gfps/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were read
on 2026-12-05. Only names, values and single captured frames were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| Google's Fast Pair specification: [noise control](https://developers.google.com/nearby/fast-pair/specifications/extensions/hearablecontrols), [acknowledgements](https://developers.google.com/nearby/fast-pair/specifications/extensions/acknowledgement), [device information](https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation), [authentication](https://developers.google.com/nearby/fast-pair/specifications/extensions/mac) | | | Yes |
| tedsluis/opencontrolpixelbudspro2, `PROTOCOL.md` and `captures/` | `29ca74d` | AGPL-3.0 | Yes: its own captures of a Pixel Buds Pro 2 (firmware `release_5.203`) |
| nikhil-prabhu/BarBuds, Fast Pair tests | `680c6cb` | GPL-3.0 | No, it credits BudsLink. Used for what a Pixel Buds Pro answers |
| ncr/omarchy-headphones, `docs/captures/` | `41a5ab7` | MIT | Captures of a JBL Wave Buds 2, a Redmi Buds 5 and a Sony WH-CH520 |
| Logs attached to BudsLink issues 28, 50, 63 and 112 | | | Real devices' battery messages. BudsLink sent the requests |

The frames are in `crates/dc-protocol/src/gfps/captures/`, without addresses and identifiers. `gfps/captures.rs`
rebuilds the requests a device answered and reads the answers.

## Sent

| Message | BudsLink name | Where | Bytes after the header |
| :--- | :--- | :--- | :--- |
| `08 11` | `GET_ANC_STATE` | [L684](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L684) | none: captured |
| `08 12` | `SET_ANC_STATE` | [L685](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L685) | version, offered modes and modes accepted now, as the device last reported them, then the new mode and 16 zero bytes: captured |

**Length of the SET.** BudsLink sends four bytes. A Pixel Buds Pro refuses that (`ff 02`, reason 0), and no
source shows a device accepting it. The specification allows 4 or 20 bytes, with 16 reserved ones the device
should ignore, and a Pixel Buds Pro 2 accepts that with zeros there. So the guard allows only the 20 bytes.

**Authentication.** A phone fills the 16 bytes with a nonce and an authentication code. The specification
[dropped that](https://developers.google.com/nearby/fast-pair/specifications/appendix/changelog) on 2024-04-14. Firmware that still wants it can refuse our SET; `dcx` then says so. The code needs a key only
the phone has, and this app never tries to make one.

## What confirms a write

| Answer | Evidence that it is really sent |
| :--- | :--- |
| `ff 01` with the new mode | Pixel Buds Pro 2: after every accepted SET (40 of 40 in that project's captures) |
| `08 13` with the new mode | The same device: after the SETs whose frames its notes list. The specification says the device should send it |
| `ff 02` with a reason | The same device refuses a SET while nobody wears it (10 of 10). It then reports no mode as accepted, so `dcx` refuses the change before sending it |

Either of the first two, within 5 s, confirms the write. An acknowledgement that repeats no mode confirms nothing. A
report of another mode decides nothing either, because it can be older than the write.
`session/gfps/tests/confirm.rs` covers a device that only acknowledges, one that repeats old reports, one that
answers late and one that sends updates nobody asked for.

**Not checked on a real device**, and no capture exists for any device this module handles.

## What devices get wrong

| Device | Seen | What the app does |
| :--- | :--- | :--- |
| Redmi Buds 5 | Sends no battery, or two bytes (`94 94`), or one byte that is no level (`fe`) | Shows no level |
| Sony WH-CH520 | Sends no battery | Shows none. Our Sony table does not list this model yet |
| JLab JBuds Lux ANC (over-ear headphones) | Three batteries at 0% while the system reads 100% ([BudsLink issue 144](https://github.com/maniacx/BudsLink/issues/144), the owner's report, read 2026-12-21; no bytes published) | Shows no level and no left, right or case. After real levels: "not reported" |
| JBL Wave Buds 2, Redmi Buds 5, Sony WH-CH520 | Never answer `08 11` | Noise control: "the device did not reply" |

## BlueZ 5.88 can hold the channel

BlueZ 5.88 has its own Fast Pair profile, which runs only when `Experimental` is on. It then owns the message stream:
the connection succeeds but never reaches us, and the device shows "control channel busy" for as long as BlueZ holds
it. Seen by another project on a Sony WH-CH720N, a soundcore Liberty 5 and a JBL Tune 230NC
([ncr/omarchy-headphones](https://github.com/ncr/omarchy-headphones), `PROTOCOL.md`, read 2026-12-21). BlueZ
publishes the levels it reads as battery objects of its own. We do not read those yet.

## Device names

Added 2026-12-21. A device pushes its Fast Pair model id, and the app shows the id but no name for it. A name needs a
public list that says where it comes from, and none was found:

| List | Why it is not used |
| :--- | :--- |
| KULeuven-COSIC/WhisperPair, `model_ids.csv` at `266e39f` (CC-BY-4.0, 2877 ids) | Does not say how the list was made, and it holds names that look internal or unreleased |
| DiamondRoPlayz/FastPair-Models | Stopped by its author "due to legal reasons" |
| Google's Fast Pair pages | Describe the id, and publish no list of devices |

The Pixel Buds A-Series and the ones of 2020 have no Maestro service, but an older one, which comes first ([earbuds-id-audit.md](earbuds-id-audit.md), "Older Pixel Buds"). Without that one they are handled here.

## No silence check

Other brands ask a quiet device one question after 60 s and show it as not responding when it stays quiet. Fast Pair
has no such check (rule H6). Pixel Buds Pro 2 answer `08 11` right after connecting (19 of 19 in the captures), but no
capture or source shows an answer on an idle link, and the devices above never answer it. So a quiet device is shown
as connected until the link drops.

## Never sent

| Group | Name in the specification | Why |
| :--- | :--- | :--- |
| `04` | Device action event | rings the device, which can hurt someone wearing it |
| `06` | Device capability sync event | the phone's part in tracking and capability updates |
| `07` | Audio switch | moves the audio between hosts and changes multipoint |

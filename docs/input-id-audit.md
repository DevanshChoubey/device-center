# USB ids and commands of mice and keyboards

Mice and keyboards that `dc_protocol::input` asks for their battery, by their own receiver or cable. Nothing
here changes a device. Every command has two independent sources, one of them from a real device; they are
stored beside it in the code (`SENT` in `crates/dc-protocol/src/input/<family>/mod.rs`). Facts only: no code was
taken from any source.

## Rules for an entry

- One line per USB id. Both the cable and the receiver id where a device has both.
- The id, the transaction id (or its counterpart) and the interface each come from a source named here, with
  its commit.
- "Real device" says who saw it work, or "no": then it is known from source code only. The app shows
  such a device's battery only when its answer passes every check.
- A device that no source lists is not added by guessing from its neighbours.

## Razer

Sources: **O** openrazer/openrazer d2ef6275, `driver/razermouse_driver.c`, `razermouse_driver.h`; **S**
gh123man/OpenSnek 9fc182bc, `docs/protocol/USB_PROTOCOL.md`; **B** whisperers26/BatteryInfo a79bf2d,
`docs/protocols/razer.md`.

| Id | Device | By | Transaction id | Wait | Sources | Real device |
|---|---|---|---|---|---|---|
| 1532:00AA | Basilisk V3 Pro | cable | 1F | 31 ms | O, S | S, 2026-03-25 |
| 1532:00AB | Basilisk V3 Pro | receiver | 1F | 31 ms | O, S | S |

The answer when the mouse sleeps (status 04) and the scale of the level are from **B**, logged on a Basilisk
V3 Pro 35K.

## RongYuan (MonsGeek, Akko and others)

None yet.

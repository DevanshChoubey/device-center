# Devices

A model is **Verified** only once a person reports it working on real hardware (rule E2).
Ported but not yet tried on hardware is **Untested**.

| Class | Brand | Model | Linux | Windows | macOS | Firmware tested | Reported by / date | What was checked |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- | :--- | :--- |
| Earbuds | Sony | LinkBuds | 🟡 | — | — | | | |
| Earbuds | Sony | LinkBuds Fit | — | — | — | | | |
| Earbuds | Sony | LinkBuds S | — | — | — | | | |
| Headphones | Sony | Sony ULT | 🟡 | — | — | | | |
| Earbuds | Sony | WF-1000XM3 | — | — | — | | | |
| Earbuds | Sony | WF-1000XM4 | — | — | — | | | |
| Earbuds | Sony | WF-1000XM5 | — | — | — | | | |
| Earbuds | Sony | WF-1000XM6 | — | — | — | | | |
| Earbuds | Sony | WF-C500 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C510 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C700N | — | — | — | | | |
| Earbuds | Sony | WF-C710N | 🟡 | — | — | | | |
| Earbuds | Sony | WF-SP800N | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM2 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM3 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM4 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM5 | — | — | — | | | |
| Headphones | Sony | WH-1000XM6 | — | — | — | | | |
| Headphones | Sony | WH-CH720N | — | — | — | | | |
| Headphones | Sony | WH-XB900N | 🟡 | — | — | | | |
| Headphones | Sony | WH-XB910N | 🟡 | — | — | | | |
| Earbuds | Sony | WI-C100 | 🟡 | — | — | | | |
| Earbuds | Sony | WI-SP600N | 🟡 | — | — | | | |

Status values: ✅ Verified · ⚠️ Partly working · ❌ Known broken · 🟡 Untested · — Not ported

Notes on the Sony rows (nothing in them has been checked on hardware yet, so the last three
columns are empty):

- The protocol family is chosen when the device connects, from the service it advertises: v2
  if it offers the v2 service, even alongside v1; v1 only when v1 alone is offered. Only v1 is
  ported (battery, noise control, equalizer, firmware, as far as each model's capabilities go).
- — on Linux: the upstream model config advertises v2 (LinkBuds Fit, LinkBuds S, WF-1000XM3,
  WF-1000XM4, WF-1000XM5, WF-1000XM6, WF-C700N, WH-1000XM5, WH-1000XM6, WH-CH720N).
- 🟡 on Linux: WH-1000XM3 and WH-1000XM4 advertise v1 upstream. For the other 11 the upstream
  config names no protocol; they work only if the device offers the v1 service, and show
  "Sony protocol v2 is not ported yet" otherwise.
- Windows and macOS have no Bluetooth transport yet, so every model is — there.
- The CLI hardware check is Task 10 Step 6 of the M0/M1 plan (`dc list`, `dc status`, `dc set`,
  `dc watch` on a WH-1000XM4).

## Hardware checklist: Linux transport (BlueZ)

Manual checks for the BlueZ backend (`dc-transport` `bluez.rs`), on any supported model. Record
the result (model, firmware, OS, BlueZ version, date) in the table above.

- With sonyd (or another app holding the same profile UUID) running, `dc status` must say another
  app is using the control channel (`ProfileBusy`), not `Timeout`.
- Close a link and reopen it at once: the reopen must succeed, not report `ProfileBusy` (we close
  the socket and unregister the profile; upstream also calls `DisconnectProfile`).
- Drop a link while the device is still sending: the socket closes promptly and the phone or
  another app can connect afterwards.

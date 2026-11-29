# Devices

A model is **Verified** only once a person reports it working on real hardware (rule E2).
Ported but not yet tried on hardware is **Untested**.

| Class | Brand | Model | Linux | Windows | macOS | Firmware tested | Reported by / date | What was checked |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- | :--- | :--- |
| Earbuds | Sony | LinkBuds | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | LinkBuds Fit | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | LinkBuds S | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Headphones | Sony | Sony ULT | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WF-1000XM3 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | WF-1000XM4 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | WF-1000XM5 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | WF-1000XM6 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | WF-C500 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WF-C510 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WF-C700N | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Earbuds | Sony | WF-C710N | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WF-SP800N | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Headphones | Sony | WH-1000XM2 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Headphones | Sony | WH-1000XM3 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Headphones | Sony | WH-1000XM4 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Headphones | Sony | WH-1000XM5 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Headphones | Sony | WH-1000XM6 | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Headphones | Sony | WH-CH720N | — | — | — | | | Protocol v2 (as upstream advertises it); not ported |
| Headphones | Sony | WH-XB900N | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Headphones | Sony | WH-XB910N | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WI-C100 | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |
| Earbuds | Sony | WI-SP600N | 🟡 | — | — | | | Protocol v1 ported: battery, noise control, equalizer, firmware |

Status values: ✅ Verified · ⚠️ Partly working · ❌ Known broken · 🟡 Untested · — Not ported

Windows and macOS have no Bluetooth transport yet, so every model is — there. The protocol
family is chosen when the device connects, from the service it advertises (v2 if it offers both);
the v1/v2 split above follows the upstream model configs. Hardware check of the CLI: Task 10
Step 6 of the M0/M1 plan (`dc list`, `dc status`, `dc set`, `dc watch` on a WH-1000XM4).

## Hardware checklist: Linux transport (BlueZ)

Manual checks for the BlueZ backend (`dc-transport` `bluez.rs`), on any supported model. Record
the result (model, firmware, OS, BlueZ version, date) in the table above.

- With sonyd (or another app holding the same profile UUID) running, `dc status` must say another
  app is using the control channel (`ProfileBusy`), not `Timeout`.
- Close a link and reopen it at once: the reopen must succeed, not report `ProfileBusy` (we close
  the socket and unregister the profile; upstream also calls `DisconnectProfile`).
- Drop a link while the device is still sending: the socket closes promptly and the phone or
  another app can connect afterwards.

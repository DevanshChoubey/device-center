# Devices

A model is **Verified** only once a person reports it working on real hardware (rule E2).
Ported but not yet tried on hardware is **Untested**.

| Class | Brand | Model | Linux | Windows | macOS | Firmware tested | Reported by / date | What was checked |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- | :--- | :--- |
| _none yet_ | | | | | | | | |

Status values: ✅ Verified · ⚠️ Partly working · ❌ Known broken · 🟡 Untested · — Not ported

## Hardware checklist: Linux transport (BlueZ)

Manual checks for the BlueZ backend (`dc-transport` `bluez.rs`), on any supported model. Record
the result (model, firmware, OS, BlueZ version, date) in the table above.

- With sonyd (or another app holding the same profile UUID) running, `dc status` must say another
  app is using the control channel (`ProfileBusy`), not `Timeout`.
- Close a link and reopen it at once: the reopen must succeed, not report `ProfileBusy` (we close
  the socket and unregister the profile; upstream also calls `DisconnectProfile`).
- Drop a link while the device is still sending: the socket closes promptly and the phone or
  another app can connect afterwards.

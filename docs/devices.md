Brand-level status and roadmap: [brands.md](brands.md).

# Devices

A model is **Verified** only once a person reports it working on real hardware (rule E2).
Ported but not yet tried on hardware is **Untested**.

| Class | Brand | Model | Linux | Windows | macOS | Firmware tested | Reported by / date | What was checked |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- | :--- | :--- |
| Earbuds | Sony | LinkBuds | 🟡 | — | — | | | |
| Earbuds | Sony | LinkBuds Fit | 🟡 | — | — | | | |
| Earbuds | Sony | LinkBuds S | 🟡 | — | — | | | |
| Headphones | Sony | Sony ULT | 🟡 | — | — | | | |
| Earbuds | Sony | WF-1000XM3 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-1000XM4 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-1000XM5 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-1000XM6 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C500 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C510 | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C700N | 🟡 | — | — | | | |
| Earbuds | Sony | WF-C710N | 🟡 | — | — | | | |
| Earbuds | Sony | WF-SP800N | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM2 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM3 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM4 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM5 | 🟡 | — | — | | | |
| Headphones | Sony | WH-1000XM6 | 🟡 | — | — | | | |
| Headphones | Sony | WH-CH720N | 🟡 | — | — | | | |
| Headphones | Sony | WH-XB900N | 🟡 | — | — | | | |
| Headphones | Sony | WH-XB910N | 🟡 | — | — | | | |
| Earbuds | Sony | WI-C100 | 🟡 | — | — | | | |
| Earbuds | Sony | WI-SP600N | 🟡 | — | — | | | |

Status values: ✅ Verified · ⚠️ Partly working · ❌ Known broken · 🟡 Untested · — Not ported

Notes on the Sony rows (nothing in them has been checked on hardware yet, so the last three
columns are empty):

- The protocol family is chosen when the device connects, from the service it advertises: v2
  if it offers the v2 service, even alongside v1; v1 only when v1 alone is offered. Both v1 and
  v2 are routed (battery, noise control, equalizer, firmware, as far as each model's capabilities
  go); the v2 models run on derived fixtures and are not verified on hardware.
- 🟡 on Linux, protocol v2: LinkBuds Fit, LinkBuds S, WF-1000XM3, WF-1000XM4, WF-1000XM5,
  WF-1000XM6, WF-C700N, WH-1000XM5, WH-1000XM6, WH-CH720N. Ported from BudsLink
  `sonySocketV2.js` at `c7d169b` and run against derived fixtures; **derived, not verified on
  hardware**. They stay Untested until an observed fixture exists.
- Not ported: the ten-band equalizer, and writing noise control on the noise-adaptation ASM type
  `0x19`. Which devices use that type is decided by the support list the device reports, not by
  model; the plan expects LinkBuds Fit and both XM6, to be confirmed on hardware.
  - Ten-band models (WF-1000XM6, WH-1000XM6): the equalizer reads "not ported yet" and writes to
    it are refused.
  - On a device with the `0x19` type, noise control is read but writes are refused.
- 🟡 on Linux, protocol v1: WH-1000XM3 and WH-1000XM4 advertise v1 upstream. For the other 11
  the upstream config names no protocol; they run v1 or v2, by the service the device advertises.
- Hardware checklist for the first v2 owner (record firmware, OS and date; then `dc record` a
  session and commit it as an observed fixture):
  - Which T1/T2 functions are listed?
  - Are the T1 and T2 support lists exactly `3 + 2n` bytes? We refuse a list with trailing bytes
    (upstream accepts them), so init would stop with an "invalid support list length" error on
    every reading; see [upstream-sync.md](upstream-sync.md).
  - Do the battery replies (`23`/`25`) carry bytes after the levels?
  - Does `36 02` (or `36 00`) return the host list (call 3 of the plan; see
    [upstream-sync.md](upstream-sync.md))?
  - Does each write confirm by read-back?
  - What does the WF-C700N report for auto power off (call 7)?
  - Is the battery status `03` seen while charging?
  - What follows the voice-notification sub-type?
  - `dc status` shows every line marked `read …`; toggle each setting and see `Confirmed`.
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

## Hardware checklist: Sony WH-1000XM4 settings (protocol v1)

Manual checks for speak-to-chat, DSEE, pause when taken off, auto power off, voice notifications
and the paired hosts, on a WH-1000XM4. Stop sonyd first. Record each as an `observed` capture
(`dc record`: model, firmware, OS, date).

- Which DSEE reply type byte arrives (01 or 02)? The codec accepts both until a capture shows it.
- Does `36 01` get a host list?
- Does auto power off read back?
- Does every new setting confirm by read-back (`dc set` prints `Confirmed`)?
- Does the speak-to-chat duration "Off" behave as upstream labels it?

## Hardware checklist: Sony earbuds (protocol v1)

Manual checks for the earbud battery parts (left, right, case), on a v1 earbud model such as the
WF-SP800N. Record each as an `observed` capture (`dc record`: model, firmware, OS, date).

- Take one bud out of the case and put the other away (or let it go out of range): confirm with a
  capture what the battery reply carries for the absent bud. device-center reads a bud level of
  0 as "the device did not report this part" (upstream skips it); `dc status` must list that bud
  as not reported, never 0% and never its earlier value.
- Close the case lid with the buds out, and open it again: confirm with a capture whether a case
  level of 0 means "not reported" (as device-center reads it; upstream shows 0%) or a really empty
  case.

# M2 mock gaps

The approved mock (`design/mock/index.html`, notes in `design/mock/NOTES.md`) is the contract for
`dc-app` (rule F7). Some parts of it the Sony WH-1000XM4 snapshot cannot back truthfully, and some
reachable states it does not draw. Each is a row here with what M2 does in the meantime.

- Rows whose interim is **new copy or behaviour the mock does not have** (G2, G8, G10, G11) are
  not approved. They follow the mock's patterns.
- Every row except G15 stays open until the owner approves the interim or changes the mock to replace it
  (a mock change is its own approved change, rule F7). G15 was decided on the owner-approved CSS; the owner is asked to confirm. Task 22 re-checks the list.
- Plan: `docs/superpowers/plans/2026-11-30-m2-app-shell.md`, "Calls made in this plan".

| # | Gap | Interim in M2 | Owner decision |
| --- | --- | --- | --- |
| G1 | Hero, About and dialog show "Sony WH-1000XM4"; the snapshot has no brand | Model name alone, until Task 21 | open |
| G2 | XM4 has Wind Noise Reduction (caps `wind_noise_reduction`); the mock has 3 modes | Three mock modes. If the device reports Wind, no segment is on and the status reads "Wind Noise Reduction · confirmed by the device" | open |
| G3 | XM4 has 12 EQ presets; the mock's preset control shows 5 | Mock's five (Off, Bright, Excited, Mellow, Custom = `Custom1`). Any other preset: no segment on, and the Sound row names it | open |
| G4 | Touch and hold, Quick Attention, codec, multipoint, serial, "Verified on Linux": not in the snapshot | Those rows are omitted. The Connection row and page are omitted. About shows Model and Firmware | open |
| G5 | Pause when taken off, voice notifications, speak-to-chat sensitivity and duration, paired-host names: in the snapshot, not in the mock | Not shown | open |
| G6 | Banner buttons Reconnect, Stop, Connect: no dc-api call | Banners drawn without buttons | open |
| G7 | Forget needs `DeviceManager::forget` | Row and dialog only after Task 20 is accepted; omitted otherwise | open |
| G8 | States the mock does not draw: Connecting; connected with only stale values (just reconnected); another app holds the control channel (sonyd); BlueZ unavailable or still starting; no device name; a reading in error (no reply, invalid value); a write refused; NotConfirmed on a switch, slider or preset; a pending slider or preset | Connecting: freshness "Connecting…". Stale values on a live link: "Connected · values from 14:29", batteries Old. Busy: `.banner.err` with the `ReadError` message. BlueZ: Home shows `.banner.err` with the `ApiError` text. No name: the model name. Reading error: "—" with the `ReadError` message as the note. Refusal: `mode-status err` line with the `ApiError` text. Switch, slider or preset pending or not confirmed: the switch style (0.55 opacity) and the Home "did not confirm a change" row | open |
| G9 | Empty groups (no Needs attention items, no not-connected devices, no devices) | The group and its title are hidden. Home head still counts | open |
| G10 | Times older than an hour | "at 14:29"; "yesterday, 19:05" (mock :466); older "2 Nov, 19:05" | open |
| G11 | Low battery read by polling: the mock only has "Reported live at 14:32" | "Read at 14:32" | open |
| G12 | Add device capsule, Search field | Drawn, inactive | open |
| G13 | Settings General (tray, login, alerts) and Battery "Charging notifications" belong to M4 | Omitted. Privacy rows drawn without chevrons (their sub screens are not in the mock) | open |
| G14 | Tabular digits: egui passes no OpenType features to its shaper, so `font-variant-numeric: tabular-nums` cannot be matched | Proportional digits. Owner: accept, or approve dropping `tabular-nums` from the mock | open |
| G15 | Blur under the "Linux, no desktop blur" material: NOTES said every blur is off, the CSS keeps three | Follow the CSS: `.back`, `.main-title` and `.hero .fresh` keep their blur (`design/mock/index.html` :145-148, :222-224); window, sidebar, tray, dialog and scrim go solid (:364-370). `NOTES.md` is corrected to match. Decided on the owner-approved CSS, which is what the owner saw. If the owner meant all blur off, the mock changes in its own approved change | decided: follow the CSS (controller ruling, 2026-11-30; owner to confirm) |

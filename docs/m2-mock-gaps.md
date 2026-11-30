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
| G1 | Hero, About and dialog show "Sony WH-1000XM4"; the snapshot had no brand | `DeviceSnapshot::brand` (Task 21); `model_label` reads "{brand} {model}", the model alone when the brand is unknown | closed (Task 21, owner accepted the interface request 2026-11-30) |
| G2 | XM4 has Wind Noise Reduction (caps `wind_noise_reduction`); the mock has 3 modes | Three mock modes. If the device reports Wind, no segment is on and the status reads "Wind Noise Reduction · confirmed by the device" | resolved: Wind added to the XM4 mock (owner, 2026-11-30) |
| G3 | XM4 has 12 EQ presets; the mock's preset control shows 5 | Mock's five (Off, Bright, Excited, Mellow, Custom = `Custom1`). Any other preset: no segment on, and the Sound row names it | open |
| G4 | Touch and hold, Quick Attention, codec, multipoint, serial, "Verified on Linux": not in the snapshot | Those rows are omitted. The Connection row and page are omitted. About shows Model and Firmware | open |
| G5 | Pause when taken off, voice notifications, speak-to-chat sensitivity and duration, paired-host names: in the snapshot, not in the mock | Not shown | open |
| G6 | Banner buttons Reconnect, Stop, Connect: no dc-api call | Banners drawn without buttons | open |
| G7 | Forget needs `DeviceManager::forget` | Row and dialog only after Task 20 is accepted; omitted otherwise | open |
| G8 | States the mock does not draw: Connecting; connected with only stale values (just reconnected); another app holds the control channel (sonyd); BlueZ unavailable or still starting; no device name; a reading in error (no reply, invalid value); a write refused; NotConfirmed on a switch, slider or preset; a pending slider or preset | Connecting: freshness "Connecting…". Stale values on a live link: "Connected · values from 14:29", batteries Old. Busy: `.banner.err` with the `ReadError` message. BlueZ: Home shows `.banner.err` with the `ApiError` text. No name: the model label (brand and model, "Sony WH-1000XM4"). Reading error: "—" with the `ReadError` message as the note. Refusal: `mode-status err` line with the `ApiError` text. Switch, slider or preset pending or not confirmed: the switch style (0.55 opacity) and the Home "did not confirm a change" row | open |
| G9 | Empty groups (no Needs attention items, no not-connected devices, no devices) | The group and its title are hidden. Home head still counts | open |
| G10 | Times older than an hour | "at 14:29"; "yesterday, 19:05" (mock :466); older "2 Nov, 19:05" | open |
| G11 | Low battery read by polling: the mock only has "Reported live at 14:32" | "Read at 14:32" | open |
| G12 | Add device capsule, Search field | Drawn, inactive | open |
| G13 | Settings General (tray, login, alerts) and Battery "Charging notifications" belong to M4 | Omitted. Privacy rows drawn without chevrons (their sub screens are not in the mock) | open |
| G14 | Tabular digits: egui passes no OpenType features to its shaper, so `font-variant-numeric: tabular-nums` cannot be matched | Proportional digits. Owner: accept, or approve dropping `tabular-nums` from the mock | open |
| G15 | Blur under the "Linux, no desktop blur" material: NOTES said every blur is off, the CSS keeps three | Follow the CSS: `.back`, `.main-title` and `.hero .fresh` keep their blur (`design/mock/index.html` :145-148, :222-224); window, sidebar, tray, dialog and scrim go solid (:364-370). `NOTES.md` is corrected to match. Decided on the owner-approved CSS, which is what the owner saw. If the owner meant all blur off, the mock changes in its own approved change | decided: follow the CSS (controller ruling, 2026-11-30; owner to confirm) |
| G16 | Link-lost Needs attention row: the mock's sub line (:592) says "Reconnecting automatically." for the one `stale` state; `LinkState::Lost` means no reconnect is running (dc-core link.rs:20) | `Lost` shows only "Values are from before then."; `Reconnecting` keeps the full mock line. The title is the mock's for both. The mock still has the full line for `stale`, so it needs a matching change (mock first, rule F7) | decided: owner 2026-11-30; mock :592 to be updated |
| G17 | Low-battery Needs attention row on a device with several parts (earbuds, case): the mock has only the single-battery title "Studio Cans battery is low (12%)" (:591) | The title names the device and the lowest current part's percent, with no part name; the sub line is that part's time. One row per device | open |
| G18 | "Did not confirm a change" row for a setting other than the listening mode: the mock's sub line "Still on <mode>" (:593) has a label only for modes | The title is the mock's; the sub line is a typed placeholder (`AlertSub::Unworded(setting)`) and nothing is drawn under it until the owner gives wording | open |
| G19 | Not-connected device card on Home: the mock shows the last mode ("Noise Cancelling", :587) for Gym Buds, but the snapshot holds no last mode for a device it has not read on this run. (The sidebar row is unaffected: it shows "Last seen …" for an off device, :784) | The card's mode line is empty; its freshness line ("Last seen …") says the device is not connected | open |
| G20 | The hero freshness capsule (`.hero .fresh`) keeps `backdrop-filter: blur(20px)` in the CSS (G15, `design/mock/index.html` :225); egui has no backdrop blur | Drawn as the `--glass` fill with its 1 px `--line` border and no blur. Same for `.back` and `.main-title` when they are built | open |
| G21 | Device drawings: the mock has four (headphones, earbuds, watch, mic); `DeviceClass` also has Band, Ring and Other, and a device may have no class | `view::device::art_for`: a band is drawn as the watch; a ring, another class and an unknown class as the mic, the mock's drawing for a device without controls | open |
| G22 | A pending ambient level: the mock's slider has no pending look; G8 gives a pending switch, slider or preset the switch style (0.55 opacity) | The slider ignores input while a write is waiting and is drawn with the disabled look (0.4), because `range` has no pending form; the Focus on voice switch takes the pending look (0.55). The mock's dashed 2 px outline of a pending mode is drawn with Chromium's dash (6 px, gap 4 px); the inset top highlight of `.mode.on` and of `.nav-item.active` is drawn as a 1 px line, not the exact crescent | open |

# M2 mock checklist

The state matrix for comparing `dc-app` with the approved mock (`design/mock/index.html`), and the
checklist Task 22 fills. Rules: F6 (mock first), F7 (point to point). Gaps: `docs/m2-mock-gaps.md`.

## State ids

`<screen>.<theme>[.<variant>]`

- screen: `home`, `headphones`, `headphones-scrolled`, `sound`, `controls`, `battery`, `about`,
  `forget`, `settings`
- theme: `dark`, `light`
- variant:
  - link: `snapshot`, `stale`, `reconnecting`
  - battery: `batt-unknown`, `batt-charging`, `batt-low`
  - write: `pending`, `failed`
  - mode (confirmed): `ambient`, `off`; `voice-pending` (the "Focus on voice" switch while its write is
    pending)

The material is always "Linux, no desktop blur" (Linux has no desktop blur; the "Translucent,
blurred" material is not verified in M2).

## Covering set

52 states (50 if Task 20 is skipped: `forget.*` then does not exist):

- every screen x both themes in the default state (live, known battery): 18;
- `headphones` x each of the 11 variants x both themes: 22;
- `home` x {`stale`, `reconnecting`, `batt-low`, `failed`} x both themes: 8;
- `sound` x `stale` x both themes: 2;
- `about` x `earlier` x both themes: 2 (Task 18 round 2: the page marks values from an earlier link).

Total 18 + 22 + 8 + 2 + 2 = 52. The mode variants make every XM4-reachable layout of the headphones page
have an id (the spec's M2 exit criterion).

## Who captures what

- Mock side: the executor, in a Chromium-based browser, with DevTools "Capture node screenshot" of
  `#window` at DPR 1, with the Mock-states panel collapsed and "Show tray popover: No". The owner
  does it if no browser is available. Output: `design/compare/<state-id>.mock.png`.
- **Reload `design/mock/index.html` before every capture**, then set the panel, then click. The
  mock keeps device state for good: a write that confirms sets the mode permanently (`:866`), and
  the panel selects do not reset it. Without a reload, a later `failed`, `home.failed` or
  `pending` capture starts from Ambient instead of Noise Cancelling and the click does nothing
  (`:882`). The selects do clear a pending write, so set the panel before the click.
- App side: the kittest snapshot of the same id at 1140x780, ppp 1 (`Rig::state(id)`, Task 9).
  Output: `design/compare/<state-id>.app.png`.
- Verification is a point-by-point judgement from the pair, not a pixel diff (spec §6).

## Aspects to judge (rule F7)

Layout, Spacing, Type, Colours, Icons, Copy, States, Interactions.

Task 22 writes, per state and aspect, one of: **Match**; **Differs** (a bug, fixed with a failing
test first, then re-captured); **Gap** (a row of `docs/m2-mock-gaps.md`). No cell stays empty. The mock's other devices (sidebar rows, Home cards and the "Commute Buds case"
alert) are out of scope in M2, because the app lists only recognised devices (plan call 8): judge
the XM4's row, card and page only.

## Matrix

Fixtures are the Task 9 names under `crates/dc-app/tests/fixtures/`. Link options are
`ReplayOptions` fields (`gone_at_ms` is Task 4, pending in `docs/interface-requests.md`). Times are
on the rig clock (fixed 14:28:00Z at start, UTC).

| State id | Mock panel settings | Replay fixture and options | Layout | Spacing | Type | Colours | Icons | Copy | States | Interactions |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `home.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `home.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones-scrolled.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans, content scrolled past 150 px (title shows in the main bar). | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones-scrolled.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans, content scrolled past 150 px (title shows in the main bar). | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `sound.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Sound. | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `sound.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Sound. | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `controls.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Controls & Gestures. | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `controls.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Controls & Gestures. | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `battery.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Battery. | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `battery.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Battery. | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `about.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > About. | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `about.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > About. | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `forget.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > click "Forget This Device…" (dialog open). | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `forget.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > click "Forget This Device…" (dialog open). | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `settings.dark` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Settings (gear). | `xm4_mock_base_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `settings.light` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Settings (gear). | `xm4_mock_base_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.dark.snapshot` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Snapshot (polled); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_snapshot_derived.txt` (base without the battery NTFY), no link drop; now = init + 2 min (14:30:00); theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.stale` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29 (+60 000 ms on the rig clock); at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.reconnecting` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Reconnecting; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, backoff `[600_000]`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.batt-unknown` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Not reported yet; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_unknown_derived.txt`; at 14:32:00 (battery reply is due at t = 600 s; the session reports `ReadError::NoReply` after its 5 s reply wait, which the screen must show as "Not reported yet"); theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.batt-charging` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Charging; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_charging_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.batt-low` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Low (12%); Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_low_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.pending` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms slowly; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. Click Ambient Sound, capture within 2.2 s. | `xm4_mock_write_slow_derived.txt`; click "Ambient Sound" (level 12, voice on), then 1 s later (reply is due at 2.2 s); theme dark. |  |  |  |  |  |  |  |  |
| `headphones.dark.failed` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Never confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. Click Ambient Sound, capture after 2.5 s. | `xm4_mock_write_never_derived.txt`; click "Ambient Sound", then at 2.5 s or later (mock :865-866); the session gives up on the reply after 5 s (dc-api `REPLY_WAIT`), so the write gives up at about 14:28:06 and the plan captures `failed` at 14:28:07, after it; theme dark. |  |  |  |  |  |  |  |  |
| `headphones.light.snapshot` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Snapshot (polled); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_snapshot_derived.txt` (base without the battery NTFY), no link drop; now = init + 2 min (14:30:00); theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.stale` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29 (+60 000 ms on the rig clock); at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.reconnecting` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Reconnecting; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, backoff `[600_000]`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.batt-unknown` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Not reported yet; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_unknown_derived.txt`; at 14:32:00 (battery reply is due at t = 600 s; the session reports `ReadError::NoReply` after its 5 s reply wait, which the screen must show as "Not reported yet"); theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.batt-charging` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Charging; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_charging_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.batt-low` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Low (12%); Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. | `xm4_mock_batt_low_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.pending` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms slowly; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. Click Ambient Sound, capture within 2.2 s. | `xm4_mock_write_slow_derived.txt`; click "Ambient Sound" (level 12, voice on), then 1 s later (reply is due at 2.2 s); theme light. |  |  |  |  |  |  |  |  |
| `headphones.light.failed` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Never confirms; Watch: Synced; Show tray popover: No. View: Studio Cans in the sidebar. Click Ambient Sound, capture after 2.5 s. | `xm4_mock_write_never_derived.txt`; click "Ambient Sound", then at 2.5 s or later (mock :865-866); the session gives up on the reply after 5 s (dc-api `REPLY_WAIT`), so the write gives up at about 14:28:06 and the plan captures `failed` at 14:28:07, after it; theme light. |  |  |  |  |  |  |  |  |
| `headphones.dark.ambient` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Ambient Sound, capture after 0.5 s. | `xm4_mock_write_confirms_derived.txt`; click "Ambient Sound" (level 12, voice on), then 1 s later (reply at 450 ms); theme dark. Shows the "Ambient level" slider and "Focus on voice" switch (mock :615-616). | | | | | | | | |
| `headphones.dark.off` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Off, capture after 0.5 s. | `xm4_mock_off_derived.txt`; click "Off", then 1 s later; theme dark. | | | | | | | | |
| `headphones.dark.voice-pending` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms slowly; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Ambient Sound with Confirms, wait 0.5 s, set Device answer to writes to Confirms slowly, click Focus on voice, capture within 2.2 s. | `xm4_mock_voice_pending_derived.txt`; click "Ambient Sound", wait for the confirm, click the "Focus on voice" switch, capture 1 s later; theme dark. The switch draws the pending style (mock :572-575). | | | | | | | | |
| `headphones.light.ambient` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Ambient Sound, capture after 0.5 s. | `xm4_mock_write_confirms_derived.txt`; click "Ambient Sound" (level 12, voice on), then 1 s later (reply at 450 ms); theme light. Shows the "Ambient level" slider and "Focus on voice" switch (mock :615-616). | | | | | | | | |
| `headphones.light.off` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Off, capture after 0.5 s. | `xm4_mock_off_derived.txt`; click "Off", then 1 s later; theme light. | | | | | | | | |
| `headphones.light.voice-pending` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Confirms slowly; Watch: Synced; Show tray popover: No. View: Studio Cans. Reload the mock, click Ambient Sound with Confirms, wait 0.5 s, set Device answer to writes to Confirms slowly, click Focus on voice, capture within 2.2 s. | `xm4_mock_voice_pending_derived.txt`; click "Ambient Sound", wait for the confirm, click the "Focus on voice" switch, capture 1 s later; theme light. The switch draws the pending style (mock :572-575). | | | | | | | | |
| `home.dark.stale` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `home.dark.reconnecting` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Reconnecting; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, backoff `[600_000]`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `home.dark.batt-low` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Low (12%); Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_batt_low_derived.txt`; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `home.dark.failed` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Never confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). Click Ambient Sound on Studio Cans, wait 2.5 s, go to Home. | `xm4_mock_write_never_derived.txt`; Ambient Sound clicked on the headphones page, then 2.5 s or later, then Home; theme dark. |  |  |  |  |  |  |  |  |
| `home.light.stale` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `home.light.reconnecting` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Reconnecting; Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, backoff `[600_000]`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `home.light.batt-low` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Low (12%); Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). | `xm4_mock_batt_low_derived.txt`; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `home.light.failed` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Live; Battery reading: Known; Device answer to writes: Never confirms; Watch: Synced; Show tray popover: No. View: Home (sidebar). Click Ambient Sound on Studio Cans, wait 2.5 s, go to Home. | `xm4_mock_write_never_derived.txt`; Ambient Sound clicked on the headphones page, then 2.5 s or later, then Home; theme light. |  |  |  |  |  |  |  |  |
| `sound.dark.stale` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Sound. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29; at 14:32:00; theme dark. |  |  |  |  |  |  |  |  |
| `sound.light.stale` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Stale (link dropped); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > Sound. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` and `gone_at_ms` at 14:29; at 14:32:00; theme light. |  |  |  |  |  |  |  |  |
| `about.dark.earlier` | Theme: Dark; Window material: Linux, no desktop blur; Headphones link: Connected, values from the earlier link (not read again yet); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > About. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, reconnect backoff 1 s; at 14:29:01; theme dark. |  |  |  |  |  |  |  |  |
| `about.light.earlier` | Theme: Light; Window material: Linux, no desktop blur; Headphones link: Connected, values from the earlier link (not read again yet); Battery reading: Known; Device answer to writes: Confirms; Watch: Synced; Show tray popover: No. View: Studio Cans > About. | `xm4_mock_base_derived.txt`, `disconnect_at_ms` at 14:29, reconnect backoff 1 s; at 14:29:01; theme light. |  |  |  |  |  |  |  |  |

# Upstream sync

Upstreams are listed here before anything is ported from them (rule G6).

| Upstream | Licence | Covers | Owner agreed |
| :--- | :--- | :--- | :--- |
| BudsLink, https://github.com/maniacx/BudsLink | GPL-3.0-or-later | Headphones and earbuds | Yes, at repo creation |

## BudsLink

Upstream: https://github.com/maniacx/BudsLink (GPL-3.0-or-later). Rules: section G of
`docs/engineering-rules.md`.

Reference commit when this repo was created: `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`
(2026-11-27).

## Brand modules

| Brand module | BudsLink source | Synced to commit | Notes |
| :--- | :--- | :--- | :--- |
| `dc-transport` BlueZ backend (`bluez.rs`) | `profileManager.js`, `socketByProfile.js` | `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5` | Linux RFCOMM through a BlueZ `Profile1` |
| `sony` (frame, v1, models, matching): `dc-protocol` `sony/frame.rs`, `sony/v1.rs`, `sony/models.rs`, `model.rs`; `dc-api` `session/sony_v1.rs` | `sonySocketBase.js`, `sonySocketV1.js`, `sonyConfig.js`, `sonyDevice.js` (profile UUIDs, model matching), `deviceConfigs/*.js` (23 models) | `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5` | Protocol v1 only; v2 models are listed but not ported |

## Local deviations from upstream

| What | Why | Upstream issue / PR |
| :--- | :--- | :--- |
| BlueZ backend registers the profile per `open` with `AutoConnect` off | BlueZ must never hand us a connection the user did not ask for; the registration lives exactly as long as the link | Local design, not an upstream bug |
| BlueZ backend tries `ConnectProfile` once within 10 s; upstream retries on a 700 ms timer for up to about 12 s | `dc-api` owns reconnects and retries (no silent retries, rule A5); `br-connection-busy` surfaces as `ProfileBusy` | Local design, not an upstream bug |
| BlueZ backend closes a link by closing the RFCOMM socket and unregistering the profile; upstream also calls `Device1.DisconnectProfile` | Closing the fd ends the channel without touching the device's other profiles; to be checked on hardware (fast reopen after close) | Local design, not an upstream bug |
| Sony v1: a write (SET) is sent once, never re-sent, and counts only once a read-back (GET) shows the new value; otherwise it is `NotConfirmed`. Upstream also sends a SET once and moves on after a 300 ms missed ack, but never confirms it | A setting is applied only when the device confirms it (rules A4, A5) | Local design, not an upstream bug |
| Sony v1: out-of-range values are typed errors: ambient level above 20 (upstream substitutes 10), battery above 100 (upstream clamps to 0 to 100), EQ band outside -10 to 10 (upstream neither clamps nor checks), a focus-on-voice byte other than 00 or 01 (upstream reads anything but 01 as off) | Never show a guessed value as current (rule A1) | Local design, not an upstream bug |
| Sony frames: the declared payload length is verified against the frame (upstream slices `subarray(7, 7 + payloadLen)` without checking) | A short or long frame is an error, not a truncated message | Local design, not an upstream bug |
| Sony v1: the init's protocol info and support functions are asked up to 3 times, 5 s apart, as upstream (`waitForResponse`); every other read (GET) is asked once per request, with no re-ask loop. Upstream re-sends unanswered GETs after 4 s, up to 4 rounds (`_pendingRequestRetries`, `resendPendingRequest`) | No silent retries (rule A5); a read with no reply shows `NoReply`. **Known spec divergence:** the design spec (`docs/superpowers/specs/2026-11-29-device-center-design.md` §5.4) says reads are re-asked on upstream's schedule; the code asks them once. The spec is not changed here; the owner decides which one moves | Local design, not an upstream bug |
| Sony v1: a bud or the case reporting battery level 0 is "not reported" (`ReadError::NotReported`) for that part. Upstream (`_parseBatteryStatus`) skips a bud at 0, keeping its previous level on screen, and stores a case at 0 as 0% | An old level kept is stale shown as current, and a guessed 0% is not a reading (rules A1, A2). The case reading is to be confirmed with an observed capture (`docs/devices.md`, Sony earbuds checklist) | Local design, not an upstream bug |
| Sony v1: paired-host `playing` requires `pb != 0` (upstream marks `conn == pb` even when `pb` is 0) | A disconnected host (conn 0) must never be shown as playing (rule A1) | Local design, not an upstream bug |
| Sony v1: the DSEE reply (`_parseAudioUpsampling`) is accepted with parameter type 01 or 02; upstream accepts only 01 | Which byte the XM4 sends is not observed yet (recorded ruling); it is narrowed once a capture shows it (`docs/devices.md`, XM4 settings checklist) | Local design, not an upstream bug |
| Sony v1: auto power off (`F6 04`) is read at init on every model that has it. Upstream v1 never reads it: `_getCurrentState` (`sonySocketV1.js:1015`) tests `this._automaticPowerOffWhenTakenOffSupported`, which nothing in SonySocketV1 assigns (`sonyDevice.js:159` assigns it on a different object; SonySocketV1 assigns `_automaticPowerOffWhenTakenOff` at `:61`), so the GET never goes out | The status shows the setting on every model that has it, with its freshness | Probable upstream bug (field-name mismatch), not a local design choice |
| Sony v1: the auto power off payload (`F7 04`) must be exactly 5 bytes (`v1.rs`, `decode_system`); upstream (`_parseAutomaticPowerOff`, `sonySocketV1.js:572`) rejects only a payload shorter than 5 | A longer payload is not the layout we know; reading it as that layout would be a guess (rule A1) | Local design, not an upstream bug |
| Sony v1: a paired-host name that is not UTF-8 fails the whole list with `BadUtf8` (`v1.rs`, `decode_paired_hosts`); upstream's `TextDecoder` replaces bad bytes and goes on | A lossy name is a guessed name; no partial list is shown as current (rules A1, A2) | Local design, not an upstream bug |
| Sony v1: the paired-host list (`36 01`, parsed by `_parseDeviceList`) is asked at init. Upstream's `_getCurrentState` reads no host list | `dc status` shows which hosts are connected and which one plays; the addresses are never kept | Local design, not an upstream bug |
| Sony v1: the init reads settings in a different order. Upstream's `_getCurrentState` reads voice notifications first, then the equalizer and noise control; ours reads voice notifications after the equalizer and noise control (then DSEE, pause, auto power off, speak-to-chat, its configuration, the hosts) | One read at a time on our side (rule A5); every reading carries its own freshness, so the order shows only in the fixture | Local design, not an upstream bug |
| Sony v1: a code outside the known set (speak-to-chat sensitivity or duration) is kept as `Unknown(n)` and shown as "unrecognised value 0xNN"; upstream drops it. An auto power off time above 3 is an `OutOfRange` error instead | Never show a guessed value as current (rule A1) | Local design, not an upstream bug |
| Sony v1: a write to speak-to-chat, its configuration, DSEE, pause, auto power off or voice notifications is confirmed by a read-back (GET); upstream trusts the 300 ms ACK | A setting is applied only when the device confirms it (rules A4, A5) | Local design, not an upstream bug |
| Sony v2: turning auto power off off sends time `00` on timed models (`28 05 11 00`); upstream (`_setAutoPowerOff`, `sonyDevice.js` :1207-1213) picks the stored time on timed models and sends it through `setAutomaticPowerOff` (:920) | The brief fixes the bytes; the time is meaningless when off, and a stored value we may not have is a guess (rule A1). To be checked against a capture | Local design, not an upstream bug |
| Sony v2: the speak-to-chat configuration (`FB`/`FD 0C`) and auto power off (`27`/`29 05`) replies must be exactly 4 bytes (`v2.rs`); upstream (`_parseSpeakToChatConfig` :496, `_parseAutomaticPowerOff` :897) rejects only a payload shorter than 4 | A longer payload is not the layout we know; reading it would be a guess (rule A1). To be re-checked against the first observed v2 capture | Local design, not an upstream bug |
| Sony v2: paired-host `playing` requires `conn != 0` (`v2.rs`, `decode_paired_hosts`); upstream (`_parseDeviceList` :1054) marks `conn == pb` even for a disconnected host when `pb` is 0 | A disconnected host must never be shown as playing (rule A1) | Local design, not an upstream bug |
| Sony v2: a paired-host list whose payload does not end exactly one byte after the last host, is cut short, or holds a name that is not UTF-8 fails with `TooShort` or `BadUtf8`; a voice-notification flag other than 00/01 is `OutOfRange`, and a reply of another length than 3 or 4 is `TooShort`. Upstream (`_parseDeviceList` :1019-1064, `_parseVoiceNotifications` :798) returns silently, and its `TextDecoder` replaces bad bytes | A malformed or lossy reply is not shown as current state (rules A1, A2) | Local design, not an upstream bug |
| Sony v2: the voice-notification volume (`47`/`49 20`) and the source-switch messages (`37`/`39 01`, `3D`) decode to `Unknown` | Not ported yet; upstream parses them (`_parseVoiceNotificationsVolume`, `_parseSourceSwitchFixed`) | Scheduled work, not a bug |

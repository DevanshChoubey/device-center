# Galaxy message id audit

Every Galaxy SPP message id that device-center sends or parses, checked against the other open
source Galaxy Buds client. Written 2026-12-01 after the equalizer incident (v0.1.3: `0x56` is
Samsung's RF test command, not the equalizer).

Provenance (`derived-doc`, read 2026-12-01):

- Ours: `crates/dc-protocol/src/galaxy/messages.rs` (`mod id`), `scrub.rs` (`DEBUG_SERIAL`,
  `CRADLE_SERIAL`).
- BudsLink: `src/lib/devices/galaxyBuds/galaxyBudsConfig.js` (`GalaxyBudsMsgIds`), commit
  `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.
- GalaxyBudsClient (`timschneeb/GalaxyBudsClient`): `GalaxyBudsClient/Message/SppMessageEnums.cs`
  (`MsgIds`, decimal values; written here in hex), commit
  `da9da2783f865b97c560e78c5153bc0228c72674`.

"Use" is how we use the id: **send** (a `Request` encodes it), **parse** (a push or reply we
decode) or **mask** (only the recording scrubber knows it). "Agree" is whether the numeric id is
the same function in all three. Names are copied exactly; a dash means that source has no such id.

| our name | our id | BudsLink name / id | GalaxyBudsClient name / value | use | agree? |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `ACK` | 0x42 | `UNIVERSAL_MSG_ID_ACKNOWLEDGEMENT` / 0x42 | `UNIVERSAL_MSG_ID_ACKNOWLEDGEMENT` / 66 | parse | yes |
| `STATUS` | 0x60 | `STATUS_UPDATED` / 0x60 | `STATUS_UPDATED` / 96 | parse | yes |
| `EXTENDED_STATUS` | 0x61 | `EXTENDED_STATUS_UPDATED` / 0x61 | `EXTENDED_STATUS_UPDATED` / 97 | send (empty request), parse | yes |
| `FIRMWARE` | 0x68 | `FW_VERSION` / 0x68 | `VERSION_INFO_LONG` / 104 | parse | yes (id); names differ, parse only |
| `ONE_EARBUD` | 0x6F | `SET_ANC_WITH_ONE_EARBUD` / 0x6F | `SET_ANC_WITH_ONE_EARBUD` / 111 | send | yes |
| `NOISE_CONTROL_UPDATE` | 0x77 | `NOISE_CONTROLS_UPDATE` / 0x77 | `NOISE_CONTROLS_UPDATE` / 119 | parse | yes |
| `NOISE_CONTROL` | 0x78 | `NOISE_CONTROLS` / 0x78 | `NOISE_CONTROLS` / 120 | send | yes |
| `NOISE_CYCLE` | 0x79 | `SET_TOUCH_AND_HOLD_NOISE_CONTROLS` / 0x79 | `SET_TOUCH_AND_HOLD_NOISE_CONTROLS` / 121 | send | yes |
| `DETECT_CONVERSATIONS` | 0x7A | `SET_DETECT_CONVERSATIONS` / 0x7A | `SET_DETECT_CONVERSATIONS` / 122 | send | yes |
| `CONVERSATION_TIMEOUT` | 0x7B | `SET_DETECT_CONVERSATIONS_DURATION` / 0x7B | `SET_DETECT_CONVERSATIONS_DURATION` / 123 | send | yes |
| `AMBIENT_ON` | 0x81 | `AMBIENT_MODE_UPDATED` / 0x81 | `AMBIENT_MODE_UPDATED` / 129 | parse | yes |
| `AMBIENT_CUSTOM` | 0x82 | `CUSTOMIZE_AMBIENT_SOUND` / 0x82 | `CUSTOMIZE_AMBIENT_SOUND` / 130 | send | yes |
| `ANC_LEVEL` | 0x83 | `NOISE_REDUCTION_LEVEL` / 0x83 | `NOISE_REDUCTION_LEVEL` / 131 | send | yes |
| `AMBIENT_LEVEL` | 0x84 | `AMBIENT_VOLUME` / 0x84 | `AMBIENT_VOLUME` / 132 | send, parse | yes |
| `MANAGER_INFO` | 0x88 | `MANAGER_INFO` / 0x88 | `MANAGER_INFO` / 136 | send | yes |
| `SIDETONE` | 0x8B | `SET_SIDETONE` / 0x8B | `SET_SIDETONE` / 139 | send | yes |
| `STEREO_BALANCE` | 0x8F | `SET_HEARING_ENHANCEMENTS` / 0x8F | `SET_HEARING_ENHANCEMENTS` / 143 | send | yes (id and upstream name); our label "stereo balance" is BudsLink's use of it, see Notes |
| `TOUCH_LOCK` | 0x90 | `LOCK_TOUCHPAD` / 0x90 | `LOCK_TOUCHPAD` / 144 | send, parse | yes |
| `TOUCH` | 0x92 | `SET_TOUCHPAD_OPTION` / 0x92 | `SET_TOUCHPAD_OPTION` / 146 | send, parse | yes |
| `OUTSIDE_DOUBLE_TAP` | 0x95 | `OUTSIDE_DOUBLE_TAP` / 0x95 | `OUTSIDE_DOUBLE_TAP` / 149 | send | yes |
| `NOISE_REDUCTION` | 0x9B | `NOISE_REDUCTION_MODE_UPDATE` / 0x9B | `NOISE_REDUCTION_MODE_UPDATE` / 155 | parse | yes |
| `ALL_DATA` | 0x26 | (none) | `DEBUG_GET_ALL_DATA` / 38; Budsy `debugGetAllData = 38` | send (empty request, Buds+ to Buds Core only), parse (firmware version only), mask | yes (two non-BudsLink sources); see Notes |
| `DEBUG_SERIAL` (scrub) | 0x29 | `DEBUG_SERIAL` / 0x29 | `DEBUG_SERIAL_NUMBER` / 41 | mask (never requested) | yes |
| `CRADLE_SERIAL` (scrub) | 0xCD | `CRADLE_SERIAL` / 0xCD | `CRADLE_SERIAL_NUMBER` / 205 | mask | yes |
| `EQUALIZER` (removed) | **0x56** | `EQUALIZER` / 0x56 | **`RFTESTMODE` / 86** (also `HiddenCmds` `TWU_AT_CMD_ID_RF_TEST`); `EQUALIZER` is **134 (0x86)** | was send | **NO** |

Ids our code does not use but lists in the scrubber's `KNOWN_IDS` are all in the table. `0x56` was
also in `KNOWN_IDS`; it is removed (an unknown id is zeroed in a recording).

## Result

- **One id disagrees: `EQUALIZER` 0x56** (ours and BudsLink's) against `RFTESTMODE = 86`;
  GalaxyBudsClient's `EQUALIZER = 134` (0x86). It was a send. Disabled: `Request::SetEq` returns
  `MessageError::Disabled` and encodes nothing; the constant is deleted; no corrected value is
  on the wire. It comes back only after a hardware check of 0x86 on a real Galaxy Buds Pro.
- No other id we send or parse disagrees. No parse-only mismatch.
- This audit does not check payloads, only ids. Payload layouts are BudsLink's and
  stay `derived-upstream` until a device confirms them (`docs/devices.md`).

## Notes

- 0x8F (`STEREO_BALANCE`): both upstreams name the id `SET_HEARING_ENHANCEMENTS`. BudsLink's
  `setStereoBalance` sends `[0..32]` to it and enables it for models with `stereoPan`
  (`galaxyBudsSocket.js:751-755`). GalaxyBudsClient's enum names the id but the files read for
  this audit do not say what its payload is, so "the id is a balance setting" is BudsLink's
  claim alone. Left enabled: the ids agree and the setting is reversible and confirmed by the
  device (rules A4, A5). Worth a hardware check next to the equalizer one.
- The wire guard test (`every_encoded_request_uses_an_allowed_id`, `galaxy/messages/tests.rs`)
  fails if a `Request` ever encodes an id outside the 15 allowed ones, or any id in its denylist
  of test, power, reset, factory, debug, log, firmware-update and find-my-earbuds ids from
  GalaxyBudsClient's `SppMessageEnums.cs` and `HiddenCmds.cs`.

## Ids reused across generations

GalaxyBudsClient marks several ids with "prior:" names (`LegacyMsgIds`): older Galaxy Buds models use
some ids for other things. The table above checks the current `MsgIds` only. 0x82 (custom ambient
sound) and 0x83 (noise cancelling level) are such ids; they are reached only on models whose caps
allow them (`ambient_customize` and `noise_reduction_adjustments` are false for Buds, Buds+ and
Live), so they never reach those models.

## Wire guard

The audit is enforced in code, not only in this table: `dc-protocol` `galaxy/guard.rs` holds
`SENT_IDS` (the ids above marked "send") and `NEVER_SENT_IDS` (derived-doc, GalaxyBudsClient
`SppMessageEnums.cs` and `HiddenCmds.cs`, commit da9da27, 2026-12-01). `Request::frame` refuses an
id that is not in `SENT_IDS` and `frame::encode` refuses an id in `NEVER_SENT_IDS`.

## Second sources are data (added with the Sony guard)

The GalaxyBudsClient name and value of every id we send is stored beside the id in
`crates/dc-protocol/src/galaxy/guard.rs` (`SENT_IDS`, as `wire::Source`), and a test fails if an
entry has no second source or the second source disagrees. The Sony equivalent is
`docs/sony-id-audit.md`. Rule: `docs/engineering-rules.md`, section H.

## 0x26 `DEBUG_GET_ALL_DATA` (added 2026-12-09)

BudsLink does not send it, so it sits in its own list, `OTHER_SENT_IDS` in `guard.rs`, which needs
two other sources that agree, one of them `GalaxyBudsClient`. Sources:

- `GalaxyBudsClient` commit 591e7243a676065677c948d85ba343ebeaeeb2a6: `SppMessageEnums.cs:68`
  (`DEBUG_GET_ALL_DATA = 38`), sent on connect, every 12 s and after each status update
  (`HomePageViewModel.cs:31-46`); the reply is read in `DebugGetAllDataDecoder.cs`.
- Budsy (vedatkilic/galaxy-buds-mac) commit c2b4ebb50638daa320a05261831a57be6744d37e:
  `MessageId.swift:7` (`debugGetAllData = 38`), sent for its About screen (`BluetoothManager.swift:875`).
  Its README credits no other client; whether it was written from `GalaxyBudsClient` is not known.

It is a read with an empty payload. Until 0.1.10 it was on the never-send list with the other debug
ids; it was moved because both clients send it as an ordinary request. The reply holds the firmware
version and then both earbuds' Bluetooth addresses: we read only the version, and the scrubber
zeroes the whole payload.

The version is decoded only for the Buds+ to the Buds Core (three bytes, `VersionDataToString`);
`XX`, `0A` and the build prefix are written by the decoder, not sent by the earbuds. The first Buds
and the Buds3 and later use other layouts and are not asked. Not yet checked against a capture.

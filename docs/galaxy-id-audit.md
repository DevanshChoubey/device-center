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
| `SET_AMBIENT_MODE` | 0x80 | `SET_AMBIENT_MODE` / 0x80 | `SET_AMBIENT_MODE` / 128 (PairFree's `set_ambient_mode`, see "0x80 and 0x98") | send (Buds, Buds+ only) | yes (id and name) |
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
| `SET_NOISE_REDUCTION` | 0x98 | `SET_NOISE_REDUCTION` / 0x98 | `SET_NOISE_REDUCTION` / 152 (PairFree's `set_noise_reduction`, see "0x80 and 0x98") | send (Buds Live only) | yes (id and name) |
| `NOISE_REDUCTION` | 0x9B | `NOISE_REDUCTION_MODE_UPDATE` / 0x9B | `NOISE_REDUCTION_MODE_UPDATE` / 155 | parse | yes |
| `FIND_START` | 0xA0 | `FIND_MY_EARBUDS_START` / 0xA0 | `FIND_MY_EARBUDS_START` / 160 | send (five models, after a confirmation) | yes; see "Find my earbuds" |
| `FIND_STOP` | 0xA1 | `FIND_MY_EARBUDS_STOP` / 0xA1 | `FIND_MY_EARBUDS_STOP` / 161 | send, parse | yes; see "Find my earbuds" |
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
  fails if a `Request` ever encodes an id outside the 19 allowed ones, or any id in its denylist
  of test, power, reset, factory, debug, log and firmware-update ids, and the find-my-earbuds
  start that also rings worn earbuds (0xA6), from GalaxyBudsClient's `SppMessageEnums.cs` and
  `HiddenCmds.cs`. Until 2026-12-21 0xA0 and 0xA1 were on that denylist too.

## Ids reused across generations

GalaxyBudsClient marks several ids with "prior:" names (`LegacyMsgIds`): older Galaxy Buds models use
some ids for other things. The table above checks the current `MsgIds` only. 0x82 (custom ambient
sound) and 0x83 (noise cancelling level) are such ids; they are reached only on models whose caps
allow them (`ambient_customize` and `noise_reduction_adjustments` are false for Buds, Buds+ and
Live), so they never reach those three models. 0x84 (ambient level) does reach the Buds and the
Buds+: BudsLink (`GalaxyBuds.js:13`, `GalaxyBudsPlus.js:15`) and PairFree
(`data/samsung/devices.json:24`, `:65`, GalaxyBudsClient's `max_ambient_volume`) agree on the
id and on the highest step, 4 on the Buds and 2 on the Buds+ (3 with the extra-loud setting,
which we do not model, so 3 is refused). One thing is not explained: GalaxyBudsClient's feature
list for the Buds has `legacy_ambient_sound_volume_levels` (`devices.json:42`), and nothing read
says what it changes. Checked 2026-12-18; not verified on hardware.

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

## 0x80 `SET_AMBIENT_MODE` and 0x98 `SET_NOISE_REDUCTION` (added 2026-12-18)

The Buds and Buds+ (no mode byte, `ambientSound` only) set ambient sound on or off with 0x80, one
byte, 1 on and 0 off; the Buds Live (`noiseCancellation` only) sets noise cancelling with 0x98, the
same way. BudsLink picks the form by the model's features, mode byte first
(`galaxyBudsDevice.js:877-882`, `setAmbientSoundOnOff`, `setNCOnOff`, `galaxyBudsSocket.js:703-725`),
and `Request::SetNoiseControl` does the same. The ids are in `SENT_IDS` (`guard.rs`), added in their
own commit before the code that sends them.

Sources: BudsLink `galaxyBudsConfig.js:93`, `:105` (c7d169b). GalaxyBudsClient is not on disk;
the second source is PairFree (`sources/PairFree`, commit 46e760b) `data/samsung/messages.json:37`
(`set_ambient_mode`, number 128) and `:56` (`set_noise_reduction`, number 152), and
`docs/samsung/PROTOCOL.md:201-202`. PairFree says its names and decimal numbers are
GalaxyBudsClient's (`SppMessageEnums.cs`, commit 754b6fd); the upper-case names in `guard.rs` are
its ids upper-cased. A private note on a third client gives the same ids and one-byte payloads
(derived-private: PN-SAM-1). Neither id is on the never-send list.

Acknowledgements (0x42): PairFree's `SamsungSession.kt:691` (its table of what the
acknowledgement decoder reads) has 0x98 with the value 1 for on, so an acknowledgement
confirms it by value. 0x80 is not in that table and no source read says what its
acknowledgement holds, so `Request::acknowledged_by` never confirms it from an acknowledgement
alone; the push 0x81 or the next extended status has to. Not checked on hardware.

## Settings refused where the sources disagree (added 2026-12-18)

For the twelve models other than the Buds Pro, each existing request was compared with
PairFree's per-model data (GalaxyBudsClient's feature list and highest ambient step,
`devices.json`; Samsung's own apps, `PROTOCOL.md` sections 7, 12, 13). Where BudsLink and that
data differ for a model the request fails with `MessageError::NotPorted` and nothing is sent. The
list is in `crates/dc-protocol/src/galaxy/messages/send_gate.rs`, one comment per case; in short:

- ambient level: Live, Buds2, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4 (different maximums or
  only one source has it; the Buds2 Pro's maximum is a known doubt);
- noise cancelling level: Buds FE, Buds Core, Buds3 Pro, Buds3 FE, Buds4 Pro (BudsLink 0 to 4 or
  none, PairFree two levels or none);
- voice detection: Buds3 FE; one-earbud control: Buds2, Buds3; sidetone: Buds3; double tap for
  volume: Buds FE, Buds4 Pro; custom ambient sound: Buds3, Buds3 FE, Buds4, Buds4 Pro;
- touch and hold options: Buds3, Buds3 FE, Buds4, Buds4 Pro (four bytes or other codes); the
  option codes themselves are checked on every model (0 to 6 on the Buds, 1 to 6 elsewhere);
- noise cycle (0x79): Buds3 and Buds4 (newer layout); Buds2, Buds2 Pro and Buds Core accept only
  a cycle whose off and noise-cancelling bits agree on each side, because BudsLink writes
  `[off, ambient, anc]` and PairFree `[anc, ambient, off]`;
- mode byte (0x78): ambient on the Buds3, adaptive on the Buds3, Buds3 Pro and Buds3 FE.

The Buds Pro is unchanged except for the option-code check. It has the same noise cycle byte
order doubt; that is not changed here.

## Find my earbuds (added 2026-12-21)

Both earbuds beep until they are stopped. The tone is loud, so this is a sensitive action (rule A4).
0xA0 (start) and 0xA1 (stop) moved from `NEVER_SENT_IDS` to `SENT_IDS`. **0xA6
(`FIND_MY_EARBUDS_ON_WEARING_START`, 166) stays on the never-sent list for good**: it beeps in the ear
of someone who wears the earbuds. No request frames it and `frame::encode` refuses it.

**Sources** (facts only):

- GalaxyBudsClient, commit 9896f5e: `SppMessageEnums.cs:190-191`, `:196`; sent without a payload
  (`FindMyBudsPageViewModel.cs:39-53`): 0xA6 when the model has the `FmgRingWhileWearing` feature, else
  0xA0. `GalaxyBudsRFCommProtocol.md:192-193` lists both without parameters.
- BudsLink, commit a7fce99: `galaxyBudsConfig.js:108-110`, `setRingMyBuds`
  (`galaxyBudsSocket.js:889-899`): the same choice by `fmgRingWhileWearing`, no payload, 0xA1 for every
  model.
- Gadgetbridge, commit a0948ee1cbc2a870f91d313f8e37df5f524465f7: `GalaxyBudsProtocol.java:68-69`,
  `:321-324`: 0xA0 and 0xA1 without a payload, never 0xA6, for the Buds, Buds Live, Buds Pro, Buds2 and
  Buds2 Pro (`DeviceType.java:505-509`).
- Budsy (vedatkilic/galaxy-buds-mac), commit c2b4ebb: `MessageId.swift:35-38`,
  `BluetoothManager.swift:849-860`: on every model 0xA0 while no earbud is worn and 0xA6 while one is.

**Independence.** Gadgetbridge cites no other client in the files read, so with GalaxyBudsClient it is
the independent pair for five models. BudsLink says one of its Galaxy values is "from GBC"
(`GalaxyBudsPro.js:14`), so it may not be independent of GalaxyBudsClient; whether Budsy is, is not
known. PairFree (0ebba78, `data/samsung/messages.json:61-65`) has the same ids but takes them from
GalaxyBudsClient and is not counted. For the Buds+ only GalaxyBudsClient, BudsLink and Budsy show 0xA0,
none of them shown to be independent of the others, so rule H2 is not met and its start is refused.

| Model | Start | Why |
| :--- | :--- | :--- |
| Buds, Buds Live, Buds Pro | 0xA0 | GalaxyBudsClient, BudsLink, Gadgetbridge |
| Buds+ | refused | GalaxyBudsClient, BudsLink and Budsy send 0xA0 (see "Independence"). Missing: a source shown to be independent of them, or a capture |
| Buds2, Buds2 Pro | 0xA0 | Gadgetbridge, Budsy; GalaxyBudsClient below revision 9 (Buds2, `Buds2DeviceSpec.cs:31`) and 4 (Buds2 Pro, `Buds2ProDeviceSpec.cs:37`). On newer firmware GalaxyBudsClient and BudsLink send 0xA6, and Budsy says newer models ignore 0xA0 while worn. **Newer firmware may therefore ignore our start altogether**; `dcx` says the start is not confirmed and that it cannot show whether they beep |
| Buds FE, Core, Buds3, Buds3 Pro, Buds3 FE, Buds4, Buds4 Pro | refused | The start GalaxyBudsClient and BudsLink agree on is 0xA6; only Budsy sends 0xA0. Missing: a second independent source, or a capture, of 0xA0 on one of them |

A stop (0xA1) is sent to every model: all sources agree on it and it can only make them quiet.

**What the app does.**

- `DeviceManager::set`, and so the control channel, refuses a start; only
  `DeviceManager::find_earbuds` with a `Confirmation` naming the device and `FIND_EFFECT` sends it, once.
  `dcx set <device> find start` names Device, Model, Part and Effect and asks; without a terminal it
  refuses before the device manager starts. A stop asks nothing.
- A start is refused while an earbud is worn, and also when that is not known: no status on this link,
  a stale value, an unknown wear code, or an earbud that is not connected (so one lost earbud with the
  other switched off cannot be rung). GalaxyBudsClient only warns (`FindMyBudsPageViewModel.cs:79-91`).
- Nothing is known to confirm a start: GalaxyBudsClient's acknowledgement decoder has no layout for it.
  It always answers "not confirmed" and `dcx` says it cannot show whether they beep.
- The earbuds send 0xA1 themselves when they stop (`SppMessageReceiver.cs:79-80`). That confirms a stop;
  5 s without it is "not confirmed".
- The session sends one stop when an earbud is reported worn while it makes them beep, and one before it
  closes the link (GalaxyBudsClient does the latter, `MainWindow.axaml.cs:101-102`), waiting up to a
  second for the answer. `dcx` therefore stays open after a start and stops them on Enter, the end of
  input or Ctrl-C. If the link drops or the process is killed nothing can send the stop; `dcx set <device>
  find stop` does it on the next link.

**Muting one earbud** (0xA2 `MUTE_EARBUD`, two bytes, left and right, 1 muted; reply 0xA3 with the same
bytes: GalaxyBudsClient `FmgMuteEarbudEncoder.cs:14`, `MuteUpdateDecoder.cs`; Gadgetbridge
`GalaxyBudsProtocol.java:153-154`) is not sent and not decoded: both earbuds beep together and one stop
ends it.

None of this was checked on hardware.

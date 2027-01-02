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
| `LOW_LATENCY` | 0x85 | `AMBIENT_VOICE_FOCUS` / 0x85 (`LegacyMsgIds`, the 2019 Buds only) | `ADJUST_SOUND_SYNC` / 133 ("prior: AMBIENT_VOICE_FOCUS") | send (ten models, never the 2019 Buds) | yes (two non-BudsLink sources); see "0x85" |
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
| `EQUALIZER` | 0x86 | (0x56, wrong) | `EQUALIZER` / 134 | send (eleven models only, see "0x86") | GalaxyBudsClient and two captures; BudsLink is not a source |
| `EQUALIZER` (removed 2026-12-01) | **0x56** | `EQUALIZER` / 0x56 | **`RFTESTMODE` / 86** (also `HiddenCmds` `TWU_AT_CMD_ID_RF_TEST`); `EQUALIZER` is **134 (0x86)** | was send | **NO** |

Ids our code does not use but lists in the scrubber's `KNOWN_IDS` are all in the table. `0x56` was
also in `KNOWN_IDS`; it is removed (an unknown id is zeroed in a recording).

## Result

- **One id disagrees: `EQUALIZER` 0x56** (ours and BudsLink's) against `RFTESTMODE = 86`;
  GalaxyBudsClient's `EQUALIZER = 134` (0x86). It was a send. Disabled: `Request::SetEq` returns
  `MessageError::Disabled` and encodes nothing; the constant is deleted; no corrected value is
  on the wire. It comes back only after a hardware check of 0x86 on a real Galaxy Buds Pro.
  Update 2026-12-21: that sentence still binds the Buds Pro, where the write stays refused. 0x86 is
  sent to eight other models that have their own evidence (section "0x86" below). 0x56 stays
  forbidden everywhere.
  Update 2026-12-25: the Buds Pro, Buds Live and Buds+ take it too, so it is eleven models now (the same section).
- No other id we send or parse disagrees. No parse-only mismatch.
- This audit does not check payloads, only ids. Payload layouts are BudsLink's and
  stay `derived-upstream` until a device confirms them (`docs/devices.md`).

## Notes

- 0x8F (`STEREO_BALANCE`): both upstreams name the id `SET_HEARING_ENHANCEMENTS`. BudsLink's
  `setStereoBalance` sends `[0..32]` to it and enables it for models with `stereoPan`
  (`galaxyBudsSocket.js:751-755`). GalaxyBudsClient's enum names the id but the files read for
  this audit do not say what its payload is, so "the id is a balance setting" was BudsLink's
  claim alone. Read 2026-12-21 at commit 9896f5e: GalaxyBudsClient sends its `StereoBalance` as one byte to
  the same id (`EqualizerPageViewModel.cs:321`). Left enabled: the ids agree and the setting is reversible and confirmed by the
  device (rules A4, A5). Worth a hardware check next to the equalizer one.
- The wire guard test (`every_encoded_request_uses_an_allowed_id`, `galaxy/messages/tests.rs`)
  fails if a `Request` ever encodes an id outside the 22 allowed ones (19 in `SENT_IDS`, 3 in `OTHER_SENT_IDS`), or any id in its denylist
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
id that is not in `SENT_IDS`, `OTHER_SENT_IDS` (0x26, below) or `OFFICIAL_SENT_IDS` ("Settings of the newer models") and `frame::encode` refuses an id in `NEVER_SENT_IDS`.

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

Sources: BudsLink `galaxyBudsConfig.js:93`, `:105` (c7d169b). GalaxyBudsClient was not on disk on 2026-12-18
(read 2026-12-21 at commit 9896f5e: `SppMessageEnums.cs:158` `SET_AMBIENT_MODE = 128`, `:182` `SET_NOISE_REDUCTION = 152`,
both sent as one on/off value in `NoiseControlPageViewModel.cs:124`, `:126`);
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

## 0x85 `ADJUST_SOUND_SYNC`, low latency (added 2026-12-21)

Samsung's "Gaming mode" switch ("Minimize audio delay"): one byte, 1 on and 0 off. BudsLink has the id
only as the 2019 Buds' voice focus, so it sits in `OTHER_SENT_IDS` with two other sources, both read
2026-12-21:

- GalaxyBudsClient, commit 9896f5e: `Message/SppMessageEnums.cs:163` (`ADJUST_SOUND_SYNC = 133`), sent
  as one boolean byte (`Interface/ViewModels/Pages/AdvancedPageViewModel.cs:104-105`), acknowledged with
  one value byte (`Message/Decoder/AcknowledgementDecoder.cs:28`), and per model the feature
  `AdjustSoundSync` (`Model/Specifications/*DeviceSpec.cs`).
- PairFree, commit 0ebba78: `docs/samsung/PROTOCOL.md:410-422`, read from Samsung's own app of each
  model: "It writes message 133 with 1 or 0, the earbuds keep it, and their state reports it".

Independence: PairFree's message names, numbers and status parser are ported from GalaxyBudsClient and
do not count. The section cited does: it names the Samsung app read for each model, and its model list
differs from GalaxyBudsClient's in both directions, so neither was copied from the other. Both
projects go back to Samsung's software. Neither tried the switch on earbuds.

Where the status reports it: byte 10 on the Buds+ and byte 8 on the Buds Live and later, on every
revision (GalaxyBudsClient `ExtendedStatusUpdateDecoder.cs:299`, `:340`; PairFree `PROTOCOL.md:414`, and
`:278` for the Buds4 family, whose bytes 0 to 39 Samsung's plugin has in the same places). Every
recording in GalaxyBudsClient's tests has 0 there; nobody has published one with 1. 0 and 1 are
values, any other byte is no reading.

| Model | GalaxyBudsClient lists it | Samsung's app has it (PairFree) | read | write |
| :--- | :--- | :--- | :--- | :--- |
| Buds (2019) | no (0x85 is voice focus) | no | no | refused, not on the model |
| Buds+, Buds Live, Buds2, Buds2 Pro, Buds3, Buds3 Pro | yes | yes (`:412-413`) | yes | yes |
| Buds3 FE | yes | yes (`:421-422`) | yes | yes |
| Buds Core | no | yes (`:421-422`) | yes | yes, since 2026-12-24: a real one acknowledged it (Mr-L3gne/buds-studio a0ef0a2, `docs/PROTOCOLO.md` L489) |
| Buds Pro | no | yes (`:421-422`) | yes | yes, since 2026-12-25: Gadgetbridge has it for the model too |
| Buds FE | no | yes (`:412-413`) | yes | yes, since 2026-12-26: Samsung's app alone is enough |
| Buds4, Buds4 Pro | yes | not named in what PairFree read of the plugin | yes | refused |

A write is confirmed by the next extended status (rule H5), or by the acknowledgement with the value.
To enable a refused model: a capture of that model that shows the switch in its status and the 0x85
write, or a second source that names the model.

`GAME_MODE` 135 (0x87) is not sent. Samsung's apps send it while the switch is on to say a game is in
front, and the sources disagree on its payload: GalaxyBudsClient's `GalaxyBudsRFCommProtocol.md:96-102`
has one byte, 2 when the phone supports game mode; PairFree has bit 0 for the phone in use and bit 4 for
a game, as one byte in its code (`SamsungSession.kt:122-123`) and as a short in its notes
(`PROTOCOL.md:362`). So it is not known whether the switch alone shortens the delay from a computer.
GalaxyBudsClient offers it only while Samsung's own codec (SSC) is in use (`GameModeBehavior.cs:58-59`),
which its text says is the only case where it works. We show and set the switch and claim nothing about
the delay.

## Settings refused where the sources disagree (added 2026-12-18)

For the twelve models other than the Buds Pro, each existing request was compared with
PairFree's per-model data (GalaxyBudsClient's feature list and highest ambient step,
`devices.json`; Samsung's own apps, `PROTOCOL.md` sections 7, 12, 13). Where BudsLink and that
data differ for a model the request fails with `MessageError::NotPorted` and nothing is sent. The
list is in `crates/dc-protocol/src/galaxy/messages/send_gate.rs`, one comment per case; in short:

- ambient level: Live, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4 (different maximums or
  only one source has it; the Buds2 Pro's maximum is a known doubt). The Buds2 takes 0 to 2 since
  2026-12-21, see "Ambient level of the Buds2";
- noise cancelling level: Buds FE, Buds Core, Buds3 Pro, Buds3 FE (BudsLink 0 to 4 or none, PairFree
  two levels or none). The Buds4 Pro takes 0 to 4 since 2026-12-21: a real one acknowledged them
  (`crates/dc-protocol/src/galaxy/captures/buds4_pro_anc_level.txt`). The Buds3 Pro is close: an owner
  reports that BudsLink's level slider works on it (BudsLink issue 15, 2026-02-27), but one project's
  payload is one source; missing is a capture of `83 <level>` and `42 83 <level>`;
- voice detection: Buds3 FE; one-earbud control: Buds2, Buds3 and, since 2026-12-26, Buds3 Pro; sidetone: Buds3; double tap for
  volume: Buds FE, Buds4 (since 2026-12-21, see below), Buds4 Pro; custom ambient sound: Buds3, Buds3 FE, Buds4, Buds4 Pro, and since 2026-12-25 Buds2, Buds2 Pro, Buds FE, Buds Core and Buds3 Pro;
- touch and hold options: Buds3, Buds3 FE, Buds4, Buds4 Pro (four bytes or other codes); the
  option codes themselves are checked on every model (0 to 6 on the Buds, 1 to 6 elsewhere);
- noise cycle (0x79): Buds3 (newer layout; the Buds4 family since 2026-12-21, see below); until 2026-12-25 the Buds Pro (since
  2026-12-22), Buds2, Buds2 Pro and Buds Core accepted only a cycle whose off and noise-cancelling bits agree on each side, because BudsLink writes
  `[off, ambient, anc]` and PairFree `[anc, ambient, off]`;
- mode byte (0x78): ambient on the Buds3 (an owner reports that Samsung's app offers only Off and
  Noise Cancelling there, and that BudsLink's Transparency "does nothing": BudsLink issue 15,
  2026-03-20), adaptive on the Buds3 and Buds3 FE;
- low latency (0x85): Buds Pro (until 2026-12-25), Buds FE (until 2026-12-26), Buds4, Buds4 Pro (added 2026-12-21, see "0x85"; the Buds Core until 2026-12-24).

The Buds Pro was unchanged then except for the option-code check and low latency. Its noise cycle, which has the
same byte order doubt, is refused like the others' since 2026-12-22.

## Batteries, checked against recordings (added 2026-12-21)

Sources: hmarquez-solutions/omarchy-buds 74fde21 and matthewbpt/headphone-bridge e0af0c8, frame logs of
real Buds4 Pro (R640XXU0AZD2, status revision 4) and Buds2 (revision 11).

- The charging byte of a Buds4 Pro 0x61 is 43 (PairFree, GalaxyBudsClient), not 42 (BudsLink): it is
  0x04 with the right earbud in the case, as the next 0x60 says too. Byte 42 is 1 with both worn. The
  other models of the later layout stay unread: no recording of them has an earbud charging.
- The case byte of a 0x61 can be 0 seconds after a 0x60 gave 100 (Buds4 Pro; a Buds3 Pro owner reports
  the same). So a 0 there does not erase a level read on this link; it keeps its own time.

## Levels of the Buds2 Pro and Buds3 Pro (0x83, 0x84, added 2026-12-24)

- **Buds2 Pro, ambient 0 to 2:** GalaxyBudsClient, and a real one (furkanisikay/BudsSwitch 4e6f679, `docs/PROTOCOL.md` L122). The
  extra-loud step 3 is a setting of its own and is not written.
- **Buds3 Pro, ambient and noise cancelling 0 to 4:** Samsung's plugin (shu-vro/openbuds 80cc97a,
  `re/vendors/samsung/PROTOCOL.md` L183-184) and a real one (linziyou0601/galaxy-buds-mac-control f1ec18f, `README.md` L71).
  GalaxyBudsClient's table has 2 steps and none; the two with evidence of their own count.

**0x82 (custom ambient sound) was only shown since 2026-12-25,** but on the Buds Pro; since 2026-12-29 three more models take it in six bytes ("Settings of the newer models"). We send four bytes: on, left, right, tone.

- Buds2 Pro: a real one takes six, the last two kept as they were (BudsSwitch 4e6f679, `docs/PROTOCOL.md` L128, L144-146). GalaxyBudsClient and Gadgetbridge send four, and with four that pair filled in the
  other two by itself. One real pair alone is not enough for a change, so it is only shown.
- Buds3 Pro: six in Samsung's plugin, and the fourth is the conversation boost, not the tone (openbuds 80cc97a, `PROTOCOL.md` L185).
- Buds Core: six (buds-studio a0ef0a2, `docs/PROTOCOLO.md`, 12.2), and no answer to them was seen.
- Buds2: a real one did not answer (MacBuds f0df28a, 4.0). Buds FE: nobody shows a real one.
- Buds Pro: the owner tried every setting of this app on a real one (`docs/devices.md`), so its four bytes stay.

Opens each: the maker's app changing one value, with the bytes it sends and the status before and after.

## Ambient level of the Buds2 (0x84, added 2026-12-21)

`crates/dc-protocol/src/galaxy/captures/buds2_ambient_level.txt`: a real Buds2 acknowledges 0, 1 and 2,
each by its number, which confirms a write. The status reports the level in byte 23: headphone-bridge
(e0af0c8) and GalaxyBudsClient (`ExtendedStatusUpdateDecoder.cs:503`, 9896f5e) both read it there, and the
later statuses hold 1, the last level written. Not proven: no recorded Buds2 status holds a level other
than 1. BudsLink has no ambient volume for this model, so the capability table differs from it here on
purpose. The level 3 of the extra-loud setting is not written.

## Galaxy Buds On (SM-U600, added 2026-12-21)

Recognised by name only (`crates/dc-protocol/src/galaxy/buds_on.rs`): the colour ids 0x016B to 0x016D, which
no other model has, or the name "Galaxy Buds On" or "Galaxy Able" beside a Samsung service. The one source
is GalaxyBudsClient 9896f5e (`GalaxyBudsRFCommProtocol.md:302-318`). It describes a 63-byte status, but its
test frame is marked synthetic (`BudsOn/MessageTests.cs:22`) and BudsLink and PairFree do not have the
model. So no Samsung link is opened and no Samsung command is sent. If it also offers Google's Fast Pair
service it is read through that, as any unknown device is, and is not named. To add it: a recorded 0x61
and 0x60 of a real one, with the values Samsung's app shows.

## Adaptive and the noise cycle (added 2026-12-21)

Read again in BudsLink a7fce99, GalaxyBudsClient 9896f5e and PairFree 0ebba78. None was run, and
nothing here was tried on hardware by us.

Independence: PairFree's older Galaxy data comes from GalaxyBudsClient, so the two count as one there.
For the Buds4 family PairFree read Samsung's own plugin (`docs/samsung/PROTOCOL.md` section 12), and its
Buds3 Pro reports are owners' recordings; both are independent of GalaxyBudsClient, whose Buds4 data
comes from Samsung's app and firmware and from a recorded frame. BudsLink names no source.

### Adaptive, mode 3 of 0x78 (`NOISE_CONTROLS`)

All three give 3 as adaptive (BudsLink `galaxyBudsConfig.js:127-132`, GalaxyBudsClient
`Constants.cs:368-378`, PairFree `messages.json:32`). A 3 the earbuds report is read on every model
with the mode byte.

| Model | BudsLink | GalaxyBudsClient | Settable here |
|---|---|---|---|
| Buds3 | no | no | no |
| Buds3 Pro | yes (`GalaxyBuds3Pro.js:9`) | no (`Buds3ProDeviceSpec.cs`) | yes, see below |
| Buds3 FE | yes (`GalaxyBuds3Fe.js:9`) | no (`Buds3FeDeviceSpec.cs`) | no |
| Buds4 | yes (`GalaxyBuds4.js:9`) | yes (`Buds4DeviceSpec.cs:19`) | yes |
| Buds4 Pro | yes (`GalaxyBuds4Pro.js:9`) | yes (`Buds4ProDeviceSpec.cs:19`) | yes |

The Buds3 Pro: an owner's state (PairFree `data/samsung/reports/SM-R630_R630XXU0AZG2.txt`)
has adaptive in the touch-and-hold cycle on both sides (byte 21 = 0xbb), so the earbuds know the
mode. Settable since 2026-12-21: jcarmog/galaxybook-settings (277defa) writes `78 03` to this model
(`daemon/galaxybudsd.py:46`, `:69`, `:368`) and its author reports that a real one (R630XXU0AZG2)
acknowledges it (`PLAN.md:74-81`); BudsLink writes the same. GalaxyBudsClient has no adaptive for this
model, so neither took it from there. This is an owner's report, as for the equalizer on this model,
not a recording. A recording would still be better: on a Buds3 Pro with Adaptive
chosen in Samsung's app, byte 12 of a 0x61 state = 3 or a 0x77 update with 3; best, Samsung's app
sending `78 03` and the earbuds' `42 78 03`. The Buds3 FE needs the same. PairFree offers adaptive on no model.

### The noise cycle: state byte 21 and 0x79

Newer order, each side: 1 ambient, 2 adaptive, 4 off, 8 noise cancelling. In byte 21 the right
earbud is the low four bits and the left the high four; 0x79 takes two bytes, left then right.

| Model | Read | Written | Why |
|---|---|---|---|
| Buds4 Pro | newer | newer | All three agree on both (BudsLink `galaxyBudsSocket.js:385-393`, `:815-848`; GalaxyBudsClient `ExtendedStatusUpdateDecoder.cs:468-479`, `TouchAndHoldNoiseControlsEncoder.cs:16-22`; PairFree `PROTOCOL.md:302-303`, `SamsungSession.kt:565-576`). Recorded state: 0x9a (`Buds4Pro_rev4.bin`) |
| Buds4 | newer | newer | GalaxyBudsClient and PairFree (Samsung's plugin) agree on both; BudsLink reads the newer order but would write the legacy form (its config lacks the flag). No recording |
| Buds3 Pro | newer | newer, since 2026-12-25 | Two recorded states hold 0x99 and 0xbb, with bits the old order lacks. Writing: GalaxyBudsClient's encoder leaves the ambient bit out (`:35-45`: ambient and off is 4, noise cancelling and ambient 8), BudsLink's keeps it, PairFree waits for a report |
| Buds3 FE | not read | refused | BudsLink and PairFree read the newer order, GalaxyBudsClient the old; no recording. Writing as the Buds3 Pro |
| Buds3 | not read | refused | BudsLink and GalaxyBudsClient read the old order, PairFree the newer; no recording |

A side with fewer than two modes is refused: GalaxyBudsClient says only cycles of two or more are
valid (`Constants.cs:383-384`). The acknowledgement echoes the request
(`TouchAndHoldNoiseControlsAckParameter.cs:18-22`).

To settle the Buds3 family, a capture must hold a 0x61 state after the cycle was set in Samsung's app
to ambient and off on the left and noise cancelling and ambient on the right (newer order: 0x59;
old order: 0x36), and the 0x79 the app sent for it (expected `05 09`; `04 08` if GalaxyBudsClient's
encoder is right).

### Double tap for volume (0x95) on the Buds4

Refused since 2026-12-21; it was sent before. BudsLink lists it (`GalaxyBuds4.js:18`), but
GalaxyBudsClient dropped it: "R540XXU0AZK2 [...] has no SET_SIDE_DOUBLE_TAP handler"
(`GalaxyBudsClient.Tests/Buds4Pro/DeviceSpecTests.cs:12-18`, and no `DoubleTapVolume` in
`Buds4DeviceSpec.cs`). PairFree's row for the model (`devices.json:686`) is GalaxyBudsClient's older list
(754b6fd), not a second source for it. The status byte is still read. To enable it, a capture of a
Buds4 must show 0x95 sent, byte 32 of the next 0x61 state following it, and the volume changing on a
double tap: an acknowledgement alone proves nothing, as this firmware acknowledges 0x82 and ignores it.

### Byte order of 0x79 on the Buds Pro, Buds2, Buds2 Pro and Buds Core (rewritten 2026-12-22)

Decided on 2026-12-25 for `[anc, ambient, off]`, see "Opened on 2026-12-25". What follows is how it stood before.

Each side is three bytes, left first. The sources disagree on the first and the last:

| Source | Order | What it is worth |
| :--- | :--- | :--- |
| BudsLink a7fce99, `galaxyBudsSocket.js:794-813` | `[off, ambient, anc]` | code; no recording |
| GalaxyBudsClient 9896f5e, `TouchAndHoldNoiseControlsEncoder.cs:47-53`, `TouchAndHoldNoiseControlsAckParameter.cs:25-34` | `[anc, ambient, off]` | code; no recording |
| Gadgetbridge a0948ee, `GalaxyBudsProtocol.java:526-535`, labels in `arrays.xml:3320-3330` | `[anc, ambient, off]` | code; offered for the Buds Pro, Buds2 and Buds2 Pro. Its comments credit notes in its issue 2642, which could not be read here |
| PairFree 0ebba78, `SamsungSession.kt` | `[anc, ambient, off]` | GalaxyBudsClient's, not counted |
| MacBuds f0df28a (`memoliertorerr/MacBuds`), `docs/PROTOCOL.md:402-408` | `[anc, ambient, off]` | GalaxyBudsClient's order, tried on a real Buds2: "`42 79` + the six flags", "changed". It gives neither the bytes written nor byte 21 after them, so it does not show which order the earbuds read |

So two sources stand against one, nothing recorded settles it, and noise cancelling first is only the likelier
order. The acknowledgement cannot tell: it repeats the bytes it was sent. The reading of byte 21 is not in
doubt (bit 0 off, bit 2 noise cancelling, all sources).

Until 2026-12-22 the Buds Pro was sent every cycle in BudsLink's order, so with the other order "ambient and off"
would have become "ambient and noise cancelling" and been called confirmed. Now it takes what the other three
take: a cycle whose off and noise cancelling are both in or both out on each side, where the orders give the same
bytes. Any other is refused before a byte is sent, and the cycle the earbuds report is still shown. The byte
order itself is unchanged. The app changes one earbud at a time, so from the usual "ambient and noise
cancelling" on both sides it can make no change that is taken; `dcx`, which sets both at once, can.

**The check that settles it** (the owner's Buds Pro, with device-center 0.1.17, which still sends it): set
ambient and off on both earbuds, disconnect, connect again and read the cycle, which is byte 21 of the new
0x61 (`01 01 00 01 01 00` is sent).

- Byte 21 is **0x33** (ambient and off): off comes first, our order is right.
- Byte 21 is **0x66** (ambient and noise cancelling): noise cancelling comes first, our order is reversed.

The value shown before the new connection proves nothing: it is the acknowledgement's.

### Found in the audit of 2026-12-22 and left open

- **Sidetone (0x8B) and custom ambient sound (0x82), Buds2**: MacBuds f0df28a (`docs/PROTOCOL.md`, section 4.0) saw no
  answer to either on a real one, and both had changed on the next connection. If ours behaves so, a change that
  worked is called "not confirmed".
- **Ambient level with "extra loud"**: GalaxyBudsClient 9896f5e (`GetEffectiveAmbientSoundVolumeMax`) allows one more
  step on the Buds+ (from revision 9), Buds2 Pro (from 13) and Buds3 Pro. A Buds+ that reports 3 reads as an error
  here and its level cannot be changed.
- **0x79 below revision 8 on the Buds Pro**: GalaxyBudsClient sends three bytes, one set for both earbuds
  (`NoiseControlModeDualSide`). We always send six.

## Opened on 2026-12-25

Two separate sources for the model, the command and the values are enough now, without real earbuds
(`docs/engineering-rules.md`); the equalizers got extra care, because the wrong command was once sent to a Buds Pro. Nobody is
known to have tried the rows marked *, and the app and `dcx` say so. GBC is GalaxyBudsClient `b5906c4`; GB is Gadgetbridge `a0948ee`.

| Model | Setting | Bytes | Source A | Source B |
| :--- | :--- | :--- | :--- | :--- |
| Buds Pro *, Buds Live *, Buds+ * | equalizer | one byte, 0 to 5, as `86` | "The three that nobody is known to have tried", under "0x86" | the same |
| Buds Pro * | low latency | `85 01`, 1 or 0 | GB `GalaxyBudsProtocol.java` L96, L416-419 and its page for the model | Samsung's app of the model (`atticmgr`, PairFree, "Gaming mode") |
| Buds Pro *, Buds2, Buds2 Pro, Buds Core | every set of the noise cycle | `79`, each side `[anc, ambient, off]` | GBC `TouchAndHoldNoiseControlsEncoder.cs` L18-46; GB L526-535 | real ones: furkanisikay/BudsSwitch `4e6f679` (Buds2 Pro), MacBuds `f0df28a` (Buds2), Mr-L3gne/buds-studio `a0ef0a2` `PROTOCOLO.md` L252-257 (Buds Core) |
| Buds3 Pro * | noise cycle, with Adaptive | `79`, two bytes, newer order | shu-vro/openbuds `80cc97a` `PROTOCOL.md` L187, L244 (Samsung's app of the model) | GBC, as corrected since 9896f5e |

- **How separate they are.** No project of the table credits another for these. That GB, GBC and JojiiOfficial each worked
  alone cannot be proven for the **Buds Live and Buds+: the weakest rows**. The Buds (2019) stay closed: two bytes, with a meaning for Dolby that
  nobody checked, and the same doubt.
- **The order of the cycle.** BudsLink alone has it the other way round, in one function for all four models, and real Buds2 and Buds2 Pro show it wrong. The
  owner's Buds Pro can still check it (section "Byte order of 0x79" below): a set of ambient and off must read `33` in byte 21 after a new
  connection. The app compares what the earbuds report, so a wrong order would end as "not confirmed" at the next status.
- **Off alone and noise cancelling alone** are not sent on these four.

### Settled on 2026-12-26

One official source is enough now (`docs/engineering-rules.md`, H2).

- **Buds FE, low latency: opened.** Samsung's app for the model (`pearlmgr`) has the Gaming mode switch on its Labs screen and writes message 133
  with 1 or 0 (Omega-Destroyer/PairFree `629c134` `docs/samsung/PROTOCOL.md` L412-414). Nobody is known to have tried it, and the app and `dcx` say so. The
  Buds4 and Buds4 Pro stay closed: PairFree read their app and names no such switch.
- **Buds3 Pro, noise control with one earbud: closed.** Samsung's plugin sends `on` alone (shu-vro/openbuds `80cc97a` `PROTOCOL.md` L186); ZASAonSK/Pinna
  (`9c74af4`, `BudsModel.swift` L64), tried on a real one, sends `00 00 on`. We sent `on`. It is still shown. One recording of `6F` settles it.
- **Buds3 Pro, touch and hold: two options left.** Every source has 1 for the voice assistant and 2 for noise control. From 3 on they differ:
  Samsung's plugin has interpreter, mindfulness and Spotify, the others volume and Spotify. Those are neither offered nor named; one in use is shown as
  its number. The same holds for the Buds3 and Buds3 FE since 2026-12-29.

## Settings of the newer models (added 2026-12-29)

`crates/dc-protocol/src/galaxy/messages/more.rs`, `BASES`: every model and message with its source; a test fails without one. The ids are `guard::OFFICIAL_SENT_IDS`. Sources, facts only:

- **PF**: Omega-Destroyer/PairFree `67877f4` (GPL-3.0), its reading of Samsung's own apps, `docs/samsung/PROTOCOL.md` sections 12 and 13 and `data/samsung/devices.json` (`samsung_app`).
- **OB**: shu-vro/openbuds `db6d2ca` (GPL-3.0), its reading of Samsung's Buds3 Pro app, `re/vendors/samsung/PROTOCOL.md`.
- Real pairs: MacBuds `f0df28a` (Buds2), BudsSwitch `4e6f679` (Buds2 Pro), buds-studio `a0ef0a2` (Buds Core, beside the app of that model), Pinna `9c74af4` (Buds3 Pro, over Bluetooth LE).

| Message | Setting | State byte | Models | Source |
| :--- | :--- | :--- | :--- | :--- |
| `6C` 1 or 0 | the earbuds pause when one is taken out | 46 | Buds3 *, Buds3 Pro *, Buds4 Pro * | PF L342, L462; OB L209 |
| `6E` 0 on, 1 off | calls in the earbuds when worn | 34, 0 is on | Buds FE *, Buds Core, Buds2 Pro, Buds3 Pro *, Buds3 FE *, Buds4 *, Buds4 Pro * | PF L448 and the lists; OB L208; buds-studio L485; Buds2 Pro: GBC `Buds2ProDeviceSpec.cs` L38 and BudsSwitch L134 |
| `48` 1 or 0 | clearer calls | 44 | Buds2 Pro | GBC `Buds2ProDeviceSpec.cs` L27 and BudsSwitch L135 |
| `DE` 1 or 0 | siren detection; turning it off asks first | 53 on the Buds3 Pro, else 52 | Buds3 Pro *, Buds4 Pro *, T1 * | OB L192; PF L343, L463 |
| `D9` 1 or 0 | adaptive volume | 50 | Buds3 Pro *, T1 * | OB L196; PF L343 |
| `DA` 1 or 0 | sound fitted to the ear | 49, any value but 0 is on | Buds4 *, Buds4 Pro * | PF L352: "218: 1 on, 0 off", for these two models by name (`ADJUST_SOUND_FIT` of the app). The 2 and 4 that play a sound on the Buds3 Pro (OB) are never built |
| `6A`, two bytes | voice boost, even volume | 57, 58; on the Buds3 Pro 58, 59 from revision 3 | Buds3 Pro *, Buds4 *, Buds4 Pro * | OB L154, L197; PF L353 |
| `82`, six bytes | custom ambient sound | 29 to 31, 36, 37, 40 | Buds3 Pro *, Buds4 Pro * (the fourth byte is the conversation boost); Buds Core (it is the tone, and bytes 36 and 37 go back as they are) | OB L185; PF L313; buds-studio L488 |
| `90` | touch at all, single, double, triple, hold, double and hold in calls; then swipe and two bytes more on the newest | 10, a bit for each | seven bytes: Buds2, Buds2 Pro, Buds Core, Buds FE *; ten: Buds3 Pro, Buds4 *, Buds4 Pro *, T1 * | Buds2: GBC `Buds2DeviceSpec.cs` L26 and MacBuds L411, L526; Buds2 Pro: GBC `Buds2ProDeviceSpec.cs` L35 and BudsSwitch L129; buds-studio L492; OB L203; PF L315 |
| `92`, four bytes | touch and hold, then the assistant of each side | 11; the assistant in 57 (Buds3), 59, or 60 (Buds3 Pro from revision 4) | Buds3 *, Buds3 Pro *, Buds3 FE *, Buds4 *, Buds4 Pro *, T1 * | OB L204; PF L317, L450 |
| `89` nine gains, `86 06`, `69` to read | own equalizer curve | the preset in 9 (6) | Buds3 Pro *, Buds4 *, Buds4 Pro *, T1 * | OB L174, L193-194; PF L330, L339 |

\* nobody is known to have tried it on a real one of the model, and the app and `dcx` say so.

- **GBC** is timschneeb/GalaxyBudsClient `b5906c4` (GPL-3.0), which lists the settings of each model. BudsSwitch and MacBuds took the numbers and places from it and then changed them on a real pair and read them back; GBC
  takes nothing from either. So the two are not two readings of Samsung's app: one says what the model has and how it is sent, the other that a real pair does it. No change rests on a real pair alone (a test).
- **What travels together goes back as it was.** `6A`, `82`, `90` and `92` carry several settings. The bytes beside the change are what the earbuds last reported on this link; if one was not
  reported, nothing is sent.
- **The Buds3 Pro's touch lock is only shown.** A real one ignored `90` with a 0 in front (Pinna `docs/PROTOCOL.md` L75-81, over Bluetooth LE). The gestures are turned off one by one.
- **The curve.** The bands go out before the choice of the curve on the Buds3 Pro and after it on the Buds4 family, as each app does. What a step is in dB is in no source, so the app does not say
  decibels. The curve is asked for after the first status; one that was never reported is not written. The earbuds forget it when they turn off, and nothing is sent again by itself.
- **Charging** is byte 43 on the Buds3, Buds3 Pro, Buds3 FE, Buds Core and Buds4 as well (PF L295, L412, L441, L443, L456; OB L142). BudsLink reads 42, which is head tracking.
- **Samsung T1** (SM-R545) is a new model from PF alone: `devices.json` L1001-L1048 and the Buds4 family's state. Its noise cycle is closed: the list does not say whether each side has one.
  **Only shown:** noise control (the app shows no card for it on this model, L1047; PF offers it by its own reasoning) and the noise cancelling level (the list names it, L1028, and nobody gives the number of levels).
  Open, each named by the model's own list: the ambient level (highest 4, L1044 of its own entry), the equalizer, balance and sidetone (one form for every model of the app, PF L284-285 and section 8), siren, adaptive volume,
  touch and the own curve.
- **Closed:** `6E` on the Buds2 (a real one takes it and never says so, so a change would always read "not confirmed"); `82` on the Buds2 and Buds FE and `90` on the Buds3 and Buds3 FE (no
  source of the app, and the programs that have them follow GalaxyBudsClient); the own curve on the Buds3 and Buds3 FE (6 or 7 for the choice; no trial, because these earbuds do not say their
  firmware to us, and a yes would outlive an update); the pause on the Buds3 FE (its app has no such switch, PF L445-449).
- **Not built, and only the owner can open it:** neck stretch reminder (`C9`, a health function), loud noise reduction and the noise monitor (`49`, hearing protection), the hearing test and Adapt Sound
  (`67`, `CC`), the fit test (`9D`, a sound in the ear), extra loud ambient sound (`96`, a raised limit), seamless connection (`AF`, which chooses devices), the power-off timer of the H1 (`6B`).
- **Samsung H1** (SM-U700) is not in the table. It is a headset with one battery, and the pages of Galaxy Buds are drawn for a left and a right earbud.

## 0x86 `EQUALIZER` (added 2026-12-21)

0x56 is still never sent. The equalizer write is 0x86 (134) with one byte: 0 off, 1 bass boost, 2 soft,
3 dynamic, 4 clear, 5 treble boost. It goes only to the models `send_gate::equalizer` lists; on every
other model `Request::SetEq` is `MessageError::Disabled` and nothing is sent. The nine-band custom curve
(137) and the custom preset go to the models of "Settings of the newer models" since 2026-12-29.

GalaxyBudsClient (commit 9896f5eac3bee0a45e4e29f1fceb265dce0935f7) gives the id
(`SppMessageEnums.cs:164`) and the payload (`Encoder/SetEqualizerEncoder.cs:17-36`) for every model.
134 is not one of its `LegacyMsgIds`, so no older meaning of the id is known. The table is about the
other source.

| model | sent? | second source |
| :--- | :--- | :--- |
| Buds2 | yes | Capture: `galaxy/captures/buds2_equalizer.txt`, all six values, each acknowledged |
| Buds4 Pro | yes | Capture: `galaxy/captures/buds4_pro_equalizer.txt`, all six values, each acknowledged |
| Buds2 Pro | yes | Owner's report: Gadgetbridge commit 84e452bd6b8dc8b313b51fcfe1f5111db4863a48 (same id, one byte, 0 to 5; the author lists the equalizer as working and lists untested items apart) |
| Buds3 Pro | yes | Two owners' reports of the write acknowledged: akafrmn/omarchy-galaxy-buds-pro pull request 6 (firmware R630XXU0AZG2, bass boost and off) and jcarmog/galaxybook-settings `PLAN.md`, commit 277defa475e134eb60904e8b74f4d7c108158b3d |
| Buds4 | yes | Samsung's own Buds4 plugin, as PairFree read it: `docs/samsung/PROTOCOL.md:321-323`, commit 0ebba78 (134, the same numbering, 6 is custom) |
| Buds Pro | yes, since 2026-12-25 | See "The three that nobody is known to have tried" |
| Buds (2019) | no | Another payload, below; no report from real earbuds read |
| Buds Core | yes, since 2026-12-24 | A real one answered `42 [86 01]`, and 1 in the next status (Mr-L3gne/buds-studio a0ef0a2, `docs/PROTOCOLO.md` L455) |
| Buds3 | yes, since 2026-12-24 | A real one answers `[134, 02]` (Sliv3er/Silverbud fd579bb, `docs/PROTOCOL.md` L117) |
| Buds FE | yes, since 2026-12-24 | Two owners: agentsc07/buds-sidekick 0c9cc51, `docs/research/buds-hardware-findings.md` L16; Oak-Master/PerfectSound bed3636, `README.md` L20 |
| Buds+, Buds Live | yes, since 2026-12-25 | The same; that their sources are independent is not proven |
| Buds3 FE | no | None besides GalaxyBudsClient |

How independent these are:

- The two captures are bytes real earbuds sent and answered, recorded by matthewbpt/headphone-bridge
  (commit e0af0c874141ed715eb6491fb80c1ed91ccb2659). In a third file there, Samsung's own app set
  treble boost on the Buds2 and the next status had 5 at byte 9, the byte we read.
- The Buds2 Pro and Buds3 Pro projects may have taken the id from GalaxyBudsClient. What counts is
  that real earbuds took the write. Only bass boost and off are named one by one for the Buds3 Pro.
- PairFree's section 6 (messages) comes from GalaxyBudsClient and is not a second source. Its section
  12 (Buds4) is its own reading of Samsung's plugin and is. The Buds4 has no capture of its own.
- Budsy, OtoControl, galaxy-buds-suite and GalaxyHub derive from GalaxyBudsClient. LiveBudsCli,
  the `galaxy_buds_rs` crate and Gadgetbridge's Buds Live code use the same id, but say neither where
  it is from nor that the equalizer was tried on real earbuds. Until 2026-12-25 they were not counted; see the next section.

What confirms a write (rule H5): the acknowledgement 0x42 `[0x86, value]`, seen after each of the
twelve captured writes. The earbuds sent no status of their own after it: the preset shows in the
extended status at the next connect. An acknowledgement with another value, or none, confirms nothing. For
the Buds4 and Buds2 Pro the form is GalaxyBudsClient's `AcknowledgementDecoder.cs` and their
siblings' captures; if one answers in another way the write ends as not confirmed.

The first Buds (2019) take two bytes in GalaxyBudsClient, `[on, type]`: type 5 to 9 for the five
presets and 0 to 4 for their Dolby variants (`GalaxyBudsRFCommProtocol.md:104-125`). Gadgetbridge
sends the same. Whether it got that from GalaxyBudsClient is not known, and neither names a check on
real earbuds. A one-byte write must not be sent to them.

The custom preset is 7 in GalaxyBudsClient for the Buds3 and Buds4 families, and 6 in Samsung's plugin
and on a real Buds4 Pro and Buds3 Pro. We never send it; read back, it shows as an unrecognised value.

### The three that nobody is known to have tried (2026-12-25)

The Buds Pro, Buds Live and Buds+. The number is 0x86 only, with one byte, 0 to 5. Each source was opened again at the line. They are data
at `send_gate::EQUALIZER_BASIS`, each of the kind "two separate sources"; a model without its entry is refused.

| Model | Source A | Source B |
| :--- | :--- | :--- |
| Buds Pro | tommie/pygalaxybuds `2ba710a` (MIT), written for this model alone: `requests.py` L23-24, `device.py` L11-17, L122-131 | Gadgetbridge `a0948ee`: `GalaxyBudsProtocol.java` L80, L436-437, `devicesettings_galaxy_buds_pro.xml` L120-123, `arrays.xml` L3258-3274 |
| Buds Live | Gadgetbridge, the same lines, `devicesettings_galaxy_buds_live.xml` L14-15 | JojiiOfficial/GalaxyBuds-rs `e9e6492` (GPL-3.0): `ids.rs` L7, `simple.rs` L47-49, `bud_property.rs` L158-168 |
| Buds+ | GalaxyBuds-rs, the same lines, and the preset it reads for this model (`extended_status_updated.rs` L103) | GalaxyBudsClient `b5906c4`: `SppMessageEnums.cs` L164, `SetEqualizerEncoder.cs` L22-33 |

- **Independence.** For the Buds Live and Buds+ it is **not proven**: none of these projects credits another or says where its
  numbers come from, and all could go back to GalaxyBudsClient or its author's early notes. The coordinator keeps the two
  open knowing this (2026-12-25). For the Buds Pro, pygalaxybuds names Samsung's app of the model (`atticmgr`) as what it does the work of.
- **No reading of Samsung's app** was found that gives the number, the length and the values for one of these three. PairFree read the apps
  of all three, but its equalizer section comes from GalaxyBudsClient; shu-vro/openbuds has it for the Buds3 Pro, and PairFree
  for the Buds4 family. So none of the three is called official here.
- zamelek/sm-r190 `3e71de2` (`AGENTS.md` L123), an app for the Buds Pro alone, has 0x86 with 0 to 5 too. It names
  Samsung's app 6.0.26031351 and GalaxyBudsClient as references and does not say which gave this line, so it is not counted.
- **Before a change** the session wants the preset from the earbuds' own status; without it, or with one of a link that is gone, nothing
  is sent. The acknowledgement or the next status confirms it. The Sound page says at the equalizer that nobody is known to
  have tried it on the model.

### What would settle the refused models

- **Buds Pro** (sent since 2026-12-25; this would prove it): a capture (`btmon`, or a phone's HCI log) from a real one where one frame,
  `fd 04 00 86 01 1f a1 dd`, is sent and the earbuds answer 0x42 with `86 01`; after a reconnect the
  extended status has 1 at byte 9; the same for the values 2 to 5 and for off
  (`fd 04 00 86 00 3e b1 dd`); and the earbuds keep their name and link throughout, which 0x56 broke.
  A log of Samsung's own app changing the preset does as well and sends nothing of ours.
  Gadgetbridge issue 2642 (codeberg.org, about the SM-R190) seems to report a working equalizer, but
  the site could not be reached for this check, only a search engine's extract, so it is not
  counted. Reading it first-hand is the cheapest next step.
- **Buds+, Buds Live** (sent, not proven) and **Buds3 FE**: the same capture on that model.
- **Buds (2019)**: a log of Samsung's own app choosing each preset, with Dolby on and off, showing both
  bytes, the acknowledgement and the extended status after it (bytes 10 and 11).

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

Buds3 Pro, found 2026-12-21: akafrmn/omarchy-galaxy-buds-pro (16c86a0, `CONTRIBUTING.md`, "Open problem")
measured 0xA0 and 0xA1 on a real one: quiet chirps at once and the loud melody after about 3 s. With
Budsy that makes two sources for the bytes. Still refused: 0xA0 plays the loud melody after about 3 s,
and nothing proves that the check for a worn earbud protects ears on this model. To enable it, a
recording must show what a real one does with 0xA0 while an earbud is worn, and that the earbuds
report "worn" at once when an earbud is put in during the ringing.

A stop (0xA1) is sent to every model: all sources agree on it and it can only make them quiet.

**What the app does.**

- `DeviceManager::set`, and so the control channel, refuses a start; only
  `DeviceManager::find_earbuds` with a `Confirmation` naming the device and `FIND_EFFECT` sends it, once.
  `dcx set <device> find start` names Device, Model, Part and Effect and asks; without a terminal it
  refuses before the device manager starts. A stop asks nothing.
- A start is refused while an earbud is worn, and also when that is not known: no status on this link,
  a stale value, an unknown wear code, or an earbud that is not connected (so one lost earbud with the
  other switched off cannot be rung). The first Buds have no wear code for "not connected": there a battery of 0
  says it, and a wear byte no source lists makes the wear unknown (both since 2026-12-22; before, the first
  read as "not worn" and the second left the older reading in place). GalaxyBudsClient only warns (`FindMyBudsPageViewModel.cs:79-91`).
- Nothing is known to confirm a start: GalaxyBudsClient's acknowledgement decoder has no layout for it.
  It always answers "not confirmed" and `dcx` says it cannot show whether they beep.
- The earbuds send 0xA1 themselves when they stop (`SppMessageReceiver.cs:79-80`). That confirms a stop;
  5 s without it is "not confirmed".
- The session sends one stop when an earbud is reported worn while it makes them beep, and one before it
  closes the link (GalaxyBudsClient does the latter, `MainWindow.axaml.cs:101-102`), waiting up to a
  second for the answer. `dcx` therefore stays open after a start and stops them on Enter, the end of
  input or Ctrl-C. If the link drops or the process is killed nothing can send the stop; `dcx set <device>
  find stop` does it on the next link.
- Since 2026-12-22 (the coordinator, for hearing safety) an unknown wear code while they may beep sends one stop too, as
  the earbud may be in an ear. "Not connected" does not: a lost earbud may only be out of range.
- **Both earbuds back in the case.** By the coordinator's ruling of 2026-12-21 that ended the beeping, with nothing
  sent. No source shows that they fall silent in the case, and after it an earbud put in was not protected. **Changed
  by the coordinator on 2026-12-22 for hearing safety:** one stop is sent, and an earbud that goes in is still
  answered with a stop until the earbuds' own 0xA1, on the next link too. If that stop is never answered the app
  no longer shows the sound, so the next start is not held up.

**Muting one earbud** (0xA2 `MUTE_EARBUD`, two bytes, left and right, 1 muted; reply 0xA3 with the same
bytes: GalaxyBudsClient `FmgMuteEarbudEncoder.cs:14`, `MuteUpdateDecoder.cs`; Gadgetbridge
`GalaxyBudsProtocol.java:153-154`) is not sent and not decoded: both earbuds beep together and one stop
ends it.

None of this was checked on hardware.

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **Galaxy Buds (2019) voice focus** (`85`): GalaxyBudsClient and Gadgetbridge both have it; whether they are independent was not checked, and `85` means low latency on other models. Not built.
- Buds3, Buds3 FE and Buds4 closed rows: nothing new.

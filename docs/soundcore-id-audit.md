# Soundcore command id audit

Every command the Soundcore port sends, checked against a second source: the id, and the bytes after
it. Written 2026-12-05. The lists are in `crates/dc-protocol/src/soundcore/guard/lists.rs` (`SENT_IDS`,
`NEVER_SENT`, `OFF_MODELS`, `OFF_PRESETS`, `OFF_FLAGS`); that file is the authority and `soundcore/guard/tests.rs`
checks it.

**Result.** 15 command ids are sent, to the Liberty 4 NC only, all with a second source. The Liberty 5
Pro is recognised and sent nothing. Touch lock (`0x0486`) and one equalizer preset (Rock) are shown but
not set. The low battery prompt is off on firmware that does not have it. 16 ids or ranges are never sent, and any id that is on
no list is refused. No device of ours has answered any of this: the owner has no Soundcore hardware.

The guard works in two steps: the id lists for every frame to the earbuds (`frame::encode`), then the
model, preset and setting lists (`Request::frame`, which the session uses for every frame). Only the recording
scrubber builds frames without the id lists (`frame::assemble`): it must be able to mask a recorded
command that we never send.

## Sources

BudsLink is the first source: `soundcore/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the
others were read on 2026-12-05. Only names, values and captured frames were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| PairFree `docs/soundcore/CMM2_COMMANDS.md`, `PROTOCOL_RESEARCH_2026_11_13.md` | `46e760b` | GPL-3.0 | Yes: read from the vendor's app 3.3.0 |
| PairFree `data/soundcore/reports/A3947_04.88.txt` | `46e760b` | GPL-3.0 | Yes: the state of a user's Liberty 4 NC, firmware 04.88 |
| A published log of a Liberty 4 NC, firmware 08.61, Linux, 2026-10-13 ([file](https://github.com/user-attachments/files/33368475/runtime-soundcore-liberty4nc-raw.log), from [BudsLink pull request 130](https://github.com/maniacx/BudsLink/pull/130)) | | | A real device's answers. BudsLink sent the commands, so it shows what the earbuds accept, not what else they might |
| Gadgetbridge (Codeberg) `SoundcoreProtocolImplV1.java`, `SoundcoreLiberty4NCProtocol.java` | `87c7c32` | AGPL-3.0 | Appears so |
| OpenSCQ30 `lib/src/devices/soundcore/a3947*` | `c395747` | GPL-3.0 | **No** for the equalizer: BudsLink's is ported from it. Used only to find contradictions |
| chaika1h/DeskHub, gauss256/soundcore-easychat-pause | `27befc9`, `7bab934` | AGPL-3.0, none stated | Used only for the Liberty 5 Pro |

A masked excerpt of the log is committed as
`crates/dc-protocol/src/soundcore/captures/liberty_4_nc_08.61.txt`; its header says what was changed and
left out. `soundcore/captures.rs` rebuilds every write in it with our encoders.

## Sent

"Where" is the line in PairFree's copy of the vendor's command table. The last column is how the bytes
after the id were checked.

| Id | BudsLink name | Vendor's name | Where | Bytes |
| :--- | :--- | :--- | :--- | :--- |
| `0x0101` | `GET_STATE` | x, a0() | [L9](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L9) | empty |
| `0x017F` | `GET_LDAC` | getDeviceSoundQualityCallBack | [L20](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L20) | empty |
| `0x0B01` | `GET_DEVICES` | S0, L() | [L83](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L83) | empty |
| `0x0681` | `SET_SOUND_MODES` | setAncDetailsCallback | [L75](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L75) | 7 bytes: capture, and the vendor's A3947 builder field by field |
| `0x0186` | `SET_AUTO_POWER_OFF` | setMoreAutoPowerOffCallback | [L24](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L24) | on, time index: capture (`01 02` is 30 minutes) |
| `0x0481` | `SET_BUTTON_ACTION` | setCustomBtnDetailsCallback | [L64](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L64) | side, press, action: capture, all four presses and both sides |
| `0x0682` | `SET_AMBIENT_CYCLE` | setCustomBtnAncSelectedCallback | [L76](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L76) | the modes in the low half, the high half as reported: capture, and see below |
| `0x0387` | `SET_EQUALIZER` | N0, o() | [L61](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L61) | 93 bytes with the compressed curve: capture, 7 frames rebuilt byte for byte |
| `0x1086` | `sound-leak-compensation` | setLeakySwitchCallback | [L116](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L116) | one byte, 0 or 1: capture |
| `0x1085` | `gaming-mode` | setMediaModeSwitchCallback | [L115](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L115) | one byte, 0 or 1: capture |
| `0x0183` | `touch-tone` | setMoreTouchToneCallback | [L22](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L22) | one byte, 0 or 1: capture |
| `0x0286` | `surround-sound` | set3DEffectCallback | [L53](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L53) | one byte, 0 or 1: capture |
| `0x0181` | `auto-play-pause` | setMoreWearDetectionCallback | [L21](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L21) | one byte, 0 or 1: capture |
| `0x018C` | `wearing-tone` | setInEarToneCallback | [L26](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L26) | one byte, 0 or 1: capture |
| `0x1082` | `low-battery-prompt` | setLowBatteryAlertSwitchCallback | [L112](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L112) | one byte, 0 or 1: capture |

The high half of the `0x0682` byte is the noise cycle for one earbud alone (OpenSCQ30), and a Liberty 4 NC
reported different halves (`37`, PairFree). BudsLink overwrites both with the same modes; we keep the high
half as reported, so a change does not touch what the user did not ask for.

An equalizer write turns HearID off, as upstream and OpenSCQ30 do. The hearing profile is sent back as
the earbuds reported it. `dcx set … soundcore --help` says so.

## The state (`0x0101`, 159 bytes)

Two captured Liberty 4 NC states (firmware 04.88 and 08.61) are 159 bytes and decode sensibly. How each
offset is known:

- **Seen changing in the log after a write of that setting:** the equalizer block, the sound modes, dual
  connection (147), the volume limit (150).
- **Checked by PairFree against the vendor's parser for this model:** the rest, up to the touch lock byte
  (156) in app 3.3.0 and the low battery prompt (157) in 5.0.35.
- **Never seen changing:** the eight on/off bytes and the touch controls. In the log each was set back before
  the next state. If an offset were wrong, the write would show `Not confirmed`.

## Off

| What | Why |
| :--- | :--- |
| Everything on the Liberty 5 Pro (A3956) | BudsLink gives it the Liberty 4 NC's 159-byte state. BudsLink's own [pull request 153](https://github.com/maniacx/BudsLink/pull/153) (tested on firmware 03.52), PairFree, DeskHub and soundcore-easychat-pause all have a tagged state of another length, and other sound mode bytes |
| Changing touch lock (`0x0486`) | The id is in BudsLink, OpenSCQ30 and PairFree (which follows OpenSCQ30), not in the vendor's table; Gadgetbridge uses `0x0483`. The captured earbuds answer `0x0486`, but no capture shows the setting change. BudsLink's independence of OpenSCQ30 is not shown for it |
| Setting the Rock preset (17) | The last two bands are +4 and +5 dB in BudsLink, OpenSCQ30 and Gadgetbridge, and +3 and +3 dB in the vendor's app 3.3.0. The name is shown. The other 21 presets agree |
| The low battery prompt, except on firmware 03.81 to 03.99 and 04.81 or newer | The vendor's app has it only there |
| Volume limit, LDAC, dual connection and paired devices | Read only (owner ruling, 2026-11-30) |

## Never sent

| Id | Name | What it does |
| :--- | :--- | :--- |
| `0x018F` | setPowerOffCallback | power off |
| `0x0189` | CMD_POWER_OFF | power off |
| `0x01B0` | resetSleepTimeCallback | resets the sleep record |
| `0x01FF` | setSoundQualityCallBack | switches LDAC; the earbuds reconnect |
| `0x0382` to `0x0386` | setHearIdDetails to the HearID write 03 86 | writes, tests or resets the HearID hearing profile |
| `0x0388` to `0x0389` | startOrCancelPersonalAnc, resetPersonalAnc | runs or resets the personal noise cancelling test |
| `0x0482` to `0x0484` | resetCustomBtn, setCustomBtnResponse, setOldCustomBtn | resets or replaces every touch control |
| `0x0502` | getDeviceReportLogCallback | asks for the earbuds' log |
| `0x0581` to `0x0582` | deleteUserData | deletes user data |
| `0x0B81` to `0x0B85` | disconnectMacDevice to makeDeviceSearchedStatus | disconnects, connects or forgets a paired device, switches dual connection, or makes the earbuds discoverable |
| `0x0D81` to `0x0D89` | setDailyCare and setNeckPosture commands | health tracking of other models |
| `0x0F81` to `0x0F86` | editDongleName to setDongleLPWRSwitch | changes the pairing of a dongle |
| `0x1084` | startInEarCalibrateCallback | starts an in-ear calibration |
| `0x1089` | setFindDeviceCallback | plays a loud sound from the earbuds |
| `0x2081` to `0x2086` | setHearProtect commands, getWearCheckTest | changes the hearing protection (volume limiter) |
| `0xFF01` to `0xFFFF` | BetaDataCollection, IrSensor and charging box commands | factory and beta test commands |

The names are the vendor's, from the same table, except `0x0189`, which is Gadgetbridge's. `0x0581` is the
deletion of user data in the vendor's app; Gadgetbridge sends it at connect as a "session init". We do not.

## Not settled

- Whether the earbuds answer a second `01 01` on one link, which confirms a write. In the log every one
  follows a new connection. If they do not, writes show `Not confirmed` (`docs/devices.md`, step 1).
- Older firmware may send a shorter state (PairFree infers it from the vendor's app; no recording). Every
  reading would then say the layout is not supported, and nothing would be written.

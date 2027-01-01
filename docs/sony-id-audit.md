# Sony command id audit

Every Sony command device-center sends, checked against a second source. Written 2026-12-01 after
the Galaxy equalizer incident (`docs/incidents/2026-12-01-galaxy-rf-test-mode.md`), mirroring
`docs/galaxy-id-audit.md`, and corrected the same day: the first version used the GitHub mirror of
Gadgetbridge, which stopped in 2024, and read "Gadgetbridge does not implement this variant" as
"Gadgetbridge disagrees". The tables are taken from
`crates/dc-protocol/src/sony/guard/lists.rs` (`SENT_COMMANDS`, `DISABLED_COMMANDS`, `NEVER_SENT`);
that file is the authority and a test per list keeps it honest.

Provenance (`derived-doc`, read 2026-12-01):

- Ours and BudsLink: `sonyConfig.js` (`PayloadTypeV1T1`, `PayloadTypeV1T2`, `PayloadTypeV2T1`,
  `PayloadTypeV2T2`, `BatteryType`, `ValueType`), `sonySocketV1.js`, `sonySocketV2.js`, commit
  `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.
- Gadgetbridge (`Freeyourgadget/Gadgetbridge` on Codeberg, AGPL-3.0, so only names and values are
  taken, no code): `PayloadTypeV1.java`, `PayloadTypeV2.java`, `SonyProtocolImplV1.java`,
  `SonyProtocolImplV2.java`, `SonyProtocolImplV2Test`, commit
  `e5507037086e5dd7388a47f731f8ed80f03a1823` (2026-11-29). Every row below was read again there.
- mos9527/SonyHeadphonesClient `libmdr` (MIT), commit `40f6d291f6c746e25096fd2a8fbd03302966ac1c`.
  Its tables are generated from definitions taken out of the vendor app.
- Plutoberth/SonyHeadphonesClient `Client/Constants.h` (MIT, v1 only), commit
  `5620e8ed5deccb957338b54e371b215146080819`.
- Captures from real Sony devices are published in mos9527/SonyHeadphonesClient,
  https://github.com/mos9527/SonyHeadphonesClient/tree/40f6d291f6c746e25096fd2a8fbd03302966ac1c/tests
  (MIT, read 2026-12-05): a WF-1000XM5 on firmware 6.1.0 (captured 2026-08-03), a WF-LC900 on 2.0.3
  (2026-08-27 and 2026-09-08) and a WH-1000XM3 on 4.5.2 (2026-10-08). They hold received frames only,
  so they show what a device sent, not which command it was answering. No entry cites them yet, and
  we have no capture of our own, so no entry has an `Observed` source. (Until 2026-12-05 this page
  said that no capture existed.)

Added 2026-12-21 (`derived-doc`, all three read that day):

- [Sony-Sound-Studio](https://github.com/OP22007/Sony-Sound-Studio) (MIT), commit
  `c089ec8fa7766f6f0b5f0931c96be37a60739fcd`: `src-tauri/src/discovery.rs`,
  `docs/research/v2-ncasm-19-schema.md`, `docs/compatibility/evidence.md`. Its author wrote both
  settings to a WH-1000XM6 on firmware 3.1.5 and read them back, so it counts as a device record,
  not as another copy of the vendor table.
- mos9527/SonyHeadphonesClient at a later commit, `6d6296ad48e02d58a9d1eb65a6f546a3a8069824`
  (2026-12-08): `HeadphonesV2.cpp`, `docs/device-support/`, `tests/WF-LC900-2.0.3*`.
- `bose-earshot` also has a Sony module; it is untested on Sony hardware and follows mos9527, so it
  is not used as a source.

Only names, ids, numbers and layouts were taken from them, no code.

**How independent the sources are.** BudsLink's `sonySocketV2.js` credits mos9527 and Gadgetbridge.
Where BudsLink and mos9527 agree on v2, BudsLink has copied the vendor-derived table correctly; that
is weaker than two separate implementations agreeing. A capture from a real device is still the
final word on those rows.

A Sony command is identified by dialect (v1 or v2), message kind (Command 1 or 2), opcode and the
sub-id byte after it: the same opcode means different things, for example `0x22` is power off on
v1 and the battery request on v2. The guard checks all four, in production, at
`frame::encode` and at `v1::Request::payload` / `v2::payload`. Order: never-sent, then sent, then
disabled, then not listed (refused, fail closed).

## Sent: two sources agree

60 commands. A test fails if a row has no second source that gives the same opcode and sub-id.

### Second source: Gadgetbridge

| dialect | kind | opcode | sub | BudsLink name | Gadgetbridge name / sub-id | Gadgetbridge builder |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v1 | C1 | 0x00 | 0x00 | `PTV1T1.CONNECT_GET_PROTOCOL_INFO / ValueType.FIXED` | `PayloadTypeV1.INIT_REQUEST` / 0x00 | SonyHeadphonesProtocol.encodeInit |
| v1 | C1 | 0x04 | 0x02 | `PTV1T1.CONNECT_GET_DEVICE_INFO / ValueType.FW_VERSION` | `PayloadTypeV1.FW_VERSION_REQUEST` / 0x02 | SonyProtocolImplV1.getFirmwareVersion |
| v1 | C1 | 0x10 | 0x00 | `PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.SINGLE` | `PayloadTypeV1.BATTERY_LEVEL_REQUEST` / 0x00 | SonyProtocolImplV1.getBattery/encodeBatteryType |
| v1 | C1 | 0x10 | 0x01 | `PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.DUAL` | `PayloadTypeV1.BATTERY_LEVEL_REQUEST` / 0x01 | SonyProtocolImplV1.getBattery/encodeBatteryType |
| v1 | C1 | 0x10 | 0x02 | `PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.CASE` | `PayloadTypeV1.BATTERY_LEVEL_REQUEST` / 0x02 | SonyProtocolImplV1.getBattery/encodeBatteryType |
| v1 | C1 | 0x56 | 0x01 | `PTV1T1.EQ_EBB_GET_PARAM` | `PayloadTypeV1.EQUALIZER_GET` / 0x01 | SonyProtocolImplV1.getEqualizer/setEqualizerPreset |
| v1 | C1 | 0x58 | 0x01 | `PTV1T1.EQ_EBB_SET_PARAM` | `PayloadTypeV1.EQUALIZER_SET` / 0x01 | SonyProtocolImplV1.getEqualizer/setEqualizerPreset |
| v1 | C1 | 0x66 | 0x02 | `PTV1T1.NC_ASM_GET_PARAM / type 0x02` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET` / 0x02 | SonyProtocolImplV1.getAmbientSoundControl/setAmbientSoundControl |
| v1 | C1 | 0x68 | 0x02 | `PTV1T1.NC_ASM_SET_PARAM / type 0x02` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET` / 0x02 | SonyProtocolImplV1.getAmbientSoundControl/setAmbientSoundControl |
| v1 | C1 | 0xF6 | 0x03 | `PTV1T1.SYSTEM_GET_PARAM / pause when taken off` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET` / 0x03 | SonyProtocolImplV1.getPauseWhenTakenOff/setPauseWhenTakenOff |
| v1 | C1 | 0xF8 | 0x03 | `PTV1T1.SYSTEM_SET_PARAM / pause when taken off` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET` / 0x03 | SonyProtocolImplV1.getPauseWhenTakenOff/setPauseWhenTakenOff |
| v1 | C1 | 0xF6 | 0x04 | `PTV1T1.SYSTEM_GET_PARAM / auto power off` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET` / 0x04 | SonyProtocolImplV1.getAutomaticPowerOff/setAutomaticPowerOff |
| v1 | C1 | 0xF8 | 0x04 | `PTV1T1.SYSTEM_SET_PARAM / auto power off` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET` / 0x04 | SonyProtocolImplV1.getAutomaticPowerOff/setAutomaticPowerOff |
| v1 | C1 | 0xF6 | 0x05 | `PTV1T1.SYSTEM_GET_PARAM / speak-to-chat` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET` / 0x05 | SonyProtocolImplV1.getSpeakToChatEnabled/setSpeakToChatEnabled |
| v1 | C1 | 0xF8 | 0x05 | `PTV1T1.SYSTEM_SET_PARAM / speak-to-chat` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET` / 0x05 | SonyProtocolImplV1.getSpeakToChatEnabled/setSpeakToChatEnabled |
| v1 | C1 | 0xFA | 0x05 | `PTV1T1.SYSTEM_GET_EXTENDED_PARAM / speak-to-chat` | `PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_GET` / 0x05 | SonyProtocolImplV1.getSpeakToChatConfig/setSpeakToChatConfig |
| v1 | C1 | 0xFC | 0x05 | `PTV1T1.SYSTEM_SET_EXTENDED_PARAM / speak-to-chat` | `PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_SET` / 0x05 | SonyProtocolImplV1.getSpeakToChatConfig/setSpeakToChatConfig |
| v1 | C1 | 0xE6 | 0x02 | `PTV1T1.AUDIO_GET_PARAM / DSEE` | `PayloadTypeV1.AUDIO_UPSAMPLING_GET` / 0x02 | SonyProtocolImplV1.getAudioUpsampling/setAudioUpsampling |
| v1 | C1 | 0xE8 | 0x02 | `PTV1T1.AUDIO_SET_PARAM / DSEE` | `PayloadTypeV1.AUDIO_UPSAMPLING_SET` / 0x02 | SonyProtocolImplV1.getAudioUpsampling/setAudioUpsampling |
| v1 | C2 | 0x46 | 0x01 | `PTV1T1.VPT_GET_PARAM (sent as COMMAND_2) / voice notifications` | `PayloadTypeV1.VOICE_NOTIFICATIONS_GET` / 0x01 | SonyProtocolImplV1.getVoiceNotifications/setVoiceNotifications |
| v1 | C2 | 0x48 | 0x01 | `PTV1T1.VPT_SET_PARAM (sent as COMMAND_2) / voice notifications` | `PayloadTypeV1.VOICE_NOTIFICATIONS_SET` / 0x01 | SonyProtocolImplV1.getVoiceNotifications/setVoiceNotifications |
| v2 | C1 | 0x00 | 0x00 | `PTV2T1.CONNECT_GET_PROTOCOL_INFO / ValueType.FIXED` | `PayloadTypeV1.INIT_REQUEST` / 0x00 | SonyHeadphonesProtocol.encodeInit |
| v2 | C1 | 0x04 | 0x02 | `PTV2T1.CONNECT_GET_DEVICE_INFO / ValueType.FW_VERSION` | `PayloadTypeV1.FW_VERSION_REQUEST` / 0x02 | SonyProtocolImplV1.getFirmwareVersion |
| v2 | C1 | 0x22 | 0x00 | `PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE` | `PayloadTypeV2.BATTERY_LEVEL_REQUEST` / 0x00 | SonyProtocolImplV2.getBattery/encodeBatteryType, SonyProtocolImplV2Test |
| v2 | C1 | 0x22 | 0x01 | `PTV2T1.POWER_GET_STATUS / BatteryType.DUAL` | `PayloadTypeV2.BATTERY_LEVEL_REQUEST` / 0x01 | SonyProtocolImplV2.getBattery/encodeBatteryType, SonyProtocolImplV2Test |
| v2 | C1 | 0x22 | 0x09 | `PTV2T1.POWER_GET_STATUS / BatteryType.DUAL_THD` | `PayloadTypeV2.BATTERY_LEVEL_REQUEST` / 0x09 | SonyProtocolImplV2.getBattery/encodeBatteryType, SonyProtocolImplV2Test |
| v2 | C1 | 0x22 | 0x0A | `PTV2T1.POWER_GET_STATUS / BatteryType.CASE_THD` | `PayloadTypeV2.BATTERY_LEVEL_REQUEST` / 0x0A | SonyProtocolImplV2.getBattery/encodeBatteryType, SonyProtocolImplV2Test |
| v2 | C1 | 0x56 | 0x00 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ` | `PayloadTypeV1.EQUALIZER_GET` / 0x00 | SonyProtocolImplV2.getEqualizer/setEqualizerPreset, SonyProtocolImplV2Test |
| v2 | C1 | 0x58 | 0x00 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ` | `PayloadTypeV1.EQUALIZER_SET` / 0x00 | SonyProtocolImplV2.getEqualizer/setEqualizerPreset, SonyProtocolImplV2Test |
| v2 | C1 | 0x66 | 0x15 | `PTV2T1.NCASM_GET_PARAM / type 0x15` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET` / 0x15 | SonyProtocolImplV2.getAmbientSoundControl/setAmbientSoundControl |
| v2 | C1 | 0x66 | 0x17 | `PTV2T1.NCASM_GET_PARAM / type 0x17` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET` / 0x17 | SonyProtocolImplV2.getAmbientSoundControl/setAmbientSoundControl |
| v2 | C1 | 0x68 | 0x15 | `PTV2T1.NCASM_SET_PARAM / type 0x15` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET` / 0x15 | SonyProtocolImplV2.getAmbientSoundControl/setAmbientSoundControl |
| v2 | C1 | 0x68 | 0x17 | `PTV2T1.NCASM_SET_PARAM / type 0x17` | `PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET` / 0x17 | SonyProtocolImplV2.getAmbientSoundControl/setAmbientSoundControl |
| v2 | C1 | 0xF6 | 0x0C | `PTV2T1.SYSTEM_GET_PARAM / speak-to-chat` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET` / 0x0C | SonyProtocolImplV2.getSpeakToChatEnabled/setSpeakToChatEnabled |
| v2 | C1 | 0xF8 | 0x0C | `PTV2T1.SYSTEM_SET_PARAM / speak-to-chat` | `PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET` / 0x0C | SonyProtocolImplV2.getSpeakToChatEnabled/setSpeakToChatEnabled |
| v2 | C1 | 0xFA | 0x0C | `PTV2T1.SYSTEM_GET_EXT_PARAM / speak-to-chat` | `PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_GET` / 0x0C | SonyProtocolImplV2.getSpeakToChatConfig/setSpeakToChatConfig |
| v2 | C1 | 0xFC | 0x0C | `PTV2T1.SYSTEM_SET_EXT_PARAM / speak-to-chat` | `PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_SET` / 0x0C | SonyProtocolImplV2.getSpeakToChatConfig/setSpeakToChatConfig |
| v2 | C1 | 0x26 | 0x05 | `PTV2T1.POWER_GET_PARAM / auto power off` | `PayloadTypeV2.AUTOMATIC_POWER_OFF_GET` / 0x05 | SonyProtocolImplV2.getAutomaticPowerOff/setAutomaticPowerOff |
| v2 | C1 | 0x28 | 0x05 | `PTV2T1.POWER_SET_PARAM / auto power off` | `PayloadTypeV2.AUTOMATIC_POWER_OFF_SET` / 0x05 | SonyProtocolImplV2.getAutomaticPowerOff/setAutomaticPowerOff |
| v2 | C1 | 0xE6 | 0x01 | `PTV2T1.AUDIO_GET_PARAM / DSEE` | `PayloadTypeV1.AUDIO_UPSAMPLING_GET` / 0x01 | SonyProtocolImplV2.getAudioUpsampling/setAudioUpsampling |
| v2 | C1 | 0xE8 | 0x01 | `PTV2T1.AUDIO_SET_PARAM / DSEE` | `PayloadTypeV1.AUDIO_UPSAMPLING_SET` / 0x01 | SonyProtocolImplV2.getAudioUpsampling/setAudioUpsampling |

### Second source: mos9527 (and others where named)

A second client builds the same request. For the writes, the bytes after the sub-id match too.

| dialect | kind | opcode | sub | BudsLink name | second source | lines read |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v1 | C1 | 0x06 | 0x00 | `PTV1T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED` | [`GetSupportFunction (06 00, CommonCapabilityInquiredType::FIXED_VALUE = 0x00)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L1638) | mos9527 ProtocolV1T1.hpp L1638-1643, L350-354; HeadphonesV1.cpp L44 sends it |
| v1 | C1 | 0x66 | 0x01 | `PTV1T1.NC_ASM_GET_PARAM / type 0x01 (noise cancelling only)` | [`NcAsmInquiredType::NOISE_CANCELLING = 0x01`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L630) | mos9527 ProtocolV1T1.hpp L630; HeadphonesV1.cpp L283-284 sends GetNcAsmParam 0x01; Plutoberth/SonyHeadphonesClient Client/Constants.h NC_ASM_INQUIRED_TYPE::NOISE_CANCELLING = 1 (commit 5620e8ed5deccb957338b54e371b215146080819) |
| v1 | C1 | 0x66 | 0x03 | `PTV1T1.NC_ASM_GET_PARAM / type 0x03 (ambient only)` | [`NcAsmInquiredType::AMBIENT_SOUND_MODE = 0x03`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L632) | mos9527 ProtocolV1T1.hpp L632; HeadphonesV1.cpp L288-289; Plutoberth/SonyHeadphonesClient Client/Constants.h AMBIENT_SOUND_MODE = 3 (commit 5620e8ed5deccb957338b54e371b215146080819) |
| v1 | C2 | 0x36 | 0x01 | `PTV1T2.PERI_GET_PARAM / list` | [`PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT = 0x01`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T2.hpp#L81) | mos9527 ProtocolV1T2.hpp L81; HeadphonesV1.cpp L234-235 sends GetPeripheralParam 0x01 |
| v2 | C1 | 0x06 | 0x00 | `PTV2T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED` | [`ConnectGetSupportFunction (06 00, ConnectInquiredType::FIXED_VALUE = 0x00)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3654) | mos9527 ProtocolV2T1.hpp L3654-3659, L561-565; HeadphonesV2.cpp L33 sends it |
| v2 | C1 | 0x22 | 0x08 | `PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE_THD` | [`PowerInquiredType::BATTERY_WITH_THRESHOLD = 0x08`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1334) | mos9527 ProtocolV2T1.hpp L1334; HeadphonesV2.cpp L316-319 sends it when the device lists BATTERY_LEVEL_WITH_THRESHOLD; BudsLink sonySocketV2.js L235, L1383-1384 |
| v2 | C1 | 0x22 | 0x02 | `PTV2T1.POWER_GET_STATUS / BatteryType.CASE` | [`PowerInquiredType::CRADLE_BATTERY = 0x02`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1328) | mos9527 ProtocolV2T1.hpp L1328; HeadphonesV2.cpp L332-335; BudsLink sonySocketV2.js L280, L1395-1396 |
| v2 | C1 | 0x66 | 0x19 | `PTV2T1.NCASM_GET_PARAM / type 0x19 (adaptive ambient)` | [`NcAsmInquiredType::MODE_NC_ASM_DUAL_NC_MODE_SWITCH_AND_ASM_SEAMLESS_NA = 0x19`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1142) | mos9527 ProtocolV2T1.hpp L1142; HeadphonesV2.cpp L111-118 sends it; BudsLink sonySocketV2.js L1421-1422 |
| v2 | C1 | 0x66 | 0x16 | `PTV2T1.NCASM_GET_PARAM / type 0x16` (dual/single noise cancelling) | [`NcAsmInquiredType::MODE_NC_ASM_DUAL_SINGLE_NC_MODE_SWITCH_AND_ASM_SEAMLESS = 0x16`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1139) | mos9527 ProtocolV2T1.hpp L1139, reply L5725-5744 (`6d6296a`); duckysilicon/BudsLink `61fb995` sends it to a real WH-1000XM4C. Read 2026-12-21; see "WH-1000XM4C" below |
| v2 | C1 | 0x66 | 0x22 | `PTV2T1.NCASM_GET_PARAM / type 0x22 (ambient seamless)` | [`NcAsmInquiredType::ASM_SEAMLESS = 0x22`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1144) | mos9527 ProtocolV2T1.hpp L1144; HeadphonesV2.cpp L120-123 sends it; Gadgetbridge SonyProtocolImplV2.java L785 (e5507037, Codeberg) parses a reply of type 0x22; BudsLink sonySocketV2.js L1427-1428 |
| v2 | C1 | 0x68 | 0x22 | `PTV2T1.NCASM_SET_PARAM / type 0x22 (ambient seamless)` | [`NcAsmSetParamAsmSeamless (68 22 type valueChange totalEffect ambientSoundMode level)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L5998) | mos9527 ProtocolV2T1.hpp L5998-6010; HeadphonesV2.cpp L430-439; byte layout matches BudsLink setAmbientSoundControl (sonySocketV2.js L431-446) |
| v2 | C1 | 0xF6 | 0x01 | `PTV2T1.SYSTEM_GET_PARAM / pause when taken off` | [`SystemInquiredType::PLAYBACK_CONTROL_BY_WEARING = 0x01`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1589) | mos9527 ProtocolV2T1.hpp L1589; HeadphonesV2.cpp L273-274 sends F6 01; Gadgetbridge SonyProtocolImplV2.java L1192 parses the F7 01 reply; BudsLink sonySocketV2.js L857-860 |
| v2 | C1 | 0xF8 | 0x01 | `PTV2T1.SYSTEM_SET_PARAM / pause when taken off` | [`SystemSetParamCommon (F8 01 on=0x00, off=0x01)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9813) | mos9527 ProtocolV2T1.hpp L9813-9820, ProtocolV2.hpp L54-57 (ON = 0x00, OFF = 0x01), HeadphonesV2.cpp L905-912; Gadgetbridge SonyProtocolImplV2.java L506-515 sends F8 01 (on?00:01); BudsLink sonySocketV2.js L877-883 |
| v2 | C1 | 0xF6 | 0x03 | `PTV2T1.SYSTEM_GET_PARAM / button modes left right` | [`SystemInquiredType::ASSIGNABLE_SETTINGS = 0x03`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787) | mos9527 ProtocolV2T1.hpp L521, L1591, struct L8787; HeadphonesV2.cpp L231-232 sends it; BudsLink sonySocketV2.js L689-697. Read only when the T1 list names 0xF3 |
| v2 | C1 | 0xF8 | 0x03 | `PTV2T1.SYSTEM_SET_PARAM / button modes left right` | [`SystemSetParamAssignableSettings (type 0x03, counted Preset list)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9771) | mos9527 ProtocolV2T1.hpp L523, L1359-1387, struct L9771-9780; HeadphonesV2.cpp L850-852 sends it; BudsLink sonySocketV2.js L715-724 |
| v2 | C1 | 0x66 | 0x30 | `PTV2T1.NCASM_GET_PARAM / ambient sound button` | [`NcAsmInquiredType::NC_AMB_TOGGLE = 0x30`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L5173) | mos9527 ProtocolV2T1.hpp L446, L1145, struct L5173; HeadphonesV2.cpp L251 sends it; BudsLink sonySocketV2.js L726-733. Read only when the T1 list names 0x69 |
| v2 | C1 | 0x68 | 0x30 | `PTV2T1.NCASM_SET_PARAM / ambient sound button` | [`NcAsmSetParamNcAmbToggle (type 0x30, Function 0x01-0x04)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L6114) | mos9527 ProtocolV2T1.hpp L448, L890-896, struct L6114; HeadphonesV2.cpp L465-468 sends it; BudsLink sonySocketV2.js L762-786 |
| v2 | C1 | 0x26 | 0x04 | none (BudsLink sends 05 to every device) | [`PowerInquiredType::AUTO_POWER_OFF = 0x04`](https://github.com/mos9527/SonyHeadphonesClient/blob/6d6296ad/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1330) | mos9527 ProtocolV2T1.hpp L1330, reply L7045-7056; HeadphonesV2.cpp L260-264 sends it when the T1 list names 0x24; docs/device-support/WF-C700N.md: a real WF-C700N lists 0x24 and answered |
| v2 | C2 | 0x36 | 0x00 | `PTV2T2.PERI_GET_PARAM / classic Bluetooth` | [`PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT = 0x00`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L334) | mos9527 ProtocolV2T2.hpp L334, L43; HeadphonesV2.cpp L149-156 sends it; BudsLink sonySocketV2.js L1010-1016 |
| v2 | C2 | 0x36 | 0x02 | `PTV2T2.PERI_GET_PARAM / class of device` | [`PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_WITH_BLUETOOTH_CLASS_OF_DEVICE = 0x02`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L336) | mos9527 ProtocolV2T2.hpp L336; HeadphonesV2.cpp L136-145 sends it; BudsLink sonySocketV2.js L1010-1016 |
| v2 | C2 | 0x06 | 0x00 | `PTV2T2.CONNECT_GET_SUPPORT_FUNCTION (Command 2)` | [`ConnectGetSupportFunction on Command 2 (06 00, FIXED_VALUE = 0x00)`](https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L689) | mos9527 ProtocolV2T2.hpp L25, struct L689-696, FIXED_VALUE L104-106; HeadphonesV2.cpp L35-38 sends it when the device has table 2; BudsLink sonySocketV2.js L191 |

### Payloads corrected from real devices (2026-12-21)

mos9527/SonyHeadphonesClient was read again at commit `6d6296a`. No command id changed; these
payloads and readings did.

- v1 `58 01`, equalizer bands: `58 01 ff 06 <bands>`. A WH-1000XM4 acknowledges and drops the bands
  when a preset is named with them (commit `d9f7a61`, "Confirmed on that headset"). Gadgetbridge
  `SonyProtocolImplV1.java` L409-426 and its test have the same bytes (mirror, `a0948ee`).
  The curve is kept in Manual (`A0`). What happens while Custom 1 or 2 is in use is not known; every report found is
  in `docs/sound-presets.md`.
- v1 `E7`/`E9`: only parameter `02` is DSEE; `01` is the connection mode (WH-1000XM3 4.5.2 capture).
- v1 `47`/`49 01`: only detail `01` is the voice-notification switch (same capture).
- v2 `36 00` or `36 02`: chosen from the T2 list, not T1. `36 00` has no captured reply yet.

Open, with new evidence:

- v2 voice notifications stay off. The WF-1000XM5 (6.1.0) and WF-LC900 (2.0.3) captures hold
  `47 01 00 01`, sub-id `01`, with function `0x42` in T2; that is the sub-id Gadgetbridge and mos9527
  send. Missing: the choice of sub-id per listed function.
- v2 noise control type `0x19` (WH-1000XM6) has one more source for its write:
  https://github.com/sevsev9/sonyctl at `ebc0832`, `docs/MDR_PROBE_RESULTS.md` section 6, decoded from
  a phone's Bluetooth log. It is built for that model ("Second source: Sony-Sound-Studio" below).

### Automatic power off on protocol v2 (2026-12-22)

There are two forms, and the T1 list says which one a device has (mos9527 `6d6296ad`, `ProtocolV2.hpp`
L122-123, `ProtocolV2T1.hpp` L1330-1331, `HeadphonesV2.cpp` L260-269):

- `0x25`, with wearing detection: type `05`. A real WF-1000XM5 (6.1.0) lists it and answers
  `27 05 10 00` (mos9527 `tests/WF-1000XM5-6.1.0`). BudsLink and Gadgetbridge send this type to every model.
- `0x24`, a timer: type `04`. A real WF-C700N (2.0.5 and 2.0.7) lists `0x24` and not `0x25`, and answered
  what it was asked at init (mos9527 `docs/device-support/WF-C700N.md`). Its elements are those of `05`
  without `10`, and `04` is 15 minutes (`ProtocolV2T1.hpp` L280-288).

`26 04` is a read and is sent when only `0x24` is listed. **The write `28 04` is not built:** mos9527 (and its
forks) alone has it, and no capture shows one. Missing: a second source, or a capture of a change. With
neither id listed nothing is asked and the reading says so.

"When taken off" is offered only on models with wearing detection. BudsLink sets that flag on four models
without it, and the table leaves it out: WF-C700N (above), WH-CH720N (mos9527 commit `f918ec3`,
adds its timer), WH-1000XM3 (BudsLink issue 12) and WH-XB900N (BudsLink issue 20: a real one answers `10 00`
with `11 00`).

### Firmware that confirms what it does not do (2026-12-21)

**WF-C700N, noise control.** mos9527 `docs/device-support/WF-C700N.md` (`6d6296a`), from a real
device: on firmware 2.0.5 each `68 17` is acknowledged and notified back exactly as asked, and the
earbuds stay in the old mode. "Firmware 2.0.7 fixes this". Nothing on the wire tells the two apart,
so the version decides (`sony/firmware.rs`): on 2.0.5 noise control is read only, with a reason that
names 2.0.7, and before the version was read on this link no change is offered.

- Known: 2.0.5 is affected, 2.0.7 is not. Not known: 2.0.6 and everything before 2.0.5. No source
  tested them, so they are not refused; an older version may have the same fault.
- What is shown on 2.0.5 is the device's own report. If another app asked for a change, that report
  may be wrong too, and we cannot tell.
- The noise control cycle (`68 30`) is not mentioned by the source and is unchanged.

### WH-1000XM4C (2026-12-21, two sources since 2026-12-25)

Another model than the WH-1000XM4, whose name rule also matched it. Observed (BudsLink issue 158, a
real device): name `WH-1000XM4C`, modalias `v054Cp1020`, protocol v2, function `6A` in the T1 list,
which selects noise control type `16`. The WH-1000XM4 has neither.

- **Two owners' programs** have it: duckysilicon/BudsLink `61fb995` (Linux) and PawDD/SonyBridge
  `a8a3ed2` (MIT, macOS, `docs/WH-1000XM4C.md`). PawDD's was "changed, read back and restored" on
  firmware 1.1.2 (L59) for what is changed here.
- **`68 16 01 on mode nc voice level`.** `nc` is `02` for noise cancelling and `01` for wind noise
  reduction (PawDD L31; DaanHessen/sonyctl `2c24bf3` reads the same byte on a sister model). We always
  send `02`. Wind noise reduction stays closed: PawDD lists it under what still has to be tried (L63).
- **Changed:** noise control, own ten bands, DSEE, automatic power off (when taken off, or never).
- **Only shown:** pause when taken off and voice notifications (duckysilicon alone), the presets
  (PawDD alone).

### Second source: Sony-Sound-Studio (a WH-1000XM6)

| dialect | kind | opcode | sub | BudsLink name | second source | lines read |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v2 | C1 | 0x56 | 0x04 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE` | [`equalizer_settings (56 04)`](https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L2892) | Sony-Sound-Studio discovery.rs L2892; mos9527 names the type (ProtocolV2T1.hpp L736-748, `40f6d291`) |
| v2 | C1 | 0x58 | 0x04 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE` | [`58 04 A0 0A band*10`, each 0 to 12](https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L1352) | Sony-Sound-Studio discovery.rs L1343-1353, one write with a matching read-back (evidence.md, XM6 EQ); same bytes as BudsLink sonySocketV2.js L585-665 |
| v2 | C1 | 0x68 | 0x19 | `PTV2T1.NCASM_SET_PARAM / type 0x19 (adaptive ambient)` | [`68 19 01 on mode voice level auto sensitivity`](https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L2439) | Sony-Sound-Studio discovery.rs L2439-2453, all three modes confirmed (v2-ncasm-19-schema.md); mos9527 ProtocolV2T1.hpp L6040-6058, HeadphonesV2.cpp L411-428 (`6d6296ad`); BudsLink sonySocketV2.js L413-450 |
| v2 | C1 | 0x68 | 0x16 | `PTV2T1.NCASM_SET_PARAM / type 0x16` (duckysilicon/BudsLink `61fb995`) | [`68 16 01 effect nc/asm single/dual voice level`](https://github.com/PawDD/SonyBridge/blob/a8a3ed216629cbec7259fed882f4566ca8f4df83/docs/WH-1000XM4C.md#L13) | PawDD/SonyBridge, "WH-1000XM4C" above; that model only |
| v2 | C2 | 0x46 | 0x01 | none (BudsLink sends 0x03) | [`46 01`, answered `47 01 off language`](https://github.com/andreabedini/overheard/blob/91b42ca704ab4ef070e442156f0f81210e5156cd/docs/protocol/05-system-controls-voice-safelistening.md#L270) | Gadgetbridge, overheard and others, "Opened on 2026-12-25" |
| v2 | C2 | 0x48 | 0x01 | none (BudsLink sends 0x03) | [`48 01` on `00`, off `01`; notified `49 01`](https://github.com/andreabedini/overheard/blob/91b42ca704ab4ef070e442156f0f81210e5156cd/docs/protocol/05-system-controls-voice-safelistening.md#L270) | the same |

The guard passes these ids, but a request is built only for the models named below
(`SonyCaps::ten_band_writes`, `SonyCaps::adaptive_ambient_writes`; a test pins both sets):

| model | ten-band equalizer | noise control of type 0x19 |
| :--- | :--- | :--- |
| WH-1000XM6 | read and written | read and written |
| WF-1000XM6 | read and written since 2026-12-25 | read and written since 2026-12-25 |
| LinkBuds Fit | six bands, unchanged | read and written since 2026-12-26 |
| LinkBuds Clip | read only | the device lists no noise control |
| WH-1000XM4C | read and written since 2026-12-25 | the device lists type `16`, written on this model only |
| any other model whose device lists type 0x19 | not applicable | read only |

- Bands go from -6 to 6 and are sent as `gain + 6`, always as the custom preset (`A0`). Type `00`
  or `04` is chosen by the function the device lists (`50` or `57`). mos9527 writes type `00` on a
  WH-1000XM6 and Sony-Sound-Studio type `04`; a device that lists another type is refused.
- The last two bytes of `68 19` (automatic ambient level, sensitivity) are sent back as the device
  last reported them on this link. Before it has reported them, or if it reports a value no source
  names, the write is refused and nothing is guessed. A later report, pushed or asked for, replaces
  the bytes, so a write always carries the latest. Sony-Sound-Studio does the same by reading the
  state again before each write (`discovery.rs` L2425-2453).
- A six-band request of type `04` stays turned off: the evidence for the type is ten-band only.

### Opened on 2026-12-25

Two separate sources that name the model, its command and its values
(`docs/engineering-rules.md`). "Real" is an owner who changed it on that model and saw it reported back; "app" is a reading of the maker's own app; "program" is
another program's code for that model that nobody says was tried. Two readings of the same app count as one source. The bytes of both are compared with ours in
`crates/dc-protocol/src/sony/v2/opened_tests.rs`. Nothing was tried by us.

| model | setting | bytes | source A | source B |
| :--- | :--- | :--- | :--- | :--- |
| WH-1000XM5 | voice notifications | C2 `46 01`; `48 01 00` on, `48 01 01` off | Gadgetbridge `a0948ee` `SonyProtocolImplV2.java` L470-486, `SonyWH1000XM5Coordinator.java` L51 (program) | enxy0/omarchy-sony-xm5 `34ef5c3` `docs/protocol.md` L1347 (real) |
| WF-1000XM5 | the same | the same | mos9527 `5e02de2` `HeadphonesV2.cpp` L914-923 (app; its capture of this model answers `47 01 00 01`) | omarchy-sony-xm5 L1004, L1347 (real) |
| LinkBuds S | the same | the same | Gadgetbridge, as above, `SonyLinkBudsSCoordinator.java` L48 (program) | Fanxingkeming/sony-headphones-control `5ab5e60` `docs/linkbuds-capabilities.md` L174-182 (real, and a capture of the app) |
| WF-C700N | the same | the same | mos9527 `docs/device-support/WF-C700N.md` L21, L94 (an owner's report) | andreabedini/overheard `91b42ca` `docs/protocol/05-system-controls-voice-safelistening.md` L262-275 (real) |
| WF-1000XM6 | the same | the same | FireWall-code/Resonance-for-Sound-Connect `9298538` `docs/PROTOCOL.md` L85 (real; facts only, PolyForm Noncommercial) | mos9527 `docs/device-support/WF-1000XM6.md` L16 (an owner's report) |
| WF-1000XM6 | noise control | `68 19 01 on mode voice level auto sensitivity` | Resonance `docs/PROTOCOL.md` L68 (real) | BudsLink `663e7d1` `sonySocketV2.js` L413-450, `deviceConfigs/WF-1000XM6.js` (program) |
| WF-1000XM6 | own ten bands | `58 04 A0 0A band*10` | Resonance L69 (real) | BudsLink `sonySocketV2.js` L585-665, the same config (program) |
| WF-1000XM6 | presets | `58 04 id 00` | Resonance L171, `Headphones.cs` L740-742 (real) | tthayer/sony-wf-control-app `6c4d825` `SonySettings.kt` L117, with the list a real one gave (app). **The weakest row:** only one of the two chose one |
| WH-1000XM6 | presets, type `00` | `58 00 id 00` | mos9527 `HeadphonesV2.cpp` L746-757, its pull request 48 (real, by an owner) | overheard `docs/protocol/10-live-device-readout.md` L401 (real, 3.1.5) |
| WH-1000XM6 | presets, type `04` | `58 04 id 00` | ThomasBonnefoy/XmRip `0d1d305` `MdrSession.kt` L804-813, `README.md` L95 (real, 3.1.5) | ruimartins23/xm6-control `3c5afa7` `Commands.swift` L189, `README.md` L135 (real) |
| WH-1000XM4C | noise control, ten bands, DSEE, power off | above | PawDD (real) | duckysilicon (an owner, "preliminary") |
| WH-CH520 (new) | presets, own bands, DSEE | `58 00 id 00`; `58 00 A0 06 band*6`; `E8 01 on` | ridhomujizat/halo-sony-mac `620d3bf` `docs/PROTOCOL.md` L47-51 (real, 1.0.3; no licence, facts only) | water-chika/sony-wh-ch520-controller `168116b` `README.md` L20-40 (real, 1.0.4; sends with mos9527's library) |

- **Which form of voice notifications a device takes** is in its T2 list: `41` and `42` mean sub-id `01`
  (omarchy-sony-xm5 `HeadphoneState.cpp` L826-830, mos9527 `ProtocolV2.hpp` L267-272). `40`, `44` and `45` have
  others and one source. The setting is asked and offered only when the list has `41` or `42`.
- Ids: Off `00`, Heavy `30`, Clear `31`, Hard `32`, Soft `33`. The user's own (`A0` to `A2`) and Gaming (`20`) are shown, not chosen.
- A WF-1000XM6 with no earbud in the ear reports noise control as off and ignores a change (Sylonin/xmctl `c2119e9`
  `README.md` L126): that ends as not confirmed.
- A WH-CH520 acknowledges `68 17` (noise control) and the multipoint write and does nothing, so it has neither.

### Not enough evidence, refused

- **Voice notifications** of the WH-1000XM6 (rivermoon-03/sonus `5cbccc8` sends four bytes, mos9527 three) and the
  WH-XB910N (a real one got four, DaanHessen/sonyctl; Sony's app has three).
- **The timer (`28 04`).** On a WF-C700N the last byte differs: mos9527 `28 04 t 00`, overheard `28 04 t t`.
- **Pause when taken off and power off when taken off of the WH-XB910N: closed on 2026-12-26.** BudsLink gives it both. A real one lists
  neither wearing detection (`F1`) nor that form of power off (`25`), only the timer (`24`), and does not answer `F6 01` (sonyctl `2c24bf3`,
  `docs/protocol.md`). The device beats the table.

### One official source, 2026-12-26

One official source is enough since the owner's decision of 2026-12-25 (`docs/engineering-rules.md`, H2). Sony's app (Sound Connect 13.3.0) keeps no
table of models: it offers what the headphones list, each function with its own command (Omega-Destroyer/PairFree `629c134`,
`data/sony/functions.json`, `docs/sony/PROTOCOL.md`). So here the command is the app's, and that a model has the setting is said by the
device's own list, on every link; without that nothing is offered. `sony/rests_on.rs` has a row for each model with the kind of its source, and a
test fails for a setting without one. **Nobody is known to have tried these on the model.**

| model | setting | when the device lists | command | the app |
| :--- | :--- | :--- | :--- | :--- |
| LinkBuds, Sony ULT, WF-C500, WF-C510, WH-CH720N, WI-C100 | voice notifications | `41` or `42` in its second list | `48 01 00` on, `48 01 01` off | PROTOCOL.md L200, L209 |
| LinkBuds Fit | noise control | `6D` | `68 19 01 on mode voice level auto sensitivity` | L115; BudsLink's table has the model |

The ten-band equalizer (WH-1000XM6, WF-1000XM6, WH-1000XM4C), and the equalizer and DSEE of the WH-1000XM4C and WH-CH520, are offered only when
the device lists them.

### Settings the device lists itself, 2026-12-28

These need no row in the table of models. Sony's app shows what the headphones list, each function with a command of its own, and so does Device Center: a setting whose
function id is not in the device's first list is neither asked for nor sent. The source is **official**: mos9527/SonyHeadphonesClient (MIT) `04fedec`,
`libmdr/include/mdr/Generated/ProtocolV2T1.hpp`, which is made from the message classes of Sony's app Sound Connect for iOS (`tooling/ida/generated/inventory.json` names the file it
was made from). `sony/listed.rs` has the commands and `Listed::rests_on` the place of each. Real answers are in its tests: a WF-1000XM5 (firmware 6.1.0) and a LinkBuds Clip (2.0.3), both recorded there.

| setting | function | asked | changed | values |
| :--- | :--- | :--- | :--- | :--- |
| Codec | `12` | `12 02` | no | Sony's number of the codec |
| Touch panel, own voice in calls, tap sensitivity | `D1` to `D4`, by the name the device gives | `D0 slot 01`, then `D6 slot` | `D8 slot 00 v` or `D8 slot 01 v` | off, on; low, high |
| Head gestures | `FF` | `F6 0F` | `F8 0F v` | off, on |
| Adaptive volume | `FA` | `F6 0A` | `F8 0A v` | off, on |
| Vibration | `F0` | `F6 00` | `F8 00 v` | off, on |
| Battery care | `2C` | `26 0C` | `28 0C v` | off, on |
| Power saving | `26` | `26 06` | `28 06 v` | off, on |
| Background music and its room | `E4` or `EB`, with `E6` | `E6 03` or `E6 09` | `E8 03 on room` or `E8 09 on room` | off, on; small, medium, large |
| Cinema, voice boost, less leakage | `E5`, `E8`, `E9`, with `E6` | `E6 04`, `06`, `07` | `E8` and the same | off, on |

- On the wire `00` is on and `01` is off, for every switch here (`v`, `on`).
- The device says whether a way of listening can be used now, and one that cannot is not sent: a WH-1000XM6 restarted when background music was turned on while it said no (mos9527 issue 76).
- `MULTIPOINT_SETTING`, a fourth name of a general setting, is left out: it changes which devices are connected. A name we do not know is left out too.
- Who used which of them on a real one is in `Listed::seen_on`. For the rest the app and `dcx` say that nobody is known to have tried it.
- Only on protocol v2. The touch panel of the older protocol (recorded on a WH-1000XM3) is not built.

### Touch functions by the device's own list, 2026-12-29

Sony's app has no table of touch functions either. It asks the device which functions each side can have (`F0 03`, answered `F1 03`), and offers those. So does this app now, on earbuds
that list `F3` (type `03`) or `FE` (type `0E`, "with limitation": the messages are the same but for that byte). The source is **official**: mos9527/SonyHeadphonesClient `04fedec`,
`ProtocolV2T1.hpp` L8761 (the question), L10943 and L11089 (the answer), L1359 (`Preset`, the names), L9771 and L9783 (the change), and `ProtocolV2T1CustomSerialization.cpp` L37 for one part
of the answer. No recording of a real answer is public: our tests have it built by hand from that layout. An answer that is not exactly that is no list, and the model table stays.

- Named and offered when the device lists them: `00` noise control, `35` with Quick Access, `10` volume, `20` playback, `21` next and previous track, `36` Quick Access, `46` listening mode and
  Quick Access (a real LinkBuds Clip has it on its left side), `47` noise control and listening mode, `FF` nothing.
- The voice assistants (`30` to `34`, `37`, `39`, `40`, `41`, `44`) are neither named nor offered: the app has a warning that a change of a key can end the connection
  (`AlertMessageType::DISCONNECT_CAUSED_BY_CHANGING_KEY_ASSIGN`). An earbud that has one keeps the other from being changed, as before.
- Only what is in the list of that side is sent. A model without a table (WF-1000XM6, WF-C500) goes by the list alone.
- Somebody changed touch functions with a client that goes by the list on a real LinkBuds Clip, WF-1000XM5, WF-1000XM6, WF-C510 and WF-C700N (mos9527 `docs/device-support`). On others the app and
  `dcx` say that nobody is known to have tried it when the list goes beyond the table.
- Headphones have other keys in this answer (the noise control button). They are not asked: a real WH-XB910N reads them and refuses every change (sonyctl).

### WH-XB910N, noise control, 2026-12-29

The source of the change is Sony's app: its message class `NcAsmSetParamModeNcDualSingleModeSwitchAsmSeamless` (mos9527 `04fedec` `ProtocolV2T1.hpp` L6066), `68 16 01 on mode 02 voice level`, for a device that lists function `6A`.
A real one lists `6A`, took these bytes for noise cancelling, ambient sound and off, and reported each back (DaanHessen/sonyctl `2c24bf3`, `docs/protocol.md` L63-L112). sonyctl also reads `46 01` there; its answer has four
bytes, so the voice messages stay closed.

The changes of the LinkBuds Clip and LinkBuds Open rest on the app's message classes in the same way (`rests_on.rs`: equalizer L10691, DSEE L3276, voice messages `ProtocolV2T2.hpp` L4650), and on real ones as proof that they work. No
change rests on a real one alone (a test).

### Looked at and left closed, 2026-12-29

- **Bass level (`51`, EBB):** Sony's app has `56 01`, `58 01 level` and the range in `51 01 min max`. No headphones or earbuds are known that list it, so nobody could use it and no reading of a real one exists.
- **ULT button:** two forms, `53` (`57 03 preset ult bands`: a change would carry the preset and the bands as well, and nobody shows what the app puts there) and `54` (`58 30 effect`). Which one a WH-ULT900N lists is
  not known. Its list `07` would settle it.
- **Left and right balance:** not in the messages of Sony's app that mos9527 has.
- **Volume of the voice messages:** the known change plays a sample in the ear.

## Disabled: no second source, or the sources disagree

These are built by BudsLink but their bytes have no agreeing second source. They are refused before
any byte is sent, with the reason below shown in the app and the CLI (a read shows `Unsupported`
with the reason, not a timeout; a write returns `NotSupported` with it). Corrected values are not
guessed: each stays off until a capture from a real device or a second source settles it.

| dialect | kind | opcode | sub | BudsLink name | other sources | reason shown to the user |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v2 | C1 | 0x56 | 0x01 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.EBB` | mos9527 ProtocolV2T1.hpp L4108: the reply is a bass level, not a preset; no second client sends this read (Gadgetbridge and mos9527 ask type 0x00) | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x56 | 0x02 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE` | mos9527 names the type (ProtocolV2T1.hpp L736-748) but asks type 0x00, as Gadgetbridge does; no second client sends this read | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x56 | 0x31 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.CUSTOM_EQ` | mos9527 names the type (ProtocolV2T1.hpp L736-748) but asks type 0x00, as Gadgetbridge does; no second client sends this read | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x58 | 0x01 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.EBB` | mos9527 ProtocolV2T1.hpp L4239-4246: `58 01 level`; BudsLink writes `58 01 preset 00` | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x58 | 0x02 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE` | mos9527 names the type (ProtocolV2T1.hpp L736-748) but writes type 0x00, as Gadgetbridge does; no second source has this layout | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x58 | 0x31 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.CUSTOM_EQ` | mos9527 ProtocolV2T1.hpp L10663-10669: the bands follow the type with no preset byte; BudsLink writes `58 31 preset count bands` | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x66 | 0x21 | `PTV2T1.NCASM_GET_PARAM / type 0x21 (ambient on/off)` | mos9527 ProtocolV2T1.hpp L1143 and L5636 name it; no second client sends this read | not confirmed on this model yet, so Device Center does not show it |
| v2 | C1 | 0x68 | 0x21 | `PTV2T1.NCASM_SET_PARAM / type 0x21 (ambient on/off)` | mos9527 ProtocolV2T1.hpp L5977-5990: the last byte is on/off (0 or 1); BudsLink writes a level there | not confirmed on this model yet, so Device Center does not show it |
| v2 | C2 | 0x46 | 0x03 | `PTV2T2.VOICE_GUIDANCE_GET_PARAM / sub-id 0x03` | Gadgetbridge (SonyProtocolImplV2.java L633-641) and mos9527 (HeadphonesV2.cpp L285-287) send sub-id 0x01; mos9527 ProtocolV2T2.hpp L612 names 0x03 for devices with only an on/off setting | not confirmed on this model yet, so Device Center does not show it |
| v2 | C2 | 0x48 | 0x03 | `PTV2T2.VOICE_GUIDANCE_SET_PARAM / sub-id 0x03` | Gadgetbridge (SonyProtocolImplV2.java L644-654) sends sub-id 0x01; mos9527 ProtocolV2T2.hpp L4650-4657 has `48 03 on/off` for devices with only an on/off setting | not confirmed on this model yet, so Device Center does not show it |

A write whose read-back is disabled cannot be confirmed (rule A5), so the pairs are disabled
together. Voice notifications with sub-id `0x01` are sent since 2026-12-25, see "Opened on 2026-12-25"; no
device is known that lists `45` or answers `46 03`, the form BudsLink sends to every model.

## Models

Read 2026-12-21. The table in `crates/dc-protocol/src/sony/models.rs` has the 23 models of BudsLink
and four more: the LinkBuds Clip, the WH-1000XM4C, since 2026-12-25 the WH-CH520 (modalias `v054Cp0EAD`), and since 2026-12-29 the LinkBuds Open.

**LinkBuds Clip (WF-LC900), added; changed since 2026-12-28.** A real one took the presets Heavy, Clear, Hard and Soft and a change of its bands (mos9527 `04fedec`, `docs/device-support/WF-LC900.md` L72-L83, with its
recording), so both are open with type `00`. DSEE goes by its list, and so do its voice notifications (official, not seen on it). Until then it was read only. Observed: mos9527 `tests/WF-LC900-2.0.3`,
`-equalizer` and `-listening` (firmware 2.0.3, protocol v2, received frames). The capture shows the
batteries (left, right, case), firmware, ten-band equalizer, DSEE, paired hosts and touch functions
in layouts this app already reads. Its left side has the touch function `46`, listening mode and Quick Access. Voice
notifications have the command of the other models when it lists them. Its listening modes (background music, voice boost,
sound leakage reduction) are read since 2026-12-28, as the device lists them.

**LinkBuds Open (WF-L910), added 2026-12-29.** mos9527 `04fedec`, `docs/device-support/WF-L910.md`: a real one, firmware 1.4.1, compared with Sony's app. Its owner used the battery, Speak-to-Chat, the equalizer, DSEE,
adaptive volume, pausing when taken off, voice messages and the playback function of the touch controls. The page has no recording and does not say how many bands the equalizer has. This app reads six (as the
LinkBuds Fit have); an answer with another number is an error and then nothing of the equalizer can be changed. The equalizer and DSEE go by its list.

**A name to watch.** The LinkBuds S rule is "contains LinkBuds S" (upstream's), which a
LinkBuds Speaker's name also matches. No source says which services the speaker offers, so the rule
is left as upstream has it.

**No public protocol source for the model found** (the list of models is Sony-Sound-Studio
`docs/compatibility/devices.json`): WH-1000XX, WH-CH530, WH-CH700N,
WH-CH730N, WH-H800, WH-H810, WH-H900N, WH-H910N, WH-XB700, WF-1000X, WF-H800, WF-SP700N, WF-SP900,
WF-L900UC (LinkBuds UC), WI-1000X, WI-1000XM2, WI-C600N, WI-H700, MDR-XB950B1, MDR-XB950N1, WF-G700N
(INZONE Buds) and WH-G910N (INZONE H9 II). Sony-Sound-Studio describes the listening modes of the
WH-1000XX and nothing else of it.

## Never sent

Dangerous commands. An entry with a sub-id refuses that sub-id only, because the opcode also carries
commands we send: factory reset is `F8 09` and speak-to-chat is `F8 0C`. An entry marked "every"
refuses the whole opcode. Entries apply to the command table (kind) and dialect named, because the
same bytes mean something else in another one.

| scope | kind | opcode | sub | name | what it does, source |
| :--- | :--- | :--- | :--- | :--- | :--- |
| v1 | C1 | 0x22 | every | `PayloadTypeV1.POWER_OFF` | powers the device off (powerOff builds [0x22, 0x00, 0x01]); Gadgetbridge |
| v2 | C1 | 0x24 | every | `PayloadTypeV2.POWER_SET` | powers the device off (powerOff builds [0x24, 0x03, 0x01]); Gadgetbridge SonyProtocolImplV2.java L686-695, mos9527 ProtocolV2T1.hpp L398, L1329 |
| v1 | C1 | 0x84 | every | `PayloadTypeV1.NOISE_CANCELLING_OPTIMIZER_START` | starts the noise-cancelling optimiser calibration on the device; Gadgetbridge |
| v1 | C1 | 0x90 | every | `PayloadTypeV1.SOMETHING_GET` | undocumented command Gadgetbridge notes the vendor app sends sometimes; Gadgetbridge |
| v1 | C1 | 0xC4 | every | `PayloadTypeV1.JSON_GET` | undocumented device dump (Gadgetbridge: the headphones send a lot of JSON); Gadgetbridge |
| both | C2 | 0x34 | every | `PERI_SET_STATUS` | writes the multipoint (paired-device) status; BudsLink PayloadTypeV1T2/V2T2 |
| both | C2 | 0x38 | every | `PERI_SET_PARAM` | writes a paired-device parameter; BudsLink PayloadTypeV2T2 |
| both | C2 | 0x3C | every | `PERI_SET_EX_PARAM / PERI_SET_EXTENDED_PARAM` | connects, disconnects or unpairs a paired host by address (sub-id 0x02 is `unpairDevice`); BudsLink |
| v2 | C1 | 0xF8 | 0x09 | `PayloadTypeV2.FACTORY_RESET_SET` | factory reset (factoryReset builds [0xF8, 0x09, 0x01]); Gadgetbridge SonyProtocolImplV2.java L711-720, PayloadTypeV2.java L47; mos9527 ProtocolV2T1.hpp L1597 RESET_SETTINGS = 0x09, ResetType L1431-1434 |
| v2 | C1 | 0xF8 | 0x0B | `SystemInquiredType::FACE_TAP_TEST_MODE` | face-tap test mode; mos9527 ProtocolV2T1.hpp L1599 |
| v2 | C1 | 0xF8 | 0x10 | `SystemInquiredType::HEAD_GESTURE_TRAINING` | head-gesture training mode; mos9527 ProtocolV2T1.hpp L1604 |
| v2 | C1 | 0x66 | 0x40 | `NcAsmInquiredType::NC_TEST_MODE` | noise-cancelling test mode, read; mos9527 ProtocolV2T1.hpp L1146, BudsLink sonyConfig.js L106 |
| v2 | C1 | 0x68 | 0x40 | `NcAsmInquiredType::NC_TEST_MODE` | noise-cancelling test mode, write; mos9527 ProtocolV2T1.hpp L1146, BudsLink sonyConfig.js L106 |
| both | C1 | 0x98 | every | `PayloadTypeV2.SYSTEM_CONTROL_SET / ALERT_SET_PARAM` | reboots the device (reboot builds [0x98, 0x00, 0x16, 0x01] on v2, SonyProtocolImplV2.java L698-708, and [0x98, 0x01, 0x02, 0x01] on v1, SonyProtocolImplV1.java L668-678) and applies connect-two-devices ([0x98, 0x00, 0x06, 0x01], SonyProtocolImplV2.java L393-405); Gadgetbridge |
| v2 | C1 | 0x0F | every | `GET_TEST` | device test-mode read; mos9527 ProtocolV2T1.hpp L386 |

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **Sources allow, not built:** the choice of sound quality or stable link (`E6`/`E8`; PairFree `docs/sony/PROTOCOL.md` L200 and mos9527 `ProtocolV2T1.hpp`). It can drop the link. A few more switches the reading lists (standby when idle, battery safe and others) were not matched to models.

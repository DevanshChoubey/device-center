# Sony command id audit

Every Sony command device-center sends, checked against a second open source client. Written
2026-12-01 after the Galaxy equalizer incident (`docs/incidents/2026-12-01-galaxy-rf-test-mode.md`),
mirroring `docs/galaxy-id-audit.md`. The tables are generated from the data in
`crates/dc-protocol/src/sony/guard.rs` (`SENT_COMMANDS`, `DISABLED_COMMANDS`, `NEVER_SENT`); that
file is the authority and a test per list keeps it honest.

Provenance (`derived-doc`, read 2026-12-01):

- Ours and BudsLink: `sonyConfig.js` (`PayloadTypeV1T1`, `PayloadTypeV1T2`, `PayloadTypeV2T1`,
  `PayloadTypeV2T2`, `BatteryType`, `ValueType`), `sonySocketV1.js`, `sonySocketV2.js`, commit
  `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.
- Gadgetbridge (`Freeyourgadget/Gadgetbridge`, AGPL-3.0, so only names and values are taken, no
  code): `PayloadTypeV1.java`, `PayloadTypeV2.java`, `SonyProtocolImplV1.java`,
  `SonyProtocolImplV2.java`, `SonyProtocolImplV2Test`, commit
  `a0948ee1cbc2a870f91d313f8e37df5f524465f7`.
- No capture from a real Sony device exists yet, so no entry has an `Observed` source.

A Sony command is identified by dialect (v1 or v2), message kind (Command 1 or 2), opcode and the
sub-id byte after it: the same opcode means different things, for example `0x22` is power off on
v1 and the battery request on v2. The guard checks all four, in production, at
`frame::encode` and at `v1::Request::payload` / `v2::payload`. Order: never-sent, then sent, then
disabled, then not listed (refused, fail closed).

## Sent: two sources agree

Every row has BudsLink and Gadgetbridge naming the same opcode (and the same sub-id where
Gadgetbridge builds a request). A test fails if a row has no second source that agrees.

| dialect | kind | opcode | sub | BudsLink name | Gadgetbridge name / sub-id | Gadgetbridge builder |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v1 | C1 | 0x00 | 0x00 | `PTV1T1.CONNECT_GET_PROTOCOL_INFO / ValueType.FIXED` | `PayloadTypeV1.INIT_REQUEST` / 0x00 | SonyHeadphonesProtocol.encodeInit |
| v1 | C1 | 0x04 | 0x02 | `PTV1T1.CONNECT_GET_DEVICE_INFO / ValueType.FW_VERSION` | `PayloadTypeV1.FW_VERSION_REQUEST` / 0x02 | SonyProtocolImplV1.getFirmwareVersion |
| v1 | C1 | 0x06 | 0x00 | `PTV1T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED` | `PayloadTypeV1.INIT_2_REQUEST` / - | none: the opcode is named in PayloadTypeV1 but no request is built |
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
| v2 | C1 | 0x06 | 0x00 | `PTV2T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED` | `PayloadTypeV1.INIT_2_REQUEST` / - | none: the opcode is named in PayloadTypeV1 but no request is built |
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

Weak row: v1 C1 `0x06`/`0x00` (support-function request). Gadgetbridge names the opcode
(`INIT_2_REQUEST`) but builds no request, so the sub-id `0x00` rests on BudsLink alone. It stays
sent because v1 init cannot proceed without it; it is the first thing to check against a capture.

## Disabled: BudsLink only, or Gadgetbridge disagrees

These are built by BudsLink but have no agreeing second source. They are refused before any byte
is sent, with the reason below shown in the app and the CLI (a read shows `Unsupported` with the
reason, not a timeout; a write returns `NotSupported` with it). Corrected values are not guessed:
each stays off until a capture from a real device or a second source settles it.

| dialect | kind | opcode | sub | BudsLink name | Gadgetbridge has | reason shown to the user |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| v1 | C1 | 0x66 | 0x01 | `PTV1T1.NC_ASM_GET_PARAM / type 0x01 (noise cancelling only)` | AMBIENT_SOUND_CONTROL_GET with sub-id 0x02 only (getAmbientSoundControl) | noise-control reads of this flavour are turned off until verified on hardware: Gadgetbridge asks only type 0x02 |
| v1 | C1 | 0x66 | 0x03 | `PTV1T1.NC_ASM_GET_PARAM / type 0x03 (ambient only)` | AMBIENT_SOUND_CONTROL_GET with sub-id 0x02 only (getAmbientSoundControl) | noise-control reads of this flavour are turned off until verified on hardware: Gadgetbridge asks only type 0x02 |
| v1 | C2 | 0x36 | 0x01 | `PTV1T2.PERI_GET_PARAM / list` | none: no PERI_GET_PARAM in PayloadTypeV1 | the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command |
| v2 | C2 | 0x06 | 0x00 | `PTV2T2.CONNECT_GET_SUPPORT_FUNCTION (Command 2)` | INIT_2_REQUEST is Command 1 only | the Command-2 support list is turned off until it is verified on hardware: Gadgetbridge has it on Command 1 only |
| v2 | C1 | 0x22 | 0x08 | `PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE_THD` | BATTERY_LEVEL_REQUEST sub-ids 0x00, 0x01, 0x09, 0x0A only | turned off until it is verified on hardware: Gadgetbridge uses a different id |
| v2 | C1 | 0x22 | 0x02 | `PTV2T1.POWER_GET_STATUS / BatteryType.CASE` | BATTERY_LEVEL_REQUEST sub-ids 0x00, 0x01, 0x09, 0x0A only | turned off until it is verified on hardware: Gadgetbridge uses a different id |
| v2 | C1 | 0x56 | 0x01 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.EBB` | EQUALIZER_GET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00 |
| v2 | C1 | 0x56 | 0x02 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE` | EQUALIZER_GET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00 |
| v2 | C1 | 0x56 | 0x04 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE` | EQUALIZER_GET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00 |
| v2 | C1 | 0x56 | 0x31 | `PTV2T1.EQEBB_GET_PARAM / EqInquiredType.CUSTOM_EQ` | EQUALIZER_GET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00 |
| v2 | C1 | 0x58 | 0x01 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.EBB` | EQUALIZER_SET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00 |
| v2 | C1 | 0x58 | 0x02 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE` | EQUALIZER_SET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00 |
| v2 | C1 | 0x58 | 0x04 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE` | EQUALIZER_SET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00 |
| v2 | C1 | 0x58 | 0x31 | `PTV2T1.EQEBB_SET_PARAM / EqInquiredType.CUSTOM_EQ` | EQUALIZER_SET sub-id 0x00 only | the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00 |
| v2 | C1 | 0x66 | 0x19 | `PTV2T1.NCASM_GET_PARAM / type 0x19 (adaptive ambient)` | AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only | noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17 |
| v2 | C1 | 0x66 | 0x21 | `PTV2T1.NCASM_GET_PARAM / type 0x21 (ambient on/off)` | AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only | noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17 |
| v2 | C1 | 0x66 | 0x22 | `PTV2T1.NCASM_GET_PARAM / type 0x22 (ambient seamless)` | AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only | noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17 |
| v2 | C1 | 0x68 | 0x21 | `PTV2T1.NCASM_SET_PARAM / type 0x21 (ambient on/off)` | AMBIENT_SOUND_CONTROL_SET sub-ids 0x15 and 0x17 only | noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17 |
| v2 | C1 | 0x68 | 0x22 | `PTV2T1.NCASM_SET_PARAM / type 0x22 (ambient seamless)` | AMBIENT_SOUND_CONTROL_SET sub-ids 0x15 and 0x17 only | noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17 |
| v2 | C1 | 0xF6 | 0x01 | `PTV2T1.SYSTEM_GET_PARAM / pause when taken off` | getPauseWhenTakenOff sends AUTOMATIC_POWER_OFF_GET (0x26) with sub-id 0x01 | pause when taken off is turned off until verified on hardware: Gadgetbridge reads it with a different command |
| v2 | C1 | 0xF8 | 0x01 | `PTV2T1.SYSTEM_SET_PARAM / pause when taken off` | setPauseWhenTakenOff sends 0xF8 sub-id 0x01 (agrees), but its read is a different command | pause when taken off is turned off until verified on hardware: Gadgetbridge reads it with a different command, so a write cannot be confirmed |
| v2 | C2 | 0x46 | 0x03 | `PTV2T2.VOICE_GUIDANCE_GET_PARAM / sub-id 0x03` | VOICE_NOTIFICATIONS_GET sub-id 0x01 | voice notifications are turned off until verified on hardware: Gadgetbridge uses a different id |
| v2 | C2 | 0x48 | 0x03 | `PTV2T2.VOICE_GUIDANCE_SET_PARAM / sub-id 0x03` | VOICE_NOTIFICATIONS_SET sub-id 0x01 | voice notifications are turned off until verified on hardware: Gadgetbridge uses a different id |
| v2 | C2 | 0x36 | 0x00 | `PTV2T2.PERI_GET_PARAM / classic Bluetooth` | none: no PERI_GET_PARAM in PayloadTypeV2 | the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command |
| v2 | C2 | 0x36 | 0x02 | `PTV2T2.PERI_GET_PARAM / class of device` | none: no PERI_GET_PARAM in PayloadTypeV2 | the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command |

A write whose read-back is disabled cannot be confirmed (rule A4), so the pairs are disabled
together.

## Never sent

Dangerous commands, named in Gadgetbridge `PayloadTypeV1` / `PayloadTypeV2` (or BudsLink for the
peripheral and pairing writes). Refused whatever the sub-id.

| scope | kind | opcode | name | what it does, source |
| :--- | :--- | :--- | :--- | :--- |
| V1 | C1 | 0x22 | `PayloadTypeV1.POWER_OFF` | powers the device off (powerOff builds [0x22, 0x00, 0x01]); Gadgetbridge |
| V2 | C1 | 0x24 | `PayloadTypeV2.POWER_SET` | powers the device off (powerOff builds [0x24, 0x03, 0x01]); Gadgetbridge |
| V1 | C1 | 0x84 | `PayloadTypeV1.NOISE_CANCELLING_OPTIMIZER_START` | starts the noise-cancelling optimiser calibration on the device; Gadgetbridge |
| V1 | C1 | 0x90 | `PayloadTypeV1.SOMETHING_GET` | undocumented command Gadgetbridge notes the vendor app sends sometimes; Gadgetbridge |
| V1 | C1 | 0xC4 | `PayloadTypeV1.JSON_GET` | undocumented device dump (Gadgetbridge: the headphones send a lot of JSON); Gadgetbridge |
| Both | C2 | 0x34 | `PERI_SET_STATUS` | writes the multipoint (paired-device) status; BudsLink PayloadTypeV1T2/V2T2 |
| Both | C2 | 0x38 | `PERI_SET_PARAM` | writes a paired-device parameter; BudsLink PayloadTypeV2T2 |
| Both | C2 | 0x3C | `PERI_SET_EX_PARAM / PERI_SET_EXTENDED_PARAM` | connects, disconnects or unpairs a paired host by address (sub-id 0x02 is `unpairDevice`); BudsLink |

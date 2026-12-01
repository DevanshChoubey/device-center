// derived-upstream (SENT_COMMANDS, DISABLED_COMMANDS): BudsLink sonyConfig.js (`PayloadTypeV1T1`,
// `PayloadTypeV1T2`, `PayloadTypeV2T1`, `PayloadTypeV2T2`, `BatteryType`, `ValueType`),
// sonySocketV1.js and sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5,
// cross-checked against Gadgetbridge (see docs/sony-id-audit.md). derived-doc (NEVER_SENT):
// Freeyourgadget/Gadgetbridge, commit a0948ee1cbc2a870f91d313f8e37df5f524465f7, read 2026-12-01.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sony wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests. [`super::frame::encode`] refuses a
//! frame that carries a command not on [`SENT_COMMANDS`] or one on [`NEVER_SENT`], and
//! `v1::Request::payload` and `v2::payload` refuse the same way before a payload exists. The
//! guard fails closed: a command that is on no list is refused too.
//!
//! A Sony command is identified by its protocol dialect, its message kind (Command 1 or
//! Command 2: the two kinds reuse opcodes), its opcode and the inquired type or sub-id byte that
//! follows it. Dialect matters because the same opcode means different things: `0x22` is "power
//! off" on v1 and "get battery" on v2.
//!
//! Rule "Wire safety" (`docs/engineering-rules.md`): every entry of [`SENT_COMMANDS`] names a
//! second source, Gadgetbridge or a capture from a real device, that agrees with BudsLink on the
//! same value. A command BudsLink alone supports, or where Gadgetbridge differs, is on
//! [`DISABLED_COMMANDS`] and is refused with a reason until it is verified on hardware.

use super::frame::MessageType;
use crate::wire::Source;

/// Which Sony protocol dialect a command belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Protocol v1 (`sonySocketV1.js`).
    V1,
    /// Protocol v2 (`sonySocketV2.js`).
    V2,
}

/// Which dialects a denylist entry applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Protocol v1 only.
    V1,
    /// Protocol v2 only.
    V2,
    /// Both dialects.
    Both,
}

impl Scope {
    fn covers(self, dialect: Dialect) -> bool {
        matches!(
            (self, dialect),
            (Scope::Both, _) | (Scope::V1, Dialect::V1) | (Scope::V2, Dialect::V2)
        )
    }
}

/// One command we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentCommand {
    /// The protocol dialect.
    pub dialect: Dialect,
    /// The message kind it is sent as.
    pub kind: MessageType,
    /// The opcode byte (first payload byte).
    pub opcode: u8,
    /// The inquired type or sub-id byte (second payload byte).
    pub sub: u8,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second, independent source that agrees on the same value.
    pub second: Source,
}

/// A command that is built but turned off, with the reason shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisabledCommand {
    /// The protocol dialect.
    pub dialect: Dialect,
    /// The message kind it would be sent as.
    pub kind: MessageType,
    /// The opcode byte.
    pub opcode: u8,
    /// The sub-id byte.
    pub sub: u8,
    /// BudsLink's name for it.
    pub budslink: &'static str,
    /// What Gadgetbridge has instead, for the audit (`docs/sony-id-audit.md`).
    pub gadgetbridge: &'static str,
    /// The reason shown in the app and the CLI.
    pub reason: &'static str,
}

/// A command that must never be sent, whatever its sub-id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSentCommand {
    /// The dialects it applies to.
    pub scope: Scope,
    /// The message kind it travels as.
    pub kind: MessageType,
    /// The opcode byte.
    pub opcode: u8,
    /// The upstream name, copied exactly.
    pub name: &'static str,
    /// What it does, and where the name comes from.
    pub source: &'static str,
}

/// Why the guard refused a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The opcode is on [`NEVER_SENT`].
    NeverSent {
        /// The opcode.
        opcode: u8,
        /// Its upstream name.
        name: &'static str,
    },
    /// The command is on [`DISABLED_COMMANDS`]: built upstream, turned off here.
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The command is on no list, so it is not one we send. Fails closed.
    NotListed {
        /// The opcode, if the payload had one.
        opcode: Option<u8>,
        /// The sub-id, if the payload had one.
        sub: Option<u8>,
    },
}

const C1: MessageType = MessageType::Command1;
const C2: MessageType = MessageType::Command2;

#[allow(
    clippy::too_many_arguments,
    reason = "a const table constructor: one positional row per sent command"
)]
const fn sent(
    dialect: Dialect,
    kind: MessageType,
    opcode: u8,
    sub: u8,
    budslink: &'static str,
    name: &'static str,
    gb_sub: Option<u8>,
    builder: &'static str,
) -> SentCommand {
    SentCommand {
        dialect,
        kind,
        opcode,
        sub,
        budslink,
        second: Source::Gadgetbridge {
            name,
            opcode,
            sub: gb_sub,
            builder,
        },
    }
}

const fn off(
    dialect: Dialect,
    kind: MessageType,
    opcode: u8,
    sub: u8,
    budslink: &'static str,
    gadgetbridge: &'static str,
    reason: &'static str,
) -> DisabledCommand {
    DisabledCommand {
        dialect,
        kind,
        opcode,
        sub,
        budslink,
        gadgetbridge,
        reason,
    }
}

const V1: Dialect = Dialect::V1;
const V2: Dialect = Dialect::V2;

// Builder names, as written in Gadgetbridge (`SonyProtocolImplV1.java`, `SonyProtocolImplV2.java`,
// `SonyHeadphonesProtocol.java`).
const INIT: &str = "SonyHeadphonesProtocol.encodeInit";
const FW: &str = "SonyProtocolImplV1.getFirmwareVersion";
const NONE: &str = "none: the opcode is named in PayloadTypeV1 but no request is built";
const BATT1: &str = "SonyProtocolImplV1.getBattery/encodeBatteryType";
const BATT2: &str = "SonyProtocolImplV2.getBattery/encodeBatteryType, SonyProtocolImplV2Test";
const EQ1: &str = "SonyProtocolImplV1.getEqualizer/setEqualizerPreset";
const EQ2: &str = "SonyProtocolImplV2.getEqualizer/setEqualizerPreset, SonyProtocolImplV2Test";
const NC1: &str = "SonyProtocolImplV1.getAmbientSoundControl/setAmbientSoundControl";
const NC2: &str = "SonyProtocolImplV2.getAmbientSoundControl/setAmbientSoundControl";
const PAUSE1: &str = "SonyProtocolImplV1.getPauseWhenTakenOff/setPauseWhenTakenOff";
const APO1: &str = "SonyProtocolImplV1.getAutomaticPowerOff/setAutomaticPowerOff";
const APO2: &str = "SonyProtocolImplV2.getAutomaticPowerOff/setAutomaticPowerOff";
const S2C1: &str = "SonyProtocolImplV1.getSpeakToChatEnabled/setSpeakToChatEnabled";
const S2C2: &str = "SonyProtocolImplV2.getSpeakToChatEnabled/setSpeakToChatEnabled";
const S2CC1: &str = "SonyProtocolImplV1.getSpeakToChatConfig/setSpeakToChatConfig";
const S2CC2: &str = "SonyProtocolImplV2.getSpeakToChatConfig/setSpeakToChatConfig";
const DSEE1: &str = "SonyProtocolImplV1.getAudioUpsampling/setAudioUpsampling";
const DSEE2: &str = "SonyProtocolImplV2.getAudioUpsampling/setAudioUpsampling";
const VOICE1: &str = "SonyProtocolImplV1.getVoiceNotifications/setVoiceNotifications";

/// Every command we send, with BudsLink's name and a second source.
///
/// Gadgetbridge names are from `PayloadTypeV1.java` and `PayloadTypeV2.java`; the sub-id column
/// of each source is the byte its request builder (or `SonyProtocolImplV2Test`) puts after the
/// opcode. Adding a command here is a safety decision: it needs a second source that agrees, or a
/// capture from a real device. A command that does not get one goes on [`DISABLED_COMMANDS`].
// derived-upstream (BudsLink names, sonyConfig.js c7d169b) + derived-doc (Gadgetbridge names and
// sub-ids, a0948ee, read 2026-12-01).
pub const SENT_COMMANDS: &[SentCommand] = &[
    // ---- protocol v1, Command 1 ----
    sent(
        V1,
        C1,
        0x00,
        0x00,
        "PTV1T1.CONNECT_GET_PROTOCOL_INFO / ValueType.FIXED",
        "PayloadTypeV1.INIT_REQUEST",
        Some(0x00),
        INIT,
    ),
    sent(
        V1,
        C1,
        0x04,
        0x02,
        "PTV1T1.CONNECT_GET_DEVICE_INFO / ValueType.FW_VERSION",
        "PayloadTypeV1.FW_VERSION_REQUEST",
        Some(0x02),
        FW,
    ),
    // Gadgetbridge names 0x06 (`INIT_2_REQUEST`) but never builds it: the sub-id 0x00 (BudsLink's
    // `ValueType.FIXED`) is not confirmed by it. Recorded in docs/sony-id-audit.md.
    sent(
        V1,
        C1,
        0x06,
        0x00,
        "PTV1T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED",
        "PayloadTypeV1.INIT_2_REQUEST",
        None,
        NONE,
    ),
    sent(
        V1,
        C1,
        0x10,
        0x00,
        "PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.SINGLE",
        "PayloadTypeV1.BATTERY_LEVEL_REQUEST",
        Some(0x00),
        BATT1,
    ),
    sent(
        V1,
        C1,
        0x10,
        0x01,
        "PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.DUAL",
        "PayloadTypeV1.BATTERY_LEVEL_REQUEST",
        Some(0x01),
        BATT1,
    ),
    sent(
        V1,
        C1,
        0x10,
        0x02,
        "PTV1T1.COMMON_GET_BATTERY_LEVEL / BatteryType.CASE",
        "PayloadTypeV1.BATTERY_LEVEL_REQUEST",
        Some(0x02),
        BATT1,
    ),
    sent(
        V1,
        C1,
        0x56,
        0x01,
        "PTV1T1.EQ_EBB_GET_PARAM",
        "PayloadTypeV1.EQUALIZER_GET",
        Some(0x01),
        EQ1,
    ),
    sent(
        V1,
        C1,
        0x58,
        0x01,
        "PTV1T1.EQ_EBB_SET_PARAM",
        "PayloadTypeV1.EQUALIZER_SET",
        Some(0x01),
        EQ1,
    ),
    sent(
        V1,
        C1,
        0x66,
        0x02,
        "PTV1T1.NC_ASM_GET_PARAM / type 0x02",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET",
        Some(0x02),
        NC1,
    ),
    sent(
        V1,
        C1,
        0x68,
        0x02,
        "PTV1T1.NC_ASM_SET_PARAM / type 0x02",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET",
        Some(0x02),
        NC1,
    ),
    sent(
        V1,
        C1,
        0xF6,
        0x03,
        "PTV1T1.SYSTEM_GET_PARAM / pause when taken off",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET",
        Some(0x03),
        PAUSE1,
    ),
    sent(
        V1,
        C1,
        0xF8,
        0x03,
        "PTV1T1.SYSTEM_SET_PARAM / pause when taken off",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET",
        Some(0x03),
        PAUSE1,
    ),
    sent(
        V1,
        C1,
        0xF6,
        0x04,
        "PTV1T1.SYSTEM_GET_PARAM / auto power off",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET",
        Some(0x04),
        APO1,
    ),
    sent(
        V1,
        C1,
        0xF8,
        0x04,
        "PTV1T1.SYSTEM_SET_PARAM / auto power off",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET",
        Some(0x04),
        APO1,
    ),
    sent(
        V1,
        C1,
        0xF6,
        0x05,
        "PTV1T1.SYSTEM_GET_PARAM / speak-to-chat",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET",
        Some(0x05),
        S2C1,
    ),
    sent(
        V1,
        C1,
        0xF8,
        0x05,
        "PTV1T1.SYSTEM_SET_PARAM / speak-to-chat",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET",
        Some(0x05),
        S2C1,
    ),
    sent(
        V1,
        C1,
        0xFA,
        0x05,
        "PTV1T1.SYSTEM_GET_EXTENDED_PARAM / speak-to-chat",
        "PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_GET",
        Some(0x05),
        S2CC1,
    ),
    sent(
        V1,
        C1,
        0xFC,
        0x05,
        "PTV1T1.SYSTEM_SET_EXTENDED_PARAM / speak-to-chat",
        "PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_SET",
        Some(0x05),
        S2CC1,
    ),
    sent(
        V1,
        C1,
        0xE6,
        0x02,
        "PTV1T1.AUDIO_GET_PARAM / DSEE",
        "PayloadTypeV1.AUDIO_UPSAMPLING_GET",
        Some(0x02),
        DSEE1,
    ),
    sent(
        V1,
        C1,
        0xE8,
        0x02,
        "PTV1T1.AUDIO_SET_PARAM / DSEE",
        "PayloadTypeV1.AUDIO_UPSAMPLING_SET",
        Some(0x02),
        DSEE1,
    ),
    // ---- protocol v1, Command 2 ----
    sent(
        V1,
        C2,
        0x46,
        0x01,
        "PTV1T1.VPT_GET_PARAM (sent as COMMAND_2) / voice notifications",
        "PayloadTypeV1.VOICE_NOTIFICATIONS_GET",
        Some(0x01),
        VOICE1,
    ),
    sent(
        V1,
        C2,
        0x48,
        0x01,
        "PTV1T1.VPT_SET_PARAM (sent as COMMAND_2) / voice notifications",
        "PayloadTypeV1.VOICE_NOTIFICATIONS_SET",
        Some(0x01),
        VOICE1,
    ),
    // ---- protocol v2, Command 1 ----
    sent(
        V2,
        C1,
        0x00,
        0x00,
        "PTV2T1.CONNECT_GET_PROTOCOL_INFO / ValueType.FIXED",
        "PayloadTypeV1.INIT_REQUEST",
        Some(0x00),
        INIT,
    ),
    sent(
        V2,
        C1,
        0x04,
        0x02,
        "PTV2T1.CONNECT_GET_DEVICE_INFO / ValueType.FW_VERSION",
        "PayloadTypeV1.FW_VERSION_REQUEST",
        Some(0x02),
        FW,
    ),
    sent(
        V2,
        C1,
        0x06,
        0x00,
        "PTV2T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED",
        "PayloadTypeV1.INIT_2_REQUEST",
        None,
        NONE,
    ),
    sent(
        V2,
        C1,
        0x22,
        0x00,
        "PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE",
        "PayloadTypeV2.BATTERY_LEVEL_REQUEST",
        Some(0x00),
        BATT2,
    ),
    sent(
        V2,
        C1,
        0x22,
        0x01,
        "PTV2T1.POWER_GET_STATUS / BatteryType.DUAL",
        "PayloadTypeV2.BATTERY_LEVEL_REQUEST",
        Some(0x01),
        BATT2,
    ),
    sent(
        V2,
        C1,
        0x22,
        0x09,
        "PTV2T1.POWER_GET_STATUS / BatteryType.DUAL_THD",
        "PayloadTypeV2.BATTERY_LEVEL_REQUEST",
        Some(0x09),
        BATT2,
    ),
    sent(
        V2,
        C1,
        0x22,
        0x0A,
        "PTV2T1.POWER_GET_STATUS / BatteryType.CASE_THD",
        "PayloadTypeV2.BATTERY_LEVEL_REQUEST",
        Some(0x0A),
        BATT2,
    ),
    sent(
        V2,
        C1,
        0x56,
        0x00,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ",
        "PayloadTypeV1.EQUALIZER_GET",
        Some(0x00),
        EQ2,
    ),
    sent(
        V2,
        C1,
        0x58,
        0x00,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ",
        "PayloadTypeV1.EQUALIZER_SET",
        Some(0x00),
        EQ2,
    ),
    sent(
        V2,
        C1,
        0x66,
        0x15,
        "PTV2T1.NCASM_GET_PARAM / type 0x15",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET",
        Some(0x15),
        NC2,
    ),
    sent(
        V2,
        C1,
        0x66,
        0x17,
        "PTV2T1.NCASM_GET_PARAM / type 0x17",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_GET",
        Some(0x17),
        NC2,
    ),
    sent(
        V2,
        C1,
        0x68,
        0x15,
        "PTV2T1.NCASM_SET_PARAM / type 0x15",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET",
        Some(0x15),
        NC2,
    ),
    sent(
        V2,
        C1,
        0x68,
        0x17,
        "PTV2T1.NCASM_SET_PARAM / type 0x17",
        "PayloadTypeV1.AMBIENT_SOUND_CONTROL_SET",
        Some(0x17),
        NC2,
    ),
    sent(
        V2,
        C1,
        0xF6,
        0x0C,
        "PTV2T1.SYSTEM_GET_PARAM / speak-to-chat",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_GET",
        Some(0x0C),
        S2C2,
    ),
    sent(
        V2,
        C1,
        0xF8,
        0x0C,
        "PTV2T1.SYSTEM_SET_PARAM / speak-to-chat",
        "PayloadTypeV1.AUTOMATIC_POWER_OFF_BUTTON_MODE_SET",
        Some(0x0C),
        S2C2,
    ),
    sent(
        V2,
        C1,
        0xFA,
        0x0C,
        "PTV2T1.SYSTEM_GET_EXT_PARAM / speak-to-chat",
        "PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_GET",
        Some(0x0C),
        S2CC2,
    ),
    sent(
        V2,
        C1,
        0xFC,
        0x0C,
        "PTV2T1.SYSTEM_SET_EXT_PARAM / speak-to-chat",
        "PayloadTypeV1.SPEAK_TO_CHAT_CONFIG_SET",
        Some(0x0C),
        S2CC2,
    ),
    sent(
        V2,
        C1,
        0x26,
        0x05,
        "PTV2T1.POWER_GET_PARAM / auto power off",
        "PayloadTypeV2.AUTOMATIC_POWER_OFF_GET",
        Some(0x05),
        APO2,
    ),
    sent(
        V2,
        C1,
        0x28,
        0x05,
        "PTV2T1.POWER_SET_PARAM / auto power off",
        "PayloadTypeV2.AUTOMATIC_POWER_OFF_SET",
        Some(0x05),
        APO2,
    ),
    sent(
        V2,
        C1,
        0xE6,
        0x01,
        "PTV2T1.AUDIO_GET_PARAM / DSEE",
        "PayloadTypeV1.AUDIO_UPSAMPLING_GET",
        Some(0x01),
        DSEE2,
    ),
    sent(
        V2,
        C1,
        0xE8,
        0x01,
        "PTV2T1.AUDIO_SET_PARAM / DSEE",
        "PayloadTypeV1.AUDIO_UPSAMPLING_SET",
        Some(0x01),
        DSEE2,
    ),
];

const OTHER_ID: &str =
    "turned off until it is verified on hardware: Gadgetbridge uses a different id";

/// Commands the code can build but that are turned off: BudsLink's value has no second source
/// (Gadgetbridge has none, or names another id). The guard refuses them with `reason`, as the
/// Galaxy equalizer was turned off. No corrected value is on the wire: a different id is a
/// disagreement to settle on hardware, not something to guess.
// derived-upstream (BudsLink) + derived-doc (Gadgetbridge a0948ee, read 2026-12-01).
pub const DISABLED_COMMANDS: &[DisabledCommand] = &[
    // v1 noise-control read for the other two flavours: Gadgetbridge only ever asks type 0x02.
    off(
        V1,
        C1,
        0x66,
        0x01,
        "PTV1T1.NC_ASM_GET_PARAM / type 0x01 (noise cancelling only)",
        "AMBIENT_SOUND_CONTROL_GET with sub-id 0x02 only (getAmbientSoundControl)",
        "noise-control reads of this flavour are turned off until verified on hardware: Gadgetbridge asks only type 0x02",
    ),
    off(
        V1,
        C1,
        0x66,
        0x03,
        "PTV1T1.NC_ASM_GET_PARAM / type 0x03 (ambient only)",
        "AMBIENT_SOUND_CONTROL_GET with sub-id 0x02 only (getAmbientSoundControl)",
        "noise-control reads of this flavour are turned off until verified on hardware: Gadgetbridge asks only type 0x02",
    ),
    off(
        V1,
        C2,
        0x36,
        0x01,
        "PTV1T2.PERI_GET_PARAM / list",
        "none: no PERI_GET_PARAM in PayloadTypeV1",
        "the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command",
    ),
    // v2
    off(
        V2,
        C2,
        0x06,
        0x00,
        "PTV2T2.CONNECT_GET_SUPPORT_FUNCTION (Command 2)",
        "INIT_2_REQUEST is Command 1 only",
        "the Command-2 support list is turned off until it is verified on hardware: Gadgetbridge has it on Command 1 only",
    ),
    off(
        V2,
        C1,
        0x22,
        0x08,
        "PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE_THD",
        "BATTERY_LEVEL_REQUEST sub-ids 0x00, 0x01, 0x09, 0x0A only",
        OTHER_ID,
    ),
    off(
        V2,
        C1,
        0x22,
        0x02,
        "PTV2T1.POWER_GET_STATUS / BatteryType.CASE",
        "BATTERY_LEVEL_REQUEST sub-ids 0x00, 0x01, 0x09, 0x0A only",
        OTHER_ID,
    ),
    off(
        V2,
        C1,
        0x56,
        0x01,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.EBB",
        "EQUALIZER_GET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00",
    ),
    off(
        V2,
        C1,
        0x56,
        0x02,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE",
        "EQUALIZER_GET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00",
    ),
    off(
        V2,
        C1,
        0x56,
        0x04,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE",
        "EQUALIZER_GET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00",
    ),
    off(
        V2,
        C1,
        0x56,
        0x31,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.CUSTOM_EQ",
        "EQUALIZER_GET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge asks only type 0x00",
    ),
    off(
        V2,
        C1,
        0x58,
        0x01,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.EBB",
        "EQUALIZER_SET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00",
    ),
    off(
        V2,
        C1,
        0x58,
        0x02,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE",
        "EQUALIZER_SET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00",
    ),
    off(
        V2,
        C1,
        0x58,
        0x04,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE",
        "EQUALIZER_SET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00",
    ),
    off(
        V2,
        C1,
        0x58,
        0x31,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.CUSTOM_EQ",
        "EQUALIZER_SET sub-id 0x00 only",
        "the equalizer of this kind is turned off until verified on hardware: Gadgetbridge writes only type 0x00",
    ),
    off(
        V2,
        C1,
        0x66,
        0x19,
        "PTV2T1.NCASM_GET_PARAM / type 0x19 (adaptive ambient)",
        "AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only",
        "noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17",
    ),
    off(
        V2,
        C1,
        0x66,
        0x21,
        "PTV2T1.NCASM_GET_PARAM / type 0x21 (ambient on/off)",
        "AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only",
        "noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17",
    ),
    off(
        V2,
        C1,
        0x66,
        0x22,
        "PTV2T1.NCASM_GET_PARAM / type 0x22 (ambient seamless)",
        "AMBIENT_SOUND_CONTROL_GET sub-ids 0x15 and 0x17 only",
        "noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17",
    ),
    off(
        V2,
        C1,
        0x68,
        0x21,
        "PTV2T1.NCASM_SET_PARAM / type 0x21 (ambient on/off)",
        "AMBIENT_SOUND_CONTROL_SET sub-ids 0x15 and 0x17 only",
        "noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17",
    ),
    off(
        V2,
        C1,
        0x68,
        0x22,
        "PTV2T1.NCASM_SET_PARAM / type 0x22 (ambient seamless)",
        "AMBIENT_SOUND_CONTROL_SET sub-ids 0x15 and 0x17 only",
        "noise control of this type is turned off until verified on hardware: Gadgetbridge knows only types 0x15 and 0x17",
    ),
    // Pause when taken off on v2: the GET is 0xF6 for BudsLink and 0x26 for Gadgetbridge; the
    // SET (0xF8, 0x01) agrees but cannot be read back, so both are turned off.
    off(
        V2,
        C1,
        0xF6,
        0x01,
        "PTV2T1.SYSTEM_GET_PARAM / pause when taken off",
        "getPauseWhenTakenOff sends AUTOMATIC_POWER_OFF_GET (0x26) with sub-id 0x01",
        "pause when taken off is turned off until verified on hardware: Gadgetbridge reads it with a different command",
    ),
    off(
        V2,
        C1,
        0xF8,
        0x01,
        "PTV2T1.SYSTEM_SET_PARAM / pause when taken off",
        "setPauseWhenTakenOff sends 0xF8 sub-id 0x01 (agrees), but its read is a different command",
        "pause when taken off is turned off until verified on hardware: Gadgetbridge reads it with a different command, so a write cannot be confirmed",
    ),
    // Voice notifications on v2: sub-id 0x03 for BudsLink, 0x01 for Gadgetbridge.
    off(
        V2,
        C2,
        0x46,
        0x03,
        "PTV2T2.VOICE_GUIDANCE_GET_PARAM / sub-id 0x03",
        "VOICE_NOTIFICATIONS_GET sub-id 0x01",
        "voice notifications are turned off until verified on hardware: Gadgetbridge uses a different id",
    ),
    off(
        V2,
        C2,
        0x48,
        0x03,
        "PTV2T2.VOICE_GUIDANCE_SET_PARAM / sub-id 0x03",
        "VOICE_NOTIFICATIONS_SET sub-id 0x01",
        "voice notifications are turned off until verified on hardware: Gadgetbridge uses a different id",
    ),
    // Paired hosts on v2: Gadgetbridge has no PERI_GET_PARAM.
    off(
        V2,
        C2,
        0x36,
        0x00,
        "PTV2T2.PERI_GET_PARAM / classic Bluetooth",
        "none: no PERI_GET_PARAM in PayloadTypeV2",
        "the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command",
    ),
    off(
        V2,
        C2,
        0x36,
        0x02,
        "PTV2T2.PERI_GET_PARAM / class of device",
        "none: no PERI_GET_PARAM in PayloadTypeV2",
        "the paired-hosts list is turned off until it is verified on hardware: Gadgetbridge has no such command",
    ),
];

/// Commands that must never be sent, whatever their sub-id. Values and names are copied exactly.
///
/// Gadgetbridge names two power commands and a few undocumented ones; it has no factory-reset,
/// firmware-update or pairing-clear command at all. The pairing-list writes come from BudsLink,
/// which names them `connectDevice`, `disconnectDevice` and `unpairDevice`. Everything else that is
/// dangerous is refused because it is on no list (the allowlist fails closed); see
/// `docs/sony-id-audit.md`.
// derived-doc: Freeyourgadget/Gadgetbridge `PayloadTypeV1.java` and `PayloadTypeV2.java`, commit
// a0948ee1cbc2a870f91d313f8e37df5f524465f7, read 2026-12-01; derived-upstream for the pairing
// entries: BudsLink sonySocketV1.js :787-808 and sonySocketV2.js :1076-1097, commit c7d169b.
pub const NEVER_SENT: &[NeverSentCommand] = &[
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x22,
        name: "PayloadTypeV1.POWER_OFF",
        source: "powers the device off (powerOff builds [0x22, 0x00, 0x01]); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0x24,
        name: "PayloadTypeV2.POWER_SET",
        source: "powers the device off (powerOff builds [0x24, 0x03, 0x01]); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x84,
        name: "PayloadTypeV1.NOISE_CANCELLING_OPTIMIZER_START",
        source: "starts the noise-cancelling optimiser calibration on the device; Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x90,
        name: "PayloadTypeV1.SOMETHING_GET",
        source: "undocumented command Gadgetbridge notes the vendor app sends sometimes; Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0xC4,
        name: "PayloadTypeV1.JSON_GET",
        source: "undocumented device dump (Gadgetbridge: the headphones send a lot of JSON); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x34,
        name: "PERI_SET_STATUS",
        source: "writes the multipoint (paired-device) status; BudsLink PayloadTypeV1T2/V2T2",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x38,
        name: "PERI_SET_PARAM",
        source: "writes a paired-device parameter; BudsLink PayloadTypeV2T2",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x3C,
        name: "PERI_SET_EX_PARAM / PERI_SET_EXTENDED_PARAM",
        source: "connects, disconnects or unpairs a paired host by address (sub-id 0x02 is `unpairDevice`); BudsLink",
    },
];

/// The upstream name of a command that must never be sent, if `opcode` of this kind and dialect
/// is on [`NEVER_SENT`].
#[must_use]
pub fn never_sent(dialect: Dialect, kind: MessageType, opcode: u8) -> Option<&'static str> {
    NEVER_SENT
        .iter()
        .find(|n| n.scope.covers(dialect) && n.kind == kind && n.opcode == opcode)
        .map(|n| n.name)
}

/// The guard. Checks a frame's kind and payload against the lists, in this order: never sent,
/// sent, disabled, else refused (fails closed).
///
/// An ACK with an empty payload passes; an ACK that carries a payload, and a frame of an unknown
/// kind, are refused.
///
/// # Errors
/// [`Refusal`] for anything that is not a command we send.
pub fn check(dialect: Dialect, kind: MessageType, payload: &[u8]) -> Result<(), Refusal> {
    match kind {
        MessageType::Ack if payload.is_empty() => return Ok(()),
        MessageType::Ack | MessageType::Unknown(_) => {
            return Err(Refusal::NotListed {
                opcode: payload.first().copied(),
                sub: payload.get(1).copied(),
            });
        }
        MessageType::Command1 | MessageType::Command2 => {}
    }
    let opcode = payload.first().copied();
    let sub = payload.get(1).copied();
    let (Some(op), Some(sb)) = (opcode, sub) else {
        // A command with no sub-id byte is not one we build.
        return match opcode.and_then(|op| never_sent(dialect, kind, op).map(|name| (op, name))) {
            Some((opcode, name)) => Err(Refusal::NeverSent { opcode, name }),
            None => Err(Refusal::NotListed { opcode, sub }),
        };
    };
    if let Some(name) = never_sent(dialect, kind, op) {
        return Err(Refusal::NeverSent { opcode: op, name });
    }
    if SENT_COMMANDS
        .iter()
        .any(|c| c.dialect == dialect && c.kind == kind && c.opcode == op && c.sub == sb)
    {
        return Ok(());
    }
    if let Some(d) = DISABLED_COMMANDS
        .iter()
        .find(|d| d.dialect == dialect && d.kind == kind && d.opcode == op && d.sub == sb)
    {
        return Err(Refusal::Disabled { reason: d.reason });
    }
    Err(Refusal::NotListed { opcode, sub })
}

#[cfg(test)]
mod tests;

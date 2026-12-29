// derived-upstream (SENT_COMMANDS, DISABLED_COMMANDS): BudsLink sonyConfig.js (`PayloadTypeV1T1`,
// `PayloadTypeV1T2`, `PayloadTypeV2T1`, `PayloadTypeV2T2`, `BatteryType`, `ValueType`),
// sonySocketV1.js and sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5,
// cross-checked against Gadgetbridge (see docs/sony-id-audit.md). derived-doc (NEVER_SENT):
// Freeyourgadget/Gadgetbridge on Codeberg, commit e5507037086e5dd7388a47f731f8ed80f03a1823
// (2026-11-29), and mos9527/SonyHeadphonesClient, commit 40f6d291f6c746e25096fd2a8fbd03302966ac1c,
// both read 2026-12-01.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The lists the wire guard checks: what we send, what is turned off, what is never sent.

use super::{Dialect, DisabledCommand, NeverSentCommand, Scope, SentCommand};
use crate::sony::frame::MessageType;
use crate::wire::Source;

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

#[allow(
    clippy::too_many_arguments,
    reason = "a const table constructor: one positional row per sent command"
)]
const fn doc(
    dialect: Dialect,
    kind: MessageType,
    opcode: u8,
    sub: u8,
    budslink: &'static str,
    name: &'static str,
    url: &'static str,
    at: &'static str,
) -> SentCommand {
    SentCommand {
        dialect,
        kind,
        opcode,
        sub,
        budslink,
        second: Source::DerivedDoc {
            name,
            opcode,
            sub,
            url,
            at,
            date: READ,
        },
    }
}

/// A v2 Command 1 row whose second source was read on `date`, not on [`READ`].
const fn doc_read(
    date: &'static str,
    budslink: &'static str,
    name: &'static str,
    url: &'static str,
    at: &'static str,
    [opcode, sub]: [u8; 2],
) -> SentCommand {
    SentCommand {
        dialect: V2,
        kind: C1,
        opcode,
        sub,
        budslink,
        second: Source::DerivedDoc {
            name,
            opcode,
            sub,
            url,
            at,
            date,
        },
    }
}

/// A v2 Command 1 row of a setting the device lists itself: Sony's app, as mos9527 reads it. `BudsLink` has none of them.
const fn own(name: &'static str, url: &'static str, id: [u8; 2]) -> SentCommand {
    doc_read(
        "2026-12-28",
        "none",
        name,
        url,
        "Sony | Sound Connect for iOS: tooling/ida/generated/v2_t1.json has the class of the message",
        id,
    )
}

/// The same row on Command 2.
const fn on_command2(row: SentCommand) -> SentCommand {
    SentCommand { kind: C2, ..row }
}

const fn off(
    dialect: Dialect,
    kind: MessageType,
    opcode: u8,
    sub: u8,
    budslink: &'static str,
    others: &'static str,
    reason: &'static str,
) -> DisabledCommand {
    DisabledCommand {
        dialect,
        kind,
        opcode,
        sub,
        budslink,
        others,
        reason,
    }
}

/// The date a `derived-doc` second source below was read, unless its row gives another.
const READ: &str = "2026-12-01";

const V1: Dialect = Dialect::V1;
const V2: Dialect = Dialect::V2;

// Builder names, as written in Gadgetbridge (`SonyProtocolImplV1.java`, `SonyProtocolImplV2.java`,
// `SonyHeadphonesProtocol.java`).
const INIT: &str = "SonyHeadphonesProtocol.encodeInit";
const FW: &str = "SonyProtocolImplV1.getFirmwareVersion";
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

/// Shown for an equalizer type other than the preset one, which is not read either: no second source
/// confirms its command.
const EQ_OFF: &str = "not confirmed on this model yet, so Device Center does not show it";
/// Shown for the ambient-sound on/off type, which is not read either: no second source confirms its
/// command.
const NC_OFF: &str = "not confirmed on this model yet, so Device Center does not show it";
/// Shown for voice notifications on v2, which are not read either: the sources for the command
/// disagree.
const VOICE_OFF: &str = "not confirmed on this model yet, so Device Center does not show it";

/// Every command we send, with BudsLink's name and a second source.
///
/// Gadgetbridge names are from `PayloadTypeV1.java` and `PayloadTypeV2.java`; the sub-id column
/// of each source is the byte its request builder (or `SonyProtocolImplV2Test`) puts after the
/// opcode. Adding a command here is a safety decision: it needs a second source that agrees, or a
/// capture from a real device. A command that does not get one goes on [`DISABLED_COMMANDS`].
// derived-upstream (BudsLink names, sonyConfig.js c7d169b) + derived-doc (Gadgetbridge names and
// sub-ids, Codeberg e5507037; mos9527 names and layouts, 40f6d291; both read 2026-12-01).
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
    doc(
        V1,
        C1,
        0x06,
        0x00,
        "PTV1T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED",
        "GetSupportFunction (06 00, CommonCapabilityInquiredType::FIXED_VALUE = 0x00)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L1638",
        "mos9527 ProtocolV1T1.hpp L1638-1643, L350-354; HeadphonesV1.cpp L44 sends it",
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
    doc(
        V1,
        C1,
        0x66,
        0x01,
        "PTV1T1.NC_ASM_GET_PARAM / type 0x01 (noise cancelling only)",
        "NcAsmInquiredType::NOISE_CANCELLING = 0x01",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L630",
        "mos9527 ProtocolV1T1.hpp L630; HeadphonesV1.cpp L283-284 sends GetNcAsmParam 0x01; Plutoberth/SonyHeadphonesClient Client/Constants.h NC_ASM_INQUIRED_TYPE::NOISE_CANCELLING = 1 (commit 5620e8ed5deccb957338b54e371b215146080819)",
    ),
    doc(
        V1,
        C1,
        0x66,
        0x03,
        "PTV1T1.NC_ASM_GET_PARAM / type 0x03 (ambient only)",
        "NcAsmInquiredType::AMBIENT_SOUND_MODE = 0x03",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T1.hpp#L632",
        "mos9527 ProtocolV1T1.hpp L632; HeadphonesV1.cpp L288-289; Plutoberth/SonyHeadphonesClient Client/Constants.h AMBIENT_SOUND_MODE = 3 (commit 5620e8ed5deccb957338b54e371b215146080819)",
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
    doc(
        V1,
        C2,
        0x36,
        0x01,
        "PTV1T2.PERI_GET_PARAM / list",
        "PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT = 0x01",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV1T2.hpp#L81",
        "mos9527 ProtocolV1T2.hpp L81; HeadphonesV1.cpp L234-235 sends GetPeripheralParam 0x01",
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
    doc(
        V2,
        C1,
        0x06,
        0x00,
        "PTV2T1.CONNECT_GET_SUPPORT_FUNCTION / ValueType.FIXED",
        "ConnectGetSupportFunction (06 00, ConnectInquiredType::FIXED_VALUE = 0x00)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3654",
        "mos9527 ProtocolV2T1.hpp L3654-3659, L561-565; HeadphonesV2.cpp L33 sends it",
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
    doc_read(
        "2026-12-22",
        "none (BudsLink sends 05 to every device)",
        "PowerInquiredType::AUTO_POWER_OFF = 0x04",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/6d6296ad/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1330",
        "mos9527 ProtocolV2T1.hpp L1330, reply L7045-7056; HeadphonesV2.cpp L260-264 sends it when the T1 list names 0x24; docs/device-support/WF-C700N.md: a real WF-C700N lists 0x24 and answered",
        [0x26, 0x04],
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
    doc(
        V2,
        C1,
        0x22,
        0x08,
        "PTV2T1.POWER_GET_STATUS / BatteryType.SINGLE_THD",
        "PowerInquiredType::BATTERY_WITH_THRESHOLD = 0x08",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1334",
        "mos9527 ProtocolV2T1.hpp L1334; HeadphonesV2.cpp L316-319 sends it when the device lists BATTERY_LEVEL_WITH_THRESHOLD; BudsLink sonySocketV2.js L235, L1383-1384",
    ),
    doc(
        V2,
        C1,
        0x22,
        0x02,
        "PTV2T1.POWER_GET_STATUS / BatteryType.CASE",
        "PowerInquiredType::CRADLE_BATTERY = 0x02",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1328",
        "mos9527 ProtocolV2T1.hpp L1328; HeadphonesV2.cpp L332-335; BudsLink sonySocketV2.js L280, L1395-1396",
    ),
    doc(
        V2,
        C1,
        0x66,
        0x19,
        "PTV2T1.NCASM_GET_PARAM / type 0x19 (adaptive ambient)",
        "NcAsmInquiredType::MODE_NC_ASM_DUAL_NC_MODE_SWITCH_AND_ASM_SEAMLESS_NA = 0x19",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1142",
        "mos9527 ProtocolV2T1.hpp L1142; HeadphonesV2.cpp L111-118 sends it; BudsLink sonySocketV2.js L1421-1422",
    ),
    doc_read(
        "2026-12-21",
        "PTV2T1.NCASM_GET_PARAM / type 0x16 (dual/single noise cancelling; duckysilicon/BudsLink 61fb995)",
        "NcAsmInquiredType::MODE_NC_ASM_DUAL_SINGLE_NC_MODE_SWITCH_AND_ASM_SEAMLESS = 0x16",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1139",
        "mos9527 ProtocolV2T1.hpp L1139, reply struct L5725-5744 (6d6296a); duckysilicon/BudsLink 61fb995 sonySocketV2.js sends it to a real WH-1000XM4C, whose T1 list names 0x6A (BudsLink issue 158)",
        [0x66, 0x16],
    ),
    doc(
        V2,
        C1,
        0x66,
        0x22,
        "PTV2T1.NCASM_GET_PARAM / type 0x22 (ambient seamless)",
        "NcAsmInquiredType::ASM_SEAMLESS = 0x22",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1144",
        "mos9527 ProtocolV2T1.hpp L1144; HeadphonesV2.cpp L120-123 sends it; Gadgetbridge SonyProtocolImplV2.java L785 (e5507037, Codeberg) parses a reply of type 0x22; BudsLink sonySocketV2.js L1427-1428",
    ),
    doc(
        V2,
        C1,
        0x68,
        0x22,
        "PTV2T1.NCASM_SET_PARAM / type 0x22 (ambient seamless)",
        "NcAsmSetParamAsmSeamless (68 22 type valueChange totalEffect ambientSoundMode level)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L5998",
        "mos9527 ProtocolV2T1.hpp L5998-6010; HeadphonesV2.cpp L430-439; byte layout matches BudsLink setAmbientSoundControl (sonySocketV2.js L431-446)",
    ),
    doc(
        V2,
        C1,
        0xF6,
        0x01,
        "PTV2T1.SYSTEM_GET_PARAM / pause when taken off",
        "SystemInquiredType::PLAYBACK_CONTROL_BY_WEARING = 0x01",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L1589",
        "mos9527 ProtocolV2T1.hpp L1589; HeadphonesV2.cpp L273-274 sends F6 01; Gadgetbridge SonyProtocolImplV2.java L1192 parses the F7 01 reply; BudsLink sonySocketV2.js L857-860",
    ),
    doc(
        V2,
        C1,
        0xF8,
        0x01,
        "PTV2T1.SYSTEM_SET_PARAM / pause when taken off",
        "SystemSetParamCommon (F8 01 on=0x00, off=0x01)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9813",
        "mos9527 ProtocolV2T1.hpp L9813-9820, ProtocolV2.hpp L54-57 (ON = 0x00, OFF = 0x01), HeadphonesV2.cpp L905-912; Gadgetbridge SonyProtocolImplV2.java L506-515 sends F8 01 (on?00:01); BudsLink sonySocketV2.js L877-883",
    ),
    // The three rows below reach a device only on models the capability flags name
    // (`SonyCaps::ten_band_writes`, `SonyCaps::adaptive_ambient_writes`).
    doc_read(
        "2026-12-21",
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE",
        "equalizer_settings (56 04)",
        "https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L2892",
        "Sony-Sound-Studio discovery.rs L2892 sends it to a WH-1000XM6 on firmware 3.1.5 (docs/compatibility/evidence.md, XM6 EQ); mos9527 names the type (ProtocolV2T1.hpp L736-748, 40f6d291)",
        [0x56, 0x04],
    ),
    doc_read(
        "2026-12-21",
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_AND_ERRORCODE",
        "SettingChange::Equalizer (58 04 A0 0A band*10, each 0-12)",
        "https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L1352",
        "Sony-Sound-Studio discovery.rs L1343-1353; one write with a matching read-back on a WH-1000XM6, firmware 3.1.5 (docs/compatibility/evidence.md, XM6 EQ); same bytes as BudsLink sonySocketV2.js L585-665",
        [0x58, 0x04],
    ),
    doc_read(
        "2026-12-21",
        "PTV2T1.NCASM_SET_PARAM / type 0x19 (adaptive ambient)",
        "noise control on inquiry 0x19 (68 19 01 on mode voice level auto sensitivity)",
        "https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/src-tauri/src/discovery.rs#L2439",
        "Sony-Sound-Studio discovery.rs L2439-2453, confirmed on a WH-1000XM6, firmware 3.1.5 (docs/research/v2-ncasm-19-schema.md); mos9527 ProtocolV2T1.hpp L6040-6058 and HeadphonesV2.cpp L411-428 (6d6296ad) send the same layout; built for the WH-1000XM6 only (SonyCaps::adaptive_ambient_writes); BudsLink sonySocketV2.js L413-450",
        [0x68, 0x19],
    ),
    // Only on the WH-1000XM4C (`SonyCaps::dual_single_writes`).
    doc_read(
        "2026-12-25",
        "PTV2T1.NCASM_SET_PARAM / type 0x16 (dual/single noise cancelling; duckysilicon/BudsLink 61fb995 sonySocketV2.js L435-456, which sends the reported byte back)",
        "68 16 01 effect nc/asm single/dual voice level",
        "https://github.com/PawDD/SonyBridge/blob/a8a3ed216629cbec7259fed882f4566ca8f4df83/docs/WH-1000XM4C.md#L13",
        "PawDD/SonyBridge docs/WH-1000XM4C.md L13, L31 (02 is noise cancelling), L59 (changed, read back and restored on a real one, firmware 1.1.2), Headphones.cpp L1291-1296",
        [0x68, 0x16],
    ),
    // ---- protocol v2, Command 2 ----
    // The two rows below reach a device only on models with `SonyCaps::voice_guidance` whose T2 list
    // names 0x41 or 0x42.
    on_command2(doc_read(
        "2026-12-25",
        "PTV2T2.VOICE_GUIDANCE_GET_PARAM (BudsLink's sub-id is 0x03)",
        "46 01, answered 47 01 off language",
        "https://github.com/andreabedini/overheard/blob/91b42ca704ab4ef070e442156f0f81210e5156cd/docs/protocol/05-system-controls-voice-safelistening.md#L270",
        "Gadgetbridge SonyProtocolImplV2.java L470-486 (a0948ee1); overheard on a real WF-C700N; enxy0/omarchy-sony-xm5 34ef5c3 docs/protocol.md L1004, L1347 on a real WH-1000XM5 and WF-1000XM5",
        [0x46, 0x01],
    )),
    on_command2(doc_read(
        "2026-12-25",
        "PTV2T2.VOICE_GUIDANCE_SET_PARAM (BudsLink's sub-id is 0x03)",
        "48 01 on=0x00 off=0x01, notified 49 01",
        "https://github.com/andreabedini/overheard/blob/91b42ca704ab4ef070e442156f0f81210e5156cd/docs/protocol/05-system-controls-voice-safelistening.md#L270",
        "Gadgetbridge SonyProtocolImplV2.java L478-486 (a0948ee1); mos9527 HeadphonesV2.cpp L914-923 (5e02de2); Fanxingkeming/sony-headphones-control 5ab5e60 docs/linkbuds-capabilities.md L174-182 (a capture of the vendor app on a LinkBuds S: three bytes); real WF-C700N, WH-1000XM5, WF-1000XM5 and WF-1000XM6 (docs/sony-id-audit.md)",
        [0x48, 0x01],
    )),
    doc(
        V2,
        C2,
        0x36,
        0x00,
        "PTV2T2.PERI_GET_PARAM / classic Bluetooth",
        "PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT = 0x00",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L334",
        "mos9527 ProtocolV2T2.hpp L334, L43; HeadphonesV2.cpp L149-156 sends it; BudsLink sonySocketV2.js L1010-1016",
    ),
    doc(
        V2,
        C2,
        0x36,
        0x02,
        "PTV2T2.PERI_GET_PARAM / class of device",
        "PeripheralInquiredType::PAIRING_DEVICE_MANAGEMENT_WITH_BLUETOOTH_CLASS_OF_DEVICE = 0x02",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L336",
        "mos9527 ProtocolV2T2.hpp L336; HeadphonesV2.cpp L136-145 sends it; BudsLink sonySocketV2.js L1010-1016",
    ),
    doc(
        V2,
        C2,
        0x06,
        0x00,
        "PTV2T2.CONNECT_GET_SUPPORT_FUNCTION (Command 2)",
        "ConnectGetSupportFunction on Command 2 (06 00, FIXED_VALUE = 0x00)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L689",
        "mos9527 ProtocolV2T2.hpp L25, struct L689-696, FIXED_VALUE L104-106; HeadphonesV2.cpp L35-38 sends it when the device has table 2; BudsLink sonySocketV2.js L191",
    ),
    doc(
        V2,
        C1,
        0xF6,
        0x03,
        "PTV2T1.SYSTEM_GET_PARAM / button modes left right",
        "SystemGetParam with SystemInquiredType::ASSIGNABLE_SETTINGS = 0x03",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787",
        "mos9527 ProtocolV2T1.hpp L521, L1591, struct L8787; HeadphonesV2.cpp L231-232 sends it; BudsLink sonySocketV2.js L689-697",
    ),
    doc(
        V2,
        C1,
        0xF8,
        0x03,
        "PTV2T1.SYSTEM_SET_PARAM / button modes left right",
        "SystemSetParamAssignableSettings (type 0x03, counted Preset list)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9771",
        "mos9527 ProtocolV2T1.hpp L523, L1359-1387, struct L9771-9780; HeadphonesV2.cpp L850-852 sends it; BudsLink sonySocketV2.js L715-724",
    ),
    doc(
        V2,
        C1,
        0x66,
        0x30,
        "PTV2T1.NCASM_GET_PARAM / ambient sound button",
        "NcAsmGetParam with NcAsmInquiredType::NC_AMB_TOGGLE = 0x30",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L5173",
        "mos9527 ProtocolV2T1.hpp L446, L1145, struct L5173; HeadphonesV2.cpp L251 sends it; BudsLink sonySocketV2.js L726-733",
    ),
    doc(
        V2,
        C1,
        0x68,
        0x30,
        "PTV2T1.NCASM_SET_PARAM / ambient sound button",
        "NcAsmSetParamNcAmbToggle (type 0x30, Function 0x01-0x04)",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/40f6d291f6c746e25096fd2a8fbd03302966ac1c/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L6114",
        "mos9527 ProtocolV2T1.hpp L448, L890-896, struct L6114; HeadphonesV2.cpp L465-468 sends it; BudsLink sonySocketV2.js L762-786",
    ),
    // The settings a device lists itself (`super::super::listed`).
    own(
        "CommonGetStatus / AUDIO_CODEC",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3327",
        [0x12, 0x02],
    ),
    own(
        "PowerGetParam / POWER_SAVE_MODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L7004",
        [0x26, 0x06],
    ),
    own(
        "PowerGetParam / CARING_CHARGE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L7004",
        [0x26, 0x0C],
    ),
    own(
        "PowerSetParamSettingOnOff / POWER_SAVE_MODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L7823",
        [0x28, 0x06],
    ),
    own(
        "PowerSetParamSettingOnOff / CARING_CHARGE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L7823",
        [0x28, 0x0C],
    ),
    own(
        "GsGetCapability / GENERAL_SETTING1",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4359",
        [0xD0, 0xD1],
    ),
    own(
        "GsGetCapability / GENERAL_SETTING2",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4359",
        [0xD0, 0xD2],
    ),
    own(
        "GsGetCapability / GENERAL_SETTING3",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4359",
        [0xD0, 0xD3],
    ),
    own(
        "GsGetCapability / GENERAL_SETTING4",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4359",
        [0xD0, 0xD4],
    ),
    own(
        "GsGetParam / GENERAL_SETTING1",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4374",
        [0xD6, 0xD1],
    ),
    own(
        "GsGetParam / GENERAL_SETTING2",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4374",
        [0xD6, 0xD2],
    ),
    own(
        "GsGetParam / GENERAL_SETTING3",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4374",
        [0xD6, 0xD3],
    ),
    own(
        "GsGetParam / GENERAL_SETTING4",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4374",
        [0xD6, 0xD4],
    ),
    own(
        "GsSetParamBoolean / GENERAL_SETTING1",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4577",
        [0xD8, 0xD1],
    ),
    own(
        "GsSetParamBoolean / GENERAL_SETTING2",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4577",
        [0xD8, 0xD2],
    ),
    own(
        "GsSetParamBoolean / GENERAL_SETTING3",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4577",
        [0xD8, 0xD3],
    ),
    own(
        "GsSetParamBoolean / GENERAL_SETTING4",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L4577",
        [0xD8, 0xD4],
    ),
    own(
        "AudioGetStatus / BGM_MODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2424",
        [0xE2, 0x03],
    ),
    own(
        "AudioGetParam / BGM_MODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2411",
        [0xE6, 0x03],
    ),
    own(
        "AudioSetParamBGMMode / BGM_MODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3155",
        [0xE8, 0x03],
    ),
    own(
        "AudioGetStatus / UPMIX_CINEMA",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2424",
        [0xE2, 0x04],
    ),
    own(
        "AudioGetParam / UPMIX_CINEMA",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2411",
        [0xE6, 0x04],
    ),
    own(
        "AudioSetParamUpmixCinema / UPMIX_CINEMA",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3246",
        [0xE8, 0x04],
    ),
    own(
        "AudioGetStatus / VOICE_CONTENTS",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2424",
        [0xE2, 0x06],
    ),
    own(
        "AudioGetParam / VOICE_CONTENTS",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2411",
        [0xE6, 0x06],
    ),
    own(
        "AudioSetParamVoiceContents / VOICE_CONTENTS",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3291",
        [0xE8, 0x06],
    ),
    own(
        "AudioGetStatus / SOUND_LEAKAGE_REDUCTION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2424",
        [0xE2, 0x07],
    ),
    own(
        "AudioGetParam / SOUND_LEAKAGE_REDUCTION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2411",
        [0xE6, 0x07],
    ),
    own(
        "AudioSetParamSoundLeakageReduction / SOUND_LEAKAGE_REDUCTION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3231",
        [0xE8, 0x07],
    ),
    own(
        "AudioGetStatus / BGM_MODE_AND_ERRORCODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2424",
        [0xE2, 0x09],
    ),
    own(
        "AudioGetParam / BGM_MODE_AND_ERRORCODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L2411",
        [0xE6, 0x09],
    ),
    own(
        "AudioSetParamBGMMode / BGM_MODE_AND_ERRORCODE",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3155",
        [0xE8, 0x09],
    ),
    own(
        "SystemGetParam / VIBRATOR",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787",
        [0xF6, 0x00],
    ),
    own(
        "SystemSetParamCommon / VIBRATOR",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9813",
        [0xF8, 0x00],
    ),
    own(
        "SystemGetParam / AUTO_VOLUME",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787",
        [0xF6, 0x0A],
    ),
    own(
        "SystemSetParamCommon / AUTO_VOLUME",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9813",
        [0xF8, 0x0A],
    ),
    own(
        "SystemGetParam / HEAD_GESTURE_ON_OFF",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787",
        [0xF6, 0x0F],
    ),
    own(
        "SystemSetParamCommon / HEAD_GESTURE_ON_OFF",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9813",
        [0xF8, 0x0F],
    ),
    // Which functions the touch sensors can have, and the form with a limitation (`v2::touch_choices`).
    own(
        "SystemGetCapability / ASSIGNABLE_SETTINGS",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8761",
        [0xF0, 0x03],
    ),
    own(
        "SystemGetCapability / ASSIGNABLE_SETTINGS_WITH_LIMITATION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8761",
        [0xF0, 0x0E],
    ),
    own(
        "SystemGetParam / ASSIGNABLE_SETTINGS_WITH_LIMITATION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L8787",
        [0xF6, 0x0E],
    ),
    own(
        "SystemSetParamAssignableSettingsWithLimit / ASSIGNABLE_SETTINGS_WITH_LIMITATION",
        "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L9783",
        [0xF8, 0x0E],
    ),
];

/// Commands the code can build but that are turned off, each with the reason shown to the user.
///
/// A command is here when its second source sends something different from BudsLink (another
/// layout, another type) or has no request for it at all, so the bytes cannot be vouched for. A
/// source that merely does not implement a variant is not a disagreement (that case is on
/// [`SENT_COMMANDS`] when the vendor-derived table names the same bytes). No corrected value is on
/// the wire: a difference is to be settled by a capture from a real device, not guessed.
// derived-upstream (BudsLink) + derived-doc (mos9527/SonyHeadphonesClient 40f6d291 and Gadgetbridge
// e5507037 on Codeberg, read 2026-12-01).
pub const DISABLED_COMMANDS: &[DisabledCommand] = &[
    off(
        V2,
        C1,
        0x56,
        0x01,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.EBB",
        "mos9527 ProtocolV2T1.hpp L4108: the reply is a bass level, not a preset; no second client sends this read (Gadgetbridge and mos9527 ask type 0x00)",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x56,
        0x02,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE",
        "mos9527 names the type (ProtocolV2T1.hpp L736-748) but asks type 0x00, as Gadgetbridge does; no second client sends this read",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x56,
        0x31,
        "PTV2T1.EQEBB_GET_PARAM / EqInquiredType.CUSTOM_EQ",
        "mos9527 names the type (ProtocolV2T1.hpp L736-748) but asks type 0x00, as Gadgetbridge does; no second client sends this read",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x58,
        0x01,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.EBB",
        "mos9527 ProtocolV2T1.hpp L4239-4246: `58 01 level`; BudsLink writes `58 01 preset 00`",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x58,
        0x02,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.PRESET_EQ_NONCUSTOMIZABLE",
        "mos9527 names the type (ProtocolV2T1.hpp L736-748) but writes type 0x00, as Gadgetbridge does; no second source has this layout",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x58,
        0x31,
        "PTV2T1.EQEBB_SET_PARAM / EqInquiredType.CUSTOM_EQ",
        "mos9527 ProtocolV2T1.hpp L10663-10669: the bands follow the type with no preset byte; BudsLink writes `58 31 preset count bands`",
        EQ_OFF,
    ),
    off(
        V2,
        C1,
        0x66,
        0x21,
        "PTV2T1.NCASM_GET_PARAM / type 0x21 (ambient on/off)",
        "mos9527 ProtocolV2T1.hpp L1143 and L5636 name it; no second client sends this read",
        NC_OFF,
    ),
    off(
        V2,
        C1,
        0x68,
        0x21,
        "PTV2T1.NCASM_SET_PARAM / type 0x21 (ambient on/off)",
        "mos9527 ProtocolV2T1.hpp L5977-5990: the last byte is on/off (0 or 1); BudsLink writes a level there",
        NC_OFF,
    ),
    off(
        V2,
        C2,
        0x46,
        0x03,
        "PTV2T2.VOICE_GUIDANCE_GET_PARAM / sub-id 0x03",
        "Gadgetbridge (SonyProtocolImplV2.java L633-641) and mos9527 (HeadphonesV2.cpp L285-287) send sub-id 0x01; mos9527 ProtocolV2T2.hpp L612 names 0x03 for devices with only an on/off setting",
        VOICE_OFF,
    ),
    off(
        V2,
        C2,
        0x48,
        0x03,
        "PTV2T2.VOICE_GUIDANCE_SET_PARAM / sub-id 0x03",
        "Gadgetbridge (SonyProtocolImplV2.java L644-654) sends sub-id 0x01; mos9527 ProtocolV2T2.hpp L4650-4657 has `48 03 on/off` for devices with only an on/off setting",
        VOICE_OFF,
    ),
];

/// Commands that must never be sent, by opcode and sub-id (or an opcode with every sub-id).
/// Values and names are copied exactly.
///
/// Gadgetbridge (Codeberg HEAD e5507037, 2026-11-29) has factory reset, reboot and
/// connect-two-devices commands; the vendor-derived tables of mos9527 name the test modes. The
/// pairing-list writes come from BudsLink, which names them `connectDevice`, `disconnectDevice` and
/// `unpairDevice`. The match is at sub-id granularity where the opcode also carries commands we
/// send: factory reset is `F8 09` while speak-to-chat, which we send, is `F8 0C`. Everything else
/// that is dangerous is refused because it is on no list (the allowlist fails closed); see
/// `docs/sony-id-audit.md`.
// derived-doc: Freeyourgadget/Gadgetbridge `PayloadTypeV1.java` and `PayloadTypeV2.java`,
// `SonyProtocolImplV2.java`, Codeberg commit e5507037086e5dd7388a47f731f8ed80f03a1823; mos9527
// `ProtocolV2T1.hpp`, commit 40f6d291f6c746e25096fd2a8fbd03302966ac1c; all read 2026-12-01.
// derived-upstream for the pairing entries: BudsLink sonySocketV1.js :787-808 and
// sonySocketV2.js :1076-1097, commit c7d169b.
pub const NEVER_SENT: &[NeverSentCommand] = &[
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x22,
        sub: None,
        name: "PayloadTypeV1.POWER_OFF",
        source: "powers the device off (powerOff builds [0x22, 0x00, 0x01]); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0x24,
        sub: None,
        name: "PayloadTypeV2.POWER_SET",
        source: "powers the device off (powerOff builds [0x24, 0x03, 0x01]); Gadgetbridge SonyProtocolImplV2.java L686-695, mos9527 ProtocolV2T1.hpp L398, L1329",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x84,
        sub: None,
        name: "PayloadTypeV1.NOISE_CANCELLING_OPTIMIZER_START",
        source: "starts the noise-cancelling optimiser calibration on the device; Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0x90,
        sub: None,
        name: "PayloadTypeV1.SOMETHING_GET",
        source: "undocumented command Gadgetbridge notes the vendor app sends sometimes; Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V1,
        kind: C1,
        opcode: 0xC4,
        sub: None,
        name: "PayloadTypeV1.JSON_GET",
        source: "undocumented device dump (Gadgetbridge: the headphones send a lot of JSON); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x34,
        sub: None,
        name: "PERI_SET_STATUS",
        source: "writes the multipoint (paired-device) status; BudsLink PayloadTypeV1T2/V2T2",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x38,
        sub: None,
        name: "PERI_SET_PARAM",
        source: "writes a paired-device parameter; BudsLink PayloadTypeV2T2",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C2,
        opcode: 0x3C,
        sub: None,
        name: "PERI_SET_EX_PARAM / PERI_SET_EXTENDED_PARAM",
        source: "connects, disconnects or unpairs a paired host by address (sub-id 0x02 is `unpairDevice`); BudsLink",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0xF8,
        sub: Some(0x09),
        name: "PayloadTypeV2.FACTORY_RESET_SET",
        source: "factory reset (factoryReset builds [0xF8, 0x09, 0x01]); Gadgetbridge SonyProtocolImplV2.java L711-720, PayloadTypeV2.java L47; mos9527 ProtocolV2T1.hpp L1597 RESET_SETTINGS = 0x09, ResetType L1431-1434",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0xF8,
        sub: Some(0x0B),
        name: "SystemInquiredType::FACE_TAP_TEST_MODE",
        source: "face-tap test mode; mos9527 ProtocolV2T1.hpp L1599",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0xF8,
        sub: Some(0x10),
        name: "SystemInquiredType::HEAD_GESTURE_TRAINING",
        source: "head-gesture training mode; mos9527 ProtocolV2T1.hpp L1604",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0x66,
        sub: Some(0x40),
        name: "NcAsmInquiredType::NC_TEST_MODE",
        source: "noise-cancelling test mode, read; mos9527 ProtocolV2T1.hpp L1146, BudsLink sonyConfig.js L106",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0x68,
        sub: Some(0x40),
        name: "NcAsmInquiredType::NC_TEST_MODE",
        source: "noise-cancelling test mode, write; mos9527 ProtocolV2T1.hpp L1146, BudsLink sonyConfig.js L106",
    },
    NeverSentCommand {
        scope: Scope::Both,
        kind: C1,
        opcode: 0x98,
        sub: None,
        name: "PayloadTypeV2.SYSTEM_CONTROL_SET / ALERT_SET_PARAM",
        source: "reboots the device (reboot builds [0x98, 0x00, 0x16, 0x01] on v2, SonyProtocolImplV2.java L698-708, and [0x98, 0x01, 0x02, 0x01] on v1, SonyProtocolImplV1.java L668-678) and applies connect-two-devices ([0x98, 0x00, 0x06, 0x01], SonyProtocolImplV2.java L393-405); Gadgetbridge",
    },
    NeverSentCommand {
        scope: Scope::V2,
        kind: C1,
        opcode: 0x0F,
        sub: None,
        name: "GET_TEST",
        source: "device test-mode read; mos9527 ProtocolV2T1.hpp L386",
    },
];

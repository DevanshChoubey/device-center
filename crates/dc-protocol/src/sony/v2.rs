// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Sony protocol v2 messages: request payloads and reply/notification decoding.
//!
//! v2 shares the frame layer and most message types with [`super::v1`]; what differs is the
//! opcode table (`PayloadTypeV2T1`) and the per-device [`Context`] that the support list
//! decides: which battery type codes and which EQ inquiry type the device understands.

use super::frame::MessageType;
use super::v1::{
    BatteryKind, Message, MessageError, Request, band_to_wire, battery_parts, decode_device_info,
    decode_eq, too_short,
};
use crate::model::SonyCaps;

// Opcodes (`sonyConfig.js` `PayloadTypeV2T1` :318-357).
const OP_GET_PROTOCOL_INFO: u8 = 0x00;
const OP_RET_PROTOCOL_INFO: u8 = 0x01;
const OP_GET_DEVICE_INFO: u8 = 0x04;
const OP_RET_DEVICE_INFO: u8 = 0x05;
const OP_GET_SUPPORT: u8 = 0x06;
const OP_RET_SUPPORT: u8 = 0x07;
const OP_GET_BATTERY: u8 = 0x22;
const OP_RET_BATTERY: u8 = 0x23;
const OP_NTFY_BATTERY: u8 = 0x25;
const OP_GET_EQ: u8 = 0x56;
const OP_RET_EQ: u8 = 0x57;
const OP_SET_EQ: u8 = 0x58;
const OP_NTFY_EQ: u8 = 0x59;

/// `ValueType.FIXED`: the filler byte of a parameterless request.
const VALUE_FIXED: u8 = 0x00;
/// `ValueType.FW_VERSION`: the device-info sub-type for the firmware version.
const VALUE_FW_VERSION: u8 = 0x02;
/// Number of EQ bands carried on the wire.
const EQ_BANDS: u8 = 0x06;

// Battery type codes (`BatteryType` :76-83).
const BATTERY_SINGLE_THD: u8 = 0x08;
const BATTERY_DUAL_THD: u8 = 0x09;
const BATTERY_CASE_THD: u8 = 0x0A;

// Support-function ids (`FunctionTypeV2T1`, `FunctionTypeV2T2`).
const FN_BATTERY_SINGLE: u8 = 0x20;
const FN_BATTERY_DUAL: u8 = 0x21;
const FN_BATTERY_CASE: u8 = 0x22;
const FN_BATTERY_SINGLE_THD: u8 = 0x28;
const FN_BATTERY_DUAL_THD: u8 = 0x29;
const FN_BATTERY_CASE_THD: u8 = 0x2A;
// 0x30 is a `FunctionTypeV2T2` id (PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT), but upstream tests it
// against the T1 list: `_getCurrentState` :1461 calls `_supports` (:82, reads the T1 list), not
// `_supportsV2` (:86). We match upstream on purpose; do not "fix" this to read the T2 list.
// [sonySocketV2.js, c7d169b]
const FN_PAIRING_CLASSIC_BT: u8 = 0x30;
const FN_EQ_PRESET: u8 = 0x50;
const FN_EQ_EBB: u8 = 0x51;
const FN_EQ_NON_CUSTOMIZABLE: u8 = 0x52;
const FN_EQ_CUSTOM: u8 = 0x55;
const FN_EQ_AND_ERRORCODE: u8 = 0x57;

/// What the device's support list decided, needed to build requests and read replies.
///
/// Built from the T1 support list with [`Context::from_support`]; [`Context::default`] is the
/// state before any list arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// The T1 support list was not empty.
    pub listed: bool,
    /// Battery type code for the single battery, if the device lists one.
    pub battery_single: Option<u8>,
    /// Battery type code for the left/right buds, if the device lists one.
    pub battery_dual: Option<u8>,
    /// Battery type code for the case, if the device lists one.
    pub battery_case: Option<u8>,
    /// EQ inquiry type byte.
    pub eq_inquiry: u8,
    /// Ambient-sound-control type, if the device lists one.
    pub asm_type: Option<u8>,
    /// Pairing-management connection type.
    pub connection_type: u8,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            listed: false,
            battery_single: None,
            battery_dual: None,
            battery_case: None,
            eq_inquiry: 0x01,
            asm_type: None,
            connection_type: 0x02,
        }
    }
}

/// The code of the first id of `order` the list contains, as upstream's `if/else if` chain.
fn first_listed(list: &[u8], order: &[(u8, u8)]) -> Option<u8> {
    order
        .iter()
        .find(|(id, _)| list.contains(id))
        .map(|(_, code)| *code)
}

impl Context {
    /// Reads the T1 support-function ids (`_getCurrentState` :1383-1430, :1461-1466).
    pub fn from_support(t1: &[u8]) -> Context {
        Context {
            listed: !t1.is_empty(),
            battery_single: first_listed(
                t1,
                &[(FN_BATTERY_SINGLE_THD, 0x08), (FN_BATTERY_SINGLE, 0x00)],
            ),
            battery_dual: first_listed(t1, &[(FN_BATTERY_DUAL_THD, 0x09), (FN_BATTERY_DUAL, 0x01)]),
            battery_case: first_listed(t1, &[(FN_BATTERY_CASE_THD, 0x0A), (FN_BATTERY_CASE, 0x02)]),
            eq_inquiry: first_listed(
                t1,
                &[
                    (FN_EQ_PRESET, 0x00),
                    (FN_EQ_EBB, 0x01),
                    (FN_EQ_NON_CUSTOMIZABLE, 0x02),
                    (FN_EQ_AND_ERRORCODE, 0x04),
                    (FN_EQ_CUSTOM, 0x31),
                ],
            )
            .unwrap_or(0x01),
            asm_type: first_listed(
                t1,
                &[
                    (0x6D, 0x19),
                    (0x6B, 0x17),
                    (0x68, 0x15),
                    (0x67, 0x22),
                    (0x66, 0x21),
                ],
            ),
            connection_type: first_listed(t1, &[(FN_PAIRING_CLASSIC_BT, 0x00)]).unwrap_or(0x02),
        }
    }

    /// The battery type code to ask for `kind`, if the device listed one.
    pub fn battery_code(&self, kind: BatteryKind) -> Option<u8> {
        match kind {
            BatteryKind::Single => self.battery_single,
            BatteryKind::Dual => self.battery_dual,
            BatteryKind::Case => self.battery_case,
        }
    }
}

/// The command payload for a request on protocol v2. Validates first and never substitutes a
/// value.
///
/// # Errors
/// Any error of [`Request::validate`]; [`MessageError::NotOnModel`] for a battery the device did
/// not list; [`MessageError::NotPorted`] for requests a later task adds.
pub fn payload(
    request: &Request,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    request.validate()?;
    // Caps matter to later requests (wind, timed power off); this task's requests do not use them.
    let _ = caps;
    match request {
        Request::ProtocolInfo => Ok(vec![OP_GET_PROTOCOL_INFO, VALUE_FIXED]),
        Request::Firmware => Ok(vec![OP_GET_DEVICE_INFO, VALUE_FW_VERSION]),
        Request::SupportFunctions | Request::SupportFunctions2 => {
            Ok(vec![OP_GET_SUPPORT, VALUE_FIXED])
        }
        Request::Battery(kind) => {
            let code = context
                .battery_code(*kind)
                .ok_or(MessageError::NotOnModel {
                    what: "battery type not listed by the device",
                })?;
            Ok(vec![OP_GET_BATTERY, code])
        }
        Request::Equalizer => Ok(vec![OP_GET_EQ, context.eq_inquiry]),
        Request::SetEqPreset(preset) => {
            Ok(vec![OP_SET_EQ, context.eq_inquiry, preset.code(), 0x00])
        }
        Request::SetEqBands { preset, bands } => {
            // `payload` ran `request.validate()` first, which checks the preset and the bands.
            let mut out = vec![OP_SET_EQ, context.eq_inquiry, preset.code(), EQ_BANDS];
            for band in bands {
                out.push(band_to_wire(*band)?);
            }
            Ok(out)
        }
        Request::NcAsm { .. } => not_ported("noise control is not ported on protocol v2 yet"),
        Request::SetNcAsm(_) => {
            not_ported("setting noise control is not ported on protocol v2 yet")
        }
        Request::SpeakToChat | Request::SpeakToChatConfig => {
            not_ported("speak-to-chat is not ported on protocol v2 yet")
        }
        Request::SetSpeakToChat(_) | Request::SetSpeakToChatConfig(_) => {
            not_ported("setting speak-to-chat is not ported on protocol v2 yet")
        }
        Request::PauseWhenTakenOff | Request::SetPauseWhenTakenOff(_) => {
            not_ported("pause when taken off is not ported on protocol v2 yet")
        }
        Request::AutoPowerOff | Request::SetAutoPowerOff(_) => {
            not_ported("automatic power off is not ported on protocol v2 yet")
        }
        Request::Dsee | Request::SetDsee(_) => not_ported("DSEE is not ported on protocol v2 yet"),
        Request::VoiceNotifications | Request::SetVoiceNotifications(_) => {
            not_ported("voice notifications are not ported on protocol v2 yet")
        }
        Request::PairedHosts => not_ported("paired hosts are not ported on protocol v2 yet"),
    }
}

fn not_ported(what: &'static str) -> Result<Vec<u8>, MessageError> {
    Err(MessageError::NotPorted { what })
}

/// The message type a request is sent as on protocol v2: Command 2 for the T2 support list,
/// Command 1 for everything else this task knows.
pub fn message_type(request: &Request) -> MessageType {
    match request {
        Request::SupportFunctions2
        | Request::VoiceNotifications
        | Request::SetVoiceNotifications(_)
        | Request::PairedHosts => MessageType::Command2,
        Request::ProtocolInfo
        | Request::Firmware
        | Request::SupportFunctions
        | Request::Battery(_)
        | Request::Equalizer
        | Request::NcAsm { .. }
        | Request::SetNcAsm(_)
        | Request::SetEqPreset(_)
        | Request::SetEqBands { .. }
        | Request::SpeakToChat
        | Request::SetSpeakToChat(_)
        | Request::SpeakToChatConfig
        | Request::SetSpeakToChatConfig(_)
        | Request::PauseWhenTakenOff
        | Request::SetPauseWhenTakenOff(_)
        | Request::AutoPowerOff
        | Request::SetAutoPowerOff(_)
        | Request::Dsee
        | Request::SetDsee(_) => MessageType::Command1,
    }
}

/// Decodes one command payload of the given type on protocol v2. Opcodes no task handles yet
/// decode to [`Message::Unknown`].
///
/// # Errors
/// [`MessageError`] when the payload is empty, has the wrong length, or holds a value outside
/// its valid range. Nothing is clamped or replaced.
pub fn decode(
    kind: MessageType,
    payload: &[u8],
    _context: &Context,
) -> Result<Message, MessageError> {
    let Some((&opcode, _)) = payload.split_first() else {
        return Err(MessageError::Empty);
    };
    match kind {
        MessageType::Command1 => match opcode {
            OP_RET_PROTOCOL_INFO => decode_protocol_info(payload),
            OP_RET_DEVICE_INFO => decode_device_info(payload),
            OP_RET_SUPPORT => decode_support(payload).map(Message::SupportFunctions),
            OP_RET_BATTERY => decode_battery(payload, false),
            OP_NTFY_BATTERY => decode_battery(payload, true),
            OP_RET_EQ => decode_eq(payload, false),
            OP_NTFY_EQ => decode_eq(payload, true),
            other => Ok(unknown(other, payload)),
        },
        MessageType::Command2 => match opcode {
            OP_RET_SUPPORT => decode_support(payload).map(Message::SupportFunctions2),
            other => Ok(unknown(other, payload)),
        },
        MessageType::Ack | MessageType::Unknown(_) => Ok(unknown(opcode, payload)),
    }
}

fn unknown(opcode: u8, payload: &[u8]) -> Message {
    Message::Unknown {
        opcode,
        len: payload.len(),
    }
}

// `_parseProtocolInfo` :97: `01 p1 p2 p3 p4`, at least 5 bytes; major = p1 p2, minor = p3 p4.
fn decode_protocol_info(payload: &[u8]) -> Result<Message, MessageError> {
    match payload {
        [_, p1, p2, p3, p4, ..] => Ok(Message::ProtocolInfo {
            major: u16::from_be_bytes([*p1, *p2]),
            minor: u16::from_be_bytes([*p3, *p4]),
        }),
        _ => Err(too_short(payload)),
    }
}

// `_parseSupportFunctionInfo` :151: `07 xx n (id priority)*n`. Upstream accepts trailing bytes;
// we require the exact length so a damaged list is never half-read (rule A8).
fn decode_support(payload: &[u8]) -> Result<Vec<u8>, MessageError> {
    let [_, _, count, pairs @ ..] = payload else {
        return Err(too_short(payload));
    };
    let expected = usize::from(*count).saturating_mul(2);
    if pairs.len() != expected {
        return Err(too_short(payload));
    }
    Ok(pairs.iter().step_by(2).copied().collect())
}

/// v2 charging status (`BatteryStatus` :85-90): `00` not charging, `01` charging, `03` charged
/// (upstream treats it as charging), anything else (`02` is unknown) is not known.
fn charging(status: u8) -> Option<bool> {
    match status {
        0x00 => Some(false),
        0x01 | 0x03 => Some(true),
        _ => None,
    }
}

// `_parseBatteryStatus` :286: codes 08/09/0A are the THD variants of 00/01/02; any other code is
// kept visible as unknown.
fn decode_battery(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let Some(code) = payload.get(1).copied() else {
        return Err(too_short(payload));
    };
    let base = match code {
        BATTERY_SINGLE_THD => 0x00,
        BATTERY_DUAL_THD => 0x01,
        BATTERY_CASE_THD => 0x02,
        other => other,
    };
    let Some(kind) = BatteryKind::from_code(base) else {
        return Ok(unknown(payload.first().copied().unwrap_or(0), payload));
    };
    let parts = battery_parts(kind, payload, charging)?;
    Ok(Message::Battery {
        kind,
        pushed,
        parts,
    })
}

#[cfg(test)]
mod tests {
    use dc_core::{Battery, Part, Percent};

    use super::super::frame::MessageType;
    use super::super::v1::{BatteryKind, EqPreset, Message, MessageError, Request};
    use super::{Context, decode, message_type, payload};
    use crate::model::SonyCaps;

    // `sonySocketV2.js` is at commit c7d169b throughout; line numbers are in that file.

    fn battery(level: u8, charging: Option<bool>) -> Battery {
        Battery {
            percent: Percent::new(level).unwrap(),
            charging,
        }
    }

    fn ctx_eq(inquiry: u8) -> Context {
        Context {
            eq_inquiry: inquiry,
            ..Context::default()
        }
    }

    // derived-upstream: `_getCurrentState` :1383-1400 tests THD (`0x28`, `0x29`, `0x2A`) before
    // the indicator ids (`0x20`, `0x21`, `0x22`); `BatteryType` sonyConfig.js :76-83 gives the
    // codes THD `08 09 0A`, indicator `00 01 02`. [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn context_from_support_picks_thd_first() {
        let c = Context::from_support(&[0x20, 0x28, 0x21, 0x22, 0x2A]);
        assert_eq!(c.battery_single, Some(0x08));
        assert_eq!(c.battery_dual, Some(0x01));
        assert_eq!(c.battery_case, Some(0x0A));
        assert!(c.listed);
    }

    // derived-upstream: `_getCurrentState` :1401-1430 `if/else if` chains. EQ order PRESET_EQ
    // (0x50 -> 00), EBB (0x51 -> 01), NON_CUSTOMIZABLE (0x52 -> 02), AND_ERRORCODE (0x57 -> 04),
    // CUSTOM_EQ (0x55 -> 31), else EBB (01), codes from `EqInquiryType` sonyConfig.js :152-158.
    // ASM order :1421-1430: 0x6D, 0x6B, 0x68, 0x67, 0x66, else unset. [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn context_from_support_eq_and_asm_order() {
        assert_eq!(Context::from_support(&[0x55, 0x51]).eq_inquiry, 0x01);
        assert_eq!(Context::from_support(&[]).eq_inquiry, 0x01);
        assert_eq!(Context::from_support(&[0x57]).eq_inquiry, 0x04);
        assert_eq!(Context::from_support(&[0x55]).eq_inquiry, 0x31);
        assert_eq!(Context::from_support(&[0x52, 0x57]).eq_inquiry, 0x02);
        assert_eq!(Context::from_support(&[0x66, 0x6B]).asm_type, Some(0x17));
        assert_eq!(Context::from_support(&[0x68, 0x67]).asm_type, Some(0x15));
        assert_eq!(Context::from_support(&[0x6D, 0x6B]).asm_type, Some(0x19));
        assert_eq!(Context::from_support(&[0x61]).asm_type, None);
        assert!(!Context::from_support(&[]).listed);
    }

    // derived-upstream: `_getCurrentState` :1461-1466 picks PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT
    // (00) when listed, else the class-of-device type (02). The id is a T2 id tested against the T1
    // list, as upstream does (`_supports` :82 reads T1). [sonySocketV2.js, c7d169b]
    #[test]
    fn context_connection_type_reads_the_t1_list() {
        assert_eq!(Context::from_support(&[0x30]).connection_type, 0x00);
        assert_eq!(Context::from_support(&[0x32]).connection_type, 0x02);
        assert_eq!(Context::from_support(&[]).connection_type, 0x02);
    }

    // derived-upstream: `_parseProtocolInfo` :97-118 reads payload[1..5] as one big-endian u32
    // and splits it into major (high 16) and minor (low 16); it ignores shorter payloads. [sonySocketV2.js, c7d169b]
    #[test]
    fn protocol_info_is_big_endian_u16_pair() {
        let c = Context::default();
        assert_eq!(
            decode(MessageType::Command1, &[1, 0, 2, 0, 1], &c).unwrap(),
            Message::ProtocolInfo { major: 2, minor: 1 }
        );
        assert_eq!(
            decode(MessageType::Command1, &[1, 1, 0, 0, 0], &c).unwrap(),
            Message::ProtocolInfo {
                major: 256,
                minor: 0
            }
        );
        assert!(matches!(
            decode(MessageType::Command1, &[1, 0, 2, 0], &c),
            Err(MessageError::TooShort { len: 4, .. })
        ));
    }

    // derived-upstream: `_parseSupportFunctionInfo` :151-186 reads `n = payload[2]` and n
    // (id, priority) pairs from payload[3..]; it needs 3 + 2n bytes. [sonySocketV2.js, c7d169b]
    #[test]
    fn support_t1_has_priority_pairs() {
        let c = Context::default();
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x07, 0x00, 0x02, 0x28, 0x01, 0x6b, 0x00],
                &c
            )
            .unwrap(),
            Message::SupportFunctions(vec![0x28, 0x6b])
        );
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x07, 0x00, 0x02, 0x28, 0x01, 0x6b],
                &c
            ),
            Err(MessageError::TooShort { len: 6, .. })
        ));
    }

    // derived-upstream: `_parseSupportFunctionInfoV2` :195 has the same layout as T1 but is the
    // handler of the COMMAND_2 reply (`PTV2T2.CONNECT_RET_SUPPORT_FUNCTION`, call at :1237). [sonySocketV2.js, c7d169b]
    #[test]
    fn support_t2_only_on_command_2() {
        let c = Context::default();
        let p = [0x07, 0x00, 0x01, 0x30, 0x00];
        assert_eq!(
            decode(MessageType::Command2, &p, &c).unwrap(),
            Message::SupportFunctions2(vec![0x30])
        );
        assert_eq!(
            decode(MessageType::Command1, &p, &c).unwrap(),
            Message::SupportFunctions(vec![0x30])
        );
    }

    // derived-upstream: `_parseBatteryStatus` :286-330 and `BatteryType` sonyConfig.js :76-83:
    // 08/09/0A are single/dual/case THD, laid out as the indicator types (level then status;
    // dual has two pairs). `BatteryStatus` :85-90: 00 not charging, 01 charging, 03 charged.
    // 0x25 is `POWER_NTFY_STATUS`, 0x23 `POWER_RET_STATUS` (sonyConfig.js :318-357). [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn battery_thd_codes_map_to_kinds() {
        let c = Context::default();
        assert_eq!(
            decode(MessageType::Command1, &[0x23, 0x08, 0x50, 0x00], &c).unwrap(),
            Message::Battery {
                kind: BatteryKind::Single,
                pushed: false,
                parts: vec![(Part::Single, Some(battery(80, Some(false))))],
            }
        );
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x25, 0x09, 0x46, 0x03, 0x00, 0x00],
                &c
            )
            .unwrap(),
            Message::Battery {
                kind: BatteryKind::Dual,
                pushed: true,
                parts: vec![
                    (Part::Left, Some(battery(70, Some(true)))),
                    (Part::Right, None)
                ],
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x23, 0x0a, 0x32, 0x01], &c).unwrap(),
            Message::Battery {
                kind: BatteryKind::Case,
                pushed: false,
                parts: vec![(Part::Case, Some(battery(50, Some(true))))],
            }
        );
        assert_eq!(
            decode(MessageType::Command1, &[0x23, 0x03, 0x32, 0x01], &c).unwrap(),
            Message::Unknown {
                opcode: 0x23,
                len: 4
            }
        );
    }

    // derived-upstream: `BatteryStatus.UNKNOWN` = 02 (sonyConfig.js :85-90). Upstream folds it
    // into "discharging" (:293-298); we report it as unknown (rule A1). [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn battery_status_02_is_unknown_charging() {
        let c = Context::default();
        assert_eq!(
            decode(MessageType::Command1, &[0x23, 0x00, 0x50, 0x02], &c).unwrap(),
            Message::Battery {
                kind: BatteryKind::Single,
                pushed: false,
                parts: vec![(Part::Single, Some(battery(80, None)))],
            }
        );
    }

    // derived-upstream: `_parseBatteryStatus` :305 clamps with `Math.min(payload[2], 100)`; a
    // level above 100 is impossible for a real device, so we reject rather than clamp (rule A8). [sonySocketV2.js, c7d169b]
    #[test]
    fn battery_level_above_100_is_an_error() {
        let c = Context::default();
        assert!(matches!(
            decode(MessageType::Command1, &[0x23, 0x00, 0x65, 0x00], &c),
            Err(MessageError::OutOfRange {
                what: "battery level",
                raw: 0x65
            })
        ));
    }

    // derived-upstream: `_getSingleThdBatteryRequest` :232 sends `[POWER_GET_STATUS (22), type]`
    // with the type chosen from the support list (:1383-1400). [sonySocketV2.js, c7d169b]
    #[test]
    fn battery_request_uses_the_context_code() {
        let with = Context {
            battery_single: Some(0x08),
            ..Context::default()
        };
        assert_eq!(
            payload(
                &Request::Battery(BatteryKind::Single),
                &SonyCaps::NONE,
                &with
            )
            .unwrap(),
            vec![0x22, 0x08]
        );
        assert_eq!(
            payload(
                &Request::Battery(BatteryKind::Single),
                &SonyCaps::NONE,
                &Context::default()
            ),
            Err(MessageError::NotOnModel {
                what: "battery type not listed by the device"
            })
        );
    }

    // derived-upstream: `_getEqualizer` :585 sends `[56, inquiryType]`; `setEqualizerPreset`
    // :620 `[58, inq, preset, 00]`; `setEqualizer` :633 `[58, inq, preset, 06, band+10 ...]`.
    // Preset codes (Bright 10, Custom1 A1) match sonyConfig.js `EqualizerPreset`. Bands
    // [0, 2, 3, 0, -1, 1] + 10 = 0a 0c 0d 0a 09 0b. `_parseEqualizer` :595 reads preset at [2],
    // count at [3], bands from [4] minus 10. [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn eq_uses_the_inquiry_type() {
        let c = ctx_eq(0x00);
        let caps = SonyCaps::NONE;
        assert_eq!(
            payload(&Request::Equalizer, &caps, &c).unwrap(),
            vec![0x56, 0x00]
        );
        assert_eq!(
            payload(&Request::SetEqPreset(EqPreset::Bright), &caps, &c).unwrap(),
            vec![0x58, 0x00, 0x10, 0x00]
        );
        assert_eq!(
            payload(
                &Request::SetEqBands {
                    preset: EqPreset::Custom1,
                    bands: [0, 2, 3, 0, -1, 1]
                },
                &caps,
                &c
            )
            .unwrap(),
            vec![0x58, 0x00, 0xa1, 0x06, 0x0a, 0x0c, 0x0d, 0x0a, 0x09, 0x0b]
        );
        assert_eq!(
            decode(
                MessageType::Command1,
                &[0x57, 0x00, 0x10, 0x06, 0x0a, 0x0c, 0x0d, 0x0a, 0x09, 0x0b],
                &c
            )
            .unwrap(),
            Message::Equalizer {
                preset: EqPreset::Bright,
                bands: [0, 2, 3, 0, -1, 1],
                pushed: false
            }
        );
        assert!(matches!(
            decode(
                MessageType::Command1,
                &[0x59, 0x00, 0x10, 0x06, 0x0a, 0x0c, 0x0d, 0x0a, 0x09, 0x0b],
                &c
            ),
            Ok(Message::Equalizer { pushed: true, .. })
        ));
    }

    // derived-upstream: `_parseEqualizer` :595 accepts a count of 0x0A only for ten-band
    // models (14 bytes, offset 6). The six-band codec here does not carry ten bands, so a
    // 14-byte reply is `TooShort` (length is checked first) and a 10-byte reply claiming ten
    // bands is `OutOfRange` on the band count. [sonySocketV2.js, c7d169b]
    #[test]
    fn eq_ten_band_reply_is_an_error() {
        let c = Context::default();
        let mut ten = vec![0x57, 0x00, 0x10, 0x0a];
        ten.extend([0x06; 10]);
        assert!(matches!(
            decode(MessageType::Command1, &ten, &c),
            Err(MessageError::TooShort { len: 14, .. })
        ));
        let mut six = vec![0x57, 0x00, 0x10, 0x0a];
        six.extend([0x06; 6]);
        assert!(matches!(
            decode(MessageType::Command1, &six, &c),
            Err(MessageError::OutOfRange {
                what: "eq band count",
                raw: 0x0a
            })
        ));
    }

    // derived-upstream: `_getProtocolInfo` :90 `[00, 00]` (CMD1), `_getDeviceInfoFirmware` :121
    // `[04, FW_VERSION=02]`, `_getSupportInfo` :144 `[06, 00]` (CMD1), `_getSupportInfoV2` :188
    // `[06, 00]` on COMMAND_2. [sonySocketV2.js, c7d169b]
    #[test]
    fn init_requests_match_upstream() {
        let c = Context::default();
        let caps = SonyCaps::NONE;
        let cases = [
            (
                Request::ProtocolInfo,
                vec![0x00, 0x00],
                MessageType::Command1,
            ),
            (Request::Firmware, vec![0x04, 0x02], MessageType::Command1),
            (
                Request::SupportFunctions,
                vec![0x06, 0x00],
                MessageType::Command1,
            ),
            (
                Request::SupportFunctions2,
                vec![0x06, 0x00],
                MessageType::Command2,
            ),
        ];
        for (request, bytes, kind) in cases {
            assert_eq!(payload(&request, &caps, &c).unwrap(), bytes);
            assert_eq!(message_type(&request), kind);
        }
    }

    // derived-upstream: `handleMessageType1` :1131 and `handleMessageType2` :1233 switch only on
    // the opcodes they handle and silently drop the rest; we keep them visible as `Unknown`
    // (project rule A9), so the expected `Unknown` is our rule, upstream gives no value.
    // Command-2 `07` is the T2 support list (:1235-1237). sonySocketV2.js, c7d169b.
    #[test]
    fn unhandled_opcodes_are_unknown() {
        let c = Context::default();
        assert_eq!(
            decode(MessageType::Command1, &[0x99, 1, 2], &c).unwrap(),
            Message::Unknown {
                opcode: 0x99,
                len: 3
            }
        );
        assert_eq!(
            decode(MessageType::Command2, &[0x37, 1], &c).unwrap(),
            Message::Unknown {
                opcode: 0x37,
                len: 2
            }
        );
        assert!(matches!(
            decode(MessageType::Command1, &[], &c),
            Err(MessageError::Empty)
        ));
    }

    // derived-upstream: the v2 DSEE request is `_getUpscalingIndicator` :956; it is not ported in
    // this task, so `NotPorted` is our refusal (project rule A9), not an upstream value.
    // [sonySocketV2.js, c7d169b]
    #[test]
    fn later_requests_are_not_ported_yet() {
        let c = Context::default();
        assert!(matches!(
            payload(&Request::Dsee, &SonyCaps::NONE, &c),
            Err(MessageError::NotPorted { .. })
        ));
    }
}

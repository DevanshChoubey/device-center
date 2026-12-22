// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsConfig.js (MessageGroup, codes,
// ANCMode, lines 7-31), gfpsSocket.js (_parseData lines 84-150, _requestAncState lines 152-159,
// sendAncState lines 167-188) and gfpsDevice.js (mode buttons, lines 177-224), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Fast Pair messages: battery, noise control, firmware and model ID.
//!
//! Layouts upstream does not parse (firmware `03 09`, model ID `03 01`, BLE address `03 02`, FHN
//! ephemeral ID `03 0B`, the `0bSVVVVVVV` battery byte) come from the published spec
//! (derived-doc, read 2026-11-30):
//! <https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation> and
//! <https://developers.google.com/nearby/fast-pair/specifications/extensions/batterynotification>.
//!
//! The BLE address and ephemeral ID messages are decoded to a marker that carries no bytes, so
//! they cannot reach a snapshot or a log (rule D7).

use thiserror::Error;

use super::frame::Frame;

/// Message group of device information (`gfpsConfig.js:8`).
const GROUP_DEVICE_INFO: u8 = 0x03;
/// Message group of hearable control (`gfpsConfig.js:9`).
const GROUP_HEARABLE_CONTROL: u8 = 0x08;
/// Device information: model ID (spec `03 01`).
const CODE_MODEL_ID: u8 = 0x01;
/// Device information: BLE address updated (spec `03 02`).
const CODE_BLE_ADDRESS: u8 = 0x02;
/// Device information: battery update (`gfpsConfig.js:14`).
const CODE_BATTERY: u8 = 0x03;
/// Device information: firmware revision (`gfpsConfig.js:15`).
const CODE_FIRMWARE: u8 = 0x09;
/// Device information: FHN ephemeral identifier (spec `03 0B`).
const CODE_EPHEMERAL_ID: u8 = 0x0B;
/// Hearable control: get the noise control state (`gfpsConfig.js:19`).
const CODE_GET_ANC: u8 = 0x11;
/// Hearable control: set the noise control state (`gfpsConfig.js:20`).
const CODE_SET_ANC: u8 = 0x12;
/// Hearable control: noise control state notification (`gfpsConfig.js:21`).
const CODE_NOTIFY_ANC: u8 = 0x13;
/// Message group of acknowledgements (spec `acknowledgement`).
const GROUP_ACK: u8 = 0xFF;
/// The device accepted a message (spec `ff 01`).
const CODE_ACK: u8 = 0x01;
/// The device refused a message (spec `ff 02`).
const CODE_NAK: u8 = 0x02;
/// How many reserved bytes end a SET. They are sent as zero, which a Pixel Buds Pro 2 accepts. Older
/// firmware may expect a message authentication code there and refuse: we have no key and never make one.
const SET_RESERVED_BYTES: usize = 16;

/// Battery byte: the unknown level (`0bS1111111`).
const LEVEL_UNKNOWN: u8 = 0x7F;
/// Battery byte: the charging flag.
const CHARGING_BIT: u8 = 0x80;
/// Highest valid battery percent.
const LEVEL_MAX: u8 = 100;

/// A noise control state (`gfpsConfig.js:26-31`). The device reports exactly one flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AncState {
    /// Noise control off (`0x20`).
    Off,
    /// Transparency (`0x80`).
    Transparency,
    /// Adaptive (`0x40`).
    Adaptive,
    /// Noise cancelling on (`0x08`).
    NoiseCancelling,
    /// A byte that is not exactly one known flag.
    Unknown(u8),
}

impl AncState {
    /// The flag byte; `Unknown(raw)` is `raw`.
    pub fn bit(self) -> u8 {
        match self {
            Self::Off => 0x20,
            Self::Transparency => 0x80,
            Self::Adaptive => 0x40,
            Self::NoiseCancelling => 0x08,
            Self::Unknown(raw) => raw,
        }
    }

    /// The state for a byte: exactly one known flag, else `Unknown(raw)`.
    pub fn from_byte(raw: u8) -> Self {
        match raw {
            0x20 => Self::Off,
            0x80 => Self::Transparency,
            0x40 => Self::Adaptive,
            0x08 => Self::NoiseCancelling,
            other => Self::Unknown(other),
        }
    }
}

/// A set of states (a flag byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AncModes(pub u8);

impl AncModes {
    /// Whether `state` is one of the modes. `Unknown` is never listed.
    pub fn contains(self, state: AncState) -> bool {
        match state {
            AncState::Unknown(_) => false,
            AncState::Off
            | AncState::Transparency
            | AncState::Adaptive
            | AncState::NoiseCancelling => self.0 & state.bit() != 0,
        }
    }

    /// The listed modes in upstream's button order: off, transparency, adaptive, noise
    /// cancelling (`gfpsDevice.js:177-224`). Bits outside the four are not shown.
    pub fn listed(self) -> Vec<AncState> {
        [
            AncState::Off,
            AncState::Transparency,
            AncState::Adaptive,
            AncState::NoiseCancelling,
        ]
        .into_iter()
        .filter(|state| self.contains(*state))
        .collect()
    }
}

/// A noise control notification (`gfpsSocket.js:129-149`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AncStatus {
    /// The device's noise control protocol version, echoed back in a SET.
    pub version: u8,
    /// The states the device offers (the specification's "UI toggles"), echoed back in a SET.
    pub ui_toggles: AncModes,
    /// The states it accepts at this moment. None, for example, while earbuds are not worn.
    pub settable: AncModes,
    /// The current state.
    pub state: AncState,
}

impl AncStatus {
    /// The states a SET may ask for now, in upstream's button order: offered and accepted at this
    /// moment, by the same check that builds the SET ([`request_frame`]).
    pub fn settable_now(self) -> Vec<AncState> {
        self.ui_toggles
            .listed()
            .into_iter()
            .filter(|target| {
                request_frame(&Request::SetAnc {
                    last: self,
                    target: *target,
                })
                .is_ok()
            })
            .collect()
    }
}

/// Why a device refused a message (spec `acknowledgement`, read 2026-12-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedBecause {
    /// It does not know the message in this form.
    NotSupported,
    /// It is busy.
    Busy,
    /// Not allowed in its current state, for example because nobody wears it.
    NotAllowedNow,
    /// It wants a message authentication code, which needs a key only the phone has.
    Unauthenticated,
    /// It is in the requested state already.
    Redundant,
    /// A reason the specification does not name.
    Unknown(u8),
}

impl RefusedBecause {
    fn of(byte: u8) -> Self {
        match byte {
            0x00 => Self::NotSupported,
            0x01 => Self::Busy,
            0x02 => Self::NotAllowedNow,
            0x03 => Self::Unauthenticated,
            0x04 => Self::Redundant,
            other => Self::Unknown(other),
        }
    }
}

/// One battery component's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A level of 0 to 100.
    Percent {
        /// The percent.
        percent: u8,
        /// Whether the charging flag is set.
        charging: bool,
    },
    /// The device says the level is unknown (`0x7F`), for example a bud out of the case.
    Unknown {
        /// Whether the charging flag is set.
        charging: bool,
    },
    /// A level above 100 that is not the unknown marker.
    Invalid {
        /// The whole byte.
        raw: u8,
    },
}

impl Level {
    fn of(byte: u8) -> Self {
        let level = byte & !CHARGING_BIT;
        let charging = byte & CHARGING_BIT != 0;
        if level == LEVEL_UNKNOWN {
            Self::Unknown { charging }
        } else if level > LEVEL_MAX {
            Self::Invalid { raw: byte }
        } else {
            Self::Percent {
                percent: level,
                charging,
            }
        }
    }
}

/// A battery notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Battery {
    /// One component (headphones).
    Single(Level),
    /// Left bud, right bud and case.
    Buds {
        /// Left bud.
        left: Level,
        /// Right bud.
        right: Level,
        /// Charging case.
        case: Level,
    },
}

/// A decoded message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// `03 03`: battery.
    Battery(Battery),
    /// `08 13`: noise control state.
    Anc(AncStatus),
    /// `03 09`: firmware revision text.
    Firmware(String),
    /// `03 01`: the 3-byte Fast Pair model ID.
    ModelId(u32),
    /// `03 02`: the BLE address changed. Its bytes are dropped.
    BleAddressUpdated,
    /// `03 0B`: an ephemeral identifier. Its bytes are dropped.
    EphemeralId,
    /// `ff 01` for our SET: accepted, and the state the device repeats.
    SetAccepted(AncState),
    /// `ff 02` for our SET: refused.
    SetRefused(RefusedBecause),
    /// Anything else, including an acknowledgement that repeats no state (plan call 6): group, code
    /// and payload length only.
    Unknown {
        /// Message group.
        group: u8,
        /// Message code.
        code: u8,
        /// Payload length.
        len: usize,
    },
}

/// Why a message could not be decoded or built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload length does not fit the message.
    #[error("{what} message has {len} bytes")]
    BadLength {
        /// Which message.
        what: &'static str,
        /// The payload length.
        len: usize,
    },
    /// The firmware text is not UTF-8.
    #[error("firmware text is not UTF-8")]
    NotUtf8,
    /// The target state is not one the device offers.
    #[error("noise control state {0:?} is not one the device offers")]
    NotOffered(AncState),
    /// The device offers the target state, but does not accept it at this moment.
    #[error("noise control state {0:?} is not settable now")]
    NotSettable(AncState),
    /// The target state is not a known state.
    #[error("noise control state {0:#04x} is not a known state")]
    UnknownTarget(u8),
}

/// Decodes one frame.
///
/// # Errors
/// [`MessageError::BadLength`] or [`MessageError::NotUtf8`] when a known message is malformed.
/// An unknown group or code is [`Message::Unknown`], never an error (rule A9).
pub fn decode(frame: &Frame) -> Result<Message, MessageError> {
    let payload = frame.payload.as_slice();
    match (frame.group, frame.code) {
        (GROUP_DEVICE_INFO, CODE_BATTERY) => battery(payload).map(Message::Battery),
        (GROUP_DEVICE_INFO, CODE_FIRMWARE) => String::from_utf8(payload.to_vec())
            .map(Message::Firmware)
            .map_err(|_| MessageError::NotUtf8),
        (GROUP_DEVICE_INFO, CODE_MODEL_ID) => match payload {
            [a, b, c] => Ok(Message::ModelId(u32::from_be_bytes([0, *a, *b, *c]))),
            _ => Err(MessageError::BadLength {
                what: "model id",
                len: payload.len(),
            }),
        },
        (GROUP_DEVICE_INFO, CODE_BLE_ADDRESS) => Ok(Message::BleAddressUpdated),
        (GROUP_DEVICE_INFO, CODE_EPHEMERAL_ID) => Ok(Message::EphemeralId),
        (GROUP_HEARABLE_CONTROL, CODE_NOTIFY_ANC) => match payload {
            [version, ui_toggles, settable, state, ..] => Ok(Message::Anc(AncStatus {
                version: *version,
                ui_toggles: AncModes(*ui_toggles),
                settable: AncModes(*settable),
                state: AncState::from_byte(*state),
            })),
            _ => Err(MessageError::BadLength {
                what: "noise control",
                len: payload.len(),
            }),
        },
        (group, code) => Ok(answer_to_set(frame).unwrap_or(Message::Unknown {
            group,
            code,
            len: payload.len(),
        })),
    }
}

/// The answer to our SET, if `frame` is one. Both name the message they answer.
pub(super) fn answer_to_set(frame: &Frame) -> Option<Message> {
    match (frame.group, frame.code, frame.payload.as_slice()) {
        (
            GROUP_ACK,
            CODE_ACK,
            [
                GROUP_HEARABLE_CONTROL,
                CODE_SET_ANC,
                _version,
                _ui,
                _settable,
                state,
            ],
        ) => Some(Message::SetAccepted(AncState::from_byte(*state))),
        (GROUP_ACK, CODE_NAK, [reason, GROUP_HEARABLE_CONTROL, CODE_SET_ANC]) => {
            Some(Message::SetRefused(RefusedBecause::of(*reason)))
        }
        _ => None,
    }
}

fn battery(payload: &[u8]) -> Result<Battery, MessageError> {
    match payload {
        [single] => Ok(Battery::Single(Level::of(*single))),
        [left, right, case] => Ok(Battery::Buds {
            left: Level::of(*left),
            right: Level::of(*right),
            case: Level::of(*case),
        }),
        _ => Err(MessageError::BadLength {
            what: "battery",
            len: payload.len(),
        }),
    }
}

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for the noise control state (`08 11`).
    GetAnc,
    /// Set the noise control state (`08 12`). Built from the last notification of this link.
    SetAnc {
        /// The last notification, whose version, UI toggles and settable byte are echoed back.
        last: AncStatus,
        /// The state to set.
        target: AncState,
    },
}

/// The frame for a request.
///
/// # Errors
/// [`MessageError::UnknownTarget`] for an unknown target state, [`MessageError::NotOffered`] or
/// [`MessageError::NotSettable`] when the last notification does not list it.
pub fn request_frame(request: &Request) -> Result<Frame, MessageError> {
    match request {
        Request::GetAnc => Ok(Frame {
            group: GROUP_HEARABLE_CONTROL,
            code: CODE_GET_ANC,
            payload: Vec::new(),
        }),
        Request::SetAnc { last, target } => {
            if let AncState::Unknown(raw) = target {
                return Err(MessageError::UnknownTarget(*raw));
            }
            if !last.ui_toggles.contains(*target) {
                return Err(MessageError::NotOffered(*target));
            }
            if !last.settable.contains(*target) {
                return Err(MessageError::NotSettable(*target));
            }
            let mut payload = vec![
                last.version,
                last.ui_toggles.0,
                last.settable.0,
                target.bit(),
            ];
            payload.resize(payload.len().saturating_add(SET_RESERVED_BYTES), 0);
            Ok(Frame {
                group: GROUP_HEARABLE_CONTROL,
                code: CODE_SET_ANC,
                payload,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfps::frame::{Decoder, encode};

    /// Decodes whole wire bytes, as the session does.
    fn wire(bytes: &[u8]) -> Result<Message, MessageError> {
        let mut frames = Decoder::new().push(bytes);
        assert_eq!(frames.len(), 1, "one frame");
        decode(&frames.remove(0).unwrap())
    }

    fn pct(percent: u8, charging: bool) -> Level {
        Level::Percent { percent, charging }
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation
    // (battery update example `03 03 00 03 57 41 7f`), read 2026-11-30
    #[test]
    fn battery_three_parts() {
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x03, 0x57, 0x41, 0x7f]),
            Ok(Message::Battery(Battery::Buds {
                left: pct(87, false),
                right: pct(65, false),
                case: Level::Unknown { charging: false },
            }))
        );
    }

    // derived-upstream: gfpsSocket.js parseComponent :86-96 (bit 0x80 charging, low 7 bits the
    // level), c7d169b, computed by hand: 0xd2 = 0x80 | 82
    #[test]
    fn battery_single_charging() {
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0xd2]),
            Ok(Message::Battery(Battery::Single(pct(82, true))))
        );
    }

    // derived-upstream: gfpsSocket.js :87-88 (`0x7f` is disconnected; upstream shows 0, we do not);
    // derived-doc batterynotification `0bS1111111` is unknown, read 2026-11-30
    #[test]
    fn battery_unknown_is_not_reported() {
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0xff]),
            Ok(Message::Battery(Battery::Single(Level::Unknown {
                charging: true
            })))
        );
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0x7f]),
            Ok(Message::Battery(Battery::Single(Level::Unknown {
                charging: false
            })))
        );
    }

    // derived-doc: batterynotification, value range 0 to 100, read 2026-11-30
    #[test]
    fn battery_above_100_is_invalid() {
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0x65]),
            Ok(Message::Battery(Battery::Single(Level::Invalid {
                raw: 0x65
            })))
        );
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0x64]),
            Ok(Message::Battery(Battery::Single(pct(100, false))))
        );
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x01, 0x00]),
            Ok(Message::Battery(Battery::Single(pct(0, false))))
        );
    }

    // derived-upstream: gfpsSocket.js :106-109 (other lengths are logged and dropped), c7d169b
    #[test]
    fn battery_bad_length_is_an_error() {
        assert_eq!(
            wire(&[0x03, 0x03, 0x00, 0x02, 0x50, 0x50]),
            Err(MessageError::BadLength {
                what: "battery",
                len: 2
            })
        );
    }

    fn anc(version: u8, ui: u8, settable: u8, state: AncState) -> Message {
        Message::Anc(AncStatus {
            version,
            ui_toggles: AncModes(ui),
            settable: AncModes(settable),
            state,
        })
    }

    // derived-upstream: gfpsSocket.js :129-149, c7d169b
    #[test]
    fn anc_notify_decodes() {
        assert_eq!(
            wire(&[0x08, 0x13, 0x00, 0x04, 0x01, 0xe8, 0xe8, 0x08]),
            Ok(anc(1, 0xe8, 0xe8, AncState::NoiseCancelling))
        );
    }

    // derived-upstream: gfpsSocket.js :131-132 (fewer than 4 bytes is dropped), c7d169b
    #[test]
    fn anc_notify_short_is_an_error() {
        assert_eq!(
            wire(&[0x08, 0x13, 0x00, 0x03, 0x01, 0xe8, 0xe8]),
            Err(MessageError::BadLength {
                what: "noise control",
                len: 3
            })
        );
    }

    // derived-upstream: gfpsSocket.js :134-137 (the first four bytes are read), c7d169b; plan call 7
    #[test]
    fn anc_notify_keeps_first_four() {
        assert_eq!(
            wire(&[0x08, 0x13, 0x00, 0x05, 0x02, 0xe8, 0xa8, 0x80, 0x00]),
            Ok(anc(2, 0xe8, 0xa8, AncState::Transparency))
        );
    }

    // plan call 7 (ours): a state byte that is not exactly one flag is Unknown, never a guess
    #[test]
    fn anc_odd_state_is_unknown() {
        for (byte, want) in [(0x28, 0x28), (0x00, 0x00), (0x10, 0x10)] {
            assert_eq!(
                wire(&[0x08, 0x13, 0x00, 0x04, 0x01, 0xe8, 0xe8, byte]),
                Ok(anc(1, 0xe8, 0xe8, AncState::Unknown(want)))
            );
        }
    }

    // derived-doc: deviceinformation `0x09` firmware revision, UTF-8, read 2026-11-30
    #[test]
    fn firmware_is_utf8() {
        assert_eq!(
            wire(&[0x03, 0x09, 0x00, 0x05, 0x31, 0x2e, 0x32, 0x2e, 0x33]),
            Ok(Message::Firmware("1.2.3".to_owned()))
        );
    }

    #[test]
    fn firmware_not_utf8() {
        assert_eq!(
            wire(&[0x03, 0x09, 0x00, 0x01, 0xff]),
            Err(MessageError::NotUtf8)
        );
    }

    // derived-doc: deviceinformation `0x01` model ID, 3 bytes, read 2026-11-30
    #[test]
    fn model_id_is_three_bytes() {
        assert_eq!(
            wire(&[0x03, 0x01, 0x00, 0x03, 0xaa, 0xbb, 0xcc]),
            Ok(Message::ModelId(0x00aa_bbcc))
        );
    }

    #[test]
    fn model_id_bad_length() {
        assert_eq!(
            wire(&[0x03, 0x01, 0x00, 0x02, 0xaa, 0xbb]),
            Err(MessageError::BadLength {
                what: "model id",
                len: 2
            })
        );
    }

    // derived-doc: deviceinformation `0x02` BLE address, 6 bytes, read 2026-11-30
    #[test]
    fn ble_address_keeps_no_bytes() {
        let message = wire(&[0x03, 0x02, 0x00, 0x06, 0x02, 0x00, 0x00, 0x00, 0x00, 0x07]).unwrap();
        assert_eq!(message, Message::BleAddressUpdated);
        let text = format!("{message:?}");
        assert!(!text.contains("02, 00, 00") && !text.contains("0x07"));
    }

    // derived-doc: deviceinformation `0x0B` FHN ephemeral identifier, read 2026-11-30
    #[test]
    fn ephemeral_id_keeps_no_bytes() {
        let mut bytes = vec![0x03, 0x0b, 0x00, 0x18];
        bytes.extend_from_slice(&[0x5a; 24]);
        let message = wire(&bytes).unwrap();
        assert_eq!(message, Message::EphemeralId);
        assert!(!format!("{message:?}").contains("90"));
    }

    // plan call 6: acknowledgements are not decoded
    #[test]
    fn ack_is_unknown() {
        assert_eq!(
            wire(&[0xff, 0x01, 0x00, 0x02, 0x08, 0x12]),
            Ok(Message::Unknown {
                group: 0xff,
                code: 0x01,
                len: 2
            })
        );
    }

    fn bytes_of(request: Request) -> Result<Vec<u8>, MessageError> {
        request_frame(&request).map(|f| encode(&f).unwrap())
    }

    fn status(version: u8, ui: u8, settable: u8, state: AncState) -> AncStatus {
        AncStatus {
            version,
            ui_toggles: AncModes(ui),
            settable: AncModes(settable),
            state,
        }
    }

    // derived-upstream: gfpsSocket.js _requestAncState :155-156, c7d169b
    #[test]
    fn get_anc_request() {
        assert_eq!(bytes_of(Request::GetAnc), Ok(vec![0x08, 0x11, 0x00, 0x00]));
    }

    /// A SET as the captures show it: 20 bytes, the last 16 of them zero.
    fn set(first_four: [u8; 4]) -> Vec<u8> {
        let mut bytes = vec![0x08, 0x12, 0x00, 0x14];
        bytes.extend_from_slice(&first_four);
        bytes.extend_from_slice(&[0; 16]);
        bytes
    }

    // derived-upstream: gfpsSocket.js sendAncState :167-188, c7d169b, computed by hand; the 16 reserved
    // bytes are observed (captures.rs)
    #[test]
    fn set_anc_echoes_last() {
        let last = status(1, 0xe8, 0xe8, AncState::NoiseCancelling);
        assert_eq!(
            bytes_of(Request::SetAnc {
                last,
                target: AncState::Transparency
            }),
            Ok(set([0x01, 0xe8, 0xe8, 0x80]))
        );
    }

    // derived-upstream: gfpsSocket.js sendAncState :168-174 (version and toggles are echoed),
    // c7d169b, computed by hand; the 16 reserved bytes are observed (captures.rs)
    #[test]
    fn set_anc_echoes_version_2() {
        let last = status(2, 0xc8, 0xa8, AncState::Off);
        assert_eq!(
            bytes_of(Request::SetAnc {
                last,
                target: AncState::NoiseCancelling
            }),
            Ok(set([0x02, 0xc8, 0xa8, 0x08]))
        );
    }

    // derived-upstream: gfpsDevice.js :214-216 (only settable modes are offered), c7d169b
    #[test]
    fn set_anc_refuses_unsettable() {
        let last = status(1, 0xe8, 0x28, AncState::Off);
        assert_eq!(
            bytes_of(Request::SetAnc {
                last,
                target: AncState::Adaptive
            }),
            Err(MessageError::NotSettable(AncState::Adaptive))
        );
    }

    // rule A1 (ours): never send a state we cannot name
    #[test]
    fn set_anc_refuses_unknown() {
        let last = status(1, 0xe8, 0xe8, AncState::Off);
        assert_eq!(
            bytes_of(Request::SetAnc {
                last,
                target: AncState::Unknown(0x10)
            }),
            Err(MessageError::UnknownTarget(0x10))
        );
    }

    // derived-upstream: gfpsDevice.js :177-224 (button order), c7d169b
    #[test]
    fn anc_modes_listed_in_upstream_order() {
        assert_eq!(
            AncModes(0xe8).listed(),
            vec![
                AncState::Off,
                AncState::Transparency,
                AncState::Adaptive,
                AncState::NoiseCancelling
            ]
        );
        assert_eq!(
            AncModes(0x28).listed(),
            vec![AncState::Off, AncState::NoiseCancelling]
        );
    }

    // derived-upstream: gfpsConfig.js:26-31, c7d169b
    #[test]
    fn anc_bits_match_upstream() {
        assert_eq!(AncState::Off.bit(), 0x20);
        assert_eq!(AncState::Transparency.bit(), 0x80);
        assert_eq!(AncState::Adaptive.bit(), 0x40);
        assert_eq!(AncState::NoiseCancelling.bit(), 0x08);
        assert_eq!(AncState::Unknown(0x28).bit(), 0x28);
    }
}

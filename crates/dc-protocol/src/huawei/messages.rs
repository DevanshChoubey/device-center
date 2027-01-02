// Layouts and values are facts from the projects named in `docs/huawei-id-audit.md`, each seen in
// frames of real earbuds. The code is ours.

//! What the earbuds are asked and what they say.

use super::frame::Frame;
use super::gestures::{Ask, GestureAction, Slot};

/// Asks for the model and the firmware version.
pub const INFO: u16 = 0x0107;
/// Changes the double tap of one earbud.
pub const DOUBLE_TAP_SET: u16 = 0x011F;
/// Asks for the double taps; also the reply.
pub const DOUBLE_TAP: u16 = 0x0120;
/// Changes the triple tap of one earbud (Huawei).
pub const TRIPLE_TAP_SET: u16 = 0x0125;
/// Asks for the triple taps; also the reply (Huawei).
pub const TRIPLE_TAP: u16 = 0x0126;
/// Asks for the batteries; also the reply.
pub const BATTERY: u16 = 0x0108;
/// The batteries, sent by the earbuds on their own.
pub const BATTERY_REPORT: u16 = 0x0127;
/// An earbud was put in or taken out (`FreeBuds` 4i).
pub const EAR_EVENT: u16 = 0x2B03;
/// Changes the noise control mode.
pub const NOISE_SET: u16 = 0x2B04;
/// Asks for noise control as the oldest models do: one byte, the mode; also the reply.
pub const NOISE_OLD: u16 = 0x2B05;
/// Changes wearing detection.
pub const WEAR_SET: u16 = 0x2B10;
/// Asks for wearing detection; also the reply.
pub const WEAR: u16 = 0x2B11;
/// Changes what press and hold does.
pub const HOLD_SET: u16 = 0x2B16;
/// Asks what press and hold does; also the reply.
pub const HOLD: u16 = 0x2B17;
/// Changes the noise control modes press and hold steps through.
pub const HOLD_MODES_SET: u16 = 0x2B18;
/// Asks for the noise control modes press and hold steps through; also the reply.
pub const HOLD_MODES: u16 = 0x2B19;
/// Changes the swipe (Huawei).
pub const SWIPE_SET: u16 = 0x2B1E;
/// Asks for the swipe; also the reply (Huawei).
pub const SWIPE: u16 = 0x2B1F;
/// Changes one pinch (Huawei).
pub const PINCH_SET: u16 = 0x2B92;
/// Asks for one pinch; also the reply (Huawei).
pub const PINCH: u16 = 0x2B93;
/// Which earbuds are worn, sent by the earbuds on their own.
pub const EARS: u16 = 0x2B25;
/// Asks for noise control; also the reply and what the earbuds send when it changes.
pub const NOISE: u16 = 0x2B2A;
/// Changes the equalizer preset.
pub const EQ_SET: u16 = 0x2B49;
/// Asks for the equalizer; also the reply.
pub const EQ: u16 = 0x2B4A;
/// Asks how long AI awareness lasts; also the reply (Honor).
pub const AWARENESS_TIME: u16 = 0x2B63;
/// Changes how long AI awareness lasts (Honor).
pub const AWARENESS_TIME_SET: u16 = 0x2B64;
/// How long AI awareness lasts, sent by the earbuds when it changes (Honor).
pub const AWARENESS_TIME_REPORT: u16 = 0x2B67;
/// Asks for AI awareness; also the reply (Honor).
pub const AI_AWARENESS: u16 = 0x2B68;
/// Changes AI awareness (Honor).
pub const AI_AWARENESS_SET: u16 = 0x2B69;
/// AI awareness, sent by the earbuds when it changes (Honor).
pub const AI_AWARENESS_REPORT: u16 = 0x2B6A;
/// Asks for low latency and changes it, by the tag of the field.
pub const LATENCY: u16 = 0x2B6C;
/// Ask whether the touch controls are on.
pub const TOUCH: u16 = 0x012D;
/// Turn the touch controls on or lock them.
pub const TOUCH_SET: u16 = 0x012C;

/// The tag of the answer to a change. It carries the same number for a change that was made and for
/// one that was not (`docs/huawei-id-audit.md`), so it proves nothing.
const RESULT: u8 = 0x7F;

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// No noise control.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Awareness: sound from outside is let in.
    Awareness,
}

impl NoiseMode {
    /// The mode of a byte; `None` for a byte no source names.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Off),
            1 => Some(Self::NoiseCancelling),
            2 => Some(Self::Awareness),
            _ => None,
        }
    }

    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::NoiseCancelling => 1,
            Self::Awareness => 2,
        }
    }
}

/// How strong noise cancelling is, in the words of the maker's app. Which byte a level has depends
/// on the model (`models::Numbering`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CancellingLevel {
    /// The earbuds choose (Huawei's word).
    Dynamic,
    /// The earbuds choose (Honor's word).
    Intelligent,
    /// Light, for quiet places.
    Cozy,
    /// Balanced (Huawei's word).
    General,
    /// Balanced (Honor's word).
    Moderate,
    /// Deep, for loud places.
    Ultra,
    /// A byte no source names for the model.
    Unknown(u8),
}

/// Which earbud a double tap is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// What a double tap does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TapAction {
    /// Play or pause.
    PlayPause,
    /// The next track.
    Next,
    /// The previous track.
    Previous,
    /// The voice assistant.
    Assistant,
    /// Nothing.
    Nothing,
    /// A byte no source names for the model.
    Unknown(u8),
}

impl TapAction {
    /// The action of a byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Assistant,
            1 => Self::PlayPause,
            2 => Self::Next,
            7 => Self::Previous,
            0xFF => Self::Nothing,
            other => Self::Unknown(other),
        }
    }

    /// The byte of an action that can be set.
    #[must_use]
    pub const fn byte(self) -> Option<u8> {
        match self {
            Self::Assistant => Some(0),
            Self::PlayPause => Some(1),
            Self::Next => Some(2),
            Self::Previous => Some(7),
            Self::Nothing => Some(0xFF),
            Self::Unknown(_) => None,
        }
    }
}

/// What press and hold does, on both earbuds alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HoldAction {
    /// Steps through the noise control modes.
    NoiseControl,
    /// Nothing.
    Nothing,
    /// A byte no source names for the model.
    Unknown(u8),
}

impl HoldAction {
    /// The action of a byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x0A => Self::NoiseControl,
            0xFF => Self::Nothing,
            other => Self::Unknown(other),
        }
    }

    /// The byte of an action that can be set.
    #[must_use]
    pub const fn byte(self) -> Option<u8> {
        match self {
            Self::NoiseControl => Some(0x0A),
            Self::Nothing => Some(0xFF),
            Self::Unknown(_) => None,
        }
    }
}

/// The noise control modes press and hold steps through, on both earbuds alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HoldModes {
    /// Noise cancelling and off.
    CancellingOff,
    /// Noise cancelling, off and awareness.
    All,
    /// Noise cancelling and awareness.
    CancellingAwareness,
    /// Off and awareness.
    OffAwareness,
    /// A byte no source names for the model.
    Unknown(u8),
}

impl HoldModes {
    /// The modes of a byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::CancellingOff,
            2 => Self::All,
            3 => Self::CancellingAwareness,
            4 => Self::OffAwareness,
            other => Self::Unknown(other),
        }
    }

    /// The byte of modes that can be set.
    #[must_use]
    pub const fn byte(self) -> Option<u8> {
        match self {
            Self::CancellingOff => Some(1),
            Self::All => Some(2),
            Self::CancellingAwareness => Some(3),
            Self::OffAwareness => Some(4),
            Self::Unknown(_) => None,
        }
    }
}

/// How long AI awareness lasts after you stop speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AwarenessTime {
    /// 5 seconds.
    Seconds5,
    /// 10 seconds.
    Seconds10,
    /// 30 seconds.
    Seconds30,
    /// A byte Honor's app does not offer.
    Unknown(u8),
}

impl AwarenessTime {
    /// The time of a byte, which is the number of seconds.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            5 => Self::Seconds5,
            10 => Self::Seconds10,
            30 => Self::Seconds30,
            other => Self::Unknown(other),
        }
    }

    /// The byte of a time that can be set.
    #[must_use]
    pub const fn byte(self) -> Option<u8> {
        match self {
            Self::Seconds5 => Some(5),
            Self::Seconds10 => Some(10),
            Self::Seconds30 => Some(30),
            Self::Unknown(_) => None,
        }
    }
}

/// An equalizer preset. Its number depends on the model (`models::HuaweiModel::presets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// The default sound.
    Default,
    /// More bass.
    Bass,
    /// More treble.
    Treble,
    /// Voices.
    Voice,
    /// Sport.
    Sport,
    /// Films.
    Movie,
    /// Games.
    Game,
    /// Podcasts.
    Podcast,
    /// The earbuds choose.
    Adaptive,
    /// A number no source names for the model, such as a preset the user made.
    Unknown(u8),
}

/// A request this app can send. The guard decides which model takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for the model and the firmware version.
    Info,
    /// Ask for the batteries.
    Battery,
    /// Ask for the noise control mode and level.
    Noise,
    /// Ask the newer way, on a model that may answer either way.
    NoiseNewer,
    /// Change the mode in the newer form, with the level left to the earbuds, on such a model.
    SetNoiseResume(NoiseMode),
    /// Ask for wearing detection.
    WearDetection,
    /// Ask for low latency.
    LowLatency,
    /// Ask for the equalizer.
    Equalizer,
    /// Ask for AI awareness.
    AiAwareness,
    /// Ask how long AI awareness lasts.
    AwarenessTime,
    /// Ask for the double taps.
    DoubleTap,
    /// Ask what press and hold does.
    Hold,
    /// Ask for the modes press and hold steps through.
    HoldModes,
    /// Change the noise control mode. `level` is the one the earbuds last reported, for the models
    /// that must be told one.
    SetNoise {
        /// The mode.
        mode: NoiseMode,
        /// The level byte last reported.
        level: Option<u8>,
    },
    /// Change the noise cancelling level.
    SetLevel(CancellingLevel),
    /// Change wearing detection.
    SetWearDetection(bool),
    /// Change low latency.
    SetLowLatency(bool),
    /// Ask whether the touch controls are on.
    TouchControls,
    /// Turn the touch controls on, or lock them.
    SetTouchControls(bool),
    /// Change the equalizer preset.
    SetEqualizer(EqPreset),
    /// Change AI awareness.
    SetAiAwareness(bool),
    /// Change how long AI awareness lasts.
    SetAwarenessTime(AwarenessTime),
    /// Change the double tap of one earbud.
    SetDoubleTap(Side, TapAction),
    /// Change what press and hold does.
    SetHold(HoldAction),
    /// Change the modes press and hold steps through.
    SetHoldModes(HoldModes),
    /// Ask for gestures of Huawei earbuds.
    Gesture(Ask),
    /// Change one gesture of Huawei earbuds.
    SetGesture(Slot, GestureAction),
}

/// The batteries as reported. A byte is a percentage, and 0 for a part that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Batteries {
    /// The one value of devices with one battery; the lowest earbud on the others.
    pub single: Option<u8>,
    /// Left, right and case.
    pub parts: Option<[u8; 3]>,
    /// Charging: left, right and case, 1 for yes and 0 for no.
    pub charging: Option<[u8; 3]>,
}

/// What a frame from the earbuds says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The model and the firmware. The reply also carries serial numbers and an address, which are
    /// not kept.
    Info {
        /// The firmware version, if it is plain text.
        firmware: Option<String>,
        /// The model number, such as `BTFT0013-000141`.
        model: Option<String>,
        /// The model code, such as `IRO-T10`.
        code: Option<String>,
    },
    /// The batteries.
    Batteries(Batteries),
    /// The noise control mode of the oldest form, which has no level.
    NoiseOld {
        /// The mode byte.
        mode: u8,
    },
    /// The mode was changed on the earbuds: what it is now is not said.
    NoiseChanged,
    /// The noise control mode and level, as bytes.
    Noise {
        /// The mode.
        mode: u8,
        /// The level within the mode.
        level: u8,
    },
    /// Which earbuds are worn; `None` for one the frame does not name.
    InEar {
        /// The left earbud.
        left: Option<bool>,
        /// The right earbud.
        right: Option<bool>,
    },
    /// Wearing detection, as a byte.
    WearDetection(u8),
    /// Low latency, as a byte.
    LowLatency(u8),
    /// Whether the touch controls are on: 0 locked, 1 on.
    TouchControls(u8),
    /// The equalizer.
    Equalizer {
        /// The number of the preset in use.
        current: u8,
        /// The numbers of the presets the earbuds offer.
        offered: Vec<u8>,
    },
    /// AI awareness, as a byte.
    AiAwareness(u8),
    /// How long AI awareness lasts, in seconds.
    AwarenessTime(u8),
    /// The double taps, as bytes.
    DoubleTap {
        /// Of the left earbud.
        left: u8,
        /// Of the right earbud.
        right: u8,
        /// The bytes the earbuds offer.
        offered: Vec<u8>,
    },
    /// What press and hold does, as bytes.
    Hold {
        /// On the left earbud.
        left: u8,
        /// On the right earbud.
        right: u8,
    },
    /// The modes press and hold steps through, as bytes.
    HoldModes {
        /// On the left earbud.
        left: u8,
        /// On the right earbud.
        right: u8,
    },
    /// An answer to a change of this command. It does not say whether the change was made.
    Answer(u16),
    /// Anything else, by its command.
    Other(u16),
}

/// Reads a frame. What does not have the layout seen on real earbuds is [`Message::Other`].
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    let command = frame.command;
    known(frame).unwrap_or(Message::Other(command))
}

fn known(frame: &Frame) -> Option<Message> {
    match frame.command {
        INFO => Some(Message::Info {
            firmware: text(frame.field(7)),
            model: text(frame.field(10)),
            // Huawei's tag, then Honor's.
            code: text(frame.field(15)).or_else(|| text(frame.field(17))),
        }),
        BATTERY | BATTERY_REPORT => batteries(frame),
        NOISE_OLD => one(frame.field(1)).map(|mode| Message::NoiseOld { mode }),
        NOISE => {
            let [level, mode] = *exactly(frame.field(1))?;
            Some(Message::Noise { mode, level })
        }
        EARS => ears(frame.field(1), frame.field(2)),
        // Tag 1: the noise control mode was changed on the earbuds (`PairFree` `docs/huawei/PROTOCOL.md` L149).
        EAR_EVENT if frame.field(1).is_some() => Some(Message::NoiseChanged),
        EAR_EVENT => ears(frame.field(8), frame.field(9)),
        WEAR => one(frame.field(1)).map(Message::WearDetection),
        LATENCY if frame.field(RESULT).is_some() => Some(Message::Answer(LATENCY)),
        LATENCY => one(frame.field(2)).map(Message::LowLatency),
        TOUCH => one(frame.field(1)).map(Message::TouchControls),
        EQ => Some(Message::Equalizer {
            current: one(frame.field(2))?,
            offered: frame.field(3).unwrap_or_default().to_vec(),
        }),
        AI_AWARENESS | AI_AWARENESS_REPORT => one(frame.field(1)).map(Message::AiAwareness),
        AWARENESS_TIME | AWARENESS_TIME_REPORT => one(frame.field(1)).map(Message::AwarenessTime),
        DOUBLE_TAP => Some(Message::DoubleTap {
            left: one(frame.field(1))?,
            right: one(frame.field(2))?,
            offered: frame.field(3).unwrap_or_default().to_vec(),
        }),
        HOLD => Some(Message::Hold {
            left: one(frame.field(1))?,
            right: one(frame.field(2))?,
        }),
        HOLD_MODES => Some(Message::HoldModes {
            left: one(frame.field(1))?,
            right: one(frame.field(2))?,
        }),
        NOISE_SET | WEAR_SET | EQ_SET | AI_AWARENESS_SET | AWARENESS_TIME_SET | DOUBLE_TAP_SET
        | HOLD_SET | HOLD_MODES_SET | TRIPLE_TAP_SET | SWIPE_SET | PINCH_SET | TOUCH_SET => {
            Some(Message::Answer(frame.command))
        }
        _ => None,
    }
}

fn exactly<const N: usize>(field: Option<&[u8]>) -> Option<&[u8; N]> {
    field?.try_into().ok()
}

fn one(field: Option<&[u8]>) -> Option<u8> {
    exactly::<1>(field).map(|[byte]| *byte)
}

/// Some earbuds answer with empty fields, which say nothing.
fn batteries(frame: &Frame) -> Option<Message> {
    let batteries = Batteries {
        single: one(frame.field(1)),
        parts: exactly(frame.field(2)).copied(),
        charging: exactly(frame.field(3)).copied(),
    };
    (batteries.single.is_some() || batteries.parts.is_some())
        .then_some(Message::Batteries(batteries))
}

fn ears(left: Option<&[u8]>, right: Option<&[u8]>) -> Option<Message> {
    let worn = |field| match one(field) {
        Some(0) => Some(false),
        Some(1) => Some(true),
        Some(_) | None => None,
    };
    let (left, right) = (worn(left), worn(right));
    (left.is_some() || right.is_some()).then_some(Message::InEar { left, right })
}

/// Plain text of a sensible length.
fn text(field: Option<&[u8]>) -> Option<String> {
    let bytes = field?;
    let plain = (1..=64).contains(&bytes.len()) && bytes.iter().all(|b| (0x20..0x7F).contains(b));
    plain.then(|| String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::super::frame::Decoder;
    use super::super::frame::tests::hex;
    use super::*;

    fn read(s: &str) -> Message {
        let frames = Decoder::new().push(&hex(s));
        assert_eq!(frames.len(), 1, "{s}");
        decode(&frames[0])
    }

    // provenance: observed by others: librebuds c7b0833 test-vectors/round2/device-info.jsonl line 1
    // (FreeBuds 5; its serial numbers were already made up there)
    #[test]
    fn the_info_reply_gives_the_firmware_and_the_model_and_no_serial() {
        let reply = "5A 00 76 00 01 07 02 02 01 41 03 09 48 4C 31 52 48 45 49 4E 4D 07 20 48 61 72 6D 6F \
             6E 79 4F 53 20 35 2E 30 2E 30 2E 32 30 38 28 46 30 30 31 48 30 30 33 43 39 30 29 09 10 \
             54 45 53 54 53 45 52 49 41 4C 30 30 30 30 30 31 0A 0F 42 54 46 54 30 30 31 33 2D 30 30 \
             30 31 34 31 0F 08 42 54 46 54 30 30 31 33 18 10 54 45 53 54 42 55 44 53 45 52 49 41 4C \
             30 30 31 19 01 00 A9 83";
        assert_eq!(
            read(reply),
            Message::Info {
                firmware: Some("HarmonyOS 5.0.0.208(F001H003C90)".to_owned()),
                model: Some("BTFT0013-000141".to_owned()),
                code: Some("BTFT0013".to_owned()),
            }
        );
    }

    // provenance: observed by others: librebuds c7b0833 test-vectors/round2/battery.jsonl (FreeBuds
    // 6), hrbtnog/freebuds-client c687739 (FreeBuds Pro 5, charging), MrFrederic/MFBuds e5aaee3
    // docs/probe-results/2026-11-02-1.1.64.2.md (X5 Pro)
    #[test]
    fn batteries() {
        for (frame, single, parts, charging) in [
            (
                "5A 00 1B 00 01 08 01 01 64 02 03 64 64 64 03 03 00 00 00 04 02 0A 14 05 02 00 00 06 \
                 01 0A 09 CE",
                100,
                Some([100, 100, 100]),
                Some([0, 0, 0]),
            ),
            (
                "5A 00 1B 00 01 08 01 01 53 02 03 53 53 45 03 03 01 01 01 04 02 0A 14 05 02 01 01 06 \
                 01 0A 9F 73",
                83,
                Some([83, 83, 69]),
                Some([1, 1, 1]),
            ),
            (
                "5A 00 10 00 01 27 01 01 31 02 03 5C 5F 31 03 03 64 64 00 27 20",
                49,
                Some([92, 95, 49]),
                Some([100, 100, 0]),
            ),
        ] {
            assert_eq!(
                read(frame),
                Message::Batteries(Batteries {
                    single: Some(single),
                    parts,
                    charging
                })
            );
        }
    }

    // provenance: derived-doc: TheLastGimbus/FreeBuddy 9f6d206 PROTOCOL.md, "Battery": a FreeBuds 4i
    // sometimes answers with three fields of no length, to be ignored. The frame is built here.
    #[test]
    fn an_empty_battery_reply_says_nothing() {
        let frame = Frame {
            command: BATTERY,
            fields: vec![1, 0, 2, 0, 3, 0],
        };
        assert_eq!(decode(&frame), Message::Other(BATTERY));
    }

    // provenance: observed by others: librebuds c7b0833 test-vectors/round2 (anc-read, wear-state,
    // wear-detection, equalizer), OpenFreebuds d2b4905 test_low_latency.py:9-13, HuaweiPods bb3ffac
    // HuaweiAncPacketsTest.kt and HuaweiWearDetectionControllerTest.kt
    #[test]
    fn settings_and_answers() {
        for (frame, expected) in [
            (
                "5A 00 07 00 2B 2A 01 02 03 00 40 62",
                Message::Noise { mode: 0, level: 3 },
            ),
            (
                "5A 00 0A 00 2B 2A 01 02 04 02 02 01 00 8C 88",
                Message::Noise { mode: 2, level: 4 },
            ),
            (
                "5A 00 09 00 2B 25 01 01 00 02 01 00 DA 6A",
                Message::InEar {
                    left: Some(false),
                    right: Some(false),
                },
            ),
            (
                "5A 00 06 00 2B 11 01 01 01 DF E2",
                Message::WearDetection(1),
            ),
            (
                "5A 00 06 00 2B 11 01 01 00 CF C3",
                Message::WearDetection(0),
            ),
            ("5A 00 06 00 2B 6C 02 01 01 FD 41", Message::LowLatency(1)),
            (
                "5A 00 09 00 2B 6C 7F 04 00 01 86 A0 A4 97",
                Message::Answer(LATENCY),
            ),
            // whether low latency is there at all, not whether it is on
            ("5A 00 06 00 2B 6C 03 01 00 DA 50", Message::Other(LATENCY)),
            (
                "5A 00 14 00 2B 4A 01 01 01 02 01 01 03 04 01 02 03 09 04 01 01 08 00 74 2D",
                Message::Equalizer {
                    current: 1,
                    offered: vec![1, 2, 3, 9],
                },
            ),
            (
                "5A 00 06 00 2B 04 02 01 00 31 71",
                Message::Answer(NOISE_SET),
            ),
            (
                "5A 00 09 00 2B 10 7F 04 00 01 86 A0 72 9D",
                Message::Answer(WEAR_SET),
            ),
            (
                "5A 00 09 00 2B 49 7F 04 00 01 86 A0 B3 C6",
                Message::Answer(EQ_SET),
            ),
        ] {
            assert_eq!(read(frame), expected, "{frame}");
        }
    }

    // provenance: derived-doc: TheLastGimbus/FreeBuddy 9f6d206 PROTOCOL.md, "In-ear detection": tag 8
    // is the left earbud and 9 the right, 1 for in the ear. The frames are built here.
    #[test]
    fn a_freebuds_4i_names_one_earbud_at_a_time() {
        let event = |tag, value| {
            decode(&Frame {
                command: EAR_EVENT,
                fields: vec![tag, 1, value],
            })
        };
        assert_eq!(
            event(9, 1),
            Message::InEar {
                left: None,
                right: Some(true)
            }
        );
        assert_eq!(
            event(8, 0),
            Message::InEar {
                left: Some(false),
                right: None
            }
        );
        // Tag 1 is no earbud: the noise control mode was changed on the earbuds (PairFree 67877f4 PROTOCOL.md L149).
        assert_eq!(event(1, 2), Message::NoiseChanged);
        assert_eq!(event(2, 1), Message::Other(EAR_EVENT));
    }

    // provenance: observed by others: OpenFreebuds d362277 test_honor_3_pro.py (HONOR Earbuds 3 Pro,
    // firmware 6.0.0.178, Honor's own app). The times are derived-doc: PairFree 67877f4
    // docs/honor/PROTOCOL.md L41; those two frames are built here.
    #[test]
    fn what_the_earbuds_3_pro_say() {
        for (frame, expected) in [
            ("5A 00 06 00 2B 68 01 01 00 7E C1", Message::AiAwareness(0)),
            ("5A 00 06 00 2B 6A 01 01 01 83 88", Message::AiAwareness(1)),
            (
                "5A 00 09 00 2B 69 7F 04 00 01 86 A0 DD 30",
                Message::Answer(AI_AWARENESS_SET),
            ),
            (
                "5A 00 10 00 01 20 01 01 01 02 01 01 03 05 01 02 07 00 FF 4B C5",
                Message::DoubleTap {
                    left: 1,
                    right: 1,
                    offered: vec![1, 2, 7, 0, 0xFF],
                },
            ),
            (
                "5A 00 06 00 01 1F 03 01 02 6D A1",
                Message::Answer(DOUBLE_TAP_SET),
            ),
            (
                "5A 00 16 00 2B 17 01 01 0A 02 01 0A 03 0B 00 01 02 03 04 05 06 07 08 09 0A A4 90",
                Message::Hold {
                    left: 0x0A,
                    right: 0x0A,
                },
            ),
            (
                "5A 00 06 00 2B 16 03 01 00 F0 8E",
                Message::Answer(HOLD_SET),
            ),
            (
                "5A 00 15 00 2B 19 01 01 02 02 01 02 03 0A 01 02 03 04 05 06 07 08 09 0A 7D 45",
                Message::HoldModes { left: 2, right: 2 },
            ),
            (
                "5A 00 06 00 2B 18 03 01 00 52 D4",
                Message::Answer(HOLD_MODES_SET),
            ),
        ] {
            assert_eq!(read(frame), expected, "{frame}");
        }
        for command in [AWARENESS_TIME, AWARENESS_TIME_REPORT] {
            let fields = vec![1, 1, 30];
            assert_eq!(
                decode(&Frame { command, fields }),
                Message::AwarenessTime(30)
            );
        }
        // One side alone is not both.
        let fields = vec![1, 1, 0x0A];
        let command = HOLD;
        assert_eq!(decode(&Frame { command, fields }), Message::Other(HOLD));
    }
}

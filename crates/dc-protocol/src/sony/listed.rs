// Facts from the published reading of Sony's app that `SOURCE` names; no code taken.

//! Settings that a protocol v2 device lists itself, and that need no table of models.
//!
//! Sony's app keeps no table either: it shows what the headphones list, each function with a command of its own. So each
//! setting here belongs to a function id of the device's list; one that is not listed is neither asked nor sent.
//!
//! Four of the functions are "general settings": the device names what they are, in capital letters. Only the names in
//! [`general_name`] are used. `MULTIPOINT_SETTING` is left out on purpose: it changes which devices are connected.

use super::frame::MessageType;
use super::v1::{Message, MessageError};
use crate::wire::{Basis, Source};

/// A setting the device lists.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Listed {
    /// The codec the music comes in now. Read only; its value is Sony's number for it.
    Codec,
    /// The touch panel or the touch sensors as a whole.
    TouchPanel,
    /// The own voice in calls.
    VoiceInCalls,
    /// How light a tap counts: 0 low, 1 high.
    TapSensitivity,
    /// Answering and refusing calls by nodding and shaking the head.
    HeadGestures,
    /// The volume follows the noise around.
    AdaptiveVolume,
    /// The vibration.
    Vibration,
    /// Charging stops before the battery is full.
    BatteryCare,
    /// The power saving mode.
    PowerSaving,
    /// The music as if it came from the background.
    BackgroundMusic,
    /// The room of the background music: 0 small, 1 medium, 2 large.
    RoomSize,
    /// The sound of a cinema.
    Cinema,
    /// Voices stand out.
    VoiceBoost,
    /// Less sound is heard by others.
    LessLeakage,
}

/// The published reading of Sony's app that has every command here.
const SOURCE: &str = "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp";
/// The app it reads, by the file it was made from.
const APP: &str =
    "Sony | Sound Connect for iOS (binary d615ff29..., tooling/ida/generated/inventory.json)";

const OP_GET_COMMON_STATUS: u8 = 0x12;
const OP_RET_COMMON_STATUS: u8 = 0x13;
const OP_NTFY_COMMON_STATUS: u8 = 0x15;
const SUB_CODEC: u8 = 0x02;

const OP_GET_POWER: u8 = 0x26;
const OP_RET_POWER: u8 = 0x27;
const OP_SET_POWER: u8 = 0x28;
const OP_NTFY_POWER: u8 = 0x29;
const SUB_POWER_SAVING: u8 = 0x06;
const SUB_BATTERY_CARE: u8 = 0x0C;

const OP_GET_GENERAL_CAPABILITY: u8 = 0xD0;
const OP_RET_GENERAL_CAPABILITY: u8 = 0xD1;
const OP_GET_GENERAL: u8 = 0xD6;
const OP_RET_GENERAL: u8 = 0xD7;
const OP_SET_GENERAL: u8 = 0xD8;
const OP_NTFY_GENERAL: u8 = 0xD9;
/// `DisplayLanguage::ENGLISH`; the names come in capital letters whatever the language.
const ENGLISH: u8 = 0x01;
const GENERAL_SWITCH: u8 = 0x00;
const GENERAL_LIST: u8 = 0x01;

const OP_GET_AUDIO_STATUS: u8 = 0xE2;
const OP_RET_AUDIO_STATUS: u8 = 0xE3;
const OP_NTFY_AUDIO_STATUS: u8 = 0xE5;
const OP_GET_AUDIO: u8 = 0xE6;
const OP_RET_AUDIO: u8 = 0xE7;
const OP_SET_AUDIO: u8 = 0xE8;
const OP_NTFY_AUDIO: u8 = 0xE9;
const SUB_BACKGROUND: u8 = 0x03;
const SUB_CINEMA: u8 = 0x04;
const SUB_VOICE_BOOST: u8 = 0x06;
const SUB_LEAKAGE: u8 = 0x07;
/// Background music on a device that also says why it is not available.
const SUB_BACKGROUND_REASONS: u8 = 0x09;

const OP_GET_SYSTEM: u8 = 0xF6;
const OP_RET_SYSTEM: u8 = 0xF7;
const OP_SET_SYSTEM: u8 = 0xF8;
const OP_NTFY_SYSTEM: u8 = 0xF9;
const SUB_VIBRATION: u8 = 0x00;
const SUB_AUTO_VOLUME: u8 = 0x0A;
const SUB_HEAD_GESTURES: u8 = 0x0F;

/// The function ids of the T1 list with a setting of their own.
const FUNCTIONS: [(u8, Listed); 9] = [
    (0x12, Listed::Codec),
    (0x26, Listed::PowerSaving),
    (0x2C, Listed::BatteryCare),
    (0xE5, Listed::Cinema),
    (0xE8, Listed::VoiceBoost),
    (0xE9, Listed::LessLeakage),
    (0xF0, Listed::Vibration),
    (0xFA, Listed::AdaptiveVolume),
    (0xFF, Listed::HeadGestures),
];
const FN_BACKGROUND: u8 = 0xE4;
const FN_BACKGROUND_REASONS: u8 = 0xEB;
/// The ways of listening are offered only by a device that lists this one as well, as in the app.
const FN_LISTENING_OPTION: u8 = 0xE6;
/// The four general settings; each function id is also the byte that names it in a message.
pub const GENERAL_SLOTS: [u8; 4] = [0xD1, 0xD2, 0xD3, 0xD4];

const SWITCH: &[u8] = &[0, 1];

impl Listed {
    /// Every setting, in the order front ends show them.
    pub const ALL: [Self; 14] = [
        Self::Codec,
        Self::BackgroundMusic,
        Self::RoomSize,
        Self::Cinema,
        Self::VoiceBoost,
        Self::LessLeakage,
        Self::AdaptiveVolume,
        Self::TouchPanel,
        Self::TapSensitivity,
        Self::HeadGestures,
        Self::Vibration,
        Self::VoiceInCalls,
        Self::BatteryCare,
        Self::PowerSaving,
    ];

    /// The values that can be set: 0 off and 1 on for a switch, none for what is only read.
    #[must_use]
    pub fn values(self) -> &'static [u8] {
        match self {
            Self::Codec => &[],
            Self::RoomSize => &[0, 1, 2],
            Self::TouchPanel
            | Self::VoiceInCalls
            | Self::TapSensitivity
            | Self::HeadGestures
            | Self::AdaptiveVolume
            | Self::Vibration
            | Self::BatteryCare
            | Self::PowerSaving
            | Self::BackgroundMusic
            | Self::Cinema
            | Self::VoiceBoost
            | Self::LessLeakage => SWITCH,
        }
    }

    /// Whether it is a way of listening. The device has at most one of them on, and may refuse one: a WH-1000XM6
    /// restarts when background music is turned on while it says that it is not available (mos9527 issue 76).
    #[must_use]
    pub fn is_way_of_listening(self) -> bool {
        match self {
            Self::BackgroundMusic | Self::Cinema | Self::VoiceBoost | Self::LessLeakage => true,
            Self::Codec
            | Self::TouchPanel
            | Self::VoiceInCalls
            | Self::TapSensitivity
            | Self::HeadGestures
            | Self::AdaptiveVolume
            | Self::Vibration
            | Self::BatteryCare
            | Self::PowerSaving
            | Self::RoomSize => false,
        }
    }

    /// The setting whose answer has this one's value: the room comes with the background music.
    #[must_use]
    pub fn read_with(self) -> Self {
        match self {
            Self::RoomSize => Self::BackgroundMusic,
            Self::Codec
            | Self::TouchPanel
            | Self::VoiceInCalls
            | Self::TapSensitivity
            | Self::HeadGestures
            | Self::AdaptiveVolume
            | Self::Vibration
            | Self::BatteryCare
            | Self::PowerSaving
            | Self::BackgroundMusic
            | Self::Cinema
            | Self::VoiceBoost
            | Self::LessLeakage => self,
        }
    }

    /// The command that sets it (or reads it, for what is only read) and what that rests on.
    #[must_use]
    pub fn rests_on(self) -> (u16, Basis) {
        let (id, place) = match self {
            Self::Codec => (0x1202, "function 12, CommonInquiredType AUDIO_CODEC"),
            Self::TouchPanel => (0xD8D1, "functions D1 to D4, GsSetParamBoolean"),
            Self::VoiceInCalls => (0xD8D1, "functions D1 to D4, GsSetParamBoolean"),
            Self::TapSensitivity => (0xD8D1, "functions D1 to D4, GsSetParamList"),
            Self::HeadGestures => (0xF80F, "function FF, SystemSetParamCommon"),
            Self::AdaptiveVolume => (0xF80A, "function FA, SystemSetParamCommon"),
            Self::Vibration => (0xF800, "function F0, SystemSetParamCommon"),
            Self::BatteryCare => (0x280C, "function 2C, PowerSetParamSettingOnOff"),
            Self::PowerSaving => (0x2806, "function 26, PowerSetParamSettingOnOff"),
            Self::BackgroundMusic | Self::RoomSize => {
                (0xE803, "functions E4 and EB, AudioSetParamBGMMode")
            }
            Self::Cinema => (0xE804, "function E5, AudioSetParamUpmixCinema"),
            Self::VoiceBoost => (0xE806, "function E8, AudioSetParamVoiceContents"),
            Self::LessLeakage => (0xE807, "function E9, AudioSetParamSoundLeakageReduction"),
        };
        let read_in = Source::Command {
            name: "the app's message class",
            id,
            url: SOURCE,
            date: "2026-12-28",
        };
        (
            id,
            Basis::Official {
                app: APP,
                place,
                read_in,
            },
        )
    }

    /// Whether somebody is on record who used it on a real `model`: mos9527's pages of devices, each written with one.
    #[must_use]
    pub fn seen_on(self, model: &str) -> bool {
        match self {
            Self::Codec => true,
            Self::TouchPanel => ["WH-1000XM5", "WH-1000XM6"].contains(&model),
            Self::VoiceInCalls => ["WF-1000XM5", "WF-1000XM6", "WH-1000XM6"].contains(&model),
            Self::BackgroundMusic | Self::RoomSize => {
                ["LinkBuds Clip", "WH-1000XM6"].contains(&model)
            }
            Self::Cinema => model == "WH-1000XM6",
            Self::VoiceBoost | Self::LessLeakage => model == "LinkBuds Clip",
            Self::TapSensitivity
            | Self::HeadGestures
            | Self::AdaptiveVolume
            | Self::Vibration
            | Self::BatteryCare
            | Self::PowerSaving => false,
        }
    }
}

/// The settings behind the names a device gives its general settings.
fn general_name(name: &[u8]) -> Option<Listed> {
    match name {
        b"TOUCH_PANEL_SETTING" => Some(Listed::TouchPanel),
        b"SIDETONE_SETTING" => Some(Listed::VoiceInCalls),
        b"TAP_SENSITIVITY_SETTING" => Some(Listed::TapSensitivity),
        _ => None,
    }
}

/// What a general setting of the device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum General {
    /// The device does not list it.
    NotListed,
    /// It lists it and has not named it yet.
    Waiting,
    /// One of ours.
    Known(Listed),
    /// Something this app does not use.
    Other,
}

/// What the device's list and its answers say about the settings of this module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSettings {
    functions: Vec<Listed>,
    /// The byte that names the background music on this device.
    background_sub: u8,
    general: [General; 4],
    /// Background music as last reported on this link: the on byte and the room, which one message sets together.
    background: Option<(u8, u8)>,
}

impl Default for ListedSettings {
    fn default() -> Self {
        Self::from_support(&[])
    }
}

/// The error for a request about a setting the device did not list.
pub const NOT_LISTED: &str = "the device does not list this setting";
/// The error for a change of what is only read.
const ONLY_READ: &str = "this is only shown";

impl ListedSettings {
    /// Reads the T1 list.
    #[must_use]
    pub fn from_support(t1: &[u8]) -> Self {
        let ways = t1.contains(&FN_LISTENING_OPTION);
        let mut functions: Vec<_> = FUNCTIONS
            .iter()
            .filter(|(id, s)| t1.contains(id) && (ways || !s.is_way_of_listening()))
            .map(|(_, setting)| *setting)
            .collect();
        let reasons = t1.contains(&FN_BACKGROUND_REASONS);
        if ways && (reasons || t1.contains(&FN_BACKGROUND)) {
            functions.extend([Listed::BackgroundMusic, Listed::RoomSize]);
        }
        Self {
            functions,
            background_sub: if reasons {
                SUB_BACKGROUND_REASONS
            } else {
                SUB_BACKGROUND
            },
            general: GENERAL_SLOTS.map(|slot| {
                if t1.contains(&slot) {
                    General::Waiting
                } else {
                    General::NotListed
                }
            }),
            background: None,
        }
    }

    /// Whether the device has the setting, as far as it has said.
    #[must_use]
    pub fn has(&self, setting: Listed) -> bool {
        self.functions.contains(&setting) || self.general.contains(&General::Known(setting))
    }

    /// Every setting the device has, as far as it has said.
    #[must_use]
    pub fn all(&self) -> Vec<Listed> {
        Listed::ALL.into_iter().filter(|s| self.has(*s)).collect()
    }

    /// The general settings the device has not named yet.
    #[must_use]
    pub fn unnamed(&self) -> Vec<u8> {
        GENERAL_SLOTS
            .into_iter()
            .zip(self.general)
            .filter(|(_, general)| *general == General::Waiting)
            .map(|(slot, _)| slot)
            .collect()
    }

    /// Keeps what a message of the device says: the name of a general setting, or the two bytes that a change of the
    /// background music sends back.
    pub fn note(&mut self, message: &Message, payload: &[u8]) {
        match message {
            Message::GeneralNamed { slot, setting } => {
                for (id, general) in GENERAL_SLOTS.into_iter().zip(&mut self.general) {
                    if id == *slot && *general != General::NotListed {
                        *general = setting.map_or(General::Other, General::Known);
                    }
                }
            }
            Message::Listed { setting, .. } if *setting == Listed::BackgroundMusic => {
                self.background = match payload {
                    [_, _, on, room] => Some((*on, *room)),
                    _ => None,
                };
            }
            _ => {}
        }
    }

    fn slot_of(&self, setting: Listed) -> Result<u8, MessageError> {
        GENERAL_SLOTS
            .into_iter()
            .zip(self.general)
            .find(|(_, general)| *general == General::Known(setting))
            .map(|(slot, _)| slot)
            .ok_or(MessageError::NotListed { what: NOT_LISTED })
    }

    fn check(&self, setting: Listed) -> Result<(), MessageError> {
        if self.has(setting) {
            Ok(())
        } else {
            Err(MessageError::NotListed { what: NOT_LISTED })
        }
    }

    /// Asks the device to name general setting `slot`.
    pub(super) fn ask_name(slot: u8) -> Vec<u8> {
        vec![OP_GET_GENERAL_CAPABILITY, slot, ENGLISH]
    }

    /// Asks for the value of `setting`.
    pub(super) fn get(&self, setting: Listed) -> Result<Vec<u8>, MessageError> {
        self.check(setting)?;
        Ok(match setting {
            Listed::Codec => vec![OP_GET_COMMON_STATUS, SUB_CODEC],
            Listed::TouchPanel | Listed::VoiceInCalls | Listed::TapSensitivity => {
                vec![OP_GET_GENERAL, self.slot_of(setting)?]
            }
            Listed::HeadGestures => vec![OP_GET_SYSTEM, SUB_HEAD_GESTURES],
            Listed::AdaptiveVolume => vec![OP_GET_SYSTEM, SUB_AUTO_VOLUME],
            Listed::Vibration => vec![OP_GET_SYSTEM, SUB_VIBRATION],
            Listed::BatteryCare => vec![OP_GET_POWER, SUB_BATTERY_CARE],
            Listed::PowerSaving => vec![OP_GET_POWER, SUB_POWER_SAVING],
            Listed::BackgroundMusic | Listed::RoomSize => vec![OP_GET_AUDIO, self.background_sub],
            Listed::Cinema => vec![OP_GET_AUDIO, SUB_CINEMA],
            Listed::VoiceBoost => vec![OP_GET_AUDIO, SUB_VOICE_BOOST],
            Listed::LessLeakage => vec![OP_GET_AUDIO, SUB_LEAKAGE],
        })
    }

    /// Asks whether the device would take a way of listening now.
    pub(super) fn ask_available(&self, setting: Listed) -> Result<Vec<u8>, MessageError> {
        self.check(setting)?;
        if !setting.is_way_of_listening() {
            return Err(MessageError::NotOnModel {
                what: "a way of listening",
            });
        }
        let mut payload = self.get(setting)?;
        if let Some(opcode) = payload.first_mut() {
            *opcode = OP_GET_AUDIO_STATUS;
        }
        Ok(payload)
    }

    /// Sets `setting` to one of its [`Listed::values`].
    pub(super) fn set(&self, setting: Listed, value: u8) -> Result<Vec<u8>, MessageError> {
        self.check(setting)?;
        if setting.values().is_empty() {
            return Err(MessageError::NotPorted { what: ONLY_READ });
        }
        if !setting.values().contains(&value) {
            return Err(MessageError::OutOfRange {
                what: "setting value",
                raw: value,
            });
        }
        // On the wire 00 is on and 01 is off (`OnOffSettingValue`, `GsSettingValue`).
        let on = u8::from(value == 0);
        let (_, room) = self.background.unwrap_or((0, 0));
        Ok(match setting {
            Listed::Codec => return Err(MessageError::NotPorted { what: ONLY_READ }),
            Listed::TouchPanel | Listed::VoiceInCalls => {
                vec![OP_SET_GENERAL, self.slot_of(setting)?, GENERAL_SWITCH, on]
            }
            Listed::TapSensitivity => {
                vec![OP_SET_GENERAL, self.slot_of(setting)?, GENERAL_LIST, value]
            }
            Listed::HeadGestures => vec![OP_SET_SYSTEM, SUB_HEAD_GESTURES, on],
            Listed::AdaptiveVolume => vec![OP_SET_SYSTEM, SUB_AUTO_VOLUME, on],
            Listed::Vibration => vec![OP_SET_SYSTEM, SUB_VIBRATION, on],
            Listed::BatteryCare => vec![OP_SET_POWER, SUB_BATTERY_CARE, on],
            Listed::PowerSaving => vec![OP_SET_POWER, SUB_POWER_SAVING, on],
            Listed::Cinema => vec![OP_SET_AUDIO, SUB_CINEMA, on],
            Listed::VoiceBoost => vec![OP_SET_AUDIO, SUB_VOICE_BOOST, on],
            Listed::LessLeakage => vec![OP_SET_AUDIO, SUB_LEAKAGE, on],
            Listed::BackgroundMusic => {
                self.background_known()?;
                vec![OP_SET_AUDIO, self.background_sub, on, room]
            }
            Listed::RoomSize => {
                let (on, _) = self.background_known()?;
                vec![OP_SET_AUDIO, self.background_sub, on, value]
            }
        })
    }

    /// One message sets the background music and its room, so the half that stays must be what the device said.
    fn background_known(&self) -> Result<(u8, u8), MessageError> {
        match self.background {
            Some(known @ (0..=1, 0..=2)) => Ok(known),
            Some(_) | None => Err(MessageError::CurrentUnknown {
                what: "background music",
            }),
        }
    }

    /// The setting a message of the device is about, and whether it reports a change. `None` for a message that is not
    /// about one the device has.
    #[must_use]
    pub fn about(&self, kind: MessageType, payload: &[u8]) -> Option<(Listed, bool)> {
        let (MessageType::Command1, [opcode, sub, ..]) = (kind, payload) else {
            return None;
        };
        let (setting, pushed) = match (*opcode, *sub) {
            (op @ (OP_RET_COMMON_STATUS | OP_NTFY_COMMON_STATUS), SUB_CODEC) => {
                (Listed::Codec, op == OP_NTFY_COMMON_STATUS)
            }
            (op @ (OP_RET_POWER | OP_NTFY_POWER), sub) => {
                let setting = match sub {
                    SUB_POWER_SAVING => Listed::PowerSaving,
                    SUB_BATTERY_CARE => Listed::BatteryCare,
                    _ => return None,
                };
                (setting, op == OP_NTFY_POWER)
            }
            (op @ (OP_RET_GENERAL | OP_NTFY_GENERAL), slot) => {
                let setting =
                    GENERAL_SLOTS
                        .into_iter()
                        .zip(self.general)
                        .find_map(|(id, general)| match general {
                            General::Known(setting) if id == slot => Some(setting),
                            General::Known(_)
                            | General::NotListed
                            | General::Waiting
                            | General::Other => None,
                        })?;
                (setting, op == OP_NTFY_GENERAL)
            }
            (op @ (OP_RET_AUDIO | OP_NTFY_AUDIO), sub) => {
                (self.way_of_listening(sub)?, op == OP_NTFY_AUDIO)
            }
            (op @ (OP_RET_SYSTEM | OP_NTFY_SYSTEM), sub) => {
                let setting = match sub {
                    SUB_VIBRATION => Listed::Vibration,
                    SUB_AUTO_VOLUME => Listed::AdaptiveVolume,
                    SUB_HEAD_GESTURES => Listed::HeadGestures,
                    _ => return None,
                };
                (setting, op == OP_NTFY_SYSTEM)
            }
            _ => return None,
        };
        self.has(setting).then_some((setting, pushed))
    }

    fn way_of_listening(&self, sub: u8) -> Option<Listed> {
        match sub {
            _ if sub == self.background_sub => Some(Listed::BackgroundMusic),
            SUB_CINEMA => Some(Listed::Cinema),
            SUB_VOICE_BOOST => Some(Listed::VoiceBoost),
            SUB_LEAKAGE => Some(Listed::LessLeakage),
            _ => None,
        }
    }

    /// Reads a message about one of the settings here; `None` for any other, which `v2::decode` then reads.
    pub(super) fn decode(
        &self,
        kind: MessageType,
        payload: &[u8],
    ) -> Option<Result<Message, MessageError>> {
        if kind != MessageType::Command1 {
            return None;
        }
        match payload {
            [OP_RET_GENERAL_CAPABILITY, slot, ..] if GENERAL_SLOTS.contains(slot) => {
                return Some(Ok(Message::GeneralNamed {
                    slot: *slot,
                    setting: named(payload),
                }));
            }
            [OP_RET_AUDIO_STATUS | OP_NTFY_AUDIO_STATUS, sub, status, ..] => {
                let setting = self.way_of_listening(*sub).filter(|s| self.has(*s))?;
                return Some(Ok(Message::ListedAvailable {
                    setting,
                    // `EnableDisable::ENABLE`; anything else is not a yes.
                    available: *status == 0,
                    pushed: payload.first() == Some(&OP_NTFY_AUDIO_STATUS),
                }));
            }
            _ => {}
        }
        let (setting, pushed) = self.about(kind, payload)?;
        Some(
            value_of(setting, payload).map(|(value, room)| Message::Listed {
                setting,
                value,
                room,
                pushed,
            }),
        )
    }
}

/// `D1 slot type format name summary [elements]`, each text with its length first. Only a name in capital letters
/// (format 01) of the expected kind counts; the taps must have the two steps this app knows, in this order.
fn named(payload: &[u8]) -> Option<Listed> {
    let [_, _, kind, 0x01, rest @ ..] = payload else {
        return None;
    };
    let (name, rest) = text(rest)?;
    let setting = general_name(name)?;
    let expected = if setting == Listed::TapSensitivity {
        GENERAL_LIST
    } else {
        GENERAL_SWITCH
    };
    if *kind != expected {
        return None;
    }
    if setting != Listed::TapSensitivity {
        return Some(setting);
    }
    let (_, rest) = text(rest)?;
    let [0x02, 0x01, rest @ ..] = rest else {
        return None;
    };
    let (low, rest) = text(rest)?;
    let (_, rest) = text(rest)?;
    let [0x01, rest @ ..] = rest else {
        return None;
    };
    let (high, _) = text(rest)?;
    (low == b"TAP_SENSITIVITY_SETTING_ELEM_LOW" && high == b"TAP_SENSITIVITY_SETTING_ELEM_HIGH")
        .then_some(setting)
}

fn text(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, rest) = bytes.split_first()?;
    rest.split_at_checked(usize::from(*len))
}

/// The value in a message about `setting`, and the room that comes with background music.
fn value_of(setting: Listed, payload: &[u8]) -> Result<(u8, Option<u8>), MessageError> {
    let short = || MessageError::TooShort {
        opcode: payload.first().copied().unwrap_or(0),
        len: payload.len(),
    };
    let range = |raw| MessageError::OutOfRange {
        what: "setting value",
        raw,
    };
    let on = |raw: u8| match raw {
        0 => Ok(1),
        1 => Ok(0),
        _ => Err(range(raw)),
    };
    match (setting, payload) {
        (Listed::Codec, [_, _, codec]) => Ok((*codec, None)),
        (Listed::BackgroundMusic, [_, _, state, room]) => {
            if *room > 2 {
                return Err(range(*room));
            }
            Ok((on(*state)?, Some(*room)))
        }
        (Listed::TouchPanel | Listed::VoiceInCalls, [_, _, GENERAL_SWITCH, state]) => {
            Ok((on(*state)?, None))
        }
        (Listed::TapSensitivity, [_, _, GENERAL_LIST, index @ 0..=1]) => Ok((*index, None)),
        (Listed::TapSensitivity, [_, _, GENERAL_LIST, index]) => Err(range(*index)),
        (
            Listed::HeadGestures
            | Listed::AdaptiveVolume
            | Listed::Vibration
            | Listed::BatteryCare
            | Listed::PowerSaving
            | Listed::Cinema
            | Listed::VoiceBoost
            | Listed::LessLeakage,
            [_, _, state],
        ) => Ok((on(*state)?, None)),
        (
            Listed::Codec
            | Listed::TouchPanel
            | Listed::VoiceInCalls
            | Listed::TapSensitivity
            | Listed::HeadGestures
            | Listed::AdaptiveVolume
            | Listed::Vibration
            | Listed::BatteryCare
            | Listed::PowerSaving
            | Listed::BackgroundMusic
            | Listed::RoomSize
            | Listed::Cinema
            | Listed::VoiceBoost
            | Listed::LessLeakage,
            _,
        ) => Err(short()),
    }
}

#[cfg(test)]
mod tests;

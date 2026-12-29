// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.

//! Sony protocol v2 messages: request payloads and reply/notification decoding.
//!
//! v2 shares the frame layer and most message types with [`super::v1`]; what differs is the
//! opcode table (`PayloadTypeV2T1`) and the per-device [`Context`] that the support list
//! decides: which battery type codes and which EQ inquiry type the device understands.

use super::frame::MessageType;
use super::guard::{Dialect, check};
use super::listed;
use super::v1::{
    AutoPowerOff, BatteryKind, EqPreset, ListeningMode, MAX_AMBIENT_LEVEL, Message, MessageError,
    NcAsmSetting, PairedHostRaw, PowerOffTime, READ_ONLY_MODEL, Request, Speak2ChatSensitivity,
    Speak2ChatTimeout, SpeakToChatConfig, band_to_wire, battery_parts, bool_byte,
    decode_device_info, decode_eq, too_short,
};
use crate::model::{NcCycle, SonyCaps, TouchFunction};

mod ten_band;
mod touch_choices;

pub use ten_band::{TEN_BAND_PRESETS, TEN_BANDS_READ_ONLY, TenBandPreset};
pub(super) use ten_band::{check_bands as check_ten_bands, check_preset as check_ten_band_preset};
pub use touch_choices::{TouchChoices, rests_on as touch_rests_on, seen_on as touch_seen_on};

// Opcodes (`sonyConfig.js` `PayloadTypeV2T1` :318-357).
const OP_GET_NC_ASM: u8 = 0x66;
const OP_RET_NC_ASM: u8 = 0x67;
const OP_SET_NC_ASM: u8 = 0x68;
const OP_NTFY_NC_ASM: u8 = 0x69;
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
const OP_GET_POWER_PARAM: u8 = 0x26;
const OP_RET_POWER_PARAM: u8 = 0x27;
const OP_SET_POWER_PARAM: u8 = 0x28;
const OP_NTFY_POWER_PARAM: u8 = 0x29;
// `PayloadTypeV2T2` (sonyConfig.js :359-376), the Command-2 opcodes this module handles.
const OP_GET_PERI_PARAM: u8 = 0x36;
const OP_RET_PERI_PARAM: u8 = 0x37;
const OP_NTFY_PERI_PARAM: u8 = 0x39;
const OP_GET_VOICE: u8 = 0x46;
const OP_RET_VOICE: u8 = 0x47;
const OP_SET_VOICE: u8 = 0x48;
const OP_NTFY_VOICE: u8 = 0x49;
const OP_GET_AUDIO_PARAM: u8 = 0xE6;
const OP_RET_AUDIO_PARAM: u8 = 0xE7;
const OP_SET_AUDIO_PARAM: u8 = 0xE8;
const OP_NTFY_AUDIO_PARAM: u8 = 0xE9;
const OP_GET_SYSTEM_PARAM: u8 = 0xF6;
const OP_RET_SYSTEM_PARAM: u8 = 0xF7;
const OP_SET_SYSTEM_PARAM: u8 = 0xF8;
const OP_NTFY_SYSTEM_PARAM: u8 = 0xF9;
const OP_GET_SYSTEM_EXT_PARAM: u8 = 0xFA;
const OP_RET_SYSTEM_EXT_PARAM: u8 = 0xFB;
const OP_SET_SYSTEM_EXT_PARAM: u8 = 0xFC;
const OP_NTFY_SYSTEM_EXT_PARAM: u8 = 0xFD;

// Sub-types of the parameter opcodes (`handleMessageType1` :1131-1231).
/// `E6`..`E9`: DSEE (audio upsampling).
const SUB_DSEE: u8 = 0x01;
/// `F6`..`F9`: pause when taken off.
const SUB_PAUSE: u8 = 0x01;
/// `F6`..`FD`: speak-to-chat, and its configuration on `FA`..`FD`.
const SUB_SPEAK_TO_CHAT: u8 = 0x0C;
/// `26`..`29`: automatic power off of a device with wearing detection.
const SUB_AUTO_POWER_OFF: u8 = 0x05;
/// `26`..`29`: automatic power off of a device without it, a timer (mos9527
/// `PowerInquiredType::AUTO_POWER_OFF`, `ProtocolV2T1.hpp` L1330, 6d6296a). BudsLink and
/// Gadgetbridge send 05 to every device. Read only.
const SUB_POWER_OFF_TIMER: u8 = 0x04;
/// `46`..`49`: voice notifications (`handleMessageType2` :1272). BudsLink's sub-id for every model;
/// no device is known to answer it.
const SUB_VOICE_NOTIFICATIONS: u8 = 0x03;
/// `46`..`49`: voice notifications of a device that lists [`FN2_VOICE_GUIDANCE`]. `47` ends with the
/// language, `49` does not (docs/sony-id-audit.md).
const SUB_VOICE_GUIDANCE: u8 = 0x01;
/// Length of the ASCII address of a paired-host entry.
const HOST_ADDRESS_LEN: usize = 17;
/// Bytes after `conn` in a v2 host entry that upstream skips (`offset += 3`, :1042).
const HOST_SKIPPED: usize = 3;
/// `payload[1]` of a paired-host message without the class-of-device bytes
/// (`PAIRING_DEVICE_MANAGEMENT_CLASSIC_BT`).
const HOSTS_CLASSIC_BT: u8 = 0x00;
/// `payload[1]` of a paired-host message with the class-of-device bytes.
const HOSTS_CLASS_OF_DEVICE: u8 = 0x02;

// Auto-power-off elements: `AutoPowerOffState` (sonyConfig.js :191-194) names 10 and 11; their
// meaning, and that a timer is its own element 00..03, is from Gadgetbridge@a0948ee1
// prefs/AutomaticPowerOff.java:28-33 and mos9527/SonyHeadphonesClient@6d6296ad
// ProtocolV2T1.hpp:291-301 (`AutoPowerOffWearingDetectionElements`).
const APO_WHEN_TAKEN_OFF: u8 = 0x10;
const APO_DISABLE: u8 = 0x11;
const APO_MAX_TIME: u8 = 0x03;

/// `ValueType.FIXED`: the filler byte of a parameterless request.
const VALUE_FIXED: u8 = 0x00;
/// `ValueType.FW_VERSION`: the device-info sub-type for the firmware version.
const VALUE_FW_VERSION: u8 = 0x02;
/// Number of EQ bands carried on the wire.
const EQ_BANDS: u8 = 0x06;

// Ambient-sound-control types (`AsmType` sonyConfig.js :92-107).
const ASM_WIND: u8 = 0x15;
/// `MODE_NC_ASM_DUAL_SINGLE_NC_MODE_SWITCH_AND_ASM_SEAMLESS` (mos9527 `ProtocolV2T1.hpp` L1139): the
/// wind type's layout with another meaning of the byte before the voice byte. Read only.
const ASM_DUAL_SINGLE: u8 = 0x16;
/// `NcValue::ON_DUAL` in that byte (mos9527 `ProtocolV2T1.hpp` L1189).
const NC_ON_DUAL: u8 = 0x02;
const ASM_NA: u8 = 0x19;
const ASM_ON_OFF: u8 = 0x21;
const ASM_SEAMLESS: u8 = 0x22;
/// `payload[1]` of a `66`-`69` message that is the noise control cycle (the ambient-sound button
/// upstream, mos9527 `NC_AMB_TOGGLE`), not the control (`handleMessageType1` :1170).
const NC_BUTTON: u8 = 0x30;
/// The system sub-type of the touch sensor functions (`ASSIGNABLE_SETTINGS`, mos9527 L1591).
const SUB_TOUCH_FUNCTIONS: u8 = 0x03;
/// The same setting on a device that lists it with a limitation (`ASSIGNABLE_SETTINGS_WITH_LIMITATION`, mos9527 04fedec
/// `ProtocolV2T1.hpp` L9783, L9430: the messages are the same but for this byte).
const SUB_TOUCH_LIMITED: u8 = 0x0E;
/// The count byte before the two functions, left then right (`setButtonModesLeftRight` :719).
const TOUCH_SIDES: u8 = 0x02;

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
// Ids of the T2 list. Our deviation: upstream tests them against the T1 list (`_getCurrentState`
// :1461 calls `_supports` :82) [sonySocketV2.js, c7d169b], where 0x30 is FW_UPDATE_TANDEM. mos9527
// reads the T2 list and prefers the class-of-device type (`HeadphonesV2.cpp` L130-157, 6d6296a),
// after a WH-CH720N (pull request 34); a WF-C700N lists 0x30 in T2 (its device-support page).
const FN2_PAIRING_CLASSIC_BT: u8 = 0x30;
const FN2_PAIRING_CLASS_OF_DEVICE_BT: u8 = 0x32;
const FN2_PAIRING_CLASS_OF_DEVICE_LE: u8 = 0x33;
/// T2 ids whose voice notifications are asked and set with sub-id 01: enxy0/omarchy-sony-xm5 34ef5c3
/// HeadphoneState.cpp L826-830, mos9527 `ProtocolV2.hpp` L267-272 (5e02de2). The others, 0x40, 0x44
/// and 0x45, have other sub-ids and one source.
const FN2_VOICE_GUIDANCE: [u8; 2] = [0x41, 0x42];
const FN_EQ_PRESET: u8 = 0x50;
const FN_EQ_EBB: u8 = 0x51;
const FN_EQ_NON_CUSTOMIZABLE: u8 = 0x52;
const FN_EQ_CUSTOM: u8 = 0x55;
const FN_EQ_AND_ERRORCODE: u8 = 0x57;
// The touch sensor functions and the noise control cycle (`FunctionTypeV2T1` :496, :507, :445;
// mos9527 `Headphones.cpp` L484-488 tests the same ids). Our deviation: upstream reads both on
// the model flags alone (`_getCurrentState` :1442, :1448); we also need the device to list them.
const FN_ASSIGNABLE_SETTING: u8 = 0xF3;
const FN_ASSIGNABLE_SETTING_WITH_LIMITATION: u8 = 0xFE;
const FN_NC_MODE_SELECT: u8 = 0x69;
// The two forms of automatic power off (mos9527 `ProtocolV2.hpp` L122-123, 6d6296a;
// `HeadphonesV2.cpp` L260-269 asks for each only when it is listed). A WF-C700N lists 0x24 alone
// (mos9527 docs/device-support/WF-C700N.md), a WF-1000XM5 lists 0x25 (tests/WF-1000XM5-6.1.0).
// Our deviation: upstream asks on the model flags alone.
const FN_AUTO_POWER_OFF: u8 = 0x24;
const FN_AUTO_POWER_OFF_WEARING: u8 = 0x25;
/// DSEE (`UPSCALING_AUTO_OFF`: mos9527 `ProtocolV2.hpp`, 5e02de2; `HeadphonesV2.cpp` L221 asks for it only
/// when it is listed). A WF-C700N and a `LinkBuds` Clip list it (its device-support pages).
const FN_UPSCALING_AUTO_OFF: u8 = 0xE2;

/// Whether the device's T1 list names a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing {
    /// It does.
    Listed,
    /// It does not, or no list arrived.
    NotListed,
}

/// How the device's T1 list names automatic power off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOffListing {
    /// `AUTO_POWER_OFF_WITH_WEARING_DETECTION` (0x25): read and set with inquiry type 05.
    Wearing,
    /// Only `AUTO_POWER_OFF` (0x24), a timer: read with inquiry type 04, never set, because one
    /// project alone has the command that sets it.
    Timer,
    /// Neither id.
    NotListed,
}

/// Whether the voice notifications are the ones two sources agree on (`SonyCaps::voice_guidance`),
/// and the device's T2 list names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceListing {
    /// No two sources agree on the command of this model.
    NotOnModel,
    /// They do, and the T2 list has not arrived.
    Waiting,
    /// They do; the T2 list does not name a type that is asked with sub-id 01.
    NotListed,
    /// They do, and the list names it.
    Listed,
}

impl VoiceListing {
    /// The state before the T2 list, for a model with these capabilities.
    #[must_use]
    pub fn of(caps: &SonyCaps) -> Self {
        if caps.voice_guidance {
            Self::Waiting
        } else {
            Self::NotOnModel
        }
    }
}

/// How the device's T1 list names the touch sensor setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchListing {
    /// `ASSIGNABLE_SETTING` (0xF3): read and set with inquiry type 03, as upstream does.
    Listed,
    /// Only `ASSIGNABLE_SETTING_WITH_LIMITATION` (0xFE): the device has touch controls in a
    /// limited form, which Sony's app asks with inquiry type 0x0E and BudsLink never asks. It is read and set only once the
    /// device has said which functions it offers ([`Context::touch_choices`]).
    LimitedOnly,
    /// Neither id.
    NotListed,
}

/// What the device's support list decided, needed to build requests and read replies.
///
/// Built from the T1 support list with [`Context::from_support`], then completed from the T2 list
/// with [`Context::learn_t2`]; [`Context::default`] is the state before any list arrived.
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
    /// Whether, and how, the device lists the touch sensor functions.
    pub touch: TouchListing,
    /// Which functions each earbud can have, once the device has said it on this link.
    pub touch_choices: Option<TouchChoices>,
    /// Whether, and how, the device lists automatic power off.
    pub power_off: PowerOffListing,
    /// Whether the device lists an equalizer; [`Context::eq_inquiry`] is a default when not.
    pub equalizer: Listing,
    /// Whether the device lists DSEE.
    pub dsee: Listing,
    /// The device lists the noise control cycle (`AMBIENT_SOUND_CONTROL_MODE_SELECT`).
    pub nc_cycle: bool,
    /// The model's equalizer has ten bands: an equalizer reply is read as one. Not from the
    /// support list, which does not say; the session sets it from the model table.
    pub ten_bands: bool,
    /// Whether the voice notifications are read and set with sub-id 01.
    pub voice: VoiceListing,
    /// The adaptive-ambient bytes the device last reported on this link; see [`AdaptiveAmbient`].
    pub adaptive: Option<AdaptiveAmbient>,
    /// The settings the device lists itself.
    pub own: listed::ListedSettings,
}

/// The two bytes that end a noise-control message of the adaptive-ambient type (`0x19`): whether
/// the ambient level follows the surroundings, and how sensitively. This app does not change them;
/// a write sends back what the device last reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveAmbient {
    auto: u8,
    sensitivity: u8,
}

impl AdaptiveAmbient {
    /// Reads them from a `67`/`69` message of type `0x19`; `None` when a byte is not one the
    /// sources name (auto `00`/`01`; sensitivity `00` standard, `01` high, `02` low), so an unknown
    /// value is never sent back.
    fn from_report(payload: &[u8]) -> Option<Self> {
        match payload {
            [
                OP_RET_NC_ASM | OP_NTFY_NC_ASM,
                ASM_NA,
                _,
                _,
                _,
                _,
                _,
                auto @ 0x00..=0x01,
                sensitivity @ 0x00..=0x02,
            ] => Some(Self {
                auto: *auto,
                sensitivity: *sensitivity,
            }),
            _ => None,
        }
    }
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
            connection_type: HOSTS_CLASS_OF_DEVICE,
            touch: TouchListing::NotListed,
            touch_choices: None,
            power_off: PowerOffListing::NotListed,
            equalizer: Listing::NotListed,
            dsee: Listing::NotListed,
            nc_cycle: false,
            ten_bands: false,
            voice: VoiceListing::NotOnModel,
            adaptive: None,
            own: listed::ListedSettings::default(),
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
    /// Reads the T2 support-function ids: which paired-host list the device answers, and whether it
    /// has the voice notifications this app knows.
    pub fn learn_t2(&mut self, t2: &[u8]) {
        self.voice = match self.voice {
            VoiceListing::NotOnModel => VoiceListing::NotOnModel,
            VoiceListing::Waiting | VoiceListing::NotListed | VoiceListing::Listed => {
                if t2.iter().any(|id| FN2_VOICE_GUIDANCE.contains(id)) {
                    VoiceListing::Listed
                } else {
                    VoiceListing::NotListed
                }
            }
        };
        self.connection_type = first_listed(
            t2,
            &[
                (FN2_PAIRING_CLASS_OF_DEVICE_BT, HOSTS_CLASS_OF_DEVICE),
                (FN2_PAIRING_CLASS_OF_DEVICE_LE, HOSTS_CLASS_OF_DEVICE),
                (FN2_PAIRING_CLASSIC_BT, HOSTS_CLASSIC_BT),
            ],
        )
        .unwrap_or(HOSTS_CLASS_OF_DEVICE);
    }

    /// Whether the equalizer of a model with these capabilities is read and set. A ten-band one must be
    /// listed, as a type a ten-band model is known to use; a model whose settings go by the list
    /// ([`SonyCaps::by_list`]) must list one too.
    #[must_use]
    pub fn has_equalizer(&self, caps: &SonyCaps) -> bool {
        let listed = self.equalizer == Listing::Listed;
        if caps.equalizer_ten_bands {
            listed && ten_band::is_known_type(self.eq_inquiry)
        } else {
            listed || !caps.by_list
        }
    }

    /// Whether DSEE is read and set on a model with these capabilities ([`SonyCaps::by_list`]).
    #[must_use]
    pub fn has_dsee(&self, caps: &SonyCaps) -> bool {
        self.dsee == Listing::Listed || !caps.by_list
    }

    /// Reads the T1 support-function ids (`_getCurrentState` :1383-1430).
    pub fn from_support(t1: &[u8]) -> Context {
        let listing = |ids: &[u8]| {
            if t1.iter().any(|id| ids.contains(id)) {
                Listing::Listed
            } else {
                Listing::NotListed
            }
        };
        Context {
            equalizer: listing(&[
                FN_EQ_PRESET,
                FN_EQ_EBB,
                FN_EQ_NON_CUSTOMIZABLE,
                FN_EQ_AND_ERRORCODE,
                FN_EQ_CUSTOM,
            ]),
            dsee: listing(&[FN_UPSCALING_AUTO_OFF]),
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
                    // Not upstream: duckysilicon/BudsLink 61fb995 (a real WH-1000XM4C lists it).
                    (0x6A, ASM_DUAL_SINGLE),
                    (0x68, 0x15),
                    (0x67, 0x22),
                    (0x66, 0x21),
                ],
            ),
            connection_type: HOSTS_CLASS_OF_DEVICE,
            touch_choices: None,
            touch: if t1.contains(&FN_ASSIGNABLE_SETTING) {
                TouchListing::Listed
            } else if t1.contains(&FN_ASSIGNABLE_SETTING_WITH_LIMITATION) {
                TouchListing::LimitedOnly
            } else {
                TouchListing::NotListed
            },
            power_off: if t1.contains(&FN_AUTO_POWER_OFF_WEARING) {
                PowerOffListing::Wearing
            } else if t1.contains(&FN_AUTO_POWER_OFF) {
                PowerOffListing::Timer
            } else {
                PowerOffListing::NotListed
            },
            nc_cycle: t1.contains(&FN_NC_MODE_SELECT),
            ten_bands: false,
            voice: VoiceListing::NotOnModel,
            adaptive: None,
            own: listed::ListedSettings::from_support(t1),
        }
    }

    /// Keeps the adaptive-ambient bytes of a received noise-control message of type `0x19`. A
    /// message of that type whose bytes cannot be used forgets the earlier ones. Any other
    /// payload changes nothing.
    ///
    /// Returns whether `payload` was such a message, so a caller can ask again what it may write.
    pub fn note_adaptive(&mut self, kind: MessageType, payload: &[u8]) -> bool {
        if kind == MessageType::Command1
            && matches!(payload, [OP_RET_NC_ASM | OP_NTFY_NC_ASM, ASM_NA, ..])
        {
            self.adaptive = AdaptiveAmbient::from_report(payload);
            return true;
        }
        false
    }

    /// Whether a noise-control write needs the adaptive-ambient bytes and the device has not
    /// reported them on this link.
    #[must_use]
    pub fn awaits_adaptive(&self) -> bool {
        self.asm_type == Some(ASM_NA) && self.adaptive.is_none()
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

/// The error for a touch-sensor request on a device that did not list `ASSIGNABLE_SETTING`.
pub const NO_TOUCH: &str = "the device lists no touch sensor function";
/// The error for a touch-sensor request on a device that lists only the limited form.
pub const LIMITED_TOUCH: &str =
    "the device lists only the limited touch sensor setting, which is not supported yet";
/// The error for an automatic-power-off request on a device that listed neither form of it.
pub const NO_POWER_OFF: &str = "the device lists no automatic power off";
/// The error for a change of automatic power off on a device that has only a timer: no second
/// source has the command.
pub const POWER_OFF_TIMER_READ_ONLY: &str = ADAPTIVE_AMBIENT;
/// The error for a voice-notifications request on a device that did not list it.
pub const NO_VOICE: &str = "the device lists no voice notifications setting";
/// The error for an equalizer request on a device that must list one and does not.
pub const NO_EQUALIZER: &str = "the device lists no equalizer setting this app knows";
/// The error for a DSEE request on a device that must list it and does not.
pub const NO_DSEE: &str = "the device lists no DSEE setting";
/// The error for a noise-control-cycle request on a device that did not list it.
pub const NO_NC_CYCLE: &str = "the device lists no noise control cycle";

/// The error for a noise-control write on the adaptive-ambient type, on a model for which no
/// second, independent source confirms the command. Its state is read.
pub const ADAPTIVE_AMBIENT: &str =
    "Not confirmed on this model yet, so Device Center only shows it.";

/// The error for a noise-control write of type `0x16` on a model without two sources for it.
const NC_BYTE_READ_ONLY: &str = ADAPTIVE_AMBIENT;

/// The error for a noise-control request on a device that listed no ambient-sound type.
const NO_NC: MessageError = MessageError::NotListed {
    what: "the device lists no noise-control function",
};

/// The command payload for a request on protocol v2. Validates first and never substitutes a
/// value.
///
/// # Errors
/// Any error of [`Request::validate`]; [`MessageError::NotListed`] for a battery the device did
/// not list and for noise control when the device listed no type; [`MessageError::NotOnModel`] for
/// noise cancelling on a type
/// without it, for wind reduction off the wind type and for an auto-power-off setting the model's
/// kind cannot express (`WhenTakenOff` on a timed model, `After` on a plain one);
/// [`MessageError::NotPorted`] for a write on a model that is only read, and for noise control on
/// the adaptive-ambient type or a ten-band equalizer where no second source confirms it.
///
/// The ASM type inside [`Request::NcAsm`] is ignored on v2: the GET uses the type the support
/// list gave ([`Context::asm_type`]).
///
/// The wire guard (`super::guard`) then checks the payload: [`MessageError::Disabled`] for a
/// command with no second source, [`MessageError::NeverSent`] or [`MessageError::NotSent`].
pub fn payload(
    request: &Request,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    let payload = build_unguarded(request, caps, context)?;
    // The wire guard, in production: a payload that is not on the list of commands we send does
    // not leave this function.
    check(Dialect::V2, message_type(request), &payload)?;
    Ok(payload)
}

pub(super) fn build_unguarded(
    request: &Request,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    request.validate()?;
    // What the device lists itself does not go by the model's table.
    if !matches!(request, Request::SetListed(..)) {
        request.check_writable(caps)?;
    }
    check_listed(request, caps, context)?;
    match request {
        Request::ProtocolInfo => Ok(vec![OP_GET_PROTOCOL_INFO, VALUE_FIXED]),
        Request::Firmware => Ok(vec![OP_GET_DEVICE_INFO, VALUE_FW_VERSION]),
        Request::SupportFunctions | Request::SupportFunctions2 => {
            Ok(vec![OP_GET_SUPPORT, VALUE_FIXED])
        }
        Request::Battery(kind) => get_battery(*kind, context),
        // This type is known on ten-band models only (Sony-Sound-Studio, WH-1000XM6).
        Request::Equalizer | Request::SetEqPreset(_) | Request::SetEqBands { .. }
            if context.eq_inquiry == ten_band::TYPE_ERRORCODE && !context.ten_bands =>
        {
            Err(MessageError::Disabled {
                reason: ten_band::SIX_BANDS_ON_ERRORCODE,
            })
        }
        Request::Equalizer => Ok(vec![OP_GET_EQ, context.eq_inquiry]),
        Request::SetEqPreset(_) | Request::SetEqBands { .. } if context.ten_bands => {
            not_ported("the presets of a ten-band equalizer cannot be chosen yet")
        }
        Request::SetTenBandPreset(preset) => ten_band::set_preset(*preset, caps, context),
        Request::SetTenBands(bands) => ten_band::set_bands(bands, caps, context),
        Request::SetEqPreset(preset) => {
            Ok(vec![OP_SET_EQ, context.eq_inquiry, preset.code(), 0x00])
        }
        Request::SetEqBands { preset, bands } => set_eq_bands(*preset, bands, context),
        Request::NcAsm { .. } => {
            let asm = context.asm_type.ok_or(NO_NC)?;
            Ok(vec![OP_GET_NC_ASM, asm])
        }
        Request::SetNcAsm(setting) => set_nc_asm(*setting, caps, context),
        Request::SpeakToChat => Ok(vec![OP_GET_SYSTEM_PARAM, SUB_SPEAK_TO_CHAT]),
        // `setSpeakToChatEnabled` :475: the second byte is the inverted "disable" flag.
        Request::SetSpeakToChat(on) => Ok(vec![
            OP_SET_SYSTEM_PARAM,
            SUB_SPEAK_TO_CHAT,
            u8::from(!*on),
            0x01,
        ]),
        Request::SpeakToChatConfig => Ok(vec![OP_GET_SYSTEM_EXT_PARAM, SUB_SPEAK_TO_CHAT]),
        // `request.validate()` ran first and refuses an `Unknown` sensitivity or timeout.
        // v2 carries no voice-focus byte, so the reported focus is not needed.
        Request::SetSpeakToChatConfig { config, .. } => Ok(vec![
            OP_SET_SYSTEM_EXT_PARAM,
            SUB_SPEAK_TO_CHAT,
            config.sensitivity.code(),
            config.timeout.code(),
        ]),
        Request::PauseWhenTakenOff => Ok(vec![OP_GET_SYSTEM_PARAM, SUB_PAUSE]),
        Request::SetPauseWhenTakenOff(_) if caps.pause_read_only => not_ported(READ_ONLY_MODEL),
        Request::SetPauseWhenTakenOff(on) => {
            Ok(vec![OP_SET_SYSTEM_PARAM, SUB_PAUSE, u8::from(!*on)])
        }
        Request::AutoPowerOff => get_power_off(context.power_off),
        Request::SetAutoPowerOff(setting) => set_power_off(context.power_off, *setting, caps),
        Request::Dsee => Ok(vec![OP_GET_AUDIO_PARAM, SUB_DSEE]),
        Request::SetDsee(on) => Ok(vec![OP_SET_AUDIO_PARAM, SUB_DSEE, u8::from(*on)]),
        // `_getVoiceNotifications` :788; `setVoiceNotifications` :811 sends the inverted
        // "disable" flag.
        Request::VoiceNotifications => Ok(vec![OP_GET_VOICE, voice_sub(caps, context)?]),
        Request::SetVoiceNotifications(on) => {
            let sub = voice_sub(caps, context)?;
            Ok(vec![OP_SET_VOICE, sub, u8::from(!*on)])
        }
        // `_getDeviceList` :1011.
        Request::PairedHosts => Ok(vec![OP_GET_PERI_PARAM, context.connection_type]),
        // `_getButtonModesLeftRight` :689; `setButtonModesLeftRight` :715 sets both earbuds.
        Request::TouchFunctions => get_touch_functions(caps, context),
        Request::TouchChoices => Ok(vec![touch_choices::OP_GET_CAPABILITY, touch_sub(context)?]),
        Request::SetTouchFunctions { left, right } => {
            set_touch_functions(*left, *right, caps, context)
        }
        // `_getAmbientSoundButton` :726; `setAmbientSoundButton` :762.
        Request::NcCycle => {
            cycle_listed(caps, context)?;
            Ok(vec![OP_GET_NC_ASM, NC_BUTTON])
        }
        Request::SetNcCycle(cycle) => set_nc_cycle(*cycle, caps, context),
        Request::Listed(setting) => context.own.get(*setting),
        Request::SetListed(setting, value) => context.own.set(*setting, *value),
        Request::GeneralName(slot) => Ok(listed::ListedSettings::ask_name(*slot)),
        Request::ListedAvailable(setting) => context.own.ask_available(*setting),
    }
}

/// Refuses the equalizer and DSEE of a model that must list them, when its list does not.
fn check_listed(request: &Request, caps: &SonyCaps, context: &Context) -> Result<(), MessageError> {
    let equalizer = matches!(
        request,
        Request::Equalizer
            | Request::SetEqPreset(_)
            | Request::SetEqBands { .. }
            | Request::SetTenBands(_)
            | Request::SetTenBandPreset(_)
    );
    if equalizer && !context.has_equalizer(caps) {
        return Err(MessageError::NotListed { what: NO_EQUALIZER });
    }
    if matches!(request, Request::Dsee | Request::SetDsee(_)) && !context.has_dsee(caps) {
        return Err(MessageError::NotListed { what: NO_DSEE });
    }
    Ok(())
}

/// The sub-id of the voice notifications. A model no two sources agree on keeps BudsLink's, which the
/// wire guard refuses.
fn voice_sub(caps: &SonyCaps, context: &Context) -> Result<u8, MessageError> {
    if !caps.voice_guidance {
        return Ok(SUB_VOICE_NOTIFICATIONS);
    }
    if context.voice != VoiceListing::Listed {
        return Err(MessageError::NotListed { what: NO_VOICE });
    }
    Ok(SUB_VOICE_GUIDANCE)
}

fn get_battery(kind: BatteryKind, context: &Context) -> Result<Vec<u8>, MessageError> {
    let code = context.battery_code(kind).ok_or(MessageError::NotListed {
        what: "the device lists no battery function for this part",
    })?;
    Ok(vec![OP_GET_BATTERY, code])
}

/// `payload` ran `request.validate()` first, which checks the preset and the bands.
fn set_eq_bands(
    preset: EqPreset,
    bands: &[i8],
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    let mut out = vec![OP_SET_EQ, context.eq_inquiry, preset.code(), EQ_BANDS];
    for band in bands {
        out.push(band_to_wire(*band)?);
    }
    Ok(out)
}

fn get_touch_functions(caps: &SonyCaps, context: &Context) -> Result<Vec<u8>, MessageError> {
    touch_listed(caps, context)?;
    Ok(vec![OP_GET_SYSTEM_PARAM, touch_sub(context)?])
}

/// `F8 03 02 left right`. `payload` ran `request.validate()` first, which refuses an unknown
/// function; one the model does not list is refused here.
fn set_touch_functions(
    left: TouchFunction,
    right: TouchFunction,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    touch_listed(caps, context)?;
    let choices = context.touch_choices.as_ref();
    // With one function known there is nothing to choose, and the earbuds may have one that would be lost.
    if choices.is_none() && caps.touch_functions.len() == 1 {
        return not_ported(READ_ONLY_MODEL);
    }
    let mut out = vec![OP_SET_SYSTEM_PARAM, touch_sub(context)?, TOUCH_SIDES];
    // What the device lists for a side goes before the table of models.
    let (of_left, of_right) = choices.map_or((caps.touch_functions, caps.touch_functions), |c| {
        (c.left.as_slice(), c.right.as_slice())
    });
    for (function, offered) in [(left, of_left), (right, of_right)] {
        let code = function
            .code()
            .filter(|_| offered.contains(&function))
            .ok_or(MessageError::NotOnModel {
                what: "this touch sensor function",
            })?;
        out.push(code);
    }
    Ok(out)
}

/// `68 30 cycle`. `payload` ran `request.validate()` first, which refuses an unknown cycle.
fn set_nc_cycle(
    cycle: NcCycle,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    cycle_listed(caps, context)?;
    let code = cycle.code().ok_or(MessageError::NotOnModel {
        what: "this noise control cycle",
    })?;
    Ok(vec![OP_SET_NC_ASM, NC_BUTTON, code])
}

/// Refuses touch-sensor requests on a model without them (`buttonModesLeftRight`), and on a
/// device that does not list `ASSIGNABLE_SETTING`. A device that said which functions it offers needs no table.
fn touch_listed(caps: &SonyCaps, context: &Context) -> Result<(), MessageError> {
    if context.touch_choices.is_some() {
        return touch_sub(context).map(|_| ());
    }
    if caps.touch_functions.is_empty() {
        return Err(MessageError::NotOnModel {
            what: "touch sensor functions",
        });
    }
    match context.touch {
        TouchListing::Listed => Ok(()),
        TouchListing::LimitedOnly => Err(MessageError::NotListed {
            what: LIMITED_TOUCH,
        }),
        TouchListing::NotListed => Err(MessageError::NotListed { what: NO_TOUCH }),
    }
}

/// The byte that names the touch sensor setting on this device.
fn touch_sub(context: &Context) -> Result<u8, MessageError> {
    match context.touch {
        TouchListing::Listed => Ok(SUB_TOUCH_FUNCTIONS),
        TouchListing::LimitedOnly => Ok(SUB_TOUCH_LIMITED),
        TouchListing::NotListed => Err(MessageError::NotListed { what: NO_TOUCH }),
    }
}

/// Refuses noise-control-cycle requests on a model without it (`ambientSoundControlButtonMode`),
/// and on a device that does not list `AMBIENT_SOUND_CONTROL_MODE_SELECT`.
fn cycle_listed(caps: &SonyCaps, context: &Context) -> Result<(), MessageError> {
    if !caps.nc_cycle {
        return Err(MessageError::NotOnModel {
            what: "a noise control cycle",
        });
    }
    if !context.nc_cycle {
        return Err(MessageError::NotListed { what: NO_NC_CYCLE });
    }
    Ok(())
}

/// The noise-control setting as `setAmbientSoundControl` puts it on the wire: the level is
/// raised to at least 1 in every mode (`Math.max(1, level)`, :443). Use it to compare a
/// confirmed reply with what was asked for.
pub fn as_sent(setting: NcAsmSetting) -> NcAsmSetting {
    NcAsmSetting {
        ambient_level: setting.ambient_level.max(1),
        ..setting
    }
}

// `setAmbientSoundControl` :413-450: `[68, type, 01, on, amb?, sub?, voice, max(1, level)]`.
// `amb` is left out on the no-NC types (:436), `sub` is only on the wind type (:439-440), and the
// NA type ends with the auto and sensitivity bytes (:445-448), sent back as the device reported them.
fn set_nc_asm(
    setting: NcAsmSetting,
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    let (asm, adaptive) = (context.asm_type.ok_or(NO_NC)?, context.adaptive);
    if asm == ASM_NA && !caps.adaptive_ambient_writes {
        return not_ported(ADAPTIVE_AMBIENT);
    }
    if asm == ASM_DUAL_SINGLE && !caps.dual_single_writes {
        return not_ported(NC_BYTE_READ_ONLY);
    }
    let no_nc = matches!(asm, ASM_ON_OFF | ASM_SEAMLESS);
    let mode = setting.mode;
    if no_nc && mode == ListeningMode::NoiseCancelling {
        return Err(MessageError::NotOnModel {
            what: "noise cancelling",
        });
    }
    if asm != ASM_WIND && mode == ListeningMode::Wind {
        return Err(MessageError::NotOnModel {
            what: "wind noise reduction",
        });
    }
    let mut out = vec![
        OP_SET_NC_ASM,
        asm,
        0x01,
        u8::from(mode != ListeningMode::Off),
    ];
    if !no_nc {
        out.push(u8::from(mode == ListeningMode::Ambient));
    }
    if asm == ASM_WIND {
        out.push(if mode == ListeningMode::Wind {
            0x03
        } else {
            0x02
        });
    }
    // Always both microphones: the other value, wind noise reduction, has one source.
    if asm == ASM_DUAL_SINGLE {
        out.push(NC_ON_DUAL);
    }
    out.push(u8::from(setting.focus_on_voice));
    out.push(as_sent(setting).ambient_level);
    if asm == ASM_NA {
        let adaptive = adaptive.ok_or(MessageError::NotListed {
            what: "the device has not reported its adaptive ambient setting on this link yet",
        })?;
        out.push(adaptive.auto);
        out.push(adaptive.sensitivity);
    }
    Ok(out)
}

fn get_power_off(listing: PowerOffListing) -> Result<Vec<u8>, MessageError> {
    match listing {
        PowerOffListing::Wearing => Ok(vec![OP_GET_POWER_PARAM, SUB_AUTO_POWER_OFF]),
        PowerOffListing::Timer => Ok(vec![OP_GET_POWER_PARAM, SUB_POWER_OFF_TIMER]),
        PowerOffListing::NotListed => Err(MessageError::NotListed { what: NO_POWER_OFF }),
    }
}

fn set_power_off(
    listing: PowerOffListing,
    setting: AutoPowerOff,
    caps: &SonyCaps,
) -> Result<Vec<u8>, MessageError> {
    match listing {
        PowerOffListing::Wearing => {
            let (state, time) = auto_power_off_bytes(setting, caps.auto_power_off_by_time)?;
            Ok(vec![OP_SET_POWER_PARAM, SUB_AUTO_POWER_OFF, state, time])
        }
        PowerOffListing::Timer => not_ported(POWER_OFF_TIMER_READ_ONLY),
        PowerOffListing::NotListed => Err(MessageError::NotListed { what: NO_POWER_OFF }),
    }
}

// `28 05 current last`: byte 2 is the element the device switches to, byte 3 the timer last
// picked (mos9527@6d6296ad ProtocolV2T1.hpp:7789-7799). The pairs are Gadgetbridge's
// (a0948ee1 prefs/AutomaticPowerOff.java:28-33, sent by SonyProtocolImplV2.java:250-259): off
// `11 00`, when taken off `10 00`, a timer `t t`. Upstream BudsLink (`setAutomaticPowerOff` :920)
// sends a timer as `10 t`, which both sources read as "when taken off" (`docs/upstream-sync.md`).
// The two refusals are the settings the model's kind cannot express (as v1's
// `auto_power_off_bytes`).
fn auto_power_off_bytes(setting: AutoPowerOff, by_time: bool) -> Result<(u8, u8), MessageError> {
    match setting {
        AutoPowerOff::Off => Ok((APO_DISABLE, 0x00)),
        AutoPowerOff::WhenTakenOff if by_time => Err(MessageError::NotOnModel {
            what: "auto power off when taken off",
        }),
        AutoPowerOff::WhenTakenOff => Ok((APO_WHEN_TAKEN_OFF, 0x00)),
        AutoPowerOff::After(_) if !by_time => Err(MessageError::NotOnModel {
            what: "timed auto power off",
        }),
        AutoPowerOff::After(time @ (PowerOffTime::Min15 | PowerOffTime::Unknown(_))) => {
            Err(MessageError::OutOfRange {
                what: "auto power off time",
                raw: time.code(),
            })
        }
        AutoPowerOff::After(time) => Ok((time.code(), time.code())),
    }
}

/// Interprets the raw bytes of a v2 automatic-power-off reply for a model, with or without timed
/// power off.
///
/// Byte 2 (`state`) is the current element: `11` off, `10` when taken off, `00..=03` a timer
/// (5 min, 30 min, 1 h, 3 h). Byte 3 is only the timer last picked, which the device keeps while
/// another element is current; it is not shown, so it is not read (mos9527
/// `HeadphonesV2T1.cpp:471-477` reads byte 2 alone).
///
/// # Errors
/// [`MessageError::OutOfRange`] for an element the model's kind cannot show: a timer on a model
/// without timers, or a code no source names for it.
pub fn auto_power_off_from(
    state: u8,
    _last_selected: u8,
    by_time: bool,
) -> Result<AutoPowerOff, MessageError> {
    match state {
        APO_DISABLE => Ok(AutoPowerOff::Off),
        // On both kinds: the type is that of a device with wearing detection.
        APO_WHEN_TAKEN_OFF => Ok(AutoPowerOff::WhenTakenOff),
        0..=APO_MAX_TIME if by_time => Ok(AutoPowerOff::After(PowerOffTime::from_code(state))),
        raw if by_time && raw > APO_MAX_TIME && raw < APO_WHEN_TAKEN_OFF => {
            Err(MessageError::OutOfRange {
                what: "auto power off time",
                raw,
            })
        }
        raw => Err(MessageError::OutOfRange {
            what: "auto power off state",
            raw,
        }),
    }
}

/// The setting a reply of the timer type (`27 04`) reports, from its byte 2: `11` off, `00..=03`
/// as in [`auto_power_off_from`] and `04` 15 minutes (mos9527 `AutoPowerOffElements`,
/// `ProtocolV2T1.hpp` L280-288, 6d6296a). It has no "when taken off". Byte 3 is the timer last
/// picked, as there.
///
/// # Errors
/// [`MessageError::OutOfRange`] for any other element.
pub fn power_off_timer_from(state: u8) -> Result<AutoPowerOff, MessageError> {
    match PowerOffTime::from_code(state) {
        PowerOffTime::Unknown(APO_DISABLE) => Ok(AutoPowerOff::Off),
        PowerOffTime::Unknown(raw) => Err(MessageError::OutOfRange {
            what: "auto power off time",
            raw,
        }),
        time @ (PowerOffTime::Min5
        | PowerOffTime::Min15
        | PowerOffTime::Min30
        | PowerOffTime::Hour1
        | PowerOffTime::Hour3) => Ok(AutoPowerOff::After(time)),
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
        | Request::SetTenBands(_)
        | Request::SetTenBandPreset(_)
        | Request::SpeakToChat
        | Request::SetSpeakToChat(_)
        | Request::SpeakToChatConfig
        | Request::SetSpeakToChatConfig { .. }
        | Request::PauseWhenTakenOff
        | Request::SetPauseWhenTakenOff(_)
        | Request::AutoPowerOff
        | Request::SetAutoPowerOff(_)
        | Request::Dsee
        | Request::SetDsee(_)
        | Request::TouchFunctions
        | Request::TouchChoices
        | Request::SetTouchFunctions { .. }
        | Request::NcCycle
        | Request::SetNcCycle(_)
        | Request::Listed(_)
        | Request::SetListed(_, _)
        | Request::GeneralName(_)
        | Request::ListedAvailable(_) => MessageType::Command1,
    }
}

/// Decodes one command payload of the given type on protocol v2. Opcodes no task handles yet
/// decode to [`Message::Unknown`]. So do `67`/`69` for the ambient-sound button (`payload[1]` is
/// `0x30`) and when the device listed no ambient-sound type, since such a reply cannot be read.
///
/// # Errors
/// [`MessageError`] when the payload is empty, has the wrong length, or holds a value outside
/// its valid range. Nothing is clamped or replaced.
pub fn decode(
    kind: MessageType,
    payload: &[u8],
    context: &Context,
) -> Result<Message, MessageError> {
    let Some((&opcode, _)) = payload.split_first() else {
        return Err(MessageError::Empty);
    };
    if let Some(own) = context.own.decode(kind, payload) {
        return own;
    }
    match kind {
        MessageType::Command1 => match opcode {
            OP_RET_PROTOCOL_INFO => decode_protocol_info(payload),
            OP_RET_DEVICE_INFO => decode_device_info(payload),
            OP_RET_SUPPORT => decode_support(payload).map(Message::SupportFunctions),
            OP_RET_BATTERY => decode_battery(payload, false),
            OP_NTFY_BATTERY => decode_battery(payload, true),
            OP_RET_NC_ASM => decode_nc_asm(payload, context, false),
            OP_NTFY_NC_ASM => decode_nc_asm(payload, context, true),
            OP_RET_EQ if context.ten_bands => ten_band::decode(payload, false),
            OP_NTFY_EQ if context.ten_bands => ten_band::decode(payload, true),
            OP_RET_EQ => decode_eq(payload, false),
            OP_NTFY_EQ => decode_eq(payload, true),
            OP_RET_SYSTEM_PARAM => decode_system_param(payload, false),
            OP_NTFY_SYSTEM_PARAM => decode_system_param(payload, true),
            OP_RET_SYSTEM_EXT_PARAM => decode_speak_to_chat_config(payload, false),
            OP_NTFY_SYSTEM_EXT_PARAM => decode_speak_to_chat_config(payload, true),
            OP_RET_POWER_PARAM => decode_auto_power_off(payload, context, false),
            OP_NTFY_POWER_PARAM => decode_auto_power_off(payload, context, true),
            OP_RET_AUDIO_PARAM => decode_audio_param(payload, false),
            OP_NTFY_AUDIO_PARAM => decode_audio_param(payload, true),
            _ if touch_choices::is_choices(payload) => touch_choices::decode(payload),
            other => Ok(unknown(other, payload)),
        },
        MessageType::Command2 => match opcode {
            OP_RET_SUPPORT => decode_support(payload).map(Message::SupportFunctions2),
            OP_RET_VOICE => decode_voice_notifications(payload, context, false),
            OP_NTFY_VOICE => decode_voice_notifications(payload, context, true),
            OP_RET_PERI_PARAM => decode_paired_hosts(payload, false),
            OP_NTFY_PERI_PARAM => decode_paired_hosts(payload, true),
            other => Ok(unknown(other, payload)),
        },
        MessageType::Ack | MessageType::Unknown(_) => Ok(unknown(opcode, payload)),
    }
}

// `_parseVoiceNotifications` :798: `47 03 d [x]`, length 3 or 4; `d` is the "disable" flag
// (booleanFromByte). Sub-type 01 is the same on a device whose list names it, on a model two sources
// agree on (docs/sony-id-audit.md). Sub-type 20 (volume) and any other sub-type are not ported: `Unknown`.
fn decode_voice_notifications(
    payload: &[u8],
    context: &Context,
    pushed: bool,
) -> Result<Message, MessageError> {
    if payload.get(1) == Some(&SUB_VOICE_GUIDANCE) && context.voice != VoiceListing::Listed {
        return Ok(unknown(payload.first().copied().unwrap_or(0), payload));
    }
    match payload {
        [_, SUB_VOICE_NOTIFICATIONS | SUB_VOICE_GUIDANCE, disable]
        | [_, SUB_VOICE_NOTIFICATIONS | SUB_VOICE_GUIDANCE, disable, _] => {
            Ok(Message::VoiceNotifications {
                enabled: !bool_byte(*disable, "voice notifications")?,
                pushed,
            })
        }
        [_, SUB_VOICE_NOTIFICATIONS | SUB_VOICE_GUIDANCE, ..] => Err(too_short(payload)),
        _ => Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
    }
}

// `_parseDeviceList` :1019-1064: `37 (00|02) n {addr17 conn b b b nameLen name}*n pb`, ending
// exactly one byte after the last host (:1060). Sub-type 01 is the source switch
// (`_parseSourceSwitchFixed`, :1253-1255), not ported: `Unknown`. Upstream's `playbackMac`
// (:1054) is the last host whose `conn` equals `pb`, also a disconnected host when `pb` is 0.
// Deliberate deviation: `playing` needs `conn != 0`, so a disconnected host is never shown as
// playing (rule A1).
// The three `b` bytes are the class of device. Upstream skips them in both layouts; only sub-type
// 02 has them (mos9527 `ProtocolV2T2.hpp` L1639-1660 and L4808-4836, 6d6296a, corrected there in
// e9b5a66; also reported on BudsLink issue 158).
fn decode_paired_hosts(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let skipped = match payload.get(1) {
        Some(&HOSTS_CLASSIC_BT) => 0,
        Some(&HOSTS_CLASS_OF_DEVICE) => HOST_SKIPPED,
        Some(_) => return Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
        None => return Err(too_short(payload)),
    };
    if payload.len() < 4 {
        return Err(too_short(payload));
    }
    let count = payload.get(2).copied().map_or(0, usize::from);
    let mut offset = 3usize;
    let mut hosts = Vec::new();
    let mut conns = Vec::new();
    for _ in 0..count {
        let address_end = offset.saturating_add(HOST_ADDRESS_LEN);
        let mut address = [0u8; HOST_ADDRESS_LEN];
        match payload.get(offset..address_end) {
            Some(bytes) => address.copy_from_slice(bytes),
            None => return Err(too_short(payload)),
        }
        let len_at = address_end.saturating_add(1).saturating_add(skipped);
        let (Some(&conn), Some(&name_len)) = (payload.get(address_end), payload.get(len_at)) else {
            return Err(too_short(payload));
        };
        let name_start = len_at.saturating_add(1);
        let name_end = name_start.saturating_add(usize::from(name_len));
        let Some(name_bytes) = payload.get(name_start..name_end) else {
            return Err(too_short(payload));
        };
        let name = std::str::from_utf8(name_bytes)
            .map_err(|_| MessageError::BadUtf8)?
            .to_owned();
        hosts.push(PairedHostRaw {
            address,
            name,
            connected: conn != 0,
            playing: false,
        });
        conns.push(conn);
        offset = name_end;
    }
    let Some(&play_byte) = payload.get(offset) else {
        return Err(too_short(payload));
    };
    if payload.len() != offset.saturating_add(1) {
        return Err(too_short(payload));
    }
    let playing = if play_byte == 0 {
        None
    } else {
        conns.iter().rposition(|conn| *conn == play_byte)
    };
    if let Some(host) = playing.and_then(|index| hosts.get_mut(index)) {
        host.playing = true;
    }
    Ok(Message::PairedHosts { hosts, pushed })
}

fn unknown(opcode: u8, payload: &[u8]) -> Message {
    Message::Unknown {
        opcode,
        len: payload.len(),
    }
}

// `handleMessageType1` :1179-1191: `F7`/`F9` carry pause (01), the touch sensor functions (03)
// and speak-to-chat (0C); any other sub-type is dropped upstream and `Unknown` here.
fn decode_system_param(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    match payload.get(1).copied() {
        // `_parsePauseWhenTakenOff` :864: length 3, payload[2] is the "disabled" flag.
        Some(SUB_PAUSE) => match payload {
            [_, _, disabled] => Ok(Message::PauseWhenTakenOff {
                enabled: !bool_byte(*disabled, "pause when taken off")?,
                pushed,
            }),
            _ => Err(too_short(payload)),
        },
        // `_parseButtonModesLeftRight` :699: `F7 03 02 left right`. Upstream drops a reply whose
        // count is not 2 or whose bytes are outside `ButtonModes`; we return an error for the
        // shape (rule A8) and keep an unnamed byte (rule A9).
        Some(SUB_TOUCH_FUNCTIONS | SUB_TOUCH_LIMITED) => match payload {
            [_, _, TOUCH_SIDES, left, right] => Ok(Message::TouchFunctions {
                left: TouchFunction::from_code(*left),
                right: TouchFunction::from_code(*right),
                pushed,
            }),
            [_, _, count, ..] if *count != TOUCH_SIDES => Err(MessageError::OutOfRange {
                what: "touch sensor count",
                raw: *count,
            }),
            _ => Err(too_short(payload)),
        },
        // `_parseSpeakToChatEnable` :462: length 4, payload[2] is the "disable" flag.
        Some(SUB_SPEAK_TO_CHAT) => match payload {
            [_, _, disable, _] => Ok(Message::SpeakToChat {
                enabled: !bool_byte(*disable, "speak-to-chat")?,
                pushed,
            }),
            _ => Err(too_short(payload)),
        },
        Some(_) => Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
        None => Err(too_short(payload)),
    }
}

// `_parseSpeakToChatConfig` :495: `FB 0C sens timeout`. Only sub-type 0C is handled (:1195).
fn decode_speak_to_chat_config(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    match payload {
        [_, SUB_SPEAK_TO_CHAT, sens, timeout] => Ok(Message::SpeakToChatConfig {
            config: SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::from_code(*sens),
                timeout: Speak2ChatTimeout::from_code(*timeout),
            },
            focus_on_voice: None,
            pushed,
        }),
        [_, SUB_SPEAK_TO_CHAT, ..] => Err(too_short(payload)),
        _ => Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
    }
}

// `_parseAutomaticPowerOff` :896: `27 05 state time`. Upstream ignores any other sub-type (:897).
// The raw bytes are kept; [`auto_power_off_from`] or [`power_off_timer_from`] reads them. Only the
// type the device listed is ours: the other one is another setting.
fn decode_auto_power_off(
    payload: &[u8],
    context: &Context,
    pushed: bool,
) -> Result<Message, MessageError> {
    let ours = match context.power_off {
        PowerOffListing::Wearing | PowerOffListing::NotListed => SUB_AUTO_POWER_OFF,
        PowerOffListing::Timer => SUB_POWER_OFF_TIMER,
    };
    match payload {
        [_, sub, state, time] if *sub == ours => Ok(Message::AutoPowerOff {
            state: *state,
            time: *time,
            pushed,
        }),
        [_, sub, ..] if *sub == ours => Err(too_short(payload)),
        _ => Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
    }
}

// `handleMessageType1` :1207-1219: `E7`/`E9` carry DSEE (01), BGM mode (03) and cinema mode
// (04, `_parseCinemaMode`); the last two are not ported, so `Unknown`.
// `_parseAudioUpsampling` :666: length 3.
fn decode_audio_param(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    match payload {
        [_, SUB_DSEE, value] => Ok(Message::Dsee {
            enabled: bool_byte(*value, "dsee")?,
            pushed,
        }),
        [_, SUB_DSEE, ..] => Err(too_short(payload)),
        _ => Ok(unknown(payload.first().copied().unwrap_or(0), payload)),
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

// `_parseAmbientSoundControl` :343-411. Reply lengths by type: 6 (no NC), 7, 8 (wind), 9 (NA).
// Upstream drops a reply whose type differs from the device's (:349-353), leaves the mode unset
// for an unknown wind sub byte, and replaces a level above 20 with 10; we return errors instead.
// A reply while the device listed no type cannot be read, so it stays visible as `Unknown`.
// `_parseAmbientSoundButton` :735: payload[2] is the cycle; mos9527's message is three bytes. A
// byte outside the table is kept (rule A9); upstream drops it.
fn decode_nc_cycle(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    match payload {
        [_, _, code] => Ok(Message::NcCycle {
            cycle: NcCycle::from_code(*code),
            pushed,
        }),
        _ => Err(too_short(payload)),
    }
}

/// The listening mode the bytes of a noise control message of type `asm` say.
fn listening_mode(
    asm: u8,
    on: u8,
    amb: u8,
    sub: Option<u8>,
) -> Result<ListeningMode, MessageError> {
    let ambient_or_nc = if amb == 0x00 {
        ListeningMode::NoiseCancelling
    } else {
        ListeningMode::Ambient
    };
    let mode = if on == 0x00 {
        ListeningMode::Off
    } else if matches!(asm, ASM_ON_OFF | ASM_SEAMLESS) {
        ListeningMode::Ambient
    } else if asm == ASM_WIND {
        match sub {
            Some(0x03 | 0x05) => ListeningMode::Wind,
            Some(0x02) => ambient_or_nc,
            Some(sub) => {
                return Err(MessageError::UnknownMode {
                    m0: on,
                    m1: amb,
                    m2: sub,
                });
            }
            // The wind type is read from eight bytes, `sub` among them, so this does not happen.
            None => {
                return Err(MessageError::OutOfRange {
                    what: "noise-control type",
                    raw: asm,
                });
            }
        }
    } else if asm == ASM_DUAL_SINGLE {
        // `sub` says how the noise cancelling works. Ambient sound does not use it. Only "on, both
        // microphones" is plainly noise cancelling: the device's owner did not decode the byte and
        // takes it for the wind noise reduction switch, so any other value is not guessed.
        match (ambient_or_nc, sub) {
            (ListeningMode::NoiseCancelling, Some(sub)) if sub != NC_ON_DUAL => {
                return Err(MessageError::UnknownMode {
                    m0: on,
                    m1: amb,
                    m2: sub,
                });
            }
            (mode, _) => mode,
        }
    } else {
        ambient_or_nc
    };
    Ok(mode)
}

fn decode_nc_asm(payload: &[u8], context: &Context, pushed: bool) -> Result<Message, MessageError> {
    let Some(&kind) = payload.get(1) else {
        return Err(too_short(payload));
    };
    if kind == NC_BUTTON {
        return decode_nc_cycle(payload, pushed);
    }
    let Some(asm) = context.asm_type else {
        return Ok(unknown(payload.first().copied().unwrap_or(0), payload));
    };
    if kind != asm {
        return Err(MessageError::OutOfRange {
            what: "noise-control type",
            raw: kind,
        });
    }
    let expected = match asm {
        ASM_ON_OFF | ASM_SEAMLESS => 6,
        ASM_WIND | ASM_DUAL_SINGLE => 8,
        ASM_NA => 9,
        _ => 7,
    };
    if payload.len() != expected {
        return Err(too_short(payload));
    }
    // Voice is the byte before the level; the level is last, except on the NA type, which ends
    // with the auto and sensitivity bytes. `sub` exists only on the wind type.
    let (on, amb, sub, voice, level) = match payload {
        [_, _, _, on, voice, level] => (*on, 0x00, None, *voice, *level),
        [_, _, _, on, amb, voice, level] => (*on, *amb, None, *voice, *level),
        [_, _, _, on, amb, voice, level, auto, _] => {
            bool_byte(*auto, "auto ambient")?;
            (*on, *amb, None, *voice, *level)
        }
        [_, _, _, on, amb, sub, voice, level] => (*on, *amb, Some(*sub), *voice, *level),
        _ => return Err(too_short(payload)),
    };
    let mode = listening_mode(asm, on, amb, sub)?;
    let focus_on_voice = bool_byte(voice, "focus on voice")?;
    if level > MAX_AMBIENT_LEVEL {
        return Err(MessageError::OutOfRange {
            what: "ambient level",
            raw: level,
        });
    }
    Ok(Message::NcAsm {
        setting: NcAsmSetting {
            mode,
            focus_on_voice,
            ambient_level: level,
        },
        pushed,
    })
}

#[cfg(test)]
mod dual_single_tests;
#[cfg(test)]
mod opened_tests;
#[cfg(test)]
mod touch_tests;

#[cfg(test)]
mod ten_band_tests;

#[cfg(test)]
mod tests {
    use dc_core::{Battery, Part, Percent};
    use proptest::prelude::*;

    use super::super::frame::MessageType;
    use super::super::v1::{
        AutoPowerOff, BatteryKind, EqPreset, ListeningMode, Message, MessageError, NcAsmSetting,
        PowerOffTime, Request, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
    };
    use super::{
        Context, PowerOffListing, as_sent, auto_power_off_from, decode, message_type, payload,
        power_off_timer_from,
    };
    use crate::model::SonyCaps;

    // `sonySocketV2.js` is at commit c7d169b throughout; line numbers are in that file.

    // Rule E1: an invariant, not an expected value, so no provenance is needed. Whatever bytes a
    // device sends, in any kind and under any support list, decoding returns a result and never
    // panics. The first byte is biased towards the opcodes the decoder knows.
    proptest! {
        #[test]
        fn decode_never_panics(
            kind in any::<u8>(),
            opcode in prop_oneof![
                any::<u8>(),
                proptest::sample::select(vec![
                    0x01u8, 0x05, 0x07, 0x23, 0x25, 0x27, 0x29, 0x37, 0x39, 0x47, 0x49, 0x57,
                    0x59, 0x67, 0x69, 0xE7, 0xE9, 0xF7, 0xF9, 0xFB, 0xFD,
                ]),
            ],
            rest in proptest::collection::vec(any::<u8>(), 0..64),
            support in proptest::collection::vec(any::<u8>(), 0..24),
        ) {
            let mut payload = vec![opcode];
            payload.extend_from_slice(&rest);
            let context = Context::from_support(&support);
            let _ = decode(MessageType::from_byte(kind), &payload, &context);
            let _ = decode(MessageType::Command1, &payload, &Context::default());
            let _ = decode(MessageType::Command2, &payload, &context);
        }
    }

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
    // ASM order :1421-1430: 0x6D, 0x6B, 0x68, 0x67, 0x66, else unset. [sonySocketV2.js +
    // sonyConfig.js, c7d169b]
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

    // provenance: derived-upstream, mos9527 `HeadphonesV2.cpp` L130-157 (6d6296a): classic (00)
    // when the T2 list holds 0x30 and neither 0x32 nor 0x33, else class of device (02). In T1,
    // 0x30 is FW_UPDATE_TANDEM (`ProtocolV2.hpp` L134) and picks nothing.
    #[test]
    fn context_connection_type_reads_the_t2_list() {
        let after = |t1: &[u8], t2: &[u8]| {
            let mut context = Context::from_support(t1);
            context.learn_t2(t2);
            context.connection_type
        };
        assert_eq!(after(&[], &[0x30]), 0x00);
        assert_eq!(after(&[], &[0x32]), 0x02);
        assert_eq!(after(&[], &[0x33]), 0x02);
        assert_eq!(after(&[], &[0x30, 0x32]), 0x02);
        assert_eq!(after(&[], &[]), 0x02);
        assert_eq!(after(&[0x30], &[]), 0x02);
        assert_eq!(Context::from_support(&[0x30]).connection_type, 0x02);
    }

    // derived-upstream: `_parseProtocolInfo` :97-118 reads payload[1..5] as one big-endian u32
    // and splits it into major (high 16) and minor (low 16); it ignores shorter payloads.
    // [sonySocketV2.js, c7d169b]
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
    // handler of the COMMAND_2 reply (`PTV2T2.CONNECT_RET_SUPPORT_FUNCTION`, call at :1237).
    // [sonySocketV2.js, c7d169b]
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
    // 0x25 is `POWER_NTFY_STATUS`, 0x23 `POWER_RET_STATUS` (sonyConfig.js :318-357).
    // [sonySocketV2.js + sonyConfig.js, c7d169b]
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
    // into "discharging" (:293-298); we report it as unknown (rule A1). [sonySocketV2.js +
    // sonyConfig.js, c7d169b]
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
    // level above 100 is impossible for a real device, so we reject rather than clamp (rule A8).
    // [sonySocketV2.js, c7d169b]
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
            Err(MessageError::NotListed {
                what: "the device lists no battery function for this part"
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
    // Command-2 `07` is the T2 support list (:1235-1237). [sonySocketV2.js, c7d169b]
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

    fn ctx_asm(asm: u8) -> Context {
        Context {
            asm_type: Some(asm),
            ..Context::default()
        }
    }

    fn nc(mode: ListeningMode, voice: bool, level: u8) -> NcAsmSetting {
        NcAsmSetting {
            mode,
            focus_on_voice: voice,
            ambient_level: level,
        }
    }

    fn decode_nc(asm: u8, bytes: &[u8]) -> Result<Message, MessageError> {
        decode(MessageType::Command1, bytes, &ctx_asm(asm))
    }

    // derived-upstream: `_getAmbientSoundControl` :334 sends `[NCASM_GET_PARAM (66), asmType]`
    // with the type from the support list (:1421-1430); without a type nothing is sent.
    // [sonySocketV2.js, c7d169b]
    #[test]
    fn nc_get_uses_context_asm() {
        let caps = SonyCaps::NONE;
        // The type inside the request is ignored on v2.
        let req = Request::NcAsm { asm_type: 0x02 };
        assert_eq!(
            payload(&req, &caps, &ctx_asm(0x17)).unwrap(),
            vec![0x66, 0x17]
        );
        assert_eq!(
            payload(&req, &caps, &Context::default()),
            Err(MessageError::NotListed {
                what: "the device lists no noise-control function"
            })
        );
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 for the dual type (0x17): payload
    // `67 t 01 on amb voice level`; `on` 00 is off (:365), else `amb` 00 is ANC_ON (:380), voice is
    // payload[len-2] and the level payload[len-1] (:388-392). `NCASM_RET_PARAM` 67 / `NTFY` 69
    // (sonyConfig.js :341-344). [sonySocketV2.js + sonyConfig.js, c7d169b, computed by hand from
    // the algorithm]
    #[test]
    fn nc_decode_dual_type() {
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x01, 0x00, 0x00, 0x00]).unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::NoiseCancelling, false, 0),
                pushed: false
            }
        );
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x01, 0x01, 0x01, 0x0c]).unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::Ambient, true, 12),
                pushed: false
            }
        );
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x00, 0x00, 0x00, 0x05]).unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::Off, false, 5),
                pushed: false
            }
        );
        assert!(matches!(
            decode_nc(0x17, &[0x69, 0x17, 0x01, 0x01, 0x01, 0x01, 0x0c]),
            Ok(Message::NcAsm { pushed: true, .. })
        ));
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 for the wind type (0x15): sub byte
    // payload[5] 03 or 05 is WIND, 02 is ANC_ON/AMBIENT by payload[4] (:368-376). Upstream leaves
    // the mode unset for any other sub; we return `UnknownMode` (project rule A1).
    // [sonySocketV2.js, c7d169b, computed by hand from the algorithm]
    #[test]
    fn nc_decode_wind_type() {
        let wind = Message::NcAsm {
            setting: nc(ListeningMode::Wind, false, 0),
            pushed: false,
        };
        assert_eq!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x00, 0x03, 0x00, 0x00]).unwrap(),
            wind
        );
        assert_eq!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x00, 0x05, 0x00, 0x00]).unwrap(),
            wind
        );
        assert_eq!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x00, 0x02, 0x00, 0x00]).unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::NoiseCancelling, false, 0),
                pushed: false
            }
        );
        assert_eq!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x01, 0x02, 0x01, 0x0a]).unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::Ambient, true, 10),
                pushed: false
            }
        );
        assert_eq!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x01, 0x04, 0x00, 0x00]),
            Err(MessageError::UnknownMode {
                m0: 0x01,
                m1: 0x01,
                m2: 0x04
            })
        );
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411: the no-NC types (ASM_ON_OFF 0x21,
    // ASM_SEAMLESS 0x22, sonyConfig.js :103-104) read as AMBIENT whenever `on` is set (:377-378).
    // [sonySocketV2.js + sonyConfig.js, c7d169b, computed by hand from the algorithm]
    #[test]
    fn nc_decode_no_nc_type() {
        for asm in [0x21, 0x22] {
            assert_eq!(
                decode_nc(asm, &[0x67, asm, 0x01, 0x01, 0x00, 0x08]).unwrap(),
                Message::NcAsm {
                    setting: nc(ListeningMode::Ambient, false, 8),
                    pushed: false
                }
            );
        }
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 for the NA type (0x19): two extra
    // trailing bytes (auto, sensitivity), voice at payload[len-4] and level at payload[len-3]
    // (:388-392). The auto/sensitivity bytes are not carried by `NcAsmSetting`.
    // [sonySocketV2.js, c7d169b, computed by hand from the algorithm]
    #[test]
    fn nc_decode_na_type() {
        assert_eq!(
            decode_nc(
                0x19,
                &[0x67, 0x19, 0x01, 0x01, 0x01, 0x00, 0x0a, 0x01, 0x00]
            )
            .unwrap(),
            Message::NcAsm {
                setting: nc(ListeningMode::Ambient, false, 10),
                pushed: false
            }
        );
    }

    // derived-upstream: `_parseAmbientSoundControl` :400-401 accepts the NA auto byte only as 00 or
    // 01 (upstream then keeps its default for anything else); we return an error instead (project
    // rule A8). [sonySocketV2.js, c7d169b]
    #[test]
    fn nc_na_auto_byte_must_be_a_bool() {
        assert_eq!(
            decode_nc(
                0x19,
                &[0x67, 0x19, 0x01, 0x01, 0x01, 0x00, 0x0a, 0x02, 0x00]
            ),
            Err(MessageError::OutOfRange {
                what: "auto ambient",
                raw: 0x02
            })
        );
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 drops a reply whose `payload[1]` is
    // not the device's ASM type (:349-353) and `handleMessageType1` :1170 sends `payload[1] ==
    // 0x30` to `_parseAmbientSoundButton` instead (:1168-1176). We return an error for the
    // mismatch (project rule A8). 0x30 is the noise control cycle (`touch_tests`): three bytes, so
    // this six-byte one is an error. [sonySocketV2.js, c7d169b]
    #[test]
    fn asm_type_mismatch_is_an_error() {
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x15, 0x01, 0x01, 0x00, 0x03, 0x00, 0x00]),
            Err(MessageError::OutOfRange {
                what: "noise-control type",
                raw: 0x15
            })
        );
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x30, 0x01, 0x01, 0x00, 0x00]),
            Err(MessageError::TooShort {
                opcode: 0x67,
                len: 6
            })
        );
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 reads voice and level from the end
    // of the payload and accepts any length from 6 to 9 (:344). The exact length per type (6 no
    // NC, 7, 8 wind, 9 NA) is our deviation (project rule A8): we return `TooShort` for any other
    // length. Re-check it against the first observed v2 capture. [sonySocketV2.js, c7d169b]
    #[test]
    fn nc_wrong_length_for_type_is_an_error() {
        assert!(matches!(
            decode_nc(0x15, &[0x67, 0x15, 0x01, 0x01, 0x00, 0x00, 0x00]),
            Err(MessageError::TooShort { len: 7, .. })
        ));
        assert!(matches!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00]),
            Err(MessageError::TooShort { len: 8, .. })
        ));
    }

    // derived-upstream: `_parseAmbientSoundControl` :343-411 replaces a level outside 0..=20 with
    // 10 (:393); we reject it instead of inventing a value (project rule A1).
    // [sonySocketV2.js, c7d169b]
    #[test]
    fn nc_level_above_20_is_an_error() {
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x01, 0x01, 0x00, 0x15]),
            Err(MessageError::OutOfRange {
                what: "ambient level",
                raw: 0x15
            })
        );
        assert_eq!(
            decode_nc(0x17, &[0x67, 0x17, 0x01, 0x01, 0x01, 0x02, 0x05]),
            Err(MessageError::OutOfRange {
                what: "focus on voice",
                raw: 0x02
            })
        );
    }

    // derived-upstream: `setAmbientSoundControl` :413-450 builds `[68, type, 01, on, amb?, sub?,
    // voice, max(1, level)]`: `amb` only when not a no-NC type (:436), `sub` (03 wind, else 02)
    // only on 0x15 (:439-440). [sonySocketV2.js, c7d169b, computed by hand from the algorithm]
    #[test]
    fn nc_set_payloads_match_upstream() {
        // Includes the type 0x21 bytes, which the wire guard keeps turned off.
        use super::build_unguarded as payload;
        let caps = SonyCaps::NONE;
        let set = |asm: u8, setting: NcAsmSetting| {
            payload(&Request::SetNcAsm(setting), &caps, &ctx_asm(asm)).unwrap()
        };
        assert_eq!(
            set(0x17, nc(ListeningMode::NoiseCancelling, false, 0)),
            vec![0x68, 0x17, 0x01, 0x01, 0x00, 0x00, 0x01]
        );
        assert_eq!(
            set(0x17, nc(ListeningMode::Ambient, true, 12)),
            vec![0x68, 0x17, 0x01, 0x01, 0x01, 0x01, 0x0c]
        );
        assert_eq!(
            set(0x15, nc(ListeningMode::Wind, false, 0)),
            vec![0x68, 0x15, 0x01, 0x01, 0x00, 0x03, 0x00, 0x01]
        );
        assert_eq!(
            set(0x15, nc(ListeningMode::Off, false, 3)),
            vec![0x68, 0x15, 0x01, 0x00, 0x00, 0x02, 0x00, 0x03]
        );
        assert_eq!(
            set(0x21, nc(ListeningMode::Ambient, false, 8)),
            vec![0x68, 0x21, 0x01, 0x01, 0x00, 0x08]
        );
    }

    // derived-upstream: `setAmbientSoundControl` :413-450 has no way to send NoiseCancelling on a
    // no-NC type (no `amb` byte, :436) or Wind off 0x15 (:439), and the NA type needs the
    // auto/sensitivity bytes (:445-448) that `NcAsmSetting` does not carry. We refuse each
    // (project rule A1); the level check is `Request::validate`. [sonySocketV2.js, c7d169b]
    #[test]
    fn nc_set_refusals() {
        let caps = SonyCaps::NONE;
        let try_set = |asm: u8, setting: NcAsmSetting| {
            payload(&Request::SetNcAsm(setting), &caps, &ctx_asm(asm))
        };
        assert_eq!(
            try_set(0x21, nc(ListeningMode::NoiseCancelling, false, 1)),
            Err(MessageError::NotOnModel {
                what: "noise cancelling"
            })
        );
        assert_eq!(
            try_set(0x17, nc(ListeningMode::Wind, false, 1)),
            Err(MessageError::NotOnModel {
                what: "wind noise reduction"
            })
        );
        for mode in [
            ListeningMode::NoiseCancelling,
            ListeningMode::Ambient,
            ListeningMode::Wind,
            ListeningMode::Off,
        ] {
            assert!(matches!(
                try_set(0x19, nc(mode, false, 5)),
                Err(MessageError::NotPorted { .. })
            ));
        }
        assert_eq!(
            try_set(0x17, nc(ListeningMode::Ambient, false, 21)),
            Err(MessageError::OutOfRange {
                what: "ambient level",
                raw: 21
            })
        );
        assert_eq!(
            payload(
                &Request::SetNcAsm(nc(ListeningMode::Off, false, 1)),
                &caps,
                &Context::default()
            ),
            Err(MessageError::NotListed {
                what: "the device lists no noise-control function"
            })
        );
    }

    // derived-upstream: `setAmbientSoundControl` :413-450 pushes `Math.max(1, level)` for every
    // mode (:443); `as_sent` is the setting as it goes on the wire. [sonySocketV2.js, c7d169b]
    #[test]
    fn as_sent_raises_level_to_one_in_every_mode() {
        for mode in [
            ListeningMode::NoiseCancelling,
            ListeningMode::Ambient,
            ListeningMode::Wind,
            ListeningMode::Off,
        ] {
            assert_eq!(as_sent(nc(mode, true, 0)), nc(mode, true, 1));
            assert_eq!(as_sent(nc(mode, false, 7)), nc(mode, false, 7));
        }
    }

    fn cmd1(bytes: &[u8]) -> Result<Message, MessageError> {
        decode(MessageType::Command1, bytes, &Context::default())
    }

    /// Of a device that lists automatic power off with wearing detection (T1 0x25), as a real
    /// WF-1000XM5 does (mos9527 tests/WF-1000XM5-6.1.0, 6d6296a).
    fn send(request: &Request, caps: &SonyCaps) -> Result<Vec<u8>, MessageError> {
        let context = Context {
            power_off: PowerOffListing::Wearing,
            ..Context::default()
        };
        payload(request, caps, &context)
    }

    /// Builds without the production guard: the upstream byte checks test the builder, and the
    /// guard tests (`guard::tests`) prove the public `payload` refuses these.
    fn send_raw(request: &Request, caps: &SonyCaps) -> Result<Vec<u8>, MessageError> {
        super::build_unguarded(request, caps, &Context::default())
    }

    #[test]
    fn disabled_requests_are_refused_by_the_public_builder() {
        let caps = SonyCaps::NONE;
        for request in [
            Request::VoiceNotifications,
            Request::SetVoiceNotifications(true),
        ] {
            assert!(
                matches!(send(&request, &caps), Err(MessageError::Disabled { .. })),
                "{request:?}"
            );
        }
    }

    // provenance: derived-doc, mos9527/SonyHeadphonesClient@6d6296ad ProtocolV2.hpp:122-123 (T1
    // function 24 `AUTO_POWER_OFF`, 25 `AUTO_POWER_OFF_WITH_WEARING_DETECTION`), ProtocolV2T1.hpp
    // :1330-1331 (inquiry types 04 and 05), HeadphonesV2.cpp:260-269 (each asked only when
    // listed); docs/device-support/WF-C700N.md: a real WF-C700N (2.0.5 and 2.0.7) lists 24 alone
    // and answered. No second source has `28 04`, so it is never built.
    #[test]
    fn the_listed_function_decides_the_power_off_type() {
        let ask =
            |list: &[u8], request| payload(&request, &timed_caps(), &Context::from_support(list));
        assert_eq!(ask(&[0x24], Request::AutoPowerOff), Ok(vec![0x26, 0x04]));
        assert_eq!(ask(&[0x25], Request::AutoPowerOff), Ok(vec![0x26, 0x05]));
        assert_eq!(
            ask(&[0x24, 0x25], Request::AutoPowerOff),
            Ok(vec![0x26, 0x05])
        );
        let unlisted = Err(MessageError::NotListed {
            what: super::NO_POWER_OFF,
        });
        assert_eq!(ask(&[0x23], Request::AutoPowerOff), unlisted);
        for setting in [AutoPowerOff::Off, AutoPowerOff::After(PowerOffTime::Min30)] {
            assert_eq!(
                ask(&[0x24], Request::SetAutoPowerOff(setting)),
                Err(MessageError::NotPorted {
                    what: super::POWER_OFF_TIMER_READ_ONLY
                })
            );
            assert_eq!(ask(&[], Request::SetAutoPowerOff(setting)), unlisted);
        }
    }

    // provenance: as above; the elements are ProtocolV2T1.hpp:280-288 (`AutoPowerOffElements`: 00
    // 5 min, 01 30 min, 02 60 min, 03 180 min, 04 15 min, 11 disable), byte 2 the current one
    // (:7048-7052).
    #[test]
    fn a_timer_reply_is_read_by_its_own_elements() {
        let timer = Context::from_support(&[0x24]);
        assert_eq!(
            decode(MessageType::Command1, &[0x27, 0x04, 0x04, 0x04], &timer),
            Ok(Message::AutoPowerOff {
                state: 0x04,
                time: 0x04,
                pushed: false
            })
        );
        // The other type is not this device's setting, and neither is 04 on a device with 05.
        for (list, sub) in [([0x24], 0x05), ([0x25], 0x04)] {
            assert_eq!(
                decode(
                    MessageType::Command1,
                    &[0x29, sub, 0x11, 0x00],
                    &Context::from_support(&list)
                ),
                Ok(Message::Unknown {
                    opcode: 0x29,
                    len: 4
                })
            );
        }
        for (code, time) in [
            (0x00, PowerOffTime::Min5),
            (0x01, PowerOffTime::Min30),
            (0x02, PowerOffTime::Hour1),
            (0x03, PowerOffTime::Hour3),
            (0x04, PowerOffTime::Min15),
        ] {
            assert_eq!(power_off_timer_from(code), Ok(AutoPowerOff::After(time)));
        }
        assert_eq!(power_off_timer_from(0x11), Ok(AutoPowerOff::Off));
        for raw in [0x05, 0x10, 0x12] {
            assert_eq!(
                power_off_timer_from(raw),
                Err(MessageError::OutOfRange {
                    what: "auto power off time",
                    raw
                })
            );
        }
    }

    // provenance: no source sends the 15 minutes of mos9527 (04) to a headset in a capture we
    // have, so it is only read.
    #[test]
    fn fifteen_minutes_is_never_sent() {
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Min15)),
                &timed_caps()
            ),
            Err(MessageError::OutOfRange {
                what: "power off time",
                raw: 0x04
            })
        );
    }

    fn timed_caps() -> SonyCaps {
        SonyCaps {
            auto_power_off_by_time: true,
            ..SonyCaps::NONE
        }
    }

    // derived-upstream: `_getSpeakToChatEnabled` :452 sends `[F6, 0C]`; `_parseSpeakToChatEnable`
    // :462 needs length 4 and reads payload[2] as the "disable" flag (`!disable` is enabled);
    // `setSpeakToChatEnabled` :475 sends `[F8, 0C, on ? 00 : 01, 01]`. Opcodes F6/F7/F8/F9 are
    // `PayloadTypeV2T1` SYSTEM_* (sonyConfig.js :349-352); the dispatcher is `handleMessageType1`
    // :1131-1231 (sub-type 0C at :1187). [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn speak_to_chat_roundtrip() {
        let caps = SonyCaps::NONE;
        assert_eq!(
            send(&Request::SpeakToChat, &caps).unwrap(),
            vec![0xf6, 0x0c]
        );
        assert_eq!(
            send(&Request::SetSpeakToChat(true), &caps).unwrap(),
            vec![0xf8, 0x0c, 0x00, 0x01]
        );
        assert_eq!(
            send(&Request::SetSpeakToChat(false), &caps).unwrap(),
            vec![0xf8, 0x0c, 0x01, 0x01]
        );
        assert_eq!(
            cmd1(&[0xf7, 0x0c, 0x01, 0x01]).unwrap(),
            Message::SpeakToChat {
                enabled: false,
                pushed: false
            }
        );
        assert_eq!(
            cmd1(&[0xf9, 0x0c, 0x00, 0x01]).unwrap(),
            Message::SpeakToChat {
                enabled: true,
                pushed: true
            }
        );
    }

    // derived-upstream: `_getSpeakToChatConfig` :485 sends `[FA, 0C]`; `_parseSpeakToChatConfig`
    // :495 reads sensitivity payload[2] and timeout payload[3] (length 4 here, upstream accepts
    // 4 or more, :496); `setSpeakToChatConfig` :518 sends `[FC, 0C, sens, timeout]`. Codes are
    // `Speak2ChatSensitivity` / `Speak2ChatTimeout`, shared with v1 (v1.rs). Upstream drops an
    // invalid code (:501-506); we keep it as `Unknown` and refuse to write it (rule A1).
    // [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn speak_to_chat_config_roundtrip() {
        let caps = SonyCaps::NONE;
        let config = SpeakToChatConfig {
            sensitivity: Speak2ChatSensitivity::High,
            timeout: Speak2ChatTimeout::Long,
        };
        assert_eq!(
            send(&Request::SpeakToChatConfig, &caps).unwrap(),
            vec![0xfa, 0x0c]
        );
        assert_eq!(
            cmd1(&[0xfb, 0x0c, 0x01, 0x02]).unwrap(),
            Message::SpeakToChatConfig {
                config,
                focus_on_voice: None,
                pushed: false
            }
        );
        assert!(matches!(
            cmd1(&[0xfd, 0x0c, 0x01, 0x02]),
            Ok(Message::SpeakToChatConfig { pushed: true, .. })
        ));
        // v2 has no voice-focus byte (Gadgetbridge@a0948ee1 SonyProtocolImplV2.java
        // setSpeakToChatConfig: `FC 0C sens timeout`), so an unknown focus does not matter.
        for focus_on_voice in [None, Some(true)] {
            assert_eq!(
                send(
                    &Request::SetSpeakToChatConfig {
                        config,
                        focus_on_voice
                    },
                    &caps
                )
                .unwrap(),
                vec![0xfc, 0x0c, 0x01, 0x02]
            );
        }
        assert_eq!(
            cmd1(&[0xfb, 0x0c, 0x07, 0x02]).unwrap(),
            Message::SpeakToChatConfig {
                config: SpeakToChatConfig {
                    sensitivity: Speak2ChatSensitivity::Unknown(7),
                    timeout: Speak2ChatTimeout::Long
                },
                focus_on_voice: None,
                pushed: false
            }
        );
        assert_eq!(
            send(
                &Request::SetSpeakToChatConfig {
                    config: SpeakToChatConfig {
                        sensitivity: Speak2ChatSensitivity::Unknown(7),
                        timeout: Speak2ChatTimeout::Long
                    },
                    focus_on_voice: None
                },
                &caps
            ),
            Err(MessageError::OutOfRange {
                what: "speak-to-chat sensitivity",
                raw: 7
            })
        );
    }

    // derived-upstream: `_getPauseWhenTakenOff` :854 sends `[F6, 01]`; `_parsePauseWhenTakenOff`
    // :864 needs length 3 and reads payload[2] as the "disabled" flag; `setPauseWhenTakenOff`
    // :877 sends `[F8, 01, on ? 00 : 01]`. [sonySocketV2.js, c7d169b]
    #[test]
    fn pause_roundtrip() {
        let caps = SonyCaps::NONE;
        assert_eq!(
            send(&Request::PauseWhenTakenOff, &caps).unwrap(),
            vec![0xf6, 0x01]
        );
        assert_eq!(
            cmd1(&[0xf7, 0x01, 0x00]).unwrap(),
            Message::PauseWhenTakenOff {
                enabled: true,
                pushed: false
            }
        );
        assert!(matches!(
            cmd1(&[0xf9, 0x01, 0x01]),
            Ok(Message::PauseWhenTakenOff {
                enabled: false,
                pushed: true
            })
        ));
        assert_eq!(
            send(&Request::SetPauseWhenTakenOff(false), &caps).unwrap(),
            vec![0xf8, 0x01, 0x01]
        );
        assert_eq!(
            send(&Request::SetPauseWhenTakenOff(true), &caps).unwrap(),
            vec![0xf8, 0x01, 0x00]
        );
    }

    // derived-upstream: byte 2 of `27 05 b2 b3` is the current element and byte 3 the last
    // timer the user picked: mos9527/SonyHeadphonesClient@6d6296ad
    // libmdr/include/mdr/Generated/ProtocolV2T1.hpp:7464-7476 (`PowerRetParamAutoPowerOffWith
    // WearingDetection`: `currentPowerOffElements` 0x2, `lastSelectPowerOffElements` 0x3) and
    // :291-301 (`AutoPowerOffWearingDetectionElements`: 00 5 min, 01 30 min, 02 60 min, 03 180 min,
    // 04 15 min, 10 when removed from ears, 11 disable); libmdr/src/HeadphonesV2T1.cpp:471-477
    // keeps `currentPowerOffElements` alone. Gadgetbridge@a0948ee1
    // devices/sony/headphones/prefs/AutomaticPowerOff.java:28-33 gives the same meaning for byte
    // 2 (OFF 11 00, AFTER_30_MIN 01 01, AFTER_1_HOUR 02 02, AFTER_3_HOUR 03 03, WHEN_TAKEN_OFF
    // 10 00). So `10 xx` is "when taken off" on either kind of model, and `01 00` (what
    // mos sends, HeadphonesV2.cpp:893-897) is 30 minutes. 04 (15 min) has no `PowerOffTime`.
    // BudsLink c7d169b (sonySocketV2.js `_parseAutomaticPowerOff` :896) read byte 2 as a state
    // and byte 3 as the time; that is the bug fixed here.
    #[test]
    fn auto_power_off_v2_meaning() {
        assert_eq!(
            auto_power_off_from(0x10, 0x00, false),
            Ok(AutoPowerOff::WhenTakenOff)
        );
        assert_eq!(
            auto_power_off_from(0x11, 0x00, false),
            Ok(AutoPowerOff::Off)
        );
        assert_eq!(
            auto_power_off_from(0x01, 0x01, true),
            Ok(AutoPowerOff::After(PowerOffTime::Min30))
        );
        assert_eq!(
            auto_power_off_from(0x01, 0x00, true),
            Ok(AutoPowerOff::After(PowerOffTime::Min30))
        );
        assert_eq!(
            auto_power_off_from(0x00, 0x00, true),
            Ok(AutoPowerOff::After(PowerOffTime::Min5))
        );
        assert_eq!(
            auto_power_off_from(0x03, 0x03, true),
            Ok(AutoPowerOff::After(PowerOffTime::Hour3))
        );
        assert_eq!(auto_power_off_from(0x11, 0x02, true), Ok(AutoPowerOff::Off));
        assert_eq!(
            auto_power_off_from(0x12, 0x00, false),
            Err(MessageError::OutOfRange {
                what: "auto power off state",
                raw: 0x12
            })
        );
        // "When taken off" (10) on a timed model is that element too. Byte 3 (01) is the last timer.
        assert_eq!(
            auto_power_off_from(0x10, 0x01, true),
            Ok(AutoPowerOff::WhenTakenOff)
        );
        // A timer on a model without timers.
        assert_eq!(
            auto_power_off_from(0x01, 0x01, false),
            Err(MessageError::OutOfRange {
                what: "auto power off state",
                raw: 0x01
            })
        );
        // 15 minutes (mos 04) is not a time we know.
        assert_eq!(
            auto_power_off_from(0x04, 0x04, true),
            Err(MessageError::OutOfRange {
                what: "auto power off time",
                raw: 0x04
            })
        );
    }

    // derived-upstream: `_getAutomaticPowerOff` :886 sends `[26, 05]`; `setAutomaticPowerOff` :920
    // sends `[28, 05, state, byTime ? time : 00]` with state 10 enable, 11 disable (so a timed
    // model gets the time it is given; turning off is our rule below). Reply
    // `27`/`29` (`POWER_RET_PARAM`, `POWER_NTFY_PARAM`, sonyConfig.js :334, :336) is routed by
    // `handleMessageType1` :1162-1165 to `_parseAutomaticPowerOff` :896 (length 4, sub-type 05).
    // The two refusals mirror v1 (`auto_power_off_bytes`) for a model of the other kind (rule A1).
    // Turning off sends time `00` on a timed model too: that is our rule from the Task 3 brief
    // (plan 2026-11-30-sony-v2), not upstream, which sends the stored time
    // (`docs/upstream-sync.md`).
    // [sonySocketV2.js + sonyConfig.js, c7d169b, computed by hand from the algorithm]
    // The timed rows do not follow upstream's `[28, 05, 10, time]`, which Gadgetbridge and mos9527
    // both read as "when taken off" (see `auto_power_off_v2_meaning`); they follow Gadgetbridge,
    // cited on each row.
    #[test]
    fn auto_power_off_set_payloads() {
        let plain = SonyCaps::NONE;
        let timed = timed_caps();
        assert_eq!(
            send(&Request::AutoPowerOff, &plain).unwrap(),
            vec![0x26, 0x05]
        );
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::WhenTakenOff),
                &plain
            )
            .unwrap(),
            vec![0x28, 0x05, 0x10, 0x00]
        );
        assert_eq!(
            send(&Request::SetAutoPowerOff(AutoPowerOff::Off), &plain).unwrap(),
            vec![0x28, 0x05, 0x11, 0x00]
        );
        assert_eq!(
            send(&Request::SetAutoPowerOff(AutoPowerOff::Off), &timed).unwrap(),
            vec![0x28, 0x05, 0x11, 0x00]
        );
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Hour1)),
                &timed
            )
            .unwrap(),
            // Gadgetbridge@a0948ee1 prefs/AutomaticPowerOff.java:31 AFTER_1_HOUR {02, 02}, sent
            // by SonyProtocolImplV2.java:250-259 as `28 05 code[0] code[1]`; mos9527@6d6296ad
            // ProtocolV2T1.hpp:7789-7799 reads byte 2 as the current element (02 = 60 min, :295).
            vec![0x28, 0x05, 0x02, 0x02]
        );
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::WhenTakenOff),
                &timed
            ),
            Err(MessageError::NotOnModel {
                what: "auto power off when taken off"
            })
        );
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Min5)),
                &plain
            ),
            Err(MessageError::NotOnModel {
                what: "timed auto power off"
            })
        );
        assert_eq!(
            send(
                &Request::SetAutoPowerOff(AutoPowerOff::After(PowerOffTime::Unknown(9))),
                &timed
            ),
            // `Request::validate` refuses the unknown time before the payload is built.
            Err(MessageError::OutOfRange {
                what: "power off time",
                raw: 9
            })
        );
        assert_eq!(
            cmd1(&[0x27, 0x05, 0x10, 0x01]).unwrap(),
            Message::AutoPowerOff {
                state: 0x10,
                time: 0x01,
                pushed: false
            }
        );
        assert!(matches!(
            cmd1(&[0x29, 0x05, 0x11, 0x00]),
            Ok(Message::AutoPowerOff {
                state: 0x11,
                time: 0x00,
                pushed: true
            })
        ));
    }

    // derived-upstream: Gadgetbridge@a0948ee1 devices/sony/headphones/prefs/AutomaticPowerOff.java
    // :29-32 (AFTER_5_MIN {00, 00}, AFTER_30_MIN {01, 01}, AFTER_1_HOUR {02, 02}, AFTER_3_HOUR
    // {03, 03}), sent by service/.../protocol/impl/v2/SonyProtocolImplV2.java:250-259 as
    // `28 05 code[0] code[1]`. mos9527/SonyHeadphonesClient@6d6296ad ProtocolV2T1.hpp:7789-7799
    // agrees on byte 2 (the current element, :293-296); byte 3 is its last-selected timer.
    #[test]
    fn timed_auto_power_off_sends_each_timer_twice() {
        let timed = timed_caps();
        for (time, code) in [
            (PowerOffTime::Min5, 0x00),
            (PowerOffTime::Min30, 0x01),
            (PowerOffTime::Hour1, 0x02),
            (PowerOffTime::Hour3, 0x03),
        ] {
            assert_eq!(
                send(&Request::SetAutoPowerOff(AutoPowerOff::After(time)), &timed).unwrap(),
                vec![0x28, 0x05, code, code]
            );
        }
    }

    // derived-upstream: `_getAudioUpsampling` :656 sends `[E6, 01]`; `_parseAudioUpsampling` :666
    // needs length 3 and reads `enabled = bool(payload[2])`; `setAudioUpsampling` :679 sends
    // `[E8, 01, on ? 01 : 00]`. `AUDIO_*` are E6..E9 (sonyConfig.js :345-348), sub-type 01 is
    // routed at :1209. [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn dsee_roundtrip() {
        let caps = SonyCaps::NONE;
        assert_eq!(send(&Request::Dsee, &caps).unwrap(), vec![0xe6, 0x01]);
        assert_eq!(
            cmd1(&[0xe7, 0x01, 0x01]).unwrap(),
            Message::Dsee {
                enabled: true,
                pushed: false
            }
        );
        assert!(matches!(
            cmd1(&[0xe9, 0x01, 0x00]),
            Ok(Message::Dsee {
                enabled: false,
                pushed: true
            })
        ));
        assert_eq!(
            send(&Request::SetDsee(false), &caps).unwrap(),
            vec![0xe8, 0x01, 0x00]
        );
        assert_eq!(
            send(&Request::SetDsee(true), &caps).unwrap(),
            vec![0xe8, 0x01, 0x01]
        );
    }

    // derived-upstream: `handleMessageType1` :1131-1231 handles F7/F9 only for sub-types 01, 03
    // (button modes, in `touch_tests`) and 0C, E7/E9 only for 01, 03 (BGM) and 04 (cinema mode, not
    // ported), and FB/FD only for 0C, and 27/29 only parses sub-type 05 (:897); upstream drops
    // the rest, we keep them visible as `Unknown` (project rule A9), so `Unknown` is our rule.
    // [sonySocketV2.js, c7d169b]
    #[test]
    fn system_sub_types_not_ours_are_unknown() {
        for bytes in [
            &[0xe7, 0x03, 0x01][..],
            &[0xe7, 0x04, 0x01],
            &[0xfb, 0x01, 0x00, 0x00],
            &[0xfd, 0x03, 0x00, 0x00],
            &[0x27, 0x07, 0x00, 0x00],
        ] {
            assert_eq!(
                cmd1(bytes).unwrap(),
                Message::Unknown {
                    opcode: bytes[0],
                    len: bytes.len()
                }
            );
        }
    }

    // derived-upstream: `booleanFromByte` returns null for any byte but 00/01 and the parsers
    // :462, :864, :666 then return without a value; we return `OutOfRange` (project rule A1).
    // [sonySocketV2.js, c7d169b]
    #[test]
    fn out_of_set_values_are_errors() {
        assert_eq!(
            cmd1(&[0xf7, 0x01, 0x02]),
            Err(MessageError::OutOfRange {
                what: "pause when taken off",
                raw: 0x02
            })
        );
        assert_eq!(
            cmd1(&[0xe7, 0x01, 0x05]),
            Err(MessageError::OutOfRange {
                what: "dsee",
                raw: 0x05
            })
        );
        assert_eq!(
            cmd1(&[0xf7, 0x0c, 0x02, 0x01]),
            Err(MessageError::OutOfRange {
                what: "speak-to-chat",
                raw: 0x02
            })
        );
    }

    // derived-upstream: the length checks of `_parseSpeakToChatEnable` :463 (4),
    // `_parseSpeakToChatConfig` :496 (4), `_parsePauseWhenTakenOff` :865 (3),
    // `_parseAutomaticPowerOff` :897 (4) and `_parseAudioUpsampling` :667 (3). Upstream accepts
    // longer config and power-off payloads; the exact length is our deviation (rule A8), so one
    // byte too short or too long is `TooShort`. [sonySocketV2.js, c7d169b]
    #[test]
    fn wrong_length_is_an_error() {
        for bytes in [
            &[0xf7, 0x0c, 0x00][..],
            &[0xfb, 0x0c, 0x01],
            &[0xf7, 0x01, 0x00, 0x00],
            &[0x27, 0x05, 0x10],
            &[0xe7, 0x01, 0x01, 0x00],
        ] {
            assert_eq!(
                cmd1(bytes),
                Err(MessageError::TooShort {
                    opcode: bytes[0],
                    len: bytes.len()
                })
            );
        }
    }

    // Our rule (A8, `docs/upstream-sync.md`): upstream's `_parseSpeakToChatConfig` :496 and
    // `_parseAutomaticPowerOff` :897 accept a payload of 4 bytes or more; we refuse a longer one,
    // as it is not the layout we know. [sonySocketV2.js, c7d169b]
    #[test]
    fn overlong_config_and_power_off_replies_are_refused() {
        for bytes in [
            &[0xfb, 0x0c, 0x01, 0x02, 0x00][..],
            &[0xfd, 0x0c, 0x01, 0x02, 0x00],
            &[0x27, 0x05, 0x10, 0x01, 0x00],
            &[0x29, 0x05, 0x10, 0x01, 0x00],
        ] {
            assert_eq!(
                cmd1(bytes),
                Err(MessageError::TooShort {
                    opcode: bytes[0],
                    len: bytes.len()
                })
            );
        }
    }

    fn cmd2(bytes: &[u8]) -> Result<Message, MessageError> {
        decode(MessageType::Command2, bytes, &Context::default())
    }

    // derived-upstream: `_getVoiceNotifications` :788 sends `[46, 03]` on Command 2;
    // `_parseVoiceNotifications` :798 reads payload[2] as the "disable" flag (length 3 or 4, a
    // length-4 reply carries one more byte); `setVoiceNotifications` :811 sends
    // `[48, 03, on ? 00 : 01]`; `handleMessageType2` :1233-1281 dispatches `47`/`49` sub-type 03
    // here and 20 (volume, not ported) elsewhere. `PayloadTypeV2T2` sonyConfig.js :359-376.
    // The Command-1 reading of the same bytes is `Unknown`: `47` is not a T1 opcode.
    // [sonySocketV2.js + sonyConfig.js, c7d169b]
    #[test]
    fn voice_notifications_v2() {
        assert_eq!(
            cmd2(&[0x47, 0x03, 0x00, 0x00]),
            Ok(Message::VoiceNotifications {
                enabled: true,
                pushed: false
            })
        );
        assert_eq!(
            cmd2(&[0x49, 0x03, 0x01]),
            Ok(Message::VoiceNotifications {
                enabled: false,
                pushed: true
            })
        );
        assert_eq!(
            cmd2(&[0x47, 0x20, 0x05]),
            Ok(Message::Unknown {
                opcode: 0x47,
                len: 3
            })
        );
        assert_eq!(
            cmd1(&[0x47, 0x03, 0x00, 0x00]),
            Ok(Message::Unknown {
                opcode: 0x47,
                len: 4
            })
        );
        let caps = SonyCaps::NONE;
        assert_eq!(
            send_raw(&Request::VoiceNotifications, &caps),
            Ok(vec![0x46, 0x03])
        );
        assert_eq!(
            send_raw(&Request::SetVoiceNotifications(true), &caps),
            Ok(vec![0x48, 0x03, 0x00])
        );
        assert_eq!(
            send_raw(&Request::SetVoiceNotifications(false), &caps),
            Ok(vec![0x48, 0x03, 0x01])
        );
        assert_eq!(
            message_type(&Request::VoiceNotifications),
            MessageType::Command2
        );
    }

    // Our refusals (rule A8): upstream drops these silently. A flag that is not 00/01
    // (`booleanFromByte` :805 returns null) and a length other than 3 or 4 are errors, and a
    // sub-type nobody handles is `Unknown`.
    #[test]
    fn voice_notifications_v2_bad_replies_are_errors() {
        assert_eq!(
            cmd2(&[0x47, 0x03, 0x02]),
            Err(MessageError::OutOfRange {
                what: "voice notifications",
                raw: 0x02
            })
        );
        for bytes in [&[0x47, 0x03][..], &[0x47, 0x03, 0x00, 0x00, 0x00]] {
            assert_eq!(
                cmd2(bytes),
                Err(MessageError::TooShort {
                    opcode: 0x47,
                    len: bytes.len()
                })
            );
        }
        assert_eq!(
            cmd2(&[0x49, 0x07, 0x00]),
            Ok(Message::Unknown {
                opcode: 0x49,
                len: 3
            })
        );
    }

    /// A v2 host entry: 17 address bytes, `conn`, the class of device (sub-type 02 only), the name.
    fn host_v2(sub: u8, address: &str, conn: u8, name: &str) -> Vec<u8> {
        let mut out = address.as_bytes().to_vec();
        out.push(conn);
        // provenance: derived-upstream, mos9527 `ProtocolV2T2.hpp` L1639-1660 (6d6296a).
        if sub == 0x02 {
            out.extend_from_slice(&[0x00, 0x00, 0x00]);
        }
        out.push(u8::try_from(name.len()).unwrap());
        out.extend_from_slice(name.as_bytes());
        out
    }

    /// A v2 host list, built here from the layout in `_parseDeviceList` :1019-1064, with the
    /// fictional hosts of the plan: Desk Laptop (conn 1) then Pocket Phone (conn 0).
    fn host_list_v2(opcode: u8, sub: u8, play: u8) -> Vec<u8> {
        let mut out = vec![opcode, sub, 0x02];
        out.extend(host_v2(sub, "02:00:00:AA:00:01", 0x01, "Desk Laptop"));
        out.extend(host_v2(sub, "02:00:00:AA:00:02", 0x00, "Pocket Phone"));
        out.push(play);
        out
    }

    fn hosts_of(message: Result<Message, MessageError>) -> Vec<(String, bool, bool)> {
        let Ok(Message::PairedHosts { hosts, .. }) = message else {
            panic!("not a host list: {message:?}");
        };
        hosts
            .into_iter()
            .map(|h| (h.name, h.connected, h.playing))
            .collect()
    }

    // derived-upstream: `_parseDeviceList` :1019-1064 (entry = 17 address bytes, `conn`, 3
    // skipped bytes :1042, name length, name; the payload must end exactly one byte after the
    // last host, :1060) reached from `handleMessageType2` :1248-1257 for `37`/`39` with sub-type
    // 00 or 02. [sonySocketV2.js, c7d169b]
    #[test]
    fn paired_hosts_v2_layout() {
        for sub in [0x00, 0x02] {
            assert_eq!(
                hosts_of(cmd2(&host_list_v2(0x37, sub, 0x01))),
                vec![
                    ("Desk Laptop".to_owned(), true, true),
                    ("Pocket Phone".to_owned(), false, false),
                ]
            );
        }
        let Ok(Message::PairedHosts { pushed, hosts }) = cmd2(&host_list_v2(0x39, 0x02, 0x01))
        else {
            panic!("not a host list");
        };
        assert!(pushed);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].address, *b"02:00:00:AA:00:01");
    }

    // deviation from upstream: `:1054` also names a disconnected host (conn 0) the playing host
    // when the trailing byte is 0; we never show a disconnected host as playing (rule A1).
    #[test]
    fn paired_hosts_v2_disconnected_host_never_playing() {
        assert_eq!(
            hosts_of(cmd2(&host_list_v2(0x37, 0x00, 0x00))),
            vec![
                ("Desk Laptop".to_owned(), true, false),
                ("Pocket Phone".to_owned(), false, false),
            ]
        );
    }

    // Upstream returns when `payload.length !== offset + 1` (:1060); we return `TooShort`
    // (our deviation, rule A8). Truncation anywhere is the same error.
    #[test]
    fn paired_hosts_v2_trailing_bytes_are_an_error() {
        let mut bytes = host_list_v2(0x37, 0x00, 0x01);
        bytes.push(0x00);
        assert_eq!(
            cmd2(&bytes),
            Err(MessageError::TooShort {
                opcode: 0x37,
                len: bytes.len()
            })
        );
        let whole = host_list_v2(0x37, 0x00, 0x01);
        // Every prefix is an error, a lone opcode included.
        for cut in 1..whole.len() {
            assert_eq!(
                cmd2(&whole[..cut]),
                Err(MessageError::TooShort {
                    opcode: 0x37,
                    len: cut
                }),
                "cut {cut}"
            );
        }
        assert_eq!(
            cmd2(&whole[..whole.len() - 1]),
            Err(MessageError::TooShort {
                opcode: 0x37,
                len: whole.len() - 1
            })
        );
    }

    // `_parseDeviceList` reads names with `TextDecoder` (replacement characters); we refuse a
    // name that is not UTF-8 (the v1 rule). Sub-type 01 is the source-switch message, not ours.
    #[test]
    fn paired_hosts_v2_bad_name_and_source_switch() {
        let mut bytes = vec![0x37, 0x00, 0x01];
        let mut entry = host_v2(0x00, "02:00:00:AA:00:01", 0x01, "xx");
        let n = entry.len();
        entry[n - 2] = 0xff;
        entry[n - 1] = 0xfe;
        bytes.extend(entry);
        bytes.push(0x01);
        assert_eq!(cmd2(&bytes), Err(MessageError::BadUtf8));
        assert_eq!(
            cmd2(&[0x37, 0x01, 0x00, 0x01]),
            Ok(Message::Unknown {
                opcode: 0x37,
                len: 4
            })
        );
        assert_eq!(
            cmd2(&[0x3d, 0x00, 0x01]),
            Ok(Message::Unknown {
                opcode: 0x3d,
                len: 3
            })
        );
    }

    // derived-upstream: `_getDeviceList` :1011 sends `[36, this._connectionType]`; the
    // connection type is the T2 list's (`Context::learn_t2`). [sonySocketV2.js, c7d169b]
    #[test]
    fn paired_hosts_request_uses_connection_type() {
        let context = Context {
            connection_type: 0x00,
            ..Context::default()
        };
        assert_eq!(
            payload(&Request::PairedHosts, &SonyCaps::NONE, &context),
            Ok(vec![0x36, 0x00])
        );
        assert_eq!(
            payload(&Request::PairedHosts, &SonyCaps::NONE, &Context::default()),
            Ok(vec![0x36, 0x02])
        );
        assert_eq!(message_type(&Request::PairedHosts), MessageType::Command2);
    }
}

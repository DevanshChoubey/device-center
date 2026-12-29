// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, sonySocketV1.js, sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The protocol seam of the Sony session: which wire dialect (v1 or v2) builds requests, decodes
//! replies and reads a payload that did not decode. The session holds one [`Protocol`] and goes
//! through it; it never names a dialect itself.

use dc_protocol::model::SonyCaps;
use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::guard::Dialect;
use dc_protocol::sony::v1::{
    self, AutoPowerOff, BatteryKind, ListeningMode, Message, MessageError, NcAsmSetting, Request,
};
use dc_protocol::sony::v2::{self, PowerOffListing};

use super::values::{Want, battery_kind};

// Reply and notification opcodes (`sonyConfig.js` `PayloadTypeV1T1`), used only to tell which
// reading a message that failed to decode belonged to.
const V1_RET_DEVICE_INFO: u8 = 0x05;
const V1_RET_BATTERY: u8 = 0x11;
const V1_NTFY_BATTERY: u8 = 0x13;
const V1_RET_EQ: u8 = 0x57;
const V1_NTFY_EQ: u8 = 0x59;
const V1_RET_NC_ASM: u8 = 0x67;
const V1_NTFY_NC_ASM: u8 = 0x69;
const V1_RET_SYSTEM_PARAM: u8 = 0xF7;
const V1_NTFY_SYSTEM_PARAM: u8 = 0xF9;
const V1_RET_SYSTEM_EXT: u8 = 0xFB;
const V1_NTFY_SYSTEM_EXT: u8 = 0xFD;
const V1_PARAM_DSEE: u8 = 0x02;
const V1_RET_AUDIO_PARAM: u8 = 0xE7;
const V1_NTFY_AUDIO_PARAM: u8 = 0xE9;
// Parameter ids inside the v1 system families (`sonySocketV1.js` `handleMessageType1` :850-864).
const V1_PARAM_PAUSE: u8 = 0x03;
const V1_PARAM_AUTO_POWER_OFF: u8 = 0x04;
const V1_PARAM_SPEAK_TO_CHAT: u8 = 0x05;
// Command-2 reply and notification opcodes (`sonyConfig.js` `PayloadTypeV1T2`).
const V1_RET_PAIRED_HOSTS: u8 = 0x37;
const V1_NTFY_PAIRED_HOSTS: u8 = 0x39;
const V1_RET_VOICE: u8 = 0x47;
const V1_NTFY_VOICE: u8 = 0x49;

// Reply and notification opcodes of v2 (`sonyConfig.js` `PayloadTypeV2T1`, `PayloadTypeV2T2`).
const V2_RET_DEVICE_INFO: u8 = 0x05;
/// The support list reply, in both command types (`PayloadTypeV2T1` and `PayloadTypeV2T2`).
const V2_RET_SUPPORT: u8 = 0x07;
const V2_RET_BATTERY: u8 = 0x23;
const V2_NTFY_BATTERY: u8 = 0x25;
const V2_RET_POWER_PARAM: u8 = 0x27;
const V2_NTFY_POWER_PARAM: u8 = 0x29;
const V2_RET_EQ: u8 = 0x57;
const V2_NTFY_EQ: u8 = 0x59;
const V2_RET_NC_ASM: u8 = 0x67;
const V2_NTFY_NC_ASM: u8 = 0x69;
const V2_RET_SYSTEM_PARAM: u8 = 0xF7;
const V2_NTFY_SYSTEM_PARAM: u8 = 0xF9;
const V2_RET_SYSTEM_EXT: u8 = 0xFB;
const V2_NTFY_SYSTEM_EXT: u8 = 0xFD;
const V2_RET_AUDIO_PARAM: u8 = 0xE7;
const V2_NTFY_AUDIO_PARAM: u8 = 0xE9;
const V2_RET_PAIRED_HOSTS: u8 = 0x37;
const V2_NTFY_PAIRED_HOSTS: u8 = 0x39;
const V2_RET_VOICE: u8 = 0x47;
const V2_NTFY_VOICE: u8 = 0x49;
// Sub-types of the v2 parameter families (`sonySocketV2.js` `handleMessageType1` :1131-1231,
// `handleMessageType2` :1233-).
const V2_SUB_PAUSE: u8 = 0x01;
/// The touch sensor functions (`_parseButtonModesLeftRight`, :1181-1187).
const V2_SUB_TOUCH: u8 = 0x03;
/// The same on a device that lists them with a limitation.
const V2_SUB_TOUCH_LIMITED: u8 = 0x0E;
/// Which functions they can have.
const V2_RET_SYSTEM_CAPABILITY: u8 = 0xF1;
const V2_SUB_SPEAK_TO_CHAT: u8 = 0x0C;
const V2_SUB_DSEE: u8 = 0x01;
const V2_SUBS_VOICE: [u8; 2] = [0x01, 0x03];
/// `payload[1]` of a `67`/`69` that is the ambient-sound button, not the control (:1170).
const V2_NC_BUTTON: u8 = 0x30;
/// The sub-types of the v2 paired-host list (`_parseDeviceList`, :1019-1064).
const V2_HOSTS_SUBS: [u8; 2] = [0x00, 0x02];
// Battery type codes of the `_THD` kinds (`sonyConfig.js` `BatteryType` :76-83); 00..02 are
// `values::battery_kind`.
const BATTERY_SINGLE_THD: u8 = 0x08;
const BATTERY_DUAL_THD: u8 = 0x09;
const BATTERY_CASE_THD: u8 = 0x0A;

/// The wire dialect a session speaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Protocol {
    /// Sony v1 (WH-1000XM4 and the like).
    V1,
    /// Sony v2 (WH-1000XM5, XM6 and the like).
    V2 {
        /// What the device's support list decided; `None` until the list has been seen.
        context: Option<v2::Context>,
    },
}

/// The reading a payload that did not decode belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failed {
    /// The support list (`Want::Support` or `Want::Support2`): the device answered, but the list
    /// cannot be read, so init ends with a typed error instead of asking again.
    Support(Want),
    /// One of the settings read after the state, or the paired hosts.
    Setting(Want),
    /// The firmware version.
    Firmware,
    /// A battery: the kind its reply names, or `None` when it names none (every battery the
    /// model has).
    Battery(Option<BatteryKind>),
    /// The noise-control state.
    Listening,
    /// The equalizer.
    Equalizer,
}

impl Protocol {
    /// The guard's name for this dialect, so every frame is checked against the right lists.
    pub(super) fn dialect(&self) -> Dialect {
        match self {
            Self::V1 => Dialect::V1,
            Self::V2 { .. } => Dialect::V2,
        }
    }

    /// Whether init asks the command-2 support list after the command-1 one
    /// (`_requestDeviceInfoSupportFunctionsV2`, v2 only).
    pub(super) fn asks_support2(&self) -> bool {
        match self {
            Self::V1 => false,
            Self::V2 { .. } => true,
        }
    }

    /// What the device's v2 support list decided; `None` on v1 and before the list was seen.
    pub(super) fn context(&self) -> Option<&v2::Context> {
        match self {
            Self::V1 => None,
            Self::V2 { context } => context.as_ref(),
        }
    }

    /// Stores what the T1 support list `ids` decides (v2); v1 keeps nothing here. The list does not
    /// say how many bands the equalizer has, nor which commands two sources agree on: that is the
    /// model table's `caps`.
    pub(super) fn learn(&mut self, ids: &[u8], caps: &SonyCaps) {
        match self {
            Self::V1 => {}
            Self::V2 { context } => {
                *context = Some(v2::Context {
                    ten_bands: caps.equalizer_ten_bands,
                    voice: v2::VoiceListing::of(caps),
                    ..v2::Context::from_support(ids)
                });
            }
        }
    }

    /// Keeps what a received payload says that a later write must send back unchanged: the
    /// adaptive-ambient bytes (v2, once the support list is known). Returns whether it was such a
    /// payload.
    pub(super) fn note(&mut self, kind: MessageType, payload: &[u8]) -> bool {
        match self {
            Self::V1 | Self::V2 { context: None } => false,
            Self::V2 {
                context: Some(context),
            } => context.note_adaptive(kind, payload),
        }
    }

    /// Keeps what a decoded message says of the settings the device lists itself (v2).
    pub(super) fn note_listed(&mut self, message: &Message, payload: &[u8]) {
        match self {
            Self::V1 | Self::V2 { context: None } => {}
            Self::V2 {
                context: Some(context),
            } => context.own.note(message, payload),
        }
    }

    /// Completes the context with the T2 support list `ids` (v2). Without a T1 list there is no
    /// context to complete.
    pub(super) fn learn_t2(&mut self, ids: &[u8]) {
        match self {
            Self::V1 | Self::V2 { context: None } => {}
            Self::V2 {
                context: Some(context),
            } => context.learn_t2(ids),
        }
    }

    /// Keeps which functions the touch sensors can have, as the device listed them (v2). Returns whether there is a support list
    /// to keep it with.
    pub(super) fn keep_touch_choices(&mut self, choices: &v2::TouchChoices) -> bool {
        match self {
            Self::V1 | Self::V2 { context: None } => false,
            Self::V2 {
                context: Some(context),
            } => {
                context.touch_choices = Some(choices.clone());
                true
            }
        }
    }

    /// The payload of `request`.
    ///
    /// # Errors
    /// Any error of the dialect's payload builder.
    pub(super) fn payload(
        &self,
        request: &Request,
        caps: &SonyCaps,
    ) -> Result<Vec<u8>, MessageError> {
        match self {
            Self::V1 => request.payload(caps),
            Self::V2 { context } => match context {
                Some(context) => v2::payload(request, caps, context),
                None => v2::payload(request, caps, &v2::Context::default()),
            },
        }
    }

    /// The message type `request` goes out as.
    pub(super) fn message_type(&self, request: &Request) -> MessageType {
        match self {
            Self::V1 => request.message_type(),
            Self::V2 { .. } => v2::message_type(request),
        }
    }

    /// Decodes one command payload. `V2` before its support list was seen decodes with
    /// [`v2::Context::default`].
    ///
    /// # Errors
    /// Any error of the dialect's decoder.
    pub(super) fn decode(
        &self,
        kind: MessageType,
        payload: &[u8],
    ) -> Result<Message, MessageError> {
        match self {
            Self::V1 => v1::decode(kind, payload),
            Self::V2 { context } => match context {
                Some(context) => v2::decode(kind, payload, context),
                None => v2::decode(kind, payload, &v2::Context::default()),
            },
        }
    }

    /// The automatic-power-off setting for the raw bytes of a reply.
    ///
    /// # Errors
    /// [`MessageError::OutOfRange`] for a byte the dialect does not define.
    pub(super) fn auto_power_off(
        &self,
        state: u8,
        time: u8,
        by_time: bool,
    ) -> Result<AutoPowerOff, MessageError> {
        match self {
            Self::V1 => v1::auto_power_off_from(state, time, by_time),
            Self::V2 { context } => match context.as_ref().map(|c| c.power_off) {
                Some(PowerOffListing::Timer) => v2::power_off_timer_from(state),
                Some(PowerOffListing::Wearing | PowerOffListing::NotListed) | None => {
                    v2::auto_power_off_from(state, time, by_time)
                }
            },
        }
    }

    /// The noise-control setting as the SET carries it, which is what a confirming report shows.
    pub(super) fn as_sent(&self, setting: NcAsmSetting) -> NcAsmSetting {
        match self {
            Self::V1 => {
                // `sonySocketV1.js` `setAmbientSoundControl`: the level is sent as at least 1 in
                // Ambient and Off and as 0 otherwise.
                let ambient_level = match setting.mode {
                    ListeningMode::Ambient | ListeningMode::Off => setting.ambient_level.max(1),
                    ListeningMode::NoiseCancelling | ListeningMode::Wind => 0,
                };
                NcAsmSetting {
                    ambient_level,
                    ..setting
                }
            }
            Self::V2 { .. } => v2::as_sent(setting),
        }
    }

    /// Whether a payload is a notification (a push) by its opcode, whatever its body: a report the
    /// device sent on its own, never the reply to one of our requests.
    pub(super) fn is_notification(&self, kind: MessageType, payload: &[u8]) -> bool {
        let Some(opcode) = payload.first().copied() else {
            return false;
        };
        let listed = self.context().and_then(|c| c.own.about(kind, payload));
        if let Some((_, pushed)) = listed {
            return pushed;
        }
        match (self, kind) {
            (Self::V1, MessageType::Command1) => matches!(
                opcode,
                V1_NTFY_BATTERY
                    | V1_NTFY_NC_ASM
                    | V1_NTFY_EQ
                    | V1_NTFY_SYSTEM_PARAM
                    | V1_NTFY_SYSTEM_EXT
                    | V1_NTFY_AUDIO_PARAM
            ),
            (Self::V1, MessageType::Command2) => {
                matches!(opcode, V1_NTFY_PAIRED_HOSTS | V1_NTFY_VOICE)
            }
            (Self::V2 { .. }, MessageType::Command1) => matches!(
                opcode,
                V2_NTFY_BATTERY
                    | V2_NTFY_POWER_PARAM
                    | V2_NTFY_EQ
                    | V2_NTFY_NC_ASM
                    | V2_NTFY_SYSTEM_PARAM
                    | V2_NTFY_SYSTEM_EXT
                    | V2_NTFY_AUDIO_PARAM
            ),
            (Self::V2 { .. }, MessageType::Command2) => {
                matches!(opcode, V2_NTFY_PAIRED_HOSTS | V2_NTFY_VOICE)
            }
            (_, MessageType::Ack | MessageType::Unknown(_)) => false,
        }
    }

    /// The reading a payload that did not decode belongs to, from its opcode and (for the
    /// parameter families) its sub-type; `None` when it belongs to no reading.
    pub(super) fn failed_reading(&self, kind: MessageType, payload: &[u8]) -> Option<Failed> {
        let opcode = payload.first().copied()?;
        let param = payload.get(1).copied();
        match self {
            Self::V1 => failed_v1(kind, payload, opcode, param),
            Self::V2 { context } => context
                .as_ref()
                .and_then(|c| c.own.about(kind, payload))
                .map(|(setting, _)| Failed::Setting(Want::Listed(setting)))
                .or_else(|| failed_v2(kind, opcode, param)),
        }
    }
}

fn failed_v1(kind: MessageType, payload: &[u8], opcode: u8, param: Option<u8>) -> Option<Failed> {
    match kind {
        MessageType::Command1 => match (opcode, param) {
            (V1_RET_DEVICE_INFO, _) => Some(Failed::Firmware),
            (V1_RET_BATTERY | V1_NTFY_BATTERY, code) => {
                Some(Failed::Battery(code.and_then(battery_kind)))
            }
            (V1_RET_NC_ASM | V1_NTFY_NC_ASM, _) => Some(Failed::Listening),
            (V1_RET_EQ | V1_NTFY_EQ, _) => Some(Failed::Equalizer),
            (V1_RET_SYSTEM_PARAM | V1_NTFY_SYSTEM_PARAM, Some(V1_PARAM_PAUSE)) => {
                Some(Failed::Setting(Want::PauseWhenTakenOff))
            }
            (V1_RET_SYSTEM_PARAM | V1_NTFY_SYSTEM_PARAM, Some(V1_PARAM_AUTO_POWER_OFF)) => {
                Some(Failed::Setting(Want::AutoPowerOff))
            }
            (V1_RET_SYSTEM_PARAM | V1_NTFY_SYSTEM_PARAM, Some(V1_PARAM_SPEAK_TO_CHAT)) => {
                Some(Failed::Setting(Want::SpeakToChat))
            }
            (V1_RET_SYSTEM_EXT | V1_NTFY_SYSTEM_EXT, Some(V1_PARAM_SPEAK_TO_CHAT)) => {
                Some(Failed::Setting(Want::SpeakToChatConfig))
            }
            // 01 is the connection mode (`v1.rs`, `decode_audio`).
            (V1_RET_AUDIO_PARAM | V1_NTFY_AUDIO_PARAM, Some(V1_PARAM_DSEE)) => {
                Some(Failed::Setting(Want::Dsee))
            }
            _ => None,
        },
        MessageType::Command2 => match opcode {
            V1_RET_VOICE | V1_NTFY_VOICE => {
                v1::is_voice_switch(payload).then_some(Failed::Setting(Want::VoiceNotifications))
            }
            V1_RET_PAIRED_HOSTS | V1_NTFY_PAIRED_HOSTS => Some(Failed::Setting(Want::PairedHosts)),
            _ => None,
        },
        MessageType::Ack | MessageType::Unknown(_) => None,
    }
}

fn failed_v2(kind: MessageType, opcode: u8, param: Option<u8>) -> Option<Failed> {
    match kind {
        MessageType::Command1 => match (opcode, param) {
            (V2_RET_DEVICE_INFO, _) => Some(Failed::Firmware),
            (V2_RET_SUPPORT, _) => Some(Failed::Support(Want::Support)),
            (V2_RET_BATTERY | V2_NTFY_BATTERY, code) => {
                Some(Failed::Battery(code.and_then(v2_battery_kind)))
            }
            (V2_RET_NC_ASM | V2_NTFY_NC_ASM, Some(V2_NC_BUTTON)) => {
                Some(Failed::Setting(Want::NcCycle))
            }
            (V2_RET_NC_ASM | V2_NTFY_NC_ASM, _) => Some(Failed::Listening),
            (V2_RET_EQ | V2_NTFY_EQ, _) => Some(Failed::Equalizer),
            (V2_RET_POWER_PARAM | V2_NTFY_POWER_PARAM, _) => {
                Some(Failed::Setting(Want::AutoPowerOff))
            }
            (V2_RET_SYSTEM_PARAM | V2_NTFY_SYSTEM_PARAM, Some(V2_SUB_PAUSE)) => {
                Some(Failed::Setting(Want::PauseWhenTakenOff))
            }
            (V2_RET_SYSTEM_CAPABILITY, Some(V2_SUB_TOUCH | V2_SUB_TOUCH_LIMITED)) => {
                Some(Failed::Setting(Want::TouchChoices))
            }
            (
                V2_RET_SYSTEM_PARAM | V2_NTFY_SYSTEM_PARAM,
                Some(V2_SUB_TOUCH | V2_SUB_TOUCH_LIMITED),
            ) => Some(Failed::Setting(Want::TouchFunctions)),
            (V2_RET_SYSTEM_PARAM | V2_NTFY_SYSTEM_PARAM, Some(V2_SUB_SPEAK_TO_CHAT)) => {
                Some(Failed::Setting(Want::SpeakToChat))
            }
            (V2_RET_SYSTEM_EXT | V2_NTFY_SYSTEM_EXT, Some(V2_SUB_SPEAK_TO_CHAT)) => {
                Some(Failed::Setting(Want::SpeakToChatConfig))
            }
            (V2_RET_AUDIO_PARAM | V2_NTFY_AUDIO_PARAM, Some(V2_SUB_DSEE)) => {
                Some(Failed::Setting(Want::Dsee))
            }
            _ => None,
        },
        MessageType::Command2 => match (opcode, param) {
            (V2_RET_SUPPORT, _) => Some(Failed::Support(Want::Support2)),
            (V2_RET_VOICE | V2_NTFY_VOICE, Some(sub)) if V2_SUBS_VOICE.contains(&sub) => {
                Some(Failed::Setting(Want::VoiceNotifications))
            }
            (V2_RET_PAIRED_HOSTS | V2_NTFY_PAIRED_HOSTS, Some(sub))
                if V2_HOSTS_SUBS.contains(&sub) =>
            {
                Some(Failed::Setting(Want::PairedHosts))
            }
            _ => None,
        },
        MessageType::Ack | MessageType::Unknown(_) => None,
    }
}

/// Battery kind of a v2 type code (`BatteryType`, with the `_THD` codes of the dual-bud models).
fn v2_battery_kind(code: u8) -> Option<BatteryKind> {
    match code {
        BATTERY_SINGLE_THD => Some(BatteryKind::Single),
        BATTERY_DUAL_THD => Some(BatteryKind::Dual),
        BATTERY_CASE_THD => Some(BatteryKind::Case),
        other => battery_kind(other),
    }
}

// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading bookkeeping for the Sony session (v1 and v2): what is awaited, and how readings change.

use dc_core::{Freshness, Part, ReadError, Reading, Timestamp};
use dc_protocol::model::ModelEntry;
use dc_protocol::sony::v1::{BatteryKind, MessageError};
use std::time::Duration;
use tokio::time::Instant;

/// Something the session waits to hear from the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Want {
    Protocol,
    Support,
    /// The v2 command-2 support list (`_requestDeviceInfoSupportFunctionsV2`).
    Support2,
    Firmware,
    Battery(BatteryKind),
    Listening,
    Equalizer,
    SpeakToChat,
    SpeakToChatConfig,
    Dsee,
    PauseWhenTakenOff,
    AutoPowerOff,
    VoiceNotifications,
    PairedHosts,
}

/// How many replies (or undecodable replies) of each kind arrived so far.
#[derive(Debug, Default)]
pub(super) struct Replies {
    protocol: u32,
    support: u32,
    support2: u32,
    firmware: u32,
    battery_single: u32,
    battery_dual: u32,
    battery_case: u32,
    listening: u32,
    equalizer: u32,
    speak_to_chat: u32,
    speak_to_chat_config: u32,
    dsee: u32,
    pause_when_taken_off: u32,
    auto_power_off: u32,
    voice_notifications: u32,
    paired_hosts: u32,
    /// The GETs asked for whose reply has not come, oldest first. A GET has no
    /// identity on the wire, so a reply after its 5 s cannot be told from the answer to a later
    /// GET or to a write's read-back: a write is decided only by the reply that comes after every
    /// reply owed when it was sent (rule A5). Owed GETs never block a write.
    /// Each entry carries the instant it is forgotten (its 5 s window plus [`OWED_FORGET`]): a
    /// reply later than that is not a realistic event, so a dropped reply heals.
    owed: Vec<(Want, Instant)>,
}

/// How long after its window closed an owed reply is forgotten (RFCOMM is ordered and reliable).
pub(super) const OWED_FORGET: Duration = Duration::from_secs(30);
/// How long a GET is waited for before it counts as expired.
const GET_WINDOW: Duration = Duration::from_secs(5);

impl Replies {
    fn slot(&mut self, want: Want) -> &mut u32 {
        match want {
            Want::Protocol => &mut self.protocol,
            Want::Support => &mut self.support,
            Want::Support2 => &mut self.support2,
            Want::Firmware => &mut self.firmware,
            Want::Battery(BatteryKind::Single) => &mut self.battery_single,
            Want::Battery(BatteryKind::Dual) => &mut self.battery_dual,
            Want::Battery(BatteryKind::Case) => &mut self.battery_case,
            Want::Listening => &mut self.listening,
            Want::Equalizer => &mut self.equalizer,
            Want::SpeakToChat => &mut self.speak_to_chat,
            Want::SpeakToChatConfig => &mut self.speak_to_chat_config,
            Want::Dsee => &mut self.dsee,
            Want::PauseWhenTakenOff => &mut self.pause_when_taken_off,
            Want::AutoPowerOff => &mut self.auto_power_off,
            Want::VoiceNotifications => &mut self.voice_notifications,
            Want::PairedHosts => &mut self.paired_hosts,
        }
    }

    pub(super) fn get(&self, want: Want) -> u32 {
        match want {
            Want::Protocol => self.protocol,
            Want::Support => self.support,
            Want::Support2 => self.support2,
            Want::Firmware => self.firmware,
            Want::Battery(BatteryKind::Single) => self.battery_single,
            Want::Battery(BatteryKind::Dual) => self.battery_dual,
            Want::Battery(BatteryKind::Case) => self.battery_case,
            Want::Listening => self.listening,
            Want::Equalizer => self.equalizer,
            Want::SpeakToChat => self.speak_to_chat,
            Want::SpeakToChatConfig => self.speak_to_chat_config,
            Want::Dsee => self.dsee,
            Want::PauseWhenTakenOff => self.pause_when_taken_off,
            Want::AutoPowerOff => self.auto_power_off,
            Want::VoiceNotifications => self.voice_notifications,
            Want::PairedHosts => self.paired_hosts,
        }
    }

    /// A reply (or an undecodable report, which may be one) arrived: counted, and it pays off
    /// the oldest owed GET of `want`. An expired GET stays owed until a reply pays it, and one
    /// reply never pays off several.
    pub(super) fn bump(&mut self, want: Want) {
        self.bump_push(want);
        self.forget_expired();
        if let Some(at) = self.owed.iter().position(|(owed, _)| *owed == want) {
            self.owed.remove(at);
        }
    }

    /// Owed GETs older than their forget time are dropped.
    fn forget_expired(&mut self) {
        let now = Instant::now();
        self.owed.retain(|(_, forget)| *forget > now);
    }

    /// A push arrived: counted, and no GET is answered by it.
    pub(super) fn bump_push(&mut self, want: Want) {
        let slot = self.slot(want);
        *slot = slot.wrapping_add(1);
    }

    /// A report of `want`: a push (`pushed`) or a reply.
    pub(super) fn report(&mut self, want: Want, pushed: bool) {
        if pushed {
            self.bump_push(want);
        } else {
            self.bump(want);
        }
    }

    /// A GET of `want` is about to go out; its reply is owed. Call before sending, as the reply
    /// can come before the send returns.
    pub(super) fn expect(&mut self, want: Want) {
        self.forget_expired();
        let now = Instant::now();
        let forget = now
            .checked_add(GET_WINDOW)
            .and_then(|t| t.checked_add(OWED_FORGET))
            .unwrap_or(now);
        self.owed.push((want, forget));
    }

    /// How many replies of `want` are owed.
    pub(super) fn owed(&mut self, want: Want) -> u32 {
        self.forget_expired();
        let count = self.owed.iter().filter(|(owed, _)| *owed == want).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// The newest owed GET of `want` is given up: a write's own read-back whose window closed
    /// while an older reply was paid, which means the device dropped one request of the two.
    pub(super) fn forgive_newest(&mut self, want: Want) {
        if let Some(at) = self.owed.iter().rposition(|(owed, _)| *owed == want) {
            self.owed.remove(at);
        }
    }
}

pub(super) fn freshness(pushed: bool, now: Timestamp) -> Freshness {
    if pushed {
        Freshness::Live { received_at: now }
    } else {
        Freshness::Snapshot { read_at: now }
    }
}

/// Marks a reading `Unsupported` when the model lacks the feature; otherwise, if `error` is
/// given, the reading becomes that error. A supported reading is left alone when `error` is
/// `None`.
pub(super) fn gate<T>(
    reading: &mut Reading<T>,
    supported: bool,
    feature: &str,
    model: &ModelEntry,
    error: Option<&ReadError>,
) {
    if !supported {
        *reading = unsupported(feature, model);
    } else if let Some(error) = error {
        *reading = Reading::Error(error.clone());
    }
}

pub(super) fn unsupported<T>(feature: &str, model: &ModelEntry) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("{feature} is not on {}", model.name),
    }
}

/// The battery requests a model needs (`_getCurrentState`: single, dual, case).
pub(super) fn battery_kinds(parts: &[Part]) -> Vec<BatteryKind> {
    let mut kinds = Vec::new();
    for part in parts {
        let kind = match part {
            Part::Single => BatteryKind::Single,
            Part::Left | Part::Right => BatteryKind::Dual,
            Part::Case => BatteryKind::Case,
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

pub(super) fn parts_of(kind: BatteryKind) -> &'static [Part] {
    match kind {
        BatteryKind::Single => &[Part::Single],
        BatteryKind::Dual => &[Part::Left, Part::Right],
        BatteryKind::Case => &[Part::Case],
    }
}

/// Battery kind codes (`sonyConfig.js` `BatteryType`).
pub(super) fn battery_kind(code: u8) -> Option<BatteryKind> {
    match code {
        0x00 => Some(BatteryKind::Single),
        0x01 => Some(BatteryKind::Dual),
        0x02 => Some(BatteryKind::Case),
        _ => None,
    }
}

/// As [`read_error`], for a message whose text field is `what` (the generic text error names the
/// firmware version).
pub(super) fn text_read_error(error: &MessageError, what: &'static str) -> ReadError {
    match error {
        MessageError::BadUtf8 => ReadError::InvalidValue { what, raw: 0 },
        MessageError::Empty
        | MessageError::TooShort { .. }
        | MessageError::OutOfRange { .. }
        | MessageError::UnknownMode { .. }
        | MessageError::NotOnModel { .. }
        | MessageError::NotListed { .. }
        | MessageError::NotPorted { .. } => read_error(error),
    }
}

pub(super) fn read_error(error: &MessageError) -> ReadError {
    match error {
        MessageError::OutOfRange { what, raw } => ReadError::InvalidValue {
            what,
            raw: u32::from(*raw),
        },
        MessageError::TooShort { len, .. } => ReadError::InvalidValue {
            what: "message length",
            raw: u32::try_from(*len).unwrap_or(u32::MAX),
        },
        MessageError::UnknownMode { m0, m1, m2 } => ReadError::InvalidValue {
            what: "listening mode",
            raw: u32::from_be_bytes([0, *m0, *m1, *m2]),
        },
        MessageError::BadUtf8 => ReadError::InvalidValue {
            what: "firmware version text",
            raw: 0,
        },
        MessageError::Empty => ReadError::InvalidValue {
            what: "message",
            raw: 0,
        },
        MessageError::NotOnModel { what }
        | MessageError::NotListed { what }
        | MessageError::NotPorted { what } => ReadError::InvalidValue { what, raw: 0 },
    }
}

/// The typed error for a support list (`07`) that did not decode: the device replied, so it is
/// never `NoReply` (rules A1 and A3). A wrong length names the length received.
pub(super) fn support_read_error(error: &MessageError) -> ReadError {
    match error {
        MessageError::TooShort { len, .. } => ReadError::InvalidValue {
            what: "support list length",
            raw: u32::try_from(*len).unwrap_or(u32::MAX),
        },
        MessageError::Empty
        | MessageError::OutOfRange { .. }
        | MessageError::UnknownMode { .. }
        | MessageError::BadUtf8
        | MessageError::NotOnModel { .. }
        | MessageError::NotListed { .. }
        | MessageError::NotPorted { .. } => read_error(error),
    }
}

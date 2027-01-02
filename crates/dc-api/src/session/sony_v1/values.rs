// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading bookkeeping for the Sony session (v1 and v2): what is awaited, and how readings change.

use dc_core::{Freshness, Part, ReadError, Reading, Timestamp};
use dc_protocol::model::ModelEntry;
use dc_protocol::sony::listed::Listed;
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
    /// The touch sensor function of each earbud (v2 only).
    TouchFunctions,
    /// Which functions each earbud can have (v2 only).
    TouchChoices,
    /// The noise control cycle (v2 only).
    NcCycle,
    /// A setting the device lists itself (v2 only); the one its answer is read with.
    Listed(Listed),
    /// What a general setting is (v2 only).
    GeneralName(u8),
    /// Whether a way of listening could be turned on now (v2 only).
    ListedAvailable(Listed),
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
    touch_functions: u32,
    nc_cycle: u32,
    /// Those of what only some devices list.
    listed: Vec<(Want, u32)>,
    /// The GETs asked for whose reply has not come, oldest first. A GET has no
    /// identity on the wire, so a reply after its 5 s cannot be told from the answer to a later
    /// GET or to a write's read-back: a write is decided only by the reply that comes after every
    /// reply owed when it was sent (rule A5). Owed GETs never block a write.
    /// Each entry carries the instant it is forgotten (its 5 s window plus [`OWED_FORGET`]): a
    /// reply later than that is not a realistic event, so a dropped reply heals.
    owed: Vec<Owed>,
    /// The number the next owed GET gets.
    next_seq: u64,
    /// Ghosts: the setting and until when an owed GET forgotten before its natural time could
    /// still be answered.
    ghosts: Vec<(Want, Instant)>,
    /// Short ghosts of writes that ended unanswered after a quarantine (Ruling 3b-d): they hold a
    /// write undecided but never make it leave one (Ruling 3b-e).
    short_ghosts: Vec<(Want, Instant)>,
}

/// One owed GET: its setting, its number in the order sent and when it is forgotten.
#[derive(Debug)]
struct Owed {
    want: Want,
    seq: u64,
    forget: Instant,
    /// When it would be forgotten with no hand-over or forgiveness: its expiry plus
    /// [`OWED_FORGET`]. An entry forgotten before that leaves a ghost (Amendment 3b).
    natural: Instant,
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
            Want::TouchFunctions => &mut self.touch_functions,
            Want::NcCycle => &mut self.nc_cycle,
            Want::TouchChoices
            | Want::Listed(_)
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => {
                let at = self.listed.iter().position(|(w, _)| *w == want);
                let at = at.unwrap_or_else(|| {
                    self.listed.push((want, 0));
                    self.listed.len().saturating_sub(1)
                });
                // The entry was found or pushed just above; the fallback is never used.
                match self.listed.get_mut(at) {
                    Some((_, count)) => count,
                    None => &mut self.nc_cycle,
                }
            }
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
            Want::TouchFunctions => self.touch_functions,
            Want::NcCycle => self.nc_cycle,
            Want::TouchChoices
            | Want::Listed(_)
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => self
                .listed
                .iter()
                .find(|(w, _)| *w == want)
                .map_or(0, |(_, count)| *count),
        }
    }

    /// A reply (or an undecodable report, which may be one) arrived: counted, and it pays off
    /// the oldest owed GET of `want`. An expired GET stays owed until a reply pays it, and one
    /// reply never pays off several.
    pub(super) fn bump(&mut self, want: Want) {
        self.bump_push(want);
        self.forget_expired();
        if let Some(at) = self.owed.iter().position(|owed| owed.want == want) {
            let paid = self.owed.remove(at);
            // The debt clock does not roll forward: the entry now at the front is forgotten no
            // later than the paid one would have been (Amendment 3).
            if let Some(next) = self.owed.iter_mut().skip(at).find(|owed| owed.want == want) {
                next.forget = next.forget.min(paid.forget);
            }
        }
    }

    /// Owed GETs older than their forget time are dropped.
    fn forget_expired(&mut self) {
        let now = Instant::now();
        for owed in &self.owed {
            if owed.forget <= now && owed.natural > now {
                self.ghosts.push((owed.want, owed.natural));
            }
        }
        self.owed.retain(|owed| owed.forget > now);
        self.ghosts.retain(|(_, until)| *until > now);
        self.short_ghosts.retain(|(_, until)| *until > now);
    }

    /// Whether a ghost of `want` is live: an entry of that setting was forgotten early and its
    /// late reply may still come, so no reply confirms a write of it (Amendment 3b).
    ///
    /// Returns `(held, read_ghost)`: `held` for any ghost, `read_ghost` when a forgotten read's
    /// ghost (not a write's short one) is live, which is what lets the write leave a short ghost
    /// of its own (Ruling 3b-e).
    pub(super) fn quarantined(&mut self, want: Want) -> (bool, bool) {
        self.forget_expired();
        let read = self.ghosts.iter().any(|(ghost, _)| *ghost == want);
        let short = self.short_ghosts.iter().any(|(ghost, _)| *ghost == want);
        (read || short, read)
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
        self.owed.push(Owed {
            want,
            seq: self.next_seq,
            forget,
            natural: forget,
        });
        self.next_seq = self.next_seq.wrapping_add(1);
    }

    /// The number the next owed GET gets: a write that notes it before its read-back GET counts
    /// as its gate the owed GETs numbered below it.
    pub(super) fn mark(&self) -> u64 {
        self.next_seq
    }

    /// How many GETs of `want` numbered below `mark` are still owed (not forgotten).
    pub(super) fn owed_before(&self, want: Want, mark: u64) -> u32 {
        let now = Instant::now();
        let count = self
            .owed
            .iter()
            .filter(|owed| owed.want == want && owed.seq < mark && owed.forget > now)
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// A write of `want` ended unanswered after a reply was quarantined for it: a ghost for one
    /// more reply timeout (Ruling 3b-d).
    pub(super) fn ghost(&mut self, want: Want) {
        let now = Instant::now();
        let until = now.checked_add(GET_WINDOW).unwrap_or(now);
        self.short_ghosts.push((want, until));
    }

    /// The GET numbered `mark` was a write's read-back that closed undecided after an older reply
    /// was paid: it stays owed for 5 s more, so a late reply to it pays that entry and does not
    /// settle the next write, and a dropped one costs at most one more `NotConfirmed`.
    pub(super) fn forgive(&mut self, want: Want, mark: u64) {
        let soon = Instant::now()
            .checked_add(GET_WINDOW)
            .unwrap_or_else(Instant::now);
        for owed in &mut self.owed {
            if owed.want == want && owed.seq >= mark && owed.forget > soon {
                owed.forget = soon;
            }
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
            Part::Left | Part::Right | Part::FirstEarbud | Part::SecondEarbud => BatteryKind::Dual,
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
        | MessageError::NotPorted { .. }
        | MessageError::Disabled { .. }
        | MessageError::NeverSent { .. }
        | MessageError::NotSent
        | MessageError::CurrentUnknown { .. } => read_error(error),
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
        | MessageError::NotPorted { what }
        | MessageError::CurrentUnknown { what } => ReadError::InvalidValue { what, raw: 0 },
        // Refusals are about what we send, never about a reply, so they do not arise when
        // decoding; if one did, it is not a value the device gave.
        MessageError::Disabled { reason } => ReadError::InvalidValue {
            what: reason,
            raw: 0,
        },
        MessageError::NeverSent { name, .. } => ReadError::InvalidValue { what: name, raw: 0 },
        MessageError::NotSent => ReadError::InvalidValue {
            what: "command not sent",
            raw: 0,
        },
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
        | MessageError::NotPorted { .. }
        | MessageError::Disabled { .. }
        | MessageError::NeverSent { .. }
        | MessageError::NotSent
        | MessageError::CurrentUnknown { .. } => read_error(error),
    }
}

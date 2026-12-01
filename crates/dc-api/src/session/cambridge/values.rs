// Derived from BudsLink cambridgeBuds/cambridgeBudsSocket.js (reply handlers :143-265), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The mapping from decoded messages to readings, and what the session keeps privately to build
//! writes on (the raw gesture entries and the two halves of the equalizer reading).
//!
//! Rules (plan calls 1, 2, 4 and 9):
//! - A reading of a setting that has a write pending stays pending under a report, unless the
//!   report is the reply to the write's own confirming GET ([`Settle::Yes`]): then it is
//!   `Confirmed` when it is the target, else `NotConfirmed` showing what the device reported. A
//!   reply that answered a read, or a late one ([`Settle::Report`]) becomes its last confirmed value; a push or
//!   a SET reply changes nothing.
//! - A battery level of 0xFF is `Error(NotReported)`, above 100 `Error(InvalidValue)`, and a part
//!   missing from a reply keeps its previous reading. `charging` is never known.
//! - A value that did not decode (`BadLength`, a toggle byte of 2) is `Error(InvalidValue)` and
//!   changes nothing else.

use dc_core::{Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::cambridge::messages::{Message, Request, ValueError};
use dc_protocol::cambridge::models::CambridgeModel;
use dc_protocol::cambridge::touch::action_of;
use dc_protocol::cambridge::values::{BatteryId, EqGains, EqSlot, Gesture, Side};

use crate::DeviceSnapshot;
use crate::cambridge_snapshot::{CambridgeEq, CambridgeReadings, parts};

/// The level a part reports when it has none.
const NOT_AVAILABLE: u8 = 0xFF;

/// What a report is for the reading it lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Settle {
    /// A push or a SET reply: it never touches a reading with a write pending.
    No,
    /// A reply that answered a read (an older GET of the same key than the write's own): what the
    /// device reported, so a reading with a write pending keeps it as its last confirmed value,
    /// and stays pending.
    Report,
    /// The reply to a write's confirming GET. `Some(verdict)` is the session's own comparison (for
    /// a value the reading does not hold, such as raw gesture entries); `None` compares the
    /// reported value with the one requested.
    Yes(Option<bool>),
}

/// What the session keeps beyond the snapshot: the raw halves a write is built from.
#[derive(Debug, Default)]
pub(super) struct Local {
    /// The selected equalizer slot, as last reported on this link.
    eq_slot: Option<(EqSlot, Freshness)>,
    /// The user bands, as last reported on this link.
    eq_bands: Option<(EqGains, Freshness)>,
    /// The raw entries of each gesture, in the order single, double, triple, long.
    gestures: [Option<(Vec<u16>, Freshness)>; 4],
}

fn index(gesture: Gesture) -> usize {
    match gesture {
        Gesture::Single => 0,
        Gesture::Double => 1,
        Gesture::Triple => 2,
        Gesture::Long => 3,
    }
}

impl Local {
    /// The entries of `gesture` as the device reported them on this link.
    pub(super) fn entries(&self, gesture: Gesture) -> Option<&[u16]> {
        self.gestures
            .get(index(gesture))
            .and_then(Option::as_ref)
            .map(|(entries, _)| entries.as_slice())
    }

    fn set_gesture(&mut self, gesture: Gesture, entries: Option<(Vec<u16>, Freshness)>) {
        if let Some(slot) = self.gestures.get_mut(index(gesture)) {
            *slot = entries;
        }
    }
}

/// The older of two freshnesses (the one that vouches for less).
fn older(a: Freshness, b: Freshness) -> Freshness {
    fn at(f: Freshness) -> i64 {
        match f {
            Freshness::Live { received_at } => received_at.as_millis(),
            Freshness::Snapshot { read_at } => read_at.as_millis(),
            Freshness::Stale { since } => since.as_millis(),
        }
    }
    if at(a) <= at(b) { a } else { b }
}

/// Puts a report on a writable reading.
fn put<T: PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    freshness: Freshness,
    settle: Settle,
) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = match (old, settle) {
        (
            Reading::Value {
                value:
                    WriteState::Pending {
                        requested, since, ..
                    },
                ..
            },
            Settle::Report,
        ) => Reading::Value {
            value: WriteState::Pending {
                requested,
                last_confirmed: value,
                since,
            },
            freshness,
        },
        (
            Reading::Value {
                value:
                    WriteState::Pending {
                        requested,
                        last_confirmed,
                        since,
                    },
                freshness: kept,
            },
            Settle::No,
        ) => Reading::Value {
            value: WriteState::Pending {
                requested,
                last_confirmed,
                since,
            },
            freshness: kept,
        },
        (
            Reading::Value {
                value: WriteState::Pending { requested, .. },
                ..
            },
            Settle::Yes(verdict),
        ) => {
            let equal = verdict.unwrap_or(requested == value);
            let state = if equal {
                WriteState::Confirmed(value)
            } else {
                WriteState::NotConfirmed {
                    requested,
                    last_confirmed: value,
                }
            };
            Reading::Value {
                value: state,
                freshness,
            }
        }
        (_, Settle::No | Settle::Report | Settle::Yes(_)) => Reading::Value {
            value: WriteState::Confirmed(value),
            freshness,
        },
    };
}

/// Replaces a writable reading by `error`, unless a write is pending on it (that write has its
/// own timer).
fn fail<T>(reading: &mut Reading<WriteState<T>>, error: ReadError) {
    if !matches!(
        reading,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ) {
        *reading = Reading::Error(error);
    }
}

fn fail_plain<T>(reading: &mut Reading<T>, error: ReadError) {
    if !matches!(reading, Reading::Unsupported { .. }) {
        *reading = Reading::Error(error);
    }
}

fn level_reading(level: u8, freshness: Freshness) -> Reading<Battery> {
    if level == NOT_AVAILABLE {
        return Reading::Error(ReadError::NotReported);
    }
    match Percent::new(level) {
        Some(percent) => Reading::Value {
            value: Battery {
                percent,
                charging: None,
            },
            freshness,
        },
        None => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(level),
        }),
    }
}

/// Sets the reading of one battery part, keeping the model's part order.
fn set_part(s: &mut DeviceSnapshot, model: &CambridgeModel, part: Part, reading: Reading<Battery>) {
    let order = parts(model);
    if !order.contains(&part) {
        return;
    }
    match s.battery.iter_mut().find(|p| p.part == part) {
        Some(entry) => entry.reading = reading,
        None => s.battery.push(PartReading { part, reading }),
    }
    s.battery
        .sort_by_key(|p| order.iter().position(|q| *q == p.part));
}

fn touch_mut(
    c: &mut CambridgeReadings,
    side: Side,
    gesture: Gesture,
) -> Option<&mut Reading<WriteState<dc_protocol::cambridge::values::TouchAction>>> {
    c.touch
        .iter_mut()
        .find(|t| t.side == side && t.gesture == gesture)
        .map(|t| &mut t.action)
}

/// The reply to our battery GET omits the parts it does not report. A part that has no answer on
/// this link yet (not read yet, or only a value of the previous link) is then not reported; a part
/// this link already answered keeps its reading (plan call 4). A push or anything but a battery
/// reply changes nothing here.
pub(super) fn battery_answered(s: &mut DeviceSnapshot, model: &CambridgeModel, message: &Message) {
    let Message::Battery(levels) = message else {
        return;
    };
    for part in parts(model).iter().copied() {
        let named = levels.iter().any(|(id, _)| match id {
            BatteryId::Left => part == Part::Left,
            BatteryId::Right => part == Part::Right,
            BatteryId::Case => part == Part::Case,
            BatteryId::Single | BatteryId::Unknown(_) => false,
        });
        if named {
            continue;
        }
        let unanswered = s.battery.iter().find(|p| p.part == part).is_none_or(|p| {
            matches!(
                p.reading,
                Reading::Error(ReadError::NotReadYet)
                    | Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
            )
        });
        if unanswered {
            set_part(s, model, part, Reading::Error(ReadError::NotReported));
        }
    }
}

/// The device reported the equalizer slot `slot` as the first step of a write: a pending
/// equalizer reading now has that slot as its last confirmed value (the bands are the ones last
/// confirmed), so a time-out after this step does not show the old slot.
pub(super) fn slot_confirmed(s: &mut DeviceSnapshot, slot: EqSlot) {
    if let Some(Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        ..
    }) = s.cambridge.as_mut().map(|c| &mut c.eq)
    {
        last_confirmed.slot = slot;
    }
}

/// Applies a decoded message to the snapshot. `freshness` is `Snapshot` for the reply to a GET we
/// sent and `Live` for a push or a reply nobody waits for.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per message; each is a line or two"
)]
pub(super) fn apply(
    s: &mut DeviceSnapshot,
    model: &CambridgeModel,
    local: &mut Local,
    message: Message,
    freshness: Freshness,
    settle: Settle,
) {
    match message {
        Message::AppVersion(Ok(text)) => {
            s.firmware = Reading::Value {
                value: text,
                freshness,
            };
        }
        Message::AppVersion(Err(ValueError::NotAscii | ValueError::NotAToggle(_))) => {
            s.firmware = Reading::Error(ReadError::InvalidValue {
                what: "firmware text",
                raw: 0,
            });
        }
        Message::Battery(levels) => {
            for (id, level) in levels {
                let part = match id {
                    BatteryId::Left => Part::Left,
                    BatteryId::Right => Part::Right,
                    BatteryId::Case => Part::Case,
                    // No part of a pair of earbuds is a single battery; an unnamed id is not ours.
                    BatteryId::Single | BatteryId::Unknown(_) => continue,
                };
                set_part(s, model, part, level_reading(level, freshness));
            }
        }
        Message::StatusBattery { left, right, case } => {
            set_part(s, model, Part::Left, level_reading(left, freshness));
            set_part(s, model, Part::Right, level_reading(right, freshness));
            set_part(s, model, Part::Case, level_reading(case, freshness));
        }
        Message::EqSlot(slot) => {
            local.eq_slot = Some((slot, freshness));
            compose_eq(s, local, settle);
        }
        Message::EqBands(gains) => {
            local.eq_bands = Some((gains, freshness));
            compose_eq(s, local, settle);
        }
        // Notifications only queue a read; the session does that.
        Message::EqBandsChanged | Message::GestureChanged(_) | Message::Unknown { .. } => {}
        Message::Gesture { gesture, entries } => {
            let Some(c) = s.cambridge.as_mut() else {
                return;
            };
            for side in [Side::Left, Side::Right] {
                if let Some(reading) = touch_mut(c, side, gesture) {
                    put(reading, action_of(&entries, side), freshness, settle);
                }
            }
            local.set_gesture(gesture, Some((entries, freshness)));
        }
        Message::NoiseControl { mode, .. } => {
            if let Some(c) = s.cambridge.as_mut() {
                put(&mut c.noise_control, mode, freshness, settle);
            }
        }
        Message::VoicePrompt { value, .. } => {
            if let Some(c) = s.cambridge.as_mut() {
                put(&mut c.voice_prompt, value, freshness, settle);
            }
        }
        Message::AutoPowerOff { minutes, .. } => {
            if let Some(c) = s.cambridge.as_mut() {
                put(&mut c.auto_power_off, minutes, freshness, settle);
            }
        }
        Message::Toggle { toggle, value, .. } => {
            let Some(c) = s.cambridge.as_mut() else {
                return;
            };
            let reading = toggle_mut(c, toggle);
            match value {
                Ok(on) => put(reading, on, freshness, settle),
                Err(ValueError::NotAToggle(raw)) => fail(
                    reading,
                    ReadError::InvalidValue {
                        what: "setting",
                        raw: u32::from(raw),
                    },
                ),
                Err(ValueError::NotAscii) => fail(
                    reading,
                    ReadError::InvalidValue {
                        what: "setting",
                        raw: 0,
                    },
                ),
            }
        }
        Message::Ldac(on) => {
            if let Some(c) = s.cambridge.as_mut() {
                c.ldac = Reading::Value {
                    value: on,
                    freshness,
                };
            }
        }
    }
}

fn toggle_mut(
    c: &mut CambridgeReadings,
    toggle: dc_protocol::cambridge::messages::Toggle,
) -> &mut Reading<WriteState<bool>> {
    use dc_protocol::cambridge::messages::Toggle;
    match toggle {
        Toggle::DynamicEq => &mut c.dynamic_eq,
        Toggle::GamingMode => &mut c.gaming_mode,
        Toggle::WearDetection => &mut c.wear_detection,
        Toggle::Mono => &mut c.mono,
        Toggle::Sleep => &mut c.sleep_mode,
    }
}

/// The equalizer reading is the slot and the bands together, as old as the older of the two.
fn compose_eq(s: &mut DeviceSnapshot, local: &Local, settle: Settle) {
    let (Some((slot, a)), Some((gains, b))) = (local.eq_slot, local.eq_bands) else {
        return;
    };
    if let Some(c) = s.cambridge.as_mut() {
        put(&mut c.eq, CambridgeEq { slot, gains }, older(a, b), settle);
    }
}

/// A GET got no reply, or one that did not decode: the reading it was for says so.
pub(super) fn fail_request(
    s: &mut DeviceSnapshot,
    local: &mut Local,
    request: &Request,
    error: &ReadError,
) {
    let error = error.clone();
    match request {
        Request::GetAppVersion => s.firmware = Reading::Error(error),
        Request::GetBattery => {
            for part in &mut s.battery {
                part.reading = Reading::Error(error.clone());
            }
        }
        Request::GetEqSlot => {
            local.eq_slot = None;
            if let Some(c) = s.cambridge.as_mut() {
                fail(&mut c.eq, error);
            }
        }
        Request::GetEqBands => {
            local.eq_bands = None;
            if let Some(c) = s.cambridge.as_mut() {
                fail(&mut c.eq, error);
            }
        }
        Request::GetGesture(gesture) => {
            local.set_gesture(*gesture, None);
            if let Some(c) = s.cambridge.as_mut() {
                for side in [Side::Left, Side::Right] {
                    if let Some(reading) = touch_mut(c, side, *gesture) {
                        fail(reading, error.clone());
                    }
                }
            }
        }
        Request::GetNoiseControl => {
            if let Some(c) = s.cambridge.as_mut() {
                fail(&mut c.noise_control, error);
            }
        }
        Request::GetVoicePrompt => {
            if let Some(c) = s.cambridge.as_mut() {
                fail(&mut c.voice_prompt, error);
            }
        }
        Request::GetAutoPowerOff => {
            if let Some(c) = s.cambridge.as_mut() {
                fail(&mut c.auto_power_off, error);
            }
        }
        Request::GetDynamicEq => fail_toggle(
            s,
            dc_protocol::cambridge::messages::Toggle::DynamicEq,
            error,
        ),
        Request::GetGamingMode => fail_toggle(
            s,
            dc_protocol::cambridge::messages::Toggle::GamingMode,
            error,
        ),
        Request::GetWearDetection => fail_toggle(
            s,
            dc_protocol::cambridge::messages::Toggle::WearDetection,
            error,
        ),
        Request::GetMono => fail_toggle(s, dc_protocol::cambridge::messages::Toggle::Mono, error),
        Request::GetSleep => fail_toggle(s, dc_protocol::cambridge::messages::Toggle::Sleep, error),
        Request::GetCodecs => {
            if let Some(c) = s.cambridge.as_mut() {
                fail_plain(&mut c.ldac, error);
            }
        }
        // Not GETs: nothing waits for a reply.
        Request::CsrHello
        | Request::SetTransportInfo
        | Request::RegisterNotification(_)
        | Request::SetEqSlot(_)
        | Request::SetEqBands(_)
        | Request::SetGesture(..)
        | Request::SetNoiseControl(_)
        | Request::SetVoicePrompt(_)
        | Request::SetAutoPowerOff(_)
        | Request::SetToggle(..)
        | Request::SetLdac(_) => {}
    }
}

fn fail_toggle(
    s: &mut DeviceSnapshot,
    toggle: dc_protocol::cambridge::messages::Toggle,
    error: ReadError,
) {
    if let Some(c) = s.cambridge.as_mut() {
        fail(toggle_mut(c, toggle), error);
    }
}

/// A new link starts: a reading that said the device was not connected, that another app held
/// the channel, or that the device did not report it, is now "not read yet" (this link asks again). Values of the previous link stay (they are stale).
pub(super) fn not_yet(s: &mut DeviceSnapshot) {
    fn retry<T>(reading: &mut Reading<T>) {
        if matches!(
            reading,
            Reading::Error(
                ReadError::NotConnected | ReadError::ControlChannelBusy | ReadError::NotReported
            )
        ) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
    for part in &mut s.battery {
        retry(&mut part.reading);
    }
    retry(&mut s.firmware);
    if let Some(c) = s.cambridge.as_mut() {
        retry(&mut c.noise_control);
        retry(&mut c.eq);
        retry(&mut c.dynamic_eq);
        retry(&mut c.gaming_mode);
        retry(&mut c.wear_detection);
        retry(&mut c.mono);
        retry(&mut c.sleep_mode);
        retry(&mut c.voice_prompt);
        retry(&mut c.auto_power_off);
        retry(&mut c.ldac);
        for t in &mut c.touch {
            retry(&mut t.action);
        }
    }
}

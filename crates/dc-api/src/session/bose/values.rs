// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js
// (`_handleMessage` :158-359, battery and charging :510-571) and boseBudsDevice.js (battery and
// charging use :776-784, :827-829), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The pure mapping from Bose messages to snapshot readings, and the passes the session runs over
//! them (stale, not-busy, no reply, unsupported). No I/O, no clock: the caller says when.
//!
//! Rules (plan calls 2, 4, 9, 10):
//! - A battery of 0, or of 255 (a part that is absent), is `Error(NotReported)`, any other above 100
//!   `Error(InvalidValue)`.
//! - A left earbud reported as not in the ear is `Error(NotReported)`: no source shows that a model
//!   sets that bit (`docs/bose-id-audit.md`).
//! - The equalizer is never `Live` on a model that does not push it.
//! - A record for a part the model lacks, or with an unknown bud id, is ignored.
//! - Charging goes to the single battery of headphones; one that arrives before the level is held
//!   and attached when the level arrives. On earbuds it is unknown: what upstream shows as the case
//!   charging follows the earbuds being in the case (`docs/bose-id-audit.md`).
//! - Every setting is observed as the confirmed value with the frame's freshness.

use dc_core::{
    Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp, WriteState,
};
use dc_protocol::bose::messages::{BatteryRecord, BudId, ChargeState, Message, function as f};
use dc_protocol::bose::models::{BoseModel, BoseModelId};
use dc_protocol::bose::own::{FUNCTIONS, Shortcut};
use tracing::debug;

use crate::DeviceSnapshot;
use crate::bose_snapshot::{BoseReadings, BoseShortcut, Has, audio_mode};
use crate::session::reading::{observe, time_out, update};

/// Why a GET the device answered with an ERROR frame has no reading.
pub(crate) const DEVICE_ERROR_REASON: &str = "the device reported an error for this request";

/// A reading of the snapshot a pass can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Firmware,
    Battery,
    InEar,
    Eq,
    Anr,
    AudioMode,
    Cnc,
    Spatial,
    Multipoint,
    Sidetone,
    AutoAnswer,
    AutoPause,
    AutoTransparency,
    VoicePrompts,
    AutoPowerOff,
    /// The switches of one function.
    Own(u16),
    Shortcut,
}

/// The reading a function answers, if it is one of those.
pub(crate) fn field_of(function: u16) -> Option<Field> {
    Some(match function {
        f::FIRMWARE => Field::Firmware,
        f::BATTERY => Field::Battery,
        f::IN_EAR => Field::InEar,
        f::EQ => Field::Eq,
        f::ANR => Field::Anr,
        f::AUDIO_MODE_CURRENT => Field::AudioMode,
        f::CNC => Field::Cnc,
        f::SPATIAL => Field::Spatial,
        f::DUAL_CONNECTION => Field::Multipoint,
        f::SIDETONE => Field::Sidetone,
        f::AUTO_ANSWER => Field::AutoAnswer,
        f::AUTO_PAUSE => Field::AutoPause,
        f::AUTO_TRANSPARENCY => Field::AutoTransparency,
        f::VOICE_PROMPTS => Field::VoicePrompts,
        f::AUTO_POWER_OFF => Field::AutoPowerOff,
        f::BUTTONS => Field::Shortcut,
        _ if FUNCTIONS.contains(&function) => Field::Own(function),
        _ => return None,
    })
}

/// The function a message is about, if it is about one.
pub(crate) fn function_of(message: &Message) -> u16 {
    match message {
        Message::Firmware(_) => f::FIRMWARE,
        Message::Battery(_) => f::BATTERY,
        Message::Charging(_) => f::CHARGING,
        Message::InEar { .. } => f::IN_EAR,
        Message::Eq(_) => f::EQ,
        Message::Anr(_) => f::ANR,
        Message::AudioMode(_) => f::AUDIO_MODE_CURRENT,
        Message::Cnc(_) => f::CNC,
        Message::Spatial(_) => f::SPATIAL,
        Message::DualConnection(_) => f::DUAL_CONNECTION,
        Message::Sidetone(_) => f::SIDETONE,
        Message::AutoAnswer(_) => f::AUTO_ANSWER,
        Message::AutoPause(_) => f::AUTO_PAUSE,
        Message::AutoTransparency(_) => f::AUTO_TRANSPARENCY,
        Message::VoicePrompts(_) => f::VOICE_PROMPTS,
        Message::AutoPowerOff(_) => f::AUTO_POWER_OFF,
        Message::Shortcut(_) => f::BUTTONS,
        // Never empty; 0 is no function.
        Message::Own(all) => all.first().map_or(0, |(own, _)| own.function()),
        Message::Notifications(_) => f::NOTIFICATIONS,
        Message::DeviceError { function, .. }
        | Message::Ignored { function, .. }
        | Message::Unknown { function, .. } => *function,
    }
}

/// A pass over readings.
pub(crate) trait Visitor {
    /// A reading that cannot be written.
    fn reading<T>(&mut self, reading: &mut Reading<T>);

    /// A setting; by default as any other reading.
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        self.reading(reading);
    }
}

/// Runs `v` over one field of `s`.
pub(crate) fn visit_field(s: &mut DeviceSnapshot, field: Field, v: &mut impl Visitor) {
    match field {
        Field::Firmware => v.reading(&mut s.firmware),
        Field::Battery => {
            for part in &mut s.battery {
                v.reading(&mut part.reading);
            }
        }
        Field::InEar => {
            if let Some(b) = s.bose.as_mut() {
                for part in &mut b.in_ear {
                    v.reading(&mut part.reading);
                }
            }
        }
        Field::Eq => with(s, |b| v.write(&mut b.eq)),
        Field::Anr => with(s, |b| v.write(&mut b.anr)),
        Field::AudioMode => with(s, |b| v.write(&mut b.audio_mode)),
        Field::Cnc => with(s, |b| v.write(&mut b.noise_cancelling)),
        Field::Spatial => with(s, |b| v.write(&mut b.spatial)),
        Field::Multipoint => with(s, |b| v.write(&mut b.multipoint)),
        Field::Sidetone => with(s, |b| v.write(&mut b.sidetone)),
        Field::AutoAnswer => with(s, |b| v.write(&mut b.auto_answer)),
        Field::AutoPause => with(s, |b| v.write(&mut b.auto_pause)),
        Field::AutoTransparency => with(s, |b| v.write(&mut b.auto_transparency)),
        Field::VoicePrompts => with(s, |b| v.write(&mut b.voice_prompts)),
        Field::AutoPowerOff => with(s, |b| v.write(&mut b.auto_power_off)),
        Field::Own(function) => with(s, |b| {
            for (own, reading) in &mut b.own {
                if own.function() == function {
                    v.write(reading);
                }
            }
        }),
        Field::Shortcut => with(s, |b| {
            for shortcut in &mut b.shortcuts {
                v.write(&mut shortcut.action);
            }
        }),
    }
}

fn with(s: &mut DeviceSnapshot, f: impl FnOnce(&mut BoseReadings)) {
    if let Some(b) = s.bose.as_mut() {
        f(b);
    }
}

/// Every field, in a fixed order.
const FIELDS: [Field; 16] = [
    Field::Firmware,
    Field::Battery,
    Field::InEar,
    Field::Eq,
    Field::Anr,
    Field::AudioMode,
    Field::Cnc,
    Field::Spatial,
    Field::Multipoint,
    Field::Sidetone,
    Field::AutoAnswer,
    Field::AutoPause,
    Field::AutoTransparency,
    Field::VoicePrompts,
    Field::AutoPowerOff,
    Field::Shortcut,
];

/// Runs `v` over every reading of `s` the session owns.
pub(crate) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visitor) {
    let own = FUNCTIONS.into_iter().map(Field::Own);
    for field in FIELDS.into_iter().chain(own) {
        visit_field(s, field, v);
    }
}

/// The link dropped at `.0`: a pending write is not confirmed and every value is stale.
pub(crate) struct Stale(pub(crate) Timestamp);

impl Visitor for Stale {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        update(reading, |r| r.make_stale(self.0));
    }

    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        update(reading, time_out);
        self.reading(reading);
    }
}

/// The link is up and this session has not been answered yet, so a reading that says the device
/// is not connected, or that another app holds the control channel, is about an earlier state
/// and is false now: it goes back to "not read on this link yet" (rule A1).
pub(crate) struct NotBusy;

impl Visitor for NotBusy {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        if matches!(
            reading,
            Reading::Error(
                ReadError::ControlChannelBusy
                    | ReadError::HeldBySystem
                    | ReadError::ConnectionRefused
                    | ReadError::NotConnected
            )
        ) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
}

/// The device did not answer: a reading with no current value of this link becomes
/// `Error(NoReply)`. A reason that is not about the link (not reported, invalid value,
/// unsupported) stays.
pub(crate) struct NoReply;

impl Visitor for NoReply {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        let unanswered = match reading {
            Reading::Value { freshness, .. } => matches!(freshness, Freshness::Stale { .. }),
            Reading::Error(error) => match error {
                ReadError::NotConnected
                | ReadError::ControlChannelBusy
                | ReadError::HeldBySystem
                | ReadError::ConnectionRefused
                | ReadError::NotReadYet
                | ReadError::LinkDropped
                | ReadError::NoReply => true,
                ReadError::ModelNotRecognised
                | ReadError::FeatureNotOnModel
                | ReadError::NotReported
                | ReadError::InvalidValue { .. } => false,
            },
            Reading::Unsupported { .. } => false,
        };
        if unanswered {
            *reading = Reading::Error(ReadError::NoReply);
        }
    }
}

/// The device answered a GET with an ERROR frame: it does not have this reading.
pub(crate) struct Unavailable;

impl Visitor for Unavailable {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        *reading = Reading::Unsupported {
            reason: DEVICE_ERROR_REASON.to_owned(),
        };
    }
}

/// Why a GET whose reply was not one we read has no reading.
pub(crate) const NOT_READ_REASON: &str = "the device sent a reply this app does not read";

/// The device answered a GET with a reply that could not be decoded: the reading is an invalid
/// value, never blank (plan call 2).
pub(crate) struct Invalid {
    pub(crate) what: &'static str,
    pub(crate) raw: u32,
}

impl Visitor for Invalid {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        *reading = Reading::Error(ReadError::InvalidValue {
            what: self.what,
            raw: self.raw,
        });
    }
}

/// The device answered a GET with a reply this app does not read (an empty payload, or an
/// operator or function it ignores).
pub(crate) struct NotRead;

impl Visitor for NotRead {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        *reading = Reading::Unsupported {
            reason: NOT_READ_REASON.to_owned(),
        };
    }
}

fn part_of(model: &BoseModel, bud: BudId) -> Option<Part> {
    let part = match bud {
        BudId::Single => Part::Single,
        BudId::Right => Part::Right,
        BudId::Left => Part::Left,
        BudId::Case => Part::Case,
        BudId::Unknown(_) => return None,
    };
    model.parts.contains(&part).then_some(part)
}

/// The level of a part that is absent (`docs/bose-id-audit.md`).
const ABSENT: u8 = 0xFF;

/// Whether the model does not push an equalizer changed by another app: observed on a
/// `QuietComfort` Headphones (`BudsLink` issue 163).
pub(crate) fn eq_not_pushed(model: &BoseModel) -> bool {
    model.id == BoseModelId::QcHeadphones
}

/// A battery level: 0 and [`ABSENT`] are "no reading", above 100 is not a percentage.
fn level(level: u8, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    if level == 0 || level == ABSENT {
        return Reading::Error(ReadError::NotReported);
    }
    match Percent::new(level) {
        Some(percent) => Reading::Value {
            value: Battery { percent, charging },
            freshness,
        },
        None => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(level),
        }),
    }
}

fn set_part(
    battery: &mut Vec<PartReading<Battery>>,
    order: &[Part],
    part: Part,
    reading: Reading<Battery>,
) {
    match battery.iter_mut().find(|p| p.part == part) {
        Some(entry) => entry.reading = reading,
        None => battery.push(PartReading { part, reading }),
    }
    battery.sort_by_key(|p| order.iter().position(|q| *q == p.part));
}

fn apply_record(
    s: &mut DeviceSnapshot,
    model: &BoseModel,
    record: BatteryRecord,
    charging: Option<bool>,
    freshness: Freshness,
) {
    let Some(part) = part_of(model, record.bud) else {
        debug!(
            level = record.level,
            "battery record for a part this model lacks ignored"
        );
        return;
    };
    let held = if part == Part::Single { charging } else { None };
    set_part(
        &mut s.battery,
        model.parts,
        part,
        level(record.level, held, freshness),
    );
}

/// A battery reply that answered our GET did not name these parts of the model: they are "not
/// reported" on this link, never "not read yet" (a missing row, or an empty reply).
pub(crate) fn battery_unnamed(
    s: &mut DeviceSnapshot,
    model: &BoseModel,
    records: &[BatteryRecord],
) {
    for part in model.parts {
        if !records.iter().any(|r| part_of(model, r.bud) == Some(*part)) {
            set_part(
                &mut s.battery,
                model.parts,
                *part,
                Reading::Error(ReadError::NotReported),
            );
        }
    }
}

/// Attaches a charging report to the single battery, if it has a level.
fn attach_charging(s: &mut DeviceSnapshot, charging: Option<bool>, freshness: Freshness) {
    if let Some(entry) = s.battery.iter_mut().find(|p| p.part == Part::Single)
        && let Reading::Value {
            value,
            freshness: kept,
        } = &mut entry.reading
    {
        value.charging = charging;
        *kept = freshness;
    }
}

/// Applies `message` to the snapshot. `charging` is the last charging report, held until the
/// level it belongs to arrives.
pub(crate) fn apply(
    s: &mut DeviceSnapshot,
    model: &BoseModel,
    message: &Message,
    freshness: Freshness,
    charging: &mut Option<bool>,
) {
    match message {
        Message::Firmware(version) => {
            s.firmware = Reading::Value {
                value: version.clone(),
                freshness,
            };
        }
        Message::Battery(records) => {
            for record in records {
                apply_record(s, model, *record, *charging, freshness);
            }
        }
        Message::Charging(state) => {
            *charging = match state {
                ChargeState::Charging => Some(true),
                ChargeState::NotCharging => Some(false),
                ChargeState::Unknown(_) => None,
            };
            attach_charging(s, *charging, freshness);
        }
        Message::InEar { .. }
        | Message::Eq(_)
        | Message::Anr(_)
        | Message::AudioMode(_)
        | Message::Cnc(_)
        | Message::Spatial(_)
        | Message::DualConnection(_)
        | Message::Sidetone(_)
        | Message::AutoAnswer(_)
        | Message::AutoPause(_)
        | Message::AutoTransparency(_)
        | Message::VoicePrompts(_)
        | Message::AutoPowerOff(_) => apply_setting(s, model, message, freshness),
        Message::Own(all) => with(s, |b| {
            for (own, on) in all {
                let reading = b.own.entry(*own).or_insert(NOT_READ_YET);
                observe(reading, *on, freshness);
            }
        }),
        Message::Shortcut(told) => with(s, |b| apply_shortcut(b, told, freshness)),
        // Logged by the session; they carry no reading.
        Message::Notifications(_)
        | Message::DeviceError { .. }
        | Message::Ignored { .. }
        | Message::Unknown { .. } => {}
    }
}

/// What a setting has before its first value.
pub(super) const NOT_READ_YET: Reading<WriteState<bool>> = Reading::Error(ReadError::NotReadYet);

fn apply_shortcut(b: &mut BoseReadings, told: &Shortcut, freshness: Freshness) {
    let known = b.shortcuts.iter().position(|s| s.button == told.button);
    let at = known.unwrap_or(b.shortcuts.len());
    if known.is_none() {
        b.shortcuts.push(BoseShortcut {
            button: told.button,
            press: told.press,
            offered: Vec::new(),
            action: Reading::Error(ReadError::NotReadYet),
        });
    }
    if let Some(shortcut) = b.shortcuts.get_mut(at) {
        shortcut.press = told.press;
        shortcut.offered.clone_from(&told.offered);
        observe(&mut shortcut.action, told.action, freshness);
    }
}

fn in_ear(b: &mut BoseReadings, left: bool, right: bool, freshness: Freshness) {
    for part in &mut b.in_ear {
        let value = match part.part {
            // On the Sport Earbuds the left bit never changed, so a clear one is no news.
            Part::Left if !left => {
                part.reading = Reading::Error(ReadError::NotReported);
                continue;
            }
            Part::Left => true,
            Part::Right => right,
            Part::Single | Part::Case | Part::FirstEarbud | Part::SecondEarbud => continue,
        };
        part.reading = Reading::Value { value, freshness };
    }
}

/// Applies a message about a setting or the in-ear state.
fn apply_setting(
    s: &mut DeviceSnapshot,
    model: &BoseModel,
    message: &Message,
    freshness: Freshness,
) {
    let has = Has::of(model);
    match message {
        Message::InEar { left, right } => with(s, |b| in_ear(b, *left, *right, freshness)),
        Message::Eq(bands) if has.eq => {
            // "Live" would promise that a later change is pushed too.
            let freshness = match freshness {
                Freshness::Live { received_at } if eq_not_pushed(model) => Freshness::Snapshot {
                    read_at: received_at,
                },
                Freshness::Live { .. } | Freshness::Snapshot { .. } | Freshness::Stale { .. } => {
                    freshness
                }
            };
            with(s, |b| observe(&mut b.eq, bands.clone(), freshness));
        }
        Message::Anr(mode) if has.anr => with(s, |b| observe(&mut b.anr, *mode, freshness)),
        Message::AudioMode(index) if has.audio_mode => with(s, |b| {
            observe(&mut b.audio_mode, audio_mode(model, *index), freshness);
        }),
        Message::Cnc(cnc) if has.noise_cancelling => {
            with(s, |b| observe(&mut b.noise_cancelling, *cnc, freshness));
        }
        Message::Spatial(mode) if has.spatial => {
            with(s, |b| observe(&mut b.spatial, *mode, freshness));
        }
        Message::DualConnection(on) if has.multipoint => {
            with(s, |b| observe(&mut b.multipoint, *on, freshness));
        }
        Message::Sidetone(v) if has.sidetone => {
            with(s, |b| observe(&mut b.sidetone, *v, freshness));
        }
        Message::AutoAnswer(on) if has.auto_answer => {
            with(s, |b| observe(&mut b.auto_answer, *on, freshness));
        }
        Message::AutoPause(on) if has.auto_pause => {
            with(s, |b| observe(&mut b.auto_pause, *on, freshness));
        }
        Message::AutoTransparency(on) if has.auto_transparency => {
            with(s, |b| observe(&mut b.auto_transparency, *on, freshness));
        }
        Message::VoicePrompts(v) if has.voice_prompts => {
            with(s, |b| observe(&mut b.voice_prompts, *v, freshness));
        }
        Message::AutoPowerOff(m) if has.auto_power_off => {
            with(s, |b| observe(&mut b.auto_power_off, *m, freshness));
        }
        // A model without the feature never has it applied (the decoder gates on the same table).
        Message::Eq(_)
        | Message::Anr(_)
        | Message::AudioMode(_)
        | Message::Cnc(_)
        | Message::Spatial(_)
        | Message::DualConnection(_)
        | Message::Sidetone(_)
        | Message::AutoAnswer(_)
        | Message::AutoPause(_)
        | Message::AutoTransparency(_)
        | Message::VoicePrompts(_)
        | Message::AutoPowerOff(_) => debug!("report for a feature this model lacks ignored"),
        // Handled by `apply`, or logged by the session; they carry no setting.
        Message::Firmware(_)
        | Message::Battery(_)
        | Message::Charging(_)
        | Message::Notifications(_)
        | Message::Shortcut(_)
        | Message::Own(_)
        | Message::DeviceError { .. }
        | Message::Ignored { .. }
        | Message::Unknown { .. } => {}
    }
}

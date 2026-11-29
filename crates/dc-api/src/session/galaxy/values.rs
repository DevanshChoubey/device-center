// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (_processBattery
// :251-293, _parseStatusUpdate :507-524, _parseExtendedStatusUpdate :526-690), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The pure mapping from Galaxy status messages to snapshot readings, and the passes the session
//! runs over every reading (stale, not-busy, no reply). No I/O, no clock: the caller says when.
//!
//! Rules (plan calls 5, 7, 8, 9):
//! - A field the firmware's revision does not carry, or the payload is too short for, is
//!   `Unsupported { reason: "not reported by this firmware" }`.
//! - A byte outside the field's allowed values is `Error(InvalidValue)`, never clamped.
//! - A bud at level 0, or a case at 0 or above 100, is `Error(NotReported)` (upstream treats
//!   both as disconnected, `_processBattery`). A bud above 100 is `Error(InvalidValue)`.
//! - Charging is unknown: the Pro has no charging state.
//! - A model without the feature keeps the `Unsupported` it started with.

use dc_core::{
    Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp, WriteState,
};
use dc_protocol::galaxy::messages::{
    ExtendedStatus, Field, NoiseControl, StatusUpdate, TouchAndHold, Wear, WearState,
};
use dc_protocol::galaxy::models::GalaxyModel;

use crate::DeviceSnapshot;
use crate::galaxy_snapshot::{GalaxyReadings, Has, TouchHold, parts, touch_lock_ported};

/// Why a field has no reading when the firmware does not send it.
const NOT_REPORTED_BY_FIRMWARE: &str = "not reported by this firmware";

/// Replaces a reading in place with `f` of it.
fn update<T>(reading: &mut Reading<T>, f: impl FnOnce(Reading<T>) -> Reading<T>) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = f(old);
}

/// The device reported `value`: it is the confirmed value now (`WriteState::observe`, which
/// keeps a pending write of the same reading pending until the value matches).
fn observe<T: PartialEq>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    update(reading, |old| match old {
        Reading::Value { value: state, .. } => Reading::Value {
            value: state.observe(value),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => Reading::Value {
            value: WriteState::Confirmed(value),
            freshness,
        },
    });
}

/// The field's value, or the reading that says why there is none.
fn lacks<T, U>(field: Field<T>, what: &'static str) -> Result<T, Reading<U>> {
    match field {
        Field::Present(value) => Ok(value),
        Field::Absent | Field::NotInRevision => Err(Reading::Unsupported {
            reason: NOT_REPORTED_BY_FIRMWARE.to_owned(),
        }),
        Field::OutOfRange { raw } => Err(Reading::Error(ReadError::InvalidValue {
            what,
            raw: u32::from(raw),
        })),
    }
}

/// A read-only reading from a field.
fn plain<T, U>(
    field: Field<T>,
    what: &'static str,
    freshness: Freshness,
    map: impl FnOnce(T) -> U,
) -> Reading<U> {
    match lacks(field, what) {
        Ok(value) => Reading::Value {
            value: map(value),
            freshness,
        },
        Err(reading) => reading,
    }
}

/// A setting from a field: skipped when the model lacks it (the reading keeps its
/// `Unsupported`), else observed as the confirmed value or replaced by the reason it has none.
fn setting<T, U: PartialEq>(
    reading: &mut Reading<WriteState<U>>,
    has: bool,
    field: Field<T>,
    what: &'static str,
    freshness: Freshness,
    map: impl FnOnce(T) -> U,
) {
    if !has {
        return;
    }
    match lacks(field, what) {
        Ok(value) => observe(reading, map(value), freshness),
        Err(gap) => *reading = gap,
    }
}

/// A bud's battery: 0 is not connected, above 100 is not a percentage.
fn bud_level(level: u8, freshness: Freshness) -> Reading<Battery> {
    if level == 0 {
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

/// The case's battery: 0 is no case, above 100 is "no reading" (upstream defaults it to 255).
fn case_level(level: u8, freshness: Freshness) -> Reading<Battery> {
    match Percent::new(level) {
        Some(percent) if level != 0 => Reading::Value {
            value: Battery {
                percent,
                charging: None,
            },
            freshness,
        },
        Some(_) | None => Reading::Error(ReadError::NotReported),
    }
}

fn battery_field(
    field: Field<u8>,
    freshness: Freshness,
    level: fn(u8, Freshness) -> Reading<Battery>,
) -> Reading<Battery> {
    match lacks(field, "battery level") {
        Ok(value) => level(value, freshness),
        Err(reading) => reading,
    }
}

/// Sets the reading of one battery part, keeping the model's part order.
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

fn set_wear(g: &mut GalaxyReadings, part: Part, reading: Reading<WearState>) {
    if let Some(entry) = g.wear.iter_mut().find(|p| p.part == part) {
        entry.reading = reading;
    }
}

/// The batteries of both buds and (on a model with a case) the case.
fn set_batteries(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    left: Reading<Battery>,
    right: Reading<Battery>,
    case: Reading<Battery>,
) {
    let order = parts(model);
    set_part(&mut s.battery, order, Part::Left, left);
    set_part(&mut s.battery, order, Part::Right, right);
    if order.contains(&Part::Case) {
        set_part(&mut s.battery, order, Part::Case, case);
    }
}

/// An extended status: every reading it carries. `freshness` says whether it answered our 0x61
/// (`Snapshot`) or the device pushed it (`Live`).
#[expect(
    clippy::too_many_lines,
    reason = "one statement per field of the status, all named so none can be skipped unseen"
)]
pub(super) fn apply_extended(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    status: &ExtendedStatus,
    freshness: Freshness,
) {
    // Every field is named, so a field added to the message cannot be skipped unseen.
    let ExtendedStatus {
        revision: _,
        left,
        right,
        wear,
        case,
        eq,
        touch_lock,
        touch,
        noise_control,
        noise_cycle,
        ambient_level,
        anc_level,
        detect_conversations,
        conversation_timeout,
        stereo_balance,
        outside_double_tap,
        one_earbud,
        ambient_custom,
        sidetone,
    } = *status;
    set_batteries(
        s,
        model,
        battery_field(left, freshness, bud_level),
        battery_field(right, freshness, bud_level),
        battery_field(case, freshness, case_level),
    );
    // The device answers, but firmware only ever comes from a 0x68 push (plan call 7): until one
    // arrives it was not reported, which is not "no reply" and not "not connected".
    if !matches!(s.firmware, Reading::Value { .. }) {
        s.firmware = Reading::Error(ReadError::NotReported);
    }
    let Some(g) = s.galaxy.as_mut() else {
        return;
    };
    let has = Has::of(model);
    set_wear(
        g,
        Part::Left,
        plain(wear, "wear state", freshness, |w: Wear| w.left),
    );
    set_wear(
        g,
        Part::Right,
        plain(wear, "wear state", freshness, |w: Wear| w.right),
    );
    setting(
        &mut g.noise_control,
        has.noise_control,
        noise_control,
        "noise control",
        freshness,
        |v| v,
    );
    setting(
        &mut g.ambient_level,
        has.ambient_level,
        ambient_level,
        "ambient level",
        freshness,
        |v| v,
    );
    setting(
        &mut g.anc_level,
        has.anc_level,
        anc_level,
        "noise-cancelling level",
        freshness,
        |v| v,
    );
    setting(
        &mut g.noise_cycle,
        has.noise_cycle,
        noise_cycle,
        "noise cycle",
        freshness,
        |v| v,
    );
    setting(
        &mut g.detect_conversations,
        has.detect_conversations,
        detect_conversations,
        "voice detection",
        freshness,
        |v| v,
    );
    setting(
        &mut g.conversation_timeout,
        has.conversation_timeout,
        conversation_timeout,
        "conversation timeout",
        freshness,
        |v| v,
    );
    setting(&mut g.eq, true, eq, "equalizer", freshness, |v| v);
    setting(
        &mut g.stereo_balance,
        has.stereo_balance,
        stereo_balance,
        "stereo balance",
        freshness,
        |v| v,
    );
    setting(
        &mut g.touch_lock,
        touch_lock_ported(&model.caps),
        touch_lock,
        "touch lock",
        freshness,
        |v| v,
    );
    setting(
        &mut g.touch_and_hold,
        true,
        touch,
        "touch and hold",
        freshness,
        |raw| touch_hold(model, raw),
    );
    setting(
        &mut g.sidetone,
        has.sidetone,
        sidetone,
        "sidetone",
        freshness,
        |v| v,
    );
    setting(
        &mut g.one_earbud,
        has.one_earbud,
        one_earbud,
        "noise control with one earbud",
        freshness,
        |v| v,
    );
    setting(
        &mut g.outside_double_tap,
        has.outside_double_tap,
        outside_double_tap,
        "double tap for volume",
        freshness,
        |v| v,
    );
    setting(
        &mut g.ambient_custom,
        has.ambient_custom,
        ambient_custom,
        "custom ambient sound",
        freshness,
        |v| v,
    );
}

/// The raw touch-and-hold options of both buds, through the model's touch table. A number the
/// table does not list is kept as `Unknown(raw)`.
fn touch_hold(model: &GalaxyModel, raw: TouchAndHold) -> TouchHold {
    TouchHold {
        left: model.touch.action(raw.left),
        right: model.touch.action(raw.right),
    }
}

/// A battery and wear push (0x60): the three batteries and both wear states, as pushed.
pub(super) fn apply_status_update(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    update: StatusUpdate,
    freshness: Freshness,
) {
    let StatusUpdate {
        left,
        right,
        wear,
        case,
    } = update;
    set_batteries(
        s,
        model,
        bud_level(left, freshness),
        bud_level(right, freshness),
        case_level(case, freshness),
    );
    if let Some(g) = s.galaxy.as_mut() {
        set_wear(
            g,
            Part::Left,
            Reading::Value {
                value: wear.left,
                freshness,
            },
        );
        set_wear(
            g,
            Part::Right,
            Reading::Value {
                value: wear.right,
                freshness,
            },
        );
    }
}

/// The noise control mode changed (0x77).
pub(super) fn apply_noise_control(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    mode: NoiseControl,
    freshness: Freshness,
) {
    if let Some(g) = s.galaxy.as_mut().filter(|_| Has::of(model).noise_control) {
        observe(&mut g.noise_control, mode, freshness);
    }
}

/// The ambient level changed (0x84).
pub(super) fn apply_ambient_level(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    level: u8,
    freshness: Freshness,
) {
    if let Some(g) = s.galaxy.as_mut().filter(|_| Has::of(model).ambient_level) {
        observe(&mut g.ambient_level, level, freshness);
    }
}

/// The touchpad lock changed (0x90).
pub(super) fn apply_touch_lock(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    locked: bool,
    freshness: Freshness,
) {
    if let Some(g) = s.galaxy.as_mut().filter(|_| touch_lock_ported(&model.caps)) {
        observe(&mut g.touch_lock, locked, freshness);
    }
}

/// The touch-and-hold options changed (0x92).
pub(super) fn apply_touch(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    raw: TouchAndHold,
    freshness: Freshness,
) {
    if let Some(g) = s.galaxy.as_mut() {
        observe(&mut g.touch_and_hold, touch_hold(model, raw), freshness);
    }
}

/// The firmware version (0x68).
pub(super) fn apply_firmware(s: &mut DeviceSnapshot, version: String, freshness: Freshness) {
    s.firmware = Reading::Value {
        value: version,
        freshness,
    };
}

/// A pass over every reading the session owns: the batteries, the firmware, the wear states and
/// the settings. The Sony-only fields of a Galaxy device are `Unsupported` for good and are not
/// visited.
pub(super) trait Visitor {
    /// A reading that cannot be written.
    fn reading<T>(&mut self, reading: &mut Reading<T>);

    /// A setting; by default as any other reading.
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        self.reading(reading);
    }
}

/// Runs `v` over every reading of `s`.
pub(super) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visitor) {
    for part in &mut s.battery {
        v.reading(&mut part.reading);
    }
    v.reading(&mut s.firmware);
    if let Some(g) = s.galaxy.as_mut() {
        // Every field is named, so a reading added to `GalaxyReadings` cannot be missed.
        let GalaxyReadings {
            wear,
            noise_control,
            ambient_level,
            anc_level,
            noise_cycle,
            detect_conversations,
            conversation_timeout,
            eq,
            stereo_balance,
            touch_lock,
            touch_and_hold,
            sidetone,
            one_earbud,
            outside_double_tap,
            ambient_custom,
        } = g;
        for part in wear {
            v.reading(&mut part.reading);
        }
        v.write(noise_control);
        v.write(ambient_level);
        v.write(anc_level);
        v.write(noise_cycle);
        v.write(detect_conversations);
        v.write(conversation_timeout);
        v.write(eq);
        v.write(stereo_balance);
        v.write(touch_lock);
        v.write(touch_and_hold);
        v.write(sidetone);
        v.write(one_earbud);
        v.write(outside_double_tap);
        v.write(ambient_custom);
    }
}

/// The link dropped at `.0`: a pending write is not confirmed and every value is stale.
pub(super) struct Stale(pub(super) Timestamp);

impl Visitor for Stale {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        update(reading, |r| r.make_stale(self.0));
    }

    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        update(reading, |r| match r {
            Reading::Value { value, freshness } => Reading::Value {
                value: value.time_out(),
                freshness,
            },
            Reading::Unsupported { .. } | Reading::Error(_) => r,
        });
        self.reading(reading);
    }
}

/// This session holds the control channel, so a reading that says another app holds it is
/// false: it goes back to "not read on this link yet".
pub(super) struct NotBusy;

impl Visitor for NotBusy {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(ReadError::ControlChannelBusy)) {
            *reading = Reading::Error(ReadError::NotConnected);
        }
    }
}

/// The device did not answer the extended status request: every reading that has no current
/// value of this link becomes `Error(NoReply)`. A value a push already delivered stays, and so
/// does a reason that is not about the link (not reported, invalid value, unsupported).
pub(super) struct NoReply;

impl Visitor for NoReply {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        let unanswered = match reading {
            Reading::Value { freshness, .. } => matches!(freshness, Freshness::Stale { .. }),
            Reading::Error(error) => match error {
                ReadError::NotConnected
                | ReadError::ControlChannelBusy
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

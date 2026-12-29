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
//! - A case at 0 in a 0x61 is that message not knowing the case: a level already read on this link
//!   stays, with the time it was read (rule A2). See [`case_known`].
//! - A field the model's status message does not carry (`Field::NotInLayout`) is `Unsupported`
//!   with [`NOT_IN_LAYOUT`], which does not blame the firmware; it never replaces a value a push
//!   delivered, and a write waiting on it is left to its own window.
//! - Charging is what the message that carries the battery says (`Battery.charging`): a message
//!   without a charging byte gives `None` (unknown), never `Some(false)`. The battery of a part is
//!   replaced as a whole by each message, so a charging flag from an older message is never kept
//!   beside a newer percentage (it would carry the newer time, rule A2).
//! - A model without the feature keeps the `Unsupported` it started with.

use dc_core::{
    Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp, WriteState,
};
use dc_protocol::galaxy::messages::{
    Charging, ExtendedStatus, Field, GalaxyCurve, Message, NoiseControl, StatusUpdate,
    TouchAndHold, Wear, WearState,
};
use dc_protocol::galaxy::models::{GalaxyModel, GalaxyModelId};

use crate::DeviceSnapshot;
use crate::galaxy_snapshot::{
    GalaxyMore, GalaxyReadings, Has, TouchHold, parts, touch_lock_ported,
};
use crate::session::reading::{observe, time_out, update};

/// Why a field has no reading when the firmware does not send it.
const NOT_REPORTED_BY_FIRMWARE: &str = "not reported by this firmware";
/// Why a field has no reading when the model's status message has no byte for it (or the sources
/// disagree on its place). It says nothing about the firmware.
pub(crate) const NOT_IN_LAYOUT: &str = "this model's status does not carry it";

/// The field's value, or the reading that says why there is none.
fn lacks<T, U>(field: Field<T>, what: &'static str) -> Result<T, Reading<U>> {
    match field {
        Field::Present(value) => Ok(value),
        Field::Absent | Field::NotInRevision => Err(Reading::Unsupported {
            reason: NOT_REPORTED_BY_FIRMWARE.to_owned(),
        }),
        Field::NotInLayout => Err(Reading::Unsupported {
            reason: NOT_IN_LAYOUT.to_owned(),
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
    if matches!(field, Field::NotInLayout) {
        // This status says nothing about the setting: a value a push delivered (or a write
        // waiting on one) stays as it is; with none, the reading says why this message has none.
        if !matches!(reading, Reading::Value { .. }) {
            *reading = Reading::Unsupported {
                reason: NOT_IN_LAYOUT.to_owned(),
            };
        }
        return;
    }
    match lacks(field, what) {
        Ok(value) => observe(reading, map(value), freshness),
        Err(gap) => *reading = gap,
    }
}

/// A bud's battery: 0 is not connected, above 100 is not a percentage. `charging` is what the
/// same message said about this bud, `None` when it said nothing.
fn bud_level(level: u8, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    if level == 0 {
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

/// The case's battery: 0 is no case, above 100 is "no reading" (upstream defaults it to 255).
/// `charging` is what the same message said about the case, `None` when it said nothing.
fn case_level(level: u8, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    match Percent::new(level) {
        Some(percent) if level != 0 => Reading::Value {
            value: Battery { percent, charging },
            freshness,
        },
        Some(_) | None => Reading::Error(ReadError::NotReported),
    }
}

/// What a battery of one part says about charging, from the charging byte of the message it came
/// in, if the message had one.
struct ChargingOf(Option<Charging>);

impl ChargingOf {
    /// From a status field: only a byte that was read counts; every other field is "unknown".
    fn of_field(field: Field<Charging>) -> Self {
        match field {
            Field::Present(charging) => Self(Some(charging)),
            Field::Absent
            | Field::NotInRevision
            | Field::NotInLayout
            | Field::OutOfRange { .. } => Self(None),
        }
    }

    fn left(&self) -> Option<bool> {
        self.0.map(|c| c.left)
    }

    fn right(&self) -> Option<bool> {
        self.0.map(|c| c.right)
    }

    fn case(&self) -> Option<bool> {
        self.0.map(|c| c.case)
    }
}

fn battery_field(
    field: Field<u8>,
    charging: Option<bool>,
    freshness: Freshness,
    level: fn(u8, Option<bool>, Freshness) -> Reading<Battery>,
) -> Reading<Battery> {
    match lacks(field, "battery level") {
        Ok(value) => level(value, charging, freshness),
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

/// The batteries of both buds and, on a model with a case battery, the case. A model without one
/// never gets a case part, whatever the message says. `case` is `None` when the message has no
/// case byte: the case keeps the reading it has, with the time it was read (rule A2).
fn set_batteries(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    left: Reading<Battery>,
    right: Reading<Battery>,
    case: Option<Reading<Battery>>,
) {
    let order = parts(model);
    set_part(&mut s.battery, order, Part::Left, left);
    set_part(&mut s.battery, order, Part::Right, right);
    if let Some(case) = case.filter(|_| order.contains(&Part::Case)) {
        set_part(&mut s.battery, order, Part::Case, case);
    }
}

/// Whether the case has a level read on this link: a `Stale` one is from the link before.
fn case_known(s: &DeviceSnapshot) -> bool {
    s.battery.iter().any(|p| {
        p.part == Part::Case
            && matches!(
                p.reading,
                Reading::Value {
                    freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                    ..
                }
            )
    })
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
        low_latency,
        charging,
        switches,
        kept,
    } = *status;
    let charging = ChargingOf::of_field(charging);
    // observed: hmarquez-solutions/omarchy-buds 74fde21, buds4pro-capture-2.log: a Buds4 Pro pushes
    // case 100 in a 0x60 and 14 s later 0 in a 0x61. A Buds3 Pro owner reports the same
    // (jcarmog/galaxybook-settings 277defa, PLAN.md:75).
    let case = if matches!(case, Field::Present(0)) && case_known(s) {
        None
    } else {
        Some(battery_field(case, charging.case(), freshness, case_level))
    };
    set_batteries(
        s,
        model,
        battery_field(left, charging.left(), freshness, bud_level),
        battery_field(right, charging.right(), freshness, bud_level),
        case,
    );
    // The device answers, but firmware comes only from a 0x68 push or the reply to the 0x26 we
    // send after the first status: until one arrives it was not reported, which is not "no reply"
    // and not "not connected".
    // A value left Stale by the previous link is not this link's: it counts as missing.
    if !matches!(
        s.firmware,
        Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
    ) {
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
        touch_lock_ported(model),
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
    setting(
        &mut g.low_latency,
        has.low_latency,
        low_latency,
        "low latency",
        freshness,
        |v| v,
    );
    for (switch, reading) in &mut g.more.switches {
        let field = switches.get(*switch);
        setting(reading, true, field, switch.name(), freshness, |v| v);
    }
    g.more.kept = kept;
    // The curve comes in a message of its own, asked for once: until then it was not reported.
    if let Some(curve) = g.more.curve.as_mut()
        && !matches!(
            curve,
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                ..
            }
        )
    {
        *curve = Reading::Error(ReadError::NotReported);
    }
}

/// The own equalizer curve, in the reply to our 0x69.
pub(super) fn apply_curve(s: &mut DeviceSnapshot, curve: GalaxyCurve, freshness: Freshness) {
    if let Some(reading) = s.galaxy.as_mut().and_then(|g| g.more.curve.as_mut()) {
        observe(reading, curve, freshness);
    }
}

/// The raw touch-and-hold options of both buds, through the model's touch table. A number the
/// table does not list is kept as `Unknown(raw)`.
pub(super) fn touch_hold(model: &GalaxyModel, raw: TouchAndHold) -> TouchHold {
    TouchHold {
        left: model.touch.action(raw.left),
        right: model.touch.action(raw.right),
    }
}

/// The revision a 0x61 carried, if it did.
pub(super) fn revision_of(status: &ExtendedStatus) -> Option<u8> {
    match status.revision {
        Field::Present(revision) => Some(revision),
        Field::Absent | Field::NotInRevision | Field::NotInLayout | Field::OutOfRange { .. } => {
            None
        }
    }
}

/// The 0x60 push with the charging byte kept only where it is known to mean charging. The push has
/// no revision: on the Buds2 the byte means something from revision 10 and on the Buds2 Pro from
/// revision 11 (the same gates as the 0x61 field), so with a lower revision, or none seen yet on
/// this link, it is dropped and charging stays unknown. Other models are not gated.
pub(super) fn trusted_charging(
    model: &GalaxyModel,
    revision: Option<u8>,
    update: StatusUpdate,
) -> StatusUpdate {
    let first = match model.id {
        GalaxyModelId::Buds2 => Some(10),
        GalaxyModelId::Buds2Pro => Some(11),
        GalaxyModelId::BudsPro
        | GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsFe
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => None,
    };
    match first {
        Some(first) if revision.is_none_or(|r| r < first) => StatusUpdate {
            charging: None,
            ..update
        },
        Some(_) | None => update,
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
        charging,
    } = update;
    let charging = ChargingOf(charging);
    set_batteries(
        s,
        model,
        bud_level(left, charging.left(), freshness),
        bud_level(right, charging.right(), freshness),
        case.map(|level| case_level(level, charging.case(), freshness)),
    );
    if let Some(g) = s.galaxy.as_mut() {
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

/// The mode an on/off push (0x81 ambient sound, 0x9B noise cancelling) reports, on a model whose
/// only form of noise control it is: ambient sound on the Buds and Buds+, noise cancelling on the
/// Buds Live. On every other model, and for every other message, `None`: nothing is applied.
///
/// derived-upstream: galaxyBudsSocket.js `_processAmbientMode` :328-340 (`ambientSound` and not
/// `noiseControl`), `_processNCOnOff` :359-371 (`noiseCancellation` and not `noiseControl`), c7d169b;
/// PairFree `docs/samsung/PROTOCOL.md` section 3 (129 for the Buds and Buds+, 155 for the Live), 46e760b.
pub(super) fn pushed_mode(model: &GalaxyModel, message: &Message) -> Option<NoiseControl> {
    let caps = &model.caps;
    match message {
        Message::AmbientOn(on) if caps.ambient_sound && !caps.noise_control => Some(if *on {
            NoiseControl::Ambient
        } else {
            NoiseControl::Off
        }),
        Message::NoiseReduction(on) if caps.noise_cancellation && !caps.noise_control => {
            Some(if *on {
                NoiseControl::NoiseReduction
            } else {
                NoiseControl::Off
            })
        }
        Message::ExtendedStatus(_)
        | Message::Status(_)
        | Message::NoiseControl(_)
        | Message::AmbientOn(_)
        | Message::AmbientLevel(_)
        | Message::NoiseReduction(_)
        | Message::TouchLock(_)
        | Message::Touch(_)
        | Message::Firmware(_)
        | Message::FirmwareRead(_)
        | Message::Curve(_)
        | Message::FindStopped
        | Message::Ack { .. }
        | Message::Unknown { .. } => None,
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
    if let Some(g) = s.galaxy.as_mut().filter(|_| touch_lock_ported(model)) {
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

/// The firmware version (a 0x68 push, or the reply to our 0x26).
pub(super) fn apply_firmware(s: &mut DeviceSnapshot, version: String, freshness: Freshness) {
    s.firmware = Reading::Value {
        value: version,
        freshness,
    };
}

/// A pass over every reading the session owns: the batteries, the firmware, the wear states and
/// the settings. The Sony-only fields of a Galaxy device are `Unsupported` for good and are not
/// visited.
pub(crate) trait Visitor {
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
        visit_galaxy(g, v);
    }
}

/// Runs `v` over every Galaxy-specific reading: the wear states and the settings.
pub(crate) fn visit_galaxy(g: &mut GalaxyReadings, v: &mut impl Visitor) {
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
        low_latency,
        more,
        // What this app sent, not a reading: `find` keeps it.
        find: _,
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
    v.write(low_latency);
    let GalaxyMore {
        switches,
        curve,
        kept: _,
    } = more;
    for reading in switches.values_mut() {
        v.write(reading);
    }
    if let Some(curve) = curve {
        v.write(curve);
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

/// The device went silent at `.0` with the link still up: every value is stale, a pending write
/// stays pending (its own window decides it).
pub(crate) struct StaleKeepingWrites(pub(crate) Timestamp);

impl Visitor for StaleKeepingWrites {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        update(reading, |r| r.make_stale(self.0));
    }
}

/// The link is up and this session has not been answered yet, so a reading that says the device
/// is not connected, or that another app holds the control channel, is about an earlier state
/// and is false now: it goes back to "not read on this link yet" (rule A1). Any other reading is
/// left alone.
pub(super) struct NotBusy;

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

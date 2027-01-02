// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (_handleState :133-171, _emitBattery :335-347, _emitSettings :234-253, _emitTouchControls :276-289, _readStateString :349-359, _handleDualDevices :173-181), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The pure mapping from Soundcore messages to snapshot readings, and the passes the session runs
//! over every reading (not busy, no reply). No I/O, no clock: the caller says when.
//!
//! Rules (owner ruling 4, cross-brand rulings):
//! - A battery level of 0 is `Error(NotReported)`, never 0%, unless the model's scale starts at one
//!   step; above the model's maximum it is `Error(InvalidValue)`. A level is shown as its share of
//!   the model's steps (upstream: 5 steps of 20 percent), or not at all when the scale is not known.
//! - Charging comes from the two bytes after the earbud levels: 1 charging, 0 not charging,
//!   anything else unknown, as when the state has none. The case has no charging byte, so it is
//!   unknown.
//! - A flag byte other than 0 or 1 is `Error(InvalidValue)`, never read as on or off.
//! - A reply that does not decode is a typed `InvalidValue`, never "not read yet".
//! - A state of another length than the ported layout is `Unsupported` with the length.

use dc_core::{Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::soundcore::eq::{EqError, EqState, Equalizer};
use dc_protocol::soundcore::guard::carried_off;
use dc_protocol::soundcore::messages::{
    CycleSet, EarbudPresence, FieldError, ModesFormat, RefreshRate, SoundModes, SoundcoreHost,
    State, VolumeLimit,
};
use dc_protocol::soundcore::models::{
    Body, Feature, FirmwareRange, Flag, SoundcoreModel, SoundcoreModelId,
};

use super::write::{HEAR_ID_ON, HEARING_TEST, NO_CHANNEL, hearing_off};
use crate::DeviceSnapshot;
use crate::session::reading::observe;
use crate::soundcore::{
    FlagReading, GestureReading, ReportedOff, SoundcoreReadings, battery_gap, gap_of,
};

/// A reading with this reason.
fn invalid<T>(what: &'static str, raw: u8) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    })
}

/// `raw` as a switch: 0 off, 1 on, anything else a typed error.
fn switch(raw: u8, what: &'static str) -> Result<bool, ReadError> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(ReadError::InvalidValue {
            what,
            raw: u32::from(other),
        }),
    }
}

fn setting_bool(
    reading: &mut Reading<WriteState<bool>>,
    raw: u8,
    what: &'static str,
    freshness: Freshness,
) {
    match switch(raw, what) {
        Ok(on) => observe(reading, on, freshness),
        Err(error) => *reading = Reading::Error(error),
    }
}

/// A battery level of `raw` as a reading: `raw` and the model's offset make the steps, of `max`.
fn battery(
    raw: u8,
    (offset, max): (u8, u8),
    charging: Option<bool>,
    freshness: Freshness,
) -> Reading<Battery> {
    let steps = raw.saturating_add(offset);
    if steps == 0 {
        return Reading::Error(ReadError::NotReported);
    }
    if steps > max {
        return invalid("battery level", raw);
    }
    // upstream scales a level of 0..=max to a fifth of 100 per step (`batteryMaxLevel`)
    let percent = u16::from(steps)
        .saturating_mul(100)
        .checked_div(u16::from(max))
        .and_then(|p| u8::try_from(p).ok())
        .and_then(Percent::new);
    match percent {
        Some(percent) => Reading::Value {
            value: Battery { percent, charging },
            freshness,
        },
        None => invalid("battery level", raw),
    }
}

fn charging(raw: u8) -> Option<bool> {
    match raw {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// The firmware of the two earbuds as one reading: one version when they agree, "left / right"
/// when they differ.
fn firmware(
    left: &Result<String, FieldError>,
    right: &Result<String, FieldError>,
    freshness: Freshness,
) -> Reading<String> {
    let value = |text: String| Reading::Value {
        value: text,
        freshness,
    };
    match (left, right) {
        (Err(FieldError::NotText), _) | (_, Err(FieldError::NotText)) => {
            invalid("firmware version", 0)
        }
        (Err(FieldError::Empty), Err(FieldError::Empty)) => Reading::Error(ReadError::NotReported),
        (Ok(one), Err(FieldError::Empty)) | (Err(FieldError::Empty), Ok(one)) => value(one.clone()),
        (Ok(l), Ok(r)) if l == r => value(l.clone()),
        (Ok(l), Ok(r)) => value(format!("{l} / {r}")),
    }
}

/// The firmware of the earbuds that are there (`State::earbuds`).
fn earbuds_firmware(state: &State, freshness: Freshness) -> Reading<String> {
    use EarbudPresence::{NotConnected, Present, Unknown};
    let none = Err(FieldError::Empty);
    match state.earbuds() {
        (Present, Present) => firmware(&state.firmware_left, &state.firmware_right, freshness),
        (Present, NotConnected | Unknown { .. }) => {
            firmware(&state.firmware_left, &none, freshness)
        }
        (NotConnected | Unknown { .. }, Present) => {
            firmware(&none, &state.firmware_right, freshness)
        }
        (Unknown { what, raw }, NotConnected | Unknown { .. })
        | (NotConnected, Unknown { what, raw }) => invalid(what, raw),
        (NotConnected, NotConnected) => Reading::Error(ReadError::NotReported),
    }
}

/// Why the low battery prompt is not shown: the model's row does not say which firmware has it.
pub(super) const PROMPT_FIRMWARE_UNKNOWN: &str =
    "it is not known which firmware of this model has this setting";

/// Why the low battery prompt is not shown: the firmware is not one that has it.
pub(super) const NO_PROMPT: &str = "this firmware has no low battery prompt setting";

/// Why the low battery prompt is not shown, if it is not: the model's row does not say which
/// firmware has it, or an earbud reports a version outside the row's ranges
/// (`SoundcoreModel::low_battery_firmware`). A version that is not two numbers is in no range.
fn no_low_battery_prompt(state: &State, model: &SoundcoreModel) -> Option<&'static str> {
    let Some(ranges) = model.low_battery_firmware else {
        return Some(PROMPT_FIRMWARE_UNKNOWN);
    };
    let mut versions = [&state.firmware_left, &state.firmware_right]
        .into_iter()
        .filter_map(|v| v.as_deref().ok())
        .peekable();
    let present = versions.peek().is_some() && versions.all(|text| in_ranges(text, ranges));
    (!present).then_some(NO_PROMPT)
}

/// Whether the version `text` is in one of `ranges`. A version that is not two numbers is in none.
fn in_ranges(text: &str, ranges: &[FirmwareRange]) -> bool {
    text.split_once('.')
        .and_then(|(major, minor)| Some((major.parse::<u8>().ok()?, minor.parse::<u8>().ok()?)))
        .is_some_and(|v| {
            ranges
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&v))
        })
}

/// Why `flag` is not shown on the firmware of this state, if it is not. For a setting with its own firmware
/// (`SoundcoreModel::flag_firmware`) every earbud that is there must report one that has it: an earbud that is away sends
/// bytes that are no version of its own.
fn flag_gap(state: &State, model: &SoundcoreModel, flag: Flag) -> Option<&'static str> {
    let Some(needs) = model.flag_firmware(flag) else {
        return (flag == Flag::LowBatteryPrompt)
            .then(|| no_low_battery_prompt(state, model))
            .flatten();
    };
    let (left, right) = state.earbuds();
    let mut there = [(left, &state.firmware_left), (right, &state.firmware_right)]
        .into_iter()
        .filter(|(presence, _)| *presence == EarbudPresence::Present)
        .peekable();
    let has = there.peek().is_some()
        && there.all(|(_, version)| {
            version
                .as_deref()
                .is_ok_and(|text| in_ranges(text, needs.ranges))
        });
    (!has).then_some(needs.outside)
}

/// Applies a sound modes field, from the state or from a `06 01` push. A field the model's format does
/// not have keeps the reason its reading has.
///
/// A manual level above the model's highest and a wind noise or environment detection byte with no
/// known meaning are typed `InvalidValue`, never shown. The adaptive level has no range upstream
/// beyond its nibble, so it is shown as reported.
pub(super) fn apply_sound_modes(s: &mut DeviceSnapshot, modes: &SoundModes, freshness: Freshness) {
    let Some(readings) = s.soundcore.as_mut() else {
        return;
    };
    if let Some(place) = modes.unknown_position() {
        // airplane mode on a Liberty 4 Pro: what the bytes around it say then is not known either
        readings.ambient = invalid("noise control position", place);
        readings.wind_noise = invalid("noise control position", place);
        return;
    }
    observe(&mut readings.ambient, modes.ambient, freshness);
    if let Some(mode) = modes.nc_mode {
        observe(&mut readings.nc_mode, mode, freshness);
    }
    match (modes.manual_level, modes.format.manual) {
        (Some(level), Some((_, (_, max)))) if level > max => {
            readings.manual_level = invalid("noise cancelling level", level);
        }
        (Some(level), _) => observe(&mut readings.manual_level, level, freshness),
        (None, _) => {}
    }
    if let Some(level) = modes.adaptive_level {
        observe(&mut readings.adaptive_level, level, freshness);
    }
    if let Some(transparency) = modes.transparency {
        observe(&mut readings.transparency, transparency, freshness);
    }
    if let Some(transport) = modes.transport {
        observe(&mut readings.transport, transport, freshness);
    }
    if let Some(wind) = modes.wind_byte() {
        setting_bool(&mut readings.wind_noise, wind, "wind noise", freshness);
    }
    if let Some(environment) = modes.environment_byte() {
        setting_bool(
            &mut readings.environment_detection,
            environment,
            "environment detection",
            freshness,
        );
    }
}

/// Why a write built on this state would be refused whatever its value is. The session refuses it for the
/// same facts (`write.rs`: the guard's `carried_off`, `equalizer`); this says so before anyone asks.
fn reported_off(model: &SoundcoreModel, state: &State) -> ReportedOff {
    let equalizer = match &state.equalizer {
        Some(Equalizer::ShownWithHearing(_, hearing)) => {
            hearing_off(state).or((!hearing.is_untested()).then_some(HEARING_TEST))
        }
        Some(Equalizer::Block(block)) => block.eq.iter().all(Option::is_none).then_some(NO_CHANNEL),
        Some(Equalizer::Shown(Ok(EqState::HearId { .. }))) => Some(HEAR_ID_ON),
        Some(Equalizer::Shown(_)) | None => None,
    };
    ReportedOff {
        noise_control: state
            .sound_modes
            .as_ref()
            .and_then(|modes| modes_off(model, modes)),
        equalizer: equalizer.map(str::to_owned),
    }
}

/// Why no part of the noise control block that was reported is changed, if none is.
pub(super) fn modes_off(model: &SoundcoreModel, block: &SoundModes) -> Option<String> {
    carried_off(model, &block.raw).map(str::to_owned)
}

/// Applies the one-byte settings of a state.
fn apply_flags(
    readings: &mut SoundcoreReadings,
    model: &SoundcoreModel,
    state: &State,
    freshness: Freshness,
) {
    for &(flag, raw) in &state.flags {
        if let Some(slot) = readings.flags.iter_mut().find(|r| r.flag == flag) {
            match flag_gap(state, model, flag) {
                Some(reason) => slot.reading = gap_of(reason),
                None => setting_bool(&mut slot.reading, raw, "setting", freshness),
            }
        }
    }
}

/// A switch byte as a plain reading.
fn plain_switch(raw: u8, what: &'static str, freshness: Freshness) -> Reading<bool> {
    match switch(raw, what) {
        Ok(on) => Reading::Value {
            value: on,
            freshness,
        },
        Err(error) => Reading::Error(error),
    }
}

/// A state of older firmware ends before the immersive byte.
const NO_IMMERSIVE: &str =
    "this firmware's status does not say how the immersive experience is set";

/// Why the automatic power off is not shown: the state of this firmware ends before it.
pub(super) const NO_AUTO_POWER_OFF: &str =
    "the status of this firmware does not say what its automatic power off is set to";

/// Why a low case level is not shown: it is a percentage on some firmware and a step of ten on other.
pub(super) const CASE_SCALE_UNKNOWN: &str =
    "it is not known how this firmware counts the case battery";

/// The highest case level. The Space A40 counts to 10 up to firmware 04.19 and in percent from 05.33 on
/// (`docs/soundcore-id-audit.md`); between them a level that fits both has no known scale.
fn case_steps(model: &SoundcoreModel, state: &State, case: u8) -> Option<u8> {
    const TENTHS: &[FirmwareRange] = &[((0, 0), (4, 19))];
    const PERCENT: &[FirmwareRange] = &[((5, 33), (u8::MAX, u8::MAX))];
    if model.id != SoundcoreModelId::SpaceA40 || case > 10 {
        return Some(model.case_battery_max);
    }
    // both earbuds that are there must say the same
    let (left, right) = state.earbuds();
    let all = |ranges| {
        let mut there = [(left, &state.firmware_left), (right, &state.firmware_right)]
            .into_iter()
            .filter(|(presence, _)| *presence == EarbudPresence::Present)
            .peekable();
        there.peek().is_some()
            && there.all(|(_, v)| v.as_deref().is_ok_and(|text| in_ranges(text, ranges)))
    };
    if all(TENTHS) {
        Some(10)
    } else {
        all(PERCENT).then_some(model.case_battery_max)
    }
}

/// The battery of each part the model has (headphones have their one level where earbuds have the
/// left one): an earbud that is not there, and a level with no known
/// scale, say so.
fn batteries(
    model: &SoundcoreModel,
    state: &State,
    freshness: Freshness,
) -> Vec<PartReading<Battery>> {
    let (left, right) = state.earbuds();
    let scale = |max| (model.battery_offset, max);
    let earbud = |part, presence, level, charge: Option<u8>| PartReading {
        part,
        reading: match presence {
            EarbudPresence::Present => match battery_gap(model, part) {
                Some(reason) => gap_of(reason),
                None => battery(
                    level,
                    scale(model.battery_max),
                    charge.and_then(charging),
                    freshness,
                ),
            },
            EarbudPresence::NotConnected => Reading::Error(ReadError::NotReported),
            EarbudPresence::Unknown { what, raw } => invalid(what, raw),
        },
    };
    let first = match model.body {
        Body::Earbuds => Part::Left,
        Body::Headband => Part::Single,
    };
    let mut parts = vec![earbud(first, left, state.left, state.left_charging)];
    parts.extend(
        state
            .right
            .map(|level| earbud(Part::Right, right, level, state.right_charging)),
    );
    let case = match state.case {
        Some(case) if model.layout.case_battery_none == Some(case) => {
            Some(Reading::Error(ReadError::NotReported))
        }
        Some(case) => Some(match case_steps(model, state, case) {
            Some(max) => {
                let lowest = model.layout.case_battery_offset;
                let steps = (lowest.unwrap_or(model.battery_offset), max);
                battery(case, steps, None, freshness)
            }
            None => gap_of(CASE_SCALE_UNKNOWN),
        }),
        None => battery_gap(model, Part::Case).map(gap_of),
    };
    parts.extend(case.map(|reading| PartReading {
        part: Part::Case,
        reading,
    }));
    parts
}

/// The half of the cycle byte that applies now, in the low bits. On a model with a set for one
/// earbud and a set for two, the link flag decides; a flag with no known meaning decides nothing.
fn cycle_half(raw: u8, model: &SoundcoreModel, state: &State) -> Result<u8, ReadError> {
    match state.earbud_link {
        Some((_, connected)) if model.layout.cycle_by_link => {
            switch(connected, "earbud connection").map(|both| if both { raw } else { raw >> 4 })
        }
        Some(_) | None => Ok(raw),
    }
}

/// Applies a decoded state. A value the model's layout does not have keeps the reading the
/// model's table gave it (`Unsupported`).
pub(crate) fn apply_state(
    s: &mut DeviceSnapshot,
    model: &SoundcoreModel,
    state: &State,
    freshness: Freshness,
) {
    s.battery = batteries(model, state, freshness);
    if model.unported(Feature::Firmware).is_none() {
        s.firmware = earbuds_firmware(state, freshness);
    }
    if let Some(modes) = &state.sound_modes {
        apply_sound_modes(s, modes, freshness);
    }
    let Some(readings) = s.soundcore.as_mut() else {
        return;
    };
    readings.reported_off = reported_off(model, state);
    if let Some(block) = &state.equalizer {
        match block.state() {
            Ok(eq) => observe(&mut readings.equalizer, eq, freshness),
            Err(EqError::HearIdSwitch(raw)) => readings.equalizer = invalid("HearID", raw),
            Err(
                EqError::NoChannel | EqError::OutOfRange | EqError::Unknown | EqError::HearingTest,
            ) => {
                readings.equalizer = invalid("equalizer", 0);
            }
        }
    }
    apply_flags(readings, model, state, freshness);
    // on a model with an action for one earbud and one for two, the link flag decides which applies
    let link = match (state.earbud_link, model.layout.buttons) {
        (Some((_, connected)), Some((_, format))) if format.by_link => {
            switch(connected, "earbud connection").map(drop)
        }
        (Some(_) | None, _) => Ok(()),
    };
    for (button, gesture) in &state.gestures {
        if let Some(slot) = readings.gestures.iter_mut().find(|r| r.button == *button) {
            match &link {
                Ok(()) => observe(&mut slot.reading, *gesture, freshness),
                Err(error) => slot.reading = Reading::Error(error.clone()),
            }
        }
    }
    if let Some(raw) = state.cycle {
        match cycle_half(raw, model, state) {
            Ok(half) => observe(&mut readings.cycle, CycleSet::from_byte(half), freshness),
            Err(error) => readings.cycle = Reading::Error(error),
        }
    }
    if let Some(auto_power_off) = state.auto_power_off {
        observe(&mut readings.auto_power_off, auto_power_off, freshness);
    } else if model.layout.auto_power_off.is_some() {
        readings.auto_power_off = gap_of(NO_AUTO_POWER_OFF);
    }
    if let Some(immersive) = state.immersive {
        observe(&mut readings.immersive, immersive, freshness);
    } else if model.layout.immersive.is_some() {
        readings.immersive = gap_of(NO_IMMERSIVE);
    }
    if let Some((enabled, db, refresh)) = state.volume_limit {
        readings.volume_limit = match switch(enabled, "volume limit") {
            Ok(enabled) => Reading::Value {
                value: VolumeLimit {
                    enabled,
                    db,
                    refresh: RefreshRate::from_wire(refresh),
                },
                freshness,
            },
            Err(error) => Reading::Error(error),
        };
    }
    if model.dual_connection
        && let Some(dual) = state.dual_enabled
    {
        readings.multipoint = plain_switch(dual, "multipoint", freshness);
    }
    if let Some(ldac) = state.ldac {
        readings.ldac = plain_switch(ldac, "LDAC", freshness);
    }
}

/// Runs `v` over the sound mode readings this format fills.
fn visit_sound_modes(r: &mut SoundcoreReadings, format: &ModesFormat, v: &mut impl Visitor) {
    v.reading(&mut r.ambient);
    if format.nc_mode.is_some() {
        v.reading(&mut r.nc_mode);
    }
    if format.manual.is_some() {
        v.reading(&mut r.manual_level);
    }
    if format.adaptive.is_some() {
        v.reading(&mut r.adaptive_level);
    }
    if format.transparency.is_some() {
        v.reading(&mut r.transparency);
    }
    if format.transport.is_some() {
        v.reading(&mut r.transport);
    }
    if format.wind.is_some() {
        v.reading(&mut r.wind_noise);
    }
    if format.environment.is_some() {
        v.reading(&mut r.environment_detection);
    }
}

/// Runs `v` over every reading a state of this model fills. A reading the model does not have, or
/// whose format is not ported, is not visited: it keeps its own reason.
fn visit_state(s: &mut DeviceSnapshot, model: &SoundcoreModel, v: &mut impl Visitor) {
    let l = &model.layout;
    for part in &mut s.battery {
        if battery_gap(model, part.part).is_none() {
            v.reading(&mut part.reading);
        }
    }
    if model.unported(Feature::Firmware).is_none() {
        v.reading(&mut s.firmware);
    }
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    if let Some((_, format)) = l.sound_modes {
        visit_sound_modes(r, format, v);
    }
    if l.equalizer.is_some() {
        v.reading(&mut r.equalizer);
    }
    if l.buttons.is_some() {
        for g in &mut r.gestures {
            v.reading(&mut g.reading);
        }
    }
    if l.ambient_cycle.is_some() {
        v.reading(&mut r.cycle);
    }
    for f in &mut r.flags {
        v.reading(&mut f.reading);
    }
    if l.auto_power_off.is_some() {
        v.reading(&mut r.auto_power_off);
    }
    if l.immersive.is_some() {
        v.reading(&mut r.immersive);
    }
    if l.limit_volume.is_some() {
        v.reading(&mut r.volume_limit);
    }
    if model.dual_connection && l.dual_enabled.is_some() {
        v.reading(&mut r.multipoint);
    }
    if l.ldac.is_some() {
        v.reading(&mut r.ldac);
    }
}

/// Every reading becomes `Unsupported` with this reason.
struct Gap(String);

impl Visitor for Gap {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        *reading = gap_of(&self.0);
    }
}

/// Every reading becomes `InvalidValue` with this name and raw value.
struct Invalid(&'static str, u8);

impl Visitor for Invalid {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        *reading = invalid(self.0, self.1);
    }
}

/// A state whose layout is not ported: nothing in it can be read.
pub(super) fn apply_layout_not_ported(s: &mut DeviceSnapshot, model: &SoundcoreModel, len: usize) {
    let layout = &model.layout;
    let expected = std::iter::once(&layout.body_len)
        .chain(layout.other_lens)
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" or ");
    let reason = if len == layout.body_len || layout.other_lens.contains(&len) {
        format!(
            "this firmware's status layout is not supported yet (arranged differently, {len} bytes)"
        )
    } else {
        format!(
            "this firmware's status layout is not supported yet ({len} bytes, expected {expected})"
        )
    };
    visit_state(s, model, &mut Gap(reason));
}

/// Why nothing is read from a state that names another model. A refused write gives the same reason.
pub(super) const ANOTHER_MODEL: &str = "this device reports another model number than its Bluetooth service, so this app does not read or change it";

/// A state that names another model than the one the device was recognised as: nothing in it is shown.
pub(super) fn apply_another_model(s: &mut DeviceSnapshot, model: &SoundcoreModel) {
    visit_state(s, model, &mut Gap(ANOTHER_MODEL.to_owned()));
}

/// Applies the LDAC reply.
pub(super) fn apply_ldac(s: &mut DeviceSnapshot, raw: u8, freshness: Freshness) {
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    if matches!(r.ldac, Reading::Unsupported { .. }) {
        return;
    }
    r.ldac = plain_switch(raw, "LDAC", freshness);
}

/// Publishes an assembled host list.
pub(super) fn apply_hosts(s: &mut DeviceSnapshot, hosts: Vec<SoundcoreHost>, freshness: Freshness) {
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    if matches!(r.hosts, Reading::Unsupported { .. }) {
        return;
    }
    r.hosts = Reading::Value {
        value: hosts,
        freshness,
    };
}

/// The host list assembled from pages was dropped (a page out of order, a changed total, a list of
/// no pages): with no list from this link the reading says so. A list this link read earlier
/// keeps its own freshness.
pub(super) fn apply_hosts_discarded(s: &mut DeviceSnapshot, index: u8) {
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    let keep = match &r.hosts {
        Reading::Unsupported { .. } => true,
        Reading::Value { freshness, .. } => !matches!(freshness, Freshness::Stale { .. }),
        Reading::Error(_) => false,
    };
    if !keep {
        r.hosts = invalid("host list", index);
    }
}

/// The reading did not get its reply: a value of an earlier link or no value becomes `NoReply`;
/// a current value and a reason that is not about the link stay.
fn no_reply<T>(reading: &mut Reading<T>) {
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

/// The LDAC request was not answered in its reply wait.
pub(super) fn apply_ldac_no_reply(s: &mut DeviceSnapshot) {
    if let Some(r) = s.soundcore.as_mut() {
        no_reply(&mut r.ldac);
    }
}

/// The host list request was not answered in its reply wait.
pub(super) fn apply_hosts_no_reply(s: &mut DeviceSnapshot) {
    if let Some(r) = s.soundcore.as_mut() {
        no_reply(&mut r.hosts);
    }
}

/// A reply that did not decode: the reading says so, with the command's low byte as the raw
/// value (nothing from the payload).
pub(super) fn apply_undecodable(s: &mut DeviceSnapshot, model: &SoundcoreModel, command: u16) {
    let raw = u8::try_from(command & 0xFF).unwrap_or(0);
    if command == 0x0101 {
        visit_state(s, model, &mut Invalid("status reply", raw));
        return;
    }
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    match command {
        0x017F => r.ldac = invalid("LDAC reply", raw),
        0x0B01 => r.hosts = invalid("host list reply", raw),
        0x0601 => {
            if let Some((_, format)) = model.layout.sound_modes {
                visit_sound_modes(r, format, &mut Invalid("sound modes push", raw));
            }
        }
        _ => {}
    }
}

/// A pass over every reading the session owns. The Sony-only fields of a Soundcore device are
/// `Unsupported` for good and are not visited.
pub(super) trait Visitor {
    /// A reading, writable or not.
    fn reading<T>(&mut self, reading: &mut Reading<T>);
}

/// Runs `v` over every reading of `s`.
pub(super) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visitor) {
    for part in &mut s.battery {
        v.reading(&mut part.reading);
    }
    v.reading(&mut s.firmware);
    if let Some(r) = s.soundcore.as_mut() {
        visit_soundcore(r, v);
    }
}

fn visit_soundcore(r: &mut SoundcoreReadings, v: &mut impl Visitor) {
    // Every field is named, so a reading added to `SoundcoreReadings` cannot be missed.
    let SoundcoreReadings {
        ambient,
        nc_mode,
        manual_level,
        manual_level_max: _,
        adaptive_level,
        transparency,
        transport,
        wind_noise,
        environment_detection,
        equalizer,
        gestures,
        cycle,
        flags,
        auto_power_off,
        immersive,
        volume_limit,
        ldac,
        multipoint,
        hosts,
        reported_off: _,
    } = r;
    v.reading(ambient);
    v.reading(nc_mode);
    v.reading(manual_level);
    v.reading(adaptive_level);
    v.reading(transparency);
    v.reading(transport);
    v.reading(wind_noise);
    v.reading(environment_detection);
    v.reading(equalizer);
    for GestureReading { reading, .. } in gestures {
        v.reading(reading);
    }
    v.reading(cycle);
    for FlagReading { reading, .. } in flags {
        v.reading(reading);
    }
    v.reading(auto_power_off);
    v.reading(immersive);
    v.reading(volume_limit);
    v.reading(ldac);
    v.reading(multipoint);
    v.reading(hosts);
}

/// The link is up and this session has not been answered yet, so a reading that says the device
/// is not connected, or that another app holds the control channel, is about an earlier state
/// and is false now: it goes back to "not read on this link yet" (rule A1).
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

/// The device did not answer the state request: every reading that has no current value of
/// this link becomes `Error(NoReply)`. A value a push already delivered stays, and so does a
/// reason that is not about the link (not reported, invalid value, unsupported).
pub(super) struct NoReply;

impl Visitor for NoReply {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        no_reply(reading);
    }
}

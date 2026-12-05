// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreSocket.js (_handleState :133-171, _emitBattery :335-347, _emitSettings :234-253, _emitTouchControls :276-289, _readStateString :349-359, _handleDualDevices :173-181), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The pure mapping from Soundcore messages to snapshot readings, and the passes the session runs
//! over every reading (not busy, no reply). No I/O, no clock: the caller says when.
//!
//! Rules (owner ruling 4, cross-brand rulings):
//! - A battery level of 0 is `Error(NotReported)`, never 0%; above the model's maximum it is
//!   `Error(InvalidValue)`. A level is shown as level times 20 percent (upstream's 0 to 5 scale).
//! - Charging comes from the two bytes after the earbud levels: 1 charging, 0 not charging,
//!   anything else unknown. The case has no charging byte, so it is unknown.
//! - A flag byte other than 0 or 1 is `Error(InvalidValue)`, never read as on or off.
//! - A reply that does not decode is a typed `InvalidValue`, never "not read yet".
//! - A state of another length than the ported layout is `Unsupported` with the length.

use dc_core::{Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::soundcore::messages::{
    CycleSet, FieldError, RefreshRate, SoundModes, SoundcoreHost, State, VolumeLimit,
};
use dc_protocol::soundcore::models::{Flag, SoundcoreModel};

use crate::DeviceSnapshot;
use crate::session::reading::observe;
use crate::soundcore::{FlagReading, GestureReading, SoundcoreReadings};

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

/// A battery level of `raw` (0 to `max`) as a reading.
fn battery(raw: u8, max: u8, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    if raw == 0 {
        return Reading::Error(ReadError::NotReported);
    }
    if raw > max {
        return invalid("battery level", raw);
    }
    // upstream scales a level of 0..=max to a fifth of 100 per step (`batteryMaxLevel`)
    let percent = u16::from(raw)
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

/// Whether the firmware has the low battery prompt: 03.81 to 03.99, and 04.81 or newer, on every
/// earbud that reports one.
///
/// derived-doc: the vendor's app 5.0.35, as read by `PairFree` (`docs/soundcore/PROTOCOL.md`, "Liberty
/// 4 NC (A3947)", 46e760b, read 2026-12-05). A version that is not two numbers is not a match.
fn has_low_battery_prompt(state: &State) -> bool {
    let mut versions = [&state.firmware_left, &state.firmware_right]
        .into_iter()
        .filter_map(|v| v.as_deref().ok())
        .peekable();
    versions.peek().is_some()
        && versions.all(|text| {
            let parts = text.split_once('.');
            parts
                .and_then(|(major, minor)| {
                    Some((major.parse::<u8>().ok()?, minor.parse::<u8>().ok()?))
                })
                .is_some_and(|v| ((3, 81)..=(3, 99)).contains(&v) || v >= (4, 81))
        })
}

/// The highest manual noise-cancelling level the earbuds report (`configureWindow.js:171` offers
/// 1 to 5; a reported 0 is carried back as it is, see `SoundModes::encode`).
const MAX_LEVEL: u8 = 5;

/// Applies a sound modes field, from the state or from a `06 01` push.
///
/// A manual level above 5 and a wind noise or environment detection byte other than 0 or 1 are
/// typed `InvalidValue`, never shown. The adaptive level has no range upstream beyond its
/// nibble, so it is shown as reported.
pub(super) fn apply_sound_modes(s: &mut DeviceSnapshot, modes: &SoundModes, freshness: Freshness) {
    let Some(readings) = s.soundcore.as_mut() else {
        return;
    };
    let [_, _, _, _, wind, environment, _] = modes.raw;
    observe(&mut readings.ambient, modes.ambient, freshness);
    observe(&mut readings.nc_mode, modes.nc_mode, freshness);
    if modes.manual_level > MAX_LEVEL {
        readings.manual_level = Reading::Error(ReadError::InvalidValue {
            what: "noise cancelling level",
            raw: u32::from(modes.manual_level),
        });
    } else {
        observe(&mut readings.manual_level, modes.manual_level, freshness);
    }
    observe(
        &mut readings.adaptive_level,
        modes.adaptive_level,
        freshness,
    );
    observe(&mut readings.transparency, modes.transparency, freshness);
    observe(&mut readings.transport, modes.transport, freshness);
    setting_bool(&mut readings.wind_noise, wind, "wind noise", freshness);
    setting_bool(
        &mut readings.environment_detection,
        environment,
        "environment detection",
        freshness,
    );
}

/// Applies the one-byte settings of a state.
fn apply_flags(readings: &mut SoundcoreReadings, state: &State, freshness: Freshness) {
    let prompt = has_low_battery_prompt(state);
    for (flag, raw) in state.flags {
        if let Some(slot) = readings.flags.iter_mut().find(|r| r.flag == flag) {
            if flag == Flag::LowBatteryPrompt && !prompt {
                slot.reading = Reading::Unsupported {
                    reason: "this firmware has no low battery prompt setting".to_owned(),
                };
                continue;
            }
            setting_bool(&mut slot.reading, raw, "setting", freshness);
        }
    }
}

/// Applies a decoded state.
pub(super) fn apply_state(
    s: &mut DeviceSnapshot,
    model: &SoundcoreModel,
    state: &State,
    freshness: Freshness,
) {
    s.battery = vec![
        PartReading {
            part: Part::Left,
            reading: battery(
                state.left,
                model.battery_max,
                charging(state.left_charging),
                freshness,
            ),
        },
        PartReading {
            part: Part::Right,
            reading: battery(
                state.right,
                model.battery_max,
                charging(state.right_charging),
                freshness,
            ),
        },
        PartReading {
            part: Part::Case,
            reading: battery(state.case, model.case_battery_max, None, freshness),
        },
    ];
    s.firmware = firmware(&state.firmware_left, &state.firmware_right, freshness);
    apply_sound_modes(s, &state.sound_modes, freshness);
    let Some(readings) = s.soundcore.as_mut() else {
        return;
    };
    match state.equalizer.state() {
        Ok(eq) => observe(&mut readings.equalizer, eq, freshness),
        Err(_) => readings.equalizer = invalid("equalizer", 0),
    }
    apply_flags(readings, state, freshness);
    for (button, gesture) in state.gestures {
        if let Some(slot) = readings.gestures.iter_mut().find(|r| r.button == button) {
            observe(&mut slot.reading, gesture, freshness);
        }
    }
    observe(
        &mut readings.cycle,
        CycleSet::from_byte(state.cycle),
        freshness,
    );
    observe(
        &mut readings.auto_power_off,
        state.auto_power_off,
        freshness,
    );
    let (enabled, db, refresh) = state.volume_limit;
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
    if model.dual_connection {
        readings.multipoint = match switch(state.dual_enabled, "multipoint") {
            Ok(on) => Reading::Value {
                value: on,
                freshness,
            },
            Err(error) => Reading::Error(error),
        };
    }
}

fn gap_of<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// A state whose layout is not ported: nothing in it can be read.
pub(super) fn apply_layout_not_ported(s: &mut DeviceSnapshot, model: &SoundcoreModel, len: usize) {
    let reason = format!(
        "this firmware's status layout is not ported ({len} bytes, expected {})",
        model.layout.body_len
    );
    for part in &mut s.battery {
        part.reading = gap_of(&reason);
    }
    s.firmware = gap_of(&reason);
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    r.ambient = gap_of(&reason);
    r.nc_mode = gap_of(&reason);
    r.manual_level = gap_of(&reason);
    r.adaptive_level = gap_of(&reason);
    r.transparency = gap_of(&reason);
    r.transport = gap_of(&reason);
    r.wind_noise = gap_of(&reason);
    r.environment_detection = gap_of(&reason);
    r.equalizer = gap_of(&reason);
    for g in &mut r.gestures {
        g.reading = gap_of(&reason);
    }
    r.cycle = gap_of(&reason);
    for f in &mut r.flags {
        f.reading = gap_of(&reason);
    }
    r.auto_power_off = gap_of(&reason);
    r.volume_limit = gap_of(&reason);
    if model.dual_connection {
        r.multipoint = gap_of(&reason);
    }
}

/// Applies the LDAC reply.
pub(super) fn apply_ldac(s: &mut DeviceSnapshot, raw: u8, freshness: Freshness) {
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    if matches!(r.ldac, Reading::Unsupported { .. }) {
        return;
    }
    r.ldac = match switch(raw, "LDAC") {
        Ok(on) => Reading::Value {
            value: on,
            freshness,
        },
        Err(error) => Reading::Error(error),
    };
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
pub(super) fn apply_undecodable(s: &mut DeviceSnapshot, command: u16) {
    let raw = u8::try_from(command & 0xFF).unwrap_or(0);
    let Some(r) = s.soundcore.as_mut() else {
        return;
    };
    match command {
        0x017F => r.ldac = invalid("LDAC reply", raw),
        0x0B01 => r.hosts = invalid("host list reply", raw),
        0x0601 => {
            r.ambient = invalid("sound modes push", raw);
            r.nc_mode = invalid("sound modes push", raw);
            r.manual_level = invalid("sound modes push", raw);
            r.adaptive_level = invalid("sound modes push", raw);
            r.transparency = invalid("sound modes push", raw);
            r.transport = invalid("sound modes push", raw);
            r.wind_noise = invalid("sound modes push", raw);
            r.environment_detection = invalid("sound modes push", raw);
        }
        0x0101 => {
            for part in &mut s.battery {
                part.reading = invalid("status reply", raw);
            }
            s.firmware = invalid("status reply", raw);
            r.ambient = invalid("status reply", raw);
            r.nc_mode = invalid("status reply", raw);
            r.manual_level = invalid("status reply", raw);
            r.adaptive_level = invalid("status reply", raw);
            r.transparency = invalid("status reply", raw);
            r.transport = invalid("status reply", raw);
            r.wind_noise = invalid("status reply", raw);
            r.environment_detection = invalid("status reply", raw);
            r.equalizer = invalid("status reply", raw);
            for g in &mut r.gestures {
                g.reading = invalid("status reply", raw);
            }
            r.cycle = invalid("status reply", raw);
            for f in &mut r.flags {
                f.reading = invalid("status reply", raw);
            }
            r.auto_power_off = invalid("status reply", raw);
            r.volume_limit = invalid("status reply", raw);
            if matches!(r.multipoint, Reading::Value { .. } | Reading::Error(_)) {
                r.multipoint = invalid("status reply", raw);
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
        volume_limit,
        ldac,
        multipoint,
        hosts,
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
            Reading::Error(ReadError::ControlChannelBusy | ReadError::NotConnected)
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

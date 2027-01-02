//! What the OPPO session does to the snapshot: link start, identifying the model, applying a
//! decoded message, and saying why a reading has no value.

use dc_core::{
    Battery, DeviceClass, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::oppo::bass::BassRange;
use dc_protocol::oppo::frame::Frame;
use dc_protocol::oppo::gestures::{
    Gesture, GestureAction, GestureEntry, Side, TableValue, value_in,
};
use dc_protocol::oppo::messages::{BatteryEntry, Message, MessageError, Request};
use dc_protocol::oppo::models::{
    FAMILY_LABEL, Feature, HEARING_PROFILE_QUERY, NoiseMode, OppoEqPreset, OppoModel,
    SPEAKER_NOT_SUPPORTED, Speaker,
};

use crate::DeviceSnapshot;
use crate::oppo::{
    CUSTOM_EQ_CAPS_NOT_READ, CUSTOM_EQ_NOT_LISTED, GESTURES_NOT_LISTED, HOSTS_CAPS_NOT_READ,
    HOSTS_NOT_LISTED, MAX_UNREAD_NOISE, OppoReadings, fill_sony_fields, oppo_unreadable, parts,
    parts_carried, put_readings,
};
use crate::session::reading::{observe, time_out, update};
use crate::snapshot::SettingsSupport;

/// The readings a request, or a push, is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    /// The firmware version.
    Firmware,
    /// The batteries.
    Battery,
    /// The noise control mode.
    Noise,
    /// Every feature switch of the model's row (not the hearing profile, read on its own).
    Features,
    /// One feature switch.
    Feature(Feature),
    /// The EQ preset.
    Eq,
    /// The bass level.
    Bass,
    /// Every gesture.
    Gestures,
    /// The custom equalizer presets.
    CustomEq,
    /// The dual connection device list.
    Hosts,
    /// Every OPPO reading (the model is not known).
    Everything,
}

/// The readings a request we sent asks about; `None` for a request that reads nothing.
pub(super) fn target_of_request(request: &Request) -> Option<Target> {
    match request {
        Request::Version => Some(Target::Firmware),
        Request::Battery => Some(Target::Battery),
        Request::NoiseControl => Some(Target::Noise),
        Request::FeatureSwitches(features) if *features == HEARING_PROFILE_QUERY.as_slice() => {
            Some(Target::Feature(Feature::HearingProfile))
        }
        Request::FeatureSwitches(_) => Some(Target::Features),
        Request::CustomEqList => Some(Target::CustomEq),
        Request::Hosts => Some(Target::Hosts),
        Request::EqPreset => Some(Target::Eq),
        Request::BassLevel | Request::BassTones => Some(Target::Bass),
        Request::Gestures => Some(Target::Gestures),
        Request::ProductId => Some(Target::Everything),
        Request::Handshake
        | Request::RegisterNotification
        | Request::SetNoiseControl(_)
        | Request::SetFeatureSwitch(..)
        | Request::SetEqPreset(_)
        | Request::SetModelEqPreset(..)
        | Request::SetBass { .. }
        | Request::SetGesture { .. }
        | Request::Find(_) => None,
    }
}

/// The readings a push is about.
pub(super) fn target_of_push(frame: &Frame) -> Option<Target> {
    match (frame.command, frame.payload.first()) {
        (0x0503, _) => Some(Target::Features),
        (0x0504, _) => Some(Target::Eq),
        (0x0508, _) => Some(Target::Bass),
        (0x0204, Some(0x01)) => Some(Target::Battery),
        (0x0204, Some(0x03)) => Some(Target::Noise),
        (0x0204, Some(0x05)) => Some(Target::Feature(Feature::GameMode)),
        (0x0204, Some(0x06)) => Some(Target::Hosts),
        _ => None,
    }
}

/// The error a reply that did not decode puts on the readings it was about.
pub(super) fn read_error(target: Target, error: &MessageError) -> ReadError {
    match *error {
        MessageError::Status { status, .. } => ReadError::InvalidValue {
            what: status_what(target),
            raw: u32::from(status),
        },
        MessageError::Invalid { what, raw, .. } => ReadError::InvalidValue { what, raw },
        MessageError::TooShort { .. } => ReadError::NotReported,
    }
}

const fn status_what(target: Target) -> &'static str {
    match target {
        Target::Firmware => "firmware version status",
        Target::Battery => "battery status",
        Target::Noise => "noise control status",
        Target::Features | Target::Feature(_) => "feature switch status",
        Target::Eq => "equalizer status",
        Target::Bass => "bass level status",
        Target::Gestures => "gesture table status",
        Target::CustomEq => "custom equalizer status",
        Target::Hosts => "dual connection list status",
        Target::Everything => "product id status",
    }
}

/// A value of an earlier link turns stale, a failure turns into "not read yet".
fn restart_plain<T>(reading: &mut Reading<T>, now: Timestamp) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } => Reading::Value {
            value,
            freshness: freshness.make_stale(now),
        },
        Reading::Error(_) => Reading::Error(ReadError::NotReadYet),
        unsupported @ Reading::Unsupported { .. } => unsupported,
    });
}
fn restart_write<T>(reading: &mut Reading<WriteState<T>>, now: Timestamp) {
    update(reading, |old| match time_out(old) {
        Reading::Value { value, freshness } => Reading::Value {
            value,
            freshness: freshness.make_stale(now),
        },
        Reading::Error(_) => Reading::Error(ReadError::NotReadYet),
        unsupported @ Reading::Unsupported { .. } => unsupported,
    });
}

/// Link start, before [`restart`]: readings an earlier link took by the name of a model stay only while
/// the name still is that model's. Returns whether they stay.
pub(super) fn keep_by_name(s: &mut DeviceSnapshot, named: Option<&'static OppoModel>) -> bool {
    let Some(before) = s.oppo.as_ref().and_then(|o| o.by_name) else {
        return false;
    };
    let kept = named.is_some_and(|m| m.product_id == before);
    if !kept {
        oppo_unreadable(s, &ReadError::NotReadYet);
    }
    kept
}

/// Link start. What was read on an earlier link is stale until the device reports it again (rule
/// A2), and a reading that failed on an earlier link is "not read yet" again.
pub(super) fn restart(s: &mut DeviceSnapshot, now: Timestamp) {
    if s.oppo.is_none() {
        oppo_unreadable(s, &ReadError::NotReadYet);
        return;
    }
    for part in &mut s.battery {
        restart_plain(&mut part.reading, now);
    }
    restart_plain(&mut s.firmware, now);
    if let Some(o) = s.oppo.as_mut() {
        // An earlier link's capabilities say nothing about this one's.
        o.link_switches.clear();
        o.noise_unread.clear();
        // A sound an earlier link left behind can still be stopped.
        o.find = o.find.link_ended();
        restart_write(&mut o.noise_control, now);
        restart_write(&mut o.eq_preset, now);
        restart_write(&mut o.bass_level, now);
        restart_write(&mut o.bass_tones, now);
        for feature in Feature::ALL {
            restart_write(o.switch_mut(feature), now);
        }
        // An earlier link's bitmap said nothing about this one's.
        if matches!(&o.custom_eq, Reading::Unsupported { reason }
            if reason == CUSTOM_EQ_NOT_LISTED || reason == CUSTOM_EQ_CAPS_NOT_READ)
        {
            o.custom_eq = Reading::Error(ReadError::NotReadYet);
        }
        restart_plain(&mut o.custom_eq, now);
        // The same for the dual connection list (bit 29).
        if matches!(&o.hosts, Reading::Unsupported { reason }
            if reason == HOSTS_NOT_LISTED || reason == HOSTS_CAPS_NOT_READ)
        {
            o.hosts = Reading::Error(ReadError::NotReadYet);
        }
        restart_plain(&mut o.hosts, now);
        o.gestures.each_mut(|_, _, reading| {
            // An earlier link's bitmap said nothing about this one's.
            if matches!(reading, Reading::Unsupported { reason } if reason == GESTURES_NOT_LISTED) {
                *reading = Reading::Error(ReadError::NotReadYet);
            }
            restart_write(reading, now);
        });
    }
}

/// The earbuds have not named their model, and their Bluetooth name is `model`'s: the readings take
/// its gaps and the battery its parts, what was read so far stays. The snapshot's model and brand stay
/// unknown.
pub(super) fn name_only(s: &mut DeviceSnapshot, model: &'static OppoModel) {
    let battery = std::mem::take(&mut s.battery);
    if !model.parts_from_reply() || s.parts.is_empty() {
        s.parts = parts(Some(model));
    }
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: battery
                .iter()
                .find(|p| p.part == *part)
                .map_or(Reading::Error(ReadError::NotReadYet), |p| p.reading.clone()),
        })
        .collect();
    let readings = OppoReadings::for_model(Some(model), &ReadError::NotReadYet);
    put_readings(
        s,
        OppoReadings {
            product_id: None,
            by_name: Some(model.product_id),
            ..readings
        },
    );
}

/// The product id named `model`: the snapshot takes its name, brand and parts, and its readings
/// the model's gaps. Nothing changes when it already names that model.
pub(super) fn identify(s: &mut DeviceSnapshot, model: &'static OppoModel) {
    let known = crate::oppo::model_of(s).is_some_and(|m| std::ptr::eq(m, model));
    if known {
        return;
    }
    s.model = Some(model.name);
    s.brand = Some(model.brand);
    s.class = Some(DeviceClass::Earbuds);
    s.settings = SettingsSupport::CliOnly;
    fill_sony_fields(s, Some(model));
    // Read as this very model while only the name said it: the values are right as they are.
    if let Some(o) = s
        .oppo
        .as_mut()
        .filter(|o| o.by_name == Some(model.product_id))
    {
        o.by_name = None;
        o.product_id = Some(model.product_id);
        return;
    }
    s.parts = parts(Some(model));
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(ReadError::NotReadYet),
        })
        .collect();
    put_readings(
        s,
        OppoReadings::for_model(Some(model), &ReadError::NotReadYet),
    );
}

/// The product id is not in the table: nothing of the model can be read.
pub(super) fn unrecognised(s: &mut DeviceSnapshot, id: u32) {
    let reason = format!("this OPPO-family model (product id {id:#08x}) is not in the model table");
    // Nothing of a model that was known on an earlier link applies any more: the snapshot is what
    // a first link to an unlisted model shows, so no battery or name stays stale.
    s.model = Some(FAMILY_LABEL);
    s.brand = None;
    s.class = Some(DeviceClass::Earbuds);
    s.settings = SettingsSupport::CliOnly;
    s.parts = parts(None);
    s.battery = Vec::new();
    fill_sony_fields(s, None);
    put_readings(s, OppoReadings::unrecognised(&reason));
}

/// The product id is a speaker's: it is named, never as earbuds, and has no battery part and no
/// setting (`docs/oppo-id-audit.md`, "The realme speakers").
pub(super) fn recognised_speaker(s: &mut DeviceSnapshot, speaker: &'static Speaker) {
    s.model = Some(speaker.name);
    s.brand = Some(speaker.brand);
    s.class = Some(DeviceClass::Other);
    s.settings = SettingsSupport::NotSupported;
    s.parts = parts(None);
    s.battery = Vec::new();
    put_readings(s, OppoReadings::unrecognised(SPEAKER_NOT_SUPPORTED));
    fill_sony_fields(s, None);
}

fn put<T>(reading: &mut Reading<T>, error: &ReadError) {
    update(reading, |old| match old {
        unsupported @ Reading::Unsupported { .. } => unsupported,
        Reading::Value { .. } | Reading::Error(_) => Reading::Error(error.clone()),
    });
}

fn put_no_reply<T>(reading: &mut Reading<T>) {
    update(reading, |old| match old {
        // "Not read yet", or a value an earlier link left (stale) whose re-read nobody answered:
        // neither may stay for the whole link (rule A2, cross-brand ruling).
        Reading::Error(ReadError::NotReadYet)
        | Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        } => Reading::Error(ReadError::NoReply),
        other @ (Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_)) => other,
    });
}

/// Visits the readings of `target`. `each` is called once per reading with a closure-free
/// dispatcher, so one function serves plain and write readings alike.
trait Visit {
    fn plain<T>(&mut self, reading: &mut Reading<T>);
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>);
}

struct Put<'a>(&'a ReadError);

impl Visit for Put<'_> {
    fn plain<T>(&mut self, reading: &mut Reading<T>) {
        put(reading, self.0);
    }
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        put(reading, self.0);
    }
}

struct NoReply;

impl Visit for NoReply {
    fn plain<T>(&mut self, reading: &mut Reading<T>) {
        put_no_reply(reading);
    }
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        put_no_reply(reading);
    }
}

fn visit(s: &mut DeviceSnapshot, target: Target, v: &mut impl Visit) {
    match target {
        Target::Firmware => v.plain(&mut s.firmware),
        Target::Battery => {
            for part in &mut s.battery {
                v.plain(&mut part.reading);
            }
        }
        Target::Noise => {
            if let Some(o) = s.oppo.as_mut() {
                v.write(&mut o.noise_control);
            }
        }
        Target::Features => {
            if let Some(o) = s.oppo.as_mut() {
                // The hearing profile has its own read.
                for feature in Feature::ALL {
                    if feature != Feature::HearingProfile {
                        v.write(o.switch_mut(feature));
                    }
                }
            }
        }
        Target::Feature(feature) => {
            if let Some(o) = s.oppo.as_mut() {
                v.write(o.switch_mut(feature));
            }
        }
        Target::Eq => {
            if let Some(o) = s.oppo.as_mut() {
                v.write(&mut o.eq_preset);
            }
        }
        Target::Bass => {
            if let Some(o) = s.oppo.as_mut() {
                v.write(&mut o.bass_level);
                v.write(&mut o.bass_tones);
            }
        }
        Target::Gestures => {
            if let Some(o) = s.oppo.as_mut() {
                visit_gestures(o, v);
            }
        }
        Target::CustomEq => {
            if let Some(o) = s.oppo.as_mut() {
                v.plain(&mut o.custom_eq);
            }
        }
        Target::Hosts => {
            if let Some(o) = s.oppo.as_mut() {
                v.plain(&mut o.hosts);
            }
        }
        Target::Everything => {
            if let Some(o) = s.oppo.as_mut() {
                v.write(&mut o.noise_control);
                v.write(&mut o.eq_preset);
                v.write(&mut o.bass_level);
                v.write(&mut o.bass_tones);
                for feature in Feature::ALL {
                    v.write(o.switch_mut(feature));
                }
                v.plain(&mut o.custom_eq);
                v.plain(&mut o.hosts);
                visit_gestures(o, v);
            }
        }
    }
}

fn visit_gestures(o: &mut OppoReadings, v: &mut impl Visit) {
    for side in Side::ALL {
        for gesture in Gesture::ALL {
            v.write(o.gestures.get_mut(side, gesture));
        }
    }
}

/// The device did not answer: what was "not read yet", or a value an earlier link left (stale),
/// says so. A value read on this link stays as it was, with the time it was read (rule A2).
pub(super) fn no_reply(s: &mut DeviceSnapshot, target: Target) {
    visit(s, target, &mut NoReply);
}

/// The device answered with something that is not a value: `error` replaces the reading.
pub(super) fn fail(s: &mut DeviceSnapshot, target: Target, error: &ReadError) {
    visit(s, target, &mut Put(error));
}

/// The earbuds reported `value`; a reading the model lacks stays `Unsupported`. While a write waits,
/// only the value it asked for ends it: another one is what the earbuds last reported, no more.
fn seen<T: PartialEq>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    match reading {
        Reading::Unsupported { .. } => {}
        Reading::Value {
            value:
                WriteState::Pending {
                    requested,
                    last_confirmed,
                    ..
                },
            freshness: at,
        } if *requested != value => {
            *last_confirmed = value;
            *at = freshness;
        }
        Reading::Value { .. } | Reading::Error(_) => observe(reading, value, freshness),
    }
}

/// The earbuds reported this noise mode.
pub(super) fn noise_seen(s: &mut DeviceSnapshot, mode: NoiseMode, freshness: Freshness) {
    if let Some(o) = s.oppo.as_mut() {
        seen(&mut o.noise_control, mode, freshness);
    }
}

fn invalid<T>(reading: &mut Reading<T>, what: &'static str, raw: u32) {
    put(reading, &ReadError::InvalidValue { what, raw });
}

/// Keeps the start of the noise report `payload` while the reading has no mode, and drops it once it has.
pub(super) fn keep_unread_noise(s: &mut DeviceSnapshot, payload: &[u8]) -> bool {
    let Some(o) = s.oppo.as_mut() else {
        return false;
    };
    let unread = match o.noise_control {
        Reading::Error(_) => payload.iter().copied().take(MAX_UNREAD_NOISE).collect(),
        Reading::Value { .. } | Reading::Unsupported { .. } => Vec::new(),
    };
    let changed = o.noise_unread != unread;
    o.noise_unread = unread;
    changed
}

/// The bytes of an event as one number, for an error.
fn raw_of(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .take(4)
        .fold(0u32, |acc, b| acc << 8 | u32::from(*b))
}

/// The preset the earbuds reported by its number.
fn preset_said(o: &mut OppoReadings, model: &OppoModel, id: u8, freshness: Freshness) {
    match model.preset_of(id) {
        // An id the table lists without a name is a value; any other is not.
        listed @ OppoEqPreset::Unknown(_) if model.preset_id(listed).is_some() => {
            seen(&mut o.eq_preset, listed, freshness);
        }
        OppoEqPreset::Unknown(raw) => {
            invalid(&mut o.eq_preset, "equalizer preset", u32::from(raw));
        }
        preset @ (OppoEqPreset::Balanced
        | OppoEqPreset::DeepBass
        | OppoEqPreset::Vocal
        | OppoEqPreset::ClearBass
        | OppoEqPreset::Bass
        | OppoEqPreset::Bold
        | OppoEqPreset::UltimateSound
        | OppoEqPreset::HdClarity
        | OppoEqPreset::ThunderingBass
        | OppoEqPreset::Dynaudio
        | OppoEqPreset::BassBoost
        | OppoEqPreset::NaturalInspiration
        | OppoEqPreset::Classic
        | OppoEqPreset::DynamicBass
        | OppoEqPreset::Clear
        | OppoEqPreset::Vibrant
        | OppoEqPreset::CrispHighs
        | OppoEqPreset::DynaudioOriginal
        | OppoEqPreset::DynaudioHighRes
        | OppoEqPreset::Default
        | OppoEqPreset::DynaudioSimpleClear
        | OppoEqPreset::DynaudioWarmSoft
        | OppoEqPreset::Gentle
        | OppoEqPreset::RenoDawn
        | OppoEqPreset::RenoSunriseGlow
        | OppoEqPreset::RenoPurpleGalaxy
        | OppoEqPreset::GalacticMonologue) => seen(&mut o.eq_preset, preset, freshness),
    }
}

/// Applies the bass the earbuds report, with its range; any other message changes nothing.
fn bass_said(o: &mut OppoReadings, message: &Message, freshness: Freshness) {
    if let Message::BassLevel { min, max, current } = message {
        o.bass_range = BassRange::new(*min, *max);
        seen(&mut o.bass_level, *current, freshness);
    } else if let Message::BassTones { range, tones } = message {
        o.bass_range = Some(*range);
        seen(&mut o.bass_tones, *tones, freshness);
    } else if let Message::BassTone { tone, level } = message {
        // One of the three: the other two are what the earbuds reported on this link. Before they did, it says too little.
        let known = match &o.bass_tones {
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => return,
            Reading::Value { value, .. } => *value.shown(),
        };
        seen(&mut o.bass_tones, known.with(*tone, *level), freshness);
    }
}

/// Applies a decoded message to the readings. `reply` says it answers a request of ours (every
/// part of the reply it lacks is then `NotReported`); a push touches only what it carries.
pub(super) fn apply(
    s: &mut DeviceSnapshot,
    model: Option<&'static OppoModel>,
    message: &Message,
    freshness: Freshness,
    reply: bool,
) {
    if let Message::Version { text } = message {
        s.firmware = Reading::Value {
            value: text.clone(),
            freshness,
        };
        return;
    }
    // Before the model is known only the battery can be placed: its entries name their parts.
    let Some(model) = model else {
        return battery_before_the_model(s, message, freshness, reply);
    };
    match message {
        Message::Battery(entries) => apply_battery(s, model, entries, freshness, reply),
        Message::NoiseControl { event } => {
            if let Some(o) = s.oppo.as_mut() {
                match model.mode_of_event(event) {
                    Some(mode) => seen(&mut o.noise_control, mode, freshness),
                    None => invalid(&mut o.noise_control, "noise control", raw_of(event)),
                }
            }
        }
        Message::FeatureSwitches(pairs) => {
            if let Some(o) = s.oppo.as_mut() {
                apply_features(o, model, pairs, freshness, reply);
            }
        }
        Message::EqPreset(id) => {
            if let Some(o) = s.oppo.as_mut() {
                preset_said(o, model, *id, freshness);
            }
        }
        Message::BassLevel { .. } | Message::BassTones { .. } | Message::BassTone { .. } => {
            if let Some(o) = s.oppo.as_mut() {
                bass_said(o, message, freshness);
            }
        }
        Message::GameMode(on) => flag(s, model, Feature::GameMode, *on, freshness),
        Message::Gestures(entries) => {
            if let Some(o) = s.oppo.as_mut() {
                apply_gestures(o, model, entries, freshness, reply);
            }
        }
        Message::CustomEq(presets) => {
            if let Some(o) = s.oppo.as_mut()
                && model.has_custom_eq()
            {
                o.custom_eq = Reading::Value {
                    value: presets.clone(),
                    freshness,
                };
            }
        }
        // The list as the earbuds report it, read or pushed; no address is in it.
        Message::Hosts(hosts) => {
            if let Some(o) = s.oppo.as_mut()
                && model.has(Feature::DualConnection)
            {
                o.hosts = Reading::Value {
                    value: hosts.clone(),
                    freshness,
                };
            }
        }
        // Nothing to show: the answer to a request of ours is matched by the session, and the
        // product id is handled when it arrives.
        Message::Version { .. }
        | Message::HandshakeAck
        | Message::NotificationAck
        | Message::ProductId { .. }
        | Message::WriteAck { .. }
        | Message::Unknown { .. } => {}
    }
}

fn flag(
    s: &mut DeviceSnapshot,
    model: &OppoModel,
    feature: Feature,
    on: bool,
    freshness: Freshness,
) {
    if !model.has(feature) {
        return;
    }
    if let Some(o) = s.oppo.as_mut() {
        seen(o.switch_mut(feature), on, freshness);
    }
}

fn apply_features(
    o: &mut OppoReadings,
    model: &OppoModel,
    pairs: &[(u8, u8)],
    freshness: Freshness,
    reply: bool,
) {
    for (id, value) in pairs {
        let Some(feature) = Feature::from_id(*id) else {
            continue;
        };
        if !model.has(feature) {
            continue;
        }
        let reading = o.switch_mut(feature);
        match value {
            0x00 => seen(reading, false, freshness),
            0x01 => seen(reading, true, freshness),
            raw => invalid(reading, feature.name(), u32::from(*raw)),
        }
    }
    if reply {
        for feature in model.features {
            if !pairs.iter().any(|(id, _)| *id == feature.id()) {
                put(o.switch_mut(*feature), &ReadError::NotReported);
            }
        }
    }
}

/// The gesture table: each gesture of each bud the model has is what its entries say. A gesture the
/// table has no entry for is not reported; entries of one gesture that disagree are no value.
fn apply_gestures(
    o: &mut OppoReadings,
    model: &OppoModel,
    entries: &[GestureEntry],
    freshness: Freshness,
    reply: bool,
) {
    let old_track = model.old_track_bytes();
    for side in Side::ALL {
        for gesture in Gesture::ALL {
            let reading = o.gestures.get_mut(side, gesture);
            match value_in(entries, side, gesture) {
                TableValue::One(byte) => {
                    seen(
                        reading,
                        GestureAction::from_byte(byte, old_track),
                        freshness,
                    );
                }
                TableValue::Disagree => {
                    let bytes: Vec<u8> = entries
                        .iter()
                        // the on-call group's button (`06`) is not the gesture's
                        .filter(|e| {
                            e.dev == side.dev() && e.act == gesture.act() && e.button != 0x06
                        })
                        .map(|e| e.function)
                        .collect();
                    invalid(reading, "gesture (its buttons disagree)", raw_of(&bytes));
                }
                TableValue::Missing if reply => put(reading, &ReadError::NotReported),
                TableValue::Missing => {}
            }
        }
    }
}

/// The answer to the read of one switch alone (the hearing profile's own `0x010D`): what it carries
/// is applied as a push would be, and the switch is "not reported" when the answer lacks it. The
/// row's other switches are not touched.
pub(super) fn apply_one_switch(
    s: &mut DeviceSnapshot,
    model: Option<&'static OppoModel>,
    feature: Feature,
    message: &Message,
    freshness: Freshness,
) {
    apply(s, model, message, freshness, false);
    if let Message::FeatureSwitches(pairs) = message
        && !pairs.iter().any(|(id, _)| *id == feature.id())
        && let Some(o) = s.oppo.as_mut()
    {
        put(o.switch_mut(feature), &ReadError::NotReported);
    }
}

/// `reading` is not read on this link, for `reason`. One that is unsupported for another cause (the
/// model does not have it) stays as it is; `caps_not_read`, the reason of a link with no bitmap yet,
/// gives way to what the bitmap says.
fn not_read<T>(reading: &mut Reading<T>, caps_not_read: &str, reason: &str) {
    let fixed =
        matches!(reading, Reading::Unsupported { reason: before } if before != caps_not_read);
    if !fixed {
        *reading = Reading::Unsupported {
            reason: reason.to_owned(),
        };
    }
}

/// The custom equalizer is not read on this link, for `reason` ([`CUSTOM_EQ_NOT_LISTED`] or
/// [`CUSTOM_EQ_CAPS_NOT_READ`]); a model without it stays as it is.
pub(super) fn custom_eq_not_read(s: &mut DeviceSnapshot, reason: &str) {
    if let Some(o) = s.oppo.as_mut() {
        not_read(&mut o.custom_eq, CUSTOM_EQ_CAPS_NOT_READ, reason);
    }
}

/// The dual connection list is not read on this link, for `reason` ([`HOSTS_NOT_LISTED`] or
/// [`HOSTS_CAPS_NOT_READ`]); a model without it stays as it is.
pub(super) fn hosts_not_read(s: &mut DeviceSnapshot, reason: &str) {
    if let Some(o) = s.oppo.as_mut() {
        not_read(&mut o.hosts, HOSTS_CAPS_NOT_READ, reason);
    }
}

/// The bitmap read on this link has bit 3 clear: every gesture the model has says the gestures are
/// not read (one it lacks stays as it is).
pub(super) fn gestures_not_listed(s: &mut DeviceSnapshot) {
    if let Some(o) = s.oppo.as_mut() {
        o.gestures.each_mut(|_, _, reading| {
            if !matches!(reading, Reading::Unsupported { .. }) {
                *reading = Reading::Unsupported {
                    reason: GESTURES_NOT_LISTED.to_owned(),
                };
            }
        });
    }
}

/// The component id of a battery part.
const fn component_of(part: Part) -> Option<u8> {
    match part {
        Part::Left => Some(1),
        Part::Right => Some(2),
        Part::Case => Some(3),
        Part::Single | Part::FirstEarbud | Part::SecondEarbud => None,
    }
}

/// The battery the earbuds send before they name their model, or without ever naming it.
fn battery_before_the_model(
    s: &mut DeviceSnapshot,
    message: &Message,
    freshness: Freshness,
    reply: bool,
) {
    if let Message::Battery(entries) = message
        && !named_outside_the_table(s)
    {
        reshape(s, entries);
        fill_battery(s, entries, freshness, reply);
    }
}

/// Whether the device named an id that is no earbud model of the table: every reading is then
/// `Unsupported`, and a battery is not shown either.
fn named_outside_the_table(s: &DeviceSnapshot) -> bool {
    s.oppo.as_ref().is_some_and(|o| {
        o.by_name.is_none() && matches!(o.noise_control, Reading::Unsupported { .. })
    })
}

/// The snapshot takes the parts `entries` carry ([`parts_carried`]); a part new to it starts "not
/// read yet" and the list then fills it.
fn reshape(s: &mut DeviceSnapshot, entries: &[BatteryEntry]) {
    let carried = [Part::Left, Part::Right, Part::Case].map(|part| {
        entries
            .iter()
            .any(|e| Some(e.component) == component_of(part))
    });
    let parts = parts_carried(s.parts, carried);
    if parts == s.parts {
        return;
    }
    let old = std::mem::take(&mut s.battery);
    s.parts = parts;
    s.battery = parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: old
                .iter()
                .find(|p| p.part == *part)
                .map_or(Reading::Error(ReadError::NotReadYet), |p| p.reading.clone()),
        })
        .collect();
}

fn apply_battery(
    s: &mut DeviceSnapshot,
    model: &OppoModel,
    entries: &[BatteryEntry],
    freshness: Freshness,
    reply: bool,
) {
    // Every other model keeps its row's parts.
    if model.parts_from_reply() {
        reshape(s, entries);
    }
    fill_battery(s, entries, freshness, reply);
}

fn fill_battery(
    s: &mut DeviceSnapshot,
    entries: &[BatteryEntry],
    freshness: Freshness,
    reply: bool,
) {
    for part in &mut s.battery {
        let entry = match component_of(part.part) {
            Some(component) => entries.iter().find(|e| e.component == component),
            // One battery: the first of components 1, 2 and 3 that is present
            // (opoBudsDevice.js:573-602).
            None => [1u8, 2, 3]
                .iter()
                .find_map(|c| entries.iter().find(|e| e.component == *c)),
        };
        match entry {
            Some(entry) => part.reading = battery_reading(*entry, freshness),
            None if reply => part.reading = Reading::Error(ReadError::NotReported),
            None => {}
        }
    }
}

/// Level 0 is "not reported" and above 100 is invalid (deviceUtils.js:66 `isInvalid`); never a
/// battery of 0%.
fn battery_reading(entry: BatteryEntry, freshness: Freshness) -> Reading<Battery> {
    if entry.level == 0 {
        return Reading::Error(ReadError::NotReported);
    }
    match Percent::new(entry.level) {
        Some(percent) => Reading::Value {
            value: Battery {
                percent,
                charging: Some(entry.charging),
            },
            freshness,
        },
        None => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(entry.level),
        }),
    }
}

/// The session ends: every value turns stale as of `now`; a write still pending is not confirmed.
pub(super) fn stale(s: &mut DeviceSnapshot, now: Timestamp) {
    for part in &mut s.battery {
        update(&mut part.reading, |old| old.make_stale(now));
    }
    update(&mut s.firmware, |old| old.make_stale(now));
    if let Some(o) = s.oppo.as_mut() {
        o.make_stale(now, true);
        // The earbuds may go on ringing, and the snapshot says so.
        o.find = o.find.link_ended();
    }
}

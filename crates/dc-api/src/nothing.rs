//! The Nothing and CMF part of a device snapshot: the readings only these devices have, the
//! settings a front end can ask for, and how such a device's snapshot is filled when no session
//! reads it.
//!
//! Battery, parts and firmware of a Nothing device live in the generic [`DeviceSnapshot`] fields,
//! so there is no second battery anywhere. Every Sony-only field of a Nothing device is
//! `Unsupported`, and every Nothing-only reading of any other device is absent
//! ([`DeviceSnapshot::nothing`] is `None`).
//!
//! This module is the only place a front end imports Nothing types from (`dc_api::nothing`).

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::nothing::gesture;
use dc_protocol::nothing::guard;
use dc_protocol::nothing::models::{BatteryLayout, NothingModel};

pub use dc_protocol::nothing::custom_eq::{Curve as NothingCurve, MAX_GAIN as NOTHING_MAX_GAIN};
pub use dc_protocol::nothing::gesture::{
    Action as NothingAction, Control as NothingControl, Gesture as NothingGesture,
    Press as NothingPress,
};
pub use dc_protocol::nothing::guard::Feature as NothingFeature;
pub use dc_protocol::nothing::hosts::{Host as NothingHost, Hosts as NothingHosts};
pub use dc_protocol::nothing::message::POWER_OFF_MINUTES;
pub use dc_protocol::nothing::models::{EqPreset as NothingEq, NoiseMode as NothingNoise};

use crate::DeviceSnapshot;
use crate::session::reading::time_out;

/// Enhanced bass: on or off, and its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnhancedBass {
    /// Whether it is on.
    pub enabled: bool,
    /// The level (half the wire byte). `None` where the sources disagree on what the byte means
    /// ([`BASS_LEVEL_UNKNOWN`]), and in a request to turn it off, which keeps the device's level.
    pub level: Option<u8>,
}

/// Why a reading of enhanced bass has no level.
pub const BASS_LEVEL_UNKNOWN: &str = "Not known on this model yet";

/// A press that can be given an action, and the actions it takes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NothingGestureChoice {
    /// What is pressed.
    pub control: NothingControl,
    /// How.
    pub press: NothingPress,
    /// What it can do.
    pub actions: Vec<NothingAction>,
    /// Whether a change is for both earbuds at once.
    #[serde(default)]
    pub both_earbuds: bool,
}

/// What the model offers, for a front end to list and to check a value against before it asks.
/// Empty or `None` while the model is not known.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NothingChoices {
    /// The noise control modes the model has.
    pub noise: Vec<NothingNoise>,
    /// The equalizer presets that can be chosen (not `Advanced`, which the device sets itself, and
    /// none in `eq_off`).
    pub eq: Vec<NothingEq>,
    /// The presets the model has that are turned off: asking for one is refused with the reason.
    pub eq_off: Vec<NothingEq>,
    /// The highest enhanced bass level that can be asked for; `None` where it cannot be changed.
    pub bass_max: Option<u8>,
    /// Whether multipoint can be changed from here: not on a model that restarts when it changes.
    pub multipoint_settable: bool,
    /// Whether a custom equalizer curve can be set (each gain up to [`NOTHING_MAX_GAIN`] either
    /// way).
    #[serde(default)]
    pub custom_eq: bool,
    /// The presses that can be changed. Press and hold is one setting for both earbuds.
    #[serde(default)]
    pub gestures: Vec<NothingGestureChoice>,
}

/// The readings only Nothing and CMF devices have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1); a feature the model lacks is
/// `Unsupported`. A setting that can be changed is a [`WriteState`]: the value shown is the last
/// one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NothingReadings {
    /// The model id the device reported, as four upper-case hex digits (`B171`).
    pub model_id: Reading<String>,
    /// Noise control.
    pub noise_control: Reading<WriteState<NothingNoise>>,
    /// Personalised noise cancelling.
    pub personalized_anc: Reading<WriteState<bool>>,
    /// The equalizer preset.
    pub eq_preset: Reading<WriteState<NothingEq>>,
    /// Enhanced bass.
    pub enhanced_bass: Reading<WriteState<EnhancedBass>>,
    /// Low latency mode.
    pub low_latency: Reading<WriteState<bool>>,
    /// After how many minutes the device turns itself off (the CMF Headphone Pro's timed power off).
    pub power_off: Reading<WriteState<u16>>,
    /// Whether it then goes to standby, where it otherwise shuts down; as last read, and sent back unchanged.
    pub power_off_standby: Option<bool>,
    /// What the timer said before this app first changed it, while that is something else than it says.
    pub power_off_before: Option<u16>,
    /// In-ear detection.
    pub in_ear_detection: Reading<WriteState<bool>>,
    /// Spatial audio.
    pub spatial_audio: Reading<WriteState<bool>>,
    /// Multipoint (dual connection). Read-only on a model that restarts when it changes.
    pub multipoint: Reading<WriteState<bool>>,
    /// The custom equalizer curve. It sounds only while the custom preset is selected.
    pub custom_eq: Reading<WriteState<NothingCurve>>,
    /// What each press does.
    pub gestures: Reading<WriteState<Vec<NothingGesture>>>,
    /// The devices it is paired with, for multipoint. Read-only.
    pub paired_devices: Reading<NothingHosts>,
    /// What the model offers.
    pub choices: NothingChoices,
    /// The features turned off on this model, with the reason to show. Their readings are
    /// `Unsupported` with the same reason; a feature the model simply lacks is not here, and
    /// neither is one that is not supported on it yet (its reading says so).
    #[serde(deserialize_with = "dc_core::constants::with_text")]
    pub turned_off: Vec<(NothingFeature, &'static str)>,
    /// The features that are read on this model but not changed, with the reason to show.
    #[serde(deserialize_with = "dc_core::constants::with_text")]
    pub read_only: Vec<(NothingFeature, &'static str)>,
}

/// A Nothing setting a front end can ask the device to change. One variant per writable reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NothingSetting {
    /// Set noise control.
    NoiseControl(NothingNoise),
    /// Turn personalised noise cancelling on or off.
    PersonalizedAnc(bool),
    /// Select an equalizer preset.
    EqPreset(NothingEq),
    /// Set enhanced bass: off, or on at a level from 1.
    EnhancedBass(EnhancedBass),
    /// Turn low latency mode on or off.
    LowLatency(bool),
    /// Change after how many minutes the device turns itself off.
    PowerOffTime(u16),
    /// Put back what the timer said before this app first changed it.
    PutBackPowerOffTime,
    /// Turn in-ear detection on or off.
    InEarDetection(bool),
    /// Turn spatial audio on or off.
    SpatialAudio(bool),
    /// Turn multipoint on or off.
    Multipoint(bool),
    /// Set the custom equalizer curve. The preset stays as it is.
    CustomEq(NothingCurve),
    /// Give a press an action.
    Gesture(NothingGesture),
}

/// Why multipoint is read but never changed on a model that restarts when it changes: said by the
/// session's refusal and by [`NothingReadings::change_refusal`].
pub(crate) const MULTIPOINT_RESTARTS: &str =
    "changing multipoint restarts this device, so it can only be read here";

const BUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const SINGLE: [Part; 1] = [Part::Single];

/// The battery parts a model reports.
pub(crate) fn parts(model: &NothingModel) -> &'static [Part] {
    match model.battery {
        BatteryLayout::Buds => &BUDS,
        BatteryLayout::Single => &SINGLE,
    }
}

/// The kind of device a model is: the headphones of the family say so in their name.
pub(crate) fn class_of(model: &NothingModel) -> DeviceClass {
    if model.name.contains("Headphone") {
        DeviceClass::Headphones
    } else {
        DeviceClass::Earbuds
    }
}

/// Visits every reading of [`NothingReadings`]. `plain` for those that are not written, `write`
/// for those that are.
pub(crate) trait Visitor {
    fn plain<T>(&mut self, reading: &mut Reading<T>);
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>);
}

pub(crate) fn visit(n: &mut NothingReadings, v: &mut impl Visitor) {
    v.plain(&mut n.model_id);
    v.write(&mut n.noise_control);
    v.write(&mut n.personalized_anc);
    v.write(&mut n.eq_preset);
    v.write(&mut n.enhanced_bass);
    v.write(&mut n.low_latency);
    v.write(&mut n.power_off);
    v.write(&mut n.in_ear_detection);
    v.write(&mut n.spatial_audio);
    v.write(&mut n.multipoint);
    v.write(&mut n.custom_eq);
    v.write(&mut n.gestures);
    v.plain(&mut n.paired_devices);
}

/// Every value turns stale as of the time; a pending write is not confirmed first (rule A5).
pub(crate) struct Stale(pub(crate) Timestamp);

impl Visitor for Stale {
    fn plain<T>(&mut self, reading: &mut Reading<T>) {
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = old.make_stale(self.0);
    }
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = time_out(old).make_stale(self.0);
    }
}

/// The device went silent at `.0` with the link still up: every value is stale, a pending write
/// stays pending (its own window decides it).
pub(crate) struct StaleKeepingWrites(pub(crate) Timestamp);

impl Visitor for StaleKeepingWrites {
    fn plain<T>(&mut self, reading: &mut Reading<T>) {
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = old.make_stale(self.0);
    }
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        self.plain(reading);
    }
}

/// A link came up: what a value of an earlier link says is stale, and an error of an earlier
/// link ("not connected", "no reply", "not reported", ...) no longer holds: nothing has been read
/// on this link yet (rule A2).
pub(crate) struct LinkUp(pub(crate) Timestamp);

impl LinkUp {
    fn reset<T>(reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(_)) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
}

impl Visitor for LinkUp {
    fn plain<T>(&mut self, reading: &mut Reading<T>) {
        Self::reset(reading);
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = old.make_stale(self.0);
    }
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        Self::reset(reading);
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = time_out(old).make_stale(self.0);
    }
}

/// `reading` follows the model: `Unsupported` with `why` when the feature is missing or turned off,
/// and not `Unsupported` otherwise (an earlier model guess may have said so).
fn shape<T>(reading: &mut Reading<T>, why: Option<String>) {
    if let Some(reason) = why {
        *reading = Reading::Unsupported { reason };
    } else if matches!(reading, Reading::Unsupported { .. }) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

impl NothingReadings {
    /// Every reading is `why`; nothing is known about the model yet.
    fn unknown(why: &ReadError) -> Self {
        fn e<T>(why: &ReadError) -> Reading<T> {
            Reading::Error(why.clone())
        }
        Self {
            model_id: e(why),
            noise_control: e(why),
            personalized_anc: e(why),
            eq_preset: e(why),
            enhanced_bass: e(why),
            low_latency: e(why),
            power_off: e(why),
            power_off_standby: None,
            power_off_before: None,
            in_ear_detection: e(why),
            spatial_audio: e(why),
            multipoint: e(why),
            custom_eq: e(why),
            gestures: e(why),
            paired_devices: e(why),
            choices: NothingChoices::default(),
            turned_off: Vec::new(),
            read_only: Vec::new(),
        }
    }

    /// Why `feature` is turned off on this model; `None` when it is not (the model has it, lacks
    /// it, or is not known).
    #[must_use]
    pub fn off_reason(&self, feature: NothingFeature) -> Option<&'static str> {
        self.turned_off
            .iter()
            .find(|(f, _)| *f == feature)
            .map(|(_, reason)| *reason)
    }

    /// Why `feature` can be read but not changed on this model; `None` when it can be changed, is
    /// turned off, or is not on it.
    #[must_use]
    pub fn read_only_reason(&self, feature: NothingFeature) -> Option<&'static str> {
        self.read_only
            .iter()
            .find(|(f, _)| *f == feature)
            .map(|(_, reason)| *reason)
    }

    /// Why the session refuses every change of `feature` on this model, whatever the value: it is
    /// turned off, only read, or (multipoint) restarts the device. `None` when it can be changed, and
    /// for a feature the model lacks or that is not supported on it yet, whose reading says so. A
    /// front end shows a control only for a reading the model has and where this is `None`
    /// (rule A10).
    #[must_use]
    pub fn change_refusal(&self, feature: NothingFeature) -> Option<&'static str> {
        self.off_reason(feature)
            .or_else(|| self.read_only_reason(feature))
            .or_else(|| {
                (feature == NothingFeature::Multipoint
                    && !self.choices.multipoint_settable
                    // Before a value is read the model may not be known.
                    && matches!(self.multipoint, Reading::Value { .. }))
                .then_some(MULTIPOINT_RESTARTS)
            })
    }

    /// The readings of a device whose model is `model` (if known) and that nothing has read:
    /// every reading `why`, except those the model lacks (rule A1).
    pub(crate) fn for_model(model: Option<&NothingModel>, why: &ReadError) -> Self {
        let mut readings = Self::unknown(why);
        if let Some(model) = model {
            readings.set_model(model);
        }
        readings
    }

    /// The model is known now: features it lacks become `Unsupported`, and a front end's choices
    /// are filled from its tables.
    pub(crate) fn set_model(&mut self, model: &NothingModel) {
        self.turned_off.clear();
        self.read_only.clear();
        for (feature, has) in features(model) {
            if has
                && guard::unchecked(model, feature).is_none()
                && let Some(reason) = guard::off(model, feature)
            {
                self.turned_off.push((feature, reason));
            }
            if has
                && guard::off(model, feature).is_none()
                && let Some(reason) = guard::read_only(model, feature)
            {
                self.read_only.push((feature, reason));
            }
            let why = match guard::off(model, feature) {
                Some(reason) => Some(reason.to_owned()),
                None if has => None,
                None => Some(format!("{} has no {}", model.name, feature_name(feature))),
            };
            match feature {
                NothingFeature::Noise => shape(&mut self.noise_control, why),
                NothingFeature::PersonalizedAnc => shape(&mut self.personalized_anc, why),
                NothingFeature::Eq => shape(&mut self.eq_preset, why),
                NothingFeature::Bass => shape(&mut self.enhanced_bass, why),
                NothingFeature::Latency => shape(&mut self.low_latency, why),
                NothingFeature::PowerOff => shape(&mut self.power_off, why),
                NothingFeature::InEar => shape(&mut self.in_ear_detection, why),
                NothingFeature::Spatial => shape(&mut self.spatial_audio, why),
                NothingFeature::Multipoint => shape(&mut self.multipoint, why),
                NothingFeature::CustomEq => shape(&mut self.custom_eq, why),
                NothingFeature::Gestures => shape(&mut self.gestures, why),
                NothingFeature::PairedDevices => shape(&mut self.paired_devices, why),
            }
        }
        self.choices = self.choices_for(model);
    }

    /// What can be asked for: nothing of a feature that is turned off.
    fn choices_for(&self, model: &NothingModel) -> NothingChoices {
        let caps = model.caps;
        let on = |feature| self.off_reason(feature).is_none();
        let mut choices = NothingChoices::default();
        if on(NothingFeature::Noise) {
            choices.noise = model.noise.0.iter().map(|(_, mode)| *mode).collect();
        }
        if on(NothingFeature::Eq) && self.read_only_reason(NothingFeature::Eq).is_none() {
            let presets = model.eq.0.iter().map(|(_, preset)| *preset);
            (choices.eq_off, choices.eq) = presets
                .filter(|preset| *preset != NothingEq::Advanced)
                .partition(|preset| guard::preset_off(model, *preset).is_some());
        }
        if on(NothingFeature::Bass) && self.read_only_reason(NothingFeature::Bass).is_none() {
            choices.bass_max = caps.enhanced_bass.map(bass_max);
        }
        choices.multipoint_settable =
            on(NothingFeature::Multipoint) && caps.dual_connection && !caps.dual_connection_reboot;
        let settable = |feature| {
            guard::off(model, feature).is_none() && guard::read_only(model, feature).is_none()
        };
        choices.custom_eq = settable(NothingFeature::CustomEq);
        if settable(NothingFeature::Gestures) {
            choices.gestures = gesture_choices(model);
        }
        choices
    }
}

/// Every press of the model that can be changed. An action that needs a Nothing phone is left out.
fn gesture_choices(model: &NothingModel) -> Vec<NothingGestureChoice> {
    let mut choices = Vec::new();
    for control in [
        NothingControl::Left,
        NothingControl::Right,
        NothingControl::CaseDial,
        NothingControl::CaseDialInCall,
        NothingControl::Wheel,
        NothingControl::Button,
    ] {
        for press in [
            NothingPress::Single,
            NothingPress::Double,
            NothingPress::Triple,
            NothingPress::Hold,
            NothingPress::DoubleHold,
            NothingPress::Rotate,
        ] {
            let actions: Vec<NothingAction> = gesture::accepted(model.id, control, press)
                .iter()
                .copied()
                .filter(|a| !a.needs_nothing_phone())
                .collect();
            let one = |action| NothingGesture {
                control,
                press,
                action,
            };
            let both = actions.first().map(|a| one(*a).for_both_earbuds(model.id));
            if let Some(both_earbuds) = both {
                choices.push(NothingGestureChoice {
                    control,
                    press,
                    actions,
                    both_earbuds,
                });
            }
        }
    }
    choices
}

/// Every feature, and whether the model's table lists it. The last three are in no table: which
/// models they are read on is the guard's list.
fn features(model: &NothingModel) -> [(NothingFeature, bool); 12] {
    let caps = model.caps;
    [
        (NothingFeature::Noise, !model.noise.is_empty()),
        (NothingFeature::PersonalizedAnc, caps.personalized_anc),
        (NothingFeature::Eq, !model.eq.0.is_empty()),
        (NothingFeature::Bass, caps.enhanced_bass.is_some()),
        (NothingFeature::Latency, caps.low_latency),
        (NothingFeature::PowerOff, caps.power_off),
        (NothingFeature::InEar, caps.in_ear_detection),
        (NothingFeature::Spatial, caps.spatial_audio),
        (NothingFeature::Multipoint, caps.dual_connection),
        (NothingFeature::CustomEq, true),
        (NothingFeature::Gestures, true),
        (NothingFeature::PairedDevices, true),
    ]
}

/// What a front end calls the feature, as it sits in a sentence.
pub(crate) fn feature_name(feature: NothingFeature) -> &'static str {
    match feature {
        NothingFeature::Noise => "noise control",
        NothingFeature::PersonalizedAnc => "personalised noise cancelling",
        NothingFeature::Eq => "equalizer",
        NothingFeature::Bass => "enhanced bass",
        NothingFeature::Latency => "low latency mode",
        NothingFeature::PowerOff => "power-off timer",
        NothingFeature::InEar => "in-ear detection",
        NothingFeature::Spatial => "spatial audio",
        NothingFeature::Multipoint => "multipoint",
        NothingFeature::CustomEq => "custom equalizer curve",
        NothingFeature::Gestures => "gestures",
        NothingFeature::PairedDevices => "paired-device list",
    }
}

/// The highest bass level a user can ask for: the model's cap, and never above 5 (plan call 6).
pub(crate) fn bass_max(cap: u8) -> u8 {
    cap.min(5)
}

/// A Sony-only reading, which a Nothing device does not have.
fn no_sony_on<T>(on: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {on}"),
    }
}

/// Fills the snapshot of a Nothing device that no session is reading: its parts and battery, the
/// firmware, the Nothing readings and the Sony fields. `model` is what the name says, if
/// anything.
pub(crate) fn apply(s: &mut DeviceSnapshot, model: Option<&NothingModel>, why: &ReadError) {
    let on = model.map_or("this device", |m| m.name);
    s.listening = no_sony_on(on);
    s.equalizer = no_sony_on(on);
    s.speak_to_chat = no_sony_on(on);
    s.speak_to_chat_config = no_sony_on(on);
    s.touch_functions = no_sony_on(on);
    s.nc_cycle = no_sony_on(on);
    s.dsee = no_sony_on(on);
    s.pause_when_taken_off = no_sony_on(on);
    s.auto_power_off = no_sony_on(on);
    s.voice_notifications = no_sony_on(on);
    s.paired_hosts = no_sony_on(on);
    s.parts = model.map_or(&[], parts);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect();
    s.firmware = Reading::Error(why.clone());
    s.nothing = Some(Box::new(NothingReadings::for_model(model, why)));
}

/// Every reading of a Nothing device becomes `why`, except those the model lacks. Used while no
/// session can run: the control channel is busy, the device went away, or nothing has connected
/// yet.
pub(crate) fn nothing_unreadable(
    s: &mut DeviceSnapshot,
    model: Option<&NothingModel>,
    why: &ReadError,
) {
    apply(s, model, why);
}

/// Sets the model, class, brand and parts of a snapshot once the session knows which model it
/// talks to (the model id the device reported, else its name).
pub(crate) fn set_identity(s: &mut DeviceSnapshot, model: &'static NothingModel) {
    s.model = Some(model.name);
    s.class = Some(class_of(model));
    s.parts = parts(model);
    for part in parts(model) {
        if !s.battery.iter().any(|r| r.part == *part) {
            s.battery.push(PartReading {
                part: *part,
                reading: Reading::Error(ReadError::NotReadYet),
            });
        }
    }
    s.battery.retain(|r| parts(model).contains(&r.part));
    if let Some(n) = s.nothing.as_mut() {
        n.set_model(model);
    }
}

/// A link came up (rule A2): what an earlier link read is stale now, and an error of an earlier
/// link no longer holds. A device that has no Nothing readings yet gets them, "not read yet".
pub(crate) fn link_up(s: &mut DeviceSnapshot, model: Option<&NothingModel>, now: Timestamp) {
    let Some(n) = s.nothing.as_mut() else {
        apply(s, model, &ReadError::NotReadYet);
        return;
    };
    visit(n, &mut LinkUp(now));
    for part in &mut s.battery {
        LinkUp(now).plain(&mut part.reading);
    }
    LinkUp(now).plain(&mut s.firmware);
}

impl NothingReadings {
    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed
    /// first (the link ended, rule A5); without, it stays pending (the link is up).
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        if end_writes {
            visit(self, &mut Stale(since));
        } else {
            visit(self, &mut StaleKeepingWrites(since));
        }
    }
}

#[cfg(test)]
mod tests {
    use dc_core::{Freshness, LinkState};
    use dc_protocol::nothing::models::model_by_id;

    use super::*;

    fn ms(t: i64) -> Timestamp {
        Timestamp::from_millis(t)
    }

    fn confirmed<T>(value: T, at: i64) -> Reading<WriteState<T>> {
        Reading::Value {
            value: WriteState::Confirmed(value),
            freshness: Freshness::Live {
                received_at: ms(at),
            },
        }
    }

    // A silent device with the link up: the values are old, but a write that waits keeps waiting
    // (`DeviceSnapshot::shown`, as for Galaxy).
    #[test]
    fn silence_makes_values_stale_and_keeps_a_pending_write() {
        let mut n = NothingReadings::for_model(model_by_id(0xB171), &ReadError::NotReadYet);
        let pending = WriteState::Pending {
            requested: true,
            last_confirmed: false,
            since: ms(20),
        };
        n.low_latency = Reading::Value {
            value: pending.clone(),
            freshness: Freshness::Live {
                received_at: ms(20),
            },
        };
        n.make_stale(ms(100), false);
        assert_eq!(
            n.low_latency,
            Reading::Value {
                value: pending,
                freshness: Freshness::Stale { since: ms(100) },
            }
        );
    }

    // Rule H3: a turned-off feature is `Unsupported` with its reason and offers nothing to choose; a
    // feature the model lacks is not in the list. Rows: `guard::OFF_ON_MODEL`.
    #[test]
    fn turned_off_features_say_so_and_offer_nothing() {
        // An Ear (stick) (B157). A CMF Buds 2a and a CMF Buds stood here until real ones settled
        // their noise control (abhinavbahadursingh/cmfBuds2 `CLAUDE.md` L91-92, commit 9772e36;
        // YTArmen/cmf-buds-linux `README.md` L134, commit 1e4dc03).
        let n = NothingReadings::for_model(model_by_id(0xB157), &ReadError::NotReadYet);
        let reason = n.off_reason(NothingFeature::Noise).unwrap();
        assert_eq!(
            n.noise_control,
            Reading::Unsupported {
                reason: reason.to_owned()
            }
        );
        assert_eq!(n.choices.noise, []);
        assert_eq!(n.off_reason(NothingFeature::Spatial), None);
        assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
        // A CMF Buds Neo (B193). A CMF Buds 2 stood here until 2026-12-25: `guard::OFF_PRESETS`.
        let neo = NothingReadings::for_model(model_by_id(0xB193), &ReadError::NotReadYet);
        assert!(neo.choices.eq_off.contains(&NothingEq::Dirac));
        assert!(!neo.choices.eq.contains(&NothingEq::Dirac));
        let buds_2 = NothingReadings::for_model(model_by_id(0xB179), &ReadError::NotReadYet);
        assert_eq!(buds_2.choices.eq_off, []);
        assert!(buds_2.choices.eq.contains(&NothingEq::Dirac));
    }

    // A reading no source shows on this model says so and is not on the list of disputes; a model
    // that came after upstream's list has what its sources open, and says of the rest why not. Rows:
    // `guard::READS_BY_MODEL`, `guard::RESTS_ON`.
    #[test]
    fn an_unchecked_feature_says_it_is_not_supported_yet() {
        let not_yet = |r: &Reading<WriteState<Vec<NothingGesture>>>| matches!(r, Reading::Unsupported { reason } if reason.contains("not confirmed on this model yet, so Device Center does not show it"));
        let ear = NothingReadings::for_model(model_by_id(0xB171), &ReadError::NotReadYet);
        assert!(not_yet(&ear.gestures), "{:?}", ear.gestures);
        assert_eq!(ear.off_reason(NothingFeature::Gestures), None);
        assert!(!ear.choices.custom_eq && ear.choices.gestures.is_empty());
        let clip = NothingReadings::for_model(model_by_id(0xB189), &ReadError::NotReadYet);
        assert_eq!(clip.low_latency, Reading::Error(ReadError::NotReadYet));
        assert!(
            matches!(&clip.spatial_audio, Reading::Unsupported { reason }
                if reason.contains("not confirmed on this model yet")),
            "{:?}",
            clip.spatial_audio
        );
        let off: Vec<_> = clip
            .turned_off
            .iter()
            .map(|(feature, _)| *feature)
            .collect();
        assert_eq!(off, [NothingFeature::Bass, NothingFeature::Spatial]);
        assert_eq!(clip.read_only, []);
    }

    // Rows: `guard::WRITES_BY_MODEL` and `gesture::accepted`.
    #[test]
    fn gesture_and_curve_choices_follow_the_guard() {
        let of = |id| NothingReadings::for_model(model_by_id(id), &ReadError::NotReadYet);
        // Four presses of each earbud (only read until 2026-12-25).
        let ear_2 = of(0xB155);
        assert!(ear_2.choices.custom_eq);
        assert_eq!(ear_2.choices.gestures.len(), 8);
        // Read, not written.
        let plus = of(0xB184);
        assert!(!plus.choices.custom_eq);
        assert!(plus.read_only_reason(NothingFeature::CustomEq).is_some());
        let headphone = of(0xB170);
        assert!(!headphone.choices.custom_eq);
        assert_eq!(headphone.choices.gestures.len(), 3);
        // An action for a Nothing phone is not offered.
        assert!(
            headphone.choices.gestures.iter().all(|c| {
                !c.actions.contains(&NothingAction::ChannelHop) && !c.actions.is_empty()
            })
        );
        assert_eq!(of(0xB172).choices.gestures.len(), 15);
    }

    #[test]
    fn make_stale_marks_nothing_readings() {
        // derived-upstream: deviceConfigs/NothingEar.js (B171 has noise control, personalised ANC,
        // equalizer, enhanced bass, in-ear detection, low latency and dual connection), c7d169b.
        let model = model_by_id(0xB171).unwrap();
        let mut n = NothingReadings::for_model(Some(model), &ReadError::NotReadYet);
        n.noise_control = confirmed(NothingNoise::Transparency, 10);
        n.low_latency = Reading::Value {
            value: WriteState::Pending {
                requested: true,
                last_confirmed: false,
                since: ms(20),
            },
            freshness: Freshness::Snapshot { read_at: ms(20) },
        };
        n.model_id = Reading::Value {
            value: "B171".to_owned(),
            freshness: Freshness::Snapshot { read_at: ms(5) },
        };
        let mut s =
            DeviceSnapshot::not_connected(dc_core::DeviceId::from_bytes([1; 16]), None, None, None);
        s.nothing = Some(Box::new(n));
        s.make_stale(ms(100));
        let n = s.nothing.unwrap();
        let stale = Freshness::Stale { since: ms(100) };
        assert_eq!(
            n.noise_control,
            Reading::Value {
                value: WriteState::Confirmed(NothingNoise::Transparency),
                freshness: stale
            }
        );
        // a pending write ends with the link: not confirmed, and the shown value is the old one
        assert_eq!(
            n.low_latency,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: true,
                    last_confirmed: false
                },
                freshness: stale
            }
        );
        assert_eq!(
            n.model_id,
            Reading::Value {
                value: "B171".to_owned(),
                freshness: stale
            }
        );
        // the model lacks spatial audio: still unsupported, not stale
        assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
        let _ = LinkState::NotConnected { last_seen: None };
    }

    #[test]
    fn link_up_resets_errors_and_marks_values_stale() {
        let model = model_by_id(0xB171).unwrap();
        let mut n = NothingReadings::for_model(Some(model), &ReadError::NotConnected);
        n.noise_control = confirmed(NothingNoise::Off, 10);
        n.eq_preset = Reading::Error(ReadError::NoReply);
        visit(&mut n, &mut LinkUp(ms(50)));
        assert_eq!(
            n.noise_control,
            Reading::Value {
                value: WriteState::Confirmed(NothingNoise::Off),
                freshness: Freshness::Stale { since: ms(50) }
            }
        );
        // an error of the earlier link no longer holds: nothing is read on this link yet
        assert_eq!(n.eq_preset, Reading::Error(ReadError::NotReadYet));
        assert_eq!(n.low_latency, Reading::Error(ReadError::NotReadYet));
        assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
    }

    #[test]
    fn choices_follow_the_model_tables() {
        // derived-upstream: deviceConfigs/NothingEar.js (bass level 5, dual connection, no
        // reboot) and CMFBudsPro2.js (dual connection with reboot), c7d169b; via the model table.
        let ear = NothingReadings::for_model(model_by_id(0xB171), &ReadError::NotReadYet);
        assert_eq!(ear.choices.bass_max, Some(5));
        assert!(ear.choices.multipoint_settable);
        assert!(!ear.choices.eq.contains(&NothingEq::Advanced));
        assert_ne!(ear.choices.noise, Vec::new());
        let unknown = NothingReadings::for_model(None, &ReadError::NotConnected);
        assert_eq!(unknown.choices, NothingChoices::default());
        assert_eq!(
            unknown.noise_control,
            Reading::Error(ReadError::NotConnected)
        );
    }

    #[test]
    fn identity_follows_the_model() {
        let mut s =
            DeviceSnapshot::not_connected(dc_core::DeviceId::from_bytes([1; 16]), None, None, None);
        apply(&mut s, None, &ReadError::NotReadYet);
        assert!(s.parts.is_empty() && s.battery.is_empty());
        set_identity(&mut s, model_by_id(0xB198).unwrap());
        assert_eq!(s.model, Some("Nothing Headphone (a)"));
        assert_eq!(s.class, Some(DeviceClass::Headphones));
        assert_eq!(s.parts, &[Part::Single]);
        assert_eq!(s.battery.len(), 1);
        // a later model drops the parts it does not have
        set_identity(&mut s, model_by_id(0xB171).unwrap());
        assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
        assert_eq!(s.battery.len(), 3);
        assert!(s.battery.iter().all(|b| b.part != Part::Single));
        let n = s.nothing.unwrap();
        assert_eq!(n.noise_control, Reading::Error(ReadError::NotReadYet));
    }
}

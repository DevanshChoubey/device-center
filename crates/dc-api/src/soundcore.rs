//! The Anker Soundcore part of a device snapshot: the readings only Soundcore earbuds have, the
//! settings a front end can ask for, and how a Soundcore device's snapshot is filled when no
//! session reads it.
//!
//! Battery, parts and firmware of a Soundcore device live in the generic [`DeviceSnapshot`]
//! fields, so there is no second battery anywhere. Every Sony-only field of a Soundcore device
//! is `Unsupported`, and every Soundcore-only reading of any other device is absent
//! ([`DeviceSnapshot::soundcore`] is `None`).
//!
//! This module is the only place a front end imports Soundcore types from (`dc_api::soundcore`).

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::soundcore::guard::{Refusal, nothing_sent, read_only};
use dc_protocol::soundcore::messages::{MessageError, ModesFormat, Request};
use dc_protocol::soundcore::models::{Body, Feature, SoundcoreModel};

pub use dc_protocol::soundcore::eq::{EqPreset, EqState, HearIdKind};
pub use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, Gesture, GestureAction, Immersive, NcMode, RefreshRate,
    SoundcoreAutoPowerOff, SoundcoreHost, TransparencyMode, TransportMode, VolumeLimit,
};
pub use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use crate::DeviceSnapshot;
use crate::session::reading::time_out;
pub use crate::session::soundcore::noise_option_off;
pub use crate::session::soundcore::offer::SoundcoreOffer;
use crate::snapshot::SettingsSupport;

/// One touch gesture and what it does now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GestureReading {
    /// Which press on which earbud.
    pub button: Button,
    /// What it does; written as the action, the rest of the byte is carried back unchanged.
    pub reading: Reading<WriteState<Gesture>>,
}

/// One on/off setting of the earbuds and its state.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FlagReading {
    /// Which setting.
    pub flag: Flag,
    /// Whether it is on.
    pub reading: Reading<WriteState<bool>>,
}

/// The readings only Soundcore earbuds have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SoundcoreReadings {
    /// Ambient sound control: noise cancelling, transparency or normal.
    pub ambient: Reading<WriteState<AmbientMode>>,
    /// How noise cancelling is driven.
    pub nc_mode: Reading<WriteState<NcMode>>,
    /// The manual noise-cancelling level.
    pub manual_level: Reading<WriteState<u8>>,
    /// The highest manual level this model has, where it has manual levels.
    pub manual_level_max: Option<u8>,
    /// The adaptive noise-cancelling level the device reports; it is not set from here.
    pub adaptive_level: Reading<WriteState<u8>>,
    /// The transparency flavour.
    pub transparency: Reading<WriteState<TransparencyMode>>,
    /// The way of travelling for transportation noise cancelling.
    pub transport: Reading<WriteState<TransportMode>>,
    /// Wind noise reduction.
    pub wind_noise: Reading<WriteState<bool>>,
    /// Environment detection.
    pub environment_detection: Reading<WriteState<bool>>,
    /// The equalizer.
    pub equalizer: Reading<WriteState<EqState>>,
    /// What each touch gesture does.
    pub gestures: Vec<GestureReading>,
    /// The ambient modes the noise control gesture cycles through.
    pub cycle: Reading<WriteState<CycleSet>>,
    /// The on/off settings.
    pub flags: Vec<FlagReading>,
    /// Automatic power off.
    pub auto_power_off: Reading<WriteState<SoundcoreAutoPowerOff>>,
    /// The immersive experience (off, game or movie), on a model that has it.
    pub immersive: Reading<WriteState<Immersive>>,
    /// The volume limiter. Read-only in this app (owner ruling).
    pub volume_limit: Reading<VolumeLimit>,
    /// LDAC on or off.
    pub ldac: Reading<bool>,
    /// Multipoint (dual connection) on or off.
    pub multipoint: Reading<bool>,
    /// The devices the earbuds remember for dual connection.
    pub hosts: Reading<Vec<SoundcoreHost>>,
    /// Why a setting is not changed whatever its value, for what the device last reported.
    pub reported_off: ReportedOff,
}

/// Reasons that come from what this device reported and not from its model: a session refuses the
/// change with the same words. A front end asks [`SoundcoreOffer`], which includes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReportedOff {
    /// Why no part of noise control is changed, if none is.
    pub noise_control: Option<String>,
    /// Why the equalizer is not changed, if it is not.
    pub equalizer: Option<String>,
}

/// A Soundcore setting a front end can ask the device to change. One variant per writable
/// reading of [`SoundcoreReadings`]; the volume limiter, LDAC and the host list are read-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SoundcoreSetting {
    /// Set ambient sound control.
    Ambient(AmbientMode),
    /// Set how noise cancelling is driven.
    NcMode(NcMode),
    /// Set the manual noise-cancelling level, from 1 to [`SoundcoreReadings::manual_level_max`].
    ManualLevel(u8),
    /// Set the transparency flavour.
    Transparency(TransparencyMode),
    /// Set the way of travelling.
    Transport(TransportMode),
    /// Turn wind noise reduction on or off.
    WindNoise(bool),
    /// Turn environment detection on or off.
    EnvironmentDetection(bool),
    /// Select an equalizer preset.
    EqPreset(EqPreset),
    /// Set the custom equalizer curve: eight bands in whole dB.
    EqCustom([i8; 8]),
    /// Set what a touch gesture does.
    Gesture {
        /// Which press on which earbud.
        button: Button,
        /// What it should do.
        action: GestureAction,
    },
    /// Set the ambient modes the noise control gesture cycles through (at least two).
    NoiseCycle(CycleSet),
    /// Turn an on/off setting on or off.
    Flag(Flag, bool),
    /// Set automatic power off.
    AutoPowerOff(SoundcoreAutoPowerOff),
    /// Set the immersive experience.
    Immersive(Immersive),
}

/// The centre of each band of the custom equalizer curve, in Hz.
///
/// derived-upstream: `BudsLink` `deviceConfigs/Liberty-4-NC.js:64` (`equalizer.freqs`), a7fce99; `OpenSCQ30`
/// `common/modules/equalizer.rs` (`band_hz`), b9d2bab.
pub const EQ_BAND_HZ: [u16; 8] = [100, 200, 400, 800, 1600, 3200, 6400, 12800];

/// The highest gain of a band of the custom curve, in whole dB; the lowest is minus this.
pub const EQ_RANGE_DB: i8 = 6;

/// The curve of a preset in whole dB, to start a custom curve from. `None` for a preset this app does not know.
#[must_use]
pub fn preset_curve(preset: EqPreset) -> Option<[i8; 8]> {
    let tenths = preset.bands_tenths()?;
    let mut curve = [0; 8];
    for (slot, t) in curve.iter_mut().zip(tenths) {
        *slot = whole_db(t)?;
    }
    Some(curve)
}

/// A band the device reported, in whole dB. `None` when it is between two, or outside [`EQ_RANGE_DB`]: a
/// write has whole dB only, so it could not carry the band back as it is.
#[must_use]
pub fn whole_db(tenths: i16) -> Option<i8> {
    if tenths % 10 != 0 {
        return None;
    }
    i8::try_from(tenths / 10)
        .ok()
        .filter(|db| db.unsigned_abs() <= EQ_RANGE_DB.unsigned_abs())
}

const HEADPHONES: [Part; 1] = [Part::Single];
const EARBUDS: [Part; 2] = [Part::Left, Part::Right];
const EARBUDS_AND_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// What a Soundcore model is.
pub(crate) fn class(model: &SoundcoreModel) -> DeviceClass {
    match model.body {
        Body::Earbuds => DeviceClass::Earbuds,
        Body::Headband => DeviceClass::Headphones,
    }
}

/// Where the settings of a Soundcore model that has a session are changed.
pub(crate) fn settings_support(model: &SoundcoreModel) -> SettingsSupport {
    if read_only(model).is_some() {
        SettingsSupport::ReadingsOnly
    } else {
        SettingsSupport::CliOnly
    }
}

/// A device that was tried by its name sent a state that names `model`: from now on it is this model.
pub(crate) fn soundcore_identified(s: &mut DeviceSnapshot, model: &SoundcoreModel) {
    s.model = Some(model.name);
    s.class = Some(class(model));
    s.brand = Some(Brand::Soundcore);
    s.identified = true;
    s.settings = settings_support(model);
    soundcore_unreadable(s, model, &ReadError::NotReadYet);
}

/// The battery parts a Soundcore model reports: headphones are one part; earbuds are two, and the
/// case if the state has one (a case battery this app cannot read yet is still a part, with its
/// reason).
pub(crate) fn parts(model: &SoundcoreModel) -> &'static [Part] {
    if model.body == Body::Headband {
        &HEADPHONES
    } else if model.layout.case_battery.is_some() || model.unported(Feature::CaseBattery).is_some()
    {
        &EARBUDS_AND_CASE
    } else {
        &EARBUDS
    }
}

/// Why the battery level of `part` is not shown, if the model has one that this app cannot read.
pub(crate) fn battery_gap(model: &SoundcoreModel, part: Part) -> Option<&'static str> {
    match part {
        Part::Case if model.layout.case_battery.is_some() => None,
        Part::Case => model.unported(Feature::CaseBattery),
        Part::Single | Part::Left | Part::Right | Part::FirstEarbud | Part::SecondEarbud => {
            model.unported(Feature::EarbudBattery)
        }
    }
}

/// Why the host list is not asked for on a model that has one, if the wire guard refuses it.
pub(crate) fn hosts_off(model: &SoundcoreModel) -> Option<&'static str> {
    match Request::GetHosts.frame(model) {
        Err(MessageError::Refused(Refusal::NotForModel { reason, .. })) => Some(reason),
        Ok(_) | Err(_) => None,
    }
}

/// A reading with no value for `reason`.
pub(crate) fn gap_of<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// The reason of a reading the model does not have.
pub(crate) fn not_available(model: &SoundcoreModel) -> String {
    format!("not available on {}", model.name)
}

fn unsupported<T>(model: &SoundcoreModel) -> Reading<T> {
    gap_of(&not_available(model))
}

/// A Soundcore reading the model's row does not have. The row of a model that is sent nothing is not
/// checked, so it does not say what the model lacks: the reading gives that reason instead (rule A1).
fn lacks<T>(model: &SoundcoreModel) -> Reading<T> {
    match nothing_sent(model) {
        Some(reason) => gap_of(reason),
        None => unsupported(model),
    }
}

/// A reading with no value: `why`, or the reason nothing is sent to the model.
fn blank<T>(model: &SoundcoreModel, why: &ReadError) -> Reading<T> {
    match nothing_sent(model) {
        Some(reason) => gap_of(reason),
        None => Reading::Error(why.clone()),
    }
}

/// A reading of the state message: [`blank`] when the model's layout has it, else why not.
fn field<T>(
    model: &SoundcoreModel,
    offset: Option<usize>,
    feature: Option<Feature>,
    why: &ReadError,
) -> Reading<T> {
    if offset.is_some() {
        return blank(model, why);
    }
    match feature.and_then(|f| model.unported(f)) {
        Some(reason) => gap_of(reason),
        None => lacks(model),
    }
}

/// A reading of the sound modes block: [`blank`] when the model's format has it, else why not.
fn sound_mode<T>(model: &SoundcoreModel, has: bool, why: &ReadError) -> Reading<T> {
    field(model, has.then_some(0), Some(Feature::SoundModes), why)
}

impl SoundcoreReadings {
    /// Every reading for `why`, except those the model lacks (rule A1).
    pub(crate) fn for_model(model: &SoundcoreModel, why: &ReadError) -> Self {
        let l = &model.layout;
        let flags = l
            .flags
            .iter()
            .map(|slot| FlagReading {
                flag: slot.flag,
                reading: blank(model, why),
            })
            .collect();
        let gestures = model
            .button_order
            .iter()
            .map(|button| GestureReading {
                button: *button,
                reading: field(
                    model,
                    l.buttons.map(|(at, _)| at),
                    Some(Feature::Gestures),
                    why,
                ),
            })
            .collect();
        let format = l.sound_modes.map(|(_, format)| format);
        let has = |part: fn(&ModesFormat) -> bool| format.is_some_and(part);
        Self {
            ambient: sound_mode(model, format.is_some(), why),
            nc_mode: sound_mode(model, has(|f| f.nc_mode.is_some()), why),
            manual_level: sound_mode(model, has(|f| f.manual.is_some()), why),
            manual_level_max: format.and_then(|f| f.manual).map(|(_, (_, max))| max),
            adaptive_level: sound_mode(model, has(|f| f.adaptive.is_some()), why),
            transparency: sound_mode(model, has(|f| f.transparency.is_some()), why),
            transport: sound_mode(model, has(|f| f.transport.is_some()), why),
            wind_noise: sound_mode(model, has(|f| f.wind.is_some()), why),
            environment_detection: sound_mode(model, has(|f| f.environment.is_some()), why),
            equalizer: field(
                model,
                l.equalizer.map(|(at, _)| at),
                Some(Feature::Equalizer),
                why,
            ),
            gestures,
            cycle: field(model, l.ambient_cycle, None, why),
            flags,
            auto_power_off: field(model, l.auto_power_off, Some(Feature::AutoPowerOff), why),
            immersive: field(model, l.immersive, None, why),
            volume_limit: field(model, l.limit_volume, None, why),
            ldac: if model.ldac {
                blank(model, why)
            } else {
                lacks(model)
            },
            multipoint: if model.dual_connection {
                blank(model, why)
            } else {
                lacks(model)
            },
            hosts: if !model.dual_connection {
                lacks(model)
            } else if let Some(reason) = hosts_off(model) {
                gap_of(reason)
            } else {
                blank(model, why)
            },
            reported_off: ReportedOff::default(),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed
    /// first (the link ended, rule A5); without, it stays pending (the link is up).
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn stale<T>(reading: &mut Reading<T>, since: Timestamp) {
            let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
            *reading = old.make_stale(since);
        }
        let stale_write = StaleWrite { since, end_writes };
        stale_write.apply(&mut self.ambient);
        stale_write.apply(&mut self.nc_mode);
        stale_write.apply(&mut self.manual_level);
        stale_write.apply(&mut self.adaptive_level);
        stale_write.apply(&mut self.transparency);
        stale_write.apply(&mut self.transport);
        stale_write.apply(&mut self.wind_noise);
        stale_write.apply(&mut self.environment_detection);
        stale_write.apply(&mut self.equalizer);
        for gesture in &mut self.gestures {
            stale_write.apply(&mut gesture.reading);
        }
        stale_write.apply(&mut self.cycle);
        for flag in &mut self.flags {
            stale_write.apply(&mut flag.reading);
        }
        stale_write.apply(&mut self.auto_power_off);
        stale_write.apply(&mut self.immersive);
        stale(&mut self.volume_limit, since);
        stale(&mut self.ldac, since);
        stale(&mut self.multipoint, since);
        stale(&mut self.hosts, since);
    }
}

/// Makes a setting stale, with its pending write ended or kept.
#[derive(Clone, Copy)]
struct StaleWrite {
    since: Timestamp,
    end_writes: bool,
}

impl StaleWrite {
    fn apply<T>(self, reading: &mut Reading<WriteState<T>>) {
        let mut old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        if self.end_writes {
            old = time_out(old);
        }
        *reading = old.make_stale(self.since);
    }
}

/// Fills the snapshot of a Soundcore device that no session is reading: its parts and battery,
/// the firmware, the Soundcore readings and the Sony fields.
pub(crate) fn apply(s: &mut DeviceSnapshot, model: &SoundcoreModel, why: &ReadError) {
    s.listening = unsupported(model);
    s.equalizer = unsupported(model);
    s.speak_to_chat = unsupported(model);
    s.speak_to_chat_config = unsupported(model);
    s.touch_functions = unsupported(model);
    s.nc_cycle = unsupported(model);
    s.dsee = unsupported(model);
    s.pause_when_taken_off = unsupported(model);
    s.auto_power_off = unsupported(model);
    s.voice_notifications = unsupported(model);
    s.paired_hosts = unsupported(model);
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: match nothing_sent(model).or_else(|| battery_gap(model, *part)) {
                Some(reason) => gap_of(reason),
                None => blank(model, why),
            },
        })
        .collect();
    s.firmware = match nothing_sent(model).or_else(|| model.unported(Feature::Firmware)) {
        Some(reason) => gap_of(reason),
        None => blank(model, why),
    };
    s.soundcore = Some(Box::new(SoundcoreReadings::for_model(model, why)));
}

/// Every reading of a Soundcore device becomes `why`, except those the model lacks. Used while
/// no session can run: the control channel is busy, the device went away, or nothing has
/// connected yet.
pub(crate) fn soundcore_unreadable(
    s: &mut DeviceSnapshot,
    model: &SoundcoreModel,
    why: &ReadError,
) {
    apply(s, model, why);
}

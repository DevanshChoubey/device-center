//! The OPPO-family part of a device snapshot (`OnePlus` and Realme earbuds): the readings only
//! these earbuds have, the settings a front end can ask for, and how an OPPO-family device's
//! snapshot is filled when no session reads it.
//!
//! The family is recognised by its service UUID alone; the model (and with it the brand) comes
//! from the product id the earbuds report, so a snapshot starts as [`FAMILY_LABEL`] with no brand
//! and every reading an error, and the session fills in model, brand and parts once the earbuds
//! have said which they are.
//!
//! Battery, parts and firmware live in the generic [`DeviceSnapshot`] fields, so there is no
//! second battery anywhere. Every Sony-only field of an OPPO-family device is `Unsupported`, and
//! every OPPO-only reading of any other device is absent ([`DeviceSnapshot::oppo`] is `None`).
//!
//! This module is the only place a front end imports OPPO types from (`dc_api::oppo`).

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::oppo::guard::write_off;
use dc_protocol::oppo::messages::Request;

pub use dc_protocol::oppo::models::{
    AncLevel, FAMILY_LABEL, Feature, NoiseMode, OppoEqPreset, OppoModel, model_by_label,
    model_by_product_id, unconfirmed_models,
};

use crate::DeviceSnapshot;
use crate::session::reading::time_out;

/// The readings only OPPO-family earbuds have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OppoReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The equaliser preset.
    pub eq_preset: Reading<WriteState<OppoEqPreset>>,
    /// The bass level, in the model's own steps.
    pub bass_level: Reading<WriteState<i8>>,
    /// In-ear detection on or off.
    pub in_ear_detection: Reading<WriteState<bool>>,
    /// Low-latency game mode on or off.
    pub game_mode: Reading<WriteState<bool>>,
    /// Dual connection on or off.
    pub dual_connection: Reading<WriteState<bool>>,
    /// Wind noise reduction on or off.
    pub wind_noise: Reading<WriteState<bool>>,
    /// Vocal enhancement on or off.
    pub vocal_enhancement: Reading<WriteState<bool>>,
    /// Spatial audio on or off.
    pub spatial_audio: Reading<WriteState<bool>>,
    /// High-res audio on or off.
    pub high_res: Reading<WriteState<bool>>,
    /// Dynamic bass on or off.
    pub dynamic_bass: Reading<WriteState<bool>>,
    /// Auto answer on or off.
    pub auto_answer: Reading<WriteState<bool>>,
    /// The product id of the model's row, once the earbuds have named their model: two models can
    /// share a name, so the model is found by this id. `None` while the model is not known, and in a
    /// snapshot saved before the id was kept.
    #[serde(default)]
    pub product_id: Option<u32>,
}

/// An OPPO-family setting a front end can ask the device to change. One variant per writable
/// reading of [`OppoReadings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OppoSetting {
    /// Set the noise control mode.
    NoiseControl(NoiseMode),
    /// Select an equaliser preset of the model's table.
    EqPreset(OppoEqPreset),
    /// Set the bass level; refused unless dynamic bass is confirmed on.
    BassLevel(i8),
    /// Turn an on/off feature on or off.
    Switch(Feature, bool),
}

const WITH_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const LEFT_RIGHT: [Part; 2] = [Part::Left, Part::Right];
const LEFT_CASE: [Part; 2] = [Part::Left, Part::Case];
const RIGHT_CASE: [Part; 2] = [Part::Right, Part::Case];
const SINGLE: [Part; 1] = [Part::Single];
const NONE: [Part; 0] = [];

/// The battery parts of a model: both earbuds and the case, or one battery; none while the model
/// is not known. A model whose parts come from its battery reply starts as one battery, a reading
/// with no value until the reply names its parts ([`parts_carried`]).
pub(crate) fn parts(model: Option<&OppoModel>) -> &'static [Part] {
    match model {
        None => &NONE,
        Some(m) if m.parts_from_reply() => &SINGLE,
        Some(m) if m.left_right_case => &WITH_CASE,
        Some(_) => &SINGLE,
    }
}

/// The parts of a model whose parts come from its battery reply, once a battery list has named
/// `carried` (left, right, case): the named parts shown so far and those carried, in left, right,
/// case order. While at most one part has been named it stays one battery. The parts only grow: a
/// part a later list leaves out stays, and reads as that list says.
pub(crate) fn parts_carried(shown: &[Part], carried: [bool; 3]) -> &'static [Part] {
    let [left, right, case] = carried;
    let has = |part: Part, now: bool| now || shown.contains(&part);
    match (
        has(Part::Left, left),
        has(Part::Right, right),
        has(Part::Case, case),
    ) {
        (true, true, true) => &WITH_CASE,
        (true, true, false) => &LEFT_RIGHT,
        (true, false, true) => &LEFT_CASE,
        (false, true, true) => &RIGHT_CASE,
        (true | false, false, false) | (false, true, false) | (false, false, true) => &SINGLE,
    }
}

/// The model a snapshot names: its brand and model name, both set only once the product id has
/// been read.
pub(crate) fn model_of(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    let brand = s.brand?;
    let name = s.model?;
    match s.oppo.as_ref().and_then(|o| o.product_id) {
        // The id names the row; a row of another name means the snapshot is not that model.
        Some(id) => model_by_product_id(id).filter(|m| m.brand == brand && m.name == name),
        // No id kept: the name, which finds nothing when two rows share it.
        None => model_by_label(brand, name),
    }
}

/// The OPPO-family model of a device, once its earbuds have said which they are; `None` before
/// that and for every other family.
#[must_use]
pub fn model(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    s.oppo.as_ref()?;
    model_of(s)
}

/// Whether this app sends `setting` to `model`: the model has it, and it is not on the protocol's
/// list of changes not made (`docs/oppo-id-audit.md`), whose reason `dcx` shows and a write is
/// refused with. A front end asks this rather than reading the reason. The value itself is not
/// checked against the readings (a write still needs a current one).
#[must_use]
pub fn changes(model: &OppoModel, setting: OppoSetting) -> bool {
    let request = match setting {
        OppoSetting::NoiseControl(mode) => match model.noise_of(mode) {
            Some(bytes) => Request::SetNoiseControl(bytes.set),
            None => return false,
        },
        OppoSetting::EqPreset(preset) => match model.preset_id(preset) {
            Some(id) => Request::SetEqPreset(id),
            None => return false,
        },
        OppoSetting::BassLevel(level) if model.bass_level => Request::SetBassLevel(level),
        OppoSetting::Switch(feature, on) if model.has(feature) => {
            Request::SetFeatureSwitch(feature, on)
        }
        // A bass level or a switch the model does not have.
        OppoSetting::BassLevel(_) | OppoSetting::Switch(..) => return false,
    };
    write_off(model, &request).is_none()
}

/// Whether this app changes `feature` on `model`, either way. `false` for a switch it only reads.
#[must_use]
pub fn changes_switch(model: &OppoModel, feature: Feature) -> bool {
    changes(model, OppoSetting::Switch(feature, true))
        && changes(model, OppoSetting::Switch(feature, false))
}

/// Whether this app only reads every setting of `model` (the Buds Wireless 3): no change of any
/// kind is sent to it.
#[must_use]
pub fn reads_only(model: &OppoModel) -> bool {
    let noise = model
        .noise
        .iter()
        .any(|n| changes(model, OppoSetting::NoiseControl(n.mode)));
    let eq = model
        .eq_presets
        .iter()
        .any(|(p, _)| changes(model, OppoSetting::EqPreset(*p)));
    let bass = changes(model, OppoSetting::BassLevel(0));
    let switch = model.features.iter().any(|f| changes_switch(model, *f));
    !(noise || eq || bass || switch)
}

fn error<T>(why: &ReadError) -> Reading<T> {
    Reading::Error(why.clone())
}

/// Why a setting of an unconfirmed model whose row gives nothing to read is not read: nothing
/// says the model lacks it, so it is not called missing (rule A1).
pub(crate) const NO_DATA: &str = "no data for this model yet";

fn unsupported<T>(model: &OppoModel) -> Reading<T> {
    let reason = if model.has_no_data() {
        NO_DATA.to_owned()
    } else {
        format!("not on {}", model.name)
    };
    Reading::Unsupported { reason }
}

/// Why a setting the source lists for a model, and this app leaves out on purpose, is neither read
/// nor changed ([`OppoModel::switch_not_ported`], [`OppoModel::bass_level_not_ported`]). It is not
/// called missing: the source says the model has it (rule A1).
pub(crate) const NOT_PORTED: &str = "not ported yet";

/// `Unsupported` as not ported where `out` says the model's setting is left out on purpose, else
/// as [`gate_by`].
fn not_ported_or<T>(
    model: Option<&OppoModel>,
    why: &ReadError,
    out: impl FnOnce(&OppoModel) -> bool,
    has: impl FnOnce(&OppoModel) -> bool,
) -> Reading<T> {
    match model {
        Some(m) if out(m) => Reading::Unsupported {
            reason: NOT_PORTED.to_owned(),
        },
        _ => gate_by(model, why, has),
    }
}

/// Why the equalizer of a model whose presets have no name of ours yet is neither read nor
/// changed. It is not called missing: the model has one (rule A1).
pub(crate) const EQ_NOT_PORTED: &str = "this model's equalizer presets are not ported yet";

/// The equalizer reading of a model: `error`, `Unsupported` as not ported where the model has an
/// equalizer with no preset of ours, or as not on the model.
fn eq_gated<T>(model: Option<&OppoModel>, why: &ReadError) -> Reading<T> {
    match model {
        Some(m) if m.eq_not_ported() => Reading::Unsupported {
            reason: EQ_NOT_PORTED.to_owned(),
        },
        _ => gate_by(model, why, |m| !m.eq_presets.is_empty()),
    }
}

/// `error`, unless the model lacks the thing.
fn gated<T>(has: bool, model: &OppoModel, why: &ReadError) -> Reading<T> {
    if has { error(why) } else { unsupported(model) }
}

/// `error`, or `Unsupported` when the model is known and `has` says it lacks the thing; with no
/// model, always `error`.
fn gate_by<T>(
    model: Option<&OppoModel>,
    why: &ReadError,
    has: impl FnOnce(&OppoModel) -> bool,
) -> Reading<T> {
    match model {
        Some(m) => gated(has(m), m, why),
        None => error(why),
    }
}

fn stale<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = if end_writes { time_out(old) } else { old }.make_stale(since);
}

impl OppoReadings {
    /// Every reading for `why`, except those the model lacks or whose setting is not ported yet
    /// (rule A1); with no model, every reading is `why`.
    pub(crate) fn for_model(model: Option<&OppoModel>, why: &ReadError) -> Self {
        let switch =
            |f: Feature| not_ported_or(model, why, |m| m.switch_not_ported(f), |m| m.has(f));
        Self {
            noise_control: gate_by(model, why, |m| !m.noise.is_empty()),
            eq_preset: eq_gated(model, why),
            bass_level: not_ported_or(model, why, OppoModel::bass_level_not_ported, |m| {
                m.bass_level
            }),
            in_ear_detection: switch(Feature::InEarDetection),
            game_mode: switch(Feature::GameMode),
            dual_connection: switch(Feature::DualConnection),
            wind_noise: switch(Feature::WindNoise),
            vocal_enhancement: switch(Feature::VocalEnhancement),
            spatial_audio: switch(Feature::SpatialAudio),
            high_res: switch(Feature::HighRes),
            dynamic_bass: switch(Feature::DynamicBass),
            auto_answer: switch(Feature::AutoAnswer),
            product_id: model.map(|m| m.product_id),
        }
    }

    /// Every reading `Unsupported` for `reason`: the earbuds named a model that is not in the
    /// table, so nothing here can be read or written.
    pub(crate) fn unrecognised(reason: &str) -> Self {
        let no = || reason.to_owned();
        Self {
            noise_control: Reading::Unsupported { reason: no() },
            eq_preset: Reading::Unsupported { reason: no() },
            bass_level: Reading::Unsupported { reason: no() },
            in_ear_detection: Reading::Unsupported { reason: no() },
            game_mode: Reading::Unsupported { reason: no() },
            dual_connection: Reading::Unsupported { reason: no() },
            wind_noise: Reading::Unsupported { reason: no() },
            vocal_enhancement: Reading::Unsupported { reason: no() },
            spatial_audio: Reading::Unsupported { reason: no() },
            high_res: Reading::Unsupported { reason: no() },
            dynamic_bass: Reading::Unsupported { reason: no() },
            auto_answer: Reading::Unsupported { reason: no() },
            product_id: None,
        }
    }

    /// The reading of a feature switch.
    #[must_use]
    pub fn switch(&self, feature: Feature) -> &Reading<WriteState<bool>> {
        match feature {
            Feature::InEarDetection => &self.in_ear_detection,
            Feature::GameMode => &self.game_mode,
            Feature::DualConnection => &self.dual_connection,
            Feature::WindNoise => &self.wind_noise,
            Feature::VocalEnhancement => &self.vocal_enhancement,
            Feature::SpatialAudio => &self.spatial_audio,
            Feature::HighRes => &self.high_res,
            Feature::DynamicBass => &self.dynamic_bass,
            Feature::AutoAnswer => &self.auto_answer,
        }
    }

    /// The reading of a feature switch, mutably.
    pub(crate) fn switch_mut(&mut self, feature: Feature) -> &mut Reading<WriteState<bool>> {
        match feature {
            Feature::InEarDetection => &mut self.in_ear_detection,
            Feature::GameMode => &mut self.game_mode,
            Feature::DualConnection => &mut self.dual_connection,
            Feature::WindNoise => &mut self.wind_noise,
            Feature::VocalEnhancement => &mut self.vocal_enhancement,
            Feature::SpatialAudio => &mut self.spatial_audio,
            Feature::HighRes => &mut self.high_res,
            Feature::DynamicBass => &mut self.dynamic_bass,
            Feature::AutoAnswer => &mut self.auto_answer,
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` (the link dropped) a pending write
    /// is not confirmed first (rule A5); without it a pending write stays pending.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale(&mut self.noise_control, since, end_writes);
        stale(&mut self.eq_preset, since, end_writes);
        stale(&mut self.bass_level, since, end_writes);
        for feature in Feature::ALL {
            stale(self.switch_mut(feature), since, end_writes);
        }
    }
}

/// Fills the snapshot of an OPPO-family device that no session is reading: its parts and
/// battery, the firmware, the OPPO readings and the Sony fields. The model comes from the
/// snapshot itself (brand and model name); with none, nothing is known to be missing and every
/// reading carries `why`.
fn apply(s: &mut DeviceSnapshot, why: &ReadError) {
    let model = model_of(s);
    fill_sony_fields(s, model);
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: error(why),
        })
        .collect();
    s.firmware = error(why);
    s.oppo = Some(OppoReadings::for_model(model, why));
}

/// The Sony-only fields of an OPPO-family device: `Unsupported`, naming the model (or the family
/// while the model is not known).
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot, model: Option<&OppoModel>) {
    let name = model.map_or_else(|| FAMILY_LABEL.to_owned(), OppoModel::label);
    let not_available = || format!("not available on {name}");
    s.listening = Reading::Unsupported {
        reason: not_available(),
    };
    s.equalizer = Reading::Unsupported {
        reason: not_available(),
    };
    s.speak_to_chat = Reading::Unsupported {
        reason: not_available(),
    };
    s.speak_to_chat_config = Reading::Unsupported {
        reason: not_available(),
    };
    s.touch_functions = Reading::Unsupported {
        reason: not_available(),
    };
    s.nc_cycle = Reading::Unsupported {
        reason: not_available(),
    };
    s.dsee = Reading::Unsupported {
        reason: not_available(),
    };
    s.pause_when_taken_off = Reading::Unsupported {
        reason: not_available(),
    };
    s.auto_power_off = Reading::Unsupported {
        reason: not_available(),
    };
    s.voice_notifications = Reading::Unsupported {
        reason: not_available(),
    };
    s.paired_hosts = Reading::Unsupported {
        reason: not_available(),
    };
}

/// Every reading of an OPPO-family device becomes `why`, except those its model lacks. Used while
/// no session can run: the control channel is busy, the device went away, or nothing has
/// connected yet.
pub(crate) fn oppo_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    apply(s, why);
}

#[cfg(test)]
mod tests;

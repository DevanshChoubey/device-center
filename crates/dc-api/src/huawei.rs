//! The Huawei and Honor part of a device snapshot: the readings only these earbuds have, the
//! settings a front end can ask for, what each model takes, and how the snapshot is filled when no
//! session reads them.
//!
//! The batteries and the firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. This module is the only place a front end imports Huawei types from.

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::huawei::evidence::{AGREED, What, agreed};
use dc_protocol::huawei::models::{Maker, Second, model_by_name};
use dc_protocol::wire::Basis;

pub use dc_protocol::huawei::messages::{CancellingLevel, EqPreset, NoiseMode};
pub use dc_protocol::huawei::models::{Feature, HuaweiModel};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::{time_out, update};

/// The readings only Huawei and Honor earbuds have. What a model lacks is `Unsupported` with the
/// reason.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HuaweiReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The noise cancelling level; `Unsupported` while noise cancelling is not on.
    pub cancelling_level: Reading<WriteState<CancellingLevel>>,
    /// Whether each earbud is worn. The earbuds say so only when it changes; until then it is
    /// `NotReported`.
    pub in_ear: Vec<PartReading<bool>>,
    /// Wearing detection: the earbuds pause the music when one is taken out.
    pub wear_detection: Reading<WriteState<bool>>,
    /// Low latency.
    pub low_latency: Reading<WriteState<bool>>,
    /// The equalizer preset.
    pub eq_preset: Reading<WriteState<EqPreset>>,
    /// The numbers of the presets the earbuds say they offer; empty while they have not said.
    #[serde(default)]
    pub eq_offered: Vec<u8>,
}

/// A setting a front end can ask Huawei or Honor earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HuaweiSetting {
    /// Change the noise control mode.
    NoiseControl(NoiseMode),
    /// Change the noise cancelling level, while noise cancelling is on.
    CancellingLevel(CancellingLevel),
    /// Turn wearing detection on or off.
    WearDetection(bool),
    /// Turn low latency on or off.
    LowLatency(bool),
    /// Change the equalizer preset.
    Equalizer(EqPreset),
}

impl HuaweiSetting {
    /// The feature it changes.
    #[must_use]
    pub const fn feature(self) -> Feature {
        match self {
            Self::NoiseControl(_) => Feature::NoiseControl,
            Self::CancellingLevel(_) => Feature::CancellingLevel,
            Self::WearDetection(_) => Feature::WearDetection,
            Self::LowLatency(_) => Feature::LowLatency,
            Self::Equalizer(_) => Feature::Equalizer,
        }
    }
}

/// The parts that are worn.
const EARS: [Part; 2] = [Part::Left, Part::Right];

/// The Huawei or Honor model of this device, or `None` for a device of another family.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static HuaweiModel> {
    s.huawei.as_ref()?;
    model_by_name(s.model?)
}

/// Why the model never takes a change of `feature`, or `None` when it does. It is the reason the
/// session refuses the change for.
#[must_use]
pub fn refuses(model: &HuaweiModel, feature: Feature) -> Option<&'static str> {
    model
        .nothing_sent()
        .or_else(|| model.never_changes(feature))
}

/// Why a change is refused while the earbuds hold another value than this app can set.
const NO_WAY_BACK: &str =
    "the earbuds use a value device-center could not set again, so it does not replace it";

/// Why no preset can be chosen on earbuds that do not list theirs.
const NO_LIST: &str = "the earbuds did not say which equalizer presets they have";

/// The equalizer presets to offer: the model's, and of these only what the earbuds list themselves.
#[must_use]
pub fn presets(model: &HuaweiModel, readings: &HuaweiReadings) -> Vec<EqPreset> {
    let offered = &readings.eq_offered;
    model
        .presets
        .iter()
        .filter(|(_, number)| offered.is_empty() || offered.contains(number))
        .map(|(preset, _)| *preset)
        .collect()
}

/// That nobody has tried some changes on this model, and that they come from the maker's own app where
/// that is so; `None` where a project saw each of them work on a real pair.
#[must_use]
pub fn settings_not_tried(model: &HuaweiModel) -> Option<String> {
    let new: Vec<_> = AGREED
        .iter()
        .filter(|a| a.model == model.name && !a.tried)
        .filter_map(|a| match a.what {
            What::Has(feature) => Some((name(feature)?, a.basis)),
            What::Batteries => None,
        })
        .collect();
    if new.is_empty() {
        return None;
    }
    let names: Vec<&str> = new.iter().map(|(name, _)| *name).collect();
    let official = new
        .iter()
        .all(|(_, basis)| matches!(basis, Basis::Official { .. }));
    let from = if official {
        " They come from the maker's own app."
    } else {
        ""
    };
    Some(format!(
        "{NOT_TRIED_START} these changes on this model yet: {}.{from} A change counts only when the \
         earbuds confirm it.",
        names.join(", ")
    ))
}

/// A setting in the words of the page; which earbud is worn is none.
const fn name(feature: Feature) -> Option<&'static str> {
    match feature {
        Feature::NoiseControl => Some("noise control"),
        Feature::CancellingLevel => Some("noise cancelling level"),
        Feature::InEar => None,
        Feature::WearDetection => Some("wearing detection"),
        Feature::LowLatency => Some("low latency"),
        Feature::Equalizer => Some("equalizer"),
    }
}

/// Why `feature` cannot be changed while the device reports these readings, or `None`. A change
/// without frames recorded from the model is made only from a value this app can also put back, so not
/// from a curve of the user's own, and a preset only where the earbuds list theirs.
#[must_use]
pub fn no_way_back(
    model: &HuaweiModel,
    feature: Feature,
    readings: &HuaweiReadings,
) -> Option<&'static str> {
    agreed(model.name, What::Has(feature))?;
    let unlisted = feature == Feature::Equalizer
        && shown(&readings.eq_preset).is_some()
        && readings.eq_offered.is_empty();
    if unlisted {
        return Some(NO_LIST);
    }
    let stuck = match feature {
        Feature::Equalizer => {
            shown(&readings.eq_preset).is_some_and(|p| model.preset_number(*p).is_none())
        }
        Feature::CancellingLevel => {
            shown(&readings.cancelling_level).is_some_and(|level| !model.levels.contains(level))
        }
        // Every mode and both positions of a switch are there.
        Feature::NoiseControl | Feature::InEar | Feature::WearDetection | Feature::LowLatency => {
            false
        }
    };
    stuck.then_some(NO_WAY_BACK)
}

fn shown<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    reading.value().map(WriteState::shown)
}

/// The noise control modes the model takes, in the order to show them.
#[must_use]
pub fn settable_modes(model: &HuaweiModel) -> &'static [NoiseMode] {
    match model.noise.map(|noise| noise.awareness) {
        Some(Some(_)) => &[
            NoiseMode::NoiseCancelling,
            NoiseMode::Off,
            NoiseMode::Awareness,
        ],
        Some(None) => &[NoiseMode::NoiseCancelling, NoiseMode::Off],
        None => &[],
    }
}

/// Whether a change of the mode repeats the level last reported in any mode, as Honor's app does.
pub(crate) fn repeats_level(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| noise.cancelling == Second::Reported)
}

/// What the app can do with a model once it is listed.
pub(crate) fn support(model: &HuaweiModel) -> crate::Support {
    if model.has_settings() {
        crate::Support::CliOnly
    } else {
        crate::Support::NotPorted
    }
}

/// The brand of a model.
pub(crate) const fn brand(model: &HuaweiModel) -> Brand {
    match model.maker {
        Maker::Huawei => Brand::Huawei,
        Maker::Honor => Brand::Honor,
    }
}

/// The class of a model.
pub(crate) const fn class(model: &HuaweiModel) -> DeviceClass {
    model.class
}

/// The battery parts of a model.
pub(crate) const fn parts(model: &HuaweiModel) -> &'static [Part] {
    if model.one_battery {
        &[Part::Single]
    } else {
        &[Part::Left, Part::Right, Part::Case]
    }
}

impl HuaweiReadings {
    /// The readings when each the model has is `why`.
    pub(crate) fn unread(model: &HuaweiModel, why: &ReadError) -> Self {
        fn of<T>(model: &HuaweiModel, feature: Feature, why: &ReadError) -> Reading<T> {
            match model.nothing_sent().or_else(|| model.lacks(feature)) {
                Some(reason) => Reading::Unsupported {
                    reason: reason.to_owned(),
                },
                None => Reading::Error(why.clone()),
            }
        }
        Self {
            noise_control: of(model, Feature::NoiseControl, why),
            cancelling_level: of(model, Feature::CancellingLevel, why),
            in_ear: EARS
                .map(|part| PartReading {
                    part,
                    reading: of(model, Feature::InEar, why),
                })
                .to_vec(),
            wear_detection: of(model, Feature::WearDetection, why),
            low_latency: of(model, Feature::LowLatency, why),
            eq_preset: of(model, Feature::Equalizer, why),
            eq_offered: Vec::new(),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn stale<T>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
            update(r, |old| {
                if end_writes { time_out(old) } else { old }.make_stale(since)
            });
        }
        let Self {
            noise_control,
            cancelling_level,
            in_ear,
            wear_detection,
            low_latency,
            eq_preset,
            eq_offered: _,
        } = self;
        stale(noise_control, since, end_writes);
        stale(cancelling_level, since, end_writes);
        for ear in in_ear {
            update(&mut ear.reading, |old| old.make_stale(since));
        }
        stale(wear_detection, since, end_writes);
        stale(low_latency, since, end_writes);
        stale(eq_preset, since, end_writes);
    }
}

/// Fills the snapshot of a device that no session is reading: what the model has is `why`.
pub(crate) fn huawei_unreadable(s: &mut DeviceSnapshot, model: &HuaweiModel, why: &ReadError) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Huawei and Honor earbuds".to_owned(),
        }
    }
    s.listening = no();
    s.equalizer = no();
    s.speak_to_chat = no();
    s.speak_to_chat_config = no();
    s.touch_functions = no();
    s.nc_cycle = no();
    s.dsee = no();
    s.pause_when_taken_off = no();
    s.auto_power_off = no();
    s.voice_notifications = no();
    s.paired_hosts = no();
    s.parts = parts(model);
    s.battery = parts(model)
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: unread(model, why),
        })
        .collect();
    s.firmware = unread(model, why);
    s.huawei = Some(HuaweiReadings::unread(model, why));
}

/// A reading every model has, unless nothing is sent to it.
fn unread<T>(model: &HuaweiModel, why: &ReadError) -> Reading<T> {
    match model.nothing_sent() {
        Some(reason) => Reading::Unsupported {
            reason: reason.to_owned(),
        },
        None => Reading::Error(why.clone()),
    }
}

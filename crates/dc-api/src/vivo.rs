//! The vivo and iQOO part of a device snapshot: the readings only these earbuds have, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! Battery, parts and firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. A model no public project tried on real earbuds is named, and nothing is sent to
//! it. This module is the only place a front end imports vivo types from.

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::vivo::messages::{
    EqPreset, NoiseLevel, NoiseMode, Place, Places, TransparencyKind,
};
pub use dc_protocol::vivo::models::{
    Body, Generation, Maker, Profile, VIVO_MODELS, VivoModel, model_by_name,
};

use dc_protocol::vivo::guard::writes;

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
use crate::scan::Support;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The model name of a device that has the control service and no name of the table.
pub const FAMILY_LABEL: &str = "vivo or iQOO earbuds";

/// The readings only vivo and iQOO earbuds have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VivoReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The noise cancelling level.
    pub noise_level: Reading<WriteState<NoiseLevel>>,
    /// What transparency lets through.
    pub transparency: Reading<WriteState<TransparencyKind>>,
    /// The equalizer preset.
    pub equalizer: Reading<WriteState<EqPreset>>,
    /// Whether game mode (low latency) is on.
    pub game_mode: Reading<WriteState<bool>>,
    /// Whether wear detection is on.
    pub wear_detection: Reading<WriteState<bool>>,
    /// Where the earbuds are.
    pub places: Reading<Places>,
}

/// A setting a front end can ask vivo earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VivoSetting {
    /// Choose the noise control mode. The level and the kind of transparency stay as they are.
    NoiseControl(NoiseMode),
    /// Choose the noise cancelling level; only while noise cancelling is on.
    NoiseLevel(NoiseLevel),
    /// Choose what transparency lets through; only while transparency is on.
    Transparency(TransparencyKind),
    /// Choose an equalizer preset.
    Equalizer(EqPreset),
    /// Turn game mode on or off.
    GameMode(bool),
    /// Turn wear detection on or off.
    WearDetection(bool),
}

/// The noise cancelling levels to offer, on every model that has the reading.
pub const NOISE_LEVELS: [NoiseLevel; 7] = [
    NoiseLevel::Adaptive,
    NoiseLevel::Mild,
    NoiseLevel::Standard,
    NoiseLevel::Deep,
    NoiseLevel::Plane,
    NoiseLevel::Metro,
    NoiseLevel::Bus,
];

/// The kinds of transparency to offer, on every model that has the reading.
pub const TRANSPARENCY_KINDS: [TransparencyKind; 2] =
    [TransparencyKind::Standard, TransparencyKind::Voice];

/// The equalizer presets `model` takes.
#[must_use]
pub fn presets(model: &VivoModel) -> &'static [EqPreset] {
    model.profile.presets
}

/// That nobody has tried some changes on this model, and where they come from; `None` where a project
/// ran each of them on a real pair.
#[must_use]
pub fn settings_not_tried(model: &VivoModel) -> Option<String> {
    let names: Vec<&str> = writes()
        .filter(|w| w.model == model.name)
        .filter_map(|w| w.untried)
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{NOT_TRIED_START} these changes on this model yet: {}. They come from the maker's own app. \
             A change counts only when the earbuds confirm it.",
            names.join(", ")
        )
    })
}

/// Why the equalizer preset cannot be changed while the earbuds report `current`, or `None`: on a model
/// nobody tried it on, a preset this app could not choose again is not replaced.
#[must_use]
pub fn equalizer_refused(model: &VivoModel, current: EqPreset) -> Option<&'static str> {
    let untried =
        writes().any(|w| w.model == model.name && w.command == 0x0118 && w.untried.is_some());
    (untried && !presets(model).contains(&current)).then_some(
        "the earbuds use a value device-center could not set again, so it does not replace it",
    )
}

/// Why the noise control mode cannot be changed while the earbuds report these, or `None`. A change
/// of the mode carries both back, and one this app does not know is never sent.
#[must_use]
pub const fn noise_control_refused(
    level: NoiseLevel,
    transparency: TransparencyKind,
) -> Option<&'static str> {
    if matches!(level, NoiseLevel::Unknown(_))
        || matches!(transparency, TransparencyKind::Unknown(_))
    {
        return Some(
            "the earbuds report a noise control level device-center does not know, and a change \
             would have to send it back",
        );
    }
    None
}

/// Why the noise cancelling level cannot be changed in `mode`, or `None`.
#[must_use]
pub const fn noise_level_refused(mode: NoiseMode) -> Option<&'static str> {
    match mode {
        NoiseMode::NoiseCancelling => None,
        NoiseMode::Off | NoiseMode::Transparency => {
            Some("the level can be changed only while noise cancelling is on")
        }
    }
}

/// Why the kind of transparency cannot be changed in `mode`, or `None`.
#[must_use]
pub const fn transparency_refused(mode: NoiseMode) -> Option<&'static str> {
    match mode {
        NoiseMode::Transparency => None,
        NoiseMode::Off | NoiseMode::NoiseCancelling => {
            Some("the kind of transparency can be changed only while transparency is on")
        }
    }
}

const EARBUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const HEADBAND: [Part; 1] = [Part::Single];

/// Why a feature of a tried model is not read: no public project has tried it on this model
/// (`docs/vivo-id-audit.md`).
const NOT_TRIED: &str = "not confirmed on this model yet, so Device Center does not show it";

/// Why a model of the maker's list has no such reading.
const NOT_LISTED: &str = "the maker's list does not give this model this feature";

/// Why headphones show no battery.
const HEADBAND_BATTERY: &str = "which of the battery values these headphones send is their own is not known, \
     so Device Center does not show one";

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static VivoModel> {
    let name = s.model?;
    VIVO_MODELS.iter().find(|m| m.name == name)
}

/// Why nothing is sent to a device: `model` is the one its name says, if any. A model of the table gets
/// here only without its control service.
pub(crate) fn nothing_sent(model: Option<&VivoModel>) -> &'static str {
    match model {
        None => "device-center does not know this vivo or iQOO model, so it sends nothing to it",
        Some(_) => {
            "the system does not list the control service of these earbuds, so device-center cannot \
             talk to them"
        }
    }
}

const fn brand(model: &VivoModel) -> Brand {
    match model.maker {
        Maker::Vivo => Brand::Vivo,
        Maker::Iqoo => Brand::Iqoo,
    }
}

/// The brand of a model; vivo, whose service it is, while the model is not known.
pub(crate) const fn brand_of(model: Option<&VivoModel>) -> Brand {
    match model {
        Some(model) => brand(model),
        None => Brand::Vivo,
    }
}

/// What the pairing flow says the app does with a model.
pub(crate) const fn support(_model: &VivoModel) -> Support {
    Support::CliOnly
}

/// The class of a model.
pub(crate) fn class(model: Option<&VivoModel>) -> Option<DeviceClass> {
    model.map(|m| match m.body {
        Body::Earbuds => DeviceClass::Earbuds,
        Body::Headband => DeviceClass::Headphones,
    })
}

fn parts(model: Option<&VivoModel>) -> &'static [Part] {
    match model.map(|m| m.body) {
        Some(Body::Headband) => &HEADBAND,
        Some(Body::Earbuds) | None => &EARBUDS,
    }
}

fn no<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

impl VivoReadings {
    /// The readings of a tried model when each is `why`; what the model was not tried with is
    /// `Unsupported`.
    pub(crate) fn for_model(model: &VivoModel, why: &ReadError) -> Self {
        fn read<T>(has: bool, why: &ReadError, reason: &str) -> Reading<T> {
            if has {
                Reading::Error(why.clone())
            } else {
                no(reason)
            }
        }
        let p = model.profile;
        // The Air3 Pro and the 3e send fixed bytes in the place of the levels.
        let levels = if p.generation.fixed_noise_tail().is_some() {
            "this model does not report it"
        } else {
            NOT_TRIED
        };
        let absent = if p.generation.control_version().is_some() {
            NOT_TRIED
        } else {
            NOT_LISTED
        };
        let places = p.wear && model.body == Body::Earbuds;
        Self {
            noise_control: read(p.noise, why, absent),
            noise_level: read(p.levels, why, levels),
            transparency: read(p.levels, why, levels),
            equalizer: read(!p.presets.is_empty(), why, absent),
            game_mode: read(p.game_mode, why, absent),
            wear_detection: read(p.wear, why, absent),
            places: read(places, why, absent),
        }
    }

    /// Every reading is `Unsupported` for `reason`.
    pub(crate) fn unsupported(reason: &str) -> Self {
        Self {
            noise_control: no(reason),
            noise_level: no(reason),
            transparency: no(reason),
            equalizer: no(reason),
            game_mode: no(reason),
            wear_detection: no(reason),
            places: no(reason),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_control, since, end_writes);
        stale_write(&mut self.noise_level, since, end_writes);
        stale_write(&mut self.transparency, since, end_writes);
        stale_write(&mut self.equalizer, since, end_writes);
        stale_write(&mut self.game_mode, since, end_writes);
        stale_write(&mut self.wear_detection, since, end_writes);
        update(&mut self.places, |old| old.make_stale(since));
    }
}

fn stale_write<T>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    update(r, |old| {
        if end_writes { time_out(old) } else { old }.make_stale(since)
    });
}

/// Every battery of `s` is `reading`.
fn batteries(s: &mut DeviceSnapshot, reading: &Reading<dc_core::Battery>) {
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: reading.clone(),
        })
        .collect();
}

/// Fills the snapshot of a model that no session is reading: what it reports is `why`.
pub(crate) fn vivo_unreadable(s: &mut DeviceSnapshot, model: &VivoModel, why: &ReadError) {
    fill_sony_fields(s);
    s.settings = SettingsSupport::CliOnly;
    s.parts = parts(Some(model));
    match model.body {
        Body::Earbuds => batteries(s, &Reading::Error(why.clone())),
        Body::Headband => batteries(s, &no(HEADBAND_BATTERY)),
    }
    s.firmware = Reading::Error(why.clone());
    s.vivo = Some(VivoReadings::for_model(model, why));
}

/// Fills the snapshot of a device that is sent nothing (any more): every reading is `Unsupported`
/// for `reason`.
pub(crate) fn vivo_unsupported(s: &mut DeviceSnapshot, model: Option<&VivoModel>, reason: &str) {
    fill_sony_fields(s);
    s.settings = SettingsSupport::NotSupported;
    s.parts = parts(model);
    batteries(s, &no(reason));
    s.firmware = no(reason);
    s.vivo = Some(VivoReadings::unsupported(reason));
}

/// Every Sony-only field is `Unsupported`.
fn fill_sony_fields(s: &mut DeviceSnapshot) {
    const REASON: &str = "not available on vivo and iQOO earbuds";
    s.listening = no(REASON);
    s.equalizer = no(REASON);
    s.speak_to_chat = no(REASON);
    s.speak_to_chat_config = no(REASON);
    s.touch_functions = no(REASON);
    s.nc_cycle = no(REASON);
    s.dsee = no(REASON);
    s.pause_when_taken_off = no(REASON);
    s.auto_power_off = no(REASON);
    s.voice_notifications = no(REASON);
    s.paired_hosts = no(REASON);
}

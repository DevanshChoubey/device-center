//! An OPPO-family device's settings on its device page (`OnePlus` and Realme earbuds, gap G105):
//! noise control, EQ preset and the feature switches, as pure functions of a [`DeviceSnapshot`],
//! the app's [`Writes`] and the clock. No egui.
//!
//! Every text is the approved mock's (`design/mock/index.html` `pageOppo`, `opNoise`, `opTog`,
//! `opRO`, `OP_NC`, `ST_LINE`; approved by the owner on 2026-12-16 as drawn in a8fd67f, "Approved
//! as drawn"), and the rows drawn for the other models at the owner's request on 2026-12-16 (an
//! Adaptive segment, noise cancelling without levels, the Realme presets, the bass level, game
//! mode, wind noise reduction, vocal enhancement, auto answer, high-res audio, and a page of
//! values only for a model this app only reads). Every model of the table has the page
//! ([`has_page`]). The rows the other confirmed models add (a preset known only by its number, a
//! setting shown with the reason it is only read, a page without noise control or an equalizer) are
//! the mock's `oppo-nord3pro` to `oppo-battery`, approved 2026-12-21 by the coordinator, under the
//! owner's delegation. What a model has, what is changed and why not come from dc-api.
//!
//! The settings that page left out are beside it, in files of their own (gap G142): [`extras`]
//! (the hearing profile, the custom equalizer list and the devices of dual connection), [`touch`]
//! (each earbud's gestures, a sub page) and [`find`] (find my earbuds). [`sections`] places all rows
//! under noise control in their groups.
//!
//! A control is on only when the earbuds confirmed that value, and a write is applied only when
//! they confirm it (rule A5). One write at a time: while one waits, every other control is off.

use dc_api::oppo::{
    AncLevel, Feature, NoiseMode, OppoEqPreset, OppoModel, OppoReadings, OppoSetting, bass_locked,
};
use dc_api::{ApiError, DeviceSnapshot, ListeningMode, Setting};
use dc_core::{Freshness, ReadError, Reading, WriteState};

use super::device::{brand_label, can_write, display_name, link_is_connected};
use super::galaxy::WriteLine;
use super::kit::sentence;
use super::labels::{Face, ModeBlock, ModeButton, ModeStatus};
use super::skeleton::reading_in_flight;
use super::sony_touch::{BUSY, Chip, HELD, NOT_CONNECTED, OFF_NOTE};
use super::time::Now;
use crate::writes::Writes;

/// The noise control group's title and its row's.
pub const NOISE_GROUP: &str = "Noise control";
/// The group of the EQ preset, the custom presets, the bass level, the sound switches and the hearing
/// profile.
pub const SOUND_GROUP: &str = "Sound";
/// The group of in-ear detection and dual connection.
pub const CONTROLS_GROUP: &str = "Controls";
/// The one group of a page without values (`!live`, `ST_LINE`).
pub const SETTINGS_GROUP: &str = "Settings";
/// The row over the noise cancelling level chips.
pub const LEVEL_ROW: &str = "Noise cancelling level";
/// The EQ preset row.
pub const EQ_ROW: &str = "EQ preset";
/// The bass level row.
pub const BASS_ROW: &str = "Bass level";
/// The game mode row.
pub const GAME_ROW: &str = "Game mode";
/// The bass level's lowest and highest values (dc-api refuses any other).
pub const BASS_RANGE: (i8, i8) = (-5, 5);
/// The line under the bass level while dynamic bass is not confirmed on: dc-api refuses a level
/// then (`BASS_NEEDS_DYNAMIC`).
pub const BASS_NEEDS_DYNAMIC: &str = "Turn on Dynamic bass to change the level.";
/// The line under the level row while the earbuds report noise cancelling and not its level
/// (`oppo-nord3pro-level`): no chip is on.
pub const LEVEL_NOT_SAID: &str = "The earbuds have not said which level is on, so none is marked.";
/// The labels of the presets no source names, by id. An id past the end has no chip; the ids this
/// app sends end at 5 (dc-api's guard).
const PRESET_NUMBERS: [&str; 6] = [
    "Preset 0", "Preset 1", "Preset 2", "Preset 3", "Preset 4", "Preset 5",
];
/// The footnote of a page whose values are current.
pub const CONFIRMED_NOTE: &str = "Every setting shows what the earbuds last confirmed.";
/// The footnote while the values are from an earlier link (`oppo-earlier`).
pub const EARLIER_NOTE: &str = "Changes are off until the earbuds send current values.";
/// The footnote while the first read is in flight (`oppo-reading`).
pub const READING_NOTE: &str = "Changes are off until the earbuds answer.";
/// The footnote of a model with no setting this app reads or changes (`oppo-battery`).
pub const BATTERY_ONLY_NOTE: &str =
    "Device Center reads only the battery and the firmware version of these earbuds.";
/// The banner under the hero of earbuds that have not said which model they are and are recognised by
/// their name, on a model whose settings can be changed then (`oppo-byname`, gap G156;
/// [`by_name_banner`]).
pub const BY_NAME_NOTE: &str =
    "These earbuds are recognised by their name. Only settings they have reported can be changed.";
/// The same on every other model (`oppo-byname-ro`), and the footnote of its Touch Controls.
pub const BY_NAME_READ_ONLY: &str = "These earbuds are recognised by their name, so changes are off until they say which model they are.";
/// The width of a switch row's value skeleton (`skValueRow(.., 40)`).
pub const SWITCH_SKELETON: f32 = 40.0;
/// The width of the EQ preset row's value skeleton (`skValueRow("EQ preset", 120)`).
pub const EQ_SKELETON: f32 = 120.0;

/// The switch rows of the "Settings" group after noise control and the EQ preset, in the mock's
/// order (`pageOppo` `rows`).
const LINES_ORDER: [Feature; 9] = [
    Feature::SpatialAudio,
    Feature::InEarDetection,
    Feature::DualConnection,
    Feature::DynamicBass,
    Feature::HighRes,
    Feature::VocalEnhancement,
    Feature::GameMode,
    Feature::WindNoise,
    Feature::AutoAnswer,
];

/// The strip's families, in the mock's order; a model draws those it has.
const FAMILIES: [Family; 4] = [
    Family::Off,
    Family::Transparency,
    Family::Nc,
    Family::Adaptive,
];

/// Under dual connection while it is on: what turning it off does.
const DUAL_ON: &str = "Turning it off disconnects the other device.";
/// Under dual connection while it is off.
const DUAL_OFF: &str = "The earbuds keep one connection at a time.";

/// The switches the page draws, with their group, title and line under the title; in the mock's
/// order (Sound: spatial audio, dynamic bass; Controls: in-ear detection, dual connection), with
/// the other models' switches after each group's own.
const SWITCHES: [(Feature, Group, &str, Option<&str>); 9] = [
    (Feature::SpatialAudio, Group::Sound, "Spatial audio", None),
    (Feature::DynamicBass, Group::Sound, "Dynamic bass", None),
    (Feature::HighRes, Group::Sound, "High-res audio", None),
    (
        Feature::VocalEnhancement,
        Group::Sound,
        "Vocal enhancement",
        None,
    ),
    (
        Feature::InEarDetection,
        Group::Controls,
        "In-ear detection",
        Some("The earbuds pause music when one comes out"),
    ),
    (
        Feature::GameMode,
        Group::Controls,
        GAME_ROW,
        Some("Less audio delay, for games"),
    ),
    (
        Feature::WindNoise,
        Group::Controls,
        "Wind noise reduction",
        None,
    ),
    // What a call answered by accident does is said before it is turned on.
    (
        Feature::AutoAnswer,
        Group::Controls,
        "Auto answer",
        Some("The earbuds answer calls without a press. The caller can hear you at once."),
    ),
    (
        Feature::DualConnection,
        Group::Controls,
        "Dual connection",
        None,
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Sound,
    Controls,
}

/// A noise mode's family: one segment of the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Off,
    Transparency,
    Nc,
    Adaptive,
}

fn family(mode: NoiseMode) -> Family {
    match mode {
        NoiseMode::Off => Family::Off,
        NoiseMode::Transparency => Family::Transparency,
        NoiseMode::NoiseCancelling { .. } => Family::Nc,
        NoiseMode::Adaptive => Family::Adaptive,
    }
}

/// The segment a family is drawn as: the strip widget's mode (its icon, and the click's name),
/// the mock's label, and its face. Adaptive is none of the listening modes: Wind only names its
/// segment for the click, and the Adaptive face draws its own icon.
fn segment(f: Family) -> (ListeningMode, &'static str, Face) {
    match f {
        Family::Off => (ListeningMode::Off, "Off", Face::Kept),
        Family::Transparency => (ListeningMode::Ambient, "Transparency", Face::Kept),
        Family::Nc => (
            ListeningMode::NoiseCancelling,
            "Noise Cancelling",
            Face::Kept,
        ),
        Family::Adaptive => (ListeningMode::Wind, "Adaptive", Face::Adaptive),
    }
}

/// A noise mode's words in the status line (`OP_NC`). `None` for a mode the page has no words for.
pub fn noise_label(mode: NoiseMode) -> Option<&'static str> {
    match mode {
        NoiseMode::Off => Some("Off"),
        NoiseMode::Transparency => Some("Transparency"),
        NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Auto),
        } => Some("Noise cancelling, auto"),
        NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Low),
        } => Some("Noise cancelling, low"),
        NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Mid),
        } => Some("Noise cancelling, mid"),
        NoiseMode::NoiseCancelling {
            level: Some(AncLevel::High),
        } => Some("Noise cancelling, high"),
        NoiseMode::NoiseCancelling { level: None } => Some("Noise cancelling"),
        NoiseMode::Adaptive => Some("Adaptive"),
    }
}

/// A level chip's label (`OP_LEVELS`).
pub fn level_label(level: AncLevel) -> &'static str {
    match level {
        AncLevel::Auto => "Auto",
        AncLevel::Low => "Low",
        AncLevel::Mid => "Mid",
        AncLevel::High => "High",
    }
}

/// An EQ preset chip's label (`OP_EQ`). `None` for a preset the page has no chip for.
pub fn eq_label(preset: OppoEqPreset) -> Option<&'static str> {
    match preset {
        OppoEqPreset::Balanced => Some("Balanced"),
        OppoEqPreset::Vocal => Some("Vocal"),
        OppoEqPreset::Bass => Some("Bass"),
        OppoEqPreset::DeepBass => Some("Deep bass"),
        OppoEqPreset::ClearBass => Some("Clear bass"),
        OppoEqPreset::Bold => Some("Bold"),
        OppoEqPreset::UltimateSound => Some("Ultimate sound"),
        OppoEqPreset::HdClarity => Some("HD clarity"),
        OppoEqPreset::ThunderingBass => Some("Thundering bass"),
        OppoEqPreset::Dynaudio => Some("Dynaudio featured"),
        OppoEqPreset::BassBoost => Some("Bass boost"),
        OppoEqPreset::NaturalInspiration => Some("Natural Inspiration"),
        OppoEqPreset::Classic => Some("Classic"),
        OppoEqPreset::DynamicBass => Some("Dynamic bass"),
        OppoEqPreset::Clear => Some("Clear"),
        OppoEqPreset::Vibrant => Some("Vibrant"),
        OppoEqPreset::CrispHighs => Some("Crisp highs"),
        OppoEqPreset::DynaudioOriginal => Some("Dynaudio original sound"),
        OppoEqPreset::DynaudioHighRes => Some("Dynaudio high-resolution"),
        OppoEqPreset::Default => Some("Default"),
        OppoEqPreset::DynaudioSimpleClear => Some("Dynaudio Simple & Clear"),
        OppoEqPreset::DynaudioWarmSoft => Some("Dynaudio Warm & Soft"),
        OppoEqPreset::Gentle => Some("Gentle"),
        OppoEqPreset::RenoDawn => Some("Reno Featured (Dawn)"),
        OppoEqPreset::RenoSunriseGlow => Some("Reno Featured (Sunrise Glow)"),
        OppoEqPreset::RenoPurpleGalaxy => Some("Reno Featured (Purple Galaxy)"),
        OppoEqPreset::GalacticMonologue => Some("Galactic Monologue"),
        OppoEqPreset::Unknown(_) => None,
    }
}

/// The line under a read-only switch's title (`opRO`), by switch: only those the mock words.
fn read_only_line(feature: Feature, brand: &str) -> Option<String> {
    match feature {
        // The hearing profile: mock `oxHear`, scene `oppo-extra-readonly` (G142).
        Feature::DynamicBass | Feature::HearingProfile => Some(format!(
            "Not confirmed on this model yet, so Device Center only shows it. Change it in the {brand} app."
        )),
        Feature::HighRes => Some(format!(
            "Read only: changing it drops the connection or is refused by the earbuds. Change it in the {brand} app."
        )),
        Feature::InEarDetection
        | Feature::GameMode
        | Feature::DualConnection
        | Feature::WindNoise
        | Feature::VocalEnhancement
        | Feature::SpatialAudio
        | Feature::AutoAnswer => None,
    }
}

/// A preset's chip label: its name, or its number where the model lists it without one
/// (`oppo-nord3pro`).
fn preset_label(preset: OppoEqPreset) -> Option<&'static str> {
    match preset {
        OppoEqPreset::Unknown(id) => PRESET_NUMBERS.get(usize::from(id)).copied(),
        OppoEqPreset::Balanced
        | OppoEqPreset::Vocal
        | OppoEqPreset::Bass
        | OppoEqPreset::DeepBass
        | OppoEqPreset::ClearBass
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
        | OppoEqPreset::GalacticMonologue => eq_label(preset),
    }
}

/// The line of a setting this app only reads, where the mock has no words of its own for it: dc-api's
/// reason, and where to change it.
fn refused_line(model: &OppoModel, setting: OppoSetting, brand: &str) -> String {
    let reason = dc_api::oppo::change_refusal(model, setting)
        .unwrap_or("not confirmed on this model yet, so Device Center only shows it");
    reason_line(reason, brand)
}

/// A reason of dc-api as a line, and where to change the setting.
fn reason_line(reason: &str, brand: &str) -> String {
    let mut letters = reason.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    format!(
        "{}{}. You can change it in the {brand} app.",
        first.map_or_else(String::new, String::from),
        letters.as_str()
    )
}

/// The EQ preset of `model` this app only reads, if it reads one and changes none.
fn read_only_preset(model: &OppoModel) -> Option<OppoSetting> {
    let first = OppoSetting::EqPreset(model.eq_presets.first()?.0);
    let changed = model
        .eq_presets
        .iter()
        .any(|(p, _)| dc_api::oppo::changes(model, OppoSetting::EqPreset(*p)));
    (!changed).then_some(first)
}

/// The noise mode of `model` this app only reads, if it reads one and changes none.
fn read_only_noise(model: &OppoModel) -> Option<OppoSetting> {
    let first = OppoSetting::NoiseControl(model.noise.first()?.mode);
    let changed = model
        .noise
        .iter()
        .any(|n| dc_api::oppo::changes(model, OppoSetting::NoiseControl(n.mode)));
    (!changed).then_some(first)
}

/// The model of a device whose page has the OPPO settings, with its brand's name: the one the
/// earbuds said they are, or the one of their name ([`by_name`]). `None` for every other device, and
/// before either is known.
fn drawn_model(s: &DeviceSnapshot) -> Option<(&'static OppoModel, &'static str)> {
    let model = dc_api::oppo::model(s).or_else(|| dc_api::oppo::recognised_by_name(s))?;
    Some((model, brand_label(model.brand)))
}

/// Whether only their name says which model the earbuds are.
fn by_name(s: &DeviceSnapshot) -> bool {
    dc_api::oppo::recognised_by_name(s).is_some()
}

/// Whether nothing is changed for that ([`by_name`]).
fn read_only_by_name(s: &DeviceSnapshot) -> bool {
    by_name(s) && dc_api::oppo::changed_by_name(s).is_none()
}

/// Whether the device's page draws the OPPO settings in place of the notice that they are in
/// `dcx`.
pub fn has_page(s: &DeviceSnapshot) -> bool {
    drawn_model(s).is_some()
}

/// The banner under the hero while only their name says which model connected earbuds are, once their
/// first read is over: what can be changed. `None` for every other page.
pub fn by_name_banner(s: &DeviceSnapshot, page: &OppoPage) -> Option<&'static str> {
    let read = match page {
        OppoPage::Groups(_) | OppoPage::Lines { .. } => true,
        OppoPage::Reading(_) => false,
    };
    let text = if read_only_by_name(s) {
        BY_NAME_READ_ONLY
    } else {
        BY_NAME_NOTE
    };
    (read && link_is_connected(s) && by_name(s)).then_some(text)
}

/// The page under the hero and the banners.
#[derive(Debug, Clone, PartialEq)]
pub enum OppoPage {
    /// The first read is in flight (`oppo-reading`): a skeleton per control.
    Reading(Skeleton),
    /// Nothing can be read: one "Settings" group whose rows each have a line and a dash
    /// (`!live` and `ST_LINE`), and the footnote, if any.
    Lines {
        /// Each row's title and line.
        rows: Vec<(&'static str, String)>,
        /// The footnote.
        note: Option<&'static str>,
    },
    /// The groups.
    Groups(Groups),
}

/// The rows of the reading page, by group.
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    /// The strip has this many segments; none when the page has no noise control.
    pub segments: usize,
    /// "Sound": each row's title and its value's width.
    pub sound: Vec<(&'static str, f32)>,
    /// "Controls": the same.
    pub controls: Vec<(&'static str, f32)>,
}

/// The page with values.
#[derive(Debug, Clone, PartialEq)]
pub struct Groups {
    /// "Noise control"; `None` on a model without it, and on one no owner has confirmed whose noise
    /// control is not read.
    pub noise: Option<Noise>,
    /// "Sound": the EQ preset and its switches.
    pub sound: Vec<Control>,
    /// "Controls".
    pub controls: Vec<Control>,
    /// The footnote under the last group; empty where the page's banner says it.
    pub note: String,
}

/// The "Noise control" group.
#[derive(Debug, Clone, PartialEq)]
pub enum Noise {
    /// The strip, its status line, and the level chips while noise cancelling is on or asked for.
    Strip(NoiseStrip),
    /// The row with its line and a dash.
    Dash(String),
    /// The row with the value the earbuds reported, on a model this app only reads.
    Value(String),
    /// The row with the value the earbuds reported, where only noise control is not changed.
    ReadOnly {
        /// The mode.
        value: String,
        /// Why it is read only.
        line: String,
    },
}

/// The strip.
#[derive(Debug, Clone, PartialEq)]
pub struct NoiseStrip {
    /// What the strip widget draws.
    pub block: ModeBlock,
    /// The level chips, when they are shown.
    pub levels: Option<Levels>,
    /// What "Try again" sends.
    pub retry: Option<Setting>,
    /// What each segment sets.
    targets: Vec<(ListeningMode, NoiseMode)>,
}

impl NoiseStrip {
    /// The write a click on the segment `mode` makes. `None` for a segment that is on or off.
    pub fn write(&self, mode: ListeningMode) -> Option<Setting> {
        let button = self.block.buttons.iter().find(|b| b.mode == mode)?;
        if !button.enabled || button.on {
            return None;
        }
        let (_, target) = self.targets.iter().find(|(m, _)| *m == mode)?;
        Some(Setting::Oppo(OppoSetting::NoiseControl(*target)))
    }
}

/// The noise cancelling level chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Levels {
    /// The model's levels, in its order.
    pub chips: Vec<Chip<AncLevel>>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// Why no chip is on: the earbuds reported noise cancelling without its level.
    pub note: Option<&'static str>,
}

impl Levels {
    /// The write a click on chip `index` makes. `None` for a chip that cannot be used or is on.
    pub fn write(&self, index: usize) -> Option<Setting> {
        if !self.enabled {
            return None;
        }
        let level = self.chips.get(index).filter(|c| !c.on)?.value;
        Some(Setting::Oppo(OppoSetting::NoiseControl(
            NoiseMode::NoiseCancelling { level: Some(level) },
        )))
    }
}

/// One control of "Sound" or "Controls".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// The EQ preset chips.
    Eq(EqChips),
    /// The bass level slider.
    Bass(BassRow),
    /// A switch.
    Switch(SwitchRow),
    /// A setting this app only reads: its value and why (`opRO`). No line on a model this app
    /// only reads, whose footnote says why for all of them.
    ReadOnly {
        /// The row's title.
        title: &'static str,
        /// Why it is read only.
        line: Option<String>,
        /// The value: "On" or "Off", a preset, a level.
        value: String,
    },
    /// A row without a value: its line and a dash.
    Dash {
        /// The row's title.
        title: &'static str,
        /// Why it has no value.
        line: String,
    },
}

impl Control {
    /// The row's title.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Eq(_) => EQ_ROW,
            Self::Bass(_) => BASS_ROW,
            Self::Switch(s) => s.title,
            Self::ReadOnly { title, .. } | Self::Dash { title, .. } => title,
        }
    }
}

/// The EQ preset row and its chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EqChips {
    /// The model's presets, in its order.
    pub chips: Vec<Chip<OppoEqPreset>>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The earbuds use a preset the model's list does not have (`oppo-eq-unknown`).
    pub unknown: Option<String>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl EqChips {
    /// The write a click on chip `index` makes. `None` for a chip that cannot be used or is on.
    pub fn write(&self, index: usize) -> Option<Setting> {
        if !self.enabled {
            return None;
        }
        let preset = self.chips.get(index).filter(|c| !c.on)?.value;
        Some(Setting::Oppo(OppoSetting::EqPreset(preset)))
    }
}

/// The bass level row and its slider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BassRow {
    /// What the earbuds confirmed.
    pub level: i8,
    /// A change waits for the earbuds.
    pub pending: bool,
    /// Whether the slider can be moved: dynamic bass is confirmed on and nothing waits.
    pub enabled: bool,
    /// Why it cannot be moved: an own equalizer or an unknown preset is in use, or dynamic bass is not confirmed on.
    pub note: Option<String>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl BassRow {
    /// The write a slider let go at `level` makes. `None` while it cannot be used, or at the
    /// level the earbuds confirmed.
    pub fn write(&self, level: i8) -> Option<Setting> {
        (self.enabled && !self.pending && level != self.level)
            .then_some(Setting::Oppo(OppoSetting::BassLevel(level)))
    }
}

/// A bass level's words: "+2", "0", "-3".
pub fn bass_words(level: i8) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// A switch row (`opTog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRow {
    /// Which switch.
    pub feature: Feature,
    /// The row's title.
    pub title: &'static str,
    /// The line under the title.
    pub sub: Option<&'static str>,
    /// What the earbuds confirmed.
    pub on: bool,
    /// A change waits for the earbuds.
    pub pending: bool,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl SwitchRow {
    /// The write a click makes: the other value. `None` while it cannot be used.
    pub fn write(&self) -> Option<Setting> {
        (self.enabled && !self.pending)
            .then_some(Setting::Oppo(OppoSetting::Switch(self.feature, !self.on)))
    }
}

/// Whether the reading's write waits for the device.
fn waits<T>(r: &Reading<WriteState<T>>) -> bool {
    matches!(
        r,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

fn stale<T>(r: &Reading<T>) -> bool {
    matches!(
        r,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    )
}

/// The readings the page draws, as (in flight, no value, stale) facts.
struct Drawn<'a> {
    model: &'static OppoModel,
    /// Noise control; `None` on a model without it, and on one no owner has confirmed that does not
    /// read it.
    noise: Option<&'a Reading<WriteState<NoiseMode>>>,
    /// The EQ preset, likewise.
    eq: Option<&'a Reading<WriteState<OppoEqPreset>>>,
    /// The bass level, on a model that has one.
    bass: Option<&'a Reading<WriteState<i8>>>,
    /// Dynamic bass, which the bass level needs on.
    dynamic_bass: &'a Reading<WriteState<bool>>,
    switches: Vec<(Feature, &'a Reading<WriteState<bool>>)>,
}

impl<'a> Drawn<'a> {
    /// The readings of `model`'s page. On a model no owner has confirmed, a setting dc-api does not
    /// read (`Unsupported`: not on the model, not ported yet, no data) is no row (G125).
    fn of(model: &'static OppoModel, readings: &'a OppoReadings) -> Self {
        let unconfirmed = model.is_unconfirmed();
        Self {
            model,
            noise: unconfirmed::kept(unconfirmed, &readings.noise_control)
                .filter(|_| !model.noise.is_empty()),
            eq: unconfirmed::kept(unconfirmed, &readings.eq_preset)
                .filter(|_| !model.eq_presets.is_empty() || model.eq_not_ported()),
            bass: model
                .bass_level
                .then(|| unconfirmed::kept(unconfirmed, &readings.bass_level))
                .flatten(),
            dynamic_bass: &readings.dynamic_bass,
            switches: SWITCHES
                .iter()
                .filter(|(f, ..)| model.has(*f))
                .filter_map(|(f, ..)| {
                    unconfirmed::kept(unconfirmed, readings.switch(*f)).map(|r| (*f, r))
                })
                .collect(),
        }
    }

    fn any(&self, f: impl Fn(&dyn Fact) -> bool) -> bool {
        self.noise.is_some_and(|r| f(r))
            || self.eq.is_some_and(|r| f(r))
            || self.bass.is_some_and(|r| f(r))
            || self.switches.iter().any(|(_, r)| f(*r))
    }

    fn all(&self, f: impl Fn(&dyn Fact) -> bool) -> bool {
        self.noise.is_none_or(|r| f(r))
            && self.eq.is_none_or(|r| f(r))
            && self.bass.is_none_or(|r| f(r))
            && self.switches.iter().all(|(_, r)| f(*r))
    }
}

/// What the page asks of any reading, whatever its type.
trait Fact {
    fn has_value(&self) -> bool;
    fn stale(&self) -> bool;
    fn in_flight(&self, s: &DeviceSnapshot, now: &Now) -> bool;
}

impl<T> Fact for Reading<WriteState<T>> {
    fn has_value(&self) -> bool {
        matches!(self, Reading::Value { .. })
    }
    fn stale(&self) -> bool {
        stale(self)
    }
    /// A read is in flight (`view::skeleton`: Connecting, or a value not read yet on a young
    /// link).
    fn in_flight(&self, s: &DeviceSnapshot, now: &Now) -> bool {
        reading_in_flight(s, self, now)
    }
}

/// Why a reading has no value, in the row's line (`ST_LINE`, and `!live`'s "Not connected").
fn no_value_line<T>(s: &DeviceSnapshot, r: &Reading<T>) -> String {
    if !link_is_connected(s) {
        return NOT_CONNECTED.to_owned();
    }
    let name = display_name(s);
    // Read as another model's, perhaps: what did not come is said once, whatever the reason.
    let unread = !matches!(r, Reading::Error(ReadError::InvalidValue { .. }));
    if by_name(s) && unread {
        return format!("{name} did not report this setting.");
    }
    match r {
        Reading::Value { .. } | Reading::Unsupported { .. } => {
            format!("{name} did not report this setting.")
        }
        Reading::Error(error) => match error {
            // Past the session's reply wait the earbuds have not answered (`view::skeleton`).
            ReadError::NotReadYet | ReadError::NoReply | ReadError::LinkDropped => {
                format!("{name} did not answer.")
            }
            ReadError::ControlChannelBusy => BUSY.to_owned(),
            ReadError::HeldBySystem => HELD.to_owned(),
            ReadError::ConnectionRefused => format!("{name} refused the connection."),
            ReadError::InvalidValue { .. } | ReadError::NotReported => {
                format!("{name} sent a value Device Center could not read.")
            }
            ReadError::FeatureNotOnModel | ReadError::ModelNotRecognised => {
                format!("{name} did not report this setting.")
            }
            ReadError::NotConnected => NOT_CONNECTED.to_owned(),
        },
    }
}

/// [`no_value_line`] of the EQ preset: an equalizer whose presets dc-api does not know is not read,
/// which is no failure of the earbuds (`oppo-air5pro`).
fn no_preset_line<T>(s: &DeviceSnapshot, model: &OppoModel, r: &Reading<T>) -> String {
    if model.eq_not_ported() && link_is_connected(s) {
        return format!(
            "Device Center does not know this model's presets yet, so it does not read them. You can change them in the {} app.",
            brand_label(model.brand)
        );
    }
    no_value_line(s, r)
}

/// The manager's refusal of the last write, if it was one `is_this` names.
fn refusal<'a>(
    s: &DeviceSnapshot,
    writes: &'a Writes,
    is_this: impl Fn(&OppoSetting) -> bool,
) -> Option<&'a ApiError> {
    let (setting, error) = writes.refusal_of(s.id)?;
    if let Setting::Oppo(o) = setting
        && is_this(o)
    {
        return Some(error);
    }
    None
}

/// [`refusal`] as the line under a row: said in every state of the row, over a change that was not
/// confirmed too, with no "Try again". A new request drops the refusal of the one before
/// (`Writes::request`), so one that is there is newer than any change the reading tells of.
fn refused_write(
    s: &DeviceSnapshot,
    writes: &Writes,
    is_this: impl Fn(&OppoSetting) -> bool,
) -> Option<(WriteLine, Option<Setting>)> {
    refusal(s, writes, is_this).map(|e| (WriteLine::Refused(sentence(&e.to_string())), None))
}

/// What every control of the page is built with.
struct Ctx<'a> {
    s: &'a DeviceSnapshot,
    model: &'static OppoModel,
    brand: &'static str,
    writes: &'a Writes,
    name: String,
    /// No write waits, here or in the manager (one write at a time).
    free: bool,
    /// Only their name says which model the earbuds are, and it is one nothing is changed on by its name:
    /// every setting is its value alone.
    by_name_only_read: bool,
}

impl<'a> Ctx<'a> {
    fn of(
        s: &'a DeviceSnapshot,
        model: &'static OppoModel,
        brand: &'static str,
        writes: &'a Writes,
        readings: &OppoReadings,
    ) -> Self {
        Self {
            s,
            model,
            brand,
            writes,
            name: display_name(s),
            // One write at a time: anything waiting, here or in the manager, and on either of the
            // device's pages, turns every control off.
            free: !writes.pending(s.id) && !any_waits(readings),
            by_name_only_read: read_only_by_name(s),
        }
    }
}

/// Whether a change of any setting of the earbuds waits for them.
fn any_waits(o: &OppoReadings) -> bool {
    waits(&o.noise_control)
        || waits(&o.eq_preset)
        || waits(&o.bass_level)
        || Feature::ALL.into_iter().any(|f| waits(o.switch(f)))
        || o.gestures.all().any(|(_, _, r)| waits(r))
}

/// The OPPO settings of `s`, or `None` for a device without them ([`has_page`]).
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<OppoPage> {
    let (model, brand) = drawn_model(s)?;
    let readings = s.oppo.as_ref()?;
    let drawn = Drawn::of(model, readings);
    if drawn.any(|r| r.in_flight(s, now)) {
        return Some(OppoPage::Reading(skeleton(&drawn)));
    }
    // A mode the strip cannot name, and a preset shown by its number, are reports: not "nothing".
    let unrecognised = drawn
        .noise
        .is_some_and(|r| matches!(r, Reading::Error(ReadError::InvalidValue { .. })))
        || drawn.eq.is_some_and(|r| {
            matches!(r, Reading::Error(ReadError::InvalidValue { .. }))
                && read_only_preset(model).is_some()
        });
    // A model no owner has confirmed has its footnote even when nothing was read (G125).
    let nothing_read = !model.is_unconfirmed() && drawn.all(|r| !r.has_value()) && !unrecognised;
    if !link_is_connected(s) || nothing_read {
        return Some(lines(s, &drawn));
    }
    let ctx = Ctx::of(s, model, brand, writes, readings);
    let stale = drawn.any(|r| r.stale());
    if ctx.by_name_only_read {
        return Some(OppoPage::Groups(values_only(&ctx, &drawn, String::new())));
    }
    if model.is_unconfirmed() {
        return Some(OppoPage::Groups(unconfirmed::groups(&ctx, &drawn)));
    }
    if dc_api::oppo::changes_nothing(model) {
        let note = if stale {
            EARLIER_NOTE.to_owned()
        } else {
            format!(
                "Device Center only shows the settings of this model. Change them in the {brand} app."
            )
        };
        return Some(OppoPage::Groups(values_only(&ctx, &drawn, note)));
    }
    let noise = drawn.noise.map(|r| noise_group(&ctx, r));
    let mut sound: Vec<Control> = drawn.eq.map(|r| eq_control(&ctx, r)).into_iter().collect();
    if let Some(bass) = drawn.bass {
        sound.push(bass_control(&ctx, bass, drawn.dynamic_bass));
    }
    let mut controls = Vec::new();
    for (feature, group, title, sub) in SWITCHES {
        let Some((_, r)) = drawn.switches.iter().find(|(f, _)| *f == feature) else {
            continue;
        };
        let c = switch_control(&ctx, (feature, title, sub), r);
        match group {
            Group::Sound => sound.push(c),
            Group::Controls => controls.push(c),
        }
    }
    let note = match dc_api::oppo::settings_not_tried(model) {
        _ if stale => EARLIER_NOTE.to_owned(),
        Some(new) => format!("{CONFIRMED_NOTE} {new}"),
        None => CONFIRMED_NOTE.to_owned(),
    };
    Some(OppoPage::Groups(Groups {
        noise,
        sound,
        controls,
        note,
    }))
}

/// Nothing can be read (`!live` and `ST_LINE`): the row of each setting the page draws, with why
/// it has no value.
fn lines(s: &DeviceSnapshot, drawn: &Drawn<'_>) -> OppoPage {
    let mut rows = Vec::new();
    if let Some(noise) = drawn.noise {
        rows.push((NOISE_GROUP, no_value_line(s, noise)));
    }
    if let Some(eq) = drawn.eq {
        rows.push((EQ_ROW, no_preset_line(s, drawn.model, eq)));
    }
    if let Some(bass) = drawn.bass {
        rows.push((BASS_ROW, no_value_line(s, bass)));
    }
    for feature in LINES_ORDER {
        let title = SWITCHES.iter().find(|(f, ..)| *f == feature).map(|w| w.2);
        if let (Some(title), Some((_, r))) =
            (title, drawn.switches.iter().find(|(f, _)| *f == feature))
        {
            rows.push((title, no_value_line(s, *r)));
        }
    }
    let note = if dc_api::oppo::has_settings(drawn.model) || drawn.model.is_unconfirmed() {
        (!link_is_connected(s)).then_some(OFF_NOTE)
    } else {
        Some(BATTERY_ONLY_NOTE)
    };
    OppoPage::Lines { rows, note }
}

/// The page of a model this app only reads (the Buds Wireless 3, and every model no owner has
/// confirmed): each setting's value, and one footnote, `note`, that says why none can be changed.
fn values_only(ctx: &Ctx<'_>, drawn: &Drawn<'_>, note: String) -> Groups {
    let s = ctx.s;
    let value_or_dash = |title: &'static str, value: Option<String>, line: String| match value {
        Some(value) => Control::ReadOnly {
            title,
            line: None,
            value,
        },
        None => Control::Dash { title, line },
    };
    let noise = drawn.noise.map(|r| match r {
        Reading::Value { value, .. } => Noise::Value(noise_words(*value.shown()).to_owned()),
        Reading::Unsupported { .. } | Reading::Error(_) => Noise::Dash(no_value_line(s, r)),
    });
    let mut sound: Vec<Control> = drawn
        .eq
        .map(|eq| match eq.value() {
            // Never a raw preset id on the page of a model no owner has confirmed (G125).
            Some(v) if ctx.model.is_unconfirmed() => unconfirmed::eq_row(ctx, *v.shown()),
            Some(_) | None => value_or_dash(
                EQ_ROW,
                eq.value().map(|v| preset_words(*v.shown())),
                no_value_line(s, eq),
            ),
        })
        .into_iter()
        .collect();
    if let Some(bass) = drawn.bass {
        sound.push(value_or_dash(
            BASS_ROW,
            bass.value().map(|v| bass_words(*v.shown())),
            no_value_line(s, bass),
        ));
    }
    let mut controls = Vec::new();
    for (feature, group, title, _) in SWITCHES {
        let Some((_, r)) = drawn.switches.iter().find(|(f, _)| *f == feature) else {
            continue;
        };
        let c = value_or_dash(
            title,
            r.value().map(|v| on_off_title(*v.shown()).to_owned()),
            no_value_line(s, *r),
        );
        match group {
            Group::Sound => sound.push(c),
            Group::Controls => controls.push(c),
        }
    }
    Groups {
        noise,
        sound,
        controls,
        note,
    }
}

/// "On" or "Off", as a row's value.
fn on_off_title(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// The bass level row (`opBass`): its slider is off until dynamic bass is confirmed on.
fn bass_control(
    ctx: &Ctx<'_>,
    r: &Reading<WriteState<i8>>,
    dynamic_bass: &Reading<WriteState<bool>>,
) -> Control {
    let (s, name) = (ctx.s, &ctx.name);
    let Reading::Value { value, .. } = r else {
        return Control::Dash {
            title: BASS_ROW,
            line: no_value_line(s, r),
        };
    };
    let dynamic_on = matches!(
        dynamic_bass,
        Reading::Value {
            value: WriteState::Confirmed(true)
                | WriteState::NotConfirmed {
                    last_confirmed: true,
                    ..
                },
            ..
        }
    );
    // The bass belongs to the equalizer in use: a person's own one keeps its own (dc-api refuses the change too).
    let note = s
        .oppo
        .as_ref()
        .and_then(bass_locked)
        .map(sentence)
        .or_else(|| (!dynamic_on).then(|| BASS_NEEDS_DYNAMIC.to_owned()));
    let enabled = ctx.free && can_write(s, r) && note.is_none();
    let level = *value.shown();
    let refused = refused_write(s, ctx.writes, |o| matches!(o, OppoSetting::BassLevel(_)));
    let (line, retry) = refused.unwrap_or_else(|| match value {
        WriteState::Pending { requested, .. } => (
            WriteLine::Waiting(format!(
                "Waiting for {name} to confirm {}\u{2026}",
                bass_words(*requested)
            )),
            None,
        ),
        WriteState::NotConfirmed { requested, .. } => (
            WriteLine::NotConfirmed {
                text: format!(
                    "{name} did not confirm the change. Still {}.",
                    bass_words(level)
                ),
            },
            enabled.then_some(Setting::Oppo(OppoSetting::BassLevel(*requested))),
        ),
        WriteState::Confirmed(_) => (WriteLine::None, None),
    });
    Control::Bass(BassRow {
        level,
        pending: waits(r),
        enabled,
        note,
        line,
        retry,
    })
}

fn skeleton(drawn: &Drawn<'_>) -> Skeleton {
    let segments = if drawn.noise.is_some() {
        FAMILIES
            .iter()
            .filter(|f| drawn.model.noise.iter().any(|n| family(n.mode) == **f))
            .count()
    } else {
        0
    };
    let mut sound: Vec<(&'static str, f32)> = drawn
        .eq
        .map(|_| (EQ_ROW, EQ_SKELETON))
        .into_iter()
        .collect();
    if drawn.bass.is_some() {
        sound.push((BASS_ROW, EQ_SKELETON));
    }
    let mut controls = Vec::new();
    for (feature, group, title, _) in SWITCHES {
        if drawn.switches.iter().any(|(f, _)| *f == feature) {
            match group {
                Group::Sound => sound.push((title, SWITCH_SKELETON)),
                Group::Controls => controls.push((title, SWITCH_SKELETON)),
            }
        }
    }
    Skeleton {
        segments,
        sound,
        controls,
    }
}

/// Whether this mode is changed on `model`: of some models only a part of the modes is.
fn sets(model: &OppoModel, mode: NoiseMode) -> bool {
    dc_api::oppo::changes(model, OppoSetting::NoiseControl(mode))
}

/// The mode a segment sets: the family's mode; for noise cancelling, Auto when the model has it
/// ("Choosing Noise Cancelling from another mode asks for Auto", NOTES.md).
fn target(model: &OppoModel, f: Family) -> Option<NoiseMode> {
    let all = || {
        model
            .noise
            .iter()
            .map(|n| n.mode)
            .filter(|m| sets(model, *m))
    };
    match f {
        Family::Nc => all()
            .find(|m| {
                *m == NoiseMode::NoiseCancelling {
                    level: Some(AncLevel::Auto),
                }
            })
            .or_else(|| all().find(|m| family(*m) == Family::Nc)),
        Family::Off | Family::Transparency | Family::Adaptive => all().find(|m| family(*m) == f),
    }
}

fn noise_group(ctx: &Ctx<'_>, r: &Reading<WriteState<NoiseMode>>) -> Noise {
    let s = ctx.s;
    let (state, unrecognised) = match r {
        Reading::Value { value, .. } => (Some(value), None),
        Reading::Error(ReadError::InvalidValue { raw, .. }) => (None, Some(*raw)),
        Reading::Unsupported { .. } | Reading::Error(_) => {
            return Noise::Dash(no_value_line(s, r));
        }
    };
    if let (Some(value), Some(setting)) = (state, read_only_noise(ctx.model)) {
        return Noise::ReadOnly {
            value: noise_words(*value.shown()).to_owned(),
            line: refused_line(ctx.model, setting, ctx.brand),
        };
    }
    let enabled = ctx.free && can_write(s, r);
    let shown = state.map(|v| *v.shown());
    let asked = state.and_then(|v| match v {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    });
    let mut buttons = Vec::new();
    let mut targets = Vec::new();
    for f in FAMILIES {
        let Some(to) = target(ctx.model, f) else {
            continue;
        };
        let (mode, label, face) = segment(f);
        let on = shown.is_some_and(|m| family(m) == f);
        buttons.push(ModeButton {
            mode,
            label,
            short: None,
            face,
            on,
            pending: asked.is_some_and(|m| family(m) == f) && !on,
            enabled,
        });
        targets.push((mode, to));
    }
    let (status, retry) = match (state, unrecognised) {
        (_, Some(raw)) => (
            ModeStatus::Note(format!(
                "Noise control: unrecognised value (0x{raw:02X}). No option is selected."
            )),
            None,
        ),
        (Some(value), None) => noise_status(ctx, value, enabled),
        (None, None) => (ModeStatus::Note(no_value_line(s, r)), None),
    };
    let nc = |m: Option<NoiseMode>| m.is_some_and(|m| family(m) == Family::Nc);
    let levels = (nc(shown) || nc(asked))
        .then(|| levels(ctx.model, shown, asked, enabled))
        .filter(|l| !l.chips.is_empty());
    Noise::Strip(NoiseStrip {
        block: ModeBlock {
            buttons,
            status,
            retry_enabled: enabled,
            ambient: None,
        },
        levels,
        retry,
        targets,
    })
}

/// A noise mode's words, or what to say for one the page has no words for.
fn noise_words(m: NoiseMode) -> &'static str {
    noise_label(m).unwrap_or("an unrecognised mode")
}

/// The strip's status line and what its "Try again" sends (`opNoise`).
fn noise_status(
    ctx: &Ctx<'_>,
    value: &WriteState<NoiseMode>,
    enabled: bool,
) -> (ModeStatus, Option<Setting>) {
    let name = &ctx.name;
    // As `refused_write`: in every state of the strip.
    if let Some(e) = refusal(ctx.s, ctx.writes, |o| {
        matches!(o, OppoSetting::NoiseControl(_))
    }) {
        return (ModeStatus::Refused(sentence(&e.to_string())), None);
    }
    match value {
        WriteState::Pending { requested, .. } => (
            ModeStatus::Line {
                text: format!(
                    "Waiting for {name} to confirm {}\u{2026}",
                    noise_words(*requested)
                ),
                failed: false,
            },
            None,
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => (
            ModeStatus::Line {
                text: format!(
                    "{name} did not confirm {}. Still on {}.",
                    noise_words(*requested),
                    noise_words(*last_confirmed)
                ),
                failed: true,
            },
            enabled.then_some(Setting::Oppo(OppoSetting::NoiseControl(*requested))),
        ),
        WriteState::Confirmed(mode) => (
            ModeStatus::Line {
                text: format!("{} \u{b7} confirmed by the device", noise_words(*mode)),
                failed: false,
            },
            None,
        ),
    }
}

/// The level chips: the model's noise cancelling levels, in its order.
fn levels(
    model: &OppoModel,
    shown: Option<NoiseMode>,
    asked: Option<NoiseMode>,
    enabled: bool,
) -> Levels {
    let chips = model
        .noise
        .iter()
        .filter(|n| sets(model, n.mode))
        .filter_map(|n| match n.mode {
            NoiseMode::NoiseCancelling { level: Some(level) } => Some(Chip {
                value: level,
                label: level_label(level),
                on: shown == Some(n.mode),
                pending: asked == Some(n.mode) && shown != Some(n.mode),
            }),
            NoiseMode::NoiseCancelling { level: None }
            | NoiseMode::Off
            | NoiseMode::Transparency
            | NoiseMode::Adaptive => None,
        })
        .collect();
    let note =
        (shown == Some(NoiseMode::NoiseCancelling { level: None })).then_some(LEVEL_NOT_SAID);
    Levels {
        chips,
        enabled,
        note,
    }
}

/// The line of a preset the model does not list (`oppo-eq-unknown`).
fn unknown_preset_line(id: u8, brand: &str) -> String {
    format!(
        "The earbuds use preset {id}, which is not in this model's list (a custom EQ set in the {brand} app). No option is selected."
    )
}

/// "Still on Balanced" words of a preset; a preset without a name by its number.
fn preset_words(p: OppoEqPreset) -> String {
    match (eq_label(p), p) {
        (Some(label), _) => label.to_owned(),
        (None, OppoEqPreset::Unknown(id)) => format!("Preset {id}"),
        (
            None,
            OppoEqPreset::Balanced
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
            | OppoEqPreset::GalacticMonologue,
        ) => "a preset this model does not list".to_owned(),
    }
}

/// [`unknown_preset_line`] of the reported preset, where the model does not list it.
fn not_listed_line(model: &OppoModel, shown: OppoEqPreset, brand: &str) -> Option<String> {
    match shown {
        // One the model lists has its chip, by its number.
        OppoEqPreset::Unknown(id) if model.preset_id(shown).is_none() => {
            Some(unknown_preset_line(id, brand))
        }
        OppoEqPreset::Unknown(_)
        | OppoEqPreset::Balanced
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
        | OppoEqPreset::GalacticMonologue => None,
    }
}

fn eq_control(ctx: &Ctx<'_>, r: &Reading<WriteState<OppoEqPreset>>) -> Control {
    let (s, name, brand) = (ctx.s, &ctx.name, ctx.brand);
    if let Some(setting) = read_only_preset(ctx.model) {
        let value = match r {
            Reading::Value { value, .. } => Some(preset_words(*value.shown())),
            // A number the model's list does not have is still what the earbuds reported.
            Reading::Error(ReadError::InvalidValue { raw, .. }) => Some(format!("Preset {raw}")),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        };
        if let Some(value) = value {
            return Control::ReadOnly {
                title: EQ_ROW,
                line: Some(refused_line(ctx.model, setting, brand)),
                value,
            };
        }
    }
    let Reading::Value { value, .. } = r else {
        return Control::Dash {
            title: EQ_ROW,
            line: no_preset_line(s, ctx.model, r),
        };
    };
    let enabled = ctx.free && can_write(s, r);
    let shown = *value.shown();
    let asked = match value {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    };
    let chips = ctx
        .model
        .eq_presets
        .iter()
        // One this app only reads has its chip while it is the one that is on.
        .filter(|(p, _)| *p == shown || dc_api::oppo::changes(ctx.model, OppoSetting::EqPreset(*p)))
        .filter_map(|(p, _)| {
            Some(Chip {
                value: *p,
                label: preset_label(*p)?,
                on: *p == shown,
                pending: asked == Some(*p) && *p != shown,
            })
        })
        .collect();
    let unknown = not_listed_line(ctx.model, shown, brand);
    let refused = refused_write(s, ctx.writes, |o| matches!(o, OppoSetting::EqPreset(_)));
    let (line, retry) = refused.unwrap_or_else(|| match value {
        WriteState::Pending { .. } => (
            WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
            None,
        ),
        WriteState::NotConfirmed { requested, .. } => (
            WriteLine::NotConfirmed {
                text: format!(
                    "{name} did not confirm the change. Still {}.",
                    preset_words(shown)
                ),
            },
            enabled.then_some(Setting::Oppo(OppoSetting::EqPreset(*requested))),
        ),
        WriteState::Confirmed(_) => (WriteLine::None, None),
    });
    Control::Eq(EqChips {
        chips,
        enabled,
        unknown,
        line,
        retry,
    })
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn switch_control(
    ctx: &Ctx<'_>,
    (feature, title, sub): (Feature, &'static str, Option<&'static str>),
    r: &Reading<WriteState<bool>>,
) -> Control {
    let (s, name) = (ctx.s, &ctx.name);
    let Reading::Value { value, .. } = r else {
        return Control::Dash {
            title,
            line: no_value_line(s, r),
        };
    };
    let on = *value.shown();
    if let Some(reason) = dc_api::oppo::switch_refusal(s, ctx.model, feature) {
        let line =
            read_only_line(feature, ctx.brand).unwrap_or_else(|| reason_line(&reason, ctx.brand));
        return Control::ReadOnly {
            title,
            line: Some(line),
            value: on_off_title(on).to_owned(),
        };
    }
    let sub = if feature == Feature::DualConnection {
        Some(if on { DUAL_ON } else { DUAL_OFF })
    } else {
        sub
    };
    let enabled = ctx.free && can_write(s, r);
    let refused = refused_write(
        s,
        ctx.writes,
        |o| matches!(o, OppoSetting::Switch(f, _) if *f == feature),
    );
    let (line, retry) = refused.unwrap_or_else(|| match value {
        WriteState::Pending { .. } => (
            WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
            None,
        ),
        WriteState::NotConfirmed { requested, .. } => (
            WriteLine::NotConfirmed {
                text: format!("{name} did not confirm the change. Still {}.", on_off(on)),
            },
            enabled.then_some(Setting::Oppo(OppoSetting::Switch(feature, *requested))),
        ),
        WriteState::Confirmed(_) => (WriteLine::None, None),
    });
    Control::Switch(SwitchRow {
        feature,
        title,
        sub,
        on,
        pending: waits(r),
        enabled,
        line,
        retry,
    })
}

pub mod extras;
pub mod find;
pub mod sections;
#[cfg(test)]
mod tests;
pub mod touch;
mod unconfirmed;

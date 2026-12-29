//! The Sennheiser part of a device snapshot: the readings only these devices have, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The family is recognised by its control service alone; the model comes from the model id the
//! device reports, so a snapshot starts as [`FAMILY_LABEL`] and the session fills in the model, its
//! class and its parts once the device has said which it is.
//!
//! Battery and parts are in the generic [`DeviceSnapshot`] fields; the firmware and every Sony field
//! are `Unsupported`. This module is the only place a front end imports Sennheiser types from.

use std::collections::BTreeMap;

use dc_core::{
    DeviceClass, Freshness, Part, PartReading, ReadError, Reading, Timestamp, WriteState,
};

pub use dc_protocol::sennheiser::messages::{
    AntiWind, Codec, EQ_BANDS, EQ_LIMIT, Gains, Pick, PowerOff, Press, Prompts, SIDETONE_MAX,
    SoundMode, Switch, Tap, TapAction, TapSensitivity,
};
pub use dc_protocol::sennheiser::models::{
    Body, Feature, LEVEL_STEPS, SENNHEISER_MODELS, SennheiserModel,
};

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The model name of a device that has not said which model it is.
pub const FAMILY_LABEL: &str = "Sennheiser headphones or earbuds";

/// The readings only Sennheiser devices have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SennheiserReadings {
    /// Whether the noise cancelling switch is on. Where
    /// [`SennheiserModel::transparency_wins`], it can be on while only transparency is heard: show
    /// [`Self::noise_mode`] there. "On" is never kept there while transparency is not known.
    pub noise_cancelling: Reading<WriteState<bool>>,
    /// Whether adaptive noise cancelling is on.
    pub adaptive: Reading<WriteState<bool>>,
    /// The anti-wind setting.
    pub anti_wind: Reading<WriteState<AntiWind>>,
    /// Whether transparency is on. On the True Wireless models and the Accentum it wins over noise
    /// cancelling, which can stay on underneath.
    pub transparency: Reading<WriteState<bool>>,
    /// Whether playback pauses while transparency is on.
    pub pause_in_transparency: Reading<WriteState<bool>>,
    /// How much outside sound comes through, 0 to 100. On the headphones this is one dial from
    /// full noise cancelling (0) to full transparency (100), and the device ignores it while
    /// adaptive noise cancelling is on.
    pub transparency_level: Reading<WriteState<u8>>,
    /// Whether the device notices that it is worn. Off, it also turns off smart pause, auto answer
    /// and auto power off on some models.
    pub on_head_detection: Reading<WriteState<bool>>,
    /// Whether playback pauses when the device is taken off.
    pub smart_pause: Reading<WriteState<bool>>,
    /// Whether calls are answered when the device is put on.
    pub auto_answer: Reading<WriteState<bool>>,
    /// Whether comfort call is on.
    pub comfort_call: Reading<WriteState<bool>>,
    /// Whether bass boost is on.
    pub bass_boost: Reading<WriteState<bool>>,
    /// When the device turns itself off.
    pub auto_power_off: Reading<WriteState<PowerOff>>,
    /// How loud your own voice is on calls: 0 is off, up to [`SennheiserModel::sidetone_max`].
    pub sidetone: Reading<WriteState<u8>>,
    /// The sound mode, which decides whether the equalizer is heard.
    pub sound_mode: Reading<WriteState<SoundMode>>,
    /// The gain of each equalizer band, lowest first, in tenths of a decibel. It is heard only
    /// while the device's sound mode is its equalizer.
    pub equalizer: Reading<WriteState<Gains>>,
    /// The phones and computers the device is paired with, as it lists them.
    pub paired_devices: Reading<Vec<SennheiserHost>>,
    /// Whether the touch controls take taps.
    pub touch_controls: Reading<WriteState<bool>>,
    /// Whether the battery is spared: charged more slowly, and not to the full.
    pub battery_protection: Reading<WriteState<bool>>,
    /// Whether low latency is on.
    pub low_latency: Reading<WriteState<bool>>,
    /// Whether immersive audio is on.
    pub immersive_audio: Reading<WriteState<bool>>,
    /// Whether immersive audio stays in its place when the head turns.
    pub head_tracking: Reading<WriteState<bool>>,
    /// What the device says and plays by itself.
    pub voice_prompts: Reading<WriteState<Prompts>>,
    /// How light a tap may be.
    pub tap_sensitivity: Reading<WriteState<TapSensitivity>>,
    /// The codec that was in use when it was asked.
    pub codec: Reading<Codec>,
    /// What each tap does, for the taps the model has.
    #[serde(default)]
    pub taps: BTreeMap<Press, Reading<WriteState<TapAction>>>,
    /// The settings with a few fixed values, for the Momentum 3 and the PXC 550s: the place of the value in [`pick_choices`].
    #[serde(default)]
    pub picks: BTreeMap<Pick, Reading<WriteState<u8>>>,
}

/// A phone or computer the device is paired with. Its name is personal, so [`std::fmt::Debug`]
/// leaves it out.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SennheiserHost {
    /// Its name; empty when the device has none.
    pub name: String,
    /// Whether it is connected to the device now.
    pub connected: bool,
}

impl std::fmt::Debug for SennheiserHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SennheiserHost")
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .finish()
    }
}

/// What is heard of the outside on a model where [`SennheiserModel::transparency_wins`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise cancelling is on and transparency is off.
    NoiseCancelling,
    /// Transparency is on, whatever the noise cancelling switch says.
    Transparency,
    /// Both are off.
    Off,
}

/// A setting a front end can ask a Sennheiser device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SennheiserSetting {
    /// Turn noise cancelling on or off.
    NoiseCancelling(bool),
    /// Turn adaptive noise cancelling on or off.
    Adaptive(bool),
    /// Change the anti-wind setting.
    AntiWind(AntiWind),
    /// Turn a switch on or off.
    Switch(Switch, bool),
    /// Change how much outside sound comes through, 0 to 100; one of [`LEVEL_STEPS`] on a model with
    /// [`SennheiserModel::level_steps`].
    TransparencyLevel(u8),
    /// Change when the device turns itself off.
    AutoPowerOff(PowerOff),
    /// Change how loud your own voice is on calls, 0 (off) to [`SennheiserModel::sidetone_max`].
    Sidetone(u8),
    /// Change the sound mode, to one that [`SoundMode::is_offered`].
    SoundMode(SoundMode),
    /// Change what the device says and plays by itself.
    Prompts(Prompts),
    /// Change how light a tap may be.
    TapSensitivity(TapSensitivity),
    /// Change what a tap does, to one of [`SennheiserModel::tap_choices`].
    Tap(Press, TapAction),
    /// Change a setting with a few fixed values: the place in [`pick_choices`].
    Pick(Pick, u8),
    /// Change the gain of one equalizer band. The others keep theirs.
    EqualizerBand {
        /// The band, 0 the lowest, less than the model has ([`SennheiserModel::eq_bands`]).
        band: u8,
        /// The gain in tenths of a decibel, no further from 0 than [`EQ_LIMIT`].
        gain: i8,
    },
}

/// Whether `model` lets a front end change `setting`, its value included.
#[must_use]
pub fn can_change(model: &SennheiserModel, setting: SennheiserSetting) -> bool {
    feature(model, setting).is_some_and(|f| model.changes(f))
        && (setting != SennheiserSetting::AntiWind(AntiWind::Auto) || model.anti_wind_auto)
        && !matches!(setting, SennheiserSetting::SoundMode(mode) if !mode.is_offered())
        && !matches!(setting, SennheiserSetting::Pick(pick, place) if place >= pick.places())
        && !matches!(setting, SennheiserSetting::Tap(press, action) if !model.tap_choices(press).any(|a| a == action))
}

/// Whether this app changes any setting of `model`.
#[must_use]
pub fn has_settings(model: &SennheiserModel) -> bool {
    !model.changeable.is_empty()
}

/// Why `setting` is only shown on `model`, by the rule the session refuses with ([`can_change`]);
/// `None` when it can be changed.
#[must_use]
pub fn refused(model: &SennheiserModel, setting: SennheiserSetting) -> Option<&'static str> {
    (!can_change(model, setting))
        .then_some("Not confirmed on this model yet, so Device Center only shows it")
}

/// What `press` is called.
#[must_use]
pub const fn tap_title(press: Press) -> &'static str {
    match press {
        Press::LeftSingle => "Left, one tap",
        Press::LeftDouble => "Left, two taps",
        Press::LeftTriple => "Left, three taps",
        Press::LeftHold => "Left, touch and hold",
        Press::RightSingle => "Right, one tap",
        Press::RightDouble => "Right, two taps",
        Press::RightTriple => "Right, three taps",
        Press::RightHold => "Right, touch and hold",
    }
}

/// Its name in the JSON of `dcx`.
pub(crate) const fn tap_key(press: Press) -> &'static str {
    match press {
        Press::LeftSingle => "left_single_tap",
        Press::LeftDouble => "left_double_tap",
        Press::LeftTriple => "left_triple_tap",
        Press::LeftHold => "left_hold",
        Press::RightSingle => "right_single_tap",
        Press::RightDouble => "right_double_tap",
        Press::RightTriple => "right_triple_tap",
        Press::RightHold => "right_hold",
    }
}

/// What `action` is called.
#[must_use]
pub const fn tap_words(action: TapAction) -> &'static str {
    match action {
        TapAction::None => "Nothing",
        TapAction::PlayPause => "Play or pause",
        TapAction::Next => "Next track",
        TapAction::Previous => "Previous track",
        TapAction::VolumeUp => "Volume up",
        TapAction::VolumeDown => "Volume down",
        TapAction::Transparency => "Transparency",
        TapAction::Assistant => "Voice assistant",
        TapAction::NoiseCancelling => "Noise cancelling",
        TapAction::Lock => "Lock the touch controls",
        TapAction::SoundMode => "Sound mode",
        TapAction::NoiseMode => "Noise cancelling or transparency",
        TapAction::BassBoost => "Bass boost",
    }
}

/// What `pick` is called.
#[must_use]
pub const fn pick_title(pick: Pick) -> &'static str {
    match pick {
        Pick::NoisePlace | Pick::NoiseMode => "Noise cancelling",
        Pick::CallEnhancement => "Call enhancement",
        Pick::Sound => "Sound preset",
        Pick::Boost => "Boost",
        Pick::Distance => "Virtual speakers",
        Pick::Reverb => "Reverb",
        Pick::Loudness => "Dynamic loudness",
        Pick::Language => "Language of the voice",
    }
}

/// Its values in words, in the order of their places. One that is off or on has these two.
#[must_use]
pub const fn pick_choices(pick: Pick) -> &'static [&'static str] {
    match pick {
        Pick::NoisePlace => &["Off", "Airplane", "Outdoors", "Home"],
        Pick::NoiseMode => &["Off", "On", "Adaptive"],
        Pick::CallEnhancement | Pick::Loudness => &["Off", "On"],
        Pick::Sound => &["Neutral", "Club", "Movie", "Speech", "Director"],
        Pick::Boost => &["Off", "Rumble", "Thump", "Voice"],
        Pick::Distance => &["Off", "Near", "Medium", "Far"],
        Pick::Reverb => &["Off", "Low", "Medium", "High"],
        Pick::Language => &[
            "English", "German", "French", "Spanish", "Chinese", "Japanese", "Russian", "Korean",
        ],
    }
}

/// Its name in the JSON of `dcx`, and with `-` for `_` in `dcx set`. No model has both that share one.
#[must_use]
pub const fn pick_key(pick: Pick) -> &'static str {
    match pick {
        Pick::NoisePlace | Pick::NoiseMode => "noise_cancelling_mode",
        Pick::CallEnhancement => "call_enhancement",
        Pick::Sound => "sound_preset",
        Pick::Boost => "sound_boost",
        Pick::Distance => "virtual_speakers",
        Pick::Reverb => "reverb",
        Pick::Loudness => "dynamic_loudness",
        Pick::Language => "voice_language",
    }
}

/// Why `pick` cannot be changed now: it belongs to the director's sound, and another one is on.
#[must_use]
pub fn pick_kept(h: &SennheiserReadings, pick: Pick) -> Option<&'static str> {
    let sound = h.picks.get(&Pick::Sound).and_then(Reading::value);
    let director = sound.is_some_and(|w| *w.shown() == Pick::DIRECTOR);
    (pick.of_the_director() && !director).then_some("choose the sound preset Director first")
}

/// Why the sound mode cannot be changed now: the headphones are in one this app could not put back.
#[must_use]
pub fn sound_mode_kept(h: &SennheiserReadings) -> Option<&'static str> {
    let now = h.sound_mode.value()?.shown();
    (!now.is_offered()).then_some("change the sound mode in the Sennheiser app first: this app cannot go back to the one that is on")
}

/// Why what `press` does cannot be changed now: it does something that this app could not put back.
#[must_use]
pub fn tap_kept(
    model: &SennheiserModel,
    h: &SennheiserReadings,
    press: Press,
) -> Option<&'static str> {
    let now = *h.taps.get(&press)?.value()?.shown();
    (!model.tap_choices(press).any(|a| a == now)).then_some(
        "change this tap in the Sennheiser app first: this app cannot go back to what it does now",
    )
}

/// Whether the device ignores its transparency level now: the headphones do while adaptive noise
/// cancelling is on (`docs/sennheiser-id-audit.md`, "What confirms a write").
#[must_use]
pub fn transparency_level_ignored(h: &SennheiserReadings) -> bool {
    h.adaptive.value().is_some_and(|on| *on.shown())
}

/// Whether transparency is on, on this link, on a model where it wins over noise cancelling
/// ([`SennheiserModel::transparency_wins`]): noise cancelling is not heard, and turning it on is
/// refused.
#[must_use]
pub fn noise_cancelling_covered(model: &SennheiserModel, h: &SennheiserReadings) -> bool {
    model.transparency_wins()
        && match &h.transparency {
            Reading::Value {
                value,
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            } => *value.shown(),
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => false,
        }
}

/// The feature a setting belongs to; `None` when the model has no transparency level at all.
pub(crate) fn feature(model: &SennheiserModel, setting: SennheiserSetting) -> Option<Feature> {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => Some(Feature::NoiseCancelling),
        SennheiserSetting::Adaptive(_) => Some(Feature::Adaptive),
        SennheiserSetting::AntiWind(_) => Some(Feature::AntiWind),
        SennheiserSetting::Switch(switch, _) => Some(Feature::Switch(switch)),
        SennheiserSetting::TransparencyLevel(_) => model.dial().map(Feature::TransparencyLevel),
        SennheiserSetting::AutoPowerOff(_) => Some(Feature::PowerOff),
        SennheiserSetting::Sidetone(_) => Some(Feature::Sidetone),
        SennheiserSetting::SoundMode(_) => Some(Feature::SoundMode),
        SennheiserSetting::Prompts(_) => Some(Feature::Prompts),
        SennheiserSetting::TapSensitivity(_) => Some(Feature::TapSensitivity),
        SennheiserSetting::Tap(press, _) => Some(Feature::Press(press)),
        SennheiserSetting::Pick(pick, _) => Some(Feature::Pick(pick)),
        SennheiserSetting::EqualizerBand { .. } => Some(Feature::Equalizer),
    }
}

const HEADBAND: [Part; 1] = [Part::Single];
const EARBUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static SennheiserModel> {
    let name = s.model?;
    SENNHEISER_MODELS.iter().find(|m| m.name == name)
}

/// What a front end can do with the settings of `model`: `dcx` changes those the model has; the
/// others, and devices of no known model, only report their batteries.
pub(crate) fn settings_support(model: Option<&SennheiserModel>) -> SettingsSupport {
    match model {
        Some(m) if has_settings(m) => SettingsSupport::CliOnly,
        Some(_) | None => SettingsSupport::ReadingsOnly,
    }
}

/// The battery parts of a model; one battery while the model is not known.
pub(crate) fn parts(model: Option<&SennheiserModel>) -> &'static [Part] {
    match model.map(|m| m.body) {
        Some(Body::Earbuds) => &EARBUDS,
        Some(Body::Headband) | None => &HEADBAND,
    }
}

/// The class of a model.
pub(crate) fn class(model: Option<&SennheiserModel>) -> Option<DeviceClass> {
    model.map(|m| match m.body {
        Body::Headband => DeviceClass::Headphones,
        Body::Earbuds => DeviceClass::Earbuds,
    })
}

/// Every battery of `parts` is `why`.
pub(crate) fn batteries(
    parts: &'static [Part],
    why: &ReadError,
) -> Vec<PartReading<dc_core::Battery>> {
    parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect()
}

/// The same for `model`: one whose battery the maker's app does not read either has a reason.
pub(crate) fn batteries_of(
    model: Option<&SennheiserModel>,
    why: &ReadError,
) -> Vec<PartReading<dc_core::Battery>> {
    let mut all = batteries(parts(model), why);
    if model.is_some_and(|m| !m.has_battery()) {
        for part in &mut all {
            part.reading = Reading::Unsupported {
                reason: "this model does not say how full its battery is".to_owned(),
            };
        }
    }
    all
}

impl SennheiserReadings {
    /// The readings of `model` when each is `why`. What is not read on the model is `Unsupported`;
    /// while the model is not known yet, every reading is `why`.
    pub(crate) fn for_model(model: Option<&SennheiserModel>, why: &ReadError) -> Self {
        Self::each(&Fill { model, why })
    }

    /// Every reading is `Unsupported` for `reason`.
    pub(crate) fn unsupported(reason: &str) -> Self {
        Self::each(&reason)
    }

    fn each(from: &impl Empty) -> Self {
        Self {
            noise_cancelling: from.reading(|m| m.reads(Feature::NoiseCancelling)),
            adaptive: from.reading(|m| m.reads(Feature::Adaptive)),
            anti_wind: from.reading(|m| m.reads(Feature::AntiWind)),
            transparency: from.switch(Switch::Transparency),
            pause_in_transparency: from.switch(Switch::PauseInTransparency),
            transparency_level: from.reading(|m| m.dial().is_some()),
            on_head_detection: from.switch(Switch::OnHead),
            smart_pause: from.switch(Switch::SmartPause),
            auto_answer: from.switch(Switch::AutoAnswer),
            comfort_call: from.switch(Switch::ComfortCall),
            bass_boost: from.switch(Switch::BassBoost),
            auto_power_off: from.reading(|m| m.reads(Feature::PowerOff)),
            sidetone: from.reading(|m| m.reads(Feature::Sidetone)),
            sound_mode: from.reading(|m| m.reads(Feature::SoundMode)),
            equalizer: from.reading(|m| m.reads(Feature::Equalizer)),
            paired_devices: from.reading(|m| m.reads(Feature::PairedDevices)),
            touch_controls: from.switch(Switch::Touch),
            battery_protection: from.switch(Switch::BatteryProtection),
            low_latency: from.switch(Switch::LowLatency),
            immersive_audio: from.switch(Switch::Immersive),
            head_tracking: from.switch(Switch::HeadTracking),
            voice_prompts: from.reading(|m| m.reads(Feature::Prompts)),
            tap_sensitivity: from.reading(|m| m.reads(Feature::TapSensitivity)),
            codec: from.reading(|m| m.reads(Feature::Codec)),
            taps: from.taps(),
            picks: from.picks(),
        }
    }

    /// What is heard on `model`, from its two switches; `None` on a model without two. When either
    /// switch that decides it is not known, this is why.
    #[must_use]
    pub fn noise_mode(&self, model: &SennheiserModel) -> Option<Reading<NoiseMode>> {
        if !model.transparency_wins() {
            return None;
        }
        let read = match &self.transparency {
            Reading::Value { value, freshness } if *value.shown() => {
                return Some(Reading::Value {
                    value: NoiseMode::Transparency,
                    freshness: *freshness,
                });
            }
            Reading::Value { freshness, .. } => freshness,
            Reading::Unsupported { reason } => {
                return Some(Reading::Unsupported {
                    reason: reason.clone(),
                });
            }
            Reading::Error(why) => return Some(Reading::Error(why.clone())),
        };
        Some(match &self.noise_cancelling {
            Reading::Value { value, freshness } => Reading::Value {
                value: if *value.shown() {
                    NoiseMode::NoiseCancelling
                } else {
                    NoiseMode::Off
                },
                // A stale half makes the whole stale.
                freshness: match read {
                    Freshness::Stale { .. } => *read,
                    Freshness::Live { .. } | Freshness::Snapshot { .. } => *freshness,
                },
            },
            Reading::Unsupported { reason } => Reading::Unsupported {
                reason: reason.clone(),
            },
            Reading::Error(why) => Reading::Error(why.clone()),
        })
    }

    /// Where transparency wins and is not known, a noise cancelling switch that is on proves
    /// nothing (rule A1): its reading becomes the reason transparency is not known.
    pub(crate) fn hide_unproven(&mut self, model: &SennheiserModel) {
        if let Reading::Error(why) = &self.transparency
            && model.transparency_wins()
            && matches!(
                &self.noise_cancelling,
                Reading::Value {
                    value: WriteState::Confirmed(true),
                    ..
                }
            )
        {
            self.noise_cancelling = Reading::Error(why.clone());
        }
    }

    /// The reading of a switch.
    #[must_use]
    pub const fn switch(&self, switch: Switch) -> &Reading<WriteState<bool>> {
        match switch {
            Switch::Transparency => &self.transparency,
            Switch::PauseInTransparency => &self.pause_in_transparency,
            Switch::OnHead => &self.on_head_detection,
            Switch::SmartPause => &self.smart_pause,
            Switch::AutoAnswer => &self.auto_answer,
            Switch::ComfortCall => &self.comfort_call,
            Switch::BassBoost => &self.bass_boost,
            Switch::Touch => &self.touch_controls,
            Switch::BatteryProtection => &self.battery_protection,
            Switch::LowLatency => &self.low_latency,
            Switch::Immersive => &self.immersive_audio,
            Switch::HeadTracking => &self.head_tracking,
        }
    }

    pub(crate) const fn switch_mut(&mut self, switch: Switch) -> &mut Reading<WriteState<bool>> {
        match switch {
            Switch::Transparency => &mut self.transparency,
            Switch::PauseInTransparency => &mut self.pause_in_transparency,
            Switch::OnHead => &mut self.on_head_detection,
            Switch::SmartPause => &mut self.smart_pause,
            Switch::AutoAnswer => &mut self.auto_answer,
            Switch::ComfortCall => &mut self.comfort_call,
            Switch::BassBoost => &mut self.bass_boost,
            Switch::Touch => &mut self.touch_controls,
            Switch::BatteryProtection => &mut self.battery_protection,
            Switch::LowLatency => &mut self.low_latency,
            Switch::Immersive => &mut self.immersive_audio,
            Switch::HeadTracking => &mut self.head_tracking,
        }
    }

    /// The reading of a tap. One that nobody asked for was not reported.
    pub(crate) fn tap_mut(&mut self, press: Press) -> &mut Reading<WriteState<TapAction>> {
        self.taps
            .entry(press)
            .or_insert(Reading::Error(ReadError::NotReported))
    }

    /// The reading of a pick. One that nobody asked for was not reported.
    pub(crate) fn pick_mut(&mut self, pick: Pick) -> &mut Reading<WriteState<u8>> {
        self.picks
            .entry(pick)
            .or_insert(Reading::Error(ReadError::NotReported))
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_cancelling, since, end_writes);
        stale_write(&mut self.adaptive, since, end_writes);
        stale_write(&mut self.anti_wind, since, end_writes);
        for switch in Switch::ALL {
            stale_write(self.switch_mut(switch), since, end_writes);
        }
        stale_write(&mut self.transparency_level, since, end_writes);
        stale_write(&mut self.auto_power_off, since, end_writes);
        stale_write(&mut self.sidetone, since, end_writes);
        stale_write(&mut self.sound_mode, since, end_writes);
        stale_write(&mut self.equalizer, since, end_writes);
        stale_write(&mut self.voice_prompts, since, end_writes);
        stale_write(&mut self.tap_sensitivity, since, end_writes);
        update(&mut self.paired_devices, |old| old.make_stale(since));
        update(&mut self.codec, |old| old.make_stale(since));
        for tap in self.taps.values_mut() {
            stale_write(tap, since, end_writes);
        }
        for pick in self.picks.values_mut() {
            stale_write(pick, since, end_writes);
        }
    }
}

/// What a reading is while it has no value.
trait Empty {
    /// A reading; `has` says whether a model has it.
    fn reading<T>(&self, has: impl Fn(&SennheiserModel) -> bool) -> Reading<T>;

    /// The reading of a switch.
    fn switch(&self, switch: Switch) -> Reading<WriteState<bool>> {
        self.reading(|m| m.reads(Feature::Switch(switch)))
    }

    /// The readings of the taps, on a model that has them.
    fn taps(&self) -> BTreeMap<Press, Reading<WriteState<TapAction>>> {
        BTreeMap::new()
    }

    /// The readings of the picks, on a model that has them.
    fn picks(&self) -> BTreeMap<Pick, Reading<WriteState<u8>>> {
        BTreeMap::new()
    }
}

/// Unsupported, for this reason.
impl Empty for &str {
    fn reading<T>(&self, _: impl Fn(&SennheiserModel) -> bool) -> Reading<T> {
        Reading::Unsupported {
            reason: (*self).to_owned(),
        }
    }
}

/// `why` where the model has the reading, or is not known yet.
struct Fill<'a> {
    model: Option<&'a SennheiserModel>,
    why: &'a ReadError,
}

impl Empty for Fill<'_> {
    fn reading<T>(&self, has: impl Fn(&SennheiserModel) -> bool) -> Reading<T> {
        match self.model {
            Some(m) if !has(m) => Reading::Unsupported {
                reason: format!("device-center does not read it on {}", m.name),
            },
            Some(_) | None => Reading::Error(self.why.clone()),
        }
    }

    fn taps(&self) -> BTreeMap<Press, Reading<WriteState<TapAction>>> {
        let taps = Press::ALL
            .into_iter()
            .filter(|p| self.model.is_some_and(|m| m.reads(Feature::Press(*p))));
        taps.map(|p| (p, Reading::Error(self.why.clone())))
            .collect()
    }

    fn picks(&self) -> BTreeMap<Pick, Reading<WriteState<u8>>> {
        let picks = Pick::ALL
            .into_iter()
            .filter(|p| self.model.is_some_and(|m| m.reads(Feature::Pick(*p))));
        picks
            .map(|p| (p, Reading::Error(self.why.clone())))
            .collect()
    }
}

fn stale_write<T: Clone>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    update(r, |old| {
        if end_writes { time_out(old) } else { old }.make_stale(since)
    });
}

/// Fills the snapshot of a device that no session is reading: what it reports is `why`.
pub(crate) fn sennheiser_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    let model = model_of(s);
    fill_sony_fields(s);
    s.parts = parts(model);
    s.battery = batteries_of(model, why);
    s.sennheiser = Some(Box::new(SennheiserReadings::for_model(model, why)));
}

/// The firmware and every Sony-only field are `Unsupported`.
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Sennheiser devices".to_owned(),
        }
    }
    s.firmware = Reading::Unsupported {
        reason: "device-center does not read it on Sennheiser devices".to_owned(),
    };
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
}

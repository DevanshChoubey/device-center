//! What a Soundcore device can be asked to change, before anyone asks.
//!
//! The answer is the session's own: [`request_for`] with the setting, over readings that stand in
//! for the device's and are all known. So a setting that is offered is one the session builds a
//! request for, and one that is refused has the session's reason. There is no second list of models
//! or values. What depends on the moment (a reading that is stale, a write that waits) is not part
//! of the answer; what the device itself reported ([`ReportedOff`], a touch control that shows the
//! action for one earbud alone, the noise control mode it is in) is.

use dc_core::{Brand, Freshness, Reading, Timestamp, WriteState};
use dc_protocol::soundcore::eq::{
    EQ_BLOCK_LENGTH, EqBlock, EqLayout, EqState, HearingBytes, PRESETS,
};
use dc_protocol::soundcore::guard::{MODE_FIELDS, mode_only, not_tried, nothing_sent, read_only};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, Gesture, GestureAction, Immersive, NcMode, SOUND_MODES_LENGTH,
    SoundModes, SoundcoreAutoPowerOff, TransparencyMode, TransportMode,
};
use dc_protocol::soundcore::models::{Button, SOUNDCORE_MODELS, SoundcoreModel};

use super::mode_gap::option_off;
use super::write::{Carry, request_for};
use crate::input_devices::NOT_TRIED_START;
use crate::soundcore::{EqPreset, ReportedOff, SoundcoreReadings, SoundcoreSetting, not_available};
use crate::{ApiError, DeviceSnapshot};

/// What one Soundcore device takes, asked setting by setting.
#[derive(Debug, Clone)]
pub struct SoundcoreOffer {
    model: &'static SoundcoreModel,
    readings: SoundcoreReadings,
    sound_modes: Option<SoundModes>,
    equalizer: Option<EqBlock>,
    reported_off: ReportedOff,
    /// What the device last reported, for what its noise control mode decides.
    now: SoundcoreReadings,
}

/// A value that stands in for one the device would report.
fn known<T>(reading: &mut Reading<WriteState<T>>, value: T) {
    if !matches!(reading, Reading::Unsupported { .. }) {
        *reading = Reading::Value {
            value: WriteState::Confirmed(value),
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(0),
            },
        };
    }
}

/// Readings of `model` that are all known, with the gestures of `r`: what a gesture does now decides
/// whether it can be changed.
fn stand_in(model: &SoundcoreModel, r: &SoundcoreReadings) -> SoundcoreReadings {
    let mut all = SoundcoreReadings::for_model(model, &dc_core::ReadError::NotReadYet);
    known(&mut all.ambient, AmbientMode::Normal);
    known(&mut all.nc_mode, NcMode::Manual);
    known(&mut all.manual_level, 0);
    known(&mut all.adaptive_level, 0);
    known(&mut all.transparency, TransparencyMode::Fully);
    known(&mut all.transport, TransportMode::Plane);
    known(&mut all.wind_noise, false);
    known(&mut all.environment_detection, false);
    known(
        &mut all.equalizer,
        EqState::Preset(EqPreset::SoundcoreSignature),
    );
    let all_modes = CycleSet {
        noise_cancelling: true,
        transparency: true,
        normal: true,
    };
    known(&mut all.cycle, all_modes);
    known(&mut all.auto_power_off, SoundcoreAutoPowerOff::Off);
    known(&mut all.immersive, Immersive::Off);
    for flag in &mut all.flags {
        known(&mut flag.reading, false);
    }
    for gesture in &mut all.gestures {
        let now = r
            .gestures
            .iter()
            .find(|g| g.button == gesture.button)
            .and_then(|g| g.reading.value())
            .map(|w| *w.shown());
        known(
            &mut gesture.reading,
            now.unwrap_or(Gesture {
                action: GestureAction::PlayPause,
                raw: 0,
                alone: false,
            }),
        );
    }
    all
}

/// A noise control block of zeros, but for the bytes the model's sources limit: those have a value
/// the sources have, as the device's own block is judged apart ([`ReportedOff::noise_control`]).
fn stand_in_modes(model: &SoundcoreModel) -> Option<SoundModes> {
    let (_, format) = model.layout.sound_modes?;
    let mut raw = [0; SOUND_MODES_LENGTH];
    let limits = MODE_FIELDS.iter().filter(|m| m.model == model.id);
    for carried in limits.flat_map(|m| m.carried) {
        if let (Some(byte), Some((low, _))) = (raw.get_mut(carried.at), carried.known.first()) {
            *byte = *low;
        }
    }
    SoundModes::decode(&raw, format)
}

impl SoundcoreOffer {
    /// What the device of this snapshot takes; `None` when it is no Soundcore model of the table.
    #[must_use]
    pub fn of(s: &DeviceSnapshot) -> Option<Self> {
        if s.brand != Some(Brand::Soundcore) {
            return None;
        }
        let (name, readings) = (s.model?, s.soundcore.as_deref()?);
        let model = SOUNDCORE_MODELS.iter().find(|m| m.name == name)?;
        Some(Self {
            model,
            readings: stand_in(model, readings),
            sound_modes: stand_in_modes(model),
            equalizer: EqBlock::decode(&[0; EQ_BLOCK_LENGTH]),
            reported_off: readings.reported_off.clone(),
            now: readings.clone(),
        })
    }

    /// Why this device has no session: nothing is sent to its model, so nothing is read either.
    #[must_use]
    pub fn not_read(&self) -> Option<&'static str> {
        nothing_sent(self.model)
    }

    /// Why no setting of this model is changed, if none is.
    #[must_use]
    pub fn read_only(&self) -> Option<&'static str> {
        read_only(self.model)
    }

    /// Why every setting but the noise control mode is refused, if the model takes only that one.
    #[must_use]
    pub fn only_the_mode(&self) -> Option<&'static str> {
        mode_only(self.model)
    }

    /// That nobody has tried the changes of this model, where that is so.
    #[must_use]
    pub fn not_tried(&self) -> Option<String> {
        // The one change of the model that has the immersive experience.
        let named = if self.model.layout.immersive.is_some() {
            ": immersive experience"
        } else {
            ""
        };
        not_tried(self.model).then(|| {
            format!(
                "{NOT_TRIED_START} these changes on this model yet{named}. A change counts only when the earbuds \
                 confirm it."
            )
        })
    }

    /// Whether changing the noise control mode also changes how strong it is: on a Liberty 4 Pro both are one scale.
    #[must_use]
    pub fn mode_moves_strength(&self) -> bool {
        let format = self.model.layout.sound_modes.map(|(_, format)| format);
        format.is_some_and(|f| f.position.is_some())
    }

    /// Whether the model does not have this reading, as opposed to one that this app cannot read.
    #[must_use]
    pub fn lacks<T>(&self, reading: &Reading<T>) -> bool {
        matches!(reading, Reading::Unsupported { reason } if *reason == not_available(self.model))
    }

    /// Whether noise cancelling is tuned for kinds of place (outdoor, indoor), not for ways of
    /// travelling.
    #[must_use]
    pub fn has_kinds_of_place(&self) -> bool {
        let format = self.model.layout.sound_modes.map(|(_, format)| format);
        format
            .and_then(|f| f.transport)
            .is_some_and(|(_, names)| names.iter().any(|(_, t)| *t == TransportMode::Outdoor))
    }

    /// Whether the session would send this setting, were every reading known and no write waiting.
    ///
    /// # Errors
    /// The error the session answers with, before a byte is sent.
    pub fn takes(&self, setting: SoundcoreSetting) -> Result<(), ApiError> {
        let hearing = match self.model.layout.equalizer {
            Some((_, EqLayout::ShownWithHearing(_, write))) => Some(write),
            Some((_, EqLayout::Block | EqLayout::Shown(_))) | None => None,
        };
        let carry = Carry {
            sound_modes: self.sound_modes.as_ref(),
            equalizer: self.equalizer.as_ref(),
            hearing: hearing.map(|write| (HearingBytes::untested(write), None)),
            cycle: Some(0),
        };
        request_for(setting, &self.readings, carry, self.model).map(drop)
    }

    /// Why the device does not take this setting in the noise control mode it reports, and what to
    /// turn on for it: the setting is there, and can be changed after that. The session refuses it
    /// with the same words.
    #[must_use]
    pub fn off_in_this_mode(&self, setting: SoundcoreSetting) -> Option<&'static str> {
        option_off(self.model, &self.now, setting)
    }

    /// Why this setting is not changed, as a sentence fragment, if it is not: the model's reason
    /// first, then the one of what the device reported.
    #[must_use]
    pub fn refusal(&self, setting: SoundcoreSetting) -> Option<String> {
        if let Err(error) = self.takes(setting) {
            return Some(error.to_string());
        }
        match setting {
            SoundcoreSetting::Ambient(_)
            | SoundcoreSetting::NcMode(_)
            | SoundcoreSetting::ManualLevel(_)
            | SoundcoreSetting::Transparency(_)
            | SoundcoreSetting::Transport(_)
            | SoundcoreSetting::WindNoise(_)
            | SoundcoreSetting::EnvironmentDetection(_) => self.reported_off.noise_control.clone(),
            SoundcoreSetting::EqPreset(_) | SoundcoreSetting::EqCustom(_) => {
                self.reported_off.equalizer.clone()
            }
            SoundcoreSetting::Gesture { .. }
            | SoundcoreSetting::NoiseCycle(_)
            | SoundcoreSetting::Flag(..)
            | SoundcoreSetting::AutoPowerOff(_)
            | SoundcoreSetting::Immersive(_) => None,
        }
    }

    fn accepted<T: Copy>(&self, all: &[T], setting: impl Fn(T) -> SoundcoreSetting) -> Vec<T> {
        all.iter()
            .copied()
            .filter(|v| self.takes(setting(*v)).is_ok())
            .collect()
    }

    /// The noise control modes the model takes.
    #[must_use]
    pub fn ambient_modes(&self) -> Vec<AmbientMode> {
        let all = [
            AmbientMode::NoiseCancelling,
            AmbientMode::Transparency,
            AmbientMode::Normal,
        ];
        self.accepted(&all, SoundcoreSetting::Ambient)
    }

    /// The types of noise cancelling the model takes.
    #[must_use]
    pub fn nc_modes(&self) -> Vec<NcMode> {
        let all = [
            NcMode::Manual,
            NcMode::Adaptive,
            NcMode::Transportation,
            NcMode::MultiScene,
            NcMode::Outdoor,
            NcMode::Indoor,
        ];
        self.accepted(&all, SoundcoreSetting::NcMode)
    }

    /// The manual noise cancelling levels the model takes, lowest first.
    #[must_use]
    pub fn manual_levels(&self) -> Vec<u8> {
        let Some((_, (low, high))) = self.model.layout.sound_modes.and_then(|(_, f)| f.manual)
        else {
            return Vec::new();
        };
        let all: Vec<u8> = (low..=high).collect();
        self.accepted(&all, SoundcoreSetting::ManualLevel)
    }

    /// The transparency kinds the model takes.
    #[must_use]
    pub fn transparency_modes(&self) -> Vec<TransparencyMode> {
        let all = [TransparencyMode::Fully, TransparencyMode::Vocal];
        self.accepted(&all, SoundcoreSetting::Transparency)
    }

    /// The ways of travelling, or the kinds of place, the model takes.
    #[must_use]
    pub fn transport_modes(&self) -> Vec<TransportMode> {
        let all = [
            TransportMode::Plane,
            TransportMode::Train,
            TransportMode::Bus,
            TransportMode::Car,
            TransportMode::Transport,
            TransportMode::Outdoor,
            TransportMode::Indoor,
        ];
        self.accepted(&all, SoundcoreSetting::Transport)
    }

    /// The equalizer presets the model takes.
    #[must_use]
    pub fn eq_presets(&self) -> Vec<EqPreset> {
        self.accepted(&PRESETS, SoundcoreSetting::EqPreset)
    }

    /// What this touch control can be set to.
    #[must_use]
    pub fn gesture_actions(&self, button: Button) -> Vec<GestureAction> {
        let all = [
            GestureAction::PlayPause,
            GestureAction::Previous,
            GestureAction::Next,
            GestureAction::VolumeUp,
            GestureAction::VolumeDown,
            GestureAction::NoiseControl,
            GestureAction::VoiceAssistant,
            GestureAction::GamingMode,
            GestureAction::NoAction,
        ];
        self.accepted(&all, |action| SoundcoreSetting::Gesture { button, action })
    }

    /// What the immersive experience can be set to, off first; empty on a model without it.
    #[must_use]
    pub fn immersive_modes(&self) -> Vec<Immersive> {
        self.accepted(
            &[Immersive::Off, Immersive::Game, Immersive::Movie],
            SoundcoreSetting::Immersive,
        )
    }

    /// The automatic power off times the model takes, "off" first.
    #[must_use]
    pub fn power_off_times(&self) -> Vec<SoundcoreAutoPowerOff> {
        let minutes = self.model.auto_power_off_minutes.iter();
        let all: Vec<_> = std::iter::once(SoundcoreAutoPowerOff::Off)
            .chain(minutes.map(|m| SoundcoreAutoPowerOff::Minutes(*m)))
            .collect();
        self.accepted(&all, SoundcoreSetting::AutoPowerOff)
    }

    /// The values the model has that this app does not set, each with its reason: the disputed
    /// equalizer preset and the power off time no source confirms. Only for a setting it changes.
    #[must_use]
    pub fn left_out(&self, all: &[SoundcoreSetting]) -> Vec<(SoundcoreSetting, String)> {
        let refused = |setting: &SoundcoreSetting| match self.takes(*setting) {
            Err(ApiError::NotSupported { reason }) => Some((*setting, reason.to_owned())),
            Ok(()) | Err(_) => None,
        };
        let out: Vec<_> = all.iter().filter_map(refused).collect();
        if out.len() == all.len() {
            Vec::new()
        } else {
            out
        }
    }
}

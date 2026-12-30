//! The JBL part of a device snapshot: the readings only these devices have, the settings a front
//! end can ask for, which of them a model takes, and how the snapshot is filled when no session
//! reads it. `docs/jbl-id-audit.md` has the evidence of every model.
//!
//! Batteries and the firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. This module is the only place a front end imports JBL types from.
//!
//! A JBL device is read over its own control link, or, when that link is not there or is not
//! shown to be this device's, over Google Fast Pair as any other device: then
//! [`DeviceSnapshot::gfps`] has the readings and [`JblReadings::link_refused`] the reason.

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::jbl::models::{JBL_MODELS, JblModel};

pub use dc_protocol::jbl::messages::{
    Equalizer, NoiseMode, POWER_OFF_MINUTES, PowerOff, SpatialSound, TouchSet, VoiceAware,
};

use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::{time_out, update};
use crate::{ApiError, DeviceSnapshot, SettingsSupport};

/// The equalizer presets a front end may ask for, in the order to show them. Off and a custom
/// curve are only reported.
pub const SETTABLE_PRESETS: [Equalizer; 6] = [
    Equalizer::Jazz,
    Equalizer::Vocal,
    Equalizer::Bass,
    Equalizer::Club,
    Equalizer::Studio,
    Equalizer::ExtremeBass,
];

/// The kinds of spatial sound a front end may ask for, in the order to show them.
pub const SPATIAL_SOUNDS: [SpatialSound; 4] = [
    SpatialSound::Off,
    SpatialSound::Music,
    SpatialSound::Movie,
    SpatialSound::Game,
];

/// The lowest and the highest noise cancelling level.
pub const LEVELS: (u8, u8) = (
    *dc_protocol::jbl::messages::ANC_LEVELS.start(),
    *dc_protocol::jbl::messages::ANC_LEVELS.end(),
);

/// The values of `VoiceAware`, in the order to show them.
pub const VOICE_AWARE: [VoiceAware; 4] = [
    VoiceAware::Off,
    VoiceAware::Low,
    VoiceAware::Mid,
    VoiceAware::High,
];

/// What the touch controls of an earbud can be for, in the order to show them.
pub const TOUCH_SETS: [TouchSet; 4] = [
    TouchSet::Playback,
    TouchSet::NoiseControl,
    TouchSet::Volume,
    TouchSet::Nothing,
];

/// Why the touch controls of an earbud that do something else are left as they are.
pub const TOUCH_KEPT: &str =
    "the earbud does something device-center could not set again, so it does not replace it";

/// Why touch controls are not changed when the earbuds do not say first what they do now.
pub(crate) const TOUCH_NOT_SAID: &str =
    "the earbuds did not say what their touch controls do now, so nothing was sent";

/// Why noise control cannot be put on an earbud: nobody knows which modes a tap goes through on the model.
pub(crate) const TOUCH_NO_MODES: &str = "the earbuds have not said which noise control modes a tap goes through; choose it once in the JBL app";

/// The furthest the balance goes to the left (below 0) and to the right.
pub const BALANCE: (i8, i8) = (
    *dc_protocol::jbl::messages::BALANCE_STEPS.start(),
    *dc_protocol::jbl::messages::BALANCE_STEPS.end(),
);

/// Why a setting the sources do not prove on this model has no value.
pub(crate) const NOT_PROVEN: &str = "this setting is not confirmed on this model yet";
/// Why no noise control mode can be set.
pub const MODES_NOT_PROVEN: &str =
    "Not confirmed on this model yet, so Device Center only shows it";

/// Why the control link is not used: none was found.
pub(crate) const NO_LINK: &str = "no JBL control link was found; close the JBL app on your phone, then reconnect the device \
     to try again";
/// Why the control link is not used: it was found and could not be opened, or dropped at once.
pub(crate) const NOT_OPENED: &str =
    "the JBL control link could not be opened; reconnect the device to try again";
/// Why the control link is not used: it says it is another device's.
pub(crate) const OTHER_DEVICE: &str =
    "the JBL control link that was found does not report this device's address";
/// Why the control link is not used: a version of the model with another product id.
pub(crate) const OTHER_PRODUCT: &str =
    "the device reports a JBL product number device-center does not know";
/// Why the control link is not used: it never said whose it is.
pub(crate) const NO_IDENTITY: &str = "the JBL control link did not say which device it belongs to";

/// The readings only JBL devices have. One the model is not proven to have is `Unsupported`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JblReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The noise cancelling level, within [`LEVELS`].
    pub noise_cancelling_level: Reading<WriteState<u8>>,
    /// The equalizer curve in use.
    pub equalizer: Reading<WriteState<Equalizer>>,
    /// Spatial sound.
    pub spatial_sound: Reading<WriteState<SpatialSound>>,
    /// The equalizer for low volumes.
    pub low_volume_equalizer: Reading<WriteState<bool>>,
    /// Whether prompts are spoken; off leaves tones.
    pub voice_prompts: Reading<WriteState<bool>>,
    /// How much of your own voice you hear in a call.
    pub voice_aware: Reading<WriteState<VoiceAware>>,
    /// The balance between left (below 0) and right, within [`BALANCE`].
    pub balance: Reading<WriteState<i8>>,
    /// When it turns itself off.
    pub power_off: Reading<WriteState<PowerOff>>,
    /// Whether noise cancelling adapts by itself.
    pub adaptive_noise_cancelling: Reading<WriteState<bool>>,
    /// Whether noise cancelling makes up for how the device sits.
    pub auto_compensation: Reading<WriteState<bool>>,
    /// Whether playback pauses when the device is taken off, and goes on when it is put on.
    pub auto_play: Reading<WriteState<bool>>,
    /// What the touch controls of the left earbud are for.
    pub left_touch: Reading<WriteState<TouchSet>>,
    /// What the touch controls of the right earbud are for.
    pub right_touch: Reading<WriteState<TouchSet>>,
    /// Why the device's own control link is not used, if it was tried on this connection and is
    /// not. While [`DeviceSnapshot::gfps`] has readings the device is read over Fast Pair
    /// instead, and none of the readings here has a value.
    pub link_refused: Option<String>,
}

/// A setting a front end can ask a JBL device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JblSetting {
    /// Change the noise control mode; see [`settable_modes`].
    NoiseControl(NoiseMode),
    /// Change the noise cancelling level, within [`LEVELS`].
    NoiseCancellingLevel(u8),
    /// Choose one of [`SETTABLE_PRESETS`].
    Equalizer(Equalizer),
    /// Change spatial sound.
    SpatialSound(SpatialSound),
    /// Turn the equalizer for low volumes on or off.
    LowVolumeEqualizer(bool),
    /// Turn spoken prompts on or off.
    VoicePrompts(bool),
    /// Change `VoiceAware`.
    VoiceAware(VoiceAware),
    /// Change the balance, within [`BALANCE`].
    Balance(i8),
    /// Never, or one of [`POWER_OFF_MINUTES`].
    PowerOff(PowerOff),
    /// Turn adaptive noise cancelling on or off.
    AdaptiveNoiseCancelling(bool),
    /// Turn the automatic compensation of noise cancelling on or off.
    AutoCompensation(bool),
    /// Turn playing and pausing by wearing on or off.
    AutoPlay(bool),
    /// Choose one of [`TOUCH_SETS`] for the left earbud.
    LeftTouch(TouchSet),
    /// The same for the right one.
    RightTouch(TouchSet),
}

/// Runs `$body` with the reading `$setting` is about and the value it holds.
macro_rules! for_setting {
    ($readings:expr, $setting:expr, |$reading:ident, $value:ident| $body:expr) => {
        match $setting {
            $crate::jbl::JblSetting::NoiseControl($value) => {
                let $reading = &mut $readings.noise_control;
                $body
            }
            $crate::jbl::JblSetting::NoiseCancellingLevel($value) => {
                let $reading = &mut $readings.noise_cancelling_level;
                $body
            }
            $crate::jbl::JblSetting::Equalizer($value) => {
                let $reading = &mut $readings.equalizer;
                $body
            }
            $crate::jbl::JblSetting::SpatialSound($value) => {
                let $reading = &mut $readings.spatial_sound;
                $body
            }
            $crate::jbl::JblSetting::LowVolumeEqualizer($value) => {
                let $reading = &mut $readings.low_volume_equalizer;
                $body
            }
            $crate::jbl::JblSetting::VoicePrompts($value) => {
                let $reading = &mut $readings.voice_prompts;
                $body
            }
            $crate::jbl::JblSetting::VoiceAware($value) => {
                let $reading = &mut $readings.voice_aware;
                $body
            }
            $crate::jbl::JblSetting::Balance($value) => {
                let $reading = &mut $readings.balance;
                $body
            }
            $crate::jbl::JblSetting::PowerOff($value) => {
                let $reading = &mut $readings.power_off;
                $body
            }
            $crate::jbl::JblSetting::AdaptiveNoiseCancelling($value) => {
                let $reading = &mut $readings.adaptive_noise_cancelling;
                $body
            }
            $crate::jbl::JblSetting::AutoCompensation($value) => {
                let $reading = &mut $readings.auto_compensation;
                $body
            }
            $crate::jbl::JblSetting::AutoPlay($value) => {
                let $reading = &mut $readings.auto_play;
                $body
            }
            $crate::jbl::JblSetting::LeftTouch($value) => {
                let $reading = &mut $readings.left_touch;
                $body
            }
            $crate::jbl::JblSetting::RightTouch($value) => {
                let $reading = &mut $readings.right_touch;
                $body
            }
        }
    };
}
pub(crate) use for_setting;

impl JblReadings {
    /// The readings of `model` when each it has is `why`.
    pub(crate) fn unread(model: &JblModel, why: &ReadError) -> Self {
        fn read<T>(has: bool, why: &ReadError) -> Reading<T> {
            if has {
                Reading::Error(why.clone())
            } else {
                Reading::Unsupported {
                    reason: NOT_PROVEN.to_owned(),
                }
            }
        }
        Self {
            noise_control: read(model.noise_control, why),
            noise_cancelling_level: read(model.anc_level, why),
            equalizer: read(model.equalizer, why),
            spatial_sound: read(model.spatial, why),
            low_volume_equalizer: read(model.low_volume_eq, why),
            voice_prompts: read(model.voice_prompts, why),
            voice_aware: read(model.voice_aware, why),
            balance: read(model.balance, why),
            power_off: read(model.power_off, why),
            adaptive_noise_cancelling: read(model.adaptive, why),
            auto_compensation: read(model.compensation, why),
            auto_play: read(model.auto_play, why),
            left_touch: read(model.touch.is_some(), why),
            right_touch: read(model.touch.is_some(), why),
            link_refused: None,
        }
    }

    /// The readings when the control link is not used, for `reason`.
    fn refused(reason: &str) -> Self {
        fn no<T>(reason: &str) -> Reading<T> {
            Reading::Unsupported {
                reason: reason.to_owned(),
            }
        }
        Self {
            noise_control: no(reason),
            noise_cancelling_level: no(reason),
            equalizer: no(reason),
            spatial_sound: no(reason),
            low_volume_equalizer: no(reason),
            voice_prompts: no(reason),
            voice_aware: no(reason),
            balance: no(reason),
            power_off: no(reason),
            adaptive_noise_cancelling: no(reason),
            auto_compensation: no(reason),
            auto_play: no(reason),
            left_touch: no(reason),
            right_touch: no(reason),
            link_refused: Some(reason.to_owned()),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn one<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
            update(reading, |old| {
                if end_writes { time_out(old) } else { old }.make_stale(since)
            });
        }
        let Self {
            noise_control,
            noise_cancelling_level,
            equalizer,
            spatial_sound,
            low_volume_equalizer,
            voice_prompts,
            voice_aware,
            balance,
            power_off,
            adaptive_noise_cancelling,
            auto_compensation,
            auto_play,
            left_touch,
            right_touch,
            link_refused: _,
        } = self;
        one(noise_control, since, end_writes);
        one(noise_cancelling_level, since, end_writes);
        one(equalizer, since, end_writes);
        one(spatial_sound, since, end_writes);
        one(low_volume_equalizer, since, end_writes);
        one(voice_prompts, since, end_writes);
        one(voice_aware, since, end_writes);
        one(balance, since, end_writes);
        one(power_off, since, end_writes);
        one(adaptive_noise_cancelling, since, end_writes);
        one(auto_compensation, since, end_writes);
        one(auto_play, since, end_writes);
        one(left_touch, since, end_writes);
        one(right_touch, since, end_writes);
    }
}

/// A balance in words: "Middle", "5 to the left".
#[must_use]
pub fn balance_words(steps: i8) -> String {
    match steps {
        0 => "Middle".to_owned(),
        s if s < 0 => format!("{} to the left", s.unsigned_abs()),
        s => format!("{s} to the right"),
    }
}

/// The model of a JBL device's snapshot.
fn model_of(s: &DeviceSnapshot) -> Option<&'static JblModel> {
    s.jbl.as_ref()?;
    JBL_MODELS.iter().find(|m| s.model == Some(m.name))
}

/// Whether anything can be changed on this device over its own control link.
#[must_use]
pub fn takes_changes(s: &DeviceSnapshot) -> bool {
    model_of(s).is_some_and(JblModel::has_settings)
}

/// The noise control modes that can be set on this device, in the order to show them. Empty for a
/// model whose modes are only read, and for a device that is not JBL's.
#[must_use]
pub fn settable_modes(s: &DeviceSnapshot) -> &'static [NoiseMode] {
    model_of(s).map_or(&[], |m| m.noise_modes)
}

/// Which of the changes offered on `s` nobody is known to have tried on its model, in a sentence.
#[must_use]
pub fn not_tried(s: &DeviceSnapshot) -> Option<String> {
    // over Fast Pair none of them is offered
    if s.jbl.as_ref()?.link_refused.is_some() {
        return None;
    }
    let model = model_of(s)?;
    let what = model.untried?;
    let who = if model.class == dc_core::DeviceClass::Headphones {
        "headphones"
    } else {
        "earbuds"
    };
    let verb = if what == "a change" { "" } else { "to change " };
    Some(format!(
        "{NOT_TRIED_START} {verb}{what} on this model yet. A change counts only when the {who} confirm it."
    ))
}

/// What a front end can do with the settings of `model`.
pub(crate) fn settings_support(model: &JblModel) -> SettingsSupport {
    if model.has_settings() {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    }
}

/// What a JBL setting asked for on a link that is not the JBL control link is answered with.
pub(crate) const NOT_ON_FAST_PAIR: ApiError = ApiError::NotSupported {
    reason: "the JBL control link is not in use, so this setting cannot be changed now",
};

/// Fills the snapshot of a device that no session is reading: what the model reports is `why`.
pub(crate) fn jbl_unreadable(s: &mut DeviceSnapshot, model: &'static JblModel, why: &ReadError) {
    generic(
        s,
        model,
        &Reading::Error(why.clone()),
        &Reading::Error(why.clone()),
    );
    s.jbl = Some(Box::new(JblReadings::unread(model, why)));
}

/// Every reading is `Unsupported` for `reason`: the control link is not used, and the device
/// offers no Fast Pair either.
pub(crate) fn jbl_unsupported(s: &mut DeviceSnapshot, model: &'static JblModel, reason: &str) {
    let no = || reason.to_owned();
    generic(
        s,
        model,
        &Reading::Unsupported { reason: no() },
        &Reading::Unsupported { reason: no() },
    );
    s.jbl = Some(Box::new(JblReadings::refused(reason)));
}

/// The control link is not used, for `reason`, and the device is read over Fast Pair from here:
/// its readings take the place of the control link's until the device connects again.
pub(crate) fn read_over_fast_pair(s: &mut DeviceSnapshot, reason: &str) {
    crate::gfps_snapshot::gfps_unreadable(s, &ReadError::NotReadYet);
    s.settings = SettingsSupport::ReadingsOnly;
    s.jbl = Some(Box::new(JblReadings::refused(reason)));
}

/// The control link is tried again: what an earlier connection said about it no longer counts.
pub(crate) fn link_tried_again(s: &mut DeviceSnapshot, model: &'static JblModel) {
    if s.jbl.as_ref().is_none_or(|j| j.link_refused.is_some()) {
        jbl_unreadable(s, model, &ReadError::NotReadYet);
    }
}

/// The generic fields, and no Fast Pair readings.
fn generic(
    s: &mut DeviceSnapshot,
    model: &'static JblModel,
    battery: &Reading<dc_core::Battery>,
    firmware: &Reading<String>,
) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on JBL devices".to_owned(),
        }
    }
    s.gfps = None;
    s.settings = settings_support(model);
    s.class = Some(model.class);
    s.parts = model.parts;
    s.firmware = firmware.clone();
    s.battery = model
        .parts
        .iter()
        .map(|part: &Part| PartReading {
            part: *part,
            reading: battery.clone(),
        })
        .collect();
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

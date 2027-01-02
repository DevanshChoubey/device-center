//! Noise control options that a model takes in some modes only.
//!
//! The P30i / R50i NC takes the type of noise cancelling while noise cancelling is on, the level and the kind of place only
//! with the type they belong to, and wind noise reduction in noise cancelling and transparency (`OpenSCQ30`
//! `a3959/structures/sound_modes.rs:21-43`, b9d2bab). The recording of the vendor's app changes each of them in
//! these modes alone (`captures/a3959_01.65.txt` in `dc-protocol`). `HeadphoneCatalyst` found that a Space One refuses a type outside noise
//! cancelling and a level outside its type (`SoundcoreDriver.swift:109-110`, 943c229). The recorded and the measured writes of the other models here
//! ([`HOLD_BACK`]) are in these modes too. For any other model no option is held back.

use dc_core::{Reading, WriteState};
use dc_protocol::soundcore::messages::{AmbientMode, NcMode};
use dc_protocol::soundcore::models::{SOUNDCORE_MODELS, SoundcoreModel, SoundcoreModelId};

use crate::DeviceSnapshot;
use crate::soundcore::{SoundcoreReadings, SoundcoreSetting};

/// The models whose options wait for their mode.
const HOLD_BACK: [SoundcoreModelId; 8] = [
    SoundcoreModelId::P30i,
    // the app builds it with the P30i's classes
    SoundcoreModelId::A30i,
    // its app has the ANC page of the P30i (PairFree `docs/soundcore/PROTOCOL.md:733-739`, 67877f4)
    SoundcoreModelId::P31i,
    SoundcoreModelId::SpaceOne,
    SoundcoreModelId::R60iNc,
    SoundcoreModelId::Liberty3Pro,
    SoundcoreModelId::LifeP3,
    SoundcoreModelId::LifeQ30,
];

const NEEDS_CANCELLING: &str = "turn on Noise Cancelling to change this";
const NEEDS_CANCELLING_MANUAL: &str =
    "turn on Noise Cancelling and choose the Manual type to change this";
const NEEDS_MANUAL: &str = "choose the Manual type to change this";
const NEEDS_CANCELLING_MULTI_SCENE: &str =
    "turn on Noise Cancelling and choose the Multi scene type to change this";
const NEEDS_MULTI_SCENE: &str = "choose the Multi scene type to change this";
const NEEDS_CANCELLING_OR_TRANSPARENCY: &str =
    "turn on Noise Cancelling or Transparency to change this";

/// Why the device does not take `setting` in the noise control mode it reports now, if it does not. A front end asks this for
/// each noise control option it shows, with every new snapshot; the session refuses the change with the same reason.
/// `None` also for a mode that is not read: other rules decide then.
#[must_use]
pub fn noise_option_off(s: &DeviceSnapshot, setting: SoundcoreSetting) -> Option<&'static str> {
    let name = s.model?;
    let model = SOUNDCORE_MODELS.iter().find(|m| m.name == name)?;
    option_off(model, s.soundcore.as_ref()?, setting)
}

/// [`noise_option_off`] for the session, which knows its model.
pub(super) fn option_off(
    model: &SoundcoreModel,
    r: &SoundcoreReadings,
    setting: SoundcoreSetting,
) -> Option<&'static str> {
    if !HOLD_BACK.contains(&model.id) {
        return None;
    }
    let mode = confirmed(&r.ambient)?;
    let cancelling = mode == AmbientMode::NoiseCancelling;
    let of_type = |needed: NcMode| cancelling && confirmed(&r.nc_mode).is_none_or(|t| t == needed);
    let (taken, reason) = match setting {
        SoundcoreSetting::NcMode(_) => (cancelling, NEEDS_CANCELLING),
        SoundcoreSetting::ManualLevel(_) => (
            of_type(NcMode::Manual),
            if cancelling {
                NEEDS_MANUAL
            } else {
                NEEDS_CANCELLING_MANUAL
            },
        ),
        SoundcoreSetting::Transport(_) => (
            of_type(NcMode::MultiScene),
            if cancelling {
                NEEDS_MULTI_SCENE
            } else {
                NEEDS_CANCELLING_MULTI_SCENE
            },
        ),
        SoundcoreSetting::WindNoise(_) => (
            cancelling || mode == AmbientMode::Transparency,
            NEEDS_CANCELLING_OR_TRANSPARENCY,
        ),
        SoundcoreSetting::Ambient(_)
        | SoundcoreSetting::Transparency(_)
        | SoundcoreSetting::EnvironmentDetection(_)
        | SoundcoreSetting::EqPreset(_)
        | SoundcoreSetting::EqCustom(_)
        | SoundcoreSetting::Gesture { .. }
        | SoundcoreSetting::NoiseCycle(_)
        | SoundcoreSetting::Flag(..)
        | SoundcoreSetting::AutoPowerOff(_)
        | SoundcoreSetting::Immersive(_) => return None,
    };
    (!taken).then_some(reason)
}

/// The value the device last confirmed.
fn confirmed<T: Copy>(reading: &Reading<WriteState<T>>) -> Option<T> {
    reading.value().map(|w| *w.shown())
}

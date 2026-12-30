//! Which models this version knows, and which values a setting can have at all: what a file is checked against.
//! The device's session checks a value again, against the model itself, before anything is sent.

use dc_protocol::airpods::models::AIRPODS_MODELS;
use dc_protocol::bose::models::BOSE_MODELS;
use dc_protocol::cambridge::models::MODEL as CAMBRIDGE;
use dc_protocol::edifier::catalog::MODELS as EDIFIER;
use dc_protocol::galaxy::models::GALAXY_MODELS;
use dc_protocol::headsets::models::MODELS as HEADSETS;
use dc_protocol::huawei::models::HUAWEI_MODELS;
use dc_protocol::jabra::models::JABRA_MODELS;
use dc_protocol::jbl::models::JBL_MODELS;
use dc_protocol::nothing::models::{EXTRA_MODELS, NOTHING_MODELS};
use dc_protocol::oppo::models::all_models;
use dc_protocol::pixel::models::PIXEL_MODELS;
use dc_protocol::sennheiser::models::SENNHEISER_MODELS;
use dc_protocol::sony::models::SONY_MODELS;
use dc_protocol::sony::v2::TEN_BAND_PRESETS;
use dc_protocol::soundcore::models::SOUNDCORE_MODELS;
use dc_protocol::vivo::models::VIVO_MODELS;
use dc_protocol::xiaomi::models::XIAOMI_MODELS;

use super::item::{Item, Reach};
use crate::bose::{BoseSetting, bose_highest_mode};
use crate::headsets::{HeadsetSetting, equalizer_presets};
use crate::input_devices::{
    Dpi, InputSetting, KeyChange, KeyLight, Light, LightEffect, MOST_ROTATION, MouseFunction,
};
use crate::nothing::NothingSetting;
use crate::oppo::OppoSetting;
use crate::sennheiser::{EQ_LIMIT, SennheiserSetting};
use crate::soundcore::{EQ_RANGE_DB, SoundcoreSetting};
use crate::{GalaxySetting, Setting};
use dc_core::more::MoreForm;

/// Whether `model` is one of the family `setting` belongs to.
pub(super) fn fits(model: &str, setting: &Setting) -> bool {
    match setting {
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..) => SONY_MODELS.iter().any(|m| m.name == model),
        Setting::Galaxy(_) => GALAXY_MODELS.iter().any(|m| m.name == model),
        Setting::Pixel(_) => PIXEL_MODELS.iter().any(|m| m.name == model),
        Setting::Nothing(_) => {
            let mut all = NOTHING_MODELS.iter().chain(&EXTRA_MODELS);
            all.any(|m| m.name == model)
        }
        Setting::Soundcore(_) => SOUNDCORE_MODELS.iter().any(|m| m.name == model),
        Setting::Bose(_) => BOSE_MODELS.iter().any(|m| m.name == model),
        // A JBL device can be read over Fast Pair; the others of it have no model we know.
        Setting::Gfps(_) | Setting::Jbl(_) => JBL_MODELS.iter().any(|m| m.name == model),
        Setting::Oppo(_) => all_models().any(|m| m.name == model),
        Setting::Cambridge(_) => model == CAMBRIDGE,
        Setting::Xiaomi(_) => XIAOMI_MODELS.iter().any(|m| m.name == model),
        Setting::Sennheiser(_) => SENNHEISER_MODELS.iter().any(|m| m.name == model),
        Setting::Airpods(_) => AIRPODS_MODELS.iter().any(|m| m.name == model),
        Setting::Edifier(_) => EDIFIER.iter().any(|m| m.name == model),
        Setting::Vivo(_) => VIVO_MODELS.iter().any(|m| m.name == model),
        Setting::Earbuds(_) => crate::earbuds::models().any(|m| m.name == model),
        Setting::Huawei(_) => HUAWEI_MODELS.iter().any(|m| m.name == model),
        Setting::Jabra(_) => JABRA_MODELS.iter().any(|m| m.name == model),
    }
}

/// Whether this version has heard of the model. Mice and keyboards say their own names, so those are only looked for
/// among the devices of this computer.
pub(super) fn known(reach: Reach, model: &str) -> bool {
    match reach {
        Reach::Input => true,
        Reach::Headset => HEADSETS
            .iter()
            .any(|m| format!("{} {}", m.maker, m.name) == model),
        Reach::Bluetooth => {
            let names = SONY_MODELS.iter().map(|m| m.name);
            names
                .chain(GALAXY_MODELS.iter().map(|m| m.name))
                .chain(PIXEL_MODELS.iter().map(|m| m.name))
                .chain(NOTHING_MODELS.iter().chain(&EXTRA_MODELS).map(|m| m.name))
                .chain(SOUNDCORE_MODELS.iter().map(|m| m.name))
                .chain(BOSE_MODELS.iter().map(|m| m.name))
                .chain(JBL_MODELS.iter().map(|m| m.name))
                .chain(all_models().map(|m| m.name))
                .chain([CAMBRIDGE])
                .chain(XIAOMI_MODELS.iter().map(|m| m.name))
                .chain(SENNHEISER_MODELS.iter().map(|m| m.name))
                .chain(AIRPODS_MODELS.iter().map(|m| m.name))
                .chain(EDIFIER.iter().map(|m| m.name))
                .chain(VIVO_MODELS.iter().map(|m| m.name))
                .chain(HUAWEI_MODELS.iter().map(|m| m.name))
                .chain(JABRA_MODELS.iter().map(|m| m.name))
                .chain(crate::earbuds::models().map(|m| m.name))
                .any(|name| name == model)
        }
    }
}

fn within(all: &[i8], most: u8) -> bool {
    all.iter().all(|g| g.unsigned_abs() <= most)
}

/// Whether the numbers in it are ones that some device takes.
pub(super) fn in_range(item: &Item) -> bool {
    match item {
        Item::Bluetooth(setting) => bluetooth(setting),
        Item::Headset(HeadsetSetting::Sidetone(level)) => {
            HEADSETS.iter().any(|m| *level <= m.sidetone_max)
        }
        Item::Headset(HeadsetSetting::PowerOff(minutes)) => HEADSETS
            .iter()
            .any(|m| m.power_off_choices.contains(minutes)),
        Item::Headset(HeadsetSetting::Equalizer(number)) => HEADSETS
            .iter()
            .any(|m| (1..=equalizer_presets(m).len()).contains(&usize::from(*number))),
        Item::Headset(HeadsetSetting::Extra(what, _)) if what.game_buds_button() => false,
        Item::Headset(HeadsetSetting::Extra(what, value)) => HEADSETS
            .iter()
            .filter_map(|m| m.extra(*what))
            .any(|offer| offer.takes(*value)),
        Item::Input(setting) => input(setting),
        Item::Key {
            does: KeyChange::Function(MouseFunction::DpiHeld(dpi)),
            ..
        } => (50..=50_000).contains(dpi),
        Item::Key { .. } => true,
    }
}

fn bluetooth(setting: &Setting) -> bool {
    match setting {
        Setting::Listening(v) => v.ambient_level <= 20,
        Setting::EqBands(b) => within(b, 10),
        Setting::TenBandEqBands(b) => within(b, 6),
        Setting::TenBandEqPreset(p) => TEN_BAND_PRESETS.contains(p),
        Setting::Galaxy(GalaxySetting::AmbientLevel(l) | GalaxySetting::AncLevel(l))
        | Setting::Jbl(crate::jbl::JblSetting::NoiseCancellingLevel(l)) => *l <= 10,
        Setting::Nothing(NothingSetting::EnhancedBass(b)) => b.level.is_none_or(|l| l <= 5),
        Setting::Soundcore(SoundcoreSetting::EqCustom(b)) => within(b, EQ_RANGE_DB.unsigned_abs()),
        Setting::Soundcore(SoundcoreSetting::ManualLevel(l)) => (1..=10).contains(l),
        Setting::Bose(BoseSetting::NoiseCancelling { level, .. }) => level.is_none_or(|l| l <= 10),
        Setting::Bose(BoseSetting::AudioMode(index)) => *index <= bose_highest_mode(),
        Setting::Bose(BoseSetting::Eq(b)) => b.iter().all(|g| g.is_some_and(|g| within(&[g], 10))),
        Setting::Oppo(OppoSetting::BassLevel(l) | OppoSetting::BassTone(_, l)) => within(&[*l], 10),
        Setting::Sennheiser(SennheiserSetting::TransparencyLevel(l)) => *l <= 100,
        Setting::Sennheiser(SennheiserSetting::EqualizerBand { band, gain }) => {
            let bands = SENNHEISER_MODELS.iter().map(|m| m.eq_bands).max();
            bands.is_some_and(|n| usize::from(*band) < n)
                && within(&[*gain], EQ_LIMIT.unsigned_abs())
        }
        // The others are named values; a type refuses a name it does not have.
        Setting::EqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..)
        | Setting::Galaxy(_)
        | Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Jbl(_)
        | Setting::Huawei(_)
        | Setting::Jabra(_) => true,
    }
}

/// The most of a mouse here is 45000 (`docs/input-id-audit.md`); a device's own offer decides later.
fn resolution(d: Dpi) -> bool {
    let ok = |v: u16| (50..=50_000).contains(&v);
    ok(d.x) && ok(d.y)
}

fn input(setting: &InputSetting) -> bool {
    match setting {
        InputSetting::Dpi(d) => resolution(*d),
        InputSetting::DpiStages(s) => {
            (1..=10).contains(&s.stages.len())
                && usize::from(s.active) < s.stages.len()
                && s.stages.iter().all(|d| resolution(*d))
        }
        InputSetting::DpiShift(stage)
        | InputSetting::DpiStart(stage)
        | InputSetting::DpiActive(stage) => *stage < 10,
        // 0 is not a speed (`dc_protocol`'s Logitech module).
        InputSetting::WheelRelease(speed) => *speed != 0,
        InputSetting::WheelForce(percent) => (1..=100).contains(percent),
        InputSetting::WheelStage(stage) => (1..=6).contains(stage),
        // Only what can be chosen: 7 is the highest level of the makers.
        InputSetting::KeyLight(light) => match light {
            KeyLight::Automatic => true,
            KeyLight::Level(level) => *level <= 7,
            KeyLight::ByHand(_) | KeyLight::SwitchedOff => false,
        },
        InputSetting::PointerSpeed(percent) => (1..=1000).contains(percent),
        InputSetting::KeySystem(systems) => systems.is_known(),
        InputSetting::LitFor(_, s) => (5..=7200).contains(s),
        InputSetting::StageColours(all) => (1..=16).contains(&all.len()),
        InputSetting::PollingRate(hz) => (125..=8000).contains(hz),
        InputSetting::SleepAfter(s) | InputSetting::Sleep(_, s) => *s <= 7200,
        InputSetting::Debounce(ms) => *ms <= 50,
        InputSetting::Profile(n) => *n < 16,
        InputSetting::More(more, v) => match more.form() {
            MoreForm::Switch => *v <= 1,
            MoreForm::OneOf(all) => usize::from(*v) < all.len(),
            MoreForm::Seconds => *v <= 7200,
        },
        InputSetting::Rotation(degrees) => degrees.unsigned_abs() <= MOST_ROTATION.unsigned_abs(),
        InputSetting::Brightness(_, percent)
        | InputSetting::Haptics(percent)
        | InputSetting::ScreenBrightness(percent) => *percent <= 100,
        InputSetting::Light(_, Light { effect, speed, .. }) => {
            !matches!(effect, LightEffect::Other | LightEffect::Unknown(_))
                && speed.is_none_or(|s| s <= 100)
        }
        InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::SmartReel(_)
        | InputSetting::LiftOff(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::DynamicSensitivity(_)
        | InputSetting::SensitivityCurve(_)
        | InputSetting::ReceiverLamp(_)
        | InputSetting::ReceiverLamps(_)
        | InputSetting::CrownSmooth(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::KeysLit(_)
        | InputSetting::KeyOff(..)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::RapidAllTheWay(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::ArrowSwap(_) => true,
        InputSetting::Layers(_) | InputSetting::LayoutOptions(_) => false,
    }
}

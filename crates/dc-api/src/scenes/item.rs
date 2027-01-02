//! What a scene can hold: a fixed list, so that nothing else can come in with a file.
//!
//! Left out on purpose: whatever asks first (ring tones), whatever protects the person (volume limits, hearing
//! profiles), whatever changes the connection (dual connection, codecs), and what only makes sense once.

use serde::{Deserialize, Serialize};

use crate::bose::BoseSetting;
use crate::cambridge::CambridgeSetting;
use crate::earbuds::What;
use crate::headsets::HeadsetSetting;
use crate::huawei::HuaweiSetting;
use crate::input_devices::{InputField, InputSetting, KeyChange, KeyPosition};
use crate::nothing::NothingSetting;
use crate::oppo::{Feature, OppoSetting};
use crate::pixel::{PixelEqPreset, PixelSetting, PixelSwitch};
use crate::sennheiser::{SennheiserSetting, Switch};
use crate::soundcore::{Flag, SoundcoreSetting};
use crate::xiaomi::XiaomiSetting;
use crate::{GalaxySetting, Setting};

/// One thing a scene sets on a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Item {
    /// A setting of a Bluetooth device.
    Bluetooth(Setting),
    /// A setting of a headset with a USB dongle.
    Headset(HeadsetSetting),
    /// A setting of a mouse or keyboard.
    Input(InputSetting),
    /// What a key or button of a mouse or keyboard does. Only in a set of keys, never in a scene.
    Key {
        /// Which key.
        position: KeyPosition,
        /// What it does.
        does: KeyChange,
    },
}

/// How a device is reached: the three services of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reach {
    /// Bluetooth.
    Bluetooth,
    /// A headset's USB dongle.
    Headset,
    /// The cable or receiver of a mouse or keyboard.
    Input,
}

/// Whether a change wears a device's memory: a switch by program makes only those that do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    /// It is known to be lost when the device is off: it is in its working memory.
    NotStored,
    /// It chooses something the device has stored already.
    Chooses,
    /// The device stores it, or nobody knows that it does not.
    MayBeStored,
    /// Noise control, as a mode: whether it is stored is not known, but a person changes it with the button of the
    /// headphones many times a day, so a few more changes do no harm (the coordinator, 2026-12-24).
    /// [`Run`](super::Run) makes few of them, and keeps to what the person does meanwhile.
    Often,
}

impl Memory {
    /// Whether a switch by program may make the change.
    #[must_use]
    pub const fn by_program(self) -> bool {
        match self {
            Self::NotStored | Self::Chooses | Self::Often => true,
            Self::MayBeStored => false,
        }
    }
}

impl Item {
    /// The service it belongs to.
    #[must_use]
    pub const fn reach(&self) -> Reach {
        match self {
            Self::Bluetooth(_) => Reach::Bluetooth,
            Self::Headset(_) => Reach::Headset,
            Self::Input(_) | Self::Key { .. } => Reach::Input,
        }
    }

    /// Whether it changes the equalizer, so that a set of equalizers may hold it.
    #[must_use]
    pub fn is_equalizer(&self) -> bool {
        matches!(self, Self::Bluetooth(s) if equalizer(s))
    }

    /// Whether a change of it wears the device's memory. `kept`: what the device's own offer says of it
    /// ([`crate::input_devices::Offer::kept`]), `None` while it is not read.
    ///
    /// Only two things are known not to: what an offer says is lost without power (`docs/input-id-audit.md`), and
    /// choosing a profile or mode that the device has already. The mode of the noise control is a case of its own
    /// ([`Memory::Often`]). For every other setting no source says where it goes, so it counts as stored.
    #[must_use]
    pub fn memory(&self, kept: Option<bool>) -> Memory {
        match self {
            Self::Input(InputSetting::Profile(_))
            | Self::Bluetooth(Setting::Bose(BoseSetting::AudioMode(_))) => Memory::Chooses,
            Self::Bluetooth(setting) if noise_control(setting) => Memory::Often,
            // Lost, because the computer sets it again at every connection. Where the mouse keeps it, nobody says.
            Self::Input(InputSetting::ScrollReversed(_)) => Memory::MayBeStored,
            Self::Input(_)
            | Self::Headset(HeadsetSetting::Sidetone(_) | HeadsetSetting::Equalizer(_))
                if kept == Some(false) =>
            {
                Memory::NotStored
            }
            Self::Input(_) | Self::Bluetooth(_) | Self::Headset(_) | Self::Key { .. } => {
                Memory::MayBeStored
            }
        }
    }

    /// Whether a scene may hold it. An unlisted setting is refused, whoever asks (a file, too).
    #[must_use]
    pub fn allowed(&self) -> bool {
        match self {
            Self::Bluetooth(setting) => bluetooth(setting),
            Self::Headset(
                HeadsetSetting::Sidetone(_)
                | HeadsetSetting::PowerOff(_)
                | HeadsetSetting::Equalizer(_),
            ) => true,
            Self::Headset(HeadsetSetting::Extra(what, _)) => !what.game_buds_button(),
            Self::Input(setting) => match setting.field() {
                InputField::Dpi
                | InputField::DpiStages
                | InputField::StageColours
                | InputField::DpiShift
                | InputField::DpiStart
                | InputField::DpiActive
                | InputField::LiftOff
                | InputField::StraightLines
                | InputField::MotionSync
                | InputField::RippleControl
                | InputField::SensorMode
                | InputField::Haptics
                | InputField::WheelForce
                | InputField::WheelRelease
                | InputField::WheelStage
                | InputField::KeyLight
                | InputField::ScrollReversed
                | InputField::KeysLit
                | InputField::KeyOff(_)
                | InputField::KeySystem
                | InputField::PerformanceMode
                | InputField::ThumbWheelReversed
                | InputField::Rotation
                | InputField::DynamicSensitivity
                | InputField::SensitivityCurve
                | InputField::ReceiverLamp
                | InputField::ReceiverLamps
                | InputField::ScreenBrightness
                | InputField::More(_)
                | InputField::CrownSmooth
                | InputField::PointerSpeed
                | InputField::RapidAllTheWay
                | InputField::FnKeysFirst
                | InputField::PollingRate
                | InputField::LitFor(_)
                | InputField::SleepAfter
                | InputField::Sleep(_)
                | InputField::Debounce
                | InputField::Wheel
                | InputField::WheelAcceleration
                | InputField::SmartReel
                | InputField::Profile
                | InputField::OnboardProfiles
                | InputField::ArrowSwap
                | InputField::Light(_)
                | InputField::Brightness(_) => true,
                // Properties: they are never changed.
                InputField::Layers | InputField::LayoutOptions => false,
            },
            Self::Key { does, .. } => match does {
                KeyChange::Key(_)
                | KeyChange::Mouse(_)
                | KeyChange::Function(_)
                | KeyChange::Media(_)
                | KeyChange::Off => true,
                // What it means depends on a copy on one computer.
                KeyChange::Original => false,
            },
        }
    }

    /// The order things are set in on one device: first what decides where the rest goes, then what can change
    /// another setting along the way.
    pub(super) fn turn(&self) -> u8 {
        match self {
            Self::Input(setting) => match setting.field() {
                InputField::OnboardProfiles => 0,
                // Performance mode can change how often a mouse reports.
                InputField::Profile | InputField::PerformanceMode => 1,
                // On an Aerox 9 the rate can change the resolution (`docs/input-id-audit.md`).
                InputField::PollingRate => 2,
                InputField::DpiStages => 3,
                // They count the stages, or are kept with them.
                InputField::StageColours
                | InputField::DpiShift
                | InputField::DpiStart
                | InputField::DpiActive
                | InputField::LiftOff
                | InputField::StraightLines
                | InputField::MotionSync
                | InputField::RippleControl
                | InputField::SensorMode
                | InputField::Haptics
                | InputField::WheelForce
                | InputField::WheelRelease
                | InputField::WheelStage
                | InputField::KeyLight
                | InputField::ScrollReversed
                | InputField::KeysLit
                | InputField::ThumbWheelReversed
                | InputField::Rotation
                | InputField::DynamicSensitivity
                | InputField::SensitivityCurve
                | InputField::ReceiverLamp
                | InputField::ReceiverLamps
                | InputField::ScreenBrightness
                | InputField::More(_)
                | InputField::CrownSmooth
                | InputField::PointerSpeed
                | InputField::RapidAllTheWay
                | InputField::KeyOff(_)
                | InputField::LitFor(_)
                | InputField::KeySystem
                | InputField::FnKeysFirst => 4,
                InputField::Dpi => 5,
                InputField::SleepAfter
                | InputField::Sleep(_)
                | InputField::Debounce
                | InputField::Wheel
                | InputField::WheelAcceleration
                | InputField::SmartReel
                | InputField::ArrowSwap
                | InputField::Light(_)
                | InputField::Brightness(_)
                | InputField::Layers
                | InputField::LayoutOptions => 6,
            },
            // Bluetooth settings keep the order they were found in: a mode before its level.
            Self::Bluetooth(_) | Self::Headset(_) | Self::Key { .. } => 6,
        }
    }
}

/// Whether it chooses between noise cancelling, transparency and off. A level or a kind of it is something else.
fn noise_control(setting: &Setting) -> bool {
    match setting {
        // A Sony is told the level with the mode.
        Setting::Listening(_)
        | Setting::Airpods(crate::airpods::AirpodsSetting::NoiseControl(_)) => true,
        Setting::Galaxy(s) => matches!(s, GalaxySetting::NoiseControl(_)),
        Setting::Pixel(s) => matches!(s, PixelSetting::NoiseControl(_)),
        Setting::Nothing(s) => matches!(s, NothingSetting::NoiseControl(_)),
        Setting::Soundcore(s) => matches!(s, SoundcoreSetting::Ambient(_)),
        Setting::Bose(s) => matches!(s, BoseSetting::Anr(_)),
        Setting::Oppo(s) => matches!(s, OppoSetting::NoiseControl(_)),
        Setting::Xiaomi(s) => matches!(s, XiaomiSetting::NoiseControl(_)),
        Setting::Sennheiser(s) => matches!(
            s,
            SennheiserSetting::NoiseCancelling(_)
                | SennheiserSetting::Switch(crate::sennheiser::Switch::Transparency, _)
        ),
        Setting::Edifier(s) => matches!(s, crate::edifier::EdifierSetting::NoiseControl(_)),
        Setting::Vivo(s) => matches!(s, crate::vivo::VivoSetting::NoiseControl(_)),
        Setting::Earbuds(s) => s.what == crate::earbuds::What::Noise,
        Setting::Jbl(s) => matches!(s, crate::jbl::JblSetting::NoiseControl(_)),
        Setting::Huawei(s) => matches!(s, HuaweiSetting::NoiseControl(_)),
        Setting::Jabra(s) => matches!(s, crate::jabra::JabraSetting::NoiseMode(_)),
        Setting::Gfps(s) => matches!(s, crate::GfpsSetting::NoiseControl(_)),
        Setting::EqPreset(_)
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
        | Setting::Listed(..)
        | Setting::Airpods(
            crate::airpods::AirpodsSetting::Tune(_) | crate::airpods::AirpodsSetting::Send(_),
        )
        | Setting::Cambridge(_) => false,
    }
}

fn equalizer(setting: &Setting) -> bool {
    match setting {
        Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_) => true,
        Setting::Galaxy(s) => matches!(s, GalaxySetting::Eq(_)),
        Setting::Pixel(s) => matches!(s, PixelSetting::EqBands(_) | PixelSetting::EqPreset(_)),
        Setting::Nothing(s) => {
            matches!(s, NothingSetting::EqPreset(_) | NothingSetting::CustomEq(_))
        }
        Setting::Soundcore(s) => matches!(
            s,
            SoundcoreSetting::EqPreset(_) | SoundcoreSetting::EqCustom(_)
        ),
        Setting::Bose(s) => matches!(s, BoseSetting::Eq(_)),
        Setting::Oppo(s) => matches!(s, OppoSetting::EqPreset(_)),
        Setting::Xiaomi(s) => matches!(s, XiaomiSetting::EqPreset(_)),
        Setting::Sennheiser(s) => matches!(s, SennheiserSetting::EqualizerBand { .. }),
        Setting::Edifier(s) => matches!(s, crate::edifier::EdifierSetting::Equalizer(_)),
        Setting::Vivo(s) => matches!(s, crate::vivo::VivoSetting::Equalizer(_)),
        Setting::Earbuds(s) => s.what == What::Equalizer,
        Setting::Jbl(s) => matches!(s, crate::jbl::JblSetting::Equalizer(_)),
        Setting::Huawei(s) => matches!(s, HuaweiSetting::Equalizer(_)),
        Setting::Jabra(s) => matches!(s, crate::jabra::JabraSetting::Equalizer(_)),
        Setting::Listening(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..)
        | Setting::Gfps(_)
        | Setting::Cambridge(_)
        | Setting::Airpods(_) => false,
    }
}

fn bluetooth(setting: &Setting) -> bool {
    match setting {
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::Dsee(_)
        | Setting::Gfps(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_) => true,
        Setting::SpeakToChatConfig(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..) => false,
        Setting::Galaxy(s) => galaxy(*s),
        Setting::Pixel(s) => pixel(s),
        Setting::Nothing(s) => nothing(*s),
        Setting::Soundcore(s) => soundcore(s),
        Setting::Bose(s) => bose(*s),
        Setting::Oppo(s) => oppo(s),
        // Its noise control is never reported, so it cannot be read into a scene.
        Setting::Cambridge(s) => matches!(s, CambridgeSetting::Mono(_)),
        // Auto answer lets a caller hear the room, so a scene never sets it. Automatic noise cancelling is not read into one,
        // nor the level, which the earbuds put back to the first when the mode changes.
        Setting::Xiaomi(s) => !matches!(
            s,
            XiaomiSetting::Gesture { .. }
                | XiaomiSetting::AutoAnswer(_)
                | XiaomiSetting::AutoNoise(_)
                | XiaomiSetting::Strength(_)
        ),
        Setting::Sennheiser(s) => sennheiser(*s),
        Setting::Vivo(s) => !matches!(s, crate::vivo::VivoSetting::WearDetection(_)),
        Setting::Earbuds(s) => scene_setting(s.what),
        Setting::Huawei(s) => match s {
            HuaweiSetting::NoiseControl(_)
            | HuaweiSetting::CancellingLevel(_)
            | HuaweiSetting::LowLatency(_)
            | HuaweiSetting::Equalizer(_) => true,
            HuaweiSetting::WearDetection(_)
            | HuaweiSetting::TouchControls(_)
            | HuaweiSetting::AiAwareness(_)
            | HuaweiSetting::AwarenessTime(_)
            | HuaweiSetting::DoubleTap(..)
            | HuaweiSetting::Hold(_)
            | HuaweiSetting::HoldModes(_)
            | HuaweiSetting::Gesture(..) => false,
        },
    }
}

/// The settings that change with the place or the time, as on the other brands.
pub(super) const fn scene_setting(what: What) -> bool {
    match what {
        What::Noise
        | What::Cancelling
        | What::Ambient
        | What::GameMode
        | What::MovieMode
        | What::SpatialAudio
        | What::DynamicEq
        | What::Equalizer
        | What::AdaptiveCancelling
        | What::Delay
        | What::WindNoise
        | What::AdaptiveSound
        | What::Loudness
        | What::BassLevel
        | What::Sharing
        | What::Alerts
        | What::AlertBaby
        | What::AlertDog
        | What::AlertSiren
        | What::OneEarbud
        | What::CaseTones
        | What::VoiceAware
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::Bass => true,
        What::TwoDevices
        | What::Connection
        | What::TakenOut
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::AutoOff
        // Nothing reads it, so no scene can keep or put back one.
        | What::Curve
        | What::Key(_) => false,
    }
}

fn galaxy(setting: GalaxySetting) -> bool {
    match setting {
        GalaxySetting::NoiseControl(_)
        | GalaxySetting::AmbientLevel(_)
        | GalaxySetting::AncLevel(_)
        | GalaxySetting::DetectConversations(_)
        | GalaxySetting::Eq(_)
        | GalaxySetting::LowLatency(_) => true,
        GalaxySetting::NoiseCycle(_)
        | GalaxySetting::ConversationTimeout(_)
        | GalaxySetting::StereoBalance(_)
        | GalaxySetting::TouchLock(_)
        | GalaxySetting::TouchAndHold { .. }
        | GalaxySetting::Sidetone(_)
        | GalaxySetting::OneEarbud(_)
        | GalaxySetting::OutsideDoubleTap(_)
        | GalaxySetting::AmbientCustom(_)
        | GalaxySetting::Switch(..)
        | GalaxySetting::Curve(_)
        | GalaxySetting::Find(_) => false,
    }
}

fn pixel(setting: &PixelSetting) -> bool {
    match setting {
        PixelSetting::NoiseControl(_) | PixelSetting::VolumeEq(_) | PixelSetting::EqBands(_) => {
            true
        }
        // "Last saved" and "custom" mean something else on another day; a scene has the bands.
        PixelSetting::EqPreset(preset) => {
            !matches!(preset, PixelEqPreset::LastSaved | PixelEqPreset::Custom)
        }
        PixelSetting::Switch(switch, _) => *switch == PixelSwitch::ConversationDetection,
        PixelSetting::HoldAction(..) | PixelSetting::HoldModes(_) | PixelSetting::Balance(_) => {
            false
        }
    }
}

fn nothing(setting: NothingSetting) -> bool {
    match setting {
        NothingSetting::NoiseControl(_)
        | NothingSetting::EqPreset(_)
        | NothingSetting::EnhancedBass(_)
        | NothingSetting::LowLatency(_)
        | NothingSetting::SpatialAudio(_)
        | NothingSetting::CustomEq(_) => true,
        NothingSetting::PersonalizedAnc(_)
        | NothingSetting::InEarDetection(_)
        | NothingSetting::Multipoint(_)
        | NothingSetting::Gesture(_)
        | NothingSetting::PowerOffTime(_)
        | NothingSetting::PutBackPowerOffTime => false,
    }
}

fn soundcore(setting: &SoundcoreSetting) -> bool {
    match setting {
        SoundcoreSetting::Ambient(_)
        | SoundcoreSetting::NcMode(_)
        | SoundcoreSetting::ManualLevel(_)
        | SoundcoreSetting::Transparency(_)
        | SoundcoreSetting::Transport(_)
        | SoundcoreSetting::WindNoise(_)
        | SoundcoreSetting::EqPreset(_)
        | SoundcoreSetting::EqCustom(_) => true,
        SoundcoreSetting::Flag(flag, _) => match flag {
            Flag::GamingMode | Flag::SurroundSound => true,
            Flag::SoundLeakCompensation
            | Flag::TouchTone
            | Flag::AutoPlayPause
            | Flag::WearingTone
            | Flag::TouchLock
            | Flag::LowBatteryPrompt => false,
        },
        SoundcoreSetting::EnvironmentDetection(_)
        | SoundcoreSetting::Gesture { .. }
        | SoundcoreSetting::NoiseCycle(_)
        | SoundcoreSetting::AutoPowerOff(_)
        | SoundcoreSetting::Immersive(_) => false,
    }
}

fn bose(setting: BoseSetting) -> bool {
    match setting {
        BoseSetting::Anr(_)
        | BoseSetting::NoiseCancelling { .. }
        | BoseSetting::AudioMode(_)
        | BoseSetting::Eq(_)
        | BoseSetting::Spatial(_) => true,
        BoseSetting::Multipoint(_)
        | BoseSetting::Sidetone(_)
        | BoseSetting::AutoAnswer(_)
        | BoseSetting::AutoPause(_)
        | BoseSetting::AutoTransparency(_)
        | BoseSetting::VoicePrompts { .. }
        | BoseSetting::AutoPowerOff(_)
        | BoseSetting::Own(..)
        | BoseSetting::Shortcut(..) => false,
    }
}

fn oppo(setting: &OppoSetting) -> bool {
    match setting {
        OppoSetting::NoiseControl(_)
        | OppoSetting::EqPreset(_)
        | OppoSetting::BassLevel(_)
        | OppoSetting::BassTone(..) => true,
        OppoSetting::Switch(feature, _) => match feature {
            Feature::GameMode
            | Feature::WindNoise
            | Feature::VocalEnhancement
            | Feature::SpatialAudio
            | Feature::DynamicBass => true,
            Feature::InEarDetection
            | Feature::DualConnection
            | Feature::HighRes
            | Feature::AutoAnswer
            | Feature::HearingProfile => false,
        },
        OppoSetting::Gesture(..) | OppoSetting::CustomEq(_) | OppoSetting::Find(_) => false,
    }
}

fn sennheiser(setting: SennheiserSetting) -> bool {
    match setting {
        SennheiserSetting::NoiseCancelling(_)
        | SennheiserSetting::Adaptive(_)
        | SennheiserSetting::AntiWind(_)
        | SennheiserSetting::TransparencyLevel(_)
        | SennheiserSetting::EqualizerBand { .. } => true,
        SennheiserSetting::Switch(switch, _) => match switch {
            Switch::Transparency | Switch::BassBoost => true,
            Switch::PauseInTransparency
            | Switch::OnHead
            | Switch::SmartPause
            | Switch::AutoAnswer
            | Switch::ComfortCall
            | Switch::Touch
            | Switch::BatteryProtection
            | Switch::LowLatency
            | Switch::Immersive
            | Switch::HeadTracking => false,
        },
        SennheiserSetting::AutoPowerOff(_)
        | SennheiserSetting::Sidetone(_)
        | SennheiserSetting::Prompts(_)
        | SennheiserSetting::TapSensitivity(_)
        | SennheiserSetting::Tap(..)
        | SennheiserSetting::Pick(..)
        | SennheiserSetting::SoundMode(_) => false,
    }
}
